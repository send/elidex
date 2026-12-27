use super::*;
use futures_util::FutureExt;
use tokio::net::TcpListener;

fn make_pool(max: usize, total: usize) -> ConnectionPool {
    let connector = Connector::with_config(crate::connector::ConnectorConfig {
        allow_private_ips: true,
        ..Default::default()
    });
    ConnectionPool::with_global_limit(connector, max, total)
}

async fn endpoint() -> (TcpListener, url::Url) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/", listener.local_addr().unwrap())
        .parse()
        .unwrap();
    (listener, url)
}

#[tokio::test]
async fn capacity_wait_preserves_order_after_cancellation() {
    let (_peer, url) = endpoint().await;
    let pool = make_pool(1, 1);
    let first = pool.acquire(&url, true, false).await.unwrap();
    let mut waiting: Vec<_> = (0..10)
        .map(|_| Box::pin(pool.acquire(&url, true, false)))
        .collect();
    for next in &mut waiting {
        assert!(next.as_mut().now_or_never().is_none());
    }
    drop(waiting.remove(0));
    drop(first);
    for i in 0..waiting.len() {
        pool.release_h1(&url);
        for later in &mut waiting[i + 1..] {
            assert!(later.as_mut().now_or_never().is_none());
        }
        let conn = tokio::time::timeout(Duration::from_secs(3), waiting[i].as_mut())
            .await
            .unwrap()
            .unwrap();
        drop(conn);
    }
    pool.release_h1(&url);
    assert!(pool.pools.lock().unwrap().is_empty());
}

#[tokio::test]
async fn capacity_wait_can_reuse_during_global_pressure() {
    let (_peer, url) = endpoint().await;
    let pool = make_pool(2, 1);
    let PooledConnection::H1(mut first) = pool.acquire(&url, true, false).await.unwrap().0 else {
        panic!()
    };
    first.sender.ready().await.unwrap();
    let _permit = pool.global_semaphore.acquire().await.unwrap();
    let mut next = Box::pin(pool.acquire(&url, true, false));
    assert!(next.as_mut().now_or_never().is_none());
    pool.checkin(&url, first, true);
    assert!(
        tokio::time::timeout(Duration::from_secs(3), next)
            .await
            .unwrap()
            .unwrap()
            .1
    );
    pool.release_h1(&url);
}

async fn multiplexed() -> (H2, tokio::io::DuplexStream) {
    let (io, peer) = tokio::io::duplex(4096);
    let (sender, driver) = http2::handshake(hyper_util::rt::TokioExecutor::new(), TokioIo::new(io))
        .await
        .unwrap();
    let task = tokio::spawn(driver);
    let flow = Arc::new(streams::Flow::new());
    assert!(flow.reserve());
    (
        H2 {
            sender,
            flow,
            id: Arc::new(Driver::new(&task, None)),
            last_used: Instant::now(),
        },
        peer,
    )
}

#[tokio::test]
async fn older_stream_waiter_keeps_priority_after_a_dial_candidate_changes() {
    let (_peer, url) = endpoint().await;
    let key = OriginKey::from_url(&url).unwrap();
    let pool = make_pool(1, 1);
    let (h2, _server) = multiplexed().await;
    let mut origin = OriginPool::new();
    origin.active_h1 = 1;
    origin.h2_sender[1] = Some(h2.clone());
    pool.pools.lock().unwrap().insert(key, origin);
    let permit = pool.global_semaphore.acquire().await.unwrap();
    let mut p = Box::pin(pool.acquire(&url, true, false));
    let mut fresh = Box::pin(pool.acquire(&url, true, true));
    assert!(p.as_mut().now_or_never().is_none());
    assert!(fresh.as_mut().now_or_never().is_none());
    pool.release_h1(&url);
    assert!(fresh.as_mut().now_or_never().is_none());
    drop(permit);
    assert_eq!(pool.global_semaphore.available_permits(), 0);
    pool.finish_h2(&url, true, &h2.id, true);
    assert!(fresh.as_mut().now_or_never().is_none());
    assert_eq!(pool.global_semaphore.available_permits(), 1);
    assert!(
        !tokio::time::timeout(Duration::from_secs(3), p)
            .await
            .unwrap()
            .unwrap()
            .1
    );
    drop(fresh);
    pool.release_h1(&url);
    assert!(pool.pools.lock().unwrap().is_empty());
}

#[tokio::test]
async fn old_stream_release_cannot_wake_a_replacement_or_let_late_requests_pass() {
    let (_peer, url) = endpoint().await;
    let key = OriginKey::from_url(&url).unwrap();
    let pool = make_pool(1, 1);
    let (old, _first) = multiplexed().await;
    let (new, _second) = multiplexed().await;
    let mut origin = OriginPool::new();
    origin.h2_sender[1] = Some(old.clone());
    pool.pools.lock().unwrap().insert(key.clone(), origin);
    let mut early = Box::pin(pool.acquire(&url, true, false));
    assert!(early.as_mut().now_or_never().is_none());
    pool.update(&key, |o| o.h2_sender[1] = Some(new.clone()));
    pool.finish_h2(&url, true, &old.id, false);
    pool.finish_h2(&url, true, &old.id, true);
    assert!(early.as_mut().now_or_never().is_none());
    pool.finish_h2(&url, true, &new.id, false);
    let mut late = Box::pin(pool.acquire(&url, true, false));
    assert!(late.as_mut().now_or_never().is_none());
    let (PooledConnection::H2(conn), true) = early.await.unwrap() else {
        panic!()
    };
    assert!(Arc::ptr_eq(&conn.id, &new.id));
    new.flow.publish(2, false);
    assert!(late.await.unwrap().1);
    new.flow.publish(1, false);
    pool.finish_h2(&url, true, &new.id, false);
    assert!(pool.acquire(&url, true, false).now_or_never().is_none());
    pool.finish_h2(&url, true, &new.id, false);
    assert!(pool.acquire(&url, true, false).await.unwrap().1);
    pool.finish_h2(&url, true, &new.id, true);
    assert!(pool.pools.lock().unwrap().is_empty());
}

#[tokio::test]
async fn fresh_waiter_cannot_block_an_independent_stream() {
    let (_peer, url) = endpoint().await;
    let pool = make_pool(1, 1);
    let key = OriginKey::from_url(&url).unwrap();
    let (h2, _server) = multiplexed().await;
    let mut origin = OriginPool::new();
    origin.active_h1 = 1;
    origin.h2_sender[1] = Some(h2.clone());
    pool.pools.lock().unwrap().insert(key, origin);
    let mut fresh = Box::pin(pool.acquire(&url, true, true));
    assert!(fresh.as_mut().now_or_never().is_none());
    let mut other = Box::pin(pool.acquire(&url, true, false));
    assert!(other.as_mut().now_or_never().is_none());
    h2.flow.publish(2, false);
    assert!(
        tokio::time::timeout(Duration::from_secs(1), other)
            .await
            .unwrap()
            .unwrap()
            .1
    );
    drop(fresh);
    pool.finish_h2(&url, true, &h2.id, true);
    pool.release_h1(&url);
    assert!(pool.pools.lock().unwrap().is_empty());
}

#[tokio::test]
async fn only_the_head_wakes_on_a_single_return() {
    use futures_util::task::{waker, ArcWake};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::task::Context;
    struct Count(AtomicUsize);
    impl ArcWake for Count {
        fn wake_by_ref(this: &Arc<Self>) {
            this.0.fetch_add(1, Ordering::Relaxed);
        }
    }
    for count in [72, 1000] {
        let (_peer, url) = endpoint().await;
        let pool = make_pool(1, 1);
        let (PooledConnection::H1(mut h), _) = pool.acquire(&url, true, false).await.unwrap()
        else {
            panic!()
        };
        h.sender.ready().await.unwrap();
        let calls = Arc::new(Count(AtomicUsize::new(0)));
        let wake = waker(calls.clone());
        let mut waiting: Vec<_> = (0..count)
            .map(|_| Box::pin(pool.acquire(&url, true, false)))
            .collect();
        for f in &mut waiting {
            assert!(
                std::future::Future::poll(f.as_mut(), &mut Context::from_waker(&wake)).is_pending()
            );
        }
        assert_eq!(pool.waiting(), count);
        let key = OriginKey::from_url(&url).unwrap();
        pool.pools.lock().unwrap()[&key].wait.examined.set(0);
        calls.0.store(0, Ordering::Relaxed);
        pool.checkin(&url, h, true);
        assert_eq!(calls.0.load(Ordering::Relaxed), 1);
        assert!(waiting[0].as_mut().now_or_never().unwrap().unwrap().1);
        assert_eq!(pool.waiting(), count - 1);
        assert_eq!(pool.pools.lock().unwrap()[&key].wait.examined.get(), 1);
        drop(waiting);
        pool.release_h1(&url);
        assert!(pool.pools.lock().unwrap().is_empty());
    }
}

#[tokio::test]
async fn zero_capacity_forbids_new_connections() {
    let (_peer, url) = endpoint().await;
    for pool in [make_pool(0, 1), make_pool(1, 0)] {
        assert!(pool
            .acquire(&url, false, false)
            .now_or_never()
            .unwrap()
            .is_err());
        assert!(pool.pools.lock().unwrap().is_empty());
    }
}

#[tokio::test]
async fn first_stream_wait_returns_both_dial_slots_and_survives_cleanup() {
    let (_peer, url) = endpoint().await;
    let key = OriginKey::from_url(&url).unwrap();
    let pool = make_pool(2, 1);
    let (h2, _server) = multiplexed().await;
    h2.flow.release();
    h2.flow.publish(0, false);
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
    let mut first = Box::pin(h2.flow.first());
    assert!(first.as_mut().now_or_never().is_none());
    assert_eq!(pool.global_semaphore.available_permits(), 1);
    assert_eq!(pool.pools.lock().unwrap()[&key].active_h1, 0);
    let mut waiting: Vec<_> = (0..20)
        .map(|_| Box::pin(pool.acquire(&url, true, false)))
        .collect();
    for f in &mut waiting {
        assert!(f.as_mut().now_or_never().is_none());
    }
    assert_eq!(pool.waiting(), 20);
    pool.update(&key, OriginPool::evict_stale);
    assert_eq!(pool.pools.lock().unwrap()[&key].opening[1].len(), 1);
    let (_other, other) = endpoint().await;
    let other_conn =
        tokio::time::timeout(Duration::from_secs(3), pool.acquire(&other, true, false))
            .await
            .unwrap()
            .unwrap();
    drop(other_conn);
    pool.release_h1(&other);
    h2.flow.publish(1, false);
    first.await.unwrap();
    pool.update(&key, |o| o.h2_sender[1] = Some(h2.clone()));
    drop(opening);
    assert!(waiting[0].as_mut().now_or_never().is_none());
    pool.finish_h2(&url, true, &h2.id, false);
    assert!(waiting[0].as_mut().now_or_never().unwrap().unwrap().1);
    drop(waiting);
    pool.finish_h2(&url, true, &h2.id, true);
    assert!(pool.pools.lock().unwrap().is_empty());
}

#[tokio::test]
async fn only_the_last_slot_is_reserved_for_an_older_dial() {
    for limit in [1, 2] {
        for fresh in [false, true] {
            let (_peer, url) = endpoint().await;
            let pool = make_pool(limit, 1);
            let (PooledConnection::H1(mut h), _) = pool.acquire(&url, true, false).await.unwrap()
            else {
                panic!()
            };
            h.sender.ready().await.unwrap();
            let permit = pool.global_semaphore.acquire().await.unwrap();
            let mut older = Box::pin(pool.acquire(&url, false, fresh));
            assert!(older.as_mut().now_or_never().is_none());
            pool.checkin(&url, h, true);
            assert!(older.as_mut().now_or_never().is_none());
            let mut reuse = Box::pin(pool.acquire(&url, true, false));
            if limit == 1 {
                assert!(reuse.as_mut().now_or_never().is_none());
            }
            if limit == 2 {
                assert!(reuse.as_mut().now_or_never().unwrap().unwrap().1);
            }
            drop(older);
            if limit == 1 {
                assert!(reuse.as_mut().now_or_never().unwrap().unwrap().1);
            }
            drop(permit);
            pool.release_h1(&url);
            assert!(pool.pools.lock().unwrap().is_empty());
        }
    }
}

#[tokio::test]
async fn reuse_after_a_permit_grant_returns_it_for_another_origin() {
    let (_peer, url) = endpoint().await;
    let (_other, second) = endpoint().await;
    let pool = make_pool(2, 1);
    let (PooledConnection::H1(mut h), _) = pool.acquire(&url, true, false).await.unwrap() else {
        panic!()
    };
    h.sender.ready().await.unwrap();
    let permit = pool.global_semaphore.acquire().await.unwrap();
    let mut next = Box::pin(pool.acquire(&url, true, false));
    assert!(next.as_mut().now_or_never().is_none());
    drop(permit);
    pool.checkin(&url, h, true);
    let reused = next.as_mut().now_or_never().unwrap().unwrap();
    assert!(reused.1);
    let other = tokio::time::timeout(Duration::from_secs(3), pool.acquire(&second, true, false))
        .await
        .unwrap()
        .unwrap();
    assert!(!other.1);
    drop((reused, other));
    pool.release_h1(&url);
    pool.release_h1(&second);
    assert!(pool.pools.lock().unwrap().is_empty());
}
