//! The prompt of `beforeunload` (HTML §7.4.2.4 *steps to fire beforeunload* step 6.4) in the
//! chrome: which tab shows it, how it is drawn, and how the answer gets to the page.
//!
//! The content thread of the tab is paused until it gets the answer. The browser thread waits
//! for nobody: the prompt is state of its tab.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

use crossbeam_channel::Sender;

use super::tab::{Tab, TabId, TabManager};
use super::App;
use crate::ipc::{UnloadAnswer, UnloadPurpose};

/// The text of the prompt. HTML §7.4.2.4 step 6.4.1: it is not customizable by the page, so
/// no part of it comes from there.
const QUESTION: &str = "Leave this page? Changes that you made may not be saved.";

/// An open prompt.
pub(super) struct UnloadPrompt {
    purpose: UnloadPurpose,
    /// Takes the answer. Dropped without one, it means "continue".
    answer: Sender<UnloadAnswer>,
    /// The id of its area and the scope of its buttons, its own for each prompt: egui gives a
    /// release to the control of the press by the id, and a press on one prompt must not
    /// answer the next one at the same place.
    area: egui::Id,
    /// The ids of the buttons Stay and Leave. `None` until the user could see the prompt,
    /// which takes no input before that.
    buttons: Option<[egui::Id; 2]>,
}

impl UnloadPrompt {
    fn new(purpose: UnloadPurpose, answer: Sender<UnloadAnswer>) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        Self {
            purpose,
            answer,
            area: egui::Id::new(("unload_prompt", NEXT.fetch_add(1, Ordering::Relaxed))),
            buttons: None,
        }
    }

    /// Forget that the user could see the prompt, because its tab was not active since.
    fn hide(&mut self) {
        self.buttons = None;
    }

    /// The answer that the keys of this pass give. Called before the chrome is built, so the
    /// focus is the one that the keys were pressed with.
    ///
    /// Escape is Stay, and so is Enter while no control has the focus. A key counts if it went
    /// down while the user could see the prompt: not in the pass that draws it first, and not
    /// if it repeats. The key that started the navigation must not answer.
    pub(super) fn read_keys(&self, ctx: &egui::Context) -> Option<UnloadAnswer> {
        let buttons = self.buttons?;
        let stay = buttons[0];
        let focused = ctx.memory(egui::Memory::focused);
        if focused.is_some_and(|id| buttons.contains(&id)) {
            // egui takes a repeated Enter or Space for a click on the button.
            ctx.input_mut(|input| {
                input
                    .events
                    .retain(|event| !matches!(event, egui::Event::Key { repeat: true, .. }));
            });
        }
        let pressed = |wanted| {
            ctx.input(|input| {
                input.events.iter().any(|event| {
                    matches!(
                        event,
                        egui::Event::Key { key, pressed: true, repeat: false, modifiers, .. }
                            if *key == wanted && !modifiers.any()
                    )
                })
            })
        };
        if pressed(egui::Key::Escape) {
            return Some(UnloadAnswer::Stay);
        }
        if focused.is_some() {
            return None;
        }
        if pressed(egui::Key::Tab) {
            // Else egui gives the focus to the first control that is drawn, in the tab bar.
            ctx.memory_mut(|memory| {
                memory.move_focus(egui::FocusDirection::None);
                memory.request_focus(stay);
            });
        }
        pressed(egui::Key::Enter).then_some(UnloadAnswer::Stay)
    }

    /// Draw the prompt on the page's area, where it touches the chrome, and return the answer
    /// of a click. `ui` is what the chrome left. The prompt is drawn last, so its buttons are
    /// next to each other in the order of the Tab key. It is no modal layer: the chrome stays
    /// usable.
    pub(super) fn show(&mut self, ui: &egui::Ui) -> Option<UnloadAnswer> {
        let seen = self.buttons.is_some();
        let page = ui.available_rect_before_wrap();
        let ([stay, leave], drawn) = egui::Area::new(self.area)
            .order(egui::Order::Foreground)
            .pivot(egui::Align2::CENTER_TOP)
            .fixed_pos(page.center_top())
            .constrain_to(page)
            .fade_in(false)
            .show(ui.ctx(), |ui| {
                if !seen {
                    ui.disable();
                }
                let buttons = egui::Frame::popup(ui.style())
                    .show(ui, |ui| {
                        ui.label(QUESTION);
                        ui.horizontal(|ui| [ui.button("Stay"), ui.button("Leave")])
                            .inner
                    })
                    .inner;
                // The first pass of an area only measures it.
                (buttons, ui.is_visible())
            })
            .inner;
        if !seen {
            // The pass after the one that draws the prompt is the first that takes an answer.
            ui.ctx().request_repaint();
        }
        self.buttons = drawn.then_some([stay.id, leave.id]);
        if stay.clicked() {
            Some(UnloadAnswer::Stay)
        } else if leave.clicked() {
            Some(UnloadAnswer::Leave)
        } else {
            None
        }
    }
}

impl Tab {
    /// The page asks for a prompt at `now`.
    ///
    /// The user's close of the tab takes the place of an answer to the prompt of a navigation:
    /// a page that navigates again after each refusal must not keep the close waiting.
    pub(super) fn open_unload_prompt(
        &mut self,
        purpose: UnloadPurpose,
        answer: Sender<UnloadAnswer>,
        now: Instant,
    ) {
        self.unload_prompt = Some(UnloadPrompt::new(purpose, answer));
        if purpose == UnloadPurpose::Navigation && self.closing.is_some() {
            self.answer_unload_prompt(UnloadAnswer::Stay, now);
        }
    }

    /// Answer the open prompt at `now`, and return what it was about. Every answer goes
    /// through here.
    ///
    /// After Stay, the address bar shows the URL of the page again, unless the user is typing,
    /// and a tab that asked about its close is not closing any more. After Leave to a close,
    /// the page gets [`CLOSE_GRACE`](super::tab_close::CLOSE_GRACE) from now on to end by itself.
    pub(super) fn answer_unload_prompt(
        &mut self,
        answer: UnloadAnswer,
        now: Instant,
    ) -> Option<UnloadPurpose> {
        let prompt = self.unload_prompt.take()?;
        if answer == UnloadAnswer::Stay {
            self.chrome.restore_url();
        }
        if prompt.purpose == UnloadPurpose::Close {
            self.closing = match answer {
                UnloadAnswer::Leave => Some(now),
                UnloadAnswer::Stay => None,
            };
        }
        let _ = prompt.answer.send(answer);
        Some(prompt.purpose)
    }

    /// Whether the prompt of the user's close is open.
    pub(super) fn asks_about_close(&self) -> bool {
        self.unload_prompt
            .as_ref()
            .is_some_and(|prompt| prompt.purpose == UnloadPurpose::Close)
    }

    /// The tab becomes active. Input from before that does not answer its prompt.
    pub(super) fn reset_unload_prompt(&mut self) {
        if let Some(prompt) = &mut self.unload_prompt {
            prompt.hide();
        }
    }
}

impl App {
    /// Show the first tab with the open prompt of a close ([`Self::show_close_prompt`]).
    pub(super) fn show_next_close_prompt(&mut self) {
        let mut tabs = self.tab_manager.iter().flat_map(TabManager::tabs);
        if let Some(id) = tabs.find(|tab| tab.asks_about_close()).map(|tab| tab.id) {
            self.show_close_prompt(id);
        }
    }

    /// Make the tab `id` active, which has the open prompt of a close, unless the active tab
    /// has one too. The user asked for the close, so its prompt comes to the user. The prompt
    /// of a navigation waits in its tab: a page in the background does not take the screen.
    pub(super) fn show_close_prompt(&mut self, id: TabId) {
        let active = self.tab_manager.as_ref().and_then(|mgr| mgr.active_tab());
        if !active.is_some_and(Tab::asks_about_close) {
            self.activate_tab(id);
        }
    }
}
