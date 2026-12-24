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

use elidex_indexeddb::scheduling::{
    conn_queue_heads, ConnFact, ConnQueueAction, ConnQueueDesc, ConnQueueFacts, ConnQueueStage,
    ConnQueueTask, HeadCourse, OpenConnections,
};
use elidex_indexeddb::{database as backend_database, BackendError, IdbBackend, IdbOpenResult};

use super::super::super::value::{JsValue, ObjectId};
use super::super::super::VmInner;
use super::super::pending_tasks::PendingTask;
use super::{database, factory, request, value, DeferredOutcome, IdbTxnState};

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
}

/// §5.1 steps 4 to 7 and the condition of step 10, or §5.3 step 4.
#[derive(Debug)]
pub(crate) enum HeadDecision {
    Open(Result<IdbOpenResult, BackendError>),
    /// The version of the database, `None` if there is none.
    Delete(Result<Option<u64>, BackendError>),
}

impl HeadDecision {
    /// Reads the backend, so it need not wait for the transaction that holds it:
    /// no other transaction, and no other name's upgrade, writes what this
    /// reads.
    fn read(backend: &IdbBackend, kind: &OpenRequestKind) -> Self {
        match kind {
            OpenRequestKind::Open { name, version } => {
                Self::Open(backend_database::decide_open(backend, name, *version))
            }
            OpenRequestKind::Delete { name } => {
                Self::Delete(backend_database::database_version(backend, name))
            }
        }
    }

    fn course(&self) -> HeadCourse {
        match self {
            Self::Open(Ok(IdbOpenResult::UpgradeNeeded { .. })) => HeadCourse::Upgrade,
            Self::Delete(Ok(Some(_))) => HeadCourse::Delete,
            Self::Open(_) | Self::Delete(_) => HeadCourse::Result,
        }
    }

    /// The old and the new version for the `versionchange` and `blocked` events
    /// of a request that changes the database.
    pub(super) fn versions(&self) -> Option<(u64, Option<u64>)> {
        match self {
            Self::Open(Ok(IdbOpenResult::UpgradeNeeded {
                handle,
                old_version,
            })) => Some((*old_version, Some(handle.version()))),
            Self::Delete(Ok(Some(version))) => Some((*version, None)),
            Self::Open(_) | Self::Delete(_) => None,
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

    /// The connections to `db_name`, with what decides whether each is closed.
    /// One without an entry is closed: it was collected (§4.4), or its document
    /// or backend is gone.
    fn connections_to(&self, db_name: &str) -> (Vec<ObjectId>, Vec<ConnFact>) {
        let mut ids: Vec<u32> = self
            .idb_database_states
            .iter()
            .filter_map(|(id, st)| (st.db_name == db_name).then_some(id.0))
            .collect();
        // VM-defined: the specification states no order for the events.  This
        // one does not change from run to run, as that of the table does.
        ids.sort_unstable();
        ids.into_iter()
            .map(|id| {
                let id = ObjectId(id);
                let fact = ConnFact {
                    close_pending: self.idb_close_pending(id),
                    has_unfinished_txn: self
                        .idb_transaction_states
                        .values()
                        .any(|t| t.db == Some(id) && t.state != IdbTxnState::Finished),
                };
                (id, fact)
            })
            .unzip()
    }

    /// The close pending flag of a connection (§5.2 step 1); true for one that is
    /// gone.
    pub(in crate::vm) fn idb_close_pending(&self, db: ObjectId) -> bool {
        self.idb_database_states.get(&db).is_none_or(|st| st.closed)
    }

    /// The entry of `request_id` if `task`, which has been queued for it, still
    /// applies.  It does not after an unbind or a backend swap.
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
    // back if the request is processed.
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
        .get_or_insert_with(|| HeadDecision::read(backend, &entry.kind));
    let (connections, facts) = vm.connections_to(entry.kind.name());
    let facts = ConnQueueFacts {
        course: decision.course(),
        connections: OpenConnections::from_facts(&facts),
        upgrade_finished: !vm
            .idb_transaction_states
            .values()
            .any(|t| t.upgrade_request == Some(request_id) && t.state != IdbTxnState::Finished),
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
        ConnQueueAction::BeginUpgrade => begin_upgrade(vm, backend, request_id, decision),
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
        HeadDecision::Open(Ok(IdbOpenResult::Success(handle))) => {
            let db = database::create_database_wrapper(vm, handle.name(), handle.version());
            DeferredOutcome::Success(JsValue::Object(db))
        }
        HeadDecision::Delete(Ok(None)) => DeferredOutcome::Deleted { old_version: 0 },
        HeadDecision::Open(Err(e)) | HeadDecision::Delete(Err(e)) => {
            DeferredOutcome::Error(value::backend_error_to_dom_exception(vm, e))
        }
        // `HeadDecision::course` does not call these results.
        HeadDecision::Open(Ok(IdbOpenResult::UpgradeNeeded { .. }))
        | HeadDecision::Delete(Ok(Some(_))) => return,
    };
    request::stage_outcome(vm, request_id, outcome);
}

/// §5.1 steps 8 and 9, and the creation of the upgrade transaction (step 10.6).
/// The request shows neither the connection nor the transaction until
/// `upgradeneeded` (§5.7 step 10).
fn begin_upgrade(
    vm: &mut VmInner,
    backend: &IdbBackend,
    request_id: ObjectId,
    decision: &HeadDecision,
) {
    let HeadDecision::Open(Ok(IdbOpenResult::UpgradeNeeded {
        handle,
        old_version,
    })) = decision
    else {
        return;
    };
    let db = database::create_database_wrapper(vm, handle.name(), handle.version());
    // The stack scope of `advance_head` ends this.
    vm.stack.push(JsValue::Object(db));
    let seq = backend.next_occupant_seq();
    factory::create_upgrade_transaction(vm, db, request_id, handle.clone(), *old_version, seq);
}
