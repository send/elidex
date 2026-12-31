//! IME (Input Method Editor) event handling.

use elidex_form::FormControlState;
use elidex_plugin::{CompositionEventInit, EventPayload};
use elidex_script_session::DispatchEvent;

use crate::ipc::ImeKind;

use super::form_input::dispatch_input_event_typed;
use super::ContentState;

/// Check if the focused entity is an editable text control.
fn is_editable_text(state: &ContentState, target: elidex_ecs::Entity) -> bool {
    state
        .pipeline
        .dom
        .world()
        .get::<&FormControlState>(target)
        .is_ok_and(|fcs| fcs.kind.is_text_control() && !fcs.disabled && !fcs.readonly)
}

/// Handle an IME event from the browser thread.
#[allow(clippy::too_many_lines)]
pub(super) fn handle_ime(state: &mut ContentState, kind: ImeKind) {
    // The focused element (canonical FOCUS bit); `current_focus` filters
    // connectedness, subsuming the prior "still exists" check.
    let Some(target) =
        elidex_dom_api::focus::current_focus(&state.pipeline.dom, state.pipeline.document)
    else {
        return;
    };

    match kind {
        ImeKind::Preedit(text) => {
            // Preedit only requires the control to be a text control (not readonly check
            // since composition display is read-only visual feedback).
            let (is_text_control, was_composing) = state
                .pipeline
                .dom
                .world()
                .get::<&FormControlState>(target)
                .ok()
                .map_or((false, false), |fcs| {
                    (
                        fcs.kind.is_text_control() && !fcs.disabled,
                        fcs.composition_text.is_some(),
                    )
                });

            if is_text_control {
                // Cap composition text once, reuse for both storage and event dispatch.
                const MAX_COMPOSITION_LEN: usize = 10_000;
                let capped_text = if text.len() > MAX_COMPOSITION_LEN {
                    text.chars().take(MAX_COMPOSITION_LEN).collect::<String>()
                } else {
                    text
                };

                if let Ok(mut fcs) = state
                    .pipeline
                    .dom
                    .world_mut()
                    .get::<&mut FormControlState>(target)
                {
                    fcs.composition_text = if capped_text.is_empty() {
                        None
                    } else {
                        Some(capped_text.clone())
                    };
                }

                // Dispatch compositionstart when entering composition (M-5).
                // Per UI Events §5.7.2: compositionstart is cancelable.
                // The data property contains the currently selected text (S7).
                if !was_composing && !capped_text.is_empty() {
                    let selected_text = state
                        .pipeline
                        .dom
                        .world()
                        .get::<&FormControlState>(target)
                        .ok()
                        .filter(|fcs| fcs.selection_start() != fcs.selection_end())
                        .map(|fcs| {
                            let (s, e) = fcs.safe_selection_range();
                            fcs.value()[s..e].to_string()
                        })
                        .unwrap_or_default();
                    let mut start_event = DispatchEvent::new_composed("compositionstart", target);
                    start_event.cancelable = true;
                    start_event.payload = EventPayload::Composition(CompositionEventInit {
                        data: selected_text,
                    });
                    state.pipeline.dispatch_during_turn(&mut start_event);
                }

                // Dispatch compositionupdate event.
                let mut event = DispatchEvent::new_composed("compositionupdate", target);
                event.cancelable = false;
                event.payload =
                    EventPayload::Composition(CompositionEventInit { data: capped_text });
                state.pipeline.dispatch_during_turn(&mut event);

                // Re-render to show preedit text visually (P12).
                state.page_changed();
                state.send_picture();
            }
        }
        ImeKind::Commit(text) => {
            if !is_editable_text(state, target) {
                return;
            }

            {
                // Clear composition and insert the committed text, through the
                // user-edit funnel (`input` iff the value changed).
                // If there is an active selection, delete it first (F-09).
                let edit = elidex_form::apply_user_edit(&mut state.pipeline.dom, target, |fcs| {
                    fcs.composition_text = None;
                    if fcs.selection_start() != fcs.selection_end() {
                        elidex_form::delete_selection(fcs);
                    }
                    // Enforce maxlength on committed text (P13).
                    let insert_text = if let Some(max) = fcs.maxlength {
                        let available = max.saturating_sub(fcs.char_count());
                        if available == 0 {
                            String::new()
                        } else {
                            text.chars().take(available).collect()
                        }
                    } else {
                        text.clone()
                    };
                    if !insert_text.is_empty() {
                        fcs.insert_at_cursor(&insert_text);
                    }
                });

                // Records current behaviour, not a spec contract: UI Events §3.6.6
                // orders `input` before `compositionend`, and Input Events L2 has
                // `insertCompositionText` and no `insertFromComposition`.
                // → `#11-ime-commit-event-order-and-input-type`
                // Dispatch compositionend event.
                let mut end_event = DispatchEvent::new_composed("compositionend", target);
                end_event.cancelable = false;
                end_event.payload =
                    EventPayload::Composition(CompositionEventInit { data: text.clone() });
                state.pipeline.dispatch_during_turn(&mut end_event);

                // Dispatch input event — only for a value change (a full
                // `maxlength` with no selection inserts nothing).
                if edit.is_some_and(|e| e.changed) {
                    dispatch_input_event_typed(state, target, "insertFromComposition", Some(&text));
                }
            }

            state.reset_caret_blink();
            state.page_changed();
            state.send_picture();
        }
        ImeKind::Enabled | ImeKind::Disabled => {
            // No-op for now.
        }
    }
}
