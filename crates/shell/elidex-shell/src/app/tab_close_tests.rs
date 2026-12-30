//! Closing tabs and the window: who waits for whom, what a tab that does not end
//! leaves behind, which tab comes next, and when the application is finished.

use std::sync::Arc;
use std::time::{Duration, Instant};

use crossbeam_channel::{unbounded, Receiver, Sender};
use elidex_net::broker::{spawn_network_process, NetworkHandle, NetworkRoot};
use elidex_storage_core::WebStorageManager;

use super::tab::{TabId, TabManager};
use super::tab_close::CLOSE_GRACE;
use super::test_support::{app_at, base, url};
use super::{App, PendingSpawn};
use crate::chrome::{ChromeAction, ChromeState};
use crate::content::BrowserChannel;
use crate::ipc::{channel_pair, BrowserToContent, ContentToBrowser};
use crate::net_test_support::client;

/// The limit of a wait for something that must happen.
pub(super) const LIMIT: Duration = Duration::from_secs(20);

/// An `App` in threaded mode, without a window and without a tab.
pub(super) fn threaded_app() -> App {
    let mut app = app_at("", base());
    app.interactive = None;
    app.tab_manager = Some(TabManager::new());
    app
}

/// Adds a tab whose thread runs `page` with the page's end of the channel. The
/// receiver gets a wake for each message of the thread, and one for its end.
pub(super) fn add_tab(
    app: &mut App,
    network_root: NetworkRoot,
    page: impl FnOnce(BrowserChannel) + Send + 'static,
) -> (TabId, Receiver<()>) {
    let (browser, raw) = channel_pair();
    let (woken, wakes) = unbounded();
    let endpoint = BrowserChannel::new(
        raw,
        Box::new(move || {
            let _ = woken.send(());
        }),
    );
    let thread = std::thread::spawn(move || page(endpoint));
    let id = app.tab_manager.as_mut().unwrap().create_tab(
        browser,
        thread,
        ChromeState::new(None),
        String::new(),
        network_root,
    );
    (id, wakes)
}

/// A tab whose thread does nothing until the test's word.
struct Held {
    id: TabId,
    word: Sender<()>,
    wakes: Receiver<()>,
}

/// Adds a [`Held`] tab. Its thread ends with `at_end`.
fn held_tab(app: &mut App, at_end: impl FnOnce(&BrowserChannel) + Send + 'static) -> Held {
    let (word, wait) = unbounded();
    let network_root = NetworkRoot::disconnected();
    let (id, wakes) = add_tab(app, network_root, move |endpoint| {
        let _ = wait.recv_timeout(LIMIT);
        at_end(&endpoint);
    });
    Held { id, word, wakes }
}

impl Held {
    /// Lets the thread go on, and waits for the wake of its end.
    fn end(&self) {
        self.word.send(()).unwrap();
        self.wakes.recv_timeout(LIMIT).unwrap();
    }
}

/// Adds a tab whose page's end stays with the test.
pub(super) fn open_tab(app: &mut App) -> (TabId, BrowserChannel) {
    open_tab_on(app, NetworkRoot::disconnected())
}

/// [`open_tab`] on a network of the test.
pub(super) fn open_tab_on(app: &mut App, network_root: NetworkRoot) -> (TabId, BrowserChannel) {
    let (hand_over, endpoint) = unbounded();
    let (id, _) = add_tab(app, network_root, move |endpoint| {
        hand_over.send(endpoint).unwrap();
    });
    (id, endpoint.recv_timeout(LIMIT).unwrap())
}

pub(super) fn tab_ids(app: &App) -> Vec<TabId> {
    let tabs = app.tab_manager.as_ref().unwrap().tabs();
    tabs.iter().map(|tab| tab.id).collect()
}

pub(super) fn active(app: &App) -> Option<TabId> {
    app.tab_manager.as_ref().unwrap().active_id()
}

#[test]
fn a_close_does_not_wait_and_the_tab_goes_when_its_thread_has_ended() {
    let mut app = threaded_app();
    let (first, got) = unbounded();
    let tab = held_tab(&mut app, move |endpoint| {
        first.send(endpoint.try_recv()).unwrap();
    });

    app.request_close(tab.id, Instant::now());
    app.pump_browser_messages();
    assert_eq!(tab_ids(&app), [tab.id]);
    assert!(app.tab_bar_infos()[0].is_closing);
    assert!(tab.wakes.is_empty(), "the thread still runs");

    tab.end();
    assert!(matches!(
        got.recv_timeout(LIMIT).unwrap(),
        Ok(BrowserToContent::Close)
    ));
    assert!(app.pump_browser_messages(), "the tab bar changed");
    assert!(tab_ids(&app).is_empty());
    assert_eq!(active(&app), None);
}

#[test]
fn new_tabs_share_local_storage_before_persistence() {
    use std::io::{BufRead, BufReader, Write};

    // A file in place of the profile directory keeps the per-turn flush from
    // reaching disk. The second page can only get the value from the live registry.
    let profile = std::env::temp_dir().join(format!("elidex-tabs-{}", uuid::Uuid::new_v4()));
    std::fs::File::create_new(&profile).unwrap();
    let mut app = threaded_app();
    app.origin_storage = elidex_storage_core::OriginStorageManager::new(profile.clone());
    app.network_process = Some(spawn_network_process(client(true)));
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    let server = std::thread::spawn(move || {
        let html =
            "<script>localStorage.setItem('k', (localStorage.getItem('k') || '') + 'x')</script>";
        for stream in listener.incoming().take(2) {
            let mut stream = stream.unwrap();
            stream.set_read_timeout(Some(LIMIT)).unwrap();
            for line in BufReader::new(&stream).lines() {
                if line.unwrap().is_empty() {
                    break;
                }
            }
            write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{html}",
                html.len()
            )
            .unwrap();
        }
    });
    for expected in ["x", "xx"] {
        app.handle_chrome_action_threaded(ChromeAction::NewTab);
        app.handle_chrome_action_threaded(ChromeAction::Navigate(format!("{origin}/{expected}")));
        let tab = app.tab_manager.as_ref().unwrap().active_tab().unwrap();
        let deadline = Instant::now() + LIMIT;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            assert!(!left.is_zero(), "waiting for the page's storage change");
            if let ContentToBrowser::StorageChanged { new_value, .. } =
                tab.channel.recv_timeout(left).unwrap()
            {
                assert_eq!(new_value.as_deref(), Some(expected));
                break;
            }
        }
    }
    app.tab_manager.as_mut().unwrap().shutdown_all();
    server.join().unwrap();
    std::fs::remove_file(profile).unwrap();
}

#[test]
fn a_repeated_close_removes_a_tab_that_does_not_end_only_after_the_grace() {
    let profile = std::env::temp_dir().join(format!("elidex-close-{}", uuid::Uuid::new_v4()));
    let mut app = threaded_app();
    app.origin_storage = elidex_storage_core::OriginStorageManager::new(profile.clone());
    let written_by_page = Arc::clone(app.origin_storage.web_storage());
    let tab = held_tab(&mut app, |_| {});
    written_by_page
        .local_set("https://example.com", "k", "v")
        .unwrap();

    let requested = Instant::now();
    app.request_close(tab.id, requested);
    app.request_close(tab.id, requested + Duration::from_secs(1));
    assert_eq!(tab_ids(&app), [tab.id]);

    app.request_close(tab.id, requested + CLOSE_GRACE);
    assert!(tab_ids(&app).is_empty());
    assert!(tab.wakes.is_empty(), "the thread still runs");
    let on_disk = WebStorageManager::new(profile.clone());
    assert_eq!(
        on_disk.local_get("https://example.com", "k").as_deref(),
        Some("v")
    );

    tab.end();
    assert!(!app.pump_browser_messages(), "nothing is left to remove");
    let _ = std::fs::remove_dir_all(profile);
}

#[test]
fn a_forced_removal_ends_the_fetch_that_the_thread_waits_for() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let silent = url(&format!("http://{}/", listener.local_addr().unwrap()));
    let (accepted, connection) = unbounded();
    std::thread::spawn(move || accepted.send(listener.accept().unwrap()));

    let mut app = threaded_app();
    let process = spawn_network_process(client(true));
    let (owner, handle) = process.create_root();
    app.network_process = Some(process);
    let (done, result) = unbounded();
    let (id, _wakes) = add_tab(&mut app, owner, move |_endpoint| {
        let request = elidex_net::Request {
            method: "GET".to_owned(),
            url: silent,
            ..Default::default()
        };
        let _ = done.send(handle.fetch_blocking(request));
    });
    let _unanswered = connection.recv_timeout(LIMIT).unwrap();

    let requested = Instant::now();
    app.request_close(id, requested);
    assert!(result.is_empty(), "a request to close ends no fetch");
    app.request_close(id, requested + CLOSE_GRACE);
    let response = result.recv_timeout(LIMIT).expect("the fetch must end");
    assert!(response.is_err());
}

#[test]
fn the_last_message_of_a_closing_tab_is_read_before_the_tab_goes() {
    let mut app = threaded_app();
    let origin = elidex_plugin::SecurityOrigin::from_url(&base());
    let (other, page) = open_tab(&mut app);
    let tab = app.tab_manager.as_mut().unwrap().tab_mut(other).unwrap();
    tab.current_origin = Some(origin.clone());
    let storage_key = origin.serialize();
    let closing = held_tab(&mut app, move |endpoint| {
        let change = ContentToBrowser::StorageChanged {
            origin: storage_key,
            key: Some("k".to_owned()),
            old_value: None,
            new_value: Some("v".to_owned()),
            url: base().into(),
        };
        let _ = endpoint.send(change);
    });
    assert!(
        matches!(
            page.try_recv(),
            Ok(BrowserToContent::VisibilityChanged { visible: false })
        ),
        "the new tab hides this one"
    );

    app.request_close(closing.id, Instant::now());
    closing.end();
    // The first wake was that of the message.
    closing.wakes.recv_timeout(LIMIT).unwrap();
    app.pump_browser_messages();

    assert!(matches!(
        page.try_recv(),
        Ok(BrowserToContent::StorageEvent {
            target: elidex_script_session::DocumentTarget::Origin(to),
            key: Some(key),
            ..
        }) if key == "k" && to == origin
    ));
    assert_eq!(tab_ids(&app), [other], "one pump reads and removes");
}

#[test]
fn a_tab_whose_thread_panicked_stays_until_the_user_closes_it() {
    let mut app = threaded_app();
    let tab = held_tab(&mut app, |_| panic!("simulated content failure"));
    tab.end();
    app.pump_browser_messages();
    app.pump_browser_messages();
    assert_eq!(tab_ids(&app), [tab.id]);

    app.request_close(tab.id, Instant::now());
    assert!(tab_ids(&app).is_empty());
}

#[test]
fn the_neighbour_of_a_closed_tab_becomes_active_and_visible() {
    let mut app = threaded_app();
    let (hidden, page) = open_tab(&mut app);
    let shown = held_tab(&mut app, |_| {});
    app.handle_chrome_action_threaded(ChromeAction::SwitchTab(hidden));
    app.handle_chrome_action_threaded(ChromeAction::SwitchTab(shown.id));
    let seen = || {
        std::iter::from_fn(|| page.try_recv().ok())
            .map(|message| match message {
                BrowserToContent::VisibilityChanged { visible } => visible,
                other => panic!("unexpected {other:?}"),
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(seen(), [false, true, false], "the new tab hides this one");

    app.handle_chrome_action_threaded(ChromeAction::CloseTab(shown.id));
    assert_eq!(active(&app), Some(shown.id), "its page stays on the screen");
    shown.end();
    app.pump_browser_messages();
    assert_eq!(active(&app), Some(hidden));
    assert_eq!(seen(), [true]);
}

#[test]
fn the_right_neighbour_comes_before_the_left_one() {
    let mut app = threaded_app();
    let (_left, _left_page) = open_tab(&mut app);
    let middle = held_tab(&mut app, |_| {});
    let (right, _right_page) = open_tab(&mut app);
    app.activate_tab(middle.id);

    app.request_close(middle.id, Instant::now());
    middle.end();
    app.pump_browser_messages();
    assert_eq!(active(&app), Some(right));
}

#[test]
fn a_closed_window_is_finished_when_its_last_tab_is_gone() {
    let mut app = threaded_app();
    let quick = [(); 2].map(|()| held_tab(&mut app, |_| {}));
    let slow = held_tab(&mut app, |_| {});

    app.close_window(Instant::now());
    assert!(!app.is_finished());
    for tab in &quick {
        tab.end();
    }
    app.pump_browser_messages();
    assert_eq!(tab_ids(&app), [slow.id]);
    assert!(!app.is_finished());

    let opened_meanwhile = held_tab(&mut app, |_| {});
    slow.end();
    app.pump_browser_messages();
    assert_eq!(tab_ids(&app), [opened_meanwhile.id]);
    assert!(!app.is_finished());

    app.close_window(Instant::now());
    opened_meanwhile.end();
    app.pump_browser_messages();
    assert!(app.is_finished());
}

#[test]
fn a_close_of_the_window_after_the_grace_finishes_without_a_pump() {
    let mut app = threaded_app();
    let tab = held_tab(&mut app, |_| {});
    let requested = Instant::now();
    app.request_close(tab.id, requested);

    app.close_window(requested + CLOSE_GRACE);
    assert!(app.is_finished());
    tab.end();
}

#[test]
fn a_close_of_the_window_with_a_panicked_tab_finishes_without_a_pump() {
    let mut app = threaded_app();
    let tab = held_tab(&mut app, |_| panic!("simulated content failure"));
    tab.end();
    app.pump_browser_messages();
    assert!(!app.is_finished());

    app.close_window(Instant::now());
    assert!(app.is_finished());
}

#[test]
fn an_application_without_tabs_is_finished_only_after_its_first_tab() {
    let mut app = threaded_app();
    app.viewport.pending_initial_spawn = Some(PendingSpawn::Url(base()));
    assert!(!app.is_finished());
    app.viewport.pending_initial_spawn = None;
    assert!(app.is_finished());

    let app_mode = app_at("", base());
    assert!(!app_mode.is_finished());
}

#[test]
fn normal_removal_retires_the_retained_network() {
    let mut app = threaded_app();
    let process = spawn_network_process(client(true));
    let (owner, handle) = process.create_root();
    app.network_process = Some(process);
    let (id, wakes) = add_tab(&mut app, owner, |_| {});
    wakes.recv_timeout(LIMIT).unwrap();
    app.request_close(id, Instant::now());
    app.pump_browser_messages();
    assert!(!tab_ids(&app).contains(&id));
    assert!(!handle
        .create_sibling_handle()
        .send(elidex_net::broker::RendererToNetwork::WebSocketClose(7)));
}

/// R7: a tab whose content thread ended draws its last picture, the page and its frame.
#[test]
fn a_tab_keeps_its_last_picture_when_the_content_thread_ends() {
    let mut app = threaded_app();
    let network = NetworkHandle::disconnected();
    let network_root = NetworkRoot::disconnected();
    let (browser, content) = channel_pair();
    let (woken, wakes) = unbounded();
    let size = elidex_plugin::Size::new(800., 600.);
    let thread = crate::content::spawn_content_thread(
        content,
        (network, None),
        Arc::new(elidex_net::CookieJar::new()),
        Arc::clone(app.origin_storage.web_storage()),
        "<iframe srcdoc='<p>x</p>'></iframe>".to_owned(),
        String::new(),
        crate::ipc::ViewportCell::new(size),
        Box::new(move || {
            let _ = woken.send(());
        }),
    );
    let id = app.tab_manager.as_mut().unwrap().create_tab(
        browser,
        thread,
        ChromeState::new(None),
        String::new(),
        network_root,
    );
    let tab = |app: &App| {
        let tabs = app.tab_manager.as_ref().unwrap();
        let tab = tabs.tabs().iter().find(|tab| tab.id == id).unwrap();
        (tab.connected, tab.picture.clone())
    };
    let pump_until = |app: &mut App, done: &dyn Fn(&App) -> bool| {
        while !done(app) {
            wakes.recv_timeout(LIMIT).unwrap();
            app.pump_browser_messages();
        }
    };
    pump_until(&mut app, &|app| !tab(app).1.page().is_empty());
    let last = tab(&app).1;
    let active = app.tab_manager.as_ref().unwrap().active_tab().unwrap();
    active.channel.send(BrowserToContent::Shutdown).unwrap();
    pump_until(&mut app, &|app| !tab(app).0);

    let kept = tab(&app).1;
    let frame = |picture: &elidex_render::Picture| {
        let named = picture.page().iter().find_map(|item| match item {
            elidex_render::DisplayItem::Frame { navigable, .. } => Some(navigable.clone()),
            _ => None,
        });
        Arc::clone(picture.frame(&named.unwrap()).expect("the frame's list"))
    };
    assert!(Arc::ptr_eq(kept.page(), last.page()));
    assert!(Arc::ptr_eq(&frame(&kept), &frame(&last)));
    app.tab_manager.as_mut().unwrap().shutdown_all();
}
