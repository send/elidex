//! Fetch admission and start deadlines on the broker thread.

use super::{FetchEvent, NetworkProcessState, Pending};
use crate::broker::FetchFailure;
use crate::NetClient;
use std::sync::Arc;
use std::time::Instant;

impl NetworkProcessState {
    pub(super) fn enqueue(
        &mut self,
        mut item: Pending,
        navigation: Option<crate::broker::RootNavigation>,
        client: &Arc<NetClient>,
    ) {
        let key = (item.client, item.id);
        if self.waiting.contains(item.client, item.id)
            || self
                .cancel_tokens
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .contains_key(&key)
        {
            tracing::warn!(?key, "discarding duplicate fetch admission");
            return;
        }
        // Reclaim expired entries first. A missed start deadline takes
        // precedence over queue pressure, even for a new arrival.
        let now = Instant::now();
        self.expire_waiting(now);
        if item.deadline.is_some_and(|deadline| now >= deadline) {
            self.not_started(&item);
            return;
        }
        let id = item.client;
        let tree = self.clients[&id].work.tree;
        let root = navigation.is_some_and(|key| key.permits(tree));
        item.charge = crate::runtime::budget::PROCESS.admit_request(
            id,
            tree,
            &item.request,
            self.waiting.full(id),
            root,
        );
        if item.charge.is_none() {
            self.fail_fetch(
                id,
                item.id,
                FetchFailure::Network("too many concurrent fetches".into()),
                item.blocking.as_ref(),
            );
            return;
        }
        self.waiting.enqueue(tree, root, item);
        if self.clients[&id].started >= self.max_concurrent_fetches {
            self.waiting.pause(id);
        }
        self.start_waiting_fetches(client);
    }

    pub(super) fn not_started(&self, item: &Pending) {
        if let Some(tx) = &item.blocking {
            let _ = tx.try_send(Err("fetch timeout (30s)".into()));
            return;
        }
        if let Some(events) = self.subscribers.get(&item.client) {
            let _ = events.send(FetchEvent::NotStarted(item.id));
        }
    }

    // The broker processes retirement, cancellation and expiry in order.
    // A cancel processed before the sweep wins even after the deadline.
    pub(super) fn expire_waiting(&mut self, now: Instant) {
        while let Some(item) = self.waiting.expired(now) {
            self.not_started(&item);
            self.withdraw_ineligible();
        }
    }
}
