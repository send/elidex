//! Parsed image publication (B3 §1). One invocation owns the subscription,
//! completion channel and row numbers. Neither channel survives publication.
mod cpu;
#[cfg(test)]
mod tests;
mod transport;

use std::collections::HashMap;
use std::hash::{BuildHasher, RandomState};
use std::sync::Arc;
use std::time::Instant;

use crossbeam_channel::{Receiver, Sender, TryRecvError};
use elidex_ecs::{EcsDom, Entity, ImageData};
use elidex_net::broker::{FetchEvent, NetworkHandle};
use url::Url;

use crate::resource::{extract_image_sources, ImageSource};
use cpu::{Event, Input, Task};
use transport::Transport;

const WINDOW: usize = 6;

struct Row {
    representative: usize,
    targets: Vec<Entity>,
    image: Option<ImageData>,
}

#[derive(Default)]
struct Index {
    rows: Vec<Row>,
    buckets: HashMap<u64, Vec<usize>>,
    hash: RandomState,
}

impl Index {
    // All rows in this publication use the same request constructor. Keep
    // one base and original source indices, not one expanded base per key.
    fn insert(
        &mut self,
        base: &Url,
        sources: &[ImageSource],
        i: usize,
        url: &Url,
    ) -> Option<usize> {
        let hash = self.hash.hash_one(url);
        self.insert_at(hash, base, sources, i, url)
    }
    fn insert_at(
        &mut self,
        hash: u64,
        base: &Url,
        sources: &[ImageSource],
        i: usize,
        url: &Url,
    ) -> Option<usize> {
        let candidates = self.buckets.entry(hash).or_default();
        for &row in candidates.iter() {
            let entry = &mut self.rows[row];
            if base.join(&sources[entry.representative].src).as_ref() == Ok(url) {
                entry.targets.push(sources[i].entity);
                return None;
            }
        }
        let row = self.rows.len();
        candidates.push(row);
        self.rows.push(Row {
            representative: i,
            targets: vec![sources[i].entity],
            image: None,
        });
        Some(row)
    }
}

struct Driver {
    index: Index,
    transport: Transport,
    parallel: bool,
    positions: usize,
    active: usize,
    tasks: HashMap<usize, Arc<Task>>,
    tx: Sender<Event>,
    rx: Receiver<Event>,
}

enum Notice {
    Fetch(FetchEvent),
    Disconnected,
    Cpu(Event),
    Inline(cpu::Permit),
    Timer,
}

impl Driver {
    fn new() -> Self {
        let (tx, rx) = crossbeam_channel::unbounded();
        Self {
            index: Index::default(),
            transport: Transport::default(),
            parallel: false,
            positions: 0,
            active: 0,
            tasks: HashMap::new(),
            tx,
            rx,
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
        let net = self
            .transport
            .subscription
            .as_ref()
            .map(elidex_net::broker::FetchSubscription::events);
        if !block {
            if let Some(net) = net {
                match net.try_recv() {
                    Ok(event) => return Some(Notice::Fetch(event)),
                    Err(TryRecvError::Disconnected) => return Some(Notice::Disconnected),
                    Err(TryRecvError::Empty) => {}
                }
            }
            return self.rx.try_recv().ok().map(Notice::Cpu);
        }
        let never = crossbeam_channel::never();
        let net = net.unwrap_or(&never);
        let idle = crossbeam_channel::never();
        let permits = if !self.tasks.is_empty() {
            cpu::available()
        } else {
            &idle
        };
        let timer = self
            .transport
            .deadline()
            .map_or_else(crossbeam_channel::never, crossbeam_channel::at);
        Some(crossbeam_channel::select! {
            recv(net)->event=>event.map_or(Notice::Disconnected,Notice::Fetch),
            recv(self.rx)->event=>Notice::Cpu(event.expect("owner retains sender")),
            recv(permits)->_=>Notice::Inline(cpu::Permit),
            recv(timer)->_=>Notice::Timer,
        })
    }

    fn apply(&mut self, notice: Notice) {
        match notice {
            Notice::Timer => {}
            Notice::Disconnected => self.positions -= self.transport.disconnect().len(),
            Notice::Fetch(event) => {
                if let Some((row, body)) = self.transport.apply(event) {
                    if let Some(body) = body {
                        self.enqueue(row, Input::Body(body));
                    } else {
                        self.positions -= 1;
                    }
                }
            }
            Notice::Cpu(Event::Started(row)) => {
                self.positions -= 1;
                self.tasks.remove(&row);
                self.active += 1;
            }
            Notice::Cpu(Event::Finished(row, image)) => {
                self.active -= 1;
                self.index.rows[row].image = image;
            }
            Notice::Inline(permit) => {
                if let Some(task) = self.tasks.values().next() {
                    task.run(permit);
                }
            }
        }
    }

    fn drive(mut self, base: &Url, main: &NetworkHandle, sources: &[ImageSource]) -> Vec<Row> {
        self.parallel = sources.len() > 1;
        let mut next = 0;
        loop {
            while let Some(event) = self.receive(false) {
                self.apply(event);
            }
            let expired = self.transport.expire(Instant::now());
            if !expired.is_empty() {
                self.positions -= expired.len();
                continue;
            }
            if next < sources.len() && self.positions < WINDOW && !self.transport.paused {
                let i = next;
                next += 1;
                let Ok(url) = base.join(&sources[i].src) else {
                    continue;
                };
                let Some(row) = self.index.insert(base, sources, i, &url) else {
                    continue;
                };
                self.positions += 1;
                if url.scheme() == "data" {
                    self.enqueue(row, Input::Local(url));
                } else if !self.transport.submit(main, row, url) {
                    self.positions -= 1;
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
        self.index.rows
    }
}

pub(super) fn load_images(dom: &mut EcsDom, document: Entity, base: &Url, main: &NetworkHandle) {
    let sources = extract_image_sources(dom, document);
    if sources.is_empty() {
        return;
    }
    for row in Driver::new().drive(base, main, &sources) {
        if let Some(image) = row.image {
            for target in row.targets {
                let _ = dom.world_mut().insert_one(target, image.clone());
            }
        }
    }
}
