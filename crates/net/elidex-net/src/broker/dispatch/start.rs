//! Fetch start and worker handoff.

use super::{FetchEvent, NetClient, NetworkProcessState, Operation, Pending};
use crate::broker::cancel::{CancelMapEntryGuard, Reply, Running};
use std::sync::Arc;
use std::time::Instant;

impl NetworkProcessState {
    pub(super) fn release_start(&mut self, id: u64) {
        self.active_workers -= 1;
        if let Some(client) = self.clients.get_mut(&id) {
            let was_full = client.started == self.max_concurrent_fetches;
            client.started -= 1;
            if was_full {
                self.waiting.resume(id);
            }
        }
    }

    pub(super) fn start_waiting_fetches(&mut self, client: &Arc<NetClient>) {
        self.expire_waiting(Instant::now());
        while self.active_workers < self.broker_limit {
            let Some(mut item) = self.waiting.pop() else {
                break;
            };
            let at = Instant::now();
            if item.deadline.is_some_and(|deadline| at >= deadline)
                || item
                    .image
                    .as_ref()
                    .is_some_and(super::super::admission::ImageStart::expired)
            {
                self.not_started(&item);
                continue;
            }
            let Some((cancel, batch)) = self.clients.get(&item.client).and_then(|c| {
                c.work.start_with(Operation::Fetch(item.id), || {
                    self.subscribers
                        .get(&item.client)?
                        .stage(FetchEvent::Started(item.id, at))
                        .ok()
                        .flatten()
                })
            }) else {
                self.fail_fetch(
                    item.client,
                    item.id,
                    super::super::FetchFailure::Retired,
                    item.blocking.as_ref(),
                );
                continue;
            };
            let registered = self.clients.get_mut(&item.client).expect("live client");
            registered.started += 1;
            if registered.started == self.max_concurrent_fetches {
                self.waiting.pause(item.client);
            }
            self.active_workers += 1;
            self.parents += 1;
            let _ = super::super::outbox::flush(batch);
            self.cancel_tokens
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .insert(
                    (item.client, item.id),
                    Running {
                        token: cancel.clone(),
                        blocking: item.blocking.take(),
                    },
                );
            self.spawn_fetch_worker(item, at, cancel, Arc::clone(client));
        }
    }

    fn spawn_fetch_worker(
        &self,
        item: Pending,
        at: Instant,
        cancel: crate::CancelHandle,
        client: Arc<NetClient>,
    ) {
        let Pending {
            client: cid,
            id: fetch_id,
            request,
            image,
            charge,
            ..
        } = item;
        let (count, body) = charge.expect("admitted request");
        let reply = match self.subscribers.get(&cid) {
            Some(events) => Reply::Subscriber(Arc::downgrade(events)),
            None => Reply::Renderer(self.clients[&cid].response_tx.clone()),
        };
        let upload = match &reply {
            Reply::Renderer(output) => output.observe(fetch_id, &cancel),
            Reply::Subscriber(_) => None,
        };
        let guard = CancelMapEntryGuard {
            work: self.clients[&cid].work.clone(),
            token: cancel,
            map: Arc::clone(&self.cancel_tokens),
            key: (cid, fetch_id),
            body: Some(body),
            slot: Some(Arc::new(crate::runtime::Reservation {
                count: Some(count),
                released: self.released_tx.clone(),
                #[cfg(test)]
                probe: self.probe.clone(),
            })),
            done: self.worker_done_tx.clone(),
            reply,
            result: None,
        };
        self.runtime.spawn(async move {
            let mut worker = guard;
            worker.result = Some(
                crate::runtime::scoped(
                    worker.slot.clone(),
                    client.send_assigned(
                        request,
                        Some(&worker.token),
                        image.is_some().then_some(at),
                        upload.as_ref(),
                    ),
                )
                .await
                .map_err(|error| format!("{error:#}")),
            );
        });
    }
}
