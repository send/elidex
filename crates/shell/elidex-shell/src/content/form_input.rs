//! Form control interaction: checkbox toggle, label click, and event dispatch.

use elidex_ecs::ElementState as DomElementState;
use elidex_ecs::Entity;
use elidex_form::{FormControlKind, FormControlState};
use elidex_plugin::{EventPayload, MouseEventInit};
use elidex_script_session::{DispatchEvent, HostDriver};

use crate::app::hover::update_element_state;

use super::focus::set_focus;
use super::ContentState;

/// Toggle a checkbox's checked state on click.
///
/// Returns `true` after toggling a checkbox whose own disabled flag is clear.
/// HTML §4.10.19.5 requires disabled controls to suppress clicks queued on
/// the user interaction task source. A disabled fieldset can also disable a control.
pub(super) fn toggle_checkbox_if_needed(dom: &mut elidex_ecs::EcsDom, entity: Entity) -> bool {
    let is_enabled_checkbox = dom
        .world()
        .get::<&FormControlState>(entity)
        .is_ok_and(|fcs| fcs.kind == FormControlKind::Checkbox && !fcs.disabled);

    if !is_enabled_checkbox {
        return false;
    }

    let new_checked = if let Ok(mut fcs) = dom.world_mut().get::<&mut FormControlState>(entity) {
        fcs.checked = !fcs.checked;
        fcs.checked
    } else {
        return false;
    };

    // Sync ElementState CHECKED flag for CSS :checked matching.
    update_element_state(dom, entity, |s| {
        s.set(DomElementState::CHECKED, new_checked);
    });
    true
}

/// Handle label click: dispatch a synthetic click on the associated form control.
///
/// Per HTML spec §4.10.4, activating a label dispatches a click event on the
/// target control. This simplified implementation dispatches a synthetic click
/// and handles focus + checkbox toggle as side effects.
pub(super) fn handle_label_click(
    state: &mut ContentState,
    clicked_entity: Entity,
    already_toggled: bool,
) {
    // Walk up to find a <label> ancestor (or the clicked entity itself).
    let label_entity = find_label_ancestor(&state.pipeline.dom, clicked_entity);
    let Some(label_entity) = label_entity else {
        return;
    };

    let Some(target) = elidex_form::find_label_target(&state.pipeline.dom, label_entity) else {
        return;
    };

    set_focus(&mut state.pipeline, target);

    // Dispatch a synthetic click event on the target control.
    let mut synthetic_click = DispatchEvent::new_composed("click", target);
    synthetic_click.payload = EventPayload::Mouse(MouseEventInit::default());
    let prevented = state.pipeline.dispatch_event(&mut synthetic_click);

    // If the target is a checkbox, toggle it (unless already toggled by direct click
    // or the synthetic click was prevented).
    if !already_toggled && !prevented && toggle_checkbox_if_needed(&mut state.pipeline.dom, target)
    {
        dispatch_state_change_events(state, target);
    }
}

/// Dispatch "input" then "change" events for a checkbox/radio state change.
///
/// HTML §§4.10.5.1.15–16: checkbox and radio activation stops if the
/// element is disconnected. For a connected control, both events bubble
/// and only `input` is composed. This helper performs the dispatch steps.
pub(super) fn dispatch_state_change_events(state: &mut ContentState, target: Entity) {
    dispatch_input_event(state, target);
    // DOM spec: "change" event is NOT composed (does not cross shadow boundaries).
    let mut change_event = DispatchEvent::new("change", target);
    change_event.cancelable = false;
    state.pipeline.dispatch_event(&mut change_event);
}

/// Dispatch an "input" event on the given entity (HTML spec §4.10.5.5).
///
/// Per UI Events spec, `InputEvent` is always composed (bubbles across
/// shadow boundaries). This applies to both checkbox/radio toggles and
/// text control edits.
pub(super) fn dispatch_input_event(state: &mut ContentState, target: Entity) {
    dispatch_input_event_typed(state, target, "", None);
}

/// Dispatch an "input" event with `inputType` and data (`InputEvent` interface).
///
/// Text-control edit callers fire it only when the form crate's user-edit funnel
/// reports the user changed the value (HTML §4.10.5.5); checkbox / radio /
/// select state changes fire it from their own state-change paths.
pub(super) fn dispatch_input_event_typed(
    state: &mut ContentState,
    target: Entity,
    input_type: &str,
    data: Option<&str>,
) {
    let mut event = DispatchEvent::new_composed("input", target);
    event.cancelable = false;
    // Per Input Events Level 2: always set InputEvent payload.
    // For checkbox/radio, inputType is "" and data is null.
    event.payload = EventPayload::Input(elidex_plugin::InputEventInit {
        input_type: input_type.to_string(),
        data: data.map(String::from),
        is_composing: false,
    });
    state.pipeline.dispatch_event(&mut event);
}

/// Handle implicit form submission (Enter on text input/password).
///
/// Per HTML §4.10.22.3 (form submission algorithm; the implicit-Enter
/// trigger is §4.10.22.2): finds the form owner, dispatches a "submit"
/// event, and if not prevented, runs the method-dispatched submission.
///
/// Sandbox `allow-forms` enforcement: if this document is inside a sandboxed
/// iframe without `allow-forms`, form submission is silently blocked
/// (WHATWG HTML §4.8.5).
pub(super) fn handle_form_submit(state: &mut ContentState, target: Entity) {
    // Sandbox allow-forms check: block form submission in sandboxed iframes
    // that do not have the allow-forms flag.
    if !state.pipeline.runtime.forms_allowed() {
        return;
    }
    let Some(form_entity) = elidex_form::resolve_form_owner(&state.pipeline.dom, target) else {
        return;
    };
    // §4.10.22.3 step 1.
    if cannot_navigate(state, form_entity) {
        return;
    }

    // Dispatch the "submit" event on the form element.
    let mut submit_event = DispatchEvent::new("submit", form_entity);
    submit_event.cancelable = true;
    let prevented = state.pipeline.dispatch_event(&mut submit_event);

    // §4.10.22.3 steps 5.8 and 5.9: a listener can have removed the form.
    if prevented || cannot_navigate(state, form_entity) {
        return;
    }

    // §4.10.22.3 steps 10-11: resolve the submitter's effective method and
    // branch. The submitter `formmethod`/`formaction` override + nearest-
    // ancestor-dialog resolution live in the engine-independent
    // `build_form_submission`. `None` = method=dialog with no ancestor
    // `<dialog>` (step 11.1 silent return).
    let Some(submission) =
        elidex_form::build_form_submission(&state.pipeline.dom, form_entity, Some(target))
    else {
        return;
    };

    match submission {
        elidex_form::FormSubmission::Navigate {
            action,
            method,
            enctype,
            data,
        } => navigate_submission(state, &action, &method, &enctype, &data),
        elidex_form::FormSubmission::Dialog { subject, result } => {
            // §4.10.22.3 step 11.6: close the dialog `subject` with `result`.
            // The engine-independent algorithm performs the state mutation
            // (removes `open` via the chokepoint → MutationObserver, clears
            // the modal marker, sets returnValue); we fire the `close` event
            // here (close-the-dialog step 13) iff the dialog was open —
            // mirroring the `reset_form` precedent (caller fires the event).
            if elidex_dom_api::close_the_dialog(&mut state.pipeline.dom, subject, result.as_ref()) {
                let mut close_event = DispatchEvent::new("close", subject);
                close_event.bubbles = false;
                close_event.cancelable = false;
                state.pipeline.dispatch_event(&mut close_event);
            }
        }
    }
}

/// Whether `form` cannot navigate (HTML §4.6.5): it is not connected, or not in the
/// document that is shown.
fn cannot_navigate(state: &ContentState, form: Entity) -> bool {
    let pipeline = &state.pipeline;
    !pipeline.dom.is_connected(form) || pipeline.dom.node_document(form) != Some(pipeline.document)
}

/// Navigate-branch submission (§4.10.22.3 steps 12+): resolve the action
/// (empty → current document URL), build the target URL, and execute.
fn navigate_submission(
    state: &mut ContentState,
    action: &str,
    method: &str,
    enctype: &str,
    data: &[elidex_form::FormDataEntry],
) {
    // The VM's URL: a `pushState` of a listener of this submission changes it at
    // once, the shell's copy only when the history work is drained.
    let Some(document_url) = state.pipeline.runtime.current_url() else {
        return;
    };
    // §4.10.22.3 step 13: empty action → the document's URL.
    let action = if action.is_empty() {
        document_url.as_str()
    } else {
        action
    };
    if let Some(target_url) = build_submission_url(&document_url, method, data, action) {
        execute_submission(state, method, enctype, data, &target_url);
    }
}

/// Resolve and build the submission target URL.
///
/// For GET: replaces query with form-encoded data, preserves fragment from action URL
/// (WHATWG §4.10.22.3 "Mutate action URL").
/// For POST: preserves existing query, strips fragment.
fn build_submission_url(
    document_url: &url::Url,
    method: &str,
    data: &[elidex_form::FormDataEntry],
    action: &str,
) -> Option<url::Url> {
    let resolved = crate::app::navigation::resolve_nav_url(Some(document_url), action)?;
    let encoded = elidex_form::encode_form_urlencoded(data);

    if method == "get" {
        let mut target_url = resolved;
        // WHATWG §4.10.22.3 "Mutate action URL": GET replaces the query entirely.
        target_url.set_query(if encoded.is_empty() {
            None
        } else {
            Some(&encoded)
        });
        // WHATWG §4.10.22.3 "Mutate action URL": fragment is preserved from the action URL.
        Some(target_url)
    } else {
        let mut target_url = resolved;
        target_url.set_fragment(None);
        Some(target_url)
    }
}

/// Execute the form submission (navigate with GET or POST).
fn execute_submission(
    state: &mut ContentState,
    method: &str,
    enctype: &str,
    data: &[elidex_form::FormDataEntry],
    target_url: &url::Url,
) {
    // §4.10.22.3 steps 24 and 25.
    let pipeline = &state.pipeline;
    let cursor_op = if pipeline.dom.is_completely_loaded(pipeline.document) {
        super::navigation::HistoryCursorOp::Push
    } else {
        super::navigation::HistoryCursorOp::Replace
    };
    if method == "get" {
        super::navigation::handle_navigate(state, target_url, cursor_op, None);
    } else if method == "post" {
        if enctype == "multipart/form-data" {
            tracing::warn!(
                url = %elidex_net::display_url(target_url),
                "multipart/form-data enctype not yet supported, falling back to urlencoded"
            );
        }
        let encoded = elidex_form::encode_form_urlencoded(data);
        tracing::debug!(
            url = %elidex_net::display_url(target_url),
            entries = data.len(),
            "POST form submission"
        );
        let request = elidex_net::Request {
            method: "POST".to_string(),
            url: target_url.clone(),
            headers: vec![(
                "Content-Type".to_string(),
                "application/x-www-form-urlencoded".to_string(),
            )],
            body: bytes::Bytes::from(encoded),
            ..Default::default()
        };
        super::navigation::handle_navigate(state, target_url, cursor_op, Some(request));
    }
}

/// Reset button path. HTML §4.10.23 fires a bubbling, cancelable reset
/// event and runs the controls' reset algorithms only if it was not canceled.
pub(super) fn handle_form_reset(state: &mut ContentState, target: Entity) {
    let Some(form_entity) = elidex_form::resolve_form_owner(&state.pipeline.dom, target) else {
        return;
    };

    let mut reset_event = DispatchEvent::new("reset", form_entity);
    reset_event.cancelable = true;
    let prevented = state.pipeline.dispatch_event(&mut reset_event);

    if !prevented {
        let records = elidex_form::reset_form(&mut state.pipeline.dom, form_entity);
        if !records.is_empty() {
            state.pipeline.deliver_records_and_drain(&records);
        }
    }
}

/// The control that a press on `hit` acts on: the `<button>` that `hit` is in, unless an
/// element that a press acts on is nearer (DOM §2.9 *dispatch* picks the nearest element
/// with activation behavior), otherwise `hit` itself.
pub(super) fn pressed_control(dom: &elidex_ecs::EcsDom, hit: Entity) -> Entity {
    std::iter::successors(Some(hit), |&e| dom.get_parent(e))
        .take(elidex_ecs::MAX_ANCESTOR_DEPTH)
        .find(|&e| is_pressable(dom, e))
        .filter(|&e| dom.has_tag(e, "button"))
        .unwrap_or(hit)
}

/// Whether a press acts on `element` itself and not on an element around it.
fn is_pressable(dom: &elidex_ecs::EcsDom, element: Entity) -> bool {
    let is = |tag| dom.has_tag(element, tag);
    dom.is_html_namespace(element)
        && (["button", "input", "label", "select"].into_iter().any(is)
            || ((is("a") || is("area")) && dom.has_attribute(element, "href"))
            || (is("summary")
                && dom
                    .get_parent(element)
                    .is_some_and(|parent| dom.has_tag(parent, "details"))))
}

/// Walk up ancestors to find a `<label>` element.
fn find_label_ancestor(dom: &elidex_ecs::EcsDom, entity: Entity) -> Option<Entity> {
    if elidex_form::is_label(dom, entity) {
        return Some(entity);
    }
    let mut current = dom.get_parent(entity);
    for _ in 0..elidex_ecs::MAX_ANCESTOR_DEPTH {
        let e = current?;
        if elidex_form::is_label(dom, e) {
            return Some(e);
        }
        current = dom.get_parent(e);
    }
    None
}

#[test]
fn reset_button_delivers_output_child_list_changes() {
    use super::test_support::{build_test_content_state, entity, eval, event_log};

    let (mut state, _browser) = build_test_content_state(
        "<!doctype html><body><form><output id=o><b>old</b></output><input type=reset id=r></form></body>",
        "",
    );
    eval(
        &mut state.pipeline,
        "
        const output = document.getElementById('o');
        const observer = new MutationObserver(records => {
            document.body.setAttribute('data-log', [records.length, records[0].type,
                records[0].removedNodes[0].nodeName, records[0].addedNodes[0].data].join());
        });
        observer.observe(output, {childList: true});
    ",
    );
    let button = entity(&state, "r");
    handle_form_reset(&mut state, button);
    assert_eq!(event_log(&state.pipeline), "1,childList,B,old");
}
