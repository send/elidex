//! Who takes the backend next.
//!
//! The waiting is state of the entries themselves (`IdbTransactionState::seq`
//! and `start`, `IdbRequestState::conn_queue`), and the decisions are the pure
//! functions of [`elidex_indexeddb::scheduling`] over it: nothing here keeps a
//! queue, so nothing has to tell it that a transaction has finished or that a
//! connection has closed.
//!
//! `#11-idb-writers-wait-across-databases`
//! VM defect: a deletion waits for every transaction that was created before it
//! was ready, those of other databases included; §5.3 waits only for the
//! requests and connections of its own database.

#![cfg(feature = "engine")]

use std::collections::HashSet;

use elidex_indexeddb::scheduling::{
    next_occupant, request_order, ConnQueueDesc, OccupantDesc, OccupantKind, StartStage,
};
use elidex_indexeddb::IdbBackend;

use super::super::super::value::ObjectId;
use super::super::super::VmInner;
use super::super::pending_tasks::PendingTask;
use super::conn_queue::{IdbConnQueueEntry, OpenRequestKind};
use super::{factory, IdbTxnState};

impl VmInner {
    /// Take the first request of each connection queue as far as it can go,
    /// then let the next transaction or deletion reserve the backend and queue
    /// its task.
    ///
    /// Runs no script.  Called when something new may wait (`transaction()`,
    /// `open()`, `deleteDatabase()`) and at the end of every microtask
    /// checkpoint, which follows everything that can end a wait.
    pub(crate) fn idb_schedule(&mut self) {
        let Some(backend) = self.idb_backend.clone() else {
            return;
        };
        let open_requests = self.conn_queue_requests();
        self.advance_conn_queues(&backend, &open_requests);
        self.reserve_backend(&open_requests);
    }

    /// The requests that have a `conn_queue`, in no order.
    ///
    /// One whose upgrade is running is found through its transaction.  Only if
    /// there are others does this look through all requests: every checkpoint
    /// calls it, and an upgrade often makes a great many requests.  So while a
    /// request is blocked, every checkpoint looks through all requests.
    pub(crate) fn conn_queue_requests(&mut self) -> Vec<ObjectId> {
        if self.idb_conn_queue_bound == 0 {
            return Vec::new();
        }
        // A set: the id of a request that is gone, which a finished transaction
        // can still name, may have been given to a new one.
        let upgrading: HashSet<ObjectId> = self
            .idb_transaction_states
            .values()
            .filter_map(|t| t.upgrade_request)
            .filter(|id| {
                let request = self.idb_request_states.get(id);
                request.is_some_and(|st| st.conn_queue.is_some())
            })
            .collect();
        if upgrading.len() >= self.idb_conn_queue_bound {
            return upgrading.into_iter().collect();
        }
        let all: Vec<ObjectId> = self
            .idb_request_states
            .iter()
            .filter_map(|(id, st)| st.conn_queue.is_some().then_some(*id))
            .collect();
        self.idb_conn_queue_bound = all.len();
        all
    }

    fn reserve_backend(&mut self, open_requests: &[ObjectId]) {
        let transactions = self.idb_transaction_states.iter().map(|(id, t)| {
            let desc = OccupantDesc {
                seq: t.seq,
                kind: OccupantKind::Transaction {
                    mode: t.mode,
                    db_name: &t.db_name,
                    scope: &t.scope,
                },
                start: t.start,
                finished: t.state == IdbTxnState::Finished,
            };
            (*id, desc)
        });
        let deletions = open_requests.iter().filter_map(|id| {
            let entry = self.idb_request_states.get(id)?.conn_queue.as_ref()?;
            let (seq, start) = entry.stage.occupant()?;
            let desc = OccupantDesc {
                seq,
                kind: OccupantKind::DeleteStep,
                start,
                finished: false,
            };
            Some((*id, desc))
        });
        let (ids, occupants): (Vec<ObjectId>, Vec<OccupantDesc<'_>>) =
            transactions.chain(deletions).unzip();
        let Some(next) = next_occupant(&occupants) else {
            return;
        };
        let id = ids[next];
        if let Some(t) = self.idb_transaction_states.get_mut(&id) {
            t.start = StartStage::StartQueued;
            self.queue_task(PendingTask::IdbStartTransaction { txn_id: id });
        } else if let Some(entry) = self
            .idb_request_states
            .get_mut(&id)
            .and_then(|st| st.conn_queue.as_mut())
        {
            entry.stage = entry.stage.reserved();
            self.queue_task(PendingTask::IdbDeleteStep { request_id: id });
        }
    }

    /// Stop using `backend` while requests may still wait on it: roll back the
    /// open transaction, then run the waiting deletions, which the rollback
    /// would otherwise undo.  The caller drops the requests next (unbind) or
    /// fails the pending ones with an `AbortError` (backend swap).
    pub(crate) fn idb_roll_back_and_delete(&mut self, backend: &IdbBackend) {
        for state in self.idb_transaction_states.values_mut() {
            if let Some(mut txn) = state.backend_txn.take() {
                let _ = txn.abort(backend.conn());
            }
        }
        self.idb_run_waiting_deletions(backend);
    }

    /// Run the deletions that still wait, for the backend or for connections to
    /// close, because their tasks will not run: a deletion that was asked for
    /// happens (§5.3 step 11).  VM-defined: neither the end of a bracket nor a
    /// backend swap is in the specification.
    ///
    /// Nothing holds the backend by now.  Script does not learn that the
    /// deletion happened: after an unbind the request is gone, and after a swap
    /// it fails with an `AbortError`.  A waiting open has written nothing.
    fn idb_run_waiting_deletions(&mut self, backend: &IdbBackend) {
        let (ids, entries): (Vec<ObjectId>, Vec<&IdbConnQueueEntry>) = self
            .idb_request_states
            .iter()
            .filter_map(|(id, st)| {
                let entry = st.conn_queue.as_ref()?;
                matches!(entry.kind, OpenRequestKind::Delete { .. }).then_some((*id, entry))
            })
            .unzip();
        let requests: Vec<ConnQueueDesc<'_>> = entries.iter().map(|e| e.desc()).collect();
        let deletions: Vec<(ObjectId, String, bool)> = request_order(&requests)
            .into_iter()
            .map(|i| {
                let entry = entries[i];
                let name = entry.kind.name().to_owned();
                (ids[i], name, entry.stage.has_notified())
            })
            .collect();
        if deletions.is_empty() {
            return;
        }
        debug_assert!(
            backend.conn().is_autocommit(),
            "a deletion inside a transaction would be rolled back with it"
        );
        for (request_id, name, notified) in deletions {
            // Nobody is left to tell of a failure; the backend has logged it.
            let deleted = elidex_indexeddb::database::delete_step(backend, &name);
            if let (Ok(Some(old_version)), false) = (deleted, notified) {
                factory::enqueue_versionchange(self, request_id, &name, old_version, None);
            }
        }
    }
}
