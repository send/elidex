use super::*;

fn key(tree: u64) -> Candidate {
    Candidate {
        tree,
        class: Class::Ordinary,
    }
}

fn check(pool: &Pool, candidate: Candidate, running: usize, grants: usize, waiting: usize) {
    let state = pool.lock();
    if running + grants == 0 {
        assert_eq!(waiting, 0);
        assert!(!state.lanes.contains_key(&candidate.lane()));
    } else {
        let lane = &state.lanes[&candidate.lane()];
        assert_eq!(lane.used, running + grants);
        assert_eq!(lane.granted.len(), grants);
        assert_eq!(lane.waiting.len(), waiting);
        assert!(
            lane.used
                <= if candidate.class == Class::Ordinary {
                    pool.limit
                } else {
                    1
                }
        );
    }
}

#[test]
fn old_failed_signal_cannot_reclaim_a_collected_or_reissued_grant() {
    for claim in [false, true] {
        let pool = Pool::new(1);
        let mut first = Starts::new(pool.clone());
        let mut next = Starts::new(pool.clone());
        let candidate = key(1);
        pool.lock().lanes.entry(candidate.lane()).or_default().used = 1;
        assert!(next.acquire(candidate).is_none());
        let id = next.pending[&candidate];
        let pool_ref = &pool;
        let timeout = std::time::Duration::from_secs(5);
        let held = std::thread::scope(|scope| {
            let (ready, arrived) = crossbeam_channel::bounded(1);
            let (resume, go) = crossbeam_channel::bounded(1);
            let delayed = scope.spawn(move || {
                pool_ref.release_with(candidate, None, || {
                    assert!(pool_ref.state.try_lock().is_ok());
                    ready.send(()).unwrap();
                    go.recv_timeout(timeout).unwrap();
                });
            });
            arrived.recv_timeout(timeout).unwrap();
            check(&pool, candidate, 0, 1, 0);
            let held = if claim {
                Some(next.acquire(candidate).unwrap())
            } else {
                None
            };
            drop(next);
            check(&pool, candidate, usize::from(claim), 0, 0);
            let held = held.unwrap_or_else(|| first.acquire(candidate).unwrap());
            assert!(first.acquire(candidate).is_none());
            assert_ne!(first.pending[&candidate], id);
            resume.send(()).unwrap();
            delayed.join().unwrap();
            held
        });
        check(&pool, candidate, 1, 0, 1);
        drop(held);
        check(&pool, candidate, 0, 1, 0);
        pool.release(candidate, Some(id));
        check(&pool, candidate, 0, 1, 0);
        drop(first);
        check(&pool, candidate, 0, 0, 0);
    }
}

#[test]
fn simultaneous_grants_share_one_signal_and_withdraw_independently() {
    let pool = Pool::new(2);
    let mut owner = Starts::new(pool.clone());
    let mut next_broker = Starts::new(pool.clone());
    let mut last_broker = Starts::new(pool.clone());
    let candidate = key(1);
    let root = Candidate {
        tree: 1,
        class: Class::Navigation,
    };
    let other = Candidate { tree: 2, ..root };
    let first_slot = owner.acquire(candidate).unwrap();
    let second_slot = owner.acquire(candidate).unwrap();
    let root_slot = owner.acquire(root).unwrap();
    assert!(next_broker.acquire(candidate).is_none());
    assert!(next_broker.acquire(root).is_none());
    assert!(last_broker.acquire(other).is_none());
    drop((first_slot, root_slot));
    assert_eq!(next_broker.wake.len(), 1);
    check(&pool, candidate, 1, 1, 0);
    check(&pool, root, 0, 1, 1);
    assert!(owner.acquire(candidate).is_none());
    let ordinary = next_broker.acquire(candidate).unwrap();
    next_broker.retain(|_| false);
    assert!(last_broker.has_grant());
    assert!(!next_broker.has_grant());
    let extra = last_broker.acquire(other).unwrap();
    check(&pool, candidate, 2, 0, 1);
    check(&pool, root, 1, 0, 0);
    drop(ordinary);
    check(&pool, candidate, 1, 1, 0);
    drop((extra, second_slot, owner));
    assert!(pool.lock().lanes.is_empty());
}

#[test]
fn vanished_receivers_pass_the_grant_to_the_live_head() {
    let pool = Pool::new(1);
    let mut owner = Starts::new(pool.clone());
    let mut next_broker = Starts::new(pool.clone());
    let candidate = key(1);
    let held = owner.acquire(candidate).unwrap();
    let mut gone = Vec::new();
    for i in 0..64 {
        let mut peer = Starts::new(pool.clone());
        assert!(peer.acquire(candidate).is_none());
        if i % 2 == 0 {
            peer.signal = Arc::new(crossbeam_channel::bounded(1).0);
        } else {
            peer.wake = crossbeam_channel::never();
        }
        gone.push(peer);
    }
    assert!(next_broker.acquire(candidate).is_none());
    drop(held);
    check(&pool, candidate, 0, 1, 0);
    drop(gone);
    check(&pool, candidate, 0, 1, 0);
    assert!(owner.acquire(candidate).is_none());
    drop(next_broker.acquire(candidate).unwrap());
    assert!(owner.has_grant());
    drop(owner);
    check(&pool, candidate, 0, 0, 0);
}

#[test]
fn withdrawing_a_recipient_during_notification_forwards_once() {
    let pool = Pool::new(1);
    let candidate = key(1);
    pool.lock().lanes.entry(candidate.lane()).or_default().used = 1;
    let mut first = Starts::new(pool.clone());
    let mut second = Starts::new(pool.clone());
    assert!(first.acquire(candidate).is_none());
    assert!(second.acquire(candidate).is_none());
    let first_id = first.pending[&candidate];
    let second_id = second.pending[&candidate];
    assert_ne!(first_id, second_id);
    let recipient = std::cell::Cell::new(Some(first));
    pool.release_with(candidate, None, || {
        assert!(pool.state.try_lock().is_ok());
        check(&pool, candidate, 0, 1, 1);
        drop(recipient.take().unwrap());
        check(&pool, candidate, 0, 1, 0);
        assert!(second.has_grant());
    });
    assert_eq!(second.wake.len(), 1);
    drop(second.acquire(candidate).unwrap());
    check(&pool, candidate, 0, 0, 0);
}
