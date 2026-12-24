//! Scheduling decisions of the transaction queue, as pure functions over the
//! facts the host collects from its own per-request and per-transaction state.
//! Nothing is stored here: who waits and who holds the backend is a query.

use std::collections::{HashMap, HashSet};
use std::hash::BuildHasher;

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

/// Where an open request (an open or a delete) is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpenStepStage {
    /// Not yet decided.
    Queued,
    /// A delete waiting to occupy the backend.
    AwaitingBackend {
        /// Creation order among occupants.
        seq: u64,
    },
    /// A delete whose task is queued: it holds the backend.
    StepQueued,
}

/// One entry of the input to [`open_step_heads`].
#[derive(Debug, Clone, Copy)]
pub struct OpenStepDesc<'a> {
    /// Order in which the request was made.
    pub queue_seq: u64,
    /// The database it names.
    pub name: &'a str,
    /// Its stage.
    pub stage: OpenStepStage,
}

/// The indices of the requests to decide now, in the order they were made.
///
/// Requests naming one database are processed one at a time (§5.1 step 3, §5.3
/// step 3), so only the oldest per name can be a head, and only while still
/// `Queued`.  `upgrading` holds the names with an unfinished upgrade
/// transaction, whose open request is still being processed although it has
/// left this list (§5.7 step 11, within §5.1 step 10.6).
#[must_use]
pub fn open_step_heads<S: BuildHasher>(
    steps: &[OpenStepDesc<'_>],
    upgrading: &HashSet<&str, S>,
) -> Vec<usize> {
    let mut oldest: HashMap<&str, usize> = HashMap::new();
    for (index, step) in steps.iter().enumerate() {
        let head = oldest.entry(step.name).or_insert(index);
        if step.queue_seq < steps[*head].queue_seq {
            *head = index;
        }
    }
    let mut heads: Vec<usize> = oldest
        .into_values()
        .filter(|&i| steps[i].stage == OpenStepStage::Queued && !upgrading.contains(steps[i].name))
        .collect();
    heads.sort_unstable_by_key(|&i| steps[i].queue_seq);
    heads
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

    fn step(queue_seq: u64, name: &str, stage: OpenStepStage) -> OpenStepDesc<'_> {
        OpenStepDesc {
            queue_seq,
            name,
            stage,
        }
    }

    #[test]
    fn only_the_oldest_request_per_name_is_a_head() {
        let steps = [
            step(2, "a", OpenStepStage::Queued),
            step(1, "a", OpenStepStage::Queued),
            step(3, "b", OpenStepStage::Queued),
        ];
        assert_eq!(open_step_heads(&steps, &HashSet::new()), [1, 2]);
    }

    #[test]
    fn a_delete_past_queued_blocks_its_name() {
        for stage in [
            OpenStepStage::AwaitingBackend { seq: 0 },
            OpenStepStage::StepQueued,
        ] {
            let steps = [step(1, "a", stage), step(2, "a", OpenStepStage::Queued)];
            assert!(
                open_step_heads(&steps, &HashSet::new()).is_empty(),
                "{stage:?}"
            );
        }
    }

    #[test]
    fn an_upgrading_name_has_no_head() {
        let steps = [
            step(1, "a", OpenStepStage::Queued),
            step(2, "b", OpenStepStage::Queued),
        ];
        assert_eq!(open_step_heads(&steps, &HashSet::from(["a"])), [1]);
    }

    /// Enough names that hash order cannot pass for request order.
    #[test]
    fn heads_come_in_request_order() {
        let names: Vec<String> = (0..16).map(|i| format!("db{i}")).collect();
        let steps: Vec<_> = names
            .iter()
            .enumerate()
            .map(|(i, name)| step(16 - i as u64, name, OpenStepStage::Queued))
            .collect();
        let expected: Vec<usize> = (0..16).rev().collect();
        assert_eq!(open_step_heads(&steps, &HashSet::new()), expected);
    }
}
