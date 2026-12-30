//! Threaded mode event handling for the `App`.
//!
//! Each tab runs on a dedicated content thread, communicating via message
//! passing. This module handles all window events in that mode.

use std::time::Instant;

use winit::event::{ElementState, MouseScrollDelta, WindowEvent};

use elidex_render::Picture;

use super::render::{handle_redraw, handle_redraw_with_tabs, TabsOutput};
use super::{winit_button_to_dom, App, ContentAreaPlacement};
use crate::chrome::ChromeAction;
use crate::ipc::{BrowserToContent, ContentToBrowser, UnloadPurpose};
use crate::shortcuts::{browser_shortcut, BrowserShortcut};

impl App {
    pub(super) fn handle_window_event_threaded(&mut self, event: WindowEvent) {
        // Track modifier state on browser side.
        if let WindowEvent::ModifiersChanged(new_modifiers) = &event {
            self.modifiers = *new_modifiers;
        }

        // Track cursor position.
        if let WindowEvent::CursorMoved { position, .. } = &event {
            self.cursor_pos = Some(elidex_plugin::Point::new(position.x, position.y));
        }

        // Before egui, which takes every key while a control of the chrome has the focus. A
        // key that is a shortcut does nothing else.
        if let WindowEvent::KeyboardInput { event: key, .. } = &event {
            let (name, _) = crate::key_map::winit_key_to_dom(&key.logical_key, key.physical_key);
            if key.state == ElementState::Pressed && self.press_shortcut(&name) {
                if let Some(state) = &self.render_state {
                    state.window.request_redraw();
                }
                return;
            }
        }

        let egui_consumed = self.forward_to_egui(&event);
        self.handle_window_event_after_egui(event, egui_consumed);
    }

    /// Handle an event that egui has seen. `egui_consumed` is whether it was for the chrome.
    pub(super) fn handle_window_event_after_egui(
        &mut self,
        event: WindowEvent,
        egui_consumed: bool,
    ) {
        let address_focused = self.address_focused();

        // Content-area origin + scale for input mapping come from the cached
        // placement SoT — no second `chrome_content_offset` call (the builder
        // `content_area_placement` is its single caller). `None` before the
        // window exists; the input arms below skip mapping in that case.
        let placement = self.viewport.placement;

        // Most event arms need a redraw; track exceptions explicitly.
        let mut needs_redraw = true;

        match event {
            WindowEvent::RedrawRequested => {
                needs_redraw = self.handle_redraw_threaded();
            }
            // The pointer may be over a prompt that the press opened, and the press was in the
            // page. A page without a press ignores the release.
            WindowEvent::MouseInput {
                state: ElementState::Released,
                button,
                ..
            } => {
                needs_redraw = !egui_consumed;
                self.send_input(BrowserToContent::MouseRelease {
                    button: winit_button_to_dom(button),
                });
            }
            _ if egui_consumed => {
                needs_redraw = false;
            }
            WindowEvent::CursorMoved { position, .. } => {
                if let Some(placement) = placement {
                    self.handle_cursor_move_threaded(
                        elidex_plugin::Point::new(position.x, position.y),
                        placement,
                    );
                }
            }
            WindowEvent::CursorLeft { .. } => {
                self.cursor_in_content = false;
                self.send_input(BrowserToContent::CursorLeft);
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button,
                ..
            } => {
                if let Some(placement) = placement {
                    self.handle_mouse_press_threaded(button, placement);
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                if let Some(placement) = placement {
                    self.handle_mouse_wheel_threaded(delta, placement);
                }
            }
            WindowEvent::KeyboardInput {
                event: key_event, ..
            } => {
                self.handle_keyboard_threaded(&key_event, address_focused);
            }
            WindowEvent::Occluded(occluded) => {
                // Page Visibility §4.1: dispatch visibilitychange when window
                // becomes occluded/unoccluded.
                self.send_to_content(BrowserToContent::VisibilityChanged { visible: !occluded });
                needs_redraw = false;
            }
            _ => {
                needs_redraw = false;
            }
        }

        if needs_redraw {
            if let Some(s) = &self.render_state {
                s.window.request_redraw();
            }
        }
    }

    /// Publish settled viewport facts before any window.open spawn. Both a
    /// browser wake and a redraw drain the same queue before presentation.
    pub(super) fn pump_browser_messages(&mut self) -> bool {
        self.refresh_viewport_cell();
        let redraw = self.drain_content_messages();
        self.sync_cookies_if_dirty();
        // Apply pending window.focus() request.
        if self.pending_focus {
            self.pending_focus = false;
            if let Some(state) = &self.render_state {
                state.window.focus_window();
            }
        }

        redraw
    }

    /// Handle `RedrawRequested` in threaded mode.
    ///
    /// Returns `true` if a redraw is needed (due to chrome actions).
    fn handle_redraw_threaded(&mut self) -> bool {
        self.pump_browser_messages();

        let content = self
            .viewport
            .placement
            .map(|p| elidex_render::ContentPlacement {
                offset: p.origin_phys(),
                size: p.size_phys(),
                // Compositor transform tolerates f32 (centralized narrowing — see
                // `ContentAreaPlacement::scale_f32`).
                scale: p.scale_f32(),
            });

        let tab_infos = self.tab_bar_infos();
        let position = self.tab_bar_position();

        let output = {
            let Self {
                render_state,
                tab_manager,
                ..
            } = &mut *self;
            let Some(state) = render_state.as_mut() else {
                return false;
            };
            // tab_manager is always Some in threaded mode.
            let mgr = tab_manager
                .as_mut()
                .expect("threaded mode requires tab_manager");
            if let Some(tab) = mgr.active_tab_mut() {
                handle_redraw_with_tabs(state, tab, content, &tab_infos, position)
            } else {
                let empty = Picture::default();
                handle_redraw(state, &empty, None, false, false);
                TabsOutput::default()
            }
        };

        // Accessibility tree update in threaded mode:
        //
        // In legacy (single-thread) mode, the a11y tree is built directly from
        // the ECS DOM via `elidex_a11y::build_tree_update()` and pushed to the
        // platform adapter. In threaded mode, the DOM lives on the content thread
        // and cannot be accessed from the browser thread.
        //
        // To support this, the content thread should:
        // 1. Build the `accesskit::TreeUpdate` after each layout pass
        //    (using `elidex_a11y::build_tree_update()`)
        // 2. Send it via a new `ContentToBrowser::A11yTreeReady(TreeUpdate)` message
        // 3. The browser thread receives it in `drain_content_messages()` and calls
        //    `a11y_adapter.update_if_active(|| tree_update)`
        //
        // This mirrors the existing `Picture` pattern. The `TreeUpdate`
        // type is `Send` (it contains only owned data), so it can cross threads.
        // Deferred to `#11-a11y-tree-not-delivered-in-threaded-mode`, which also turns
        // the Linux adapter on again (`accesskit_winit` in the workspace `Cargo.toml`).

        self.apply_tabs_output(output, Instant::now())
    }

    /// Do what the user asked for at `now` in the chrome of the active tab. Return whether a
    /// redraw is needed.
    pub(super) fn apply_tabs_output(&mut self, output: TabsOutput, now: Instant) -> bool {
        let needs_redraw = output.answer.is_some() || !output.actions.is_empty();
        let mut about = None;
        if let Some(answer) = output.answer {
            let tab = self.tab_manager.as_mut().and_then(|m| m.active_tab_mut());
            about = tab.and_then(|tab| tab.answer_unload_prompt(answer, now));
        }
        for action in output.actions {
            self.handle_chrome_action_threaded(action);
        }
        // Last: this makes another tab active, and the actions are for the one that was drawn.
        if about == Some(UnloadPurpose::Close) {
            self.show_next_close_prompt();
        }
        needs_redraw
    }

    /// Send input to the active page. Return whether it was sent.
    ///
    /// While the page waits for the answer to its prompt, input that starts something is
    /// dropped: it would hit whatever is there after the answer. Input that ends something
    /// waits in the queue, else `:active` or `:hover` would stay after a refusal.
    fn send_input(&self, input: BrowserToContent) -> bool {
        let tab = self.tab_manager.as_ref().and_then(|mgr| mgr.active_tab());
        let ends = matches!(
            input,
            BrowserToContent::MouseRelease { .. }
                | BrowserToContent::KeyUp { .. }
                | BrowserToContent::CursorLeft
        );
        if !ends && tab.is_some_and(|tab| tab.unload_prompt.is_some()) {
            return false;
        }
        self.send_to_content(input);
        true
    }

    /// Handle `CursorMoved` in threaded mode.
    ///
    /// Only sends to content thread when cursor is in the content area.
    /// When cursor first moves into chrome/tab bar, sends `CursorLeft`
    /// to clear hover state (otherwise `:hover` stays stuck).
    /// Map a physical-px cursor position to content-area CSS px:
    /// `(cursor ÷ scale_factor) − origin_logical` — the exact inverse of the
    /// compositor transform (B-D2). The single input-mapping primitive: both the
    /// hit-test `point` (via `.to_f32()`) and the DOM `clientX`/`clientY`
    /// `client_point` (f64) derive from this one content-area-relative mapping,
    /// so the two coordinates the content thread receives are the *same* viewport
    /// point — the `ipc` contract (both `point` and `client_point` are
    /// content-area/viewport-relative; `clientX`/`clientY` are viewport-relative
    /// per CSSOM View Module Level 1 §10 (Extensions to the MouseEvent
    /// Interface), and the iframe router subtracts the iframe's
    /// content-relative origin from both). Computed in f64 to preserve
    /// `clientX`/`clientY` precision.
    fn cursor_to_content(
        cursor: elidex_plugin::Point<f64>,
        placement: ContentAreaPlacement,
    ) -> elidex_plugin::Point<f64> {
        // `scale_factor` is f64 (the lossless dppx source) — the input mapper divides by
        // it directly, so a fractional scale inverts without the prior f32 round-trip.
        let scale = placement.scale_factor;
        elidex_plugin::Point::new(
            cursor.x / scale - f64::from(placement.origin_logical.x),
            cursor.y / scale - f64::from(placement.origin_logical.y),
        )
    }

    /// Whether a content-area CSS-px point falls inside the placed content rect
    /// `[0, size_logical)`. The compositor clips the page to `size_logical`, so a
    /// point past the right/bottom edge (e.g. a `TabBarPosition::Right` sidebar,
    /// where `x ≥ 0` but `x ≥ size_logical.width`) is over chrome, not painted
    /// page content, and must not be treated as in-content. The shared in-content
    /// gate for all three threaded pointer handlers (B-D2 / invariant I1: the
    /// input rect equals the painted rect).
    fn point_in_content(
        content: elidex_plugin::Point<f64>,
        placement: ContentAreaPlacement,
    ) -> bool {
        content.x >= 0.0
            && content.y >= 0.0
            && content.x < f64::from(placement.size_logical.width)
            && content.y < f64::from(placement.size_logical.height)
    }

    /// Whether a stationary cursor at `cursor_pos` now falls **outside** the
    /// content rect under `placement` — i.e. a placement change (a resize that
    /// shrinks/moves the content area) left a previously-in-content cursor over
    /// chrome. `None` cursor → never "left" (nothing to clear).
    fn cursor_left_content(
        cursor_pos: Option<elidex_plugin::Point<f64>>,
        placement: ContentAreaPlacement,
    ) -> bool {
        cursor_pos.is_some_and(|c| {
            !Self::point_in_content(Self::cursor_to_content(c, placement), placement)
        })
    }

    /// After the placement changes without a `CursorMoved` (e.g. an OS resize),
    /// re-run the in-content gate for the cached cursor: if it was inside content
    /// and the new content rect no longer contains it, clear `cursor_in_content`
    /// and send `CursorLeft` so `:hover` does not stay stuck until the next
    /// pointer move. No-op in legacy mode (`send_to_content` has no active tab).
    pub(super) fn reclip_cursor_after_placement_change(&mut self, placement: ContentAreaPlacement) {
        if self.cursor_in_content && Self::cursor_left_content(self.cursor_pos, placement) {
            self.cursor_in_content = false;
            self.send_input(BrowserToContent::CursorLeft);
        }
    }

    /// Convert a winit scroll delta to CSS-px scroll vector (browser sign
    /// convention: positive = scrollTop increases, so winit deltas are negated).
    /// `LineDelta` → 40 CSS px per line. `PixelDelta` is **physical** px, divided
    /// by `scale_factor` to CSS px (B-D2) so HiDPI scroll distance matches the
    /// cursor mapping and the painted content (the `MouseWheel` IPC contract is
    /// CSS px).
    fn scroll_delta_to_css(delta: MouseScrollDelta, scale: f32) -> elidex_plugin::Vector<f64> {
        use crate::content::scroll::LINE_SCROLL_PX;
        match delta {
            MouseScrollDelta::LineDelta(x, y) => elidex_plugin::Vector::new(
                -f64::from(x) * LINE_SCROLL_PX,
                -f64::from(y) * LINE_SCROLL_PX,
            ),
            MouseScrollDelta::PixelDelta(pos) => {
                let s = f64::from(scale);
                elidex_plugin::Vector::new(-pos.x / s, -pos.y / s)
            }
        }
    }

    fn handle_cursor_move_threaded(
        &mut self,
        client_pos: elidex_plugin::Point<f64>,
        placement: ContentAreaPlacement,
    ) {
        let content = Self::cursor_to_content(client_pos, placement);
        if Self::point_in_content(content, placement) {
            let placement_seq = self.current_placement_seq();
            let sent = self.send_input(BrowserToContent::MouseMove {
                point: content.to_f32(),
                client_point: content,
                placement_seq,
            });
            // Else the page still has the pointer where it was at the last message.
            self.cursor_in_content |= sent;
        } else if self.cursor_in_content {
            self.cursor_in_content = false;
            self.send_input(BrowserToContent::CursorLeft);
        }
    }

    /// Handle `MouseInput::Pressed` in threaded mode.
    fn handle_mouse_press_threaded(
        &mut self,
        button: winit::event::MouseButton,
        placement: ContentAreaPlacement,
    ) {
        if let Some(cursor) = self.cursor_pos {
            let content = Self::cursor_to_content(cursor, placement);
            if Self::point_in_content(content, placement) {
                let mods = Self::to_modifier_state(self.modifiers.state());
                let placement_seq = self.current_placement_seq();
                self.send_input(BrowserToContent::MouseClick(crate::ipc::MouseClickEvent {
                    point: content.to_f32(),
                    client_point: content,
                    button: winit_button_to_dom(button),
                    mods,
                    placement_seq,
                }));
            }
        }
    }

    /// Resolve the content-area scroll target for a wheel event, or `None` to
    /// drop it. With a **known** cursor the in-content gate applies (a cursor over
    /// chrome must not scroll the unpainted page under it — the hover/click rule
    /// applied to the wheel). But before the first `CursorMoved` (`cursor_pos` is
    /// `None` — e.g. the first input after focus is a wheel), fall back to the
    /// content origin so the page still scrolls: `content::scroll::handle_wheel`
    /// scrolls the viewport without a hit target, so dropping the wheel here would
    /// regress wheel scrolling until the pointer is first moved.
    fn wheel_target_point(
        cursor_pos: Option<elidex_plugin::Point<f64>>,
        placement: ContentAreaPlacement,
    ) -> Option<elidex_plugin::Point> {
        match cursor_pos {
            Some(cursor) => {
                let content = Self::cursor_to_content(cursor, placement);
                Self::point_in_content(content, placement).then(|| content.to_f32())
            }
            None => Some(elidex_plugin::Point::ZERO),
        }
    }

    /// Handle `MouseWheel` in threaded mode.
    ///
    /// Converts winit scroll deltas to CSS px ([`Self::scroll_delta_to_css`]) and sends
    /// to the content thread at the [`Self::wheel_target_point`] (skipped only when a
    /// known cursor is over chrome).
    fn handle_mouse_wheel_threaded(
        &mut self,
        delta: MouseScrollDelta,
        placement: ContentAreaPlacement,
    ) {
        // Input ÷scale tolerates f32 (centralized narrowing — see `scale_f32`).
        let scroll_delta = Self::scroll_delta_to_css(delta, placement.scale_f32());
        if let Some(point) = Self::wheel_target_point(self.cursor_pos, placement) {
            let placement_seq = self.current_placement_seq();
            self.send_input(BrowserToContent::MouseWheel {
                delta: scroll_delta,
                point,
                placement_seq,
            });
        }
    }

    /// Handle `KeyboardInput` in threaded mode.
    fn handle_keyboard_threaded(
        &mut self,
        key_event: &winit::event::KeyEvent,
        address_focused: bool,
    ) {
        let (key, code) =
            crate::key_map::winit_key_to_dom(&key_event.logical_key, key_event.physical_key);
        let pressed = key_event.state == ElementState::Pressed;
        self.handle_key(key, code, pressed, key_event.repeat, address_focused);
    }

    fn address_focused(&self) -> bool {
        self.tab_manager
            .as_ref()
            .and_then(|mgr| mgr.active_tab())
            .is_some_and(|tab| tab.chrome.address_focused)
    }

    /// Do what the press of `key` asks for if it is a shortcut of the browser that has an
    /// effect now. Returns whether it was. In the address bar, Alt with an arrow moves the
    /// text cursor and is no shortcut.
    pub(super) fn press_shortcut(&mut self, key: &str) -> bool {
        let mods = Self::to_modifier_state(self.modifiers.state());
        let action = browser_shortcut(key, mods)
            .filter(|shortcut| !(shortcut.is_history() && self.address_focused()))
            .and_then(|shortcut| self.shortcut_action(shortcut));
        let Some(action) = action else {
            return false;
        };
        self.handle_chrome_action_threaded(action);
        true
    }

    /// Handle a key that is no shortcut: input for the page.
    pub(super) fn handle_key(
        &mut self,
        key: String,
        code: String,
        pressed: bool,
        repeat: bool,
        address_focused: bool,
    ) {
        let mods = Self::to_modifier_state(self.modifiers.state());

        if address_focused {
            return;
        }
        self.send_input(if pressed {
            BrowserToContent::KeyDown {
                key,
                code,
                repeat,
                mods,
            }
        } else {
            BrowserToContent::KeyUp {
                key,
                code,
                repeat,
                mods,
            }
        });
    }

    /// The action of `shortcut`, or `None` when it has no effect now.
    fn shortcut_action(&self, shortcut: BrowserShortcut) -> Option<ChromeAction> {
        let tabs = self.tab_manager.as_ref();
        Some(match shortcut {
            BrowserShortcut::NewTab => ChromeAction::NewTab,
            BrowserShortcut::CloseTab => ChromeAction::CloseTab(tabs?.active_id()?),
            BrowserShortcut::NthTab(index) => ChromeAction::SwitchTab(tabs?.nth_tab_id(index)?),
            BrowserShortcut::LastTab => {
                let mgr = tabs?;
                let last = mgr.tabs().len().saturating_sub(1);
                ChromeAction::SwitchTab(mgr.nth_tab_id(last)?)
            }
            BrowserShortcut::NextTab => ChromeAction::SwitchTab(tabs?.next_tab_id()?),
            BrowserShortcut::PreviousTab => ChromeAction::SwitchTab(tabs?.prev_tab_id()?),
            BrowserShortcut::Back => ChromeAction::Back,
            BrowserShortcut::Forward => ChromeAction::Forward,
        })
    }

    /// Handle chrome actions in threaded mode.
    pub(super) fn handle_chrome_action_threaded(&mut self, action: ChromeAction) {
        match action {
            ChromeAction::Navigate(url_str) => {
                let parsed = url::Url::parse(&url_str)
                    .or_else(|_| url::Url::parse(&format!("https://{url_str}")));
                match parsed {
                    Ok(url) => {
                        self.send_to_content(BrowserToContent::Navigate(url));
                    }
                    Err(e) => eprintln!("Invalid URL: {e}"),
                }
            }
            ChromeAction::Back => {
                self.send_to_content(BrowserToContent::GoBack);
            }
            ChromeAction::Forward => {
                self.send_to_content(BrowserToContent::GoForward);
            }
            ChromeAction::Reload => {
                self.send_to_content(BrowserToContent::Reload);
            }
            ChromeAction::NewTab => {
                self.open_new_tab();
            }
            ChromeAction::CloseTab(id) => self.request_close(id, Instant::now()),
            ChromeAction::SwitchTab(id) => self.activate_tab(id),
        }
    }

    /// Open a new blank tab.
    /// Recompute the placement SoT + device facts from the **settled** window state and
    /// publish them to `viewport_cell` (the single steady-state device-state chokepoint,
    /// C3 D2) — `placement` and the cell `seq` update **atomically** here, so input
    /// stamped in the separate `CursorMoved`/`MouseInput` arms between an event and this
    /// refresh reads a coherent `(placement, seq)` pair (the F1 atomicity the
    /// `Resized`/`ScaleFactorChanged` arms preserve by touching neither). Idempotent: a
    /// call with no real change bumps no seq and broadcasts nothing.
    ///
    /// `about_to_wait` calls it after a window move, which asks for no redraw. The
    /// other chokepoints must see the settled state in the `ViewportCell` (the
    /// construction-input pull source spawns clone):
    /// 1. **`pump_browser_messages`** (redraw-top and every content wake) — before
    ///    `drain_content_messages`, so a
    ///    `window.open()` spawn drained there reads the fresh cell.
    /// 2. **`open_new_tab`** — before cloning the cell for the new content thread. This
    ///    runs in the event→redraw **gap** (Ctrl+T via the keyboard handler, `:453`), where
    ///    the resize/DPI arm deferred the publish to redraw; without this refresh the new
    ///    tab would read the stale pre-resize cell and be born at the wrong
    ///    `innerWidth`/`devicePixelRatio` (Codex R3). The redraw-top entry covers the
    ///    `window.open()`-via-drain path (R2); this entry covers the browser-command spawn.
    ///
    /// **Atomic delivery** (C3 R2): when the size changes, `broadcast_viewport`'s
    /// `SetViewport` carries the settled facts too, so a frame changing **both** delivers
    /// in one message → one content re-eval, no intermediate. `broadcast_device_facts` is
    /// sent **only** for a facts-only change (mutually exclusive). Size bumps `seq` (the C2
    /// input-drop discipline); facts ride their own `facts_seq` (orthogonal, D3).
    pub(super) fn refresh_viewport_cell(&mut self) {
        if let Some(window) = self
            .render_state
            .as_ref()
            .map(|s| std::sync::Arc::clone(&s.window))
        {
            let inner_size = window.inner_size();
            let prev = self.viewport.placement;
            let placement = self.content_area_placement(&window, inner_size);
            let facts = Self::device_facts(placement, &window);
            let Some(delta) = self.viewport.publish(inner_size, placement, facts) else {
                return;
            };
            if delta.size_changed {
                self.broadcast_viewport();
            } else if delta.facts_changed {
                self.broadcast_device_facts();
            }
            // Reclip the cursor on ANY real placement change — a shrunk/moved content rect
            // may have slid out from under a stationary cursor, leaving stuck `:hover`.
            // Gated on the **full** `placement != prev` comparison (origin + scale + size),
            // NOT the size-only `DeviceDelta`, so the origin axis a future tab-bar-position
            // change (#11-window-level-tab-bar-position) makes live is covered by
            // construction (C3 F1 re-check / E11).
            if prev != Some(placement) {
                self.reclip_cursor_after_placement_change(placement);
            }
        }
    }

    fn open_new_tab(&mut self) {
        // Ensure the cell holds the settled window state before the spawned content thread
        // reads it as construction-input — `open_new_tab` runs in the event→redraw gap
        // (Ctrl+T), where the resize/DPI arm deferred the publish to redraw (Codex R3).
        self.refresh_viewport_cell();
        let Some(mgr) = &mut self.tab_manager else {
            return;
        };
        let Some(np) = &self.network_process else {
            return;
        };
        let (network_root, nh) = np.create_root();
        let jar = std::sync::Arc::clone(np.cookie_jar());
        let web_storage = std::sync::Arc::clone(self.origin_storage.web_storage());
        let (browser_ch, content_ch) =
            crate::ipc::channel_pair::<BrowserToContent, ContentToBrowser>();
        // Mint via the disjoint `wake_proxy` field (an associated fn, not `&self`)
        // so it coexists with the active `&mut mgr` borrow.
        let wake = Self::wake_or_noop(self.wake_proxy.as_ref());
        // Born at the real viewport (C1): the new content thread reads the shared
        // `viewport_cell` (this `Arc`-clone — a disjoint `self.viewport.viewport_cell`
        // read that coexists with `&mut mgr`) at build time. Post-`resumed` the cell
        // holds the window's published size. It is keyed to the *active* tab's chrome;
        // exact while every tab uses the default (`Top`) tab-bar position — the only
        // position ever assigned (`chrome::ChromeState::new`). A future per-tab
        // non-`Top` position would make the active tab's content size differ from this
        // new (default-chrome) tab's → slot #11-window-level-tab-bar-position.
        let viewport_cell = std::sync::Arc::clone(&self.viewport.viewport_cell);
        let thread = crate::content::spawn_content_thread_blank(
            content_ch,
            (nh, Some(network_root.navigation())),
            jar,
            web_storage,
            viewport_cell,
            wake,
        );
        mgr.create_tab(
            browser_ch,
            thread,
            crate::chrome::ChromeState::new(None),
            "New Tab".to_string(),
            network_root,
        );
    }
}

#[cfg(test)]
mod placement_input_tests {
    use super::{App, ContentAreaPlacement};
    use elidex_plugin::{Point, Size};

    fn placement(origin: Point, scale: f64) -> ContentAreaPlacement {
        ContentAreaPlacement {
            origin_logical: origin,
            size_logical: Size::new(800.0, 600.0),
            scale_factor: scale,
        }
    }

    #[test]
    fn placement_phys_derivations_scale_by_factor() {
        // origin_phys = origin_logical × scale; size_phys = size_logical × scale.
        let pl = placement(Point::new(200.0, 36.0), 2.0);
        let o = pl.origin_phys();
        assert!((o.x - 400.0).abs() < f32::EPSILON);
        assert!((o.y - 72.0).abs() < f32::EPSILON);
        let s = pl.size_phys();
        assert!((s.width - 1600.0).abs() < f32::EPSILON);
        assert!((s.height - 1200.0).abs() < f32::EPSILON);
    }

    /// A click at the physical pixel where the compositor paints a content
    /// CSS-px point round-trips back to that exact CSS point — the input mapper
    /// `(cursor ÷ scale) − origin_logical` is the exact inverse of the
    /// compositor transform `content × scale + origin_phys` (invariant I3), at
    /// scale 1 and 2 for Top/Left/Right chrome.
    #[test]
    fn cursor_to_content_inverts_compositor_transform() {
        // (origin_logical, scale): Top@1, Top@2, Left@2, Right@1.
        let cases = [
            (Point::new(0.0, 64.0), 1.0_f32),
            (Point::new(0.0, 64.0), 2.0),
            (Point::new(200.0, 36.0), 2.0),
            (Point::new(0.0, 36.0), 1.0),
        ];
        let content_points = [
            Point::new(0.0, 0.0),
            Point::new(10.0, 10.0),
            Point::new(799.0, 599.0),
        ];
        for (origin, scale) in cases {
            // `scale` stays f32 for the compositor math below (× f32 `Point` coords);
            // the placement holds it as the lossless f64 dppx source.
            let pl = placement(origin, f64::from(scale));
            for c in content_points {
                // Compositor: a content CSS point `c` is painted at physical
                // `(c + origin_logical) × scale`.
                let phys = Point::<f64>::new(
                    f64::from((c.x + origin.x) * scale),
                    f64::from((c.y + origin.y) * scale),
                );
                let back = App::cursor_to_content(phys, pl);
                assert!(
                    (back.x - f64::from(c.x)).abs() < 1e-3,
                    "x {} != {}",
                    back.x,
                    c.x
                );
                assert!(
                    (back.y - f64::from(c.y)).abs() < 1e-3,
                    "y {} != {}",
                    back.y,
                    c.y
                );
            }
        }
    }

    /// `client_point` (DOM `clientX`/`clientY`) and the hit-test `point` are the
    /// **same** content-area-relative CSS-px coordinate — both come from
    /// `cursor_to_content`, so `clientX`/`clientY` are viewport-relative (chrome
    /// `origin_logical` subtracted) and scale-divided, not window-relative and
    /// not raw-physical. At a top chrome of 64 CSS px and scale 2, a physical
    /// cursor over content CSS `(10, 10)` yields `client_point (10, 10)` — not
    /// `(10, 74)` (origin kept) and not `(20, 148)` (raw physical).
    #[test]
    fn client_point_is_content_area_relative_css_px() {
        // Top chrome 64 CSS px, scale 2. Content CSS (10, 10) is painted at
        // physical ((10+0), (10+64)) × 2 = (20, 148).
        let pl = placement(Point::new(0.0, 64.0), 2.0);
        let phys = Point::<f64>::new(20.0, 148.0);
        let client = App::cursor_to_content(phys, pl);
        assert!((client.x - 10.0).abs() < 1e-9, "clientX {} != 10", client.x);
        assert!((client.y - 10.0).abs() < 1e-9, "clientY {} != 10", client.y);
    }

    /// A point past the right/bottom edge of the placed content rect is rejected
    /// (the compositor clips the page to `size_logical`, so it is over chrome,
    /// not painted content) — e.g. a `TabBarPosition::Right` sidebar at `x ≥
    /// width`. The lower edge `[0, …)` is accepted, the upper edge `size_logical`
    /// is excluded (half-open `[0, size)`).
    #[test]
    fn point_in_content_rejects_outside_placed_rect() {
        // 800×600 content rect (the `placement` helper's size_logical).
        let pl = placement(Point::new(0.0, 0.0), 1.0);
        assert!(App::point_in_content(Point::<f64>::new(0.0, 0.0), pl)); // top-left in
        assert!(App::point_in_content(Point::<f64>::new(799.0, 599.0), pl)); // inside
        assert!(!App::point_in_content(Point::<f64>::new(-1.0, 10.0), pl)); // left of origin
        assert!(!App::point_in_content(Point::<f64>::new(10.0, -1.0), pl)); // above origin
        assert!(!App::point_in_content(Point::<f64>::new(800.0, 10.0), pl)); // right edge (Right sidebar)
        assert!(!App::point_in_content(Point::<f64>::new(10.0, 600.0), pl)); // bottom edge
    }

    /// `PixelDelta` scroll is physical px → divided by `scale_factor` to CSS px
    /// (identity at scale 1, halved at scale 2), so HiDPI scroll distance matches
    /// the cursor mapping. `LineDelta` (40 px/line) is scale-independent. Both are
    /// negated (winit → browser scrollTop sign).
    #[test]
    fn scroll_delta_to_css_divides_pixeldelta_by_scale() {
        use winit::dpi::PhysicalPosition;
        use winit::event::MouseScrollDelta;
        // PixelDelta at scale 1: identity (negated).
        let d1 = App::scroll_delta_to_css(
            MouseScrollDelta::PixelDelta(PhysicalPosition::new(40.0, 80.0)),
            1.0,
        );
        assert!((d1.x + 40.0).abs() < 1e-9 && (d1.y + 80.0).abs() < 1e-9);
        // PixelDelta at scale 2: physical (40, 80) → CSS (20, 40), negated.
        let d2 = App::scroll_delta_to_css(
            MouseScrollDelta::PixelDelta(PhysicalPosition::new(40.0, 80.0)),
            2.0,
        );
        assert!((d2.x + 20.0).abs() < 1e-9 && (d2.y + 40.0).abs() < 1e-9);
        // LineDelta is scale-independent: 1 line → 40 CSS px, negated.
        let dl = App::scroll_delta_to_css(MouseScrollDelta::LineDelta(0.0, 1.0), 2.0);
        assert!((dl.y + 40.0).abs() < 1e-9);
    }

    /// Wheel target resolution: a known cursor inside the content rect scrolls at
    /// that content point; a known cursor over chrome (outside the rect) drops the
    /// wheel (`None`); but an **unknown** cursor (`None`, before the first
    /// `CursorMoved`) falls back to the content origin so the page still scrolls —
    /// the early-`None`-return regression guard.
    #[test]
    fn wheel_target_point_falls_back_before_first_cursor_move() {
        let pl = placement(Point::new(0.0, 64.0), 1.0); // 800×600 content rect
                                                        // Unknown cursor → fall back to origin (still scrolls), NOT dropped.
        assert_eq!(
            App::wheel_target_point(None, pl),
            Some(Point::new(0.0, 0.0))
        );
        // Known cursor inside content (physical (10, 74) → content (10, 10)).
        assert_eq!(
            App::wheel_target_point(Some(Point::<f64>::new(10.0, 74.0)), pl),
            Some(Point::new(10.0, 10.0))
        );
        // Known cursor over chrome (physical y=10 < origin 64 → content y=-54) → drop.
        assert_eq!(
            App::wheel_target_point(Some(Point::<f64>::new(10.0, 10.0)), pl),
            None
        );
    }

    /// A resize that shrinks the content rect under a stationary cursor must be
    /// detected so stuck `:hover` is cleared. `cursor_left_content` is true only
    /// when a known cursor falls outside the *new* placement's content rect.
    #[test]
    fn cursor_left_content_detects_shrunk_rect_under_cursor() {
        // Cursor at content (700, 500) under an 800×600 rect — inside.
        let cursor = Point::<f64>::new(700.0, 500.0); // origin 0, scale 1 → content == cursor
        let big = placement(Point::new(0.0, 0.0), 1.0); // 800×600
        assert!(!App::cursor_left_content(Some(cursor), big));
        // Shrink the content rect to 400×300 (e.g. window narrowed): the cursor
        // is now outside → it "left" content.
        let small = ContentAreaPlacement {
            origin_logical: Point::new(0.0, 0.0),
            size_logical: Size::new(400.0, 300.0),
            scale_factor: 1.0,
        };
        assert!(App::cursor_left_content(Some(cursor), small));
        // No cursor → never "left".
        assert!(!App::cursor_left_content(None, small));
    }
}
