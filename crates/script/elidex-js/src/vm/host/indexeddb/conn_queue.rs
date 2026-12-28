//! The connection queues (IndexedDB §2.8.2): the open requests of one database,
//! opens and deletions, are processed one at a time, and those that change the
//! database wait until the other connections to it have closed (§5.1 step 10,
//! §5.3 steps 5 to 9).
//!
//! A queue is the requests of one name with an `IdbRequestState::conn_queue`.
//! Here the facts about its first request are collected and the actions carried
//! out; which request is the first, and how it goes on, is decided by
//! [`elidex_indexeddb::scheduling`].

#![cfg(feature = "engine")]

use std::collections::HashSet;

use elidex_indexeddb::scheduling::{
    conn_queue_heads, ConnFact, ConnQueueAction, ConnQueueDesc, ConnQueueFacts, ConnQueueStage,
    ConnQueueTask, FactsNeeded, OpenConnections,
};
use elidex_indexeddb::{HeadDecision, IdbBackend, IdbDatabaseHandle};

use super::super::super::value::{JsValue, ObjectId};
use super::super::super::VmInner;
use super::super::pending_tasks::PendingTask;
use super::{database, factory, request, value, DeferredOutcome, IdbTransactionState, IdbTxnState};

/// The place of an open request (§2.8.1) in its connection queue.
#[derive(Debug)]
pub(crate) struct IdbConnQueueEntry {
    /// Order in which the requests were made.
    pub(crate) queue_seq: u64,
    pub(crate) kind: OpenRequestKind,
    /// What the backend said when the request became the first of its queue.
    pub(crate) decision: Option<HeadDecision>,
    pub(crate) stage: ConnQueueStage,
}

impl IdbConnQueueEntry {
    pub(super) fn desc(&self) -> ConnQueueDesc<'_> {
        ConnQueueDesc {
            queue_seq: self.queue_seq,
            name: self.kind.name(),
        }
    }
}

#[derive(Debug)]
pub(crate) enum OpenRequestKind {
    Open { name: String, version: Option<u64> },
    Delete { name: String },
}

impl OpenRequestKind {
    pub(crate) fn name(&self) -> &str {
        match self {
            Self::Open { name, .. } | Self::Delete { name } => name,
        }
    }

    /// Reads the backend, so it need not wait for the transaction that holds it:
    /// no other transaction, and no other name's upgrade, writes what this
    /// reads.
    fn decide(&self, backend: &IdbBackend) -> HeadDecision {
        match self {
            Self::Open { name, version } => HeadDecision::for_open(backend, name, *version),
            Self::Delete { name } => HeadDecision::for_deletion(backend, name),
        }
    }
}

impl VmInner {
    /// Take the first request of each queue as far as it can go, and the next
    /// one when that is processed.  `requests` are all that are in a queue.
    pub(super) fn advance_conn_queues(&mut self, backend: &IdbBackend, requests: &[ObjectId]) {
        loop {
            let mut progressed = false;
            // Ids first: an action adds entries, and its allocations can
            // collect others.  A request in a queue is a root.
            for request_id in self.conn_queue_heads(requests) {
                progressed |= advance_head(self, backend, request_id);
            }
            if !progressed {
                return;
            }
        }
    }

    fn conn_queue_heads(&self, requests: &[ObjectId]) -> Vec<ObjectId> {
        let (ids, queued): (Vec<ObjectId>, Vec<ConnQueueDesc<'_>>) = requests
            .iter()
            .filter_map(|id| {
                let entry = self.idb_request_states.get(id)?.conn_queue.as_ref()?;
                Some((*id, entry.desc()))
            })
            .unzip();
        conn_queue_heads(&queued)
            .into_iter()
            .map(|i| ids[i])
            .collect()
    }

    /// The transactions that are not settled, and maybe some that are.
    fn unfinished_transactions(&self) -> impl Iterator<Item = &IdbTransactionState> {
        let ids = self.idb_unfinished.transactions.iter();
        ids.filter_map(|id| self.idb_transaction_states.get(id))
    }

    /// The connections to `db_name` that are not closed, in the order in which
    /// they get their events, with what decides whether each still blocks.  One
    /// without an entry is closed: it was collected (§4.4), or its document or
    /// backend is gone.
    pub(in crate::vm) fn connections_to(
        &mut self,
        db_name: &str,
    ) -> (Vec<ObjectId>, Vec<ConnFact>) {
        let in_use: HashSet<ObjectId> = self
            .unfinished_transactions()
            .filter(|t| t.state != IdbTxnState::Finished)
            .filter_map(|t| t.db)
            .collect();
        let rows = &self.idb_database_states;
        let listed = &mut self.idb_unfinished.connections;
        // VM-defined: the specification gives the events no order.  By id, which
        // is not the order of creation: a collected object's id is given out again.
        listed.sort_unstable_by_key(|id| id.0);
        let mut ids = Vec::with_capacity(listed.len());
        let mut facts = Vec::with_capacity(listed.len());
        // A closed one stays closed: `transaction()` refuses it.
        listed.retain(|id| {
            let Some(row) = rows.get(id) else {
                return false;
            };
            let fact = ConnFact {
                close_pending: row.closed,
                has_unfinished_txn: in_use.contains(id),
            };
            let open = !fact.is_closed();
            if open && row.db_name == db_name {
                ids.push(*id);
                facts.push(fact);
            }
            open
        });
        (ids, facts)
    }

    /// Whether an upgrade still owes `request_id` its outcome.
    fn has_running_upgrade(&self, request_id: ObjectId) -> bool {
        self.unfinished_transactions()
            .any(|t| t.upgrade_request == Some(request_id))
    }

    /// The close pending flag of a connection (§5.2 step 1); true for one that is
    /// gone.
    pub(in crate::vm) fn idb_close_pending(&self, db: ObjectId) -> bool {
        self.idb_database_states.get(&db).is_none_or(|st| st.closed)
    }

    /// The entry of `request_id` if `task`, which has been queued for it, still
    /// applies.  It does not after a backend swap.
    pub(super) fn conn_queue_entry_for(
        &self,
        request_id: ObjectId,
        task: ConnQueueTask,
    ) -> Option<&IdbConnQueueEntry> {
        let entry = self
            .idb_request_states
            .get(&request_id)?
            .conn_queue
            .as_ref()?;
        entry.stage.accepts(task).then_some(entry)
    }
}

/// One step of `request_id`, the first of its queue.  Returns whether it
/// changed anything.
fn advance_head(vm: &mut VmInner, backend: &IdbBackend, request_id: ObjectId) -> bool {
    // Its entry is taken out while the step is carried out, and does not come
    // back if the request is processed.  Nothing in a step walks
    // `IdbUnfinished::open_requests`, which would drop the request meanwhile; a
    // collection keeps it there, because the stack marks the request.
    let mut scope = vm.push_stack_scope();
    scope.stack.push(JsValue::Object(request_id));
    let vm = &mut *scope;
    let Some(mut entry) = vm
        .idb_request_states
        .get_mut(&request_id)
        .and_then(|st| st.conn_queue.take())
    else {
        return false;
    };
    let decision = &*entry
        .decision
        .get_or_insert_with(|| entry.kind.decide(backend));
    let course = decision.course();
    // Only what is needed: every checkpoint comes here while a request waits.
    let (mut connections, mut conn_facts, mut upgrade_running) = (Vec::new(), Vec::new(), false);
    match entry.stage.facts_needed(course) {
        FactsNeeded::Nothing => {}
        FactsNeeded::Connections => {
            (connections, conn_facts) = vm.connections_to(entry.kind.name());
        }
        FactsNeeded::UpgradeTransaction => upgrade_running = vm.has_running_upgrade(request_id),
    }
    let facts = ConnQueueFacts {
        course,
        connections: OpenConnections::from_facts(&conn_facts),
        upgrade_running,
    };
    let step = entry.stage.advance(&facts, || backend.next_occupant_seq());
    match step.action {
        ConnQueueAction::Nothing => {}
        ConnQueueAction::DeliverResult => deliver_result(vm, request_id, decision),
        ConnQueueAction::SendVersionChange => {
            for i in facts.connections.versionchange_targets() {
                vm.queue_task(PendingTask::IdbVersionChange {
                    request_id,
                    db_id: connections[i],
                });
            }
            if let Some((old_version, new_version)) = decision.versions() {
                let name = entry.kind.name();
                factory::enqueue_versionchange(vm, request_id, name, old_version, new_version);
            }
        }
        ConnQueueAction::SendBlocked => vm.queue_task(PendingTask::IdbBlocked { request_id }),
        ConnQueueAction::BeginUpgrade => {
            let HeadDecision::Upgrade {
                handle,
                old_version,
            } = decision
            else {
                unreachable!("only the course of an upgrade has this action");
            };
            start_upgrade(vm, backend, request_id, handle, *old_version);
        }
    }
    if let Some(stage) = step.next {
        if let Some(st) = vm.idb_request_states.get_mut(&request_id) {
            st.conn_queue = Some(IdbConnQueueEntry { stage, ..entry });
        }
    }
    step.progressed()
}

/// Queue the delivery of a result that needs no change of the database (§4.3
/// `open()` step 5.3, `deleteDatabase()` step 4.3).
fn deliver_result(vm: &mut VmInner, request_id: ObjectId, decision: &HeadDecision) {
    let outcome = match decision {
        HeadDecision::Opened(handle) => {
            let db = database::create_database_wrapper(vm, handle.name(), handle.version());
            DeferredOutcome::Success(JsValue::Object(db))
        }
        HeadDecision::NoDatabase => DeferredOutcome::Deleted { old_version: 0 },
        HeadDecision::Failed(e) => {
            DeferredOutcome::Error(value::backend_error_to_dom_exception(vm, e))
        }
        HeadDecision::Upgrade { .. } | HeadDecision::Delete { .. } => {
            unreachable!("a request that changes the database has no result yet")
        }
    };
    request::stage_outcome(vm, request_id, outcome);
}

/// §5.1 steps 8 and 9, and the creation of the upgrade transaction (step 10.6).
/// The request shows neither the connection nor the transaction until
/// `upgradeneeded` (§5.7 step 10).
fn start_upgrade(
    vm: &mut VmInner,
    backend: &IdbBackend,
    request_id: ObjectId,
    handle: &IdbDatabaseHandle,
    old_version: u64,
) {
    let db = database::create_database_wrapper(vm, handle.name(), handle.version());
    // The stack scope of `advance_head` ends this.
    vm.stack.push(JsValue::Object(db));
    let seq = backend.next_occupant_seq();
    factory::create_upgrade_transaction(vm, db, request_id, handle.clone(), old_version, seq);
}
