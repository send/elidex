//! A live document reuses a row only after its terminal notice. Network
//! cancellation removes the id first. CPU work keeps its row through Finished.
use super::{Driver, InputRows, Progress, Row, BUDGET};
use elidex_ecs::{BackgroundChanges, EcsDom, ImageAttempt};
use elidex_net::broker::NetworkHandle;
use std::collections::{HashSet, VecDeque};
use std::sync::Arc;
use std::time::Instant;
use url::Url;

#[derive(Default)]
struct Selected {
    pending: VecDeque<(ImageAttempt, Arc<Url>)>,
    urls: Vec<Option<Arc<Url>>>,
}

impl InputRows for Selected {
    fn fill(&mut self, driver: &mut Driver, _: &mut EcsDom, main: &NetworkHandle) -> bool {
        let Some((attempt, url)) = self.pending.pop_front() else {
            return false;
        };
        let entry = Row {
            attempt,
            representative: 0,
            fetch_error: None,
            http_error: None,
        };
        let row = if let Some(row) = self.urls.iter().position(Option::is_none) {
            driver.rows[row] = entry;
            self.urls[row] = Some(url.clone());
            row
        } else {
            driver.rows.push(entry);
            self.urls.push(Some(url.clone()));
            self.urls.len() - 1
        };
        driver.positions += 1;
        driver.submit(main, row, (*url).clone());
        true
    }

    fn retry(&self, _: &Driver, _: &EcsDom, row: usize) -> Url {
        self.urls[row].as_deref().expect("live request").clone()
    }

    fn settled(&mut self, row: usize) {
        self.urls[row] = None;
    }
}

impl Driver {
    fn for_backgrounds(main: &NetworkHandle, veto: Option<elidex_net::broker::StartVeto>) -> Self {
        let mut driver = Self::new(main.retirement());
        driver.transport.veto = veto;
        driver
    }
}

/// Image work owned by one live document. Dropping the owner revokes payloads
/// and cancels outstanding requests through the same driver as parsed images.
#[derive(Default)]
pub struct BackgroundRequests {
    veto: Option<elidex_net::broker::StartVeto>,
    driver: Option<Driver>,
    selected: Selected,
    runnable: bool,
}

impl BackgroundRequests {
    /// Observe the same lifetime for every batch of this document's images.
    #[must_use]
    pub fn with_start_veto(veto: elidex_net::broker::StartVeto) -> Self {
        Self {
            veto: Some(veto),
            ..Self::default()
        }
    }

    /// Withdraw obsolete work before admitting new attempts. No polling or decoding here.
    pub fn update(&mut self, changes: BackgroundChanges) {
        if !changes.released.is_empty() {
            let gone: HashSet<_> = changes.released.into_iter().collect();
            self.selected
                .pending
                .retain(|(attempt, _)| !gone.contains(attempt));
            if let Some(driver) = &mut self.driver {
                for (row, entry) in driver.rows.iter().enumerate() {
                    if self.selected.urls[row].is_none() || !gone.contains(&entry.attempt) {
                        continue;
                    }
                    if driver.transport.withdraw(row) || driver.jobs.withdraw(row) {
                        driver.positions -= 1;
                        self.selected.settled(row);
                    } else {
                        // An unclaimed task synthesizes its terminal notices on drop.
                        driver.tasks.retain(|task| task.row != row);
                    }
                }
                self.runnable = true;
            }
        }
        self.runnable |= !changes.pending.is_empty();
        self.selected.pending.extend(changes.pending);
    }

    /// Consume at most one turn of work. Forced retirement settles all outstanding uses.
    pub fn step(&mut self, dom: &mut EcsDom, main: &NetworkHandle) {
        if !self.busy() {
            return;
        }
        let driver = self
            .driver
            .get_or_insert_with(|| Driver::for_backgrounds(main, self.veto.clone()));
        let progress = driver.step(dom, main, &mut self.selected, BUDGET);
        self.runnable = matches!(progress, Progress::Runnable);
        if matches!(progress, Progress::Done) {
            for (attempt, _) in self.selected.pending.drain(..) {
                dom.complete_image(&attempt, None);
            }
            self.driver = None;
            self.selected = Selected::default();
        }
    }

    /// Pending or in flight, including a CPU job without a deadline.
    #[must_use]
    pub fn busy(&self) -> bool {
        self.runnable || self.driver.is_some()
    }

    /// Earliest timer, including an immediate continuation after exhausting a budget.
    #[must_use]
    pub fn deadline(&self, now: Instant) -> Option<Instant> {
        if self.runnable {
            Some(now)
        } else {
            self.driver.as_ref()?.transport.deadline()
        }
    }

    /// Register only live sources. Consumption belongs to the next turn.
    pub fn register<'a>(&'a self, wait: &mut crossbeam_channel::Select<'a>) {
        if let Some(driver) = &self.driver {
            wait.recv(&driver.rx);
            if let Some(reply) = driver.transport.registration() {
                let _ = reply.register(wait);
            } else if let Some(sub) = &driver.transport.subscription {
                sub.register(wait);
            }
        }
    }
}

#[cfg(test)]
mod tests;
