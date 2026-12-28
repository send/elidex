//! The prompt of `beforeunload` in the chrome: which tab shows it, what answers it, and what
//! the page gets meanwhile. The cells are those of
//! `docs/plans/2026-12-beforeunload-prompt.md` §10.

use std::time::Instant;

use crossbeam_channel::{unbounded, Receiver, RecvTimeoutError, TryRecvError};
use egui::{pos2, Event, Key, Pos2, Rect, Shape};
use elidex_net::broker::{spawn_network_process, NetworkRoot, RendererToNetwork};
use elidex_plugin::{Point, Size};
use winit::dpi::PhysicalPosition;
use winit::event::{
    DeviceId, ElementState, Modifiers, MouseButton, MouseScrollDelta, TouchPhase, WindowEvent,
};
use winit::keyboard::ModifiersState;

use super::render::{tabs_ui, TabsOutput};
use super::tab::{Tab, TabId};
use super::tab_close::CLOSE_GRACE;
use super::tab_close_tests::{
    active, add_tab, open_tab, open_tab_on, tab_ids, threaded_app, LIMIT,
};
use super::test_support::url;
use super::{App, ContentAreaPlacement};
use crate::chrome::{ChromeAction, CHROME_HEIGHT, TAB_BAR_HEIGHT};
use crate::content::BrowserChannel;
use crate::ipc::{BrowserToContent, ContentToBrowser, UnloadAnswer, UnloadPurpose};
use crate::net_test_support::client;

use UnloadAnswer::{Leave, Stay};
use UnloadPurpose::{Close, Navigation};

const PROMPT: &str = "Leave this page?";

/// The page asks for a prompt. Returns the end where the answer comes.
fn ask(page: &BrowserChannel, purpose: UnloadPurpose) -> Receiver<UnloadAnswer> {
    let (answer, answered) = crossbeam_channel::bounded(1);
    page.send(ContentToBrowser::UnloadPrompt { purpose, answer })
        .unwrap();
    answered
}

fn tab(app: &mut App, id: TabId) -> &mut Tab {
    app.tab_manager.as_mut().unwrap().tab_mut(id).unwrap()
}

/// The user answers the prompt of the active tab at `now`.
fn answer_shown(app: &mut App, answer: UnloadAnswer, now: Instant) {
    let output = TabsOutput {
        answer: Some(answer),
        actions: Vec::new(),
    };
    assert!(app.apply_tabs_output(output, now), "a redraw is asked for");
}

/// What the page got, without the changes of its visibility.
fn received(page: &BrowserChannel) -> Vec<BrowserToContent> {
    std::iter::from_fn(|| page.try_recv().ok())
        .filter(|message| !matches!(message, BrowserToContent::VisibilityChanged { .. }))
        .collect()
}

/// The chrome on an egui context without a window.
struct Screen {
    ctx: egui::Context,
    /// The texts that the last pass drew, and where.
    texts: Vec<(String, Rect)>,
}

impl Screen {
    fn new() -> Self {
        Self {
            ctx: egui::Context::default(),
            texts: Vec::new(),
        }
    }

    /// One pass of the chrome of `app` with `events`, as a redraw does it.
    fn draw(&mut self, app: &mut App, events: Vec<Event>) -> TabsOutput {
        let infos = app.tab_bar_infos();
        let position = app.tab_bar_position();
        let tab = app.tab_manager.as_mut().unwrap().active_tab_mut().unwrap();
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(800.0, 600.0))),
            events,
            ..Default::default()
        };
        let mut result = TabsOutput::default();
        let output = self.ctx.run_ui(input, |ui| {
            result = tabs_ui(
                ui,
                &mut tab.chrome,
                tab.can_go_back,
                tab.can_go_forward,
                tab.unload_prompt.as_mut(),
                &infos,
                position,
            );
        });
        self.texts.clear();
        for clipped in &output.shapes {
            collect_texts(&clipped.shape, &mut self.texts);
        }
        result
    }

    /// [`Self::draw`], and then what the user asked for is done.
    fn redraw(&mut self, app: &mut App, events: Vec<Event>) -> bool {
        let output = self.draw(app, events);
        app.apply_tabs_output(output, Instant::now())
    }

    /// Where the text `wanted` is.
    #[track_caller]
    fn find(&self, wanted: &str) -> Rect {
        let hit = self.texts.iter().find(|(text, _)| text == wanted);
        hit.unwrap_or_else(|| panic!("no {wanted}")).1
    }

    fn prompt(&self) -> Option<Rect> {
        let mut texts = self.texts.iter();
        texts
            .find(|(text, _)| text.starts_with(PROMPT))
            .map(|(_, rect)| *rect)
    }

    /// The button of the mouse goes down.
    fn press(&mut self, app: &mut App, at: Pos2) {
        let press = self.draw(app, vec![Event::PointerMoved(at), button(at, true)]);
        assert!(press.answer.is_none() && press.actions.is_empty());
    }

    /// A click in two passes: the press, then the release.
    fn click(&mut self, app: &mut App, at: Pos2) -> TabsOutput {
        self.press(app, at);
        self.draw(app, vec![button(at, false)])
    }

    /// Draw until the prompt takes input. The first pass measures it, the second shows it.
    fn show_prompt(&mut self, app: &mut App) {
        self.redraw(app, Vec::new());
        assert!(self.prompt().is_none());
        self.redraw(app, Vec::new());
        assert!(self.prompt().is_some());
    }
}

fn button(pos: Pos2, pressed: bool) -> Event {
    Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    }
}

fn collect_texts(shape: &Shape, into: &mut Vec<(String, Rect)>) {
    match shape {
        Shape::Text(text) => {
            let rect = text.galley.rect.translate(text.pos.to_vec2());
            into.push((text.galley.text().to_owned(), rect));
        }
        Shape::Vec(shapes) => {
            for shape in shapes {
                collect_texts(shape, into);
            }
        }
        _ => {}
    }
}

fn key_event(key: Key, pressed: bool) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed,
        repeat: false, // egui finds out itself.
        modifiers: egui::Modifiers::NONE,
    }
}

fn typed(key: Key) -> Vec<Event> {
    vec![key_event(key, true), key_event(key, false)]
}

/// An application with a tab in the background and an active one that has an open prompt,
/// which the user can see.
struct Prompted {
    app: App,
    screen: Screen,
    other: TabId,
    id: TabId,
    page: BrowserChannel,
    answered: Receiver<UnloadAnswer>,
}

fn prompted() -> Prompted {
    let mut app = threaded_app();
    let (other, _) = open_tab(&mut app);
    tab(&mut app, other).window_title = "other".to_owned();
    let (id, page) = open_tab(&mut app);
    let mut screen = Screen::new();
    screen.redraw(&mut app, Vec::new());
    assert!(screen.prompt().is_none());
    let answered = ask(&page, Navigation);
    assert!(app.pump_browser_messages(), "a redraw is asked for");
    screen.show_prompt(&mut app);
    Prompted {
        app,
        screen,
        other,
        id,
        page,
        answered,
    }
}

/// C22: the answers of the keys and the buttons, and the tab bar beside the prompt.
#[test]
fn the_prompt_takes_keys_and_clicks_and_leaves_the_chrome_usable() {
    for (keys, expected) in [
        (&[Key::Escape][..], Stay),
        (&[Key::Enter], Stay),
        (&[Key::Tab, Key::Enter], Stay),
        (&[Key::Tab, Key::Tab, Key::Enter], Leave),
    ] {
        let mut it = prompted();
        let (last, first) = keys.split_last().unwrap();
        for &key in first {
            assert_eq!(it.screen.draw(&mut it.app, typed(key)).answer, None);
        }
        let got = it.screen.draw(&mut it.app, typed(*last)).answer;
        assert_eq!(got, Some(expected), "{keys:?}");
    }
    for (button, expected) in [("Stay", Stay), ("Leave", Leave)] {
        let mut it = prompted();
        it.screen.draw(&mut it.app, Vec::new());
        let at = it.screen.find(button).center();
        let got = it.screen.click(&mut it.app, at);
        assert_eq!(got.answer, Some(expected), "{button}");
    }

    let mut it = prompted();
    it.screen.draw(&mut it.app, Vec::new());
    let at = it.screen.find("other").center();
    let got = it.screen.click(&mut it.app, at);
    assert_eq!(got.answer, None);
    assert!(matches!(got.actions[..], [ChromeAction::SwitchTab(id)] if id == it.other));
}

/// The prompt touches the chrome, where a page cannot draw.
#[test]
fn the_prompt_is_at_the_edge_of_the_chrome() {
    let mut it = prompted();
    it.screen.draw(&mut it.app, Vec::new());
    let text = it.screen.prompt().unwrap();
    let edge = TAB_BAR_HEIGHT + CHROME_HEIGHT;
    assert!(text.top() >= edge && text.top() < edge + 20.0, "{text:?}");
    assert!((text.center().x - 400.0).abs() < 20.0, "{text:?}");
}

/// C22b: a key counts only if it went down while the user could see the prompt.
#[test]
fn a_key_from_before_the_prompt_does_not_answer_it() {
    let mut app = threaded_app();
    let (_, page) = open_tab(&mut app);
    let answered = ask(&page, Navigation);
    app.pump_browser_messages();
    let mut screen = Screen::new();

    for pass in 0..4 {
        screen.redraw(&mut app, vec![key_event(Key::Enter, true)]);
        assert_eq!(answered.try_recv(), Err(TryRecvError::Empty), "pass {pass}");
        assert_eq!(screen.prompt().is_some(), pass > 0, "pass {pass}");
    }
    screen.redraw(&mut app, vec![key_event(Key::Enter, false)]);
    assert_eq!(answered.try_recv(), Err(TryRecvError::Empty));
    let redraw = screen.redraw(&mut app, vec![key_event(Key::Enter, true)]);
    assert!(redraw, "the answer asks for a redraw");
    assert_eq!(answered.try_recv(), Ok(Stay));
    screen.redraw(&mut app, Vec::new());
    assert!(screen.prompt().is_none());
}

/// C22c: the pass that measures the prompt shows nothing, so a key that goes down after it
/// does not answer either. The same for a tab that was hidden in between.
#[test]
fn a_new_key_answers_only_after_the_prompt_was_drawn() {
    for key in [Key::Enter, Key::Escape] {
        let mut app = threaded_app();
        let (id, page) = open_tab(&mut app);
        let (other, _other_page) = open_tab(&mut app);
        let answered = ask(&page, Navigation);
        app.pump_browser_messages();
        app.activate_tab(id);
        let mut screen = Screen::new();

        screen.redraw(&mut app, Vec::new());
        assert!(screen.prompt().is_none(), "it was only measured");
        for from in ["the measured prompt", "the other tab"] {
            screen.redraw(&mut app, typed(key));
            assert_eq!(answered.try_recv(), Err(TryRecvError::Empty), "{from}");
            assert!(screen.prompt().is_some());
            app.activate_tab(other);
            screen.redraw(&mut app, Vec::new());
            app.activate_tab(id);
        }
        screen.redraw(&mut app, Vec::new());
        screen.redraw(&mut app, typed(key));
        assert_eq!(answered.try_recv(), Ok(Stay));
    }
}

/// The same for a button that has the focus: egui itself takes the repeated key for a click.
#[test]
fn a_repeated_key_does_not_press_a_button_of_the_prompt() {
    let mut app = threaded_app();
    let (_, page) = open_tab(&mut app);
    let _answered = ask(&page, Navigation);
    app.pump_browser_messages();
    let mut screen = Screen::new();
    for _ in 0..2 {
        screen.draw(&mut app, vec![key_event(Key::Enter, true)]);
    }
    screen.draw(&mut app, typed(Key::Tab));

    let held = screen.draw(&mut app, vec![key_event(Key::Enter, true)]);
    assert_eq!(held.answer, None);
    screen.draw(&mut app, vec![key_event(Key::Enter, false)]);
    let pressed = screen.draw(&mut app, vec![key_event(Key::Enter, true)]);
    assert_eq!(pressed.answer, Some(Stay));
}

/// Enter in the address bar is for the address bar, and Escape is for the prompt.
#[test]
fn a_control_of_the_chrome_keeps_its_enter() {
    let mut it = prompted();
    let address = pos2(400.0, TAB_BAR_HEIGHT + CHROME_HEIGHT / 2.0);
    it.screen.click(&mut it.app, address);
    it.screen
        .draw(&mut it.app, vec![Event::Text("x".to_owned())]);
    assert!(tab(&mut it.app, it.id).chrome.address_focused);

    let got = it.screen.draw(&mut it.app, typed(Key::Enter));
    assert_eq!(got.answer, None);
    assert!(matches!(&got.actions[..], [ChromeAction::Navigate(to)] if to == "x"));

    it.screen.click(&mut it.app, address);
    let got = it.screen.draw(&mut it.app, typed(Key::Escape));
    assert_eq!(got.answer, Some(Stay));
}

/// C21: the prompt of a navigation waits in its tab.
#[test]
fn a_prompt_in_the_background_waits_for_the_user() {
    let mut app = threaded_app();
    let (background, page) = open_tab(&mut app);
    let (shown, _shown_page) = open_tab(&mut app);
    let mut screen = Screen::new();
    let answered = ask(&page, Navigation);
    app.pump_browser_messages();
    assert_eq!(active(&app), Some(shown));
    for _ in 0..2 {
        screen.redraw(&mut app, typed(Key::Escape));
        assert!(screen.prompt().is_none());
    }

    app.handle_chrome_action_threaded(ChromeAction::SwitchTab(background));
    screen.redraw(&mut app, typed(Key::Escape));
    screen.redraw(&mut app, Vec::new());
    assert!(screen.prompt().is_some());
    assert_eq!(answered.try_recv(), Err(TryRecvError::Empty));

    // Away and back: what was pressed meanwhile does not answer.
    app.handle_chrome_action_threaded(ChromeAction::SwitchTab(shown));
    app.handle_chrome_action_threaded(ChromeAction::SwitchTab(background));
    screen.redraw(&mut app, typed(Key::Escape));
    assert_eq!(answered.try_recv(), Err(TryRecvError::Empty));
    screen.redraw(&mut app, typed(Key::Escape));
    assert_eq!(answered.try_recv(), Ok(Stay));
}

/// C21: the prompts of a closed window come one after the other.
#[test]
fn the_prompts_of_a_closed_window_follow_each_other() {
    let mut app = threaded_app();
    let (first, first_page) = open_tab(&mut app);
    let (second, second_page) = open_tab(&mut app);
    let (shown, _shown_page) = open_tab(&mut app);
    let requested = Instant::now();
    app.close_window(requested);
    let first_answer = ask(&first_page, Close);
    let second_answer = ask(&second_page, Close);
    assert_eq!(active(&app), Some(shown));
    app.pump_browser_messages();
    assert_eq!(active(&app), Some(first));

    // A further close of the window leaves the one that is shown.
    app.close_window(requested);
    assert_eq!(active(&app), Some(first));

    answer_shown(&mut app, Stay, requested);
    assert_eq!(first_answer.try_recv(), Ok(Stay));
    assert_eq!(second_answer.try_recv(), Err(TryRecvError::Empty));
    assert_eq!(active(&app), Some(second));
    assert_eq!(tab(&mut app, first).closing, None);

    answer_shown(&mut app, Leave, requested);
    assert_eq!(second_answer.try_recv(), Ok(Leave));
    assert!(tab(&mut app, second).closing.is_some());
    assert_eq!(active(&app), Some(second));
}

/// Presses the mouse on Leave, answers with Escape, lets `next` bring the next prompt, and
/// releases the mouse at the same place. Returns the answer of the release.
fn release_on_the_next_prompt(
    app: &mut App,
    screen: &mut Screen,
    next: impl FnOnce(&mut App),
) -> Option<UnloadAnswer> {
    screen.show_prompt(app);
    screen.redraw(app, Vec::new());
    let leave = screen.find("Leave").center();
    screen.press(app, leave);
    screen.redraw(app, typed(Key::Escape));
    next(app);
    for _ in 0..3 {
        screen.redraw(app, Vec::new());
    }
    assert_eq!(screen.find("Leave").center(), leave, "the same place");
    screen.draw(app, vec![button(leave, false)]).answer
}

/// C21b: a press on one prompt and its release on the next one answer nothing, in another
/// tab and in the same one.
#[test]
fn a_press_on_one_prompt_does_not_answer_the_next() {
    let mut app = threaded_app();
    let (_, first_page) = open_tab(&mut app);
    let (second, second_page) = open_tab(&mut app);
    app.close_window(Instant::now());
    let first = ask(&first_page, Close);
    let _second = ask(&second_page, Close);
    app.pump_browser_messages();
    // The second tab is active and asks, so its prompt is the one that is shown.
    assert_eq!(active(&app), Some(second));
    let released = release_on_the_next_prompt(&mut app, &mut Screen::new(), |app| {
        assert_ne!(active(app), Some(second));
    });
    assert_eq!(released, None);
    assert_eq!(first.try_recv(), Err(TryRecvError::Empty));

    let mut app = threaded_app();
    let (_, page) = open_tab(&mut app);
    let first = ask(&page, Navigation);
    app.pump_browser_messages();
    let mut second = None;
    let released = release_on_the_next_prompt(&mut app, &mut Screen::new(), |app| {
        assert_eq!(first.try_recv(), Ok(Stay));
        second = Some(ask(&page, Navigation));
        app.pump_browser_messages();
    });
    assert_eq!(released, None);
    assert_eq!(second.unwrap().try_recv(), Err(TryRecvError::Empty));
}

/// C21c: a click in the chrome that comes in one pass with the answer is for the tab that was
/// drawn, not for the tab whose prompt follows.
#[test]
fn an_action_beside_an_answer_is_for_the_same_tab() {
    let mut app = threaded_app();
    let (other, other_page) = open_tab(&mut app);
    let (id, page) = open_tab(&mut app);
    app.close_window(Instant::now());
    let answered = ask(&page, Close);
    let _other = ask(&other_page, Close);
    app.pump_browser_messages();
    assert_eq!(active(&app), Some(id));
    let mut screen = Screen::new();
    screen.show_prompt(&mut app);
    let reload = screen.find("R").center();
    screen.press(&mut app, reload);

    let mut events = vec![button(reload, false)];
    events.extend(typed(Key::Escape));
    screen.redraw(&mut app, events);

    assert_eq!(answered.try_recv(), Ok(Stay));
    assert!(matches!(
        received(&page)[..],
        [BrowserToContent::Close, BrowserToContent::Reload]
    ));
    assert!(matches!(
        received(&other_page)[..],
        [BrowserToContent::Close]
    ));
    assert_eq!(active(&app), Some(other));
}

/// §5.5: a further close of a tab whose close prompt is open shows the prompt. The time of
/// the grace starts at the answer.
#[test]
fn the_grace_of_a_close_starts_again_at_the_answer() {
    let mut app = threaded_app();
    let (id, page) = open_tab(&mut app);
    let (shown, _shown_page) = open_tab(&mut app);
    let requested = Instant::now();
    app.request_close(id, requested);
    let answered = ask(&page, Close);
    app.pump_browser_messages();
    app.activate_tab(shown);

    let late = requested + 2 * CLOSE_GRACE;
    app.request_close(id, late);
    assert_eq!(active(&app), Some(id));
    assert_eq!(answered.try_recv(), Err(TryRecvError::Empty));
    app.request_close(id, late);
    assert!(matches!(received(&page)[..], [BrowserToContent::Close]));

    answer_shown(&mut app, Leave, late);
    app.request_close(id, late + CLOSE_GRACE / 2);
    assert_eq!(tab_ids(&app), [id, shown]);
    app.request_close(id, late + CLOSE_GRACE);
    assert_eq!(tab_ids(&app), [shown]);
}

/// C18: from the user's close on, no prompt of a navigation is shown, until the user refuses
/// the close.
#[test]
fn a_page_that_asks_again_and_again_does_not_stop_a_close() {
    let mut it = prompted();
    let requested = Instant::now();
    it.app.request_close(it.id, requested);
    assert_eq!(it.answered.try_recv(), Ok(Stay));
    assert!(matches!(received(&it.page)[..], [BrowserToContent::Close]));

    let shown = |it: &mut Prompted| {
        it.app.pump_browser_messages();
        it.screen.redraw(&mut it.app, Vec::new());
        it.screen.redraw(&mut it.app, Vec::new());
        it.screen.prompt().is_some()
    };
    let second = ask(&it.page, Navigation);
    assert!(!shown(&mut it));
    assert_eq!(second.try_recv(), Ok(Stay));
    assert_eq!(tab(&mut it.app, it.id).closing, Some(requested));

    let close = ask(&it.page, Close);
    assert!(shown(&mut it));
    it.screen.redraw(&mut it.app, typed(Key::Escape));
    assert_eq!(close.try_recv(), Ok(Stay));
    assert_eq!(tab(&mut it.app, it.id).closing, None);

    let last = ask(&it.page, Navigation);
    assert!(shown(&mut it));
    assert_eq!(last.try_recv(), Err(TryRecvError::Empty));
}

/// C18c: the network of a tab lives while its close is asked about and while the page unloads,
/// and ends when the tab is removed.
#[test]
fn a_tab_keeps_its_network_until_it_is_removed() {
    let mut app = threaded_app();
    let process = spawn_network_process(client(true));
    let (root, handle) = process.create_root();
    app.network_process = Some(process);
    let (id, page) = open_tab_on(&mut app, root);
    let alive = || {
        handle
            .create_sibling_handle()
            .send(RendererToNetwork::WebSocketClose(7))
    };
    for answer in [Stay, Leave] {
        app.request_close(id, Instant::now());
        let answered = ask(&page, Close);
        app.pump_browser_messages();
        assert!(alive(), "while the prompt is open");
        answer_shown(&mut app, answer, Instant::now());
        assert_eq!(answered.try_recv(), Ok(answer));
        assert!(alive(), "after {answer:?}");
    }

    drop(page);
    app.pump_browser_messages();
    assert!(tab_ids(&app).is_empty());
    assert!(!alive());
}

/// C17: the application ends while a page waits for an answer, whether the browser has read
/// the prompt or not.
#[test]
fn the_end_of_the_application_waits_for_no_answer() {
    for read in [true, false] {
        let mut app = threaded_app();
        let (report, reported) = unbounded();
        let root = NetworkRoot::disconnected();
        let (_, wakes) = add_tab(&mut app, root, move |page| {
            let answer = ask(&page, Navigation).recv_timeout(LIMIT);
            let next = page.recv_timeout(LIMIT);
            let _ = report.send((answer, matches!(next, Ok(BrowserToContent::Shutdown))));
        });
        wakes.recv_timeout(LIMIT).unwrap();
        if read {
            app.pump_browser_messages();
        }

        app.tab_manager.as_mut().unwrap().shutdown_all();

        let expected = if read {
            Ok(Stay)
        } else {
            Err(RecvTimeoutError::Disconnected)
        };
        assert_eq!(reported.try_recv(), Ok((expected, true)), "read: {read}");
    }
}

/// C23: after Stay the address bar shows the page again, unless the user is typing.
#[test]
fn a_refusal_restores_the_address_bar() {
    for (answer, typing, expected) in [
        (Stay, false, "https://example.com/page"),
        (Stay, true, "x.example"),
        (Leave, false, "x.example"),
    ] {
        let mut it = prompted();
        let told = ContentToBrowser::UrlChanged {
            url: url("https://user:pw@example.com/page"),
            error_document: false,
        };
        it.page.send(told).unwrap();
        it.app.pump_browser_messages();
        let chrome = &mut tab(&mut it.app, it.id).chrome;
        chrome.address_text = "x.example".to_owned();
        chrome.address_focused = typing;

        answer_shown(&mut it.app, answer, Instant::now());
        assert_eq!(it.answered.try_recv(), Ok(answer));
        assert_eq!(tab(&mut it.app, it.id).chrome.address_text, expected);
    }
}

/// Places the page below the chrome. Returns a point in the page.
fn place(app: &mut App) -> PhysicalPosition<f64> {
    app.viewport.placement = Some(ContentAreaPlacement {
        origin_logical: Point::new(0.0, TAB_BAR_HEIGHT + CHROME_HEIGHT),
        size_logical: Size::new(800.0, 500.0),
        scale_factor: 1.0,
    });
    PhysicalPosition::new(100.0, 200.0)
}

fn mouse(state: ElementState) -> WindowEvent {
    WindowEvent::MouseInput {
        device_id: DeviceId::dummy(),
        state,
        button: MouseButton::Left,
    }
}

/// The modifier of the browser's shortcuts.
fn primary() -> ModifiersState {
    if cfg!(target_os = "macos") {
        ModifiersState::SUPER
    } else {
        ModifiersState::CONTROL
    }
}

/// Input that starts something: a move, a press, a wheel and a key.
fn start_input(app: &mut App, position: PhysicalPosition<f64>) {
    let device_id = DeviceId::dummy();
    for event in [
        WindowEvent::CursorMoved {
            device_id,
            position,
        },
        mouse(ElementState::Pressed),
        WindowEvent::MouseWheel {
            device_id,
            delta: MouseScrollDelta::LineDelta(0.0, 1.0),
            phase: TouchPhase::Moved,
        },
    ] {
        app.handle_window_event_threaded(event);
    }
    app.handle_key("a".to_owned(), "KeyA".to_owned(), true, false, false);
}

/// C25: input for a page that waits does not hit it later, and the shortcuts work.
#[test]
fn input_that_starts_something_is_dropped_while_a_prompt_is_open() {
    let mut it = prompted();
    let position = place(&mut it.app);
    start_input(&mut it.app, position);
    assert!(received(&it.page).is_empty());
    assert!(!it.app.cursor_in_content, "the page was not told");

    it.app.modifiers = Modifiers::from(primary());
    assert!(it.app.press_shortcut("w"));
    assert!(matches!(received(&it.page)[..], [BrowserToContent::Close]));
    assert_eq!(it.answered.try_recv(), Ok(Stay));

    // The same input without a prompt.
    it.app.modifiers = Modifiers::default();
    start_input(&mut it.app, position);
    assert!(matches!(
        received(&it.page)[..],
        [
            BrowserToContent::MouseMove { .. },
            BrowserToContent::MouseClick(_),
            BrowserToContent::MouseWheel { .. },
            BrowserToContent::KeyDown { .. },
        ]
    ));
    assert!(it.app.cursor_in_content);
}

/// C25b: what ends something waits in the queue of the page. The release comes also if the
/// pointer is over the prompt.
#[test]
fn input_that_ends_something_is_sent_while_a_prompt_is_open() {
    for over_prompt in [false, true] {
        let mut it = prompted();
        place(&mut it.app);
        it.app
            .handle_window_event_after_egui(mouse(ElementState::Released), over_prompt);
        it.app
            .handle_key("a".to_owned(), "KeyA".to_owned(), false, false, false);
        it.app
            .handle_window_event_threaded(WindowEvent::CursorLeft {
                device_id: DeviceId::dummy(),
            });
        assert!(matches!(
            received(&it.page)[..],
            [
                BrowserToContent::MouseRelease { .. },
                BrowserToContent::KeyUp { .. },
                BrowserToContent::CursorLeft,
            ]
        ));
        assert_eq!(it.answered.try_recv(), Err(TryRecvError::Empty));
    }
}

/// C25d: the shortcuts are taken before the chrome sees the key, so they work while a button
/// of the prompt or the address bar has the focus. The keys that edit text are left to it.
#[test]
fn a_shortcut_is_taken_before_the_chrome_and_an_editing_key_is_not() {
    for address_focused in [false, true] {
        let mut it = prompted();
        tab(&mut it.app, it.id).chrome.address_focused = address_focused;
        for (mods, keys) in [
            (primary(), &["a", "c", "v", "x", "z", "ArrowLeft"][..]),
            (ModifiersState::empty(), &["a", "w", "Backspace", "Tab"]),
        ] {
            it.app.modifiers = Modifiers::from(mods);
            for key in keys {
                assert!(!it.app.press_shortcut(key), "{mods:?} {key}");
            }
        }
        assert!(received(&it.page).is_empty());

        it.app.modifiers = Modifiers::from(ModifiersState::ALT);
        assert_eq!(it.app.press_shortcut("ArrowLeft"), !address_focused);
        let got = received(&it.page);
        if address_focused {
            assert!(got.is_empty());
        } else {
            assert!(matches!(got[..], [BrowserToContent::GoBack]));
        }

        it.app.modifiers = Modifiers::from(primary());
        assert!(it.app.press_shortcut("w"));
        assert!(matches!(received(&it.page)[..], [BrowserToContent::Close]));
        assert_eq!(it.answered.try_recv(), Ok(Stay));
    }
}
