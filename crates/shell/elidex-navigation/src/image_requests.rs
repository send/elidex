//! Parsed and active image delivery (B3 §1). Each driver owns its channels and rows.
mod active;
pub use active::BackgroundRequests;
mod cpu;
#[cfg(test)]
mod tests;
mod transport;

use std::collections::HashSet;
use std::sync::Arc;
use std::time::Instant;

use crossbeam_channel::{Receiver, TryRecvError};
use elidex_dom_api::ParserBases;
use elidex_ecs::{EcsDom, Entity, ImageAttempt, ParsedImageBatch, UrlEnvironment};
use elidex_net::broker::{FetchEvent, NetworkHandle, NetworkRetirement, RetirementRegistration};
use url::Url;

use crate::loader::{display_parsed, is_ok_status};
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

const BUDGET: usize = 64;

enum Progress {
    Runnable,
    Waiting,
    Done,
}

struct Parsed<'a> {
    bases: &'a ParserBases,
    sources: &'a [ImageSource],
    batch: ParsedImageBatch,
    next: usize,
    /// Each reference that did not parse, with the environment it did not parse in.
    invalid: HashSet<(*const UrlEnvironment, &'a str)>,
}

impl<'a> Parsed<'a> {
    fn new(document: Entity, bases: &'a ParserBases, sources: &'a [ImageSource]) -> Self {
        Self {
            bases,
            sources,
            batch: ParsedImageBatch::new(document),
            next: 0,
            invalid: HashSet::new(),
        }
    }
}

trait InputRows {
    fn fill(&mut self, driver: &mut Driver, dom: &mut EcsDom, main: &NetworkHandle) -> bool;
    fn retry(&self, driver: &Driver, dom: &EcsDom, row: usize) -> Url;
    fn settled(&mut self, _row: usize) {}
}

impl InputRows for Parsed<'_> {
    fn fill(&mut self, driver: &mut Driver, dom: &mut EcsDom, main: &NetworkHandle) -> bool {
        if self.next == self.sources.len() {
            return false;
        }
        driver.inspect(dom, main, self);
        true
    }

    fn retry(&self, driver: &Driver, dom: &EcsDom, row: usize) -> Url {
        let source = &self.sources[driver.rows[row].representative];
        self.bases
            .for_element(dom, source.entity)
            .parse(&source.src)
            .expect("previously resolved")
            .into_url()
    }
}

struct Driver {
    completions: elidex_ecs::ImageCompletions,
    // Clear the table before dropping the owner reference or queued tasks.
    _registration: RetirementRegistration,
    jobs: Arc<cpu::Jobs>,
    rows: Vec<Row>,
    transport: Transport,
    can_claim: bool,
    inline_first: bool,
    failures: Vec<(usize, String)>,
    #[cfg(test)]
    manual: bool,
    positions: usize,
    active: usize,
    tasks: Vec<Arc<Task>>,
    rx: Receiver<Event>,
    #[cfg(test)]
    events: Option<Receiver<FetchEvent>>,
}

#[cfg_attr(
    target_pointer_width = "64",
    expect(
        clippy::large_enum_variant,
        reason = "receive hands one stack value directly to apply. Boxing would allocate on every fetch notification."
    )
)]
enum Notice {
    Fetch(FetchEvent),
    Disconnected,
    Cpu(Event),
    Inline(cpu::Permit),
    Wake,
}

impl Driver {
    fn new(retirement: NetworkRetirement) -> Self {
        let (tx, rx) = crossbeam_channel::unbounded();
        let jobs = cpu::Jobs::new(retirement, tx);
        Self {
            completions: elidex_ecs::ImageCompletions::default(),
            _registration: jobs.retirement.register_table(&jobs),
            jobs,
            rows: Vec::new(),
            transport: Transport::default(),
            can_claim: false,
            inline_first: false,
            failures: Vec::new(),
            #[cfg(test)]
            manual: false,
            positions: 0,
            active: 0,
            tasks: Vec::new(),
            rx,
            #[cfg(test)]
            events: None,
        }
    }

    fn enqueue(&mut self, row: usize, input: Input) {
        let Some(task) = Task::new(&self.jobs, input, row, self.transport.veto.clone()) else {
            return;
        };
        #[cfg(test)]
        if self.manual {
            self.tasks.push(task);
            return;
        }
        self.can_claim = true;
        task.schedule(self.inline_first);
        self.tasks.push(task);
    }

    // Keep the subscription receiver entirely here. Poll it to Empty
    // before applying timeouts, even after a timer wins the blocking select.
    fn receive(&self, block: bool) -> Option<Notice> {
        let net = self.transport.subscription.as_ref();
        let poll_fetch = || {
            let sub = net?;
            #[cfg(test)]
            if let Some(events) = &self.events {
                return Some(events.try_recv().map(Some));
            }
            Some(sub.try_recv())
        };
        let fetch = || match poll_fetch()? {
            Ok(Some(event)) => Some(Notice::Fetch(event)),
            Ok(None) => Some(Notice::Wake),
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
        let registration = if let Some(reply) = self.transport.registration() {
            let Some(index) = reply.register(&mut select) else {
                return Some(Notice::Wake);
            };
            Some(index)
        } else {
            None
        };
        let cpu_event = select.recv(&self.rx);
        let permit =
            (self.can_claim && !self.tasks.is_empty()).then(|| select.recv(cpu::available()));
        let deadline = self.transport.deadline();
        // Readiness reserves nothing. Another owner can take a permit
        // first, so retry against the same absolute deadline.
        loop {
            let ready = match deadline {
                None => select.ready(),
                Some(at) => {
                    let Ok(index) = select.ready_deadline(at) else {
                        return Some(Notice::Wake);
                    };
                    index
                }
            };
            if Some(ready) == registration {
                // Drop the wait borrows before consuming or replacing the pending reply.
                return Some(Notice::Wake);
            }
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

    fn fail_fetch(&mut self, dom: &mut EcsDom, row: usize, reason: String) {
        self.positions -= 1;
        self.rows[row].fetch_error = Some(reason);
        dom.complete_image(&self.rows[row].attempt, None);
    }

    fn deliver(&mut self, row: usize, body: Result<elidex_net::Response, String>) {
        let response = match body {
            Ok(response) => response,
            Err(reason) => {
                self.failures.push((row, reason));
                return;
            }
        };
        if !is_ok_status(response.status) {
            self.rows[row].http_error = Some(response.status);
        }
        self.enqueue(row, Input::Body(response.body));
    }

    fn apply(&mut self, dom: &mut EcsDom, notice: Notice) {
        match notice {
            Notice::Wake | Notice::Cpu(Event::Retired) => {}
            Notice::Disconnected => {
                for row in self.transport.disconnect() {
                    self.failures.push((row, "broker disconnected".into()));
                }
            }
            Notice::Fetch(event) => {
                if let Some((row, body)) = self.transport.apply(event) {
                    self.deliver(row, body);
                }
            }
            Notice::Cpu(Event::Started(row)) => {
                self.positions -= 1;
                if let Some(index) = self.tasks.iter().position(|task| task.row == row) {
                    self.tasks.swap_remove(index);
                }
                self.active += 1;
            }
            Notice::Cpu(Event::Finished(row)) => {
                self.active -= 1;
                dom.complete_in_batch(
                    &self.rows[row].attempt,
                    self.jobs.image(row),
                    &mut self.completions,
                );
            }
            Notice::Inline(permit) => self.can_claim = cpu::run_next(permit),
        }
    }

    fn submit(&mut self, main: &NetworkHandle, row: usize, url: Url) {
        if url.scheme() == "data" {
            match main.admit_data(elidex_net::make_get_request(url)) {
                Ok(data) => self.enqueue(row, Input::Local(data)),
                Err(error) => self.failures.push((row, error.to_string())),
            }
        } else if !self.transport.submit(main, row, url) {
            self.failures
                .push((row, self.transport.submission_error().into()));
        }
    }

    fn inspect(&mut self, dom: &mut EcsDom, main: &NetworkHandle, parsed: &mut Parsed<'_>) {
        let i = parsed.next;
        parsed.next += 1;
        let source = &parsed.sources[i];
        let environment = parsed.bases.for_element(dom, source.entity);
        let Ok(work) =
            dom.bind_parsed_image(&parsed.batch, source.entity, environment, &source.src)
        else {
            let reference = (Arc::as_ptr(environment), source.src.as_str());
            if parsed.invalid.insert(reference) {
                tracing::warn!(
                    "Failed to fetch image {}: invalid reference",
                    display_parsed(environment.parse(&source.src))
                );
            }
            return;
        };
        if let Some((attempt, url)) = work {
            // Rows are append-only. A reused body position never aliases an attempt.
            let row = self.rows.len();
            self.rows.push(Row {
                representative: i,
                attempt,
                fetch_error: None,
                http_error: None,
            });
            self.positions += 1;
            self.submit(main, row, url);
        }
    }

    // Charge a notice, one failure, freezing an expired set, an empty
    // check, or one registration poll, inspection or retry including submission. Do not poll
    // between resolution and submission: the new peer may allow a retry.
    // Only the blocking adapter waits for a permit or converts inline.
    fn step(
        &mut self,
        dom: &mut EcsDom,
        main: &NetworkHandle,
        input: &mut impl InputRows,
        budget: usize,
    ) -> Progress {
        self.completions = elidex_ecs::ImageCompletions::default();
        for _ in 0..budget {
            if self.jobs.retirement.retired() {
                // Publication can still return its document after forced close.
                // No worker remains responsible for settling these attempts.
                for row in &self.rows {
                    dom.complete_image(&row.attempt, None);
                }
                return Progress::Done;
            }
            if let Some((row, body)) = self.jobs.take_staged() {
                self.deliver(row, body);
                continue;
            }
            if let Some((row, reason)) = self.failures.pop() {
                self.fail_fetch(dom, row, reason);
                input.settled(row);
                continue;
            }
            if let Some(result) = self.transport.advance(main) {
                if let Err(row) = result {
                    self.failures
                        .push((row, self.transport.submission_error().into()));
                }
                continue;
            }
            let before_poll = Instant::now();
            if let Some(event) = self.receive(false) {
                if let Notice::Cpu(Event::Finished(row)) = &event {
                    input.settled(*row);
                }
                self.apply(dom, event);
                continue;
            }
            // Freeze at most WINDOW mappings at the empty poll. Late
            // notices cannot change this set, even across a budget cut.
            #[cfg(test)]
            let real = self.events.is_none();
            #[cfg(not(test))]
            let real = true;
            let reconciled = real && self.transport.reconcile(before_poll, &self.jobs);
            let expired = self.transport.expire(before_poll);
            if reconciled || !expired.is_empty() {
                self.failures.extend(
                    expired
                        .into_iter()
                        .map(|row| (row, "request timed out".into())),
                );
                continue;
            }
            if let Some(row) = self.transport.retry() {
                self.submit(main, row, input.retry(self, dom, row));
                continue;
            }
            if self.positions < WINDOW && self.transport.can_fill() && input.fill(self, dom, main) {
                continue;
            }
            return if self.positions == 0 && self.active == 0 {
                Progress::Done
            } else {
                Progress::Waiting
            };
        }
        Progress::Runnable
    }

    fn drive(mut self, dom: &mut EcsDom, main: &NetworkHandle, mut parsed: Parsed<'_>) -> Vec<Row> {
        // For one source the blocking owner will immediately be available
        // to help. Keep FIFO order but avoid waking a competing worker.
        self.inline_first = parsed.sources.len() == 1;
        loop {
            match self.step(dom, main, &mut parsed, BUDGET) {
                Progress::Runnable => {}
                Progress::Done => return self.rows,
                Progress::Waiting => {
                    let notice = self
                        .receive(true)
                        .expect("blocking wait always returns a notice");
                    self.apply(dom, notice);
                }
            }
        }
    }
}

pub(super) fn load_images(
    dom: &mut EcsDom,
    document: Entity,
    bases: &ParserBases,
    main: &NetworkHandle,
) {
    let sources = extract_image_sources(dom, document);
    if sources.is_empty() {
        return;
    }
    let retirement = main.retirement();
    for row in
        Driver::new(retirement.clone()).drive(dom, main, Parsed::new(document, bases, &sources))
    {
        if retirement.retired() {
            break;
        }
        let source = &sources[row.representative];
        let failed = dom.image_dimensions(source.entity).is_none();
        let environment = bases.for_element(dom, source.entity);
        let reference = || display_parsed(environment.parse(&source.src));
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
