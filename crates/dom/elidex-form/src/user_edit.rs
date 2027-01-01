//! The user-edit funnel (WHATWG HTML §4.10.5.5 Common event behaviors,
//! §4.10.11 The textarea element): the one place that decides when the user
//! causes the element's value to change.
//!
//! §4.10.5.5: "any time the user causes the element's value to change … fire an
//! event named `input`", for a `<textarea>` its raw value (§4.10.11). And §6.6.4 focus
//! update steps step 2.1 (`<input>` / `<textarea>` qualifier: see `focus_snapshot`) fires
//! `change` on blur only for a value "the user has changed", which is the API value. Both
//! are decided here, by the value before the edit and the value after it. They differ only
//! for an edit that changes nothing but the form of the newlines of a `<textarea>`.

use elidex_ecs::{EcsDom, Entity};

use crate::focus_snapshot::note_user_value_change;
use crate::FormControlState;

/// The outcome of [`apply_user_edit`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UserEdit<R> {
    /// What the edit closure returned.
    pub result: R,
    /// Whether the edit changed the control's raw value. The caller fires `input`
    /// iff this is `true`.
    pub changed: bool,
}

/// Run a **user** edit `edit` on `entity`'s [`FormControlState`] and report
/// whether it changed the raw value. If it did, the value counts as last changed by
/// a user edit ([`FormControlState::user_edited`]). If the API value changed, the
/// change-on-blur snapshot (if any) is marked as user-changed, before the caller builds its
/// `input` event, so a blur caused by an `input` listener sees the mark. Returns `None` when
/// `entity` has no `FormControlState`.
///
/// Every path by which the **user** writes a text control's value must call
/// this and fire `input` iff [`UserEdit::changed`] — today the shell's key
/// edits, cut, paste and IME commit. A future user edit path (drag-and-drop
/// insert, undo / redo, number spin buttons, IME commit on blur) must call it
/// too. Nothing enforces this at run time: a path that fires `input` directly
/// without calling it would never mark the snapshot. The only check is a
/// one-time landing check (plan DoD 2 / 3 greps,
/// `docs/plans/2026-11-change-on-blur-user-provenance.md` §9), not a ratchet;
/// the structural fix — dispatch consuming the `UserEdit` result — is
/// `#11-text-edit-primitives-report-change`.
/// Script and other non-user writers (the `value` / `defaultValue`
/// setters, attribute reconciliation, `setRangeText`, form reset) must **not**
/// call it: §4.10.5.5's events "are not fired in response to changes made to
/// the values of form controls by scripts". A user writing-direction change
/// fires `input` without a value change (§4.10.11); that `input` is not decided
/// here.
#[must_use]
pub fn apply_user_edit<R>(
    dom: &mut EcsDom,
    entity: Entity,
    edit: impl FnOnce(&mut FormControlState) -> R,
) -> Option<UserEdit<R>> {
    let (result, before, raw_changed, api_changed) = {
        let mut fcs = dom.world_mut().get::<&mut FormControlState>(entity).ok()?;
        // HTML §4.10.5 and §4.10.11 use the raw value for the dirty
        // flag, and for `input`. The API value used for `change` normalizes textarea
        // newlines.
        let (was_dirty, was_user_edited) = (fcs.dirty_value, fcs.user_edited);
        let before = fcs.api_value();
        // Reuse the event snapshot unless newline folding changed its contents.
        let raw_before = (fcs.value != before).then(|| fcs.value.clone());
        let result = edit(&mut fcs);
        let raw_changed = &fcs.value != raw_before.as_ref().unwrap_or(&before);
        fcs.dirty_value = was_dirty || raw_changed;
        fcs.user_edited = was_user_edited || raw_changed;
        let api_changed = raw_changed && fcs.api_value() != before;
        (result, before, raw_changed, api_changed)
    };
    if api_changed {
        note_user_value_change(dom, entity, before);
    }
    Some(UserEdit {
        result,
        changed: raw_changed,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{control, snap, Snap};
    use crate::{clipboard_cut, clipboard_paste, FormControlKind, SelectionDirection};
    use elidex_ecs::Attributes;

    fn focused_control(dom: &mut EcsDom, value: &str) -> Entity {
        let e = control(dom, FormControlKind::TextInput, value);
        crate::record_focus_snapshot(dom, e);
        e
    }

    fn marked(dom: &EcsDom, e: Entity) -> bool {
        matches!(snap(dom, e), Snap::Marked { .. })
    }

    /// C7 (e): an edit that leaves the value equal → unchanged, unmarked.
    #[test]
    fn c7e_value_preserving_edit_is_unchanged() {
        let mut dom = EcsDom::new();
        let e = focused_control(&mut dom, "ab");
        let edit = apply_user_edit(&mut dom, e, |f| {
            f.insert_at_cursor("x");
            f.delete_backward();
        })
        .unwrap();
        assert!(!edit.changed);
        assert!(!marked(&dom, e));
    }

    /// C7 (f): paste into a readonly control and into a full-`maxlength` control
    /// leaves the value → unchanged.
    #[test]
    fn c7f_refused_paste_is_unchanged() {
        let mut dom = EcsDom::new();
        for (attr, value) in [("readonly", ""), ("maxlength", "2")] {
            let e = crate::test_support::attached_element(
                &mut dom,
                "input",
                &[("value", "ab"), (attr, value)],
            );
            crate::record_focus_snapshot(&mut dom, e);
            let edit = apply_user_edit(&mut dom, e, |f| {
                assert!(!f.dirty_value, "{attr}");
                f.set_cursor(2);
                clipboard_paste(f, "q");
            })
            .unwrap();
            assert!(!edit.changed, "{attr}");
            assert!(!marked(&dom, e), "{attr}");
            let state = dom.world().get::<&FormControlState>(e).unwrap();
            assert!(!state.dirty_value, "{attr}");
            assert_eq!(state.value, "ab", "{attr}");
        }
    }

    /// C7 (g): a cut with a selection → changed, `result` = the cut text.
    #[test]
    fn c7g_cut_with_selection_is_changed() {
        let mut dom = EcsDom::new();
        let e = focused_control(&mut dom, "ab");
        dom.world_mut()
            .get::<&mut FormControlState>(e)
            .unwrap()
            .set_selection_range(0, 1, SelectionDirection::None);
        let edit = apply_user_edit(&mut dom, e, clipboard_cut).unwrap();
        assert!(edit.changed);
        assert_eq!(edit.result, "a");
        assert!(marked(&dom, e));
    }

    /// C7 (h): no `FormControlState` → `None`.
    #[test]
    fn c7h_no_form_control_state_is_none() {
        let mut dom = EcsDom::new();
        let e = dom.create_element_ownerless_fixture("div", Attributes::default());
        assert!(apply_user_edit(&mut dom, e, |_| ()).is_none());
    }

    #[test]
    fn navigation_and_same_text_preserve_the_previous_dirty_flag() {
        for kind in [FormControlKind::TextInput, FormControlKind::TextArea] {
            for readonly in [false, true] {
                for dirty in [false, true] {
                    let mut dom = EcsDom::new();
                    let e = control(&mut dom, kind, "abcd");
                    {
                        let mut state = dom.world_mut().get::<&mut FormControlState>(e).unwrap();
                        state.dirty_value = dirty;
                        state.user_edited = dirty;
                        state.readonly = readonly;
                        state.set_cursor(2);
                    }
                    for (key, cursor) in
                        [("ArrowLeft", 1), ("ArrowRight", 2), ("Home", 0), ("End", 4)]
                    {
                        let edit = apply_user_edit(&mut dom, e, |s| {
                            crate::form_control_key_input_action(s, key, "")
                        })
                        .unwrap();
                        assert_eq!(edit.result, crate::KeyAction::Consumed);
                        assert!(!edit.changed);
                        let state = dom.world().get::<&FormControlState>(e).unwrap();
                        assert_eq!(state.cursor_pos(), cursor);
                        assert_eq!((state.dirty_value, state.user_edited), (dirty, dirty));
                    }
                    let edit = apply_user_edit(&mut dom, e, |s| {
                        s.set_selection_range(1, 2, SelectionDirection::None);
                        crate::form_control_key_input_action(s, "b", "KeyB")
                    })
                    .unwrap();
                    assert!(!edit.changed);
                    let state = dom.world().get::<&FormControlState>(e).unwrap();
                    assert_eq!((state.dirty_value, state.user_edited), (dirty, dirty));
                    if readonly {
                        assert_eq!(edit.result, crate::KeyAction::None);
                        assert_eq!(state.safe_selection_range(), (1, 2));
                        assert_eq!(state.cursor_pos(), 2);
                    } else {
                        assert_eq!(edit.result, crate::KeyAction::Consumed);
                        assert_eq!(state.selection_start(), state.selection_end());
                        assert_eq!(state.cursor_pos(), 2);
                    }
                }
            }
        }
    }

    #[test]
    fn changed_edits_dirty_a_clean_control() {
        for key in [
            "Backspace",
            "Delete",
            "x",
            "paste",
            "insert",
            "backward",
            "forward",
            "delete selection",
        ] {
            let mut dom = EcsDom::new();
            let e = crate::test_support::attached_element(&mut dom, "input", &[("value", "abcd")]);
            let edit = apply_user_edit(&mut dom, e, |s| {
                assert!(!s.dirty_value);
                s.set_selection_range(1, 3, SelectionDirection::Backward);
                match key {
                    "paste" => clipboard_paste(s, "x"),
                    "insert" => s.insert_at_cursor("x"),
                    "backward" => assert!(s.delete_backward()),
                    "forward" => assert!(s.delete_forward()),
                    "delete selection" => assert_eq!(crate::delete_selection(s), "bc"),
                    _ => assert_eq!(
                        crate::form_control_key_input_action(s, key, ""),
                        crate::KeyAction::Consumed
                    ),
                }
            })
            .unwrap();
            assert!(edit.changed, "{key}");
            let state = dom.world().get::<&FormControlState>(e).unwrap();
            assert!(state.dirty_value && state.user_edited, "{key}");
            let expected = match key {
                "insert" => "axbcd",
                "backward" => "bcd",
                "forward" => "acd",
                "x" | "paste" => "axd",
                _ => "ad",
            };
            assert_eq!(state.value, expected, "{key}");
        }
    }

    #[test]
    fn a_raw_newline_change_fires_input_and_does_not_mark_the_snapshot() {
        let mut dom = EcsDom::new();
        let e = crate::test_support::attached_element(&mut dom, "textarea", &[]);
        dom.world_mut()
            .get::<&mut FormControlState>(e)
            .unwrap()
            .value = "a\r\nb".into();
        crate::record_focus_snapshot(&mut dom, e);
        let edit = apply_user_edit(&mut dom, e, |s| s.value = "a\nb".into()).unwrap();
        assert!(edit.changed);
        assert!(!marked(&dom, e));
        assert!(dom.world().get::<&FormControlState>(e).unwrap().dirty_value);
    }
}
