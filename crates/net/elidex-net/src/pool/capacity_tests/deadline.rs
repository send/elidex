use super::*;
use std::future::Future;
use tokio::time::{advance, Instant as Time};

const SECOND: Duration = Duration::from_secs(1);

async fn timed(
    pool: &ConnectionPool,
    url: &url::Url,
    deadline: Time,
) -> Result<(PooledConnection, bool), NetError> {
    pool.acquire(url, true, false, &mut WaitBudget::new(Some(deadline)))
        .await
}

fn expired<T>(result: Option<Result<T, NetError>>) {
    assert!(matches!(result, Some(Err(e)) if e.kind == NetErrorKind::Timeout));
}

#[tokio::test(start_paused = true)]
async fn pool_deadline_survives_the_switch_to_permit() {
    let (_peer, url) = endpoint().await;
    let pool = make_pool(1, 1);
    let mut origin = OriginPool::new();
    origin.active_h1 = 1;
    pool.pools
        .lock()
        .unwrap()
        .insert(OriginKey::from_url(&url).unwrap(), origin);
    let permit = pool.global_semaphore.acquire().await.unwrap();
    let mut budget = WaitBudget::new(Some(Time::now() + 60 * SECOND));
    budget.set_wait(30 * SECOND, None);
    let mut next = Box::pin(pool.acquire(&url, true, false, &mut budget));
    assert!(next.as_mut().now_or_never().is_none());
    advance(29 * SECOND).await;
    pool.release_h1(&url);
    assert!(next.as_mut().now_or_never().is_none());
    advance(SECOND).await;
    drop(permit);
    expired(next.as_mut().now_or_never());
    assert_eq!(pool.waiting(), 0);
    assert_eq!(pool.global_semaphore.available_permits(), 1);
    assert!(pool.pools.lock().unwrap().is_empty());
    assert!(pool.cleanup.get().is_none());
}

#[tokio::test(start_paused = true)]
async fn pool_deadline_wakes_without_resource_notification() {
    let (_peer, url) = endpoint().await;
    let pool = make_pool(1, 1);
    let _permit = pool.global_semaphore.acquire().await.unwrap();
    let count = Arc::new(Count(AtomicUsize::new(0)));
    let wake = waker(count.clone());
    let mut next = Box::pin(timed(&pool, &url, Time::now() + SECOND));
    assert!(next
        .as_mut()
        .poll(&mut Context::from_waker(&wake))
        .is_pending());
    count.0.store(0, Ordering::Relaxed);
    advance(SECOND).await;
    tokio::task::yield_now().await;
    assert!(count.0.load(Ordering::Relaxed) > 0);
    let Some(Err(error)) = next.now_or_never() else {
        panic!("expected checkout timeout");
    };
    assert_eq!(error.kind, NetErrorKind::Timeout);
    assert_eq!(error.message, "connection checkout timed out");
    assert_eq!(pool.waiting(), 0);
}

#[tokio::test(start_paused = true)]
async fn pool_deadline_leaves_settings_capacity_for_the_next_request() {
    let (_peer, url) = endpoint().await;
    let pool = make_pool(1, 1);
    let (h2, _server) = multiplexed().await;
    let mut origin = OriginPool::new();
    origin.h2_sender[1] = Some(h2.clone());
    pool.pools
        .lock()
        .unwrap()
        .insert(OriginKey::from_url(&url).unwrap(), origin);
    let mut next = Box::pin(timed(&pool, &url, Time::now() + SECOND));
    assert!(next.as_mut().now_or_never().is_none());
    advance(SECOND).await;
    h2.flow.publish(2, false);
    expired(next.now_or_never());
    let (PooledConnection::H2(h), true) = timed(&pool, &url, Time::now() + SECOND)
        .now_or_never()
        .unwrap()
        .unwrap()
    else {
        panic!()
    };
    assert!(Arc::ptr_eq(&h.id, &h2.id));
    assert!(!h.flow.reserve());
    pool.finish_h2(&url, true, &h.id, false);
}

#[tokio::test(start_paused = true)]
async fn pool_deadline_preserves_a_returned_idle_sender() {
    let (_peer, url) = endpoint().await;
    let pool = make_pool(1, 1);
    let (io, _server) = tokio::io::duplex(4096);
    pool.seed_http1(&url, io).await;
    let (PooledConnection::H1(h), true) = timed(&pool, &url, Time::now() + SECOND).await.unwrap()
    else {
        panic!()
    };
    let mut next = Box::pin(timed(&pool, &url, Time::now() + SECOND));
    assert!(next.as_mut().now_or_never().is_none());
    advance(SECOND).await;
    pool.checkin(&url, h, true);
    expired(next.now_or_never());
    assert!(matches!(
        timed(&pool, &url, Time::now() + SECOND).now_or_never(),
        Some(Ok((PooledConnection::H1(_), true)))
    ));
    pool.release_h1(&url);
}

async fn first(flow: &streams::Flow, deadline: Time) -> Result<(), NetError> {
    flow.first(&mut WaitBudget::new(Some(deadline))).await
}

#[tokio::test(start_paused = true)]
async fn pool_deadline_checks_even_the_initial_stream_reservation() {
    let flow = streams::Flow::new();
    expired(first(&flow, Time::now()).now_or_never());
    assert!(flow.reserve());
}

#[tokio::test(start_paused = true)]
async fn pool_deadline_rechecks_after_opening_at_zero_capacity() {
    for elapsed in [9, 10] {
        let (_peer, url) = endpoint().await;
        let pool = make_pool(1, 1);
        let key = OriginKey::from_url(&url).unwrap();
        let (h2, _server) = multiplexed().await;
        h2.flow.release();
        h2.flow.publish(0, false);
        let deadline = Time::now() + 45 * SECOND;
        advance(35 * SECOND).await;
        let mut origin = OriginPool::new();
        origin.active_h1 = 1;
        pool.pools.lock().unwrap().insert(key.clone(), origin);
        let mut slot = SpeculativeSlotGuard::new(&pool, key.clone());
        let opening = wait::Opening::begin(
            &pool,
            &key,
            true,
            h2.id.clone(),
            &mut slot,
            pool.global_semaphore.acquire().await.unwrap(),
        );
        let mut next = Box::pin(first(&h2.flow, deadline));
        assert!(next.as_mut().now_or_never().is_none());
        assert_eq!(pool.global_semaphore.available_permits(), 1);
        assert_eq!(pool.pools.lock().unwrap()[&key].active_h1, 0);
        assert_eq!(pool.pools.lock().unwrap()[&key].opening[1].len(), 1);
        advance(elapsed * SECOND).await;
        h2.flow.publish(1, false);
        if elapsed == 10 {
            expired(next.now_or_never());
            assert!(h2.flow.reserve());
        } else {
            next.now_or_never().unwrap().unwrap();
        }
        drop(opening);
        assert!(pool.pools.lock().unwrap().is_empty());
    }
}

#[tokio::test(start_paused = true)]
async fn pool_deadline_excludes_dial_time_from_stream_wait() {
    for elapsed in [9, 10] {
        let mut budget = WaitBudget::new(Some(Time::now() + 60 * SECOND));
        budget.set_wait(30 * SECOND, None);
        budget.start().unwrap();
        advance(20 * SECOND).await;
        budget.leave().unwrap();
        advance(15 * SECOND).await;
        let flow = streams::Flow::new();
        flow.publish(0, false);
        let mut next = Box::pin(flow.first(&mut budget));
        assert!(next.as_mut().now_or_never().is_none());
        advance(elapsed * SECOND).await;
        flow.publish(1, false);
        if elapsed == 10 {
            expired(next.now_or_never());
            assert!(flow.reserve());
        } else {
            next.now_or_never().unwrap().unwrap();
        }
    }
}

#[tokio::test(start_paused = true)]
async fn pool_deadline_wakes_the_next_waiter_on_timeout() {
    let (_peer, url) = endpoint().await;
    let pool = make_pool(1, 1);
    let mut origin = OriginPool::new();
    origin.active_h1 = 1;
    pool.pools
        .lock()
        .unwrap()
        .insert(OriginKey::from_url(&url).unwrap(), origin);
    let head = Arc::new(Count(AtomicUsize::new(0)));
    let tail = Arc::new(Count(AtomicUsize::new(0)));
    let mut a = Box::pin(timed(&pool, &url, Time::now() + SECOND));
    let mut b = Box::pin(pool.unbounded(&url, true, false));
    assert!(a
        .as_mut()
        .poll(&mut Context::from_waker(&waker(head.clone())))
        .is_pending());
    assert!(b
        .as_mut()
        .poll(&mut Context::from_waker(&waker(tail.clone())))
        .is_pending());
    assert_eq!(pool.waiting(), 2);
    head.0.store(0, Ordering::Relaxed);
    advance(SECOND).await;
    tokio::task::yield_now().await;
    assert!(head.0.load(Ordering::Relaxed) > 0);
    assert_eq!(tail.0.load(Ordering::Relaxed), 0);
    expired(a.now_or_never());
    assert!(tail.0.load(Ordering::Relaxed) > 0);
    drop(b);
    pool.release_h1(&url);
    assert!(pool.is_empty());
}

#[tokio::test(start_paused = true)]
async fn pool_deadline_at_dial_departure_returns_both_slots() {
    let (_peer, url) = endpoint().await;
    let pool = make_pool(1, 1);
    let permit = pool.global_semaphore.acquire().await.unwrap();
    let mut budget = WaitBudget::new(Some(Time::now() + 60 * SECOND));
    budget.set_wait(30 * SECOND, Some(Time::now() + 30 * SECOND));
    let mut next = Box::pin(pool.acquire(&url, true, false, &mut budget));
    assert!(next.as_mut().now_or_never().is_none());
    advance(29 * SECOND).await;
    drop(permit);
    expired(next.now_or_never());
    assert!(pool.is_empty());
    assert_eq!(pool.global_semaphore.available_permits(), 1);
    assert!(pool.cleanup.get().is_none());
}

#[tokio::test]
async fn pool_deadline_at_first_stream_closes_unpublished_connection() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    bounded(async {
        let (peer, url) = endpoint().await;
        let key = OriginKey::from_url(&url).unwrap();
        let mut pool = make_pool(1, 1);
        pool.loopback_h2 = true;
        pool.wait_for_zero_once = true.into();
        let mut budget = WaitBudget::new(Some(Time::now() + 60 * SECOND));
        budget.set_wait(10 * SECOND, None);
        budget.set_stream_departure(Time::now() + 20 * SECOND);
        let mut opening = Box::pin(pool.acquire(&url, true, false, &mut budget));
        let server = async {
            let (mut tcp, _) = peer.accept().await.unwrap();
            tcp.read_exact(&mut [0; 24]).await.unwrap();
            tcp.write_all(&[0, 0, 6, 4, 0, 0, 0, 0, 0, 0, 3, 0, 0, 0, 0])
                .await
                .unwrap();
            while pool.pools.lock().unwrap()[&key].opening[1].is_empty() {
                tokio::task::yield_now().await;
            }
            tcp
        };
        let mut tcp = tokio::select! {
            socket = server => socket,
            _ = &mut opening => panic!("first stream bypassed zero SETTINGS"),
        };
        let mut next = Box::pin(pool.unbounded(&url, true, false));
        let count = Arc::new(Count(AtomicUsize::new(0)));
        assert!(next
            .as_mut()
            .poll(&mut Context::from_waker(&waker(count.clone())))
            .is_pending());
        count.0.store(0, Ordering::Relaxed);
        tcp.write_all(&[0, 0, 6, 4, 0, 0, 0, 0, 0, 0, 3, 0, 0, 0, 1])
            .await
            .unwrap();
        expired(Some(opening.await));
        assert!(count.0.load(Ordering::Relaxed) > 0);
        assert!(pool.test_flow().is_none());
        drop(next);
        assert!(pool.is_empty());
        let mut buf = [0; 256];
        while tcp.read(&mut buf).await.unwrap() != 0 {}
    })
    .await;
}

#[tokio::test(start_paused = true)]
async fn image_deadlines_first_and_permit_share_wait_time() {
    let (_peer, url) = endpoint().await;
    let pool = make_pool(1, 1);
    let permit = pool.global_semaphore.acquire().await.unwrap();
    let flow = streams::Flow::new();
    flow.publish(0, false);
    let mut budget = WaitBudget::image(Time::now().into_std());
    let mut opening = Box::pin(flow.first(&mut budget));
    assert!(opening.as_mut().now_or_never().is_none());
    advance(20 * SECOND).await;
    flow.publish(1, false);
    opening.now_or_never().unwrap().unwrap();
    budget.leave().unwrap();
    advance(12 * SECOND).await;
    budget.leave().unwrap();
    assert_eq!(budget.transfer_end(), Some(Time::now() + 18 * SECOND));
    let mut next = Box::pin(pool.acquire(&url, true, false, &mut budget));
    assert!(next.as_mut().now_or_never().is_none());
    advance(10 * SECOND).await;
    drop(permit);
    expired(next.now_or_never());
    assert_eq!(pool.waiting(), 0);
    assert_eq!(pool.global_semaphore.available_permits(), 1);
    assert!(pool.pools.lock().unwrap().is_empty());
}

#[tokio::test]
async fn image_deadlines_dial_returns_both_slots_on_timeout() {
    let (peer, url) = endpoint().await;
    let mut pool = make_pool(1, 1);
    let gate = Arc::new(tokio::sync::Semaphore::new(0));
    pool.connect_gate = Some(gate.clone());
    let mut budget = WaitBudget::image(Time::now().into_std());
    let end = budget.transfer_end().unwrap();
    let mut dial = Box::pin(pool.acquire(&url, true, false, &mut budget));
    let _held = tokio::select! {
        accepted = peer.accept() => accepted.unwrap(),
        _ = &mut dial => panic!("dial crossed a closed gate")
    };
    tokio::time::pause();
    // A timer registered before pause can wake on the next millisecond tick.
    let result = tokio::time::timeout_at(end + Duration::from_millis(2), dial)
        .await
        .expect("dial exceeded its transfer deadline");
    assert!(Time::now() >= end);
    expired(Some(result));
    tokio::time::resume();
    assert_eq!(pool.global_semaphore.available_permits(), 1);
    assert!(pool.pools.lock().unwrap().is_empty());
    gate.add_permits(2);
    let _next = bounded(pool.unbounded(&url, true, false)).await.unwrap();
    pool.release_h1(&url);
}
