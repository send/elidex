use super::*;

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
        let bases = page_bases();
        let mut parsed = Parsed::new(Entity::DANGLING, &bases, &[]);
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
    driver.enqueue(2, Input::Body(png()));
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
fn local_request_limit_prevents_cpu_submission() {
    let _serial = cpu::serial();
    let calls = elidex_net::data_url::test_decode_calls;
    let before = calls();
    let process = elidex_net::broker::spawn_network_process(elidex_net::NetClient::new());
    let (_root, main) = process.create_root();
    let mut driver = Driver::new(main.retirement());
    driver.manual = true;
    let full = main.test_hold_tree_metadata();
    let url = Url::parse("data:image/png,invalid").unwrap();
    driver.submit(&main, 0, url.clone());
    assert!(driver.tasks.is_empty());
    assert_eq!(driver.failures.len(), 1);
    assert_eq!(calls(), before);
    drop(full);
    driver.submit(&main, 1, url.clone());
    assert_eq!(driver.tasks.len(), 1);
    assert_eq!(
        main.test_request_usage(),
        (1, 0, url.as_str().len() as u64 + 3)
    );
    assert_eq!(calls(), before);
    cpu::available()
        .recv_timeout(Duration::from_secs(60))
        .unwrap();
    driver.tasks.pop().unwrap().run(cpu::Permit);
    assert_eq!(calls(), before + 1);
    assert_eq!(main.test_request_usage(), (0, 0, 0));
    driver.submit(&main, 2, url);
    assert_eq!(main.test_request_usage().0, 1);
    drop(driver);
    assert_eq!(calls(), before + 1);
    assert_eq!(main.test_request_usage(), (0, 0, 0));
    process.shutdown();
}

#[test]
fn local_image_reservations_end_on_decode_failure_success_or_retirement() {
    let _serial = cpu::serial();
    let process = elidex_net::broker::spawn_network_process(elidex_net::NetClient::new());
    let (root, main) = process.create_root();
    let mut driver = Driver::new(main.retirement());
    driver.manual = true;
    let mut valid = String::from("data:image/png,");
    for byte in png() {
        write!(valid, "%{byte:02X}").unwrap();
    }
    for (row, src) in ["data:bad", "data:image/png,broken", &valid]
        .into_iter()
        .enumerate()
    {
        driver.submit(&main, row, Url::parse(src).unwrap());
        assert_eq!(main.test_request_usage().0, 1);
        cpu::available()
            .recv_timeout(Duration::from_secs(60))
            .unwrap();
        driver.tasks.pop().unwrap().run(cpu::Permit);
        assert_eq!(main.test_request_usage(), (0, 0, 0));
        assert_eq!(driver.jobs.image(row).is_some(), row == 2);
    }
    driver.submit(&main, 3, Url::parse(&valid).unwrap());
    assert_eq!(main.test_request_usage().0, 1);
    root.end();
    assert_eq!(main.test_request_usage(), (0, 0, 0));
    drop(driver);
    assert_eq!(main.test_request_usage(), (0, 0, 0));
    process.shutdown();
}
