//! Broker-local scheduling. Ingress remains FIFO across all clients.
//! Worker turns rotate between trees and then clients, with FIFO order for ordinary starts.
//! A navigation slot selects the first root in the client’s separate root index.
use super::{FetchId, Request};
use crate::runtime::starts::{Candidate, Class, Permit, Starts};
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
    tree: u64,
    turn: Option<u64>,
    root_turn: Option<u64>,
    roots: BTreeMap<u64, FetchId>,
    body_bytes: u64,
    ordinary: usize,
    order: BTreeMap<u64, Pending>,
    by_id: HashMap<FetchId, u64>,
}

#[derive(Default)]
struct Rotation {
    order: BTreeMap<u64, u64>,
    trees: HashMap<u64, Tree>,
}

struct Tree {
    turn: u64,
    clients: BTreeMap<u64, u64>,
}

impl Rotation {
    fn add(&mut self, tree: u64, cid: u64, seq: u64) {
        let group = self.trees.entry(tree).or_insert_with(|| {
            self.order.insert(seq, tree);
            Tree {
                turn: seq,
                clients: BTreeMap::new(),
            }
        });
        group.clients.insert(seq, cid);
    }

    fn remove(&mut self, tree: u64, turn: Option<u64>) {
        let Some(turn) = turn else { return };
        let group = self.trees.get_mut(&tree).expect("scheduled tree");
        group.clients.remove(&turn);
        if group.clients.is_empty() {
            self.order.remove(&group.turn);
            self.trees.remove(&tree);
        }
    }

    fn advance(&mut self, tree: u64, seq: u64) {
        if let Some(group) = self.trees.get_mut(&tree) {
            self.order.remove(&group.turn);
            group.turn = seq;
            self.order.insert(seq, tree);
            let (turn, cid) = group.clients.pop_first().expect("scheduled client");
            group.clients.insert(seq, cid);
            debug_assert!(turn < seq);
        }
    }
}

/// Sequence numbers break ties without depending on client or fetch IDs.
/// Only the front of the chosen index consumes a turn. Expiry and cancellation can
/// remove a request from anywhere without scanning the other clients.
#[derive(Default)]
pub(super) struct Waiting {
    #[cfg(test)]
    pub before_root: Option<(Permit, Permit)>,
    next: u64,
    clients: HashMap<u64, ClientQueue>,
    ordinary: Rotation,
    navigation: Rotation,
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

    #[cfg(test)]
    pub fn push(&mut self, item: Pending) {
        self.enqueue(item.client, false, item);
    }

    pub fn enqueue(&mut self, tree: u64, root: bool, item: Pending) {
        let seq = self.next;
        self.next += 1;
        let q = self.clients.entry(item.client).or_default();
        if q.order.is_empty() {
            q.tree = tree;
            q.turn = Some(seq);
            self.ordinary.add(tree, item.client, seq);
        }
        if root {
            if q.roots.is_empty() {
                q.root_turn = Some(seq);
                self.navigation.add(tree, item.client, seq);
            }
            q.roots.insert(seq, item.id);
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
        if q.roots.remove(&seq).is_some() && q.roots.is_empty() {
            self.navigation.remove(q.tree, q.root_turn.take());
        }
        if q.order.is_empty() {
            self.ordinary.remove(q.tree, q.turn);
            self.clients.remove(&cid);
        }
        Some(item)
    }

    fn rotation(&self, class: Class) -> &Rotation {
        match class {
            Class::Ordinary => &self.ordinary,
            Class::Navigation => &self.navigation,
        }
    }

    pub fn eligible(&self, key: Candidate) -> bool {
        self.rotation(key.class).trees.contains_key(&key.tree)
    }

    #[cfg(test)]
    pub fn take_ready(
        &mut self,
        starts: &mut Starts,
        available: bool,
    ) -> Option<(Pending, Permit)> {
        self.scan(starts, available, &mut std::collections::HashSet::new())
    }

    pub fn scan(
        &mut self,
        starts: &mut Starts,
        available: bool,
        blocked: &mut std::collections::HashSet<Candidate>,
    ) -> Option<(Pending, Permit)> {
        #[cfg(test)]
        if !self.navigation.order.is_empty() {
            drop(self.before_root.take());
        }
        let permit = starts.choose(
            available.then_some(&self.ordinary.order),
            &self.navigation.order,
            blocked,
        )?;
        Some((self.take_turn(permit.candidate()), permit))
    }

    // Taking a candidate consumes both turns even if the subsequent
    // deadline, image lifetime or registration check fails.
    fn take_turn(&mut self, key: Candidate) -> Pending {
        let group = &self.rotation(key.class).trees[&key.tree];
        let cid = *group.clients.first_key_value().unwrap().1;
        let q = self.clients.get_mut(&cid).unwrap();
        let seq = self.next;
        self.next += 1;
        let id = match key.class {
            Class::Ordinary => {
                self.ordinary.advance(key.tree, seq);
                q.turn = Some(seq);
                q.order.first_key_value().unwrap().1.id
            }
            Class::Navigation => {
                self.navigation.advance(key.tree, seq);
                q.root_turn = Some(seq);
                *q.roots.first_key_value().unwrap().1
            }
        };
        self.remove(cid, id).expect("scheduled request")
    }

    #[cfg(test)]
    pub fn pop(&mut self) -> Option<Pending> {
        let tree = *self.ordinary.order.first_key_value()?.1;
        Some(self.take_turn(Candidate {
            tree,
            class: Class::Ordinary,
        }))
    }

    pub fn pause(&mut self, cid: u64) {
        if let Some(q) = self.clients.get_mut(&cid) {
            self.ordinary.remove(q.tree, q.turn.take());
        }
    }

    pub fn resume(&mut self, cid: u64) {
        if let Some(q) = self.clients.get_mut(&cid).filter(|q| q.turn.is_none()) {
            q.turn = Some(self.next);
            self.ordinary.add(q.tree, cid, self.next);
            self.next += 1;
        }
    }

    pub fn discard(&mut self, cid: u64) -> Vec<FetchId> {
        let mut ids = Vec::new();
        if let Some(q) = self.clients.remove(&cid) {
            self.ordinary.remove(q.tree, q.turn);
            self.navigation.remove(q.tree, q.root_turn);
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
