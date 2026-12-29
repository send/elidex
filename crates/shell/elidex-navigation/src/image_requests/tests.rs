use super::*;
use std::fmt::Write;
use std::time::Duration;

fn page() -> Url {
    Url::parse("https://example.test/page/").unwrap()
}

fn png() -> bytes::Bytes {
    sized_png(2)
}

fn sized_png(width: u32) -> bytes::Bytes {
    let mut data = std::io::Cursor::new(Vec::new());
    image::RgbaImage::new(width, 3)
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

fn register(dom: &mut EcsDom, inputs: &mut [ImageSource]) -> Entity {
    let document = dom.create_document_root();
    let root = dom.create_element_ownerless_fixture("html", elidex_ecs::Attributes::default());
    let _ = dom.append_child(document, root);
    for source in inputs {
        source.entity =
            dom.create_element_ownerless_fixture("img", elidex_ecs::Attributes::default());
        let _ = dom.append_child(root, source.entity);
    }
    document
}

fn publish(main: &NetworkHandle, inputs: &mut [ImageSource]) -> (EcsDom, Vec<Row>) {
    let mut dom = EcsDom::new();
    let document = register(&mut dom, inputs);
    let rows = Driver::new(main.retirement()).drive(
        &mut dom,
        main,
        Parsed::new(document, &page(), inputs),
    );
    (dom, rows)
}

fn test_driver(dom: &mut EcsDom, names: &[&str]) -> Driver {
    let mut inputs = sources(names);
    let document = register(dom, &mut inputs);
    let mut driver = Driver::new(NetworkHandle::disconnected().retirement());
    driver.manual = true;
    let batch = ParsedImageBatch::new(document, &page());
    for (representative, input) in inputs.iter().enumerate() {
        let (attempt, _) = dom
            .bind_parsed_image(&batch, input.entity, &input.src)
            .unwrap()
            .unwrap();
        driver.rows.push(Row {
            representative,
            attempt,
            http_error: None,
            fetch_error: None,
        });
    }
    driver
}

fn drain(driver: &mut Driver, dom: &mut EcsDom) -> Instant {
    loop {
        if let Some((row, reason)) = driver.failures.pop() {
            driver.fail_fetch(dom, row, reason);
            continue;
        }
        let before = Instant::now();
        let Some(event) = driver.receive(false) else {
            return before;
        };
        driver.apply(dom, event);
    }
}

#[test]
fn one_slot_with_delayed_refusals_still_delivers_all_six() {
    let _serial = cpu::serial();
    let main = NetworkHandle::mock_with_responses(vec![]);
    let mut t = Transport::default();
    for row in 0..WINDOW {
        assert!(t.submit(&main, row, page()));
    }
    let fail = |id| FetchEvent::Response(id, Err(String::new()));
    for row in (1..WINDOW).rev() {
        let id = t.id_for(row);
        assert!(t.apply(fail(id)).is_none());
        assert!(t.apply(fail(id)).is_none());
        assert!(!t.can_fill());
        assert!(t.retry().is_none());
    }
    // The first row starts immediately. The others retry in refusal order.
    for row in std::iter::once(0).chain((1..WINDOW).rev()) {
        if row != 0 {
            assert_eq!(t.retry(), Some(row));
            assert!(t.submit(&main, row, page()));
        }
        assert!(t.retry().is_none());
        let id = t.id_for(row);
        t.apply(FetchEvent::Started(id, Instant::now()));
        let (delivered, reply) = t
            .apply(FetchEvent::Response(id, response(page(), 200, png()).1))
            .unwrap();
        assert_eq!(delivered, row);
        assert_eq!(reply.unwrap().body, png());
    }
    assert!(t.submit(&main, WINDOW, page()));
    assert!(matches!(
        t.apply(fail(t.id_for(WINDOW))),
        Some((WINDOW, Err(_)))
    ));
    assert!(t.retry().is_none());
}

#[test]
fn silence_guard_and_late_start_are_distinct() {
    let _serial = cpu::serial();
    let main = NetworkHandle::mock_with_responses(vec![]);
    let mut t = Transport::default();
    assert!(t.submit(&main, 0, page()));
    let guard = t.deadline().unwrap();
    let id = t.id_for(0);
    let before_guard = |secs| guard.checked_sub(Duration::from_secs(secs)).unwrap();
    assert!(t.expire(before_guard(29)).is_empty());
    let assigned = before_guard(31);
    t.apply(FetchEvent::Started(id, assigned));
    assert_eq!(t.deadline(), Some(assigned + Duration::from_secs(60)));
    assert!(t.expire(assigned + Duration::from_secs(59)).is_empty());
    assert_eq!(t.expire(assigned + Duration::from_secs(60)), [0]);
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
    let _serial = cpu::serial();
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(1)
        .build()
        .unwrap();
    for inline in [false, true] {
        let (tx, rx) = crossbeam_channel::unbounded();
        let jobs = cpu::Jobs::new(NetworkHandle::disconnected().retirement(), tx);
        for (row, input) in [Input::Panic, Input::Body(png())].into_iter().enumerate() {
            let task = Task::new(&jobs, input, row, None).unwrap();
            if inline {
                pool.install(|| {
                    cpu::available()
                        .recv_timeout(Duration::from_secs(60))
                        .unwrap();
                    task.run(cpu::Permit);
                });
            } else {
                pool.spawn(move || {
                    cpu::available()
                        .recv_timeout(Duration::from_secs(60))
                        .unwrap();
                    task.run(cpu::Permit);
                });
            }
            let event = || rx.recv_timeout(Duration::from_secs(60)).unwrap();
            assert!(matches!(event(),Event::Started(i) if i==row));
            assert!(
                matches!(event(),Event::Finished(i) if i==row && jobs.image(i).is_some()==(row==1))
            );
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
    let _serial = cpu::serial();
    let base = page();
    let mut inputs = sources(&["ok", "bad", "missing", "broken", "./ok", "./bad"]);
    let main = NetworkHandle::mock_with_responses(vec![
        response(base.join("ok").unwrap(), 200, png()),
        response(base.join("bad").unwrap(), 200, bytes::Bytes::new()),
        response(base.join("missing").unwrap(), 404, sized_png(7)),
        response(
            base.join("broken").unwrap(),
            404,
            bytes::Bytes::from_static(b"bad"),
        ),
    ]);
    let (dom, rows) = publish(&main, &mut inputs);
    assert_eq!(main.drain_recorded_requests().len(), 4);
    assert_eq!(rows.len(), 4);
    for (i, source) in inputs.iter().enumerate() {
        assert_eq!(
            dom.image_dimensions(source.entity),
            [Some((2, 3)), None, Some((7, 3)), None, Some((2, 3)), None][i]
        );
    }
}

#[test]
fn a_full_single_thread_pool_can_publish_many_images() {
    let _serial = cpu::serial();
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(1)
        .build()
        .unwrap();
    pool.install(|| {
        let base = page();
        let fixture = png();
        let mut replies = Vec::new();
        let mut inputs: Vec<_> = (0..257)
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
        let (dom, rows) = publish(&main, &mut inputs);
        assert_eq!(rows.len(), 257);
        assert!(rows.iter().all(|row| dom
            .image_for_paint(inputs[row.representative].entity)
            .is_some()));
        assert!(main
            .drain_recorded_requests()
            .iter()
            .zip(&inputs)
            .all(|(req, src)| req.url == base.join(&src.src).unwrap()));
    });
}

#[test]
fn disconnect_keeps_local_images_and_received_bodies() {
    let _serial = cpu::serial();
    let mut local = String::from("data:image/png,");
    for byte in png() {
        write!(local, "%{byte:02X}").unwrap();
    }
    let main = NetworkHandle::disconnected();
    let mut inputs = sources(&["unavailable", &local, "unreachable"]);
    let (dom, rows) = publish(&main, &mut inputs);
    assert_eq!(
        rows.iter()
            .map(|row| dom
                .image_for_paint(inputs[row.representative].entity)
                .is_some())
            .collect::<Vec<_>>(),
        [false, true, false]
    );
    let mut world = EcsDom::new();
    let mut driver = test_driver(&mut world, &["a", "b"]);
    let main = NetworkHandle::mock_with_responses(vec![]);
    let (tx, rx) = crossbeam_channel::unbounded();
    driver.events = Some(rx);
    for (i, src) in ["a", "b"].into_iter().enumerate() {
        let url = page().join(src).unwrap();
        assert!(driver.transport.submit(&main, i, url));
    }
    driver.positions = 2;
    let id = driver.transport.id_for(0);
    tx.send(FetchEvent::Response(id, response(page(), 404, png()).1))
        .unwrap();
    drop(tx);
    let reply = driver.receive(true).unwrap();
    assert!(matches!(reply, Notice::Fetch(FetchEvent::Response(received, _)) if received == id));
    driver.apply(&mut world, reply);
    driver.step(
        &mut world,
        &main,
        &mut Parsed::new(Entity::DANGLING, &page(), &[]),
        BUDGET,
    );
    assert!(driver.transport.subscription.is_none());
    assert_eq!(driver.positions, 1);
    assert!(driver.tasks.iter().any(|task| task.row == 0));
    assert_eq!(driver.rows[0].http_error, Some(404));
    assert_eq!(
        driver.rows[1].fetch_error.as_deref(),
        Some("broker disconnected")
    );
}

#[test]
fn a_worker_start_releases_a_position_before_completion() {
    let _serial = cpu::serial();
    let mut world = EcsDom::new();
    let mut driver = test_driver(&mut world, &[""]);

    let (release, blocked) = crossbeam_channel::bounded(1);
    for row in 0..WINDOW {
        driver.positions += 1;
        driver.enqueue(
            row,
            if row == 0 {
                Input::Block(blocked.clone())
            } else {
                Input::Body(png())
            },
        );
    }
    assert_eq!(driver.positions, WINDOW);
    let task = driver
        .tasks
        .iter()
        .find(|task| task.row == 0)
        .unwrap()
        .clone();
    rayon::spawn(move || {
        cpu::available().recv().unwrap();
        task.run(cpu::Permit);
    });
    let started = driver.rx.recv_timeout(Duration::from_secs(60)).unwrap();
    assert!(matches!(started, Event::Started(0)));
    driver.apply(&mut world, Notice::Cpu(started));
    assert_eq!(driver.positions, WINDOW - 1);
    assert_eq!(driver.active, 1);
    driver.positions += 1;
    driver.enqueue(WINDOW, Input::Body(png()));
    assert_eq!(driver.tasks.len(), WINDOW);
    assert!(driver.rx.is_empty());
    release.send(()).unwrap();
    assert!(matches!(
        driver.rx.recv_timeout(Duration::from_secs(60)),
        Ok(Event::Finished(0))
    ));
}

#[test]
fn a_queued_reply_beats_expiry_and_terminal_events_are_idempotent() {
    let _serial = cpu::serial();
    let base = page();
    let main = NetworkHandle::mock_with_responses(vec![response(base.clone(), 200, png())]);
    let mut world = EcsDom::new();
    let mut driver = test_driver(&mut world, &[""]);

    assert!(driver.transport.submit(&main, 0, base));
    driver.positions = 1;
    let Some(Notice::Fetch(FetchEvent::Started(id, at))) = driver.receive(false) else {
        panic!("missing assignment")
    };
    driver.apply(&mut world, Notice::Fetch(FetchEvent::Started(id, at)));
    let deadline = driver.transport.deadline().unwrap();
    driver.apply(&mut world, Notice::Fetch(FetchEvent::Started(id, deadline)));
    assert_eq!(driver.transport.deadline(), Some(deadline));
    while let Some(event) = driver.receive(false) {
        driver.apply(&mut world, event);
    }
    assert!(driver
        .transport
        .expire(deadline + Duration::from_secs(1))
        .is_empty());
    driver.apply(&mut world, Notice::Fetch(FetchEvent::NotStarted(id)));
    assert_eq!(driver.tasks.len(), 1);
    assert_eq!(driver.positions, 1);
}

#[test]
fn a_wait_for_connection_preserves_time_for_the_sixth_image() {
    let _serial = cpu::serial();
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
    assert!(t.expire(start + seconds(30)).is_empty());
    assert!(t.expire(start + seconds(32)).is_empty());
    assert!(t
        .apply(FetchEvent::Response(ids[5], response(page(), 200, png()).1))
        .is_some());
    assert_eq!(
        t.apply(FetchEvent::Response(last, response(page(), 200, png()).1))
            .unwrap()
            .0,
        6
    );
    assert!(t.deadline().is_none());
}

#[test]
fn empty_poll_before_a_pause_cannot_expire_an_arriving_reply() {
    let _serial = cpu::serial();
    for started in [true, false] {
        let mut world = EcsDom::new();
        let mut driver = test_driver(&mut world, &[""]);
        let main = NetworkHandle::mock_with_responses(vec![]);
        let (tx, rx) = crossbeam_channel::unbounded();
        driver.events = Some(rx);
        assert!(driver.transport.submit(&main, 0, page()));
        driver.positions = 1;
        let id = driver.transport.id_for(0);
        if started {
            tx.send(FetchEvent::Started(id, Instant::now())).unwrap();
        }
        let snapshot = drain(&mut driver, &mut world);
        let deadline = driver.transport.deadline().unwrap();
        assert!(snapshot < deadline);
        tx.send(FetchEvent::Response(id, response(page(), 200, png()).1))
            .unwrap();
        assert!(driver.transport.expire(snapshot).is_empty());
        driver.step(
            &mut world,
            &main,
            &mut Parsed::new(Entity::DANGLING, &page(), &[]),
            BUDGET,
        );
        assert!(driver
            .transport
            .expire(deadline + Duration::from_millis(100))
            .is_empty());
        assert!(driver.tasks.iter().any(|task| task.row == 0));
    }
}

#[test]
fn failures_preserve_the_broker_reason_and_start_timeout() {
    let _serial = cpu::serial();
    let main =
        NetworkHandle::mock_with_responses(vec![(page(), Err("connection refused".to_owned()))]);
    let (_, rows) = publish(&main, &mut sources(&[""]));
    assert_eq!(rows[0].fetch_error.as_deref(), Some("connection refused"));
    let mut transport = Transport::default();
    assert!(transport.submit(&main, 0, page()));
    let id = transport.id_for(0);
    let (_, result) = transport.apply(FetchEvent::NotStarted(id)).unwrap();
    assert_eq!(result.unwrap_err(), "start timed out");
}

#[test]
fn local_image_at_the_raw_payload_limit_and_one_byte_over() {
    let _serial = cpu::serial();
    let mut payload = String::new();
    for byte in png() {
        write!(payload, "%{byte:02X}").unwrap();
    }
    // The PNG ends at IEND. Padding after it changes only the parser input size.
    payload.extend(std::iter::repeat_n('x', 2 * 1024 * 1024 - payload.len()));
    let exact = format!("data:image/png,{payload}");
    let over = format!("{exact}x");
    let main = NetworkHandle::mock_with_responses(vec![]);
    let mut inputs = sources(&[&exact, &over]);
    let (dom, rows) = publish(&main, &mut inputs);
    assert_eq!(rows.len(), 2);
    assert!(main.drain_recorded_requests().is_empty());
    assert_eq!(dom.image_dimensions(inputs[0].entity), Some((2, 3)));
    assert!(dom.image_for_paint(inputs[1].entity).is_none());
}

#[test]
fn budget_cut_after_start_preserves_the_queued_response() {
    let _serial = cpu::serial();
    let mut dom = EcsDom::new();
    let mut driver = test_driver(&mut dom, &["a", "b"]);
    let main = NetworkHandle::mock_with_responses(vec![]);
    let base = page();
    let mut parsed = Parsed::new(Entity::DANGLING, &base, &[]);
    let (tx, rx) = crossbeam_channel::unbounded();
    driver.events = Some(rx);
    for row in 0..2 {
        assert!(driver.transport.submit(&main, row, page()));
        driver.positions += 1;
        let id = driver.transport.id_for(row);
        tx.send(FetchEvent::Started(
            id,
            Instant::now().checked_sub(Duration::from_secs(61)).unwrap(),
        ))
        .unwrap();
    }
    let id = driver.transport.id_for(1);
    tx.send(FetchEvent::Response(id, response(page(), 200, png()).1))
        .unwrap();
    for budget in [2, 1] {
        assert!(matches!(
            driver.step(&mut dom, &main, &mut parsed, budget),
            Progress::Runnable
        ));
    }
    assert!(driver.tasks.iter().any(|task| task.row == 1));
    assert_eq!(driver.positions, 2);
    let late = driver.transport.id_for(0);
    driver.step(&mut dom, &main, &mut parsed, 1);
    assert_eq!(driver.failures.len(), 1);
    tx.send(FetchEvent::Response(late, response(page(), 200, png()).1))
        .unwrap();
    assert!(matches!(
        driver.step(&mut dom, &main, &mut parsed, BUDGET),
        Progress::Waiting
    ));
    assert_eq!(driver.positions, 1);
    assert_eq!(
        driver.rows[0].fetch_error.as_deref(),
        Some("request timed out")
    );
    assert!(!driver.tasks.iter().any(|task| task.row == 0));
}

#[test]
fn disconnected_submissions_yield_even_between_rejection_and_publication() {
    let _serial = cpu::serial();
    let mut dom = EcsDom::new();
    let mut inputs: Vec<_> = (0..2048)
        .map(|i| ImageSource {
            entity: Entity::DANGLING,
            src: i.to_string(),
        })
        .collect();
    let document = register(&mut dom, &mut inputs);
    let base = page();
    let mut parsed = Parsed::new(document, &base, &inputs);
    let main = NetworkHandle::disconnected();
    let mut driver = Driver::new(main.retirement());
    driver.step(&mut dom, &main, &mut parsed, 1);
    assert_eq!(driver.positions, 1);
    assert_eq!(driver.failures.len(), 1);
    assert!(driver.rows[0].fetch_error.is_none());
    let mut turns = 0;
    while matches!(
        driver.step(&mut dom, &main, &mut parsed, BUDGET),
        Progress::Runnable
    ) {
        turns += 1;
        assert!(turns <= 64);
        assert!(driver.positions <= 1);
        if turns == 1 {
            let (_, other) = publish(&main, &mut sources(&["data:,short"]));
            assert_eq!(other.len(), 1);
        }
    }
    assert_eq!(turns, 63);
    assert_eq!(driver.positions, 0);
    assert_eq!(driver.rows.len(), inputs.len());
    assert!(driver.rows.iter().all(|r| r.fetch_error.is_some()));
}

#[test]
fn late_events_drain_before_a_deferred_retry() {
    let _serial = cpu::serial();
    let mut dom = EcsDom::new();
    let mut driver = test_driver(&mut dom, &["a", "b"]);
    let base = page();
    let inputs = sources(&["a", "b"]);
    let mut parsed = Parsed::new(Entity::DANGLING, &base, &inputs);
    parsed.next = inputs.len();
    let main = NetworkHandle::mock_with_responses(vec![]);
    let (tx, rx) = crossbeam_channel::unbounded();
    driver.events = Some(rx);
    for row in 0..2 {
        assert!(driver.transport.submit(&main, row, page()));
        driver.positions += 1;
    }
    let refused = driver.transport.id_for(1);
    tx.send(FetchEvent::Response(refused, Err(String::new())))
        .unwrap();
    tx.send(FetchEvent::NotStarted(driver.transport.id_for(0)))
        .unwrap();
    for _ in 0..BUDGET {
        tx.send(FetchEvent::NotStarted(refused)).unwrap();
    }
    driver.step(&mut dom, &main, &mut parsed, BUDGET);
    assert_eq!(driver.positions, 1);
    assert!(!driver.transport.can_fill());
    assert!(matches!(
        driver.step(&mut dom, &main, &mut parsed, BUDGET),
        Progress::Waiting
    ));
    assert_ne!(driver.transport.id_for(1), refused);
    assert_eq!(driver.positions, 1);
}

#[test]
fn refusal_during_resolution_retries_after_the_new_peer_succeeds() {
    let _serial = cpu::serial();
    let mut dom = EcsDom::new();
    let mut inputs = sources(&["a", "b"]);
    let document = register(&mut dom, &mut inputs);
    let base = page();
    let mut parsed = Parsed::new(document, &base, &inputs);
    let main = NetworkHandle::mock_with_responses(vec![]);
    let mut driver = Driver::new(main.retirement());
    let (tx, rx) = crossbeam_channel::unbounded();
    driver.events = Some(rx);
    driver.step(&mut dom, &main, &mut parsed, 1);
    let first = driver.transport.id_for(0);
    // The owner already observed Empty. The refusal is waiting by
    // the time the second URL has been resolved.
    tx.send(FetchEvent::Response(first, Err(String::new())))
        .unwrap();
    driver.inspect(&mut dom, &main, &mut parsed);
    driver.step(&mut dom, &main, &mut parsed, BUDGET);
    assert!(driver.rows[0].fetch_error.is_none());
    assert!(!driver.transport.can_fill());
    for row in [1, 0] {
        let id = driver.transport.id_for(row);
        assert_ne!(id, first);
        tx.send(FetchEvent::Response(id, response(page(), 200, png()).1))
            .unwrap();
        driver.step(&mut dom, &main, &mut parsed, BUDGET);
    }
    driver.drive(&mut dom, &main, parsed);
    for input in inputs {
        assert_eq!(dom.image_dimensions(input.entity), Some((2, 3)));
    }
}

#[test]
fn expiry_snapshot_settles_one_row_per_operation() {
    let _serial = cpu::serial();
    let mut dom = EcsDom::new();
    let mut driver = test_driver(&mut dom, &["a", "b", "c"]);
    let main = NetworkHandle::mock_with_responses(vec![]);
    let (_tx, rx) = crossbeam_channel::unbounded();
    driver.events = Some(rx);
    let base = page();
    let mut parsed = Parsed::new(Entity::DANGLING, &base, &[]);
    let at = Instant::now().checked_sub(Duration::from_secs(61)).unwrap();
    for row in 0..3 {
        assert!(driver.transport.submit(&main, row, page()));
        driver.positions += 1;
        driver
            .transport
            .apply(FetchEvent::Started(driver.transport.id_for(row), at));
    }
    for n in (0..=3).rev() {
        driver.step(&mut dom, &main, &mut parsed, 1);
        assert!(driver.transport.deadline().is_none());
        assert_eq!(driver.positions, n);
        assert_eq!(driver.failures.len(), n);
        assert_eq!(
            driver
                .rows
                .iter()
                .filter(|row| row.fetch_error.is_some())
                .count(),
            3 - n
        );
    }
}

#[test]
fn owner_stops_taking_permits_between_claim_and_start() {
    let _serial = cpu::serial();
    let mut dom = EcsDom::new();
    let mut driver = test_driver(&mut dom, &["a"]);
    driver.manual = false;
    let take = || {
        cpu::available()
            .recv_timeout(Duration::from_secs(60))
            .unwrap();
        cpu::Permit
    };
    let callback = take();
    let spare = take();
    driver.positions = 1;
    driver.enqueue(0, Input::Body(png()));
    let claimed = cpu::claim().unwrap();
    drop(spare);
    let event = driver.receive(true).unwrap();
    assert!(matches!(event, Notice::Inline(_)));
    driver.apply(&mut dom, event);
    assert!(!driver.can_claim);
    assert!(!cpu::available().is_empty());
    assert!(driver.rx.is_empty());
    claimed.run(callback);
    assert!(matches!(
        driver.receive(true),
        Some(Notice::Cpu(Event::Started(0)))
    ));
}

#[test]
fn root_end_wakes_publication_while_the_last_decoder_is_running() {
    let _serial = cpu::serial();
    let process = elidex_net::broker::spawn_network_process(elidex_net::NetClient::new());
    let (root, main) = process.create_root();
    let mut driver = Driver::new(main.retirement());
    let (release, blocked) = crossbeam_channel::bounded(1);
    driver.positions = 1;
    driver.enqueue(0, Input::Block(blocked));
    let start = driver.rx.recv_timeout(Duration::from_secs(60)).unwrap();
    assert!(matches!(start, Event::Started(0)));
    let mut dom = EcsDom::new();
    driver.apply(&mut dom, Notice::Cpu(start));
    let (ready, wait) = crossbeam_channel::bounded(1);
    let (done, returned) = crossbeam_channel::bounded(1);
    let thread = std::thread::spawn(move || {
        let mut world = EcsDom::new();
        let base = page();
        let mut parsed = Parsed::new(Entity::DANGLING, &base, &[]);
        assert!(matches!(
            driver.step(&mut world, &main, &mut parsed, BUDGET),
            Progress::Waiting
        ));
        ready.send(()).unwrap();
        let notice = driver.receive(true).unwrap();
        assert!(matches!(notice, Notice::Cpu(Event::Retired)));
        driver.apply(&mut world, notice);
        assert!(matches!(
            driver.step(&mut world, &main, &mut parsed, BUDGET),
            Progress::Done
        ));
        done.send(()).unwrap();
    });
    wait.recv_timeout(Duration::from_secs(60)).unwrap();
    let (ended, end_notice) = crossbeam_channel::bounded(1);
    let closer = std::thread::spawn(move || {
        root.end();
        ended.send(()).unwrap();
        process
    });
    end_notice.recv_timeout(Duration::from_secs(60)).unwrap();
    let process = closer.join().unwrap();
    returned.recv_timeout(Duration::from_secs(60)).unwrap();
    thread.join().unwrap();
    release.send(()).unwrap();
    let take = || {
        cpu::available()
            .recv_timeout(Duration::from_secs(60))
            .unwrap();
        cpu::Permit
    };
    drop([take(), take()]);
    process.shutdown();
}

#[test]
fn root_end_releases_queued_bodies_and_unread_pixels() {
    let _serial = cpu::serial();
    let process = elidex_net::broker::spawn_network_process(elidex_net::NetClient::new());
    let (root, main) = process.create_root();
    let mut driver = Driver::new(main.retirement());
    driver.manual = true;
    let owner = Arc::new(vec![1u8; 4]);
    let weak = Arc::downgrade(&owner);
    driver.enqueue(
        0,
        Input::Pixels(elidex_ecs::ImageData {
            width: 1,
            height: 1,
            pixels: elidex_ecs::Blob::new(owner),
        }),
    );
    cpu::available()
        .recv_timeout(Duration::from_secs(60))
        .unwrap();
    driver
        .tasks
        .iter()
        .find(|task| task.row == 0)
        .unwrap()
        .run(cpu::Permit);
    assert!(matches!(driver.rx.try_recv(), Ok(Event::Started(0))));
    let body = png();
    driver.enqueue(1, Input::Body(body.clone()));
    assert!(!body.is_unique());
    assert!(weak.upgrade().is_some());
    root.end();
    assert!(weak.upgrade().is_none());
    assert!(body.is_unique());
    let Event::Finished(0) = driver.rx.try_recv().unwrap() else {
        panic!("missing completion")
    };
    assert!(driver.jobs.image(0).is_none());
    assert!(matches!(driver.rx.try_recv(), Ok(Event::Retired)));
    driver.enqueue(2, Input::Local(page()));
    assert!(!driver.tasks.iter().any(|task| task.row == 2));
    cpu::available()
        .recv_timeout(Duration::from_secs(60))
        .unwrap();
    driver
        .tasks
        .iter()
        .find(|task| task.row == 1)
        .unwrap()
        .run(cpu::Permit);
    assert!(driver.rx.is_empty());
    process.shutdown();
}

#[test]
fn ending_many_documents_releases_all_queued_inputs() {
    let _serial = cpu::serial();
    let process = elidex_net::broker::spawn_network_process(elidex_net::NetClient::new());
    let (root, main) = process.create_root();
    let take = || {
        cpu::available()
            .recv_timeout(Duration::from_secs(60))
            .unwrap();
        cpu::Permit
    };
    let permits = [take(), take()];
    let body = png();
    let mut documents = Vec::new();
    for _ in 0..101 {
        let mut driver = Driver::new(main.retirement());
        for row in 0..WINDOW {
            driver.enqueue(row, Input::Body(body.clone()));
        }
        documents.push(driver);
    }
    assert!(!body.is_unique());
    let start = Instant::now();
    root.end();
    assert!(body.is_unique());
    drop(documents);
    eprintln!("101 documents, 606 queued inputs: {:?}", start.elapsed());
    drop(permits);
    process.shutdown();
}

#[test]
fn retired_document_does_not_return_a_pending_attempt() {
    let _serial = cpu::serial();
    let process = elidex_net::broker::spawn_network_process(elidex_net::NetClient::new());
    let (root, main) = process.create_root();
    let mut dom = EcsDom::new();
    let mut inputs = sources(&["data:,first"]);
    let document = register(&mut dom, &mut inputs);
    let base = page();
    let mut driver = Driver::new(main.retirement());
    driver.manual = true;
    let mut parsed = Parsed::new(document, &base, &inputs);
    driver.step(&mut dom, &main, &mut parsed, 1);
    assert_eq!(driver.tasks.len(), 1);
    root.end();
    assert!(matches!(
        driver.step(&mut dom, &main, &mut parsed, 1),
        Progress::Done
    ));
    let batch = ParsedImageBatch::new(document, &base);
    assert!(dom
        .bind_parsed_image(&batch, inputs[0].entity, &inputs[0].src)
        .unwrap()
        .is_some());
    process.shutdown();
}

fn ordinary_request_expires(main: &elidex_net::broker::NetworkHandle, url: Url, limit: Duration) {
    let ordinary = main.subscribe_fetches(limit).unwrap();
    let id = ordinary
        .submit(crate::loader::make_get_request(url), None)
        .unwrap();
    assert!(matches!(ordinary.recv_timeout(limit), Ok(FetchEvent::Started(key, _)) if key == id));
    assert!(
        matches!(ordinary.recv_timeout(limit), Ok(FetchEvent::Response(key, Err(_))) if key == id)
    );
}

#[test]
fn staged_image_precedes_expiry_and_is_released_on_root_end() {
    use elidex_net::{broker::spawn_network_process, NetClient, NetClientConfig, TransportConfig};
    use std::io::{Read, Write};
    let _serial = cpu::serial();
    let limit = Duration::from_secs(10);
    let process = spawn_network_process(NetClient::with_config(NetClientConfig {
        transport: TransportConfig {
            allow_private_ips: true,
            request_timeout: Duration::ZERO,
            ..Default::default()
        },
        ..Default::default()
    }));
    for (silent, retire) in [(false, false), (true, false), (false, true)] {
        let (root, main) = process.create_root();
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url: Url = format!("http://{}/", listener.local_addr().unwrap())
            .parse()
            .unwrap();
        ordinary_request_expires(&main, url.clone(), limit);
        let (tx, connections) = crossbeam_channel::unbounded();
        let server = std::thread::spawn(move || {
            for _ in 0..2 {
                let (mut socket, _) = listener.accept().unwrap();
                socket.set_read_timeout(Some(limit)).unwrap();
                assert!(socket.read(&mut [0; 1024]).unwrap() > 0);
                tx.send(socket).unwrap();
            }
        });
        let mut dom = EcsDom::new();
        let mut driver = Driver::new(main.retirement());
        driver.rows = std::mem::take(&mut test_driver(&mut dom, &["a", "b"]).rows);
        driver.manual = true;
        driver.positions = 2;
        driver.transport.subscription = Some(main.subscribe_fetches(limit).unwrap().into_images());
        let mut submit = |driver: &mut Driver, row, consume| {
            assert!(driver.transport.submit(&main, row, url.clone()));
            let id = driver.transport.id_for(row);
            let socket = connections.recv_timeout(limit).unwrap();
            if consume {
                let notice = driver.receive(false).unwrap();
                assert!(
                    matches!(&notice,Notice::Fetch(FetchEvent::Started(actual,_)) if *actual==id)
                );
                driver.apply(&mut dom, notice);
            }
            (id, socket)
        };
        let (a, mut first) = submit(&mut driver, 0, true);
        let hold = driver
            .transport
            .subscription
            .as_ref()
            .unwrap()
            .hold_response(a);
        let second = (!silent).then(|| submit(&mut driver, 1, true));
        let bytes = png();
        write!(
            first,
            "HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Length: {}\r\n\r\n",
            bytes.len()
        )
        .unwrap();
        first.write_all(&bytes).unwrap();
        let (body, flush) = hold();
        let (b, _socket) = second.unwrap_or_else(|| submit(&mut driver, 1, false));
        server.join().unwrap();
        assert_eq!(body, bytes);
        assert!(driver.receive(false).is_none());
        driver.transport.force_expiry(a, false);
        driver.transport.force_expiry(b, silent);
        let base = page();
        let mut input = Parsed::new(Entity::DANGLING, &base, &[]);
        driver.step(&mut dom, &main, &mut input, 1);
        assert_eq!(driver.failures.len(), 1);
        assert_eq!(driver.failures[0].0, 1);
        assert_eq!(driver.transport.subscription.is_none(), silent);
        if !silent {
            assert_eq!(driver.transport.cancelled, [b]);
        }
        assert!(!body.is_unique());
        assert!(driver.tasks.is_empty());
        if retire {
            root.end();
            assert!(body.is_unique());
            driver
                .jobs
                .stage((0, response(page(), 200, body.clone()).1));
            assert!(body.is_unique());
        } else {
            driver.step(&mut dom, &main, &mut input, 1);
            assert_eq!(driver.tasks.len(), 1);
            assert_eq!(driver.tasks[0].row, 0);
        }
        flush();
    }
}
