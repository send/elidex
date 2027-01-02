//! Input event handlers: click, mouse move/release, cursor leave, keyboard.

use elidex_ecs::ElementState as DomElementState;
use elidex_form::{control_uses_scroll_key, FormControlKind, FormControlState, KeyAction};
use elidex_layout::HitTestResult;
use elidex_navigation::DrainCoordinator;
use elidex_plugin::{EventPayload, KeyboardEventInit, MouseEventInit, Point};
use elidex_script_session::{DispatchEvent, ScopedEntity};

use crate::app::hover::{apply_hover_diff, collect_hover_chain, update_element_state};
use crate::ipc::ModifierState;
use crate::screen_list::ShowCursor;

use elidex_dom_api::focus::current_focus;

use super::activation_host::perform_form_request;
use super::caret;
use super::focus::set_focus;
use super::form_input::{
    dispatch_input_event, dispatch_input_event_typed, dispatch_state_change_events,
    handle_label_click, pressed_control, submit_implicitly,
};
use super::scroll::handle_scroll_key;
use super::user_activation::{key_activates, InputDocument};
use super::ContentState;
use crate::key_dispatch::KeyDispatch;

/// Clear `:active` state from all entities in the active chain.
fn clear_active_chain(state: &mut ContentState) {
    for &e in &std::mem::take(&mut state.active_chain) {
        if state.pipeline.dom.contains(e) {
            update_element_state(&mut state.pipeline.dom, e, |s| {
                s.remove(DomElementState::ACTIVE);
            });
        }
    }
}

#[allow(clippy::too_many_lines)]
pub(super) fn handle_click(state: &mut ContentState, click: &crate::ipc::MouseClickEvent) {
    let Some(hit) = state.pipeline.hit_test(click.point) else {
        return;
    };
    let hit_entity = hit.target.entity();

    // Route clicks on iframe elements to the iframe's own DOM.
    // Events do not bubble out of iframe boundaries (WHATWG HTML).
    if try_route_click_to_iframe(state, &hit, click) {
        state.update_documents();
        state.send_picture();
        return;
    }

    state.notify_user_activation(InputDocument::Top);

    // Set ACTIVE state on press. Per UI Events spec, :active applies from
    // mousedown to mouseup — cleared in handle_mouse_release().
    // Clear any stale ACTIVE from a previous press (e.g. MouseRelease lost
    // due to window focus change).
    clear_active_chain(state);
    state.active_chain = state.hover_chain.clone();
    for &e in &state.active_chain {
        update_element_state(&mut state.pipeline.dom, e, |s| {
            s.insert(DomElementState::ACTIVE);
        });
    }

    // Use viewport-relative coordinates for DOM event properties (clientX/clientY).
    let mouse_init = MouseEventInit {
        client_x: click.client_point.x,
        client_y: click.client_point.y,
        button: i16::from(click.button),
        alt_key: click.mods.alt,
        ctrl_key: click.mods.ctrl,
        meta_key: click.mods.meta,
        shift_key: click.mods.shift,
        ..Default::default()
    };

    // DOM spec: click fires only for the primary button (button 0);
    // auxclick fires for non-primary buttons (UI Events §3.5).
    let event_types: &[&str] = if click.button == 0 {
        &["mousedown", "mouseup", "click"]
    } else {
        &["mousedown", "mouseup", "auxclick"]
    };

    let mut click_prevented = false;
    let mut control = hit_entity;
    for event_type in event_types {
        if *event_type == "click" {
            // DOM §2.9 *dispatch* finds the activation target before a listener runs.
            control = pressed_control(&state.pipeline.dom, hit_entity);
            elidex_form::click_dirties_checkedness(&mut state.pipeline.dom, hit_entity);
        }
        let mut event = DispatchEvent::new_composed(*event_type, hit_entity);
        // UI Events §3.5: auxclick is not cancelable.
        if *event_type == "auxclick" {
            event.cancelable = false;
        }
        event.payload = EventPayload::Mouse(mouse_init.clone());
        let prevented = state.pipeline.dispatch_event(&mut event);
        if *event_type == "click" {
            click_prevented = prevented;
        } else if *event_type == "mousedown"
            && caret::follows_mousedown(&state.pipeline, hit_entity, prevented)
        {
            let placed = caret::place_on_mousedown(&mut state.pipeline, &hit, click);
            // Focus moves to a top-level element — the parent document holds focus.
            // Blur any iframe that previously held focus: its separate `EcsDom` is
            // unreachable from the parent `set_focus` below, so without this its control
            // keeps `:focus` / caret and the iframe's `activeElement` stays stale (the
            // cross-frame counterpart of the parent blur in `try_route_click_to_iframe`).
            // `take()` also clears key routing so `try_route_key_to_iframe` stops
            // sending keystrokes into the now-unfocused iframe.
            if let Some(prev) = state.focused_iframe.take() {
                blur_iframe_focus(state, prev);
            }
            // Update focus from the click target. `set_focus` runs the WHATWG HTML §6.6.4
            // focusing-steps step-1 resolution (a `delegatesFocus` shadow host → its
            // delegate; a §6.6.2 criterion-2-aware focusable-area gate, overlay-gated) and
            // blurs when the hit resolves to no focusable area — the "click a non-focusable
            // area → blur" rule.
            set_focus(&mut state.pipeline, hit_entity);
            if placed {
                state.reset_caret_blink();
            }
        }
    }

    click_defaults(
        state,
        hit_entity,
        control,
        click.button == 0 && !click_prevented,
    );
}

/// The default actions of a click at `hit_entity`, whose activation target is `control`,
/// and the end of its turn: the navigations it staged and the picture. No action is taken
/// unless `performs`, which is false for a canceled click and for another button.
fn click_defaults(
    state: &mut ContentState,
    hit_entity: elidex_ecs::Entity,
    control: elidex_ecs::Entity,
    performs: bool,
) {
    let hit = state.pipeline.scoped(hit_entity);
    // Checkbox toggle on click (if not prevented).
    let checkbox_toggled =
        performs && elidex_form::toggle_checkbox(&mut state.pipeline.dom, hit_entity).is_some();
    if checkbox_toggled {
        dispatch_state_change_events(state, hit_entity);
    }

    // HTML §4.10.6: click listeners can change submit status without changing kind.
    if performs {
        let control_kind = state
            .pipeline
            .dom
            .world()
            .get::<&FormControlState>(control)
            .ok()
            .filter(|fcs| !fcs.disabled)
            .map(|fcs| fcs.kind);

        match control_kind {
            Some(FormControlKind::Radio)
                if elidex_form::toggle_radio(&mut state.pipeline.dom, hit_entity) =>
            {
                dispatch_state_change_events(state, hit_entity);
            }
            Some(FormControlKind::Select) => {
                if let Ok(mut fcs) = state
                    .pipeline
                    .dom
                    .world_mut()
                    .get::<&mut FormControlState>(hit_entity)
                {
                    fcs.dropdown_open = !fcs.dropdown_open;
                }
            }
            Some(_) => {
                elidex_html_interaction::activate_button(state, control);
                perform_form_request(state);
            }
            None => {}
        }
    }

    finish_click(state, hit, performs, checkbox_toggled);
}

/// The part of [`click_defaults`] after the activation of the control, which can have
/// replaced the document by a submission. A label or a link around `hit` acts only while
/// the document of `hit` is there.
fn finish_click(
    state: &mut ContentState,
    hit: ScopedEntity,
    performs: bool,
    checkbox_toggled: bool,
) {
    // Label click → focus associated control.
    // Skip label-triggered toggle if the hit entity itself was already toggled
    // (prevents double-toggle when clicking a checkbox inside a <label>).
    if performs {
        if let Some(hit) = state.pipeline.resolve(hit) {
            handle_label_click(state, hit, checkbox_toggled);
        }
    }

    state.page_changed();

    // Phase 1 (in-task): window-opens → §7.4.4 sync updates → last-wins nav;
    // an in-range `history.back()/forward()/go()` enqueues for the async pump's
    // Phase 2. `suppress_default` is the coordinator's single home for the
    // "own-context effect applied this turn OR a traversal is pending" rule
    // (cross-turn-robust; Resolution E leaves no `Traversal` step for a no-op
    // `go(999)`, so a legitimate default is not over-suppressed — plan §1 B/E1):
    // suppress the `<a href>` default when it holds.
    let drained = DrainCoordinator::drain_synchronous_phase(state);
    if drained.suppress_default {
        // `suppress_default` gates ONLY the `<a href>` default action, NOT frame
        // shipping (F3). A turn that mutates the DOM in the click handler AND queues
        // an in-range traversal has `own_context_action == false` (the traversal is
        // deferred), so the drain shipped nothing — the updated frame (with
        // the mutation) would strand until Phase 2, and never ship if Phase 2's
        // apply fails. Ship it here (keyed on `!shipped`, not on suppression); if
        // the drain already shipped (an applied nav / pushState render) don't
        // double-ship. THEN suppress the default action only.
        if !drained.shipped {
            state.send_picture();
        }
        return;
    }

    // The `<a href>` default-navigation path (target resolution + `_blank` /
    // `_top` / `_parent` / named-frame sandbox gates + navigate) is a cohesive
    // unit carved into `link_nav` (touch-time split). It owns the click turn's
    // remaining frame shipping, so this handler does NOT ship again.
    match state.pipeline.resolve(hit) {
        Some(hit) => super::link_nav::perform_link_default_navigation(state, hit, performs),
        None => state.send_picture(),
    }
}

/// Handle mouse button release — clear `:active` state.
///
/// Per UI Events spec, `:active` applies from mousedown to mouseup.
pub(super) fn handle_mouse_release(state: &mut ContentState) {
    if state.active_chain.is_empty() {
        return;
    }
    clear_active_chain(state);
    state.page_changed();
    state.send_picture();
}

pub(super) fn handle_mouse_move(state: &mut ContentState, point: Point) {
    let new_chain = if point.x >= 0.0 && point.y >= 0.0 {
        state
            .pipeline
            .hit_test(point)
            .map(|hit| collect_hover_chain(&state.pipeline.dom, hit.target.entity()))
            .unwrap_or_default()
    } else {
        Vec::new()
    };

    if new_chain == state.hover_chain {
        return;
    }

    let old_chain = std::mem::take(&mut state.hover_chain);
    apply_hover_diff(&mut state.pipeline.dom, &old_chain, &new_chain);
    state.hover_chain = new_chain;

    state.page_changed();
    state.send_picture();
}

pub(super) fn handle_cursor_left(state: &mut ContentState) {
    let had_hover = !state.hover_chain.is_empty();
    let had_active = !state.active_chain.is_empty();

    clear_active_chain(state);
    for &e in &std::mem::take(&mut state.hover_chain) {
        if state.pipeline.dom.contains(e) {
            update_element_state(&mut state.pipeline.dom, e, |s| {
                s.remove(DomElementState::HOVER);
                s.remove(DomElementState::ACTIVE);
            });
        }
    }

    if had_hover || had_active {
        state.page_changed();
        state.send_picture();
    }
}

pub(super) fn handle_key(
    state: &mut ContentState,
    event_type: &str,
    key: &str,
    code: &str,
    repeat: bool,
    mods: ModifierState,
) {
    // Route keyboard events to focused iframe if applicable.
    if try_route_key_to_iframe(state, event_type, key, code, repeat, mods) {
        state.update_documents();
        state.send_picture();
        return;
    }

    if key_activates(event_type, key, mods) {
        state.notify_user_activation(InputDocument::Top);
    }

    let init = KeyboardEventInit {
        key: key.to_string(),
        code: code.to_string(),
        repeat,
        alt_key: mods.alt,
        ctrl_key: mods.ctrl,
        meta_key: mods.meta,
        shift_key: mods.shift,
        ..Default::default()
    };

    let KeyDispatch {
        focused,
        answer,
        for_page,
        used,
    } = state.pipeline.dispatch_key_event(event_type, init);

    if let Some(click) = used {
        click_defaults(state, click.target, click.target, !click.default_prevented);
        return;
    }

    let acts = event_type == "keydown" && answer.allows_defaults();
    // Tab/Shift+Tab: move focus to next/previous focusable element.
    if acts && key == "Tab" {
        let forward = !mods.shift;
        let next = find_next_focusable(state, forward);
        if next.is_none() && !answer.dispatched() {
            return;
        }
        if let Some(next) = next {
            // When `next` is an in-process `<iframe>`, §6.6.3 sequential focus
            // navigation should descend into the frame's own focus scope (the
            // flattened tabindex-ordered navigation order treats the frame's
            // focusable areas as part of this document's sequence): set
            // `state.focused_iframe` + route focus into the child pipeline the
            // way the click path does (`try_route_click_to_iframe`), and on the
            // way out resume the parent sequence. The Tab handler only runs the
            // parent `set_focus` today, so keyboard-only users cannot enter or traverse
            // iframe content — deferred to slot
            // `#11-cross-frame-sequential-focus-nav` (a discrete keyboard-nav
            // feature: enter / traverse-within / exit the frame boundary; gated
            // on the in-process-iframe test harness, `#11-iframe-focus-test-infra`).
            set_focus(&mut state.pipeline, next);
        }
        state.page_changed();
        state.send_picture();
        return;
    }

    let mut scrolls = acts && for_page;
    if !answer.dispatched() {
        // No script ran, so the page is as it was.
        if scrolls && handle_scroll_key(state, key, mods) {
            state.send_picture();
        }
        return;
    }

    // If keydown was not prevented, process form control input, on the element
    // that had focus before the dispatch.
    if let Some(target) = focused.filter(|_| acts) {
        let control_info = state
            .pipeline
            .dom
            .world()
            .get::<&FormControlState>(target)
            .ok()
            .filter(|fcs| !fcs.disabled)
            .map(|fcs| fcs.kind);
        // One key has one default action: a control that a listener made one that uses the
        // key gets it here, and the page stays.
        scrolls &= !control_info.is_some_and(|kind| control_uses_scroll_key(kind, key));

        if control_info.is_some_and(FormControlKind::is_text_control) {
            let world = state.pipeline.dom.world_mut();
            let _ = world.insert_one(target, ShowCursor);
            handle_key_text(state, target, key, code, mods);
        } else {
            handle_key_widget(state, target, key, control_info);
        }
    }

    state.page_changed();
    // After the update: the listeners can have changed the content and the offset. The drain,
    // or the send below, has the new list.
    if scrolls {
        let _ = handle_scroll_key(state, key, mods);
    }

    // Phase 1 (in-task) — same phase-separated drain as the click path. Ship the
    // keyboard turn's updated frame whenever the drain did not already ship
    // it (keyed on `!shipped`, NOT `!suppress_default` — F3). Decoupling
    // frame-ship from default-suppression: a turn that mutates the DOM AND queues
    // an in-range traversal has `own_context_action == false` (traversal deferred)
    // so the drain shipped nothing, but the mutated frame must still ship this turn
    // rather than strand until Phase 2. An applied nav / a pushState render already
    // shipped (`shipped == true`), so this does not double-ship.
    let drained = DrainCoordinator::drain_synchronous_phase(state);
    if !drained.shipped {
        state.send_picture();
    }
}

/// Find the next/previous focusable element for Tab navigation.
///
/// Per HTML §6.6.3: elements with positive tabindex come first (in tabindex
/// order, then DOM order), followed by tabindex=0 elements in DOM order.
/// Uses a cached focusable list; cache is invalidated on DOM changes.
fn find_next_focusable(state: &mut ContentState, forward: bool) -> Option<elidex_ecs::Entity> {
    use elidex_ecs::Entity;

    // Build cache if not present.
    if state.focusable_cache.is_none() {
        let mut raw: Vec<(Entity, i32)> = Vec::new();
        collect_focusable_entities(&state.pipeline.dom, state.pipeline.document, &mut raw, 0);
        // Stable sort: positive tabindex first (ascending), then tabindex=0.
        // Within the same tabindex, DOM order is preserved (stable sort).
        raw.sort_by_key(|&(_, ti)| if ti > 0 { (0, ti) } else { (1, 0) });
        let focusables: Vec<Entity> = raw.into_iter().map(|(e, _)| e).collect();
        state.focusable_cache = Some(focusables);
    }

    let focusables = state.focusable_cache.as_ref().unwrap();
    if focusables.is_empty() {
        return None;
    }

    let current = current_focus(&state.pipeline.dom, state.pipeline.document);
    let current_idx = current.and_then(|target| focusables.iter().position(|&e| e == target));

    match current_idx {
        Some(idx) => {
            let next = if forward {
                (idx + 1) % focusables.len()
            } else {
                (idx + focusables.len() - 1) % focusables.len()
            };
            Some(focusables[next])
        }
        // With nothing focused the starting point is the Document (§6.6.5):
        // backward navigation then begins at the last area.
        None if current.is_none() && !forward => focusables.last().copied(),
        None => Some(focusables[0]),
    }
}

/// Recursively collect focusable entities in pre-order.
///
/// Per HTML §6.6.3: elements with negative tabindex are focusable but not
/// in the sequential focus navigation order (Tab key). Editing hosts (own
/// `contenteditable` true/plaintext-only) are UA-focusable via
/// [`elidex_dom_api::focus::is_focusable`]; their merely-editable descendants
/// are not (§6.8.4 — only the editing host, not the inherited-editability
/// children — so Tab lands on the host, not a child `<span>`).
fn collect_focusable_entities(
    dom: &elidex_ecs::EcsDom,
    entity: elidex_ecs::Entity,
    result: &mut Vec<(elidex_ecs::Entity, i32)>,
    depth: usize,
) {
    if depth > elidex_ecs::MAX_ANCESTOR_DEPTH {
        return;
    }

    // Collect only entities that are their OWN §6.6.3 tab stop (Codex R3 + R4):
    // admit `entity` iff `focus_target(entity) == Some(entity)`, i.e. it resolves
    // to itself under the §6.6.4 focusing-steps step-1 resolution + the shell
    // overlay gate. This excludes a `delegatesFocus` host with no focusable
    // delegate (resolves to `None` → `set_focus` would blur, leaving Tab stuck,
    // Codex R3) AND a host *with* a delegate (resolves to the delegate, not the
    // host → Tab would focus the delegate, which is not in this cache, so
    // `find_next_focusable`'s exact-entity lookup of `current_focus` would miss and
    // restart at `focusables[0]`, Codex R4). Making such a host's shadow delegate
    // itself Tab-reachable (collected with C2-aware ordering) is PR-A3.
    if super::focus::focus_target(dom, entity) == Some(entity) {
        // §6.6.3 "rules for parsing integers" via the shared tabindex parser, so
        // the Tab-order collector agrees with `is_focusable` and the `tabIndex`
        // getter instead of running a second `str::parse::<i32>()` path: a
        // leading-integer value like `tabindex="2foo"` sorts as order 2, and
        // `tabindex="-1foo"` is correctly excluded from Tab order. A null/absent
        // value defaults to 0 (the per-element default already gated focusable).
        let tabindex = dom
            .world()
            .get::<&elidex_ecs::Attributes>(entity)
            .ok()
            .and_then(|a| {
                a.get("tabindex")
                    .and_then(|v| elidex_dom_api::focus::parse_tab_index_value(&v.to_scalar()))
            })
            .unwrap_or(0);
        // Negative tabindex: focusable but not in Tab order.
        if tabindex >= 0 {
            result.push((entity, tabindex));
        }
    }
    let mut child = dom.get_first_child(entity);
    while let Some(c) = child {
        collect_focusable_entities(dom, c, result, depth + 1);
        child = dom.get_next_sibling(c);
    }
}

/// Handle keyboard input for text-like controls (text, password, textarea, email, etc.).
fn handle_key_text(
    state: &mut ContentState,
    target: elidex_ecs::Entity,
    key: &str,
    code: &str,
    mods: ModifierState,
) {
    // Check for Ctrl/Cmd+A (select all).
    let is_select_all = (mods.ctrl || mods.meta) && matches!(key, "a" | "A");

    // Check for Ctrl/Cmd+C/X/V (clipboard).
    let is_clipboard = (mods.ctrl || mods.meta) && matches!(key, "c" | "C" | "x" | "X" | "v" | "V");

    if is_select_all {
        if let Ok(mut fcs) = state
            .pipeline
            .dom
            .world_mut()
            .get::<&mut FormControlState>(target)
        {
            elidex_form::select_all(&mut fcs);
        }
        state.reset_caret_blink();
    } else if is_clipboard {
        handle_clipboard(state, target, key);
    } else if mods.shift && (key == "ArrowLeft" || key == "ArrowRight") {
        // Shift+Arrow extends selection.
        if let Ok(mut fcs) = state
            .pipeline
            .dom
            .world_mut()
            .get::<&mut FormControlState>(target)
        {
            elidex_form::extend_selection(&mut fcs, key == "ArrowRight");
        }
        state.reset_caret_blink();
    } else {
        // The user-edit funnel: `input` fires iff the key changed the value (a
        // caret move or readonly navigation is `Consumed` with no change).
        let (action, changed) =
            elidex_form::apply_user_edit(&mut state.pipeline.dom, target, |fcs| {
                elidex_form::form_control_key_input_action(fcs, key, code)
            })
            .map_or((KeyAction::None, false), |e| (e.result, e.changed));

        match action {
            KeyAction::Consumed => {
                if changed {
                    // Determine input type for InputEvent.
                    let input_type = match key {
                        "Backspace" => "deleteContentBackward",
                        "Delete" => "deleteContentForward",
                        "Enter" => "insertLineBreak",
                        _ if key.chars().count() == 1 => "insertText",
                        _ => "",
                    };
                    let data = if input_type == "insertText" {
                        Some(key)
                    } else {
                        None
                    };
                    dispatch_input_event_typed(state, target, input_type, data);
                }
                state.reset_caret_blink();
            }
            KeyAction::Submit => submit_implicitly(state, target, mods),
            KeyAction::None => {}
        }
    }
}

/// Handle keyboard input for non-text widget controls (checkbox, radio, select).
fn handle_key_widget(
    state: &mut ContentState,
    target: elidex_ecs::Entity,
    key: &str,
    control_info: Option<FormControlKind>,
) {
    match control_info {
        Some(FormControlKind::Checkbox) if key == " " => {
            let dom = &mut state.pipeline.dom;
            let Some(replaced) = elidex_form::toggle_checkbox(dom, target) else {
                return;
            };
            // S15: Checkbox Space fires a synthetic click event.
            let mut click_event = DispatchEvent::new_composed("click", target);
            click_event.payload = EventPayload::Mouse(MouseEventInit::default());
            if state.pipeline.dispatch_during_turn(&mut click_event) {
                elidex_form::undo_checkbox_toggle(&mut state.pipeline.dom, target, replaced);
            } else {
                dispatch_state_change_events(state, target);
            }
        }
        Some(FormControlKind::Radio) => {
            if key == " " {
                if elidex_form::toggle_radio(&mut state.pipeline.dom, target) {
                    dispatch_input_event(state, target);
                }
            } else if key == "ArrowDown" || key == "ArrowRight" {
                toggle_radio_with_events(state, target, true);
            } else if key == "ArrowUp" || key == "ArrowLeft" {
                toggle_radio_with_events(state, target, false);
            }
        }
        Some(FormControlKind::Select) => {
            if key == "ArrowDown" || key == "ArrowUp" {
                let down = key == "ArrowDown";
                if elidex_form::navigate_select(&mut state.pipeline.dom, target, down) {
                    dispatch_input_event(state, target);
                }
            } else if key == "Enter" || key == "Escape" || key == " " {
                // Toggle dropdown open/close.
                if let Ok(mut fcs) = state
                    .pipeline
                    .dom
                    .world_mut()
                    .get::<&mut FormControlState>(target)
                {
                    fcs.dropdown_open = !fcs.dropdown_open;
                }
            }
        }
        _ => {}
    }
}

/// Toggle a radio button via arrow navigation and dispatch input + change events.
fn toggle_radio_with_events(state: &mut ContentState, current: elidex_ecs::Entity, forward: bool) {
    if let Some(next) =
        elidex_form::radio::radio_arrow_navigate(&state.pipeline.dom, current, forward)
    {
        set_focus(&mut state.pipeline, next);
        if elidex_form::toggle_radio(&mut state.pipeline.dom, next) {
            dispatch_state_change_events(state, next);
        }
    }
}

// Test builds swap the system clipboard for an in-memory one (hermetic cut / paste cells).
#[cfg(test)]
use super::test_support::{
    set_test_clipboard as set_clipboard_text, test_clipboard_text as get_clipboard_text,
};

/// Set text into the system clipboard.
#[cfg(not(test))]
fn set_clipboard_text(text: &str) {
    match arboard::Clipboard::new() {
        Ok(mut clipboard) => {
            if let Err(e) = clipboard.set_text(text) {
                tracing::warn!(error = %e, "clipboard: copy/cut failed to set text");
            }
        }
        Err(e) => tracing::warn!(error = %e, op = "copy", "clipboard: init failed"),
    }
}

/// Get text from the system clipboard.
#[cfg(not(test))]
fn get_clipboard_text() -> Option<String> {
    match arboard::Clipboard::new() {
        Ok(mut c) => match c.get_text() {
            Ok(text) => Some(text),
            Err(e) => {
                tracing::warn!(error = %e, "clipboard: paste failed to get text");
                None
            }
        },
        Err(e) => {
            tracing::warn!(error = %e, op = "paste", "clipboard: init failed");
            None
        }
    }
}

/// Handle clipboard operations (Ctrl/Cmd+C/X/V).
fn handle_clipboard(state: &mut ContentState, target: elidex_ecs::Entity, key: &str) {
    match key {
        "c" | "C" => {
            let text = state
                .pipeline
                .dom
                .world()
                .get::<&FormControlState>(target)
                .ok()
                .map(|fcs| elidex_form::clipboard_copy(&fcs))
                .unwrap_or_default();
            if !text.is_empty() {
                set_clipboard_text(&text);
            }
        }
        "x" | "X" => {
            let (text, changed) = elidex_form::apply_user_edit(
                &mut state.pipeline.dom,
                target,
                elidex_form::clipboard_cut,
            )
            .map_or((String::new(), false), |e| (e.result, e.changed));
            // `clipboard_cut` returns text iff it deleted a non-empty selection,
            // so `changed` is equivalent to `!text.is_empty()`.
            if changed {
                set_clipboard_text(&text);
                dispatch_input_event_typed(state, target, "deleteByCut", None);
                state.reset_caret_blink();
            }
        }
        "v" | "V" => {
            if let Some(text) = get_clipboard_text() {
                // A readonly / full-`maxlength` paste changes nothing → no `input`.
                let edit = elidex_form::apply_user_edit(&mut state.pipeline.dom, target, |fcs| {
                    elidex_form::clipboard_paste(fcs, &text);
                });
                if edit.is_some_and(|e| e.changed) {
                    dispatch_input_event_typed(state, target, "insertFromPaste", Some(&text));
                }
                state.reset_caret_blink();
            }
        }
        _ => {}
    }
}

// ---------------------------------------------------------------------------
// Iframe event routing
// ---------------------------------------------------------------------------

/// Blur the focus held inside in-process iframe `entity` (its separate `EcsDom`
/// is unreachable from the parent and sibling-iframe focus writers). Called
/// whenever focus leaves an iframe — to a top-level element ([`handle_click`])
/// or to a sibling iframe ([`try_route_click_to_iframe`]) — so a frame the user
/// has left does not keep its `activeElement` / `:focus` / caret live. No-op for
/// an unknown or out-of-process iframe.
fn blur_iframe_focus(state: &mut ContentState, entity: elidex_ecs::Entity) {
    if let Some(super::iframe::IframeHandle::InProcess(iframe)) =
        state.iframes.get_mut(entity).map(|entry| &mut entry.handle)
    {
        super::focus::blur_current(&mut iframe.pipeline);
        iframe.pipeline.update_due = true;
    }
}

/// Reconcile the `focused_iframe` side field against the parent document's
/// canonical `FOCUS` bit after a JS turn. A parent-side script `HTMLElement.
/// focus()` (e.g. from a timer / `postMessage` handler) can move the parent's
/// focused area off the `<iframe>` element WITHOUT going through `handle_click`'s
/// `focused_iframe.take()` + `blur_iframe_focus`. When the canonical bit no
/// longer points at the focused iframe element, focus has left the frame — blur
/// the in-process child so it stops painting `:focus` / caret and clears its
/// `activeElement`, then drop the side field so key routing stops. OOP frames
/// need a cross-process blur message (slot `#11-oop-iframe-focus-lifecycle`;
/// `blur_iframe_focus` is a no-op for them, so only the side field is dropped).
pub(super) fn reconcile_focused_iframe(state: &mut ContentState) {
    let Some(iframe_entity) = state.focused_iframe else {
        return;
    };
    if current_focus(&state.pipeline.dom, state.pipeline.document) != Some(iframe_entity) {
        blur_iframe_focus(state, iframe_entity);
        state.focused_iframe = None;
    }
}

/// Check if a hit-test result landed on an `<iframe>` element that has a loaded
/// iframe context. Returns `true` if the event was routed to the iframe
/// (caller should skip normal dispatch).
///
/// Events do NOT bubble out of iframe boundaries (WHATWG HTML: iframe is an
/// event boundary).
pub(super) fn try_route_click_to_iframe(
    state: &mut ContentState,
    hit: &HitTestResult,
    click: &crate::ipc::MouseClickEvent,
) -> bool {
    use super::iframe::{click_event_types, mouse_event_init_from_click};
    use super::iframe::{BrowserToIframe, IframeHandle};

    let hit_entity = hit.target.entity();
    let origin = state
        .pipeline
        .dom
        .world()
        .get::<&elidex_plugin::LayoutBox>(hit_entity)
        .ok()
        .map(|lb| lb.content.origin)
        .unwrap_or_default();

    // The content box of the element is the viewport of the frame.
    let (at, origin) = (hit.point.to_f64(), origin.to_f64());
    let point = elidex_plugin::Point::new(at.x - origin.x, at.y - origin.y);
    let local_click = crate::ipc::MouseClickEvent {
        point: point.to_f32(),
        // The same mapping, but what `click.point` lost by its rounding to f32 stays.
        client_point: point + (click.client_point - click.point.to_f64()),
        button: click.button,
        mods: click.mods,
        // Pass through the parent's placement seq. The frame gets its viewport from the box
        // of its element (`iframe::render_frames`) and does not act on this seq;
        // the field is carried only to satisfy the shared `MouseClickEvent` shape.
        placement_seq: click.placement_seq,
    };

    let Some(entry) = state.iframes.get_mut(hit_entity) else {
        return false;
    };
    let (frame_hit, activates) = match &mut entry.handle {
        IframeHandle::InProcess(iframe) => {
            let hit = iframe.pipeline.hit_test(local_click.point);
            (hit, hit.is_some())
        }
        // The frame thread does its own hit test.
        IframeHandle::OutOfProcess(_) => (None, true),
    };
    if activates {
        state.notify_user_activation(InputDocument::Frame(hit_entity));
    }

    // Focus is moving into the iframe's browsing context, so in the PARENT
    // document the focused area becomes the `<iframe>` element itself (WHATWG
    // HTML §6.6: a navigable container is the parent's focusable area / DOM
    // anchor while focus is inside the nested context). Focus the `<iframe>`
    // element (`hit_entity`) in the parent — `set_focus` first blurs+change-on-
    // blurs the parent's previous focus, then designates the iframe element so
    // parent scripts read `document.activeElement === iframeEl` and
    // `hasFocus() === true` (both routed via `current_focus`) instead of falling
    // back to `<body>`/false while keyboard focus is actually inside the frame.
    // Each pipeline owns its own `EcsDom`, so the iframe-side `set_focus` below
    // cannot reach the parent `FOCUS` bit. Runs for both in-process and OOP
    // iframes (the `<iframe>` element is default-focusable as a navigable
    // container).
    // No other script of the page runs for a routed click, so the baseline is here.
    let page = &mut state.pipeline;
    page.with_baseline(|page| super::focus::set_focus(page, hit_entity));
    // ...and any *other* iframe that previously held focus — a sibling
    // iframe-to-iframe click. Each frame owns a separate `EcsDom`, so the
    // iframe-side `set_focus` below reaches none of the others; without this the
    // old iframe keeps its `activeElement` / `:focus` / caret live, leaving two
    // iframes focused at once. (Re-clicking the same iframe is `prev ==
    // hit_entity` — nothing to blur.)
    if let Some(prev) = state.focused_iframe {
        if prev != hit_entity {
            blur_iframe_focus(state, prev);
        }
    }

    let Some(entry) = state.iframes.get_mut(hit_entity) else {
        return false;
    };

    match &mut entry.handle {
        IframeHandle::InProcess(iframe) => {
            if let Some(hit) = frame_hit {
                let target = hit.target.entity();
                // Shared helpers for MouseEventInit + event type selection (B3/B4 fix).
                let mouse_init = mouse_event_init_from_click(&local_click);
                for &event_type in click_event_types(local_click.button) {
                    let mut event = DispatchEvent::new_composed(event_type, target);
                    if event_type == "auxclick" {
                        event.cancelable = false;
                    }
                    if event_type == "click" {
                        let dom = &mut iframe.pipeline.dom;
                        elidex_form::click_dirties_checkedness(dom, target);
                    }
                    event.payload = elidex_plugin::EventPayload::Mouse(mouse_init.clone());
                    let prevented = iframe.pipeline.dispatch_event(&mut event);
                    if event_type == "mousedown"
                        && caret::follows_mousedown(&iframe.pipeline, target, prevented)
                    {
                        caret::place_on_mousedown(&mut iframe.pipeline, &hit, &local_click);
                        // Move focus within the iframe through the same reconciler the
                        // top-level document uses (operating on the iframe's own
                        // `PipelineResult`) — one focusing-steps path for every document.
                        super::focus::set_focus(&mut iframe.pipeline, target);
                    }
                }
                iframe.pipeline.update_due = true;
            }
        }
        IframeHandle::OutOfProcess(oop) => {
            let _ = oop.channel.send(BrowserToIframe::MouseClick(local_click));
        }
    }

    state.focused_iframe = Some(hit_entity);
    true
}

/// Route keyboard events to the focused iframe. Returns whether the event was routed. It
/// runs no script of the page.
pub(super) fn try_route_key_to_iframe(
    state: &mut ContentState,
    event_type: &str,
    key: &str,
    code: &str,
    repeat: bool,
    mods: ModifierState,
) -> bool {
    use super::iframe::{BrowserToIframe, IframeHandle};

    let Some(iframe_entity) = state.focused_iframe else {
        return false;
    };
    // Gate on the parent document's canonical `FOCUS` bit, not just this side
    // field: a parent-side `HTMLElement.focus()` (e.g. from a timer / postMessage
    // handler) can move the parent's focused area off the `<iframe>` element
    // without touching `state.focused_iframe`, after which the key belongs to the
    // now-focused parent control. `set_focus` keeps the parent `FOCUS` bit ON the
    // `<iframe>` element while focus is inside it, so
    // `current_focus(parent) != iframe_entity` means focus has left the frame —
    // let the parent handle the key. The side field is left intact so the next
    // top-level click's `focused_iframe.take()` + `blur_iframe_focus` still runs
    // the iframe's deferred blur.
    if current_focus(&state.pipeline.dom, state.pipeline.document) != Some(iframe_entity) {
        return false;
    }
    if state.iframes.get(iframe_entity).is_none() {
        state.focused_iframe = None;
        return false;
    }
    if key_activates(event_type, key, mods) {
        state.notify_user_activation(InputDocument::Frame(iframe_entity));
    }
    let Some(entry) = state.iframes.get_mut(iframe_entity) else {
        return false;
    };

    match &mut entry.handle {
        IframeHandle::InProcess(iframe) => {
            let init = elidex_plugin::KeyboardEventInit {
                key: key.to_string(),
                code: code.to_string(),
                repeat,
                alt_key: mods.alt,
                ctrl_key: mods.ctrl,
                meta_key: mods.meta,
                shift_key: mods.shift,
                ..Default::default()
            };
            let key = iframe.pipeline.dispatch_key_event(event_type, init);
            iframe.pipeline.update_due |= key.answer.dispatched();
        }
        IframeHandle::OutOfProcess(oop) => {
            // Forward both keydown and keyup to OOP iframes (B5 fix).
            let _ = oop.channel.send(BrowserToIframe::KeyEvent {
                event_type: event_type.to_string(),
                key: key.to_string(),
                code: code.to_string(),
                repeat,
                mods,
            });
        }
    }
    true
}

#[cfg(test)]
#[path = "check_click_tests.rs"]
mod check_click_tests;

#[cfg(test)]
#[path = "key_click_tests.rs"]
mod key_click_tests;

#[cfg(test)]
#[path = "event_handlers_tests.rs"]
mod tests;
