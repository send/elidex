//! Each arrival keeps its place until it checks out a sender or a dial slot.
//! Only the oldest normal request for each credentials flag and the oldest
//! fresh request compete. A request waiting only for a stream cannot block
//! a dial for another key.
use super::{
    ConnectionPool, Driver, OriginKey, OriginPool, PooledConnection, SpeculativeSlotGuard,
    WaitBudget,
};
use crate::error::{NetError, NetErrorKind};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use tokio::sync::{Notify, SemaphorePermit};

const FRESH: usize = 2;

#[derive(Default)]
pub(super) struct Queue {
    next: u64,
    #[cfg(test)]
    pub(super) examined: std::cell::Cell<usize>,
    order: BTreeMap<u64, Arc<Notify>>,
    index: [BTreeSet<u64>; 3],
}

impl Queue {
    pub(super) fn is_empty(&self) -> bool {
        self.order.is_empty()
    }

    fn insert(&mut self, kind: usize, wake: Arc<Notify>) -> u64 {
        let id = self.next;
        self.next += 1;
        self.order.insert(id, wake);
        self.index[kind].insert(id);
        id
    }

    fn remove(&mut self, kind: usize, id: u64) {
        self.index[kind].remove(&id);
        self.order.remove(&id);
    }

    pub(super) fn changed(&self) {
        for id in self.index.iter().filter_map(BTreeSet::first) {
            self.order[id].notify_one();
        }
    }
}

impl OriginPool {
    // Fetch §2.6: new connections skip reuse. A full HTTP/2 sender
    // can still be bypassed by an idle, matching HTTP/1 connection.
    fn oldest_h1(&self) -> Option<u64> {
        self.wait
            .index
            .iter()
            .enumerate()
            .filter_map(|(kind, ids)| {
                let id = *ids.first()?;
                #[cfg(test)]
                self.wait.examined.set(self.wait.examined.get() + 1);
                if kind == FRESH
                    || (self.h2_sender[kind].is_none() && self.opening[kind].is_empty())
                    || self
                        .idle_h1
                        .iter()
                        .any(|c| usize::from(c.credentials) == kind)
                {
                    Some(id)
                } else {
                    None
                }
            })
            .min()
    }
}

struct Ticket<'a> {
    pool: &'a ConnectionPool,
    key: &'a OriginKey,
    kind: usize,
    id: u64,
    queued: bool,
}

impl Drop for Ticket<'_> {
    fn drop(&mut self) {
        if self.queued {
            self.pool
                .update(self.key, |origin| origin.wait.remove(self.kind, self.id));
        }
    }
}

enum Choice {
    Reuse(PooledConnection),
    Dial,
    Wait,
    Permit,
}

impl Ticket<'_> {
    fn choose(
        &self,
        origin: &mut OriginPool,
        permit: bool,
        budget: &WaitBudget,
    ) -> Result<Choice, NetError> {
        if origin.wait.index[self.kind].first() != Some(&self.id) {
            return Ok(Choice::Wait);
        }
        if self.kind != FRESH {
            if let Some(h2) = &origin.h2_sender[self.kind] {
                budget.check()?;
                if h2.flow.reserve() {
                    return Ok(Choice::Reuse(PooledConnection::H2(h2.clone())));
                }
            }
        }
        let first = origin.oldest_h1() == Some(self.id);
        // Reserve the last slot for the oldest dial, even if it is
        // waiting for a global permit. A spare idle sender is independent.
        if !first && origin.active_h1 + 1 >= self.pool.max_per_origin {
            return Ok(Choice::Wait);
        }
        if self.kind != FRESH {
            if let Some(i) = origin
                .idle_h1
                .iter()
                .rposition(|c| usize::from(c.credentials) == self.kind)
            {
                budget.check()?;
                origin.active_h1 += 1;
                return Ok(Choice::Reuse(PooledConnection::H1(
                    origin.idle_h1.remove(i).connection,
                )));
            }
        }
        if !first {
            return Ok(Choice::Wait);
        }
        if self.pool.global_semaphore.is_closed() {
            return Ok(Choice::Permit);
        }
        if origin.active_h1 >= self.pool.max_per_origin {
            return Ok(Choice::Wait);
        }
        if !permit {
            return Ok(Choice::Permit);
        }
        budget.check()?;
        if origin.active_h1 + origin.idle_h1.len() >= self.pool.max_per_origin {
            origin.idle_h1.remove(0);
        }
        origin.active_h1 += 1;
        Ok(Choice::Dial)
    }
}

impl ConnectionPool {
    pub(super) fn update(&self, key: &OriginKey, change: impl FnOnce(&mut OriginPool)) {
        let mut pools = self
            .pools
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(origin) = pools.get_mut(key) {
            change(origin);
            origin.wait.changed();
            if origin.unused() {
                pools.remove(key);
            }
        }
    }

    fn queue_ticket<'a>(
        &'a self,
        key: &'a OriginKey,
        kind: usize,
        wake: Arc<Notify>,
    ) -> Ticket<'a> {
        let id = self
            .pools
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .entry(key.clone())
            .or_insert_with(OriginPool::new)
            .wait
            .insert(kind, wake);
        Ticket {
            pool: self,
            key,
            kind,
            id,
            queued: true,
        }
    }

    pub(super) async fn checkout(
        &self,
        key: &OriginKey,
        credentials: bool,
        fresh: bool,
        budget: &mut WaitBudget,
    ) -> Result<(PooledConnection, bool), NetError> {
        let kind = if fresh {
            FRESH
        } else {
            usize::from(credentials)
        };
        let wake = Arc::new(Notify::new());
        let mut ticket = self.queue_ticket(key, kind, wake.clone());
        let mut permit = None;
        let mut acquiring = None;
        loop {
            let notified = wake.notified();
            let (choice, mut changes) = {
                let mut pools = self
                    .pools
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                let origin = pools.get_mut(key).expect("queued origin");
                let changes =
                    if kind != FRESH && origin.wait.index[kind].first() == Some(&ticket.id) {
                        origin.h2_sender[kind].as_ref().map(|h| h.flow.subscribe())
                    } else {
                        None
                    };
                origin.evict_stale();
                budget.check()?;
                let choice = ticket.choose(origin, permit.is_some(), budget)?;
                if matches!(choice, Choice::Reuse(_) | Choice::Dial) {
                    origin.wait.remove(kind, ticket.id);
                    ticket.queued = false;
                    origin.wait.changed();
                }
                (choice, changes)
            };
            match choice {
                Choice::Reuse(conn) => return Ok((conn, true)),
                Choice::Dial => {
                    let slot = SpeculativeSlotGuard::new(self, key.clone());
                    budget.leave()?;
                    return self
                        .create_connection(
                            key,
                            credentials,
                            slot,
                            permit.take().expect("dial permit"),
                            budget,
                        )
                        .await
                        .map(|conn| (conn, false));
                }
                Choice::Wait => {
                    drop(permit.take());
                    acquiring = None;
                    budget.start()?;
                    tokio::select! {
                        error = budget.timer() => return Err(error),
                        () = notified => {},
                        () = async {
                            if let Some(rx) = &mut changes {
                                let _ = rx.changed().await;
                            }
                        }, if changes.is_some() => {}
                    }
                }
                Choice::Permit => {
                    // An immediately available permit is not a blocked interval.
                    if acquiring.is_none() && budget.transfer_end().is_some() {
                        if let Ok(available) = self.global_semaphore.try_acquire() {
                            permit = Some(available);
                            continue;
                        }
                    }
                    let request =
                        acquiring.get_or_insert_with(|| Box::pin(self.global_semaphore.acquire()));
                    budget.start()?;
                    tokio::select! {
                        error = budget.timer() => return Err(error),
                        () = notified => {},
                        result = request => {
                            permit = Some(result.map_err(|_| {
                                NetError::new(NetErrorKind::Other, "new connections disabled")
                            })?);
                            acquiring = None;
                        }
                    }
                }
            }
        }
    }
}

/// A newly negotiated HTTP/2 connection owns neither dial permit while
/// waiting for its first stream. Only its own entry is removed on drop.
pub(super) struct Opening<'a> {
    pool: &'a ConnectionPool,
    key: &'a OriginKey,
    kind: usize,
    id: Arc<Driver>,
}

impl<'a> Opening<'a> {
    pub(super) fn begin(
        pool: &'a ConnectionPool,
        key: &'a OriginKey,
        credentials: bool,
        id: Arc<Driver>,
        slot: &mut SpeculativeSlotGuard<'_>,
        permit: SemaphorePermit<'_>,
    ) -> Self {
        let kind = usize::from(credentials);
        pool.update(key, |origin| {
            origin.opening[kind].push(id.clone());
            origin.release_slot();
            slot.disarm();
        });
        drop(permit);
        Self {
            pool,
            key,
            kind,
            id,
        }
    }
}

impl Drop for Opening<'_> {
    fn drop(&mut self) {
        self.pool.update(self.key, |origin| {
            origin.opening[self.kind].retain(|id| !Arc::ptr_eq(id, &self.id));
        });
    }
}

#[cfg(test)]
impl ConnectionPool {
    pub(crate) fn waiting(&self) -> usize {
        self.pools
            .lock()
            .unwrap()
            .values()
            .map(|o| o.wait.order.len())
            .sum()
    }
}
