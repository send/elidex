//! Exercise scheduling with explicit permit lifetimes and no network timing.
use super::*;
use crate::broker::issuer::test_client_id;
use crate::runtime::starts::{Candidate, Permit, Pool};

fn ordinary(tree: u64) -> Candidate {
    Candidate {
        tree,
        class: Class::Ordinary,
    }
}

fn queue(waiting_queue: &mut Waiting, tree: u64, client: u64, root: bool) -> FetchId {
    let id = FetchId::next();
    waiting_queue.enqueue(
        tree,
        root,
        Pending {
            client,
            id,
            request: Request::default(),
            deadline: None,
            charge: None,
            image: None,
            blocking: None,
        },
    );
    id
}

fn take(
    waiting_queue: &mut Waiting,
    starts: &mut Starts,
    available: bool,
    expected: FetchId,
) -> Permit {
    let (item, permit) = waiting_queue.take_ready(starts, available).unwrap();
    assert_eq!(item.id, expected);
    starts.retain(|k| waiting_queue.eligible(k) && (available || k.class == Class::Navigation));
    permit
}

#[test]
fn a_sibling_joins_behind_existing_clients_without_moving_the_tree() {
    for sweep in [false, true] {
        let mut waiting_queue = Waiting::default();
        let mut starts = Starts::new(Pool::new(1));
        let first = queue(&mut waiting_queue, 1, 1, false);
        let second = queue(&mut waiting_queue, 1, 1, false);
        let sibling = queue(&mut waiting_queue, 1, 2, false);
        let other = queue(&mut waiting_queue, 2, 3, false);
        if sweep {
            waiting_queue.remove(1, first);
        } else {
            drop(take(&mut waiting_queue, &mut starts, true, first));
        }
        let last = queue(&mut waiting_queue, 1, 4, false);
        let order = if sweep {
            [second, other, sibling, last]
        } else {
            [other, sibling, second, last]
        };
        for id in order {
            drop(take(&mut waiting_queue, &mut starts, true, id));
        }
        assert!(waiting_queue.is_empty());
    }
}

#[test]
fn last_local_slot_withdraws_all_blocked_trees_and_release_rejoins_them() {
    for (local, arrival) in [(1, false), (1, true), (2, false)] {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        let mut local_broker = NetworkProcessState::with_runtime(1, runtime.handle());
        let pool = Pool::new(1);
        local_broker.starts = Starts::new(pool.clone());
        local_broker.broker_limit = local;
        let mut peer_b = Starts::new(pool.clone());
        let mut peer_c = Starts::new(pool);
        let [tree_a, tree_b, tree_c, tree_d] = std::array::from_fn(|_| test_client_id());
        let _handles = [tree_a, tree_b, tree_c, tree_d]
            .map(|id| request_tests::register(&mut local_broker, id));
        let _b = peer_b.acquire(ordinary(tree_b)).unwrap();
        let held = peer_c.acquire(ordinary(tree_c)).unwrap();
        let client = Arc::new(NetClient::default());
        for id in [tree_b, tree_c, tree_a] {
            local_broker.handle_fetch(id, FetchId::next(), Request::default(), &client);
        }
        assert_eq!(local_broker.active_workers, 1);
        assert_eq!(local_broker.clients[&tree_a].started, 1);
        assert_eq!(
            local_broker.starts.registrations(),
            if local == 1 { 0 } else { 2 }
        );
        let replacement;
        if local == 1 {
            drop(runtime);
            let (id, class) = local_broker.released_rx.try_recv().unwrap();
            assert_eq!((id, class), (tree_a, Class::Ordinary));
            local_broker.release_start(id);
            replacement = tokio::runtime::Builder::new_current_thread()
                .build()
                .unwrap();
            local_broker.runtime = replacement.handle().clone();
            local_broker.start_waiting_fetches(&client);
            assert_eq!(local_broker.starts.registrations(), 2);
            if arrival {
                local_broker.handle_fetch(tree_d, FetchId::next(), Request::default(), &client);
                assert_eq!(local_broker.clients[&tree_d].started, 1);
                assert_eq!(local_broker.starts.registrations(), 0);
                continue;
            }
        }
        drop(held);
        assert!(local_broker.starts.has_grant());
        local_broker.start_waiting_fetches(&client);
        assert_eq!(local_broker.clients[&tree_c].started, 1);
        assert_eq!(local_broker.active_workers, local);
        assert_eq!(local_broker.starts.registrations(), 0);
    }
}

#[test]
fn grant_between_idle_check_and_select_and_retirement_after_claim() {
    for expire in [false, true] {
        let mut local_broker = NetworkProcessState::new(1);
        let pool = Pool::new(1);
        local_broker.starts = Starts::new(pool.clone());
        let mut peer_b = Starts::new(pool.clone());
        let mut peer_c = Starts::new(pool);
        let id = test_client_id();
        let key = ordinary(id);
        let held = peer_b.acquire(key).unwrap();
        let _handle = request_tests::register(&mut local_broker, id);
        let work = local_broker.clients[&id].work.clone();
        let (tx, rx) = crate::broker::delivery::channel();
        local_broker.subscribers.insert(id, Arc::new(tx));
        let client = Arc::new(NetClient::default());
        let fetch = FetchId::next();
        rx.reserve(fetch);
        let now = Instant::now();
        let deadline = now + Duration::from_secs(60);
        local_broker.handle_request(
            id,
            BrokerRequest::Scheduled(fetch, Request::default(), Some(deadline), None, None, None),
            &client,
        );
        let (_tx, control) = crossbeam_channel::unbounded();
        assert!(!local_broker.starts.has_grant());
        drop(held);
        local_broker
            .wait_for_work(&control, Duration::ZERO)
            .unwrap();
        local_broker.starts.wake.try_recv().unwrap();
        assert!(local_broker.starts.has_grant());
        let mut calls = 0;
        local_broker.start_waiting_with(&client, || {
            calls += 1;
            if calls == 1 {
                return now;
            }
            assert!(peer_c.acquire(key).is_none());
            if expire {
                return deadline;
            }
            work.detach().unwrap();
            now
        });
        assert_eq!(calls, 2);
        assert_eq!(local_broker.parents, 0);
        let event = rx.try_recv().unwrap();
        if expire {
            assert!(matches!(event,FetchEvent::NotStarted(k) if k==fetch));
        } else {
            assert!(
                matches!(event,FetchEvent::Response(k,Err(crate::broker::FetchFailure::Retired)) if k==fetch)
            );
        }
        assert!(rx.try_recv().is_err());
        assert!(peer_c.has_grant());
        assert!(peer_b.acquire(key).is_none());
        let grant = peer_c.acquire(key).unwrap();
        assert!(!peer_c.has_grant());
        drop(grant);
        assert!(peer_b.has_grant());
    }
}

#[test]
fn document_admission_and_start_classes_are_independent() {
    use crate::runtime::budget::Budget;
    static BUDGET: std::sync::LazyLock<Budget> = std::sync::LazyLock::new(Budget::small);
    for reserved in [false, true] {
        for available in [false, true] {
            let mut waiting_queue = Waiting::default();
            let mut starts = Starts::new(Pool::new(1));
            let request = Request::default();
            let charge = BUDGET
                .admit_request(1, 1, &request, reserved, true)
                .unwrap();
            assert_eq!(charge.0.reserved(), reserved);
            let id = FetchId::next();
            waiting_queue.enqueue(
                1,
                true,
                Pending {
                    client: 1,
                    id,
                    request,
                    deadline: None,
                    charge: Some(charge),
                    image: None,
                    blocking: None,
                },
            );
            let permit = take(&mut waiting_queue, &mut starts, available, id);
            assert_eq!(
                permit.class(),
                if available {
                    Class::Ordinary
                } else {
                    Class::Navigation
                }
            );
        }
    }
}

#[test]
fn a_second_tree_can_use_an_ordinary_start_while_the_extra_is_taken() {
    let mut waiting_queue = Waiting::default();
    let mut starts = Starts::new(Pool::new(1));
    let first = queue(&mut waiting_queue, 1, 1, true);
    let second = queue(&mut waiting_queue, 2, 2, true);
    let held = take(&mut waiting_queue, &mut starts, false, first);
    assert!(waiting_queue.take_ready(&mut starts, false).is_none());
    let permit = take(&mut waiting_queue, &mut starts, true, second);
    assert_eq!(permit.class(), Class::Ordinary);
    drop(held);
    assert_eq!(starts.registrations(), 0);
    assert!(!starts.has_grant());
}

#[test]
fn ordinary_head_wins_when_both_grants_arrive_before_root_selection() {
    let pool = Pool::new(1);
    let mut owner = Starts::new(pool.clone());
    let mut starts = Starts::new(pool.clone());
    let mut other = Starts::new(pool);
    let normal = owner.acquire(ordinary(1)).unwrap();
    let root = Candidate {
        tree: 1,
        class: Class::Navigation,
    };
    let extra = owner.acquire(root).unwrap();
    let mut waiting = Waiting::default();
    let front = queue(&mut waiting, 1, 1, false);
    let back = queue(&mut waiting, 1, 1, true);
    let mut blocked = std::collections::HashSet::new();
    assert!(waiting.scan(&mut starts, true, &mut blocked).is_none());
    assert_eq!(starts.registrations(), 2);
    assert!(other.acquire(Candidate { tree: 2, ..root }).is_none());
    waiting.before_root = Some((normal, extra));
    let (item, permit) = waiting.scan(&mut starts, true, &mut blocked).unwrap();
    assert_eq!(item.id, front);
    assert_eq!(permit.class(), Class::Ordinary);
    assert!(waiting.contains(1, back));
    assert!(other.has_grant());
    drop(other);
    // The returned root generation must not suppress a fresh claim.
    let (remaining, extra) = waiting.scan(&mut starts, false, &mut blocked).unwrap();
    assert_eq!(remaining.id, back);
    assert_eq!(extra.class(), Class::Navigation);
}

#[test]
fn root_rotation_follows_root_arrival_even_with_a_different_ordinary_order() {
    let pool = Pool::new(1);
    let mut owner = Starts::new(pool.clone());
    let mut starts = Starts::new(pool);
    let _first = owner.acquire(ordinary(1)).unwrap();
    let _second = owner.acquire(ordinary(2)).unwrap();
    let mut waiting = Waiting::default();
    let head = queue(&mut waiting, 1, 1, false);
    let earlier = queue(&mut waiting, 2, 2, true);
    let later = queue(&mut waiting, 1, 1, true);
    let last = queue(&mut waiting, 1, 1, true);
    for id in [earlier, later, last] {
        let permit = take(&mut waiting, &mut starts, true, id);
        assert_eq!(permit.class(), Class::Navigation);
        assert!(waiting.contains(1, head));
    }
}
