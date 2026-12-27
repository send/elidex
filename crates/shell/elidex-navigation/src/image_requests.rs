//! Parsed image publication (B3 §1). One invocation owns the subscription,
//! completion channel and row numbers. Neither channel survives publication.
mod cpu;
#[cfg(test)]
mod tests;
mod transport;

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;

use crossbeam_channel::{Receiver, Sender, TryRecvError};
use elidex_ecs::{EcsDom, Entity, ImageAttempt, ParsedImageBatch};
use elidex_net::broker::{FetchEvent, NetworkHandle};
use url::Url;

use crate::loader::{display_reference, is_ok_status};
use crate::resource::{extract_image_sources, ImageSource};
use cpu::{Event, Input, Task};
use transport::Transport;

const WINDOW: usize = 6;

struct Row {
    representative: usize,
    attempt: ImageAttempt,
    fetch_error: Option<String>,
    http_error: Option<u16>,
}

struct Driver<'a> {
    dom: &'a mut EcsDom,
    document: Entity,
    rows: Vec<Row>,
    transport: Transport,
    parallel: bool,
    positions: usize,
    active: usize,
    tasks: HashMap<usize, Arc<Task>>,
    tx: Sender<Event>,
    rx: Receiver<Event>,
    #[cfg(test)]
    events: Option<Receiver<FetchEvent>>,
}

enum Notice {
    Fetch(FetchEvent),
    Disconnected,
    Cpu(Event),
    Inline(cpu::Permit),
    Timer,
}

impl<'a> Driver<'a> {
    fn new(dom: &'a mut EcsDom, document: Entity) -> Self {
        let (tx, rx) = crossbeam_channel::unbounded();
        Self {
            dom,
            document,
            rows: Vec::new(),
            transport: Transport::default(),
            parallel: false,
            positions: 0,
            active: 0,
            tasks: HashMap::new(),
            tx,
            rx,
            #[cfg(test)]
            events: None,
        }
    }

    fn enqueue(&mut self, row: usize, input: Input) {
        let task = Task::new(input, row, self.tx.clone());
        if self.parallel {
            task.schedule();
        }
        self.tasks.insert(row, task);
    }

    // Keep the subscription receiver entirely here. Poll it to Empty
    // before applying timeouts, even after a timer wins the blocking select.
    fn receive(&self, block: bool) -> Option<Notice> {
        let net = self.transport.subscription.as_ref();
        let poll_fetch = || {
            let sub = net?;
            #[cfg(test)]
            if let Some(events) = &self.events {
                return Some(events.try_recv());
            }
            Some(sub.try_recv())
        };
        let fetch = || match poll_fetch()? {
            Ok(event) => Some(Notice::Fetch(event)),
            Err(TryRecvError::Disconnected) => Some(Notice::Disconnected),
            Err(TryRecvError::Empty) => None,
        };
        if !block {
            return fetch().or_else(|| self.rx.try_recv().ok().map(Notice::Cpu));
        }

        let mut select = crossbeam_channel::Select::new();
        let network = net.map(|sub| {
            #[cfg(test)]
            if let Some(events) = &self.events {
                return select.recv(events);
            }
            sub.register(&mut select)
        });
        let cpu_event = select.recv(&self.rx);
        let permit = (!self.tasks.is_empty()).then(|| select.recv(cpu::available()));
        let deadline = self.transport.deadline();
        // Readiness reserves nothing. Another owner can take a permit
        // first, so retry against the same absolute deadline.
        loop {
            let ready = match deadline {
                None => select.ready(),
                Some(at) => {
                    let Ok(index) = select.ready_deadline(at) else {
                        return Some(Notice::Timer);
                    };
                    index
                }
            };
            if Some(ready) == network {
                if let Some(notice) = fetch() {
                    return Some(notice);
                }
            } else if ready == cpu_event {
                if let Ok(event) = self.rx.try_recv() {
                    return Some(Notice::Cpu(event));
                }
            } else if Some(ready) == permit && cpu::available().try_recv().is_ok() {
                return Some(Notice::Inline(cpu::Permit));
            }
        }
    }

    fn fail_fetch(&mut self, row: usize, reason: String) {
        self.positions -= 1;
        self.rows[row].fetch_error = Some(reason);
        self.dom.complete_image(&self.rows[row].attempt, None);
    }

    fn submit(&mut self, main: &NetworkHandle, row: usize, url: Url) {
        if !self.transport.submit(main, row, url) {
            self.fail_fetch(row, self.transport.submission_error().into());
        }
    }

    fn apply(&mut self, notice: Notice) {
        match notice {
            Notice::Timer => {}
            Notice::Disconnected => {
                for row in self.transport.disconnect() {
                    self.fail_fetch(row, "broker disconnected".into());
                }
            }
            Notice::Fetch(event) => {
                if let Some((row, body)) = self.transport.apply(event) {
                    let response = match body {
                        Ok(response) => response,
                        Err(reason) => return self.fail_fetch(row, reason),
                    };
                    if !is_ok_status(response.status) {
                        self.rows[row].http_error = Some(response.status);
                    }
                    self.enqueue(row, Input::Body(response.body));
                }
            }
            Notice::Cpu(Event::Started(row)) => {
                self.positions -= 1;
                self.tasks.remove(&row);
                self.active += 1;
            }
            Notice::Cpu(Event::Finished(row, image)) => {
                self.active -= 1;
                self.dom.complete_image(&self.rows[row].attempt, image);
            }
            Notice::Inline(permit) => {
                if let Some(row) = self.tasks.keys().next().copied() {
                    let task = self.tasks.remove(&row).expect("selected task");
                    task.run(permit);
                }
            }
        }
    }

    fn drain(&mut self) -> Instant {
        loop {
            // The owner may be descheduled immediately after the empty poll.
            let before_poll = Instant::now();
            let Some(event) = self.receive(false) else {
                return before_poll;
            };
            self.apply(event);
        }
    }

    fn drive(mut self, base: &Url, main: &NetworkHandle, sources: &[ImageSource]) -> Vec<Row> {
        self.parallel = sources.len() > 1;
        let batch = ParsedImageBatch::new(self.document, base);
        let mut next = 0;
        let mut invalid = std::collections::HashSet::new();
        loop {
            let now = self.drain();
            let expired = self.transport.expire(now);
            if !expired.is_empty() {
                for row in expired {
                    self.fail_fetch(row, "request timed out".into());
                }
                continue;
            }
            if let Some(row) = self.transport.retry() {
                let url = base
                    .join(&sources[self.rows[row].representative].src)
                    .expect("previously resolved");
                self.submit(main, row, url);
                continue;
            }
            if next < sources.len() && self.positions < WINDOW && self.transport.can_fill() {
                let i = next;
                next += 1;
                let Ok(work) =
                    self.dom
                        .bind_parsed_image(&batch, sources[i].entity, &sources[i].src)
                else {
                    if invalid.insert(&sources[i].src) {
                        tracing::warn!(
                            "Failed to fetch image {}: invalid reference",
                            display_reference(base, &sources[i].src)
                        );
                    }
                    continue;
                };
                let Some((attempt, url)) = work else {
                    continue;
                };
                let row = self.rows.len();
                self.rows.push(Row {
                    representative: i,
                    attempt,
                    fetch_error: None,
                    http_error: None,
                });
                self.positions += 1;
                if url.scheme() == "data" {
                    self.enqueue(row, Input::Local(url));
                } else {
                    self.submit(main, row, url);
                }
                continue;
            }
            if self.positions == 0 && self.active == 0 {
                break;
            }
            let event = self
                .receive(true)
                .expect("blocking wait always returns an event");
            self.apply(event);
        }
        self.rows
    }
}

pub(super) fn load_images(dom: &mut EcsDom, document: Entity, base: &Url, main: &NetworkHandle) {
    let sources = extract_image_sources(dom, document);
    if sources.is_empty() {
        return;
    }
    for row in Driver::new(dom, document).drive(base, main, &sources) {
        let failed = dom
            .image_dimensions(sources[row.representative].entity)
            .is_none();
        let reference = || display_reference(base, &sources[row.representative].src);
        if let Some(status) = row.http_error {
            let outcome = if failed {
                "Failed to decode image"
            } else {
                "Image"
            };
            tracing::warn!("{outcome} {} (HTTP {status})", reference());
        } else if failed {
            if let Some(reason) = row.fetch_error {
                tracing::warn!("Failed to fetch image {}: {reason}", reference());
            } else {
                tracing::warn!("Failed to decode image {}", reference());
            }
        }
    }
}
