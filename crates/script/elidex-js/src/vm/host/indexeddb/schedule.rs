//! Who takes the backend next, and which open request is decided next.
//!
//! The waiting is state of the entries themselves (`IdbTransactionState::seq`
//! and `start`, `IdbRequestState::open_step`), and the decisions are the pure
//! functions of [`elidex_indexeddb::scheduling`] over it: nothing here keeps a
//! queue, so nothing has to tell it that a transaction has finished.
//!
//! `#11-idb-writers-wait-across-databases`
//! VM defect: a deletion waits for every transaction created before it, those
//! of other databases included; §5.3 waits only for the requests and
//! connections of its own database.

#![cfg(feature = "engine")]

use std::collections::HashSet;

use elidex_indexeddb::scheduling::{
    next_occupant, open_step_heads, OccupantDesc, OccupantKind, OpenStepDesc, OpenStepStage,
    StartStage,
};
use elidex_indexeddb::IdbBackend;

use super::super::super::value::ObjectId;
use super::super::super::VmInner;
use super::super::pending_tasks::PendingTask;
use super::{factory, IdbTxnState, OpenStepKind};

impl VmInner {
    /// Decide the open requests that are first for their name (§5.1 and §5.3
    /// step 3), then let the next transaction or deletion reserve the backend
    /// and queue its task.
    ///
    /// Runs no script.  Called when something new may wait (`transaction()`,
    /// `open()`, `deleteDatabase()`) and at the end of every microtask
    /// checkpoint.  One pass is enough: whatever it decides leaves a task or a
    /// waiting transaction, and a checkpoint follows either.
    pub(crate) fn idb_schedule(&mut self) {
        let Some(backend) = self.idb_backend.clone() else {
            return;
        };
        let open_requests: Vec<ObjectId> = if self.idb_may_have_open_steps {
            self.idb_request_states
                .iter()
                .filter_map(|(id, st)| st.open_step.is_some().then_some(*id))
                .collect()
        } else {
            Vec::new()
        };
        self.idb_may_have_open_steps = !open_requests.is_empty();
        if !open_requests.is_empty() {
            // Ids first: a decision adds entries, and its allocations can
            // collect others.  A request not decided yet stays rooted.
            for request_id in self.open_heads(&open_requests) {
                factory::decide_open_head(self, &backend, request_id);
            }
        }
        self.reserve_backend(&open_requests);
    }

    fn open_heads(&self, open_requests: &[ObjectId]) -> Vec<ObjectId> {
        let (ids, steps): (Vec<ObjectId>, Vec<OpenStepDesc<'_>>) = open_requests
            .iter()
            .filter_map(|id| {
                let step = self.idb_request_states.get(id)?.open_step.as_ref()?;
                let desc = OpenStepDesc {
                    queue_seq: step.queue_seq,
                    name: step.kind.name(),
                    stage: step.stage,
                };
                Some((*id, desc))
            })
            .unzip();
        let upgrading: HashSet<&str> = self
            .idb_transaction_states
            .values()
            .filter(|t| t.upgrade_request.is_some() && t.state != IdbTxnState::Finished)
            .map(|t| t.db_name.as_str())
            .collect();
        open_step_heads(&steps, &upgrading)
            .into_iter()
            .map(|i| ids[i])
            .collect()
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
            let step = self.idb_request_states.get(id)?.open_step.as_ref()?;
            let (seq, start) = match step.stage {
                OpenStepStage::Queued => return None,
                OpenStepStage::AwaitingBackend { seq } => (seq, StartStage::Waiting),
                // It has the backend: its place in the order no longer matters.
                OpenStepStage::StepQueued => (step.queue_seq, StartStage::StartQueued),
            };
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
        } else if let Some(step) = self
            .idb_request_states
            .get_mut(&id)
            .and_then(|st| st.open_step.as_mut())
        {
            step.stage = OpenStepStage::StepQueued;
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

    /// Run the deletions that still wait, because their tasks will not run: a
    /// deletion that was asked for happens (§5.3 step 11).  VM-defined: neither
    /// the end of a bracket nor a backend swap is in the specification.
    ///
    /// Nothing holds the backend by now.  Script does not learn that the
    /// deletion happened: after an unbind the request is gone, and after a swap
    /// it fails with an `AbortError`.  A waiting open has written nothing.
    fn idb_run_waiting_deletions(&mut self, backend: &IdbBackend) {
        let mut deletions: Vec<(u64, ObjectId, String)> = self
            .idb_request_states
            .iter()
            .filter_map(|(id, st)| {
                let step = st.open_step.as_ref()?;
                match &step.kind {
                    OpenStepKind::Delete { name } => Some((step.queue_seq, *id, name.clone())),
                    OpenStepKind::Open { .. } => None,
                }
            })
            .collect();
        if deletions.is_empty() {
            return;
        }
        debug_assert!(
            backend.conn().is_autocommit(),
            "a deletion inside a transaction would be rolled back with it"
        );
        deletions.sort_unstable_by_key(|(queue_seq, ..)| *queue_seq);
        for (_, request_id, name) in deletions {
            // Nobody is left to tell of a failure; the backend has logged it.
            let _ = factory::delete_database(self, backend, request_id, &name);
        }
    }
}
