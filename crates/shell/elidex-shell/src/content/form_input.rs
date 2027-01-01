//! Form control interaction: checkbox toggle, label click, and event dispatch.

use elidex_ecs::{ElementNameQuery, Entity};
use elidex_form::ImplicitSubmission;
use elidex_html_interaction::{activate_button, submit_form};
use elidex_plugin::{EventPayload, MouseEventInit};
use elidex_script_session::DispatchEvent;

use crate::ipc::ModifierState;

use super::activation_host::perform_form_request;
use super::focus::set_focus;
use super::ContentState;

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

    if !already_toggled {
        elidex_form::click_dirties_checkedness(&mut state.pipeline.dom, target);
    }
    // Dispatch a synthetic click event on the target control.
    let mut synthetic_click = DispatchEvent::new_composed("click", target);
    synthetic_click.payload = EventPayload::Mouse(MouseEventInit::default());
    let prevented = state.pipeline.dispatch_during_turn(&mut synthetic_click);

    // If the target is a checkbox, toggle it (unless already toggled by direct click
    // or the synthetic click was prevented).
    if !already_toggled
        && !prevented
        && elidex_form::toggle_checkbox(&mut state.pipeline.dom, target).is_some()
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
    state.pipeline.dispatch_during_turn(&mut change_event);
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
    state.pipeline.dispatch_during_turn(&mut event);
}

/// Enter in the text control `control`: implicitly submit its form (HTML §4.10.22.2).
///
/// The default button is the activation target of its own click (DOM §2.9 *dispatch*), so
/// a label or a link around it does nothing. The submission can replace the document, so
/// the caller reads no entity afterwards.
pub(super) fn submit_implicitly(state: &mut ContentState, control: Entity, mods: ModifierState) {
    match elidex_form::implicit_submission(&state.pipeline.dom, control) {
        Some(ImplicitSubmission::ClickDefaultButton(button)) => {
            let mut click = DispatchEvent::new_composed("click", button);
            click.payload = EventPayload::Mouse(MouseEventInit {
                alt_key: mods.alt,
                ctrl_key: mods.ctrl,
                meta_key: mods.meta,
                shift_key: mods.shift,
                ..Default::default()
            });
            if !state.pipeline.dispatch_during_turn(&mut click) {
                activate_button(state, button);
            }
        }
        // Step 3. The form is submitted from itself: the control is no submitter.
        Some(ImplicitSubmission::SubmitFromForm) => {
            if let Some(form) = elidex_form::resolve_form_owner(&state.pipeline.dom, control) {
                submit_form(state, form, None);
            }
        }
        None => {}
    }
    perform_form_request(state);
}

/// The control that a press on `hit` acts on: the `<button>` that `hit` is in, unless an
/// element that a press acts on is nearer (DOM §2.9 *dispatch* picks the nearest element
/// with activation behavior), otherwise `hit` itself.
pub(super) fn pressed_control(dom: &elidex_ecs::EcsDom, hit: Entity) -> Entity {
    std::iter::successors(Some(hit), |&e| dom.get_parent(e))
        .take(elidex_ecs::MAX_ANCESTOR_DEPTH)
        .find(|&e| is_pressable(dom, e))
        .filter(|&e| dom.matches_element_name(e, ElementNameQuery::Html("button")))
        .unwrap_or(hit)
}

/// Whether a press acts on `element` itself and not on an element around it.
fn is_pressable(dom: &elidex_ecs::EcsDom, element: Entity) -> bool {
    let is_html = |node, name| dom.matches_element_name(node, ElementNameQuery::Html(name));
    let is = |name| is_html(element, name);
    ["button", "input", "label", "select"].into_iter().any(is)
        || ((is("a") || is("area")) && dom.has_attribute(element, "href"))
        || (is("summary")
            && dom
                .get_parent(element)
                .is_some_and(|parent| is_html(parent, "details")))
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
    activate_button(&mut state, button);
    assert_eq!(event_log(&state.pipeline), "1,childList,B,old");
}
