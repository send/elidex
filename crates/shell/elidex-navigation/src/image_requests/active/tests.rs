use super::*;
use crate::image_requests::cpu;
use elidex_ecs::Entity;
use elidex_net::broker::FetchEvent;
use elidex_plugin::{
    background::{BackgroundImage, BackgroundList, BackgroundLists},
    ComputedStyle,
};

fn select(dom: &mut EcsDom, document: Entity, source: Entity, url: &str) -> BackgroundChanges {
    let mut lists = BackgroundLists::initial().clone();
    lists.images =
        BackgroundList::from_values([BackgroundImage::Url(url.to_owned())].into_iter()).unwrap();
    let style = ComputedStyle {
        background_lists: Some(Arc::new(lists)),
        ..ComputedStyle::default()
    };
    dom.world_mut().insert_one(source, style).unwrap();
    dom.reconcile_backgrounds(document, [(source, 0)])
}

fn fixture() -> (EcsDom, Entity, Entity) {
    let mut dom = EcsDom::new();
    let document = dom.create_document_root();
    let source = dom.create_element_ownerless_fixture("div", elidex_ecs::Attributes::default());
    let _ = dom.append_child(document, source);
    (dom, document, source)
}

#[test]
fn cancelled_id_cannot_settle_the_next_request_in_the_same_row() {
    let (mut dom, document, source) = fixture();
    let main = NetworkHandle::mock_with_responses(vec![]);
    let (tx, rx) = crossbeam_channel::unbounded();
    let mut driver = Driver::new(main.retirement());
    driver.events = Some(rx);
    let mut requests = BackgroundRequests {
        driver: Some(driver),
        ..BackgroundRequests::default()
    };
    requests.update(select(&mut dom, document, source, "https://example.test/a"));
    requests.step(&mut dom, &main);
    let old = requests.driver.as_ref().unwrap().transport.id_for(0);
    requests.update(select(&mut dom, document, source, "https://example.test/b"));
    requests.step(&mut dom, &main);
    let new = requests.driver.as_ref().unwrap().transport.id_for(0);
    assert_ne!(old, new);
    tx.send(FetchEvent::NotStarted(old)).unwrap();
    requests.step(&mut dom, &main);
    assert_eq!(requests.driver.as_ref().unwrap().transport.id_for(0), new);
    tx.send(FetchEvent::NotStarted(new)).unwrap();
    requests.step(&mut dom, &main);
    assert!(requests.driver.is_none());
    assert!(requests.deadline(Instant::now()).is_none());
}

#[test]
fn last_use_cancels_queued_cpu_work_and_wakes_the_waiter() {
    let _serial = cpu::serial();
    let (mut dom, document, source) = fixture();
    let main = NetworkHandle::mock_with_responses(vec![]);
    let mut driver = Driver::new(main.retirement());
    driver.manual = true;
    let mut requests = BackgroundRequests {
        driver: Some(driver),
        ..BackgroundRequests::default()
    };
    requests.update(select(&mut dom, document, source, "data:,first"));
    requests.update(select(&mut dom, document, source, "data:,second"));
    requests.step(&mut dom, &main);
    let live = requests.driver.as_ref().unwrap();
    assert_eq!(live.positions, 1);
    assert!(live.transport.subscription.is_none());
    requests.update(dom.reconcile_backgrounds(document, []));
    {
        let mut wait = crossbeam_channel::Select::new();
        requests.register(&mut wait);
        assert!(wait.try_ready().is_ok());
    }
    requests.step(&mut dom, &main);
    assert!(requests.driver.is_none());
    assert_eq!(dom.image_paint_revision(document), 0);
}

#[test]
fn live_background_last_release_discards_finished_unread_pixels() {
    let _serial = cpu::serial();
    let (mut dom, document, source) = fixture();
    let main = NetworkHandle::mock_with_responses(vec![]);
    let mut driver = Driver::new(main.retirement());
    driver.manual = true;
    let mut requests = BackgroundRequests {
        driver: Some(driver),
        ..BackgroundRequests::default()
    };
    let red="data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR4nGP4z8DwHwAFAAH/iZk9HQAAAABJRU5ErkJggg==";
    requests.update(select(&mut dom, document, source, red));
    requests.step(&mut dom, &main);
    let driver = requests.driver.as_ref().unwrap();
    cpu::available()
        .recv_timeout(std::time::Duration::from_secs(60))
        .unwrap();
    driver.tasks[0].run(cpu::Permit);
    assert_eq!(driver.rx.len(), 2);
    requests.update(dom.reconcile_backgrounds(document, []));
    requests.step(&mut dom, &main);
    assert!(!requests.busy());
    assert_eq!(dom.image_paint_revision(document), 0);
    assert!(dom.background_source(source).image(0).is_none());
}

#[test]
fn queued_background_decode_observes_the_original_connection_before_rescan() {
    let _serial = cpu::serial();
    let main = NetworkHandle::mock_with_responses(vec![]);
    let mut parent = EcsDom::new();
    let page = parent.create_document_root();
    parent.activate_iframe_containers(page);
    let frame = parent.create_element_with_owner(
        "iframe",
        elidex_ecs::Attributes::default(),
        parent.node_document_for_new_nodes(page),
    );
    assert!(parent.append_child(page, frame));
    let veto = elidex_net::broker::StartVeto::new(parent.iframe_connection_lifetime(frame));
    let mut requests = BackgroundRequests::with_start_veto(veto);
    let (mut dom, document, source) = fixture();
    let red="data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR4nGP4z8DwHwAFAAH/iZk9HQAAAABJRU5ErkJggg==";
    for connected in [true, false] {
        let mut driver = Driver::for_backgrounds(&main, requests.veto.clone());
        driver.manual = true;
        requests.driver = Some(driver);
        requests.update(select(&mut dom, document, source, red));
        requests.step(&mut dom, &main);
        if !connected {
            assert!(parent.remove_child(page, frame));
            assert!(parent.append_child(page, frame));
        }
        cpu::available()
            .recv_timeout(std::time::Duration::from_secs(60))
            .unwrap();
        requests.driver.as_ref().unwrap().tasks[0].run(cpu::Permit);
        requests.step(&mut dom, &main);
        assert!(!requests.busy());
        assert_eq!(dom.background_source(source).image(0).is_some(), connected);
        requests.update(dom.reconcile_backgrounds(document, []));
    }
}
