//! Scheduling decisions of the connection queues (§2.8.2) and of the
//! transaction queue, as pure functions over the facts the host collects from
//! its own per-request, per-connection and per-transaction state.  Nothing is
//! stored here: who waits and who holds the backend is a query.

use std::collections::HashSet;

use crate::transaction::IdbTransactionMode;

/// How far the backend has got with one occupant.  Separate from the
/// transaction's lifecycle state (active / inactive / committing / finished).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StartStage {
    /// Not yet chosen.
    Waiting,
    /// Chosen: the backend is reserved until the queued task runs.
    StartQueued,
    /// The backend transaction has begun.
    Started,
}

impl StartStage {
    /// Whether a backend transaction was ever begun, which tells a commit that
    /// has nothing to write from one that already wrote.
    #[must_use]
    pub fn has_begun(self) -> bool {
        self == Self::Started
    }
}

/// What wants to occupy the backend.
#[derive(Debug, Clone, Copy)]
pub enum OccupantKind<'a> {
    /// A transaction, upgrade transactions included.
    Transaction {
        /// Its mode.
        mode: IdbTransactionMode,
        /// The database its object stores belong to.
        db_name: &'a str,
        /// The object stores in its scope.
        scope: &'a [String],
    },
    /// The deletion of a database (§5.3 step 11).
    DeleteStep,
}

/// One entry of the input to [`next_occupant`].
#[derive(Debug, Clone, Copy)]
pub struct OccupantDesc<'a> {
    /// Creation order, from [`crate::IdbBackend::next_occupant_seq`].  Read
    /// only for entries that are still waiting.
    pub seq: u64,
    /// Transaction or delete step.
    pub kind: OccupantKind<'a>,
    /// A queued delete step is `StartQueued`.
    pub start: StartStage,
    /// A finished entry neither holds the backend nor waits for it, whatever
    /// its stage says.
    pub finished: bool,
}

/// The index of the entry to occupy the backend next, or `None` when it is
/// held or nothing waits.
#[must_use]
pub fn next_occupant(occupants: &[OccupantDesc<'_>]) -> Option<usize> {
    // Backend constraint, stricter than §2.7.2 (which permits "additional
    // constraints"): one SQLite connection holds one transaction, so nothing
    // starts beside a reservation or a started entry.  This is what changes if
    // the backend ever holds more than one connection.
    if occupants
        .iter()
        .any(|o| !o.finished && o.start != StartStage::Waiting)
    {
        return None;
    }
    let (next, _) = occupants
        .iter()
        .enumerate()
        .filter(|(_, o)| !o.finished)
        .min_by_key(|(_, o)| o.seq)?;
    scheduling_constraints_allow(occupants, next).then_some(next)
}

/// The §2.7.2 constraints on starting `occupants[index]`.  A delete step is not
/// a transaction, so they neither hold it back nor count it.
fn scheduling_constraints_allow(occupants: &[OccupantDesc<'_>], index: usize) -> bool {
    let candidate = &occupants[index];
    let OccupantKind::Transaction {
        mode,
        db_name,
        scope,
    } = candidate.kind
    else {
        return true;
    };
    !occupants.iter().any(|earlier| {
        let OccupantKind::Transaction {
            mode: earlier_mode,
            db_name: earlier_db,
            scope: earlier_scope,
        } = earlier.kind
        else {
            return false;
        };
        // A read-only transaction waits only for writers; the others wait for
        // any mode.
        let conflicting_modes =
            mode != IdbTransactionMode::ReadOnly || earlier_mode != IdbTransactionMode::ReadOnly;
        // An upgrade transaction's scope is every store of its database,
        // including ones it has yet to create.
        let overlapping = db_name == earlier_db
            && (mode == IdbTransactionMode::VersionChange
                || earlier_mode == IdbTransactionMode::VersionChange
                || scope.iter().any(|store| earlier_scope.contains(store)));
        earlier.seq < candidate.seq && !earlier.finished && conflicting_modes && overlapping
    })
}

/// One entry of the input to [`conn_queue_heads`]: an open request (an open or
/// a deletion) that is not processed yet.
#[derive(Debug, Clone, Copy)]
pub struct ConnQueueDesc<'a> {
    /// Order in which the requests were made.
    pub queue_seq: u64,
    /// The database it names.
    pub name: &'a str,
}

/// The indices of all of `requests`, in the order they were made.
#[must_use]
pub fn request_order(requests: &[ConnQueueDesc<'_>]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..requests.len()).collect();
    order.sort_unstable_by_key(|&i| requests[i].queue_seq);
    order
}

/// The indices of the requests that are first in their connection queue, in the
/// order they were made: one per name, since the others wait until it is
/// processed (§5.1 step 3, §5.3 step 3).
#[must_use]
pub fn conn_queue_heads(requests: &[ConnQueueDesc<'_>]) -> Vec<usize> {
    let mut names = HashSet::new();
    request_order(requests)
        .into_iter()
        .filter(|&i| names.insert(requests[i].name))
        .collect()
}

/// What the host knows of one connection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ConnFact {
    /// Its close pending flag (§5.2 step 1).
    pub close_pending: bool,
    /// Whether a transaction created using it has not finished.
    pub has_unfinished_txn: bool,
}

impl ConnFact {
    /// Whether the connection is closed (§5.2 step 3).
    #[must_use]
    pub fn is_closed(self) -> bool {
        self.close_pending && !self.has_unfinished_txn
    }
}

/// The connections to a database other than the one being opened (§5.1 step
/// 10.1, §5.3 step 5), those with a close pending flag included.
#[derive(Debug, Clone, Copy)]
pub struct OpenConnections<'a>(&'a [ConnFact]);

impl<'a> OpenConnections<'a> {
    /// One fact per connection.
    #[must_use]
    pub fn from_facts(facts: &'a [ConnFact]) -> Self {
        Self(facts)
    }

    /// The indices of those that get a `versionchange` (§5.1 step 10.2, §5.3
    /// step 6).
    pub fn versionchange_targets(self) -> impl Iterator<Item = usize> + 'a {
        self.0
            .iter()
            .enumerate()
            .filter(|(_, c)| should_fire_versionchange(c.close_pending))
            .map(|(i, _)| i)
    }

    /// Whether the request gets a `blocked` (§5.1 step 10.4, §5.3 step 8).
    #[must_use]
    pub fn block(self) -> bool {
        !self.all_closed()
    }

    /// Whether the wait is over (§5.1 step 10.5, §5.3 step 9).
    #[must_use]
    pub fn all_closed(self) -> bool {
        self.0.iter().all(|c| c.is_closed())
    }
}

/// Whether a connection gets a `versionchange`: only one whose close pending
/// flag is false (§5.1 step 10.2, §5.3 step 6).  Asked again when the event is
/// about to fire, because the listeners of another connection may have closed
/// this one (the NOTE of those steps).
#[must_use]
pub fn should_fire_versionchange(close_pending: bool) -> bool {
    !close_pending
}

/// What a request comes to, decided once, when it is first in its queue.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeadCourse {
    /// It has its result: an open at the current version (§5.1 step 11), a
    /// deletion without a database (§5.3 step 4), or an error.
    Result,
    /// An open that upgrades the database (§5.1 step 10).
    Upgrade,
    /// A deletion of a database that exists (§5.3 step 5 and on).
    Delete,
}

/// What the host has to look up for [`ConnQueueStage::advance`], besides the
/// course.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FactsNeeded {
    /// Neither of the two.
    Nothing,
    /// [`ConnQueueFacts::connections`].
    Connections,
    /// [`ConnQueueFacts::upgrade_running`].
    UpgradeTransaction,
}

/// What [`ConnQueueStage::advance`] goes by.  A fact that
/// [`ConnQueueStage::facts_needed`] does not name may be left empty or false.
#[derive(Debug, Clone, Copy)]
pub struct ConnQueueFacts<'a> {
    /// What the request comes to.
    pub course: HeadCourse,
    /// The connections to its database.
    pub connections: OpenConnections<'a>,
    /// Whether the request has an upgrade that has not given it its outcome.
    pub upgrade_running: bool,
}

/// How far a request in a connection queue has got.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ConnQueueStage {
    /// Not yet decided: others of its name may be before it.
    #[default]
    Queued,
    /// The `versionchange` events are queued, and not all have been fired.
    Notifying,
    /// They have all been fired (§5.1 step 10.3, §5.3 step 7).
    Notified,
    /// Waits for the connections to close (§5.1 step 10.5, §5.3 step 9).
    AwaitingClose,
    /// An open whose upgrade has not given it its outcome (§5.1 steps 10.6 to
    /// 11).
    Upgrading,
    /// A deletion waiting to occupy the backend.
    AwaitingBackend {
        /// Creation order among occupants.
        seq: u64,
    },
    /// A deletion whose task is queued: it holds the backend.
    StepQueued {
        /// As it was while waiting.
        seq: u64,
    },
}

/// The tasks that a request in a connection queue has queued.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnQueueTask {
    /// Fire `versionchange` at one connection.
    VersionChange,
    /// Fire `blocked` at the request.
    Blocked,
    /// Delete the database.
    DeleteStep,
}

/// What the host has to do for a step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnQueueAction {
    /// Nothing.
    Nothing,
    /// Deliver the result of [`HeadCourse::Result`].
    DeliverResult,
    /// Queue a `versionchange` for each of
    /// [`OpenConnections::versionchange_targets`], and tell other contexts.
    SendVersionChange,
    /// Queue a `blocked` for the request.
    SendBlocked,
    /// Create the connection and its upgrade transaction (§5.1 steps 8 and
    /// 10.6).
    BeginUpgrade,
}

/// The result of [`ConnQueueStage::advance`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ConnQueueStep {
    /// The new stage; `None` when the request is processed and leaves the
    /// queue.
    pub next: Option<ConnQueueStage>,
    /// To be done now.
    pub action: ConnQueueAction,
    progressed: bool,
}

impl ConnQueueStep {
    /// Whether anything changed, so that a further step may be possible.
    #[must_use]
    pub fn progressed(self) -> bool {
        self.progressed
    }

    fn to(next: ConnQueueStage, action: ConnQueueAction) -> Self {
        Self {
            next: Some(next),
            action,
            progressed: true,
        }
    }

    fn processed(action: ConnQueueAction) -> Self {
        Self {
            next: None,
            action,
            progressed: true,
        }
    }

    fn stay(stage: ConnQueueStage) -> Self {
        Self {
            next: Some(stage),
            action: ConnQueueAction::Nothing,
            progressed: false,
        }
    }
}

impl ConnQueueStage {
    /// The facts that [`Self::advance`] goes by at this stage.
    #[must_use]
    pub fn facts_needed(self, course: HeadCourse) -> FactsNeeded {
        if course == HeadCourse::Result {
            return FactsNeeded::Nothing;
        }
        match self {
            Self::Queued | Self::Notified | Self::AwaitingClose => FactsNeeded::Connections,
            Self::Upgrading => FactsNeeded::UpgradeTransaction,
            Self::Notifying | Self::AwaitingBackend { .. } | Self::StepQueued { .. } => {
                FactsNeeded::Nothing
            }
        }
    }

    /// One step of the first request of a queue.  `next_seq` gives a deletion
    /// its place among the occupants of the backend, when it is ready for it.
    ///
    /// `Notifying` never ends here: that an event "has been fired" is known only
    /// to the task that fired it ([`Self::after_versionchange_task`]), while
    /// this also runs between the listeners of the last event.
    #[must_use]
    pub fn advance(
        self,
        facts: &ConnQueueFacts<'_>,
        next_seq: impl FnOnce() -> u64,
    ) -> ConnQueueStep {
        let connections = facts.connections;
        match (self, facts.course) {
            (_, HeadCourse::Result) => ConnQueueStep::processed(ConnQueueAction::DeliverResult),
            (Self::Queued, _) => {
                let next = if connections.versionchange_targets().next().is_some() {
                    Self::Notifying
                } else {
                    Self::Notified
                };
                ConnQueueStep::to(next, ConnQueueAction::SendVersionChange)
            }
            (Self::Notified, _) => {
                let action = if connections.block() {
                    ConnQueueAction::SendBlocked
                } else {
                    ConnQueueAction::Nothing
                };
                ConnQueueStep::to(Self::AwaitingClose, action)
            }
            (Self::AwaitingClose, HeadCourse::Upgrade) if connections.all_closed() => {
                ConnQueueStep::to(Self::Upgrading, ConnQueueAction::BeginUpgrade)
            }
            (Self::AwaitingClose, HeadCourse::Delete) if connections.all_closed() => {
                let seq = next_seq();
                ConnQueueStep::to(Self::AwaitingBackend { seq }, ConnQueueAction::Nothing)
            }
            (Self::Upgrading, _) if !facts.upgrade_running => {
                ConnQueueStep::processed(ConnQueueAction::Nothing)
            }
            _ => ConnQueueStep::stay(self),
        }
    }

    /// The stage after a [`ConnQueueTask::VersionChange`] has run; `remaining`
    /// is whether the request has another one queued.
    #[must_use]
    pub fn after_versionchange_task(self, remaining: bool) -> Self {
        match self {
            Self::Notifying if !remaining => Self::Notified,
            _ => self,
        }
    }

    /// Whether `task` still applies to a request at this stage.  A `blocked`
    /// does once it is queued, though the connections may have closed since.
    #[must_use]
    pub fn accepts(self, task: ConnQueueTask) -> bool {
        match self {
            Self::Queued | Self::Notified => false,
            Self::Notifying => task == ConnQueueTask::VersionChange,
            Self::AwaitingClose | Self::Upgrading | Self::AwaitingBackend { .. } => {
                task == ConnQueueTask::Blocked
            }
            Self::StepQueued { .. } => task != ConnQueueTask::VersionChange,
        }
    }

    /// Whether [`ConnQueueAction::SendVersionChange`] has been done.
    #[must_use]
    pub fn has_notified(self) -> bool {
        self != Self::Queued
    }

    /// `seq` and `start` of the [`OccupantDesc`] of a deletion that waits for
    /// the backend or holds it.
    #[must_use]
    pub fn occupant(self) -> Option<(u64, StartStage)> {
        match self {
            Self::AwaitingBackend { seq } => Some((seq, StartStage::Waiting)),
            Self::StepQueued { seq } => Some((seq, StartStage::StartQueued)),
            _ => None,
        }
    }

    /// The stage of a deletion that [`next_occupant`] has chosen.
    #[must_use]
    pub fn reserved(self) -> Self {
        match self {
            Self::AwaitingBackend { seq } => Self::StepQueued { seq },
            _ => self,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use IdbTransactionMode::{ReadOnly, ReadWrite, VersionChange};
    use StartStage::{StartQueued, Started, Waiting};

    fn scope(names: &[&str]) -> Vec<String> {
        names.iter().map(|&n| n.to_owned()).collect()
    }

    fn txn<'a>(
        seq: u64,
        mode: IdbTransactionMode,
        db_name: &'a str,
        scope: &'a [String],
        start: StartStage,
    ) -> OccupantDesc<'a> {
        OccupantDesc {
            seq,
            kind: OccupantKind::Transaction {
                mode,
                db_name,
                scope,
            },
            start,
            finished: false,
        }
    }

    fn delete(seq: u64, start: StartStage) -> OccupantDesc<'static> {
        OccupantDesc {
            seq,
            kind: OccupantKind::DeleteStep,
            start,
            finished: false,
        }
    }

    fn finished(desc: OccupantDesc<'_>) -> OccupantDesc<'_> {
        OccupantDesc {
            finished: true,
            ..desc
        }
    }

    #[test]
    fn only_started_has_begun() {
        assert!(!Waiting.has_begun());
        assert!(!StartQueued.has_begun());
        assert!(Started.has_begun());
    }

    #[test]
    fn oldest_waiting_is_next() {
        let s = scope(&["a"]);
        let list = [
            txn(5, ReadWrite, "d", &s, Waiting),
            delete(2, Waiting),
            txn(3, ReadWrite, "d", &s, Waiting),
        ];
        assert_eq!(next_occupant(&list), Some(1));
        assert_eq!(next_occupant(&[]), None);
    }

    /// Readers included: one connection holds one SQLite transaction.
    #[test]
    fn a_reservation_or_a_started_entry_holds_the_backend() {
        let (a, b) = (scope(&["a"]), scope(&["b"]));
        for held in [StartQueued, Started] {
            let list = [
                txn(1, ReadOnly, "d", &a, held),
                txn(2, ReadOnly, "e", &b, Waiting),
            ];
            assert_eq!(next_occupant(&list), None, "{held:?}");
        }
    }

    #[test]
    fn a_queued_delete_step_holds_the_backend() {
        let s = scope(&["a"]);
        let list = [delete(0, StartQueued), txn(1, ReadWrite, "d", &s, Waiting)];
        assert_eq!(next_occupant(&list), None);
    }

    #[test]
    fn finished_entries_neither_hold_nor_wait() {
        let s = scope(&["a"]);
        let list = [
            finished(txn(1, ReadWrite, "d", &s, StartQueued)),
            finished(txn(2, ReadWrite, "d", &s, Started)),
            finished(txn(3, ReadWrite, "d", &s, Waiting)),
            txn(4, ReadWrite, "d", &s, Waiting),
        ];
        assert_eq!(next_occupant(&list), Some(3));
    }

    // `next_occupant`'s backend constraint subsumes §2.7.2, so those rules are
    // only observable on the predicate itself.

    #[test]
    fn readers_do_not_wait_for_readers() {
        let s = scope(&["a"]);
        let list = [
            txn(1, ReadOnly, "d", &s, Waiting),
            txn(2, ReadOnly, "d", &s, Waiting),
        ];
        assert!(scheduling_constraints_allow(&list, 1));
    }

    #[test]
    fn overlapping_writers_are_waited_for() {
        let s = scope(&["a"]);
        for (earlier, later) in [
            (ReadWrite, ReadOnly),
            (ReadOnly, ReadWrite),
            (ReadWrite, ReadWrite),
        ] {
            let list = [
                txn(1, earlier, "d", &s, Waiting),
                txn(2, later, "d", &s, Waiting),
            ];
            assert!(
                !scheduling_constraints_allow(&list, 1),
                "{earlier:?} then {later:?}"
            );
        }
    }

    #[test]
    fn disjoint_scopes_and_other_databases_do_not_overlap() {
        let (a, b) = (scope(&["a"]), scope(&["b"]));
        let list = [
            txn(1, ReadWrite, "d", &a, Waiting),
            txn(2, ReadWrite, "d", &b, Waiting),
            txn(3, ReadWrite, "e", &a, Waiting),
        ];
        assert!(scheduling_constraints_allow(&list, 1));
        assert!(scheduling_constraints_allow(&list, 2));
    }

    #[test]
    fn an_upgrade_overlaps_every_store_of_its_database() {
        let (none, a) = (scope(&[]), scope(&["a"]));
        let list = [
            txn(1, VersionChange, "d", &none, Waiting),
            txn(2, ReadOnly, "d", &a, Waiting),
        ];
        assert!(!scheduling_constraints_allow(&list, 1));
        let list = [
            txn(1, ReadOnly, "d", &a, Waiting),
            txn(2, VersionChange, "d", &none, Waiting),
        ];
        assert!(!scheduling_constraints_allow(&list, 1));
    }

    #[test]
    fn later_and_finished_transactions_are_not_waited_for() {
        let s = scope(&["a"]);
        let list = [
            finished(txn(1, ReadWrite, "d", &s, Started)),
            txn(2, ReadWrite, "d", &s, Waiting),
            txn(3, ReadWrite, "d", &s, Waiting),
        ];
        assert!(scheduling_constraints_allow(&list, 1));
    }

    fn request(queue_seq: u64, name: &str) -> ConnQueueDesc<'_> {
        ConnQueueDesc { queue_seq, name }
    }

    #[test]
    fn only_the_oldest_request_per_name_is_a_head() {
        let requests = [
            request(4, "b"),
            request(2, "a"),
            request(1, "a"),
            request(3, "b"),
        ];
        assert_eq!(conn_queue_heads(&requests), [2, 3]);
        assert_eq!(request_order(&requests), [2, 1, 3, 0]);
        assert!(conn_queue_heads(&[]).is_empty());
    }

    /// Enough names that hash order cannot pass for request order.
    #[test]
    fn heads_come_in_request_order() {
        let names: Vec<String> = (0..16).map(|i| format!("db{i}")).collect();
        let requests: Vec<_> = names
            .iter()
            .enumerate()
            .map(|(i, name)| request(16 - i as u64, name))
            .collect();
        let expected: Vec<usize> = (0..16).rev().collect();
        assert_eq!(conn_queue_heads(&requests), expected);
    }

    const OPEN: ConnFact = ConnFact {
        close_pending: false,
        has_unfinished_txn: false,
    };
    /// Closing, but not closed: §5.2 step 3 waits for its transactions.
    const CLOSING: ConnFact = ConnFact {
        close_pending: true,
        has_unfinished_txn: true,
    };
    const CLOSED: ConnFact = ConnFact {
        close_pending: true,
        has_unfinished_txn: false,
    };

    const CONNECTIONS: [&[ConnFact]; 4] = [&[], &[CLOSED], &[CLOSING], &[OPEN]];

    #[test]
    fn a_closing_connection_gets_no_event_but_blocks() {
        let in_use = ConnFact {
            has_unfinished_txn: true,
            ..OPEN
        };
        let cases: [(&[ConnFact], &[usize], bool); 5] = [
            (&[], &[], true),
            (&[CLOSED], &[], true),
            (&[CLOSING], &[], false),
            (&[OPEN], &[0], false),
            (&[CLOSED, in_use, CLOSING, OPEN], &[1, 3], false),
        ];
        for (facts, targets, all_closed) in cases {
            let connections = OpenConnections::from_facts(facts);
            let got: Vec<usize> = connections.versionchange_targets().collect();
            assert_eq!(got, targets, "{facts:?}");
            assert_eq!(connections.all_closed(), all_closed, "{facts:?}");
            assert_eq!(connections.block(), !all_closed, "{facts:?}");
        }
        assert!(should_fire_versionchange(false));
        assert!(!should_fire_versionchange(true));
    }

    const AWAITING: ConnQueueStage = ConnQueueStage::AwaitingBackend { seq: 7 };
    const STEP_QUEUED: ConnQueueStage = ConnQueueStage::StepQueued { seq: 7 };
    const STAGES: [ConnQueueStage; 7] = [
        ConnQueueStage::Queued,
        ConnQueueStage::Notifying,
        ConnQueueStage::Notified,
        ConnQueueStage::AwaitingClose,
        ConnQueueStage::Upgrading,
        AWAITING,
        STEP_QUEUED,
    ];

    /// Every stage with every combination of facts.
    #[test]
    fn advance_makes_these_transitions_and_no_others() {
        use ConnQueueAction as A;
        use ConnQueueStage as S;
        use HeadCourse::{Delete, Result, Upgrade};
        for stage in STAGES {
            for course in [Result, Upgrade, Delete] {
                for facts in CONNECTIONS {
                    let target = facts == [OPEN];
                    let closed = !target && facts != [CLOSING];
                    for upgrade_running in [false, true] {
                        let expected = match (stage, course) {
                            (_, Result) => Some((None, A::DeliverResult)),
                            (S::Queued, _) if target => {
                                Some((Some(S::Notifying), A::SendVersionChange))
                            }
                            (S::Queued, _) => Some((Some(S::Notified), A::SendVersionChange)),
                            (S::Notified, _) if closed => {
                                Some((Some(S::AwaitingClose), A::Nothing))
                            }
                            (S::Notified, _) => Some((Some(S::AwaitingClose), A::SendBlocked)),
                            (S::AwaitingClose, Upgrade) if closed => {
                                Some((Some(S::Upgrading), A::BeginUpgrade))
                            }
                            (S::AwaitingClose, Delete) if closed => {
                                Some((Some(AWAITING), A::Nothing))
                            }
                            (S::Upgrading, _) if !upgrade_running => Some((None, A::Nothing)),
                            _ => None,
                        };
                        let step = stage.advance(
                            &ConnQueueFacts {
                                course,
                                connections: OpenConnections::from_facts(facts),
                                upgrade_running,
                            },
                            || 7,
                        );
                        assert_eq!(
                            (step.progressed(), (step.next, step.action)),
                            (
                                expected.is_some(),
                                expected.unwrap_or((Some(stage), A::Nothing))
                            ),
                            "{stage:?} {course:?} {facts:?} {upgrade_running}"
                        );
                    }
                }
            }
        }
    }

    /// For every stage and course: a fact that is not needed changes nothing, and
    /// one that is needed does.
    #[test]
    fn facts_needed_are_those_that_advance_goes_by() {
        for stage in STAGES {
            for course in [HeadCourse::Result, HeadCourse::Upgrade, HeadCourse::Delete] {
                let step = |connections: &[ConnFact], upgrade_running: bool| {
                    let facts = ConnQueueFacts {
                        course,
                        connections: OpenConnections::from_facts(connections),
                        upgrade_running,
                    };
                    stage.advance(&facts, || 7)
                };
                let by_connections = [false, true].into_iter().any(|running| {
                    CONNECTIONS
                        .iter()
                        .any(|c| step(c, running) != step(&[], running))
                });
                let by_upgrade = CONNECTIONS.iter().any(|c| step(c, true) != step(c, false));
                let expected = match (by_connections, by_upgrade) {
                    (false, false) => FactsNeeded::Nothing,
                    (true, false) => FactsNeeded::Connections,
                    (false, true) => FactsNeeded::UpgradeTransaction,
                    (true, true) => panic!("{stage:?} {course:?} goes by both"),
                };
                assert_eq!(stage.facts_needed(course), expected, "{stage:?} {course:?}");
            }
        }
    }

    /// The last connection may close while its event is being dispatched; the
    /// events have still not all been fired (§5.1 step 10.3).
    #[test]
    fn only_the_last_versionchange_task_ends_notifying() {
        for facts in CONNECTIONS {
            let facts = ConnQueueFacts {
                course: HeadCourse::Upgrade,
                connections: OpenConnections::from_facts(facts),
                upgrade_running: false,
            };
            let step = ConnQueueStage::Notifying.advance(&facts, || 0);
            assert!(!step.progressed());
        }
        for stage in STAGES {
            assert_eq!(stage.after_versionchange_task(true), stage);
            let expected = match stage {
                ConnQueueStage::Notifying => ConnQueueStage::Notified,
                other => other,
            };
            assert_eq!(stage.after_versionchange_task(false), expected);
        }
    }

    #[test]
    fn a_task_applies_only_at_the_stages_after_it_was_queued() {
        use ConnQueueTask::{Blocked, DeleteStep, VersionChange};
        let accepted = STAGES.map(|stage| {
            [VersionChange, Blocked, DeleteStep]
                .into_iter()
                .filter(|&task| stage.accepts(task))
                .collect::<Vec<_>>()
        });
        assert_eq!(
            accepted,
            [
                vec![],
                vec![VersionChange],
                vec![],
                vec![Blocked],
                vec![Blocked],
                vec![Blocked],
                vec![Blocked, DeleteStep],
            ]
        );
    }

    #[test]
    fn a_deletion_past_the_wait_is_an_occupant() {
        for stage in STAGES {
            let expected = match stage {
                AWAITING => Some((7, Waiting)),
                STEP_QUEUED => Some((7, StartQueued)),
                _ => None,
            };
            assert_eq!(stage.occupant(), expected);
            let reserved = if stage == AWAITING {
                STEP_QUEUED
            } else {
                stage
            };
            assert_eq!(stage.reserved(), reserved);
        }
    }

    #[test]
    fn a_new_request_is_queued_and_has_notified_nobody() {
        assert_eq!(ConnQueueStage::default(), ConnQueueStage::Queued);
        for stage in STAGES {
            assert_eq!(stage.has_notified(), stage != ConnQueueStage::Queued);
        }
    }
}
