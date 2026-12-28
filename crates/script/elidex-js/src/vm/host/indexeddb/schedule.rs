//! Who takes the backend next.
//!
//! The waiting is state of the entries themselves (`IdbTransactionState::seq`
//! and `start`, `IdbRequestState::conn_queue`), and the decisions are the pure
//! functions of [`elidex_indexeddb::scheduling`] over it.  [`IdbUnfinished`] only
//! says which entries to look at: a walk drops those that are through, so nothing
//! has to tell it that a transaction has finished or that a connection has closed.
//!
//! `#11-idb-writers-wait-across-databases`
//! VM defect: a deletion waits for every transaction that was created before it
//! was ready, those of other databases included; §5.3 waits only for the
//! requests and connections of its own database.

#![cfg(feature = "engine")]

use elidex_indexeddb::scheduling::{
    next_occupant, request_order, ConnQueueDesc, OccupantDesc, OccupantKind, StartStage,
};
use elidex_indexeddb::IdbBackend;

use super::super::super::value::ObjectId;
use super::super::super::VmInner;
use super::super::pending_tasks::PendingTask;
use super::conn_queue::{IdbConnQueueEntry, OpenRequestKind};
use super::{factory, IdbTransactionState, IdbTxnState};

/// The transactions, open requests and connections that a checkpoint looks at.
/// Their tables also hold the finished ones, for as long as script has the
/// wrapper.
///
/// An id enters with its row or its `conn_queue`, and leaves in the walk that
/// finds it through; so each list can name some that are through already, and
/// who reads it still asks the row.
///
/// GC contract: the transactions and requests that are not through are roots
/// (`gc/roots.rs`).  A connection is none: one that nothing else keeps is
/// collected, which closes it (§4.4).  The prune drops the ids of collected
/// objects, which can be given out again.
#[derive(Debug, Default)]
pub(crate) struct IdbUnfinished {
    /// The transactions that are not settled
    /// ([`IdbTransactionState::is_settled`]).
    pub(crate) transactions: Vec<ObjectId>,
    /// The requests with an `IdbRequestState::conn_queue`.
    pub(crate) open_requests: Vec<ObjectId>,
    /// The connections that are not closed (§5.2 step 3).
    pub(crate) connections: Vec<ObjectId>,
}

impl IdbUnfinished {
    /// Forget all, together with the rows.
    pub(crate) fn clear(&mut self) {
        self.transactions.clear();
        self.open_requests.clear();
        self.connections.clear();
    }

    /// Keep the ids for which `live` holds.
    pub(crate) fn retain_live(&mut self, live: impl Fn(ObjectId) -> bool) {
        self.transactions.retain(|id| live(*id));
        self.open_requests.retain(|id| live(*id));
        self.connections.retain(|id| live(*id));
    }
}

impl VmInner {
    /// Add the state of the new transaction `id`.
    pub(crate) fn insert_idb_transaction(&mut self, id: ObjectId, state: IdbTransactionState) {
        self.idb_transaction_states.insert(id, state);
        self.idb_unfinished.transactions.push(id);
    }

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
    pub(crate) fn conn_queue_requests(&mut self) -> Vec<ObjectId> {
        let requests = &self.idb_request_states;
        let waiting = &mut self.idb_unfinished.open_requests;
        waiting.retain(|id| requests.get(id).is_some_and(|st| st.conn_queue.is_some()));
        waiting.clone()
    }

    /// Have the next checkpoint look at the connection queues, if a request waits
    /// in one: a collection has closed a connection (§4.4), and no checkpoint may
    /// be due.  Allocates nothing on the VM heap.
    pub(crate) fn idb_recheck_queues(&mut self) {
        let queued = |t: &PendingTask| matches!(t, PendingTask::IdbRecheckQueues);
        if !self.idb_unfinished.open_requests.is_empty() && !self.pending_tasks.iter().any(queued) {
            self.queue_task(PendingTask::IdbRecheckQueues);
        }
    }

    fn reserve_backend(&mut self, open_requests: &[ObjectId]) {
        let states = &self.idb_transaction_states;
        let unfinished = &mut self.idb_unfinished.transactions;
        unfinished.retain(|id| states.get(id).is_some_and(|t| !t.is_settled()));
        let transactions = unfinished.iter().filter_map(|id| {
            let t = states.get(id)?;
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
            Some((*id, desc))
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
    /// would otherwise undo.  The caller drops the requests next (end of the
    /// document) or fails the pending ones with an `AbortError` (backend swap).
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
    /// happens (§5.3 step 11).  VM-defined: the specification does not say what
    /// the end of the document does to a deletion that waits, and has no backend
    /// swap.
    ///
    /// Nothing holds the backend by now.  Script does not learn that the
    /// deletion happened: at the end of the document no task runs, and after a
    /// swap the request fails with an `AbortError`.  A waiting open has written
    /// nothing.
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
