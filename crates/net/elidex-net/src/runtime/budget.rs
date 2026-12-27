//! Fetch admission across brokers. A client's contribution is capped even
//! when the last accepted body carries it past the threshold.
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};

pub(crate) static PROCESS: LazyLock<Budget> =
    LazyLock::new(|| Budget::new(1088, 128 * 1024 * 1024));

pub(crate) struct Budget {
    requests: usize,
    bytes: u64,
    ledger: Mutex<Ledger>,
}

#[derive(Default)]
struct Ledger {
    clients: HashMap<u64, Usage>,
    total: Usage,
}

#[derive(Default)]
struct Usage {
    requests: usize,
    bytes: u64,
}

impl Budget {
    fn new(requests: usize, bytes: u64) -> Self {
        Self {
            requests,
            bytes,
            ledger: Mutex::default(),
        }
    }

    pub(crate) fn admit(&self, id: u64, bytes: u64) -> Option<(Count<'_>, Body<'_>)> {
        let mut ledger = self
            .ledger
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if ledger.total.requests >= 4 * self.requests || ledger.total.bytes >= 4 * self.bytes {
            return None;
        }
        let client = ledger.clients.entry(id).or_default();
        if client.requests >= self.requests || client.bytes >= self.bytes {
            return None;
        }
        let before = client.bytes;
        client.bytes += bytes;
        client.requests += 1;
        let added = client.bytes.min(self.bytes) - before;
        ledger.total.bytes += added;
        ledger.total.requests += 1;
        drop(ledger);
        Some((
            Count { budget: self, id },
            Body {
                budget: self,
                id,
                bytes,
            },
        ))
    }

    fn release(&self, id: u64, requests: usize, bytes: u64) {
        let mut ledger = self
            .ledger
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let client = ledger.clients.get_mut(&id).expect("live fetch reservation");
        let before = client.bytes.min(self.bytes);
        client.bytes -= bytes;
        client.requests -= requests;
        let removed = before - client.bytes.min(self.bytes);
        if client.requests == 0 && client.bytes == 0 {
            ledger.clients.remove(&id);
        }
        ledger.total.requests -= requests;
        ledger.total.bytes -= removed;
    }
}

pub(crate) struct Count<'a> {
    budget: &'a Budget,
    pub(crate) id: u64,
}

impl Drop for Count<'_> {
    fn drop(&mut self) {
        self.budget.release(self.id, 1, 0);
    }
}

pub(crate) struct Body<'a> {
    budget: &'a Budget,
    id: u64,
    bytes: u64,
}

impl Drop for Body<'_> {
    fn drop(&mut self) {
        if self.bytes != 0 {
            self.budget.release(self.id, 0, self.bytes);
        }
    }
}

#[cfg(test)]
impl Budget {
    pub(crate) fn usage(&self) -> (usize, u64) {
        let ledger = self.ledger.lock().unwrap();
        (ledger.total.requests, ledger.total.bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contributions_follow_remaining_bytes_in_either_order() {
        for reverse in [true, false] {
            let budget = Budget::new(3, 128);
            let a = budget.admit(1, 80).unwrap();
            let b = budget.admit(1, 100).unwrap();
            assert!(budget.admit(1, 0).is_none());
            let (first, last, left) = if reverse { (b, a, 80) } else { (a, b, 100) };
            assert_eq!(budget.ledger.lock().unwrap().total.bytes, 128);
            drop(first);
            assert_eq!(budget.ledger.lock().unwrap().total.bytes, left);
            drop(last);
            assert!(budget.ledger.lock().unwrap().clients.is_empty());
        }
    }

    #[test]
    fn body_pressure_alone_blocks_new_clients_until_bytes_return() {
        let budget = Budget::new(3, 128);
        let mut held = Vec::new();
        for id in 1..=4 {
            held.push(budget.admit(id, 513).unwrap());
            assert!(budget.admit(id, 0).is_none());
            if id < 4 {
                assert!(budget.admit(5, 0).is_some());
                assert!(budget.admit(5, 1).is_some());
            }
        }
        assert_eq!(budget.usage(), (4, 512));
        assert!(budget.admit(5, 0).is_none());
        let (count, body) = held.pop().unwrap();
        drop(body);
        assert_eq!(budget.usage(), (4, 384));
        assert!(budget.admit(5, 1).is_some());
        drop(count);
        drop(held);
        assert_eq!(budget.usage(), (0, 0));
    }

    #[test]
    fn four_clients_share_the_budget_and_children_retain_only_counts() {
        let budget = Budget::new(1, 128);
        let mut held: Vec<_> = (0..4).map(|id| budget.admit(id, 513).unwrap()).collect();
        assert!(budget.admit(5, 0).is_none());
        let (count, body) = held.pop().unwrap();
        drop(body);
        assert_eq!(budget.ledger.lock().unwrap().total.bytes, 384);
        assert!(budget.admit(5, 0).is_none());
        drop(count);
        assert!(budget.admit(5, 0).is_some());
        drop(held);
        assert!(budget.ledger.lock().unwrap().clients.is_empty());
    }
}
