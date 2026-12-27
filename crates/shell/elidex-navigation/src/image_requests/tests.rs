use super::*;
use std::time::Duration;

fn page() -> Url {
    Url::parse("https://example.test/page/").unwrap()
}

fn png() -> bytes::Bytes {
    let mut data = std::io::Cursor::new(Vec::new());
    image::RgbaImage::new(2, 3)
        .write_to(&mut data, image::ImageFormat::Png)
        .unwrap();
    data.into_inner().into()
}

fn sources(names: &[&str]) -> Vec<ImageSource> {
    names
        .iter()
        .map(|src| ImageSource {
            entity: Entity::DANGLING,
            src: (*src).into(),
        })
        .collect()
}

#[test]
fn collision_does_not_alias_distinct_urls() {
    let base = page();
    let inputs = sources(&["a", "b", "./a", "a#fragment"]);
    let mut index = Index::default();
    for (i, expected) in [Some(0), Some(1), None, Some(2)].into_iter().enumerate() {
        let url = base.join(&inputs[i].src).unwrap();
        assert_eq!(index.insert_at(0, &base, &inputs, i, &url), expected);
    }
    assert_eq!(index.rows[0].targets.len(), 2);
}

#[test]
fn a_refusal_pauses_only_while_a_peer_can_settle() {
    let main = NetworkHandle::mock_with_responses(vec![]);
    let mut t = Transport::default();
    for i in 0..2 {
        assert!(t.submit(&main, i, page()));
    }
    let ids = [t.id_for(0), t.id_for(1)];
    let fail = |id| FetchEvent::Response(id, Err(String::new()));
    assert_eq!(t.apply(fail(ids[1])), Some((1, None)));
    assert!(t.paused);
    assert!(t.apply(fail(ids[1])).is_none());
    assert!(t.paused);
    assert_eq!(t.apply(fail(ids[0])), Some((0, None)));
    assert!(!t.paused);
}

#[test]
fn silence_guard_and_late_start_are_distinct() {
    let main = NetworkHandle::mock_with_responses(vec![]);
    let mut t = Transport::default();
    assert!(t.submit(&main, 0, page()));
    let guard = t.deadline().unwrap();
    let id = t.id_for(0);
    let before_guard = |secs| guard.checked_sub(Duration::from_secs(secs)).unwrap();
    assert!(t.expire(before_guard(29)).is_empty());
    let assigned = before_guard(31);
    t.apply(FetchEvent::Started(id, assigned));
    assert_eq!(t.deadline(), Some(before_guard(1)));
    assert_eq!(t.expire(before_guard(1)), [0]);
    assert!(t.apply(FetchEvent::NotStarted(id)).is_none());
    assert!(t.submit(&main, 1, page()));
    assert!(t.submit(&main, 2, page()));
    let mut expired = t.expire(t.deadline().unwrap());
    expired.sort_unstable();
    assert_eq!(expired, [1, 2]);
    assert!(!t.submit(&main, 3, page()));
}

#[test]
fn panicking_job_does_not_take_the_next_image_with_it() {
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(1)
        .build()
        .unwrap();
    for inline in [false, true] {
        let (tx, rx) = crossbeam_channel::unbounded();
        for (row, input) in [Input::Panic, Input::Body(png())].into_iter().enumerate() {
            let task = Task::new(input, row, tx.clone());
            if inline {
                pool.install(|| {
                    cpu::available()
                        .recv_timeout(Duration::from_secs(10))
                        .unwrap();
                    task.run(cpu::Permit);
                });
            } else {
                pool.spawn(move || {
                    cpu::available()
                        .recv_timeout(Duration::from_secs(10))
                        .unwrap();
                    task.run(cpu::Permit);
                });
            }
            let event = || rx.recv_timeout(Duration::from_secs(10)).unwrap();
            assert!(matches!(event(),Event::Started(i) if i==row));
            assert!(matches!(event(),Event::Finished(i,img) if i==row && img.is_some()==(row==1)));
        }
        assert!(rx.is_empty());
    }
}

fn response(
    url: Url,
    status: u16,
    body: bytes::Bytes,
) -> (Url, Result<elidex_net::Response, String>) {
    (
        url.clone(),
        Ok(elidex_net::Response {
            url: url.clone(),
            status,
            body,
            headers: vec![],
            version: elidex_net::HttpVersion::H1,
            url_list: vec![url],
            is_redirect_tainted: false,
        }),
    )
}

#[test]
fn successful_pixels_depend_on_the_body_and_a_failed_row_stays_shared() {
    let base = page();
    let inputs = sources(&["ok", "bad", "missing", "broken", "./ok", "./bad"]);
    let main = NetworkHandle::mock_with_responses(vec![
        response(base.join("ok").unwrap(), 200, png()),
        response(base.join("bad").unwrap(), 200, bytes::Bytes::new()),
        response(base.join("missing").unwrap(), 404, png()),
        response(
            base.join("broken").unwrap(),
            404,
            bytes::Bytes::from_static(b"bad"),
        ),
    ]);
    let rows = Driver::new().drive(&base, &main, &inputs);
    assert_eq!(main.drain_recorded_requests().len(), 4);
    assert_eq!(rows.len(), 4);
    for (i, row) in rows.iter().enumerate() {
        assert_eq!(row.targets.len(), if i < 2 { 2 } else { 1 });
        assert_eq!(
            row.image.as_ref().map(|img| (img.width, img.height)),
            (i % 2 == 0).then_some((2, 3))
        );
    }
}

#[test]
fn a_full_single_thread_pool_can_publish_many_images() {
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(1)
        .build()
        .unwrap();
    pool.install(|| {
        let base = page();
        let fixture = png();
        let mut replies = Vec::new();
        let inputs: Vec<_> = (0..257)
            .map(|i| {
                let src = i.to_string();
                replies.push(response(base.join(&src).unwrap(), 200, fixture.clone()));
                ImageSource {
                    entity: Entity::DANGLING,
                    src,
                }
            })
            .collect();
        let main = NetworkHandle::mock_with_responses(replies);
        let rows = Driver::new().drive(&base, &main, &inputs);
        assert_eq!(rows.len(), 257);
        assert!(rows.iter().all(|row| row.image.is_some()));
        assert!(main
            .drain_recorded_requests()
            .iter()
            .zip(&inputs)
            .all(|(req, src)| req.url == base.join(&src.src).unwrap()));
    });
}

#[test]
fn disconnect_keeps_local_images_and_received_bodies() {
    use std::fmt::Write;
    let mut local = String::from("data:image/png,");
    for byte in png() {
        write!(local, "%{byte:02X}").unwrap();
    }
    let main = NetworkHandle::disconnected();
    let inputs = sources(&["unavailable", &local, "unreachable"]);
    let rows = Driver::new().drive(&page(), &main, &inputs);
    assert_eq!(
        rows.iter()
            .map(|row| row.image.is_some())
            .collect::<Vec<_>>(),
        [false, true, false]
    );
    let mut driver = Driver::new();

    driver.positions = 1;
    driver.enqueue(0, Input::Body(png()));
    driver.apply(Notice::Disconnected);
    assert_eq!(driver.positions, 1);
    assert!(driver.tasks.contains_key(&0));
}

#[test]
fn a_worker_start_releases_a_position_before_completion() {
    let mut driver = Driver::new();

    for row in 0..WINDOW {
        driver.positions += 1;
        driver.enqueue(row, Input::Body(png()));
    }
    assert_eq!(driver.positions, WINDOW);
    // Inject a start while the worker still owns the job.
    let task = driver.tasks[&0].clone();
    driver.apply(Notice::Cpu(Event::Started(0)));
    assert_eq!(driver.positions, WINDOW - 1);
    assert_eq!(driver.active, 1);
    driver.positions += 1;
    driver.enqueue(WINDOW, Input::Body(png()));
    assert_eq!(driver.tasks.len(), WINDOW);
    drop(task);
}

#[test]
fn a_queued_reply_beats_expiry_and_terminal_events_are_idempotent() {
    let base = page();
    let main = NetworkHandle::mock_with_responses(vec![response(base.clone(), 200, png())]);
    let mut driver = Driver::new();

    assert!(driver.transport.submit(&main, 0, base));
    driver.positions = 1;
    let Some(Notice::Fetch(FetchEvent::Started(id, at))) = driver.receive(false) else {
        panic!("missing assignment")
    };
    driver.apply(Notice::Fetch(FetchEvent::Started(id, at)));
    let deadline = driver.transport.deadline().unwrap();
    driver.apply(Notice::Fetch(FetchEvent::Started(id, deadline)));
    assert_eq!(driver.transport.deadline(), Some(deadline));
    while let Some(event) = driver.receive(false) {
        driver.apply(event);
    }
    assert!(driver
        .transport
        .expire(deadline + Duration::from_secs(1))
        .is_empty());
    driver.apply(Notice::Fetch(FetchEvent::NotStarted(id)));
    assert_eq!(driver.tasks.len(), 1);
    assert_eq!(driver.positions, 1);
}

#[test]
fn a_wait_for_connection_uses_the_original_response_deadline() {
    // Six HTTP/1.1 connections. A peer holds one for 20 s, the five
    // others return at 16 s. The sixth 16 s image cannot finish by 30 s.
    let main = NetworkHandle::mock_with_responses(vec![]);
    let mut t = Transport::default();
    for row in 0..WINDOW {
        assert!(t.submit(&main, row, page()));
    }
    let ids: Vec<_> = (0..WINDOW).map(|row| t.id_for(row)).collect();
    let start = Instant::now();
    let seconds = Duration::from_secs;
    for &id in &ids {
        t.apply(FetchEvent::Started(id, start));
    }
    assert!(t.expire(start + seconds(16)).is_empty());
    for (i, &id) in ids[..5].iter().enumerate() {
        assert_eq!(
            t.apply(FetchEvent::Response(id, response(page(), 200, png()).1))
                .unwrap()
                .0,
            i
        );
    }
    assert!(t.submit(&main, 6, page()));
    let last = t.id_for(6);
    t.apply(FetchEvent::Started(last, start + seconds(16)));
    assert!(t.expire(start + seconds(20)).is_empty());
    assert_eq!(t.expire(start + seconds(30)), [5]);
    assert!(t
        .apply(FetchEvent::Response(ids[5], response(page(), 200, png()).1))
        .is_none());
    assert!(t.expire(start + seconds(32)).is_empty());
    assert_eq!(
        t.apply(FetchEvent::Response(last, response(page(), 200, png()).1))
            .unwrap()
            .0,
        6
    );
    assert!(t.deadline().is_none());
}
