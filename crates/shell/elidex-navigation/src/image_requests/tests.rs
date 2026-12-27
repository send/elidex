use super::*;
use elidex_net::broker::FetchSubscription;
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

fn subscription() -> (NetworkHandle, FetchSubscription) {
    let main = NetworkHandle::mock_with_responses(vec![]);
    let sub = main.subscribe_fetches(Duration::from_millis(500)).unwrap();
    (main, sub)
}

#[test]
fn a_refusal_pauses_only_while_a_peer_can_settle() {
    let (main, sub) = subscription();
    let mut t = Transport::default();
    for i in 0..2 {
        assert!(t.submit(&main, i, page()));
    }
    let events = t.subscription.as_ref().unwrap().events();
    let ids: Vec<_> = events
        .try_iter()
        .filter_map(|e| match e {
            FetchEvent::Started(id, _) => Some(id),
            _ => None,
        })
        .collect();
    assert_eq!(ids.len(), 2);
    let fail = |id| FetchEvent::Response(id, Err(String::new()));
    assert_eq!(t.apply(fail(ids[1])), Some((1, None)));
    assert!(t.paused);
    assert!(t.apply(fail(ids[1])).is_none());
    assert!(t.paused);
    assert_eq!(t.apply(fail(ids[0])), Some((0, None)));
    assert!(!t.paused);
    drop(sub);
}

#[test]
fn silence_guard_and_late_start_are_distinct() {
    let (main, _sub) = subscription();
    let mut t = Transport::default();
    assert!(t.submit(&main, 0, page()));
    let guard = t.deadline().unwrap();
    let id = match t.subscription.as_ref().unwrap().events().recv().unwrap() {
        FetchEvent::Started(id, _) => id,
        _ => panic!("missing start"),
    };
    assert!(t.expire(guard - Duration::from_secs(29)).is_empty());
    let assigned = guard - Duration::from_secs(31);
    t.apply(FetchEvent::Started(id, assigned));
    assert_eq!(t.deadline(), Some(guard - Duration::from_secs(1)));
    assert_eq!(t.expire(guard - Duration::from_secs(1)), [0]);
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
