//! Broker-local scheduling. Ingress remains FIFO across all clients.
//! Worker turns rotate between clients, with FIFO order within a client.
use super::{FetchId, Request};
use std::collections::{BTreeMap, HashMap};
use std::time::{Duration, Instant};

pub(super) struct Pending {
    pub client: u64,
    pub id: FetchId,
    pub request: Request,
    pub deadline: Option<Instant>,
}

#[derive(Default)]
struct ClientQueue {
    turn: u64,
    body_bytes: u64,
    order: BTreeMap<u64, Pending>,
    by_id: HashMap<FetchId, u64>,
}

/// Sequence numbers break ties without depending on client or fetch IDs.
/// Only the front request consumes a turn. Expiry and cancellation can
/// remove a request from anywhere without scanning the other clients.
#[derive(Default)]
pub(super) struct Waiting {
    next: u64,
    clients: HashMap<u64, ClientQueue>,
    turns: BTreeMap<u64, u64>,
    deadlines: BTreeMap<(Instant, u64), (u64, FetchId)>,
}

impl Waiting {
    pub fn contains(&self, cid: u64, id: FetchId) -> bool {
        self.clients
            .get(&cid)
            .is_some_and(|q| q.by_id.contains_key(&id))
    }

    /// Check existing pressure before adding the next request. Even a
    /// body larger than the threshold can enter an empty queue.
    pub fn full(&self, cid: u64) -> bool {
        const REQUESTS: usize = 1024;
        const BODY_BYTES: u64 = 64 * 1024 * 1024;
        self.clients
            .get(&cid)
            .is_some_and(|q| q.order.len() >= REQUESTS || q.body_bytes >= BODY_BYTES)
    }

    pub fn push(&mut self, item: Pending) {
        let seq = self.next;
        self.next += 1;
        let q = self.clients.entry(item.client).or_default();
        if q.order.is_empty() {
            q.turn = seq;
            self.turns.insert(seq, item.client);
        }
        if let Some(at) = item.deadline {
            self.deadlines.insert((at, seq), (item.client, item.id));
        }
        q.body_bytes += item.request.body.len() as u64;
        q.by_id.insert(item.id, seq);
        q.order.insert(seq, item);
    }

    pub fn remove(&mut self, cid: u64, id: FetchId) -> Option<Pending> {
        let q = self.clients.get_mut(&cid)?;
        let seq = q.by_id.remove(&id)?;
        let item = q.order.remove(&seq).expect("indexed request");
        q.body_bytes -= item.request.body.len() as u64;
        if let Some(at) = item.deadline {
            self.deadlines.remove(&(at, seq));
        }
        if q.order.is_empty() {
            self.turns.remove(&q.turn);
            self.clients.remove(&cid);
        }
        Some(item)
    }

    pub fn pop(&mut self) -> Option<Pending> {
        let (&turn, &cid) = self.turns.first_key_value()?;
        let id = self.clients[&cid].order.first_key_value()?.1.id;
        let item = self.remove(cid, id)?;
        if let Some(q) = self.clients.get_mut(&cid) {
            self.turns.remove(&turn);
            q.turn = self.next;
            self.next += 1;
            self.turns.insert(q.turn, cid);
        }
        Some(item)
    }

    pub fn discard(&mut self, cid: u64) {
        if let Some(q) = self.clients.remove(&cid) {
            self.turns.remove(&q.turn);
            for (seq, item) in q.order {
                if let Some(at) = item.deadline {
                    self.deadlines.remove(&(at, seq));
                }
            }
        }
    }

    pub fn ids(&self, cid: u64) -> impl Iterator<Item = FetchId> + '_ {
        self.clients
            .get(&cid)
            .into_iter()
            .flat_map(|q| q.order.values().map(|p| p.id))
    }

    pub fn delay(&self, now: Instant) -> Duration {
        let cleanup = Duration::from_secs(1);
        self.deadlines
            .first_key_value()
            .map_or(cleanup, |(&(at, _), _)| {
                at.saturating_duration_since(now).min(cleanup)
            })
    }

    pub fn expired(&mut self, now: Instant) -> Option<Pending> {
        let (&(at, _), &(cid, id)) = self.deadlines.first_key_value()?;
        if at > now {
            return None;
        }
        self.remove(cid, id)
    }

    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.clients.values().map(|q| q.order.len()).sum()
    }

    #[cfg(test)]
    pub fn is_empty(&self) -> bool {
        self.clients.is_empty()
    }
}
