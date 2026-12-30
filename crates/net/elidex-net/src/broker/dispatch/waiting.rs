//! Broker-local scheduling. Ingress remains FIFO across all clients.
//! Worker turns rotate between clients, with FIFO order within a client.
use super::{FetchId, Request};
use std::collections::{BTreeMap, HashMap};
use std::time::{Duration, Instant};

pub(super) struct Pending {
    pub image: Option<crate::broker::admission::ImageStart>,
    pub blocking: Option<super::super::cancel::Blocking>,
    pub charge: Option<(
        crate::runtime::budget::Count<'static>,
        crate::runtime::budget::Body<'static>,
    )>,
    pub client: u64,
    pub id: FetchId,
    pub request: Request,
    pub deadline: Option<Instant>,
}

impl Pending {
    fn reserved(&self) -> bool {
        self.charge
            .as_ref()
            .is_some_and(|(count, _)| count.reserved())
    }
}

#[derive(Default)]
struct ClientQueue {
    turn: Option<u64>,
    body_bytes: u64,
    ordinary: usize,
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
            .is_some_and(|q| q.ordinary >= REQUESTS || q.body_bytes >= BODY_BYTES)
    }

    pub fn push(&mut self, item: Pending) {
        let seq = self.next;
        self.next += 1;
        let q = self.clients.entry(item.client).or_default();
        if q.order.is_empty() {
            q.turn = Some(seq);
            self.turns.insert(seq, item.client);
        }
        if let Some(at) = item.deadline {
            self.deadlines.insert((at, seq), (item.client, item.id));
        }
        if !item.reserved() {
            q.ordinary += 1;
            q.body_bytes += item.request.body.len() as u64;
        }
        q.by_id.insert(item.id, seq);
        q.order.insert(seq, item);
    }

    pub fn remove(&mut self, cid: u64, id: FetchId) -> Option<Pending> {
        let q = self.clients.get_mut(&cid)?;
        let seq = q.by_id.remove(&id)?;
        let item = q.order.remove(&seq).expect("indexed request");
        if !item.reserved() {
            q.ordinary -= 1;
            q.body_bytes -= item.request.body.len() as u64;
        }
        if let Some(at) = item.deadline {
            self.deadlines.remove(&(at, seq));
        }
        if q.order.is_empty() {
            if let Some(turn) = q.turn {
                self.turns.remove(&turn);
            }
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
            q.turn = Some(self.next);
            self.turns.insert(self.next, cid);
            self.next += 1;
        }
        Some(item)
    }

    pub fn pause(&mut self, cid: u64) {
        if let Some(turn) = self.clients.get_mut(&cid).and_then(|q| q.turn.take()) {
            self.turns.remove(&turn);
        }
    }

    pub fn resume(&mut self, cid: u64) {
        if let Some(q) = self.clients.get_mut(&cid).filter(|q| q.turn.is_none()) {
            q.turn = Some(self.next);
            self.turns.insert(self.next, cid);
            self.next += 1;
        }
    }

    pub fn discard(&mut self, cid: u64) -> Vec<FetchId> {
        let mut ids = Vec::new();
        if let Some(q) = self.clients.remove(&cid) {
            if let Some(turn) = q.turn {
                self.turns.remove(&turn);
            }
            for (seq, item) in q.order {
                if let Some(tx) = item.blocking {
                    let _ = tx.try_send(Err("aborted".into()));
                } else {
                    ids.push(item.id);
                }
                if let Some(at) = item.deadline {
                    self.deadlines.remove(&(at, seq));
                }
            }
        }
        ids
    }

    #[cfg(test)]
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
