use super::*;
use crate::{FormControlKind, SelectionDirection};

fn text_state(value: &str, cursor: usize) -> FormControlState {
    FormControlState {
        kind: FormControlKind::TextInput,
        value: value.to_string().into(),
        cursor_pos: cursor,
        ..FormControlState::default()
    }
}

fn textarea_state(value: &str, cursor: usize) -> FormControlState {
    FormControlState {
        kind: FormControlKind::TextArea,
        value: value.to_string().into(),
        cursor_pos: cursor,
        rows: 2,
        cols: 20,
        ..FormControlState::default()
    }
}

#[test]
fn insert_character() {
    let mut s = text_state("ab", 1);
    assert_eq!(
        form_control_key_input_action(&mut s, "x", "KeyX"),
        KeyAction::Consumed
    );
    assert_eq!(s.value, "axb");
    assert_eq!(s.cursor_pos, 2);
}

#[test]
fn insert_at_end() {
    let mut s = text_state("ab", 2);
    assert_eq!(
        form_control_key_input_action(&mut s, "c", "KeyC"),
        KeyAction::Consumed
    );
    assert_eq!(s.value, "abc");
    assert_eq!(s.cursor_pos, 3);
}

#[test]
fn backspace_middle() {
    let mut s = text_state("abc", 2);
    assert_eq!(
        form_control_key_input_action(&mut s, "Backspace", "Backspace"),
        KeyAction::Consumed
    );
    assert_eq!(s.value, "ac");
    assert_eq!(s.cursor_pos, 1);
}

#[test]
fn backspace_at_start() {
    let mut s = text_state("abc", 0);
    assert_eq!(
        form_control_key_input_action(&mut s, "Backspace", "Backspace"),
        KeyAction::None
    );
    assert_eq!(s.value, "abc");
}

#[test]
fn delete_middle() {
    let mut s = text_state("abc", 1);
    assert_eq!(
        form_control_key_input_action(&mut s, "Delete", "Delete"),
        KeyAction::Consumed
    );
    assert_eq!(s.value, "ac");
    assert_eq!(s.cursor_pos, 1);
}

#[test]
fn delete_at_end() {
    let mut s = text_state("abc", 3);
    assert_eq!(
        form_control_key_input_action(&mut s, "Delete", "Delete"),
        KeyAction::None
    );
}

#[test]
fn arrow_left_right() {
    let mut s = text_state("abc", 2);
    assert_eq!(
        form_control_key_input_action(&mut s, "ArrowLeft", "ArrowLeft"),
        KeyAction::Consumed
    );
    assert_eq!(s.cursor_pos, 1);
    assert_eq!(
        form_control_key_input_action(&mut s, "ArrowRight", "ArrowRight"),
        KeyAction::Consumed
    );
    assert_eq!(s.cursor_pos, 2);
}

#[test]
fn home_end() {
    let mut s = text_state("abc", 1);
    assert_eq!(
        form_control_key_input_action(&mut s, "Home", "Home"),
        KeyAction::Consumed
    );
    assert_eq!(s.cursor_pos, 0);
    assert_eq!(
        form_control_key_input_action(&mut s, "End", "End"),
        KeyAction::Consumed
    );
    assert_eq!(s.cursor_pos, 3);
}

#[test]
fn enter_in_textarea() {
    let mut s = textarea_state("ab", 1);
    assert_eq!(
        form_control_key_input_action(&mut s, "Enter", "Enter"),
        KeyAction::Consumed
    );
    assert_eq!(s.value, "a\nb");
    assert_eq!(s.cursor_pos, 2);
}

#[test]
fn enter_in_text_input_returns_submit() {
    let mut s = text_state("ab", 1);
    // Enter on text input triggers implicit form submission.
    assert_eq!(
        form_control_key_input_action(&mut s, "Enter", "Enter"),
        KeyAction::Submit
    );
}

#[test]
fn multibyte_character() {
    let mut s = text_state("", 0);
    assert_eq!(
        form_control_key_input_action(&mut s, "あ", ""),
        KeyAction::Consumed
    );
    assert_eq!(s.value, "あ");
    assert_eq!(s.cursor_pos, 3); // UTF-8 3 bytes
}

#[test]
fn backspace_multibyte() {
    let mut s = text_state("あい", 3);
    assert_eq!(
        form_control_key_input_action(&mut s, "Backspace", "Backspace"),
        KeyAction::Consumed
    );
    assert_eq!(s.value, "い");
    assert_eq!(s.cursor_pos, 0);
}

#[test]
fn cursor_pos_clamped_to_value_len() {
    // cursor_pos beyond value length should be clamped, not panic.
    let mut s = text_state("abc", 100);
    assert_eq!(
        form_control_key_input_action(&mut s, "x", "KeyX"),
        KeyAction::Consumed
    );
    assert_eq!(s.value, "abcx");
    assert_eq!(s.cursor_pos, 4);
}

#[test]
fn cursor_pos_clamped_to_char_boundary() {
    // cursor_pos in the middle of a multibyte char should be corrected.
    let mut s = text_state("あい", 1); // byte 1 is not a char boundary
    assert_eq!(
        form_control_key_input_action(&mut s, "x", "KeyX"),
        KeyAction::Consumed
    );
    // Should have been clamped to byte 0 (prev char boundary)
    assert_eq!(s.value, "xあい");
    assert_eq!(s.cursor_pos, 1);
}

#[test]
fn readonly_rejects_editing() {
    let mut s = FormControlState {
        value: "abc".into(),
        cursor_pos: 1,
        readonly: true,
        ..FormControlState::default()
    };
    // Typing should be rejected.
    assert_eq!(
        form_control_key_input_action(&mut s, "x", "KeyX"),
        KeyAction::None
    );
    assert_eq!(s.value, "abc");
    // Backspace/Delete should be rejected.
    assert_eq!(
        form_control_key_input_action(&mut s, "Backspace", "Backspace"),
        KeyAction::None
    );
    assert_eq!(s.value, "abc");
    assert_eq!(
        form_control_key_input_action(&mut s, "Delete", "Delete"),
        KeyAction::None
    );
    assert_eq!(s.value, "abc");
    // Navigation should still work.
    assert_eq!(
        form_control_key_input_action(&mut s, "ArrowRight", "ArrowRight"),
        KeyAction::Consumed
    );
    assert_eq!(s.cursor_pos, 2);
    assert_eq!(
        form_control_key_input_action(&mut s, "Home", "Home"),
        KeyAction::Consumed
    );
    assert_eq!(s.cursor_pos, 0);
    assert_eq!(
        form_control_key_input_action(&mut s, "End", "End"),
        KeyAction::Consumed
    );
    assert_eq!(s.cursor_pos, 3);
}

#[test]
fn checkbox_ignores_keys() {
    let mut s = FormControlState {
        kind: FormControlKind::Checkbox,
        ..FormControlState::default()
    };
    assert_eq!(
        form_control_key_input_action(&mut s, "a", "KeyA"),
        KeyAction::None
    );
}

#[test]
fn newline_rejected_in_text_input() {
    // HTML spec: single-line inputs reject \n and \r.
    let mut s = text_state("ab", 2);
    // \n is a control character that should be rejected anyway,
    // but we explicitly guard against it.
    assert_eq!(
        form_control_key_input_action(&mut s, "\n", "Enter"),
        KeyAction::None
    );
    assert_eq!(s.value, "ab");
}

/// HTML §4.10.19.3: a character outside the BMP has the length 2.
#[test]
fn a_typed_character_needs_room_for_its_code_units() {
    for (maxlength, action, value) in [(2, KeyAction::None, "a"), (3, KeyAction::Consumed, "a😀")]
    {
        let mut state = text_state("a", 1);
        state.maxlength = Some(maxlength);
        assert_eq!(form_control_key_input_action(&mut state, "😀", ""), action);
        assert_eq!(state.value, value);
        let none = form_control_key_input_action(&mut state, "b", "");
        assert_eq!(none == KeyAction::None, maxlength == 3);
    }
}

/// A typed character that has no room leaves the value and the selection.
#[test]
fn a_typed_character_over_a_selection_needs_room_too() {
    for (kind, value, key, action, expected) in [
        (FormControlKind::TextInput, "a", "😀", KeyAction::None, "a"),
        (
            FormControlKind::TextInput,
            "a",
            "b",
            KeyAction::Consumed,
            "b",
        ),
        // HTML §4.10.5.1.12: `maxlength` does not apply to a number.
        (
            FormControlKind::Number,
            "1234",
            "7",
            KeyAction::Consumed,
            "7234",
        ),
        (
            FormControlKind::Number,
            "1234",
            "a",
            KeyAction::None,
            "1234",
        ),
    ] {
        let mut state = text_state(value, 0);
        state.kind = kind;
        state.maxlength = Some(1);
        state.set_selection_range(0, 1, SelectionDirection::None);
        let case = format!("{kind:?} {key}");
        assert_eq!(
            form_control_key_input_action(&mut state, key, ""),
            action,
            "{case}"
        );
        assert_eq!(state.value, expected, "{case}");
        let end = usize::from(action == KeyAction::None);
        assert_eq!(state.safe_selection_range().0 + end, 1, "{case}");
    }
}

#[test]
fn maxlength_blocks_insertion() {
    let mut s = FormControlState {
        kind: FormControlKind::TextInput,
        value: "abcd".into(),
        cursor_pos: 4,
        maxlength: Some(4),
        ..FormControlState::default()
    };
    assert_eq!(
        form_control_key_input_action(&mut s, "x", "KeyX"),
        KeyAction::None
    );
    assert_eq!(s.value, "abcd");
}

#[test]
fn number_rejects_letters() {
    let mut s = FormControlState {
        kind: FormControlKind::Number,
        value: "12".into(),
        cursor_pos: 2,
        ..FormControlState::default()
    };
    assert_eq!(
        form_control_key_input_action(&mut s, "a", "KeyA"),
        KeyAction::None
    );
    assert_eq!(s.value, "12");
    // Digits should be accepted.
    assert_eq!(
        form_control_key_input_action(&mut s, "3", "Digit3"),
        KeyAction::Consumed
    );
    assert_eq!(s.value, "123");
    // Dot/minus/e should be accepted.
    assert_eq!(
        form_control_key_input_action(&mut s, ".", "Period"),
        KeyAction::Consumed
    );
    assert_eq!(s.value, "123.");
}

#[test]
fn supports_selection_types() {
    assert!(FormControlKind::TextInput.supports_selection());
    assert!(FormControlKind::Password.supports_selection());
    assert!(FormControlKind::TextArea.supports_selection());
    assert!(!FormControlKind::Checkbox.supports_selection());
    assert!(!FormControlKind::Select.supports_selection());
}

// -------------------------------------------------------------------
// sanitize_for_type_change: HTML §4.10.5 value sanitization (number etc.)
// -------------------------------------------------------------------

#[test]
fn sanitize_keeps_checkedness_and_indeterminateness() {
    for (from, to) in [
        (FormControlKind::Checkbox, FormControlKind::TextInput),
        (FormControlKind::Radio, FormControlKind::TextInput),
        (FormControlKind::Checkbox, FormControlKind::Radio),
        (FormControlKind::TextInput, FormControlKind::Checkbox),
    ] {
        let mut s = FormControlState {
            kind: to,
            checked: true,
            indeterminate: true,
            ..FormControlState::default()
        };
        sanitize_for_type_change(&mut s, from);
        assert!(s.checked && s.indeterminate, "{from:?} to {to:?}");
    }
}

#[test]
fn sanitize_clears_value_when_entering_number_with_non_numeric() {
    let mut s = FormControlState {
        kind: FormControlKind::Number,
        ..FormControlState::default()
    };
    s.set_value("abc".to_string());
    sanitize_for_type_change(&mut s, FormControlKind::TextInput);
    assert_eq!(s.value(), "");
}

#[test]
fn sanitize_keeps_value_when_entering_number_with_numeric() {
    let mut s = FormControlState {
        kind: FormControlKind::Number,
        ..FormControlState::default()
    };
    s.set_value("3.14".to_string());
    sanitize_for_type_change(&mut s, FormControlKind::TextInput);
    assert_eq!(s.value(), "3.14");
}

#[test]
fn sanitize_no_op_when_kind_unchanged() {
    // Direct field set bypasses `set_value`'s value sanitization so the
    // raw invalid value is present going in — this lets the assertion
    // prove the same-kind early-return guard skips sanitization entirely
    // (otherwise the Number-state sanitize would clear it to `""`).
    let mut s = FormControlState {
        kind: FormControlKind::Number,
        value: "not-a-number".into(),
        ..FormControlState::default()
    };
    sanitize_for_type_change(&mut s, FormControlKind::Number);
    // Same-kind transition: no sanitize runs (the early-return guard
    // fires before `sanitize_value`).
    assert_eq!(s.value(), "not-a-number");
}

// -----------------------------------------------------------------
// resolve_input_list — HTML §4.10.5.3.9, The list attribute
// -----------------------------------------------------------------

fn input_with_list(dom: &mut EcsDom, list_value: &str) -> Entity {
    let mut attrs = Attributes::default();
    attrs.set("list", list_value);
    dom.create_element_ownerless_fixture("input", attrs)
}

fn datalist_with_id(dom: &mut EcsDom, id_value: &str) -> Entity {
    let mut attrs = Attributes::default();
    attrs.set("id", id_value);
    dom.create_element_ownerless_fixture("datalist", attrs)
}

#[test]
fn resolve_input_list_returns_none_when_no_attribute() {
    let mut dom = EcsDom::new();
    let input = dom.create_element_ownerless_fixture("input", Attributes::default());
    assert_eq!(resolve_input_list(&dom, input), None);
}

#[test]
fn resolve_input_list_returns_none_when_attribute_empty() {
    let mut dom = EcsDom::new();
    let input = input_with_list(&mut dom, "");
    assert_eq!(resolve_input_list(&dom, input), None);
}

#[test]
fn resolve_input_list_returns_none_when_id_does_not_exist() {
    let mut dom = EcsDom::new();
    let container = dom.create_element_ownerless_fixture("div", Attributes::default());
    let input = input_with_list(&mut dom, "missing");
    let _ = dom.append_child(container, input);
    let other = datalist_with_id(&mut dom, "other");
    let _ = dom.append_child(container, other);
    assert_eq!(resolve_input_list(&dom, input), None);
}

#[test]
fn resolve_input_list_returns_none_when_target_is_not_datalist() {
    // `<div id="opts">` matches the IDREF but is not a `<datalist>`.
    // Spec wording "of type HTMLDataListElement" rejects non-datalist.
    let mut dom = EcsDom::new();
    let container = dom.create_element_ownerless_fixture("div", Attributes::default());
    let input = input_with_list(&mut dom, "opts");
    let _ = dom.append_child(container, input);
    let mut div_attrs = Attributes::default();
    div_attrs.set("id", "opts");
    let div = dom.create_element_ownerless_fixture("div", div_attrs);
    let _ = dom.append_child(container, div);
    assert_eq!(resolve_input_list(&dom, input), None);
}

#[test]
fn resolve_input_list_rejects_foreign_namespace_datalist() {
    // A foreign-namespace (SVG) `<datalist>` matching the IDREF is NOT an
    // `HTMLDataListElement` (HTML §4.10.8), so the `list` attribute does
    // not resolve to it — exercises the `is_html_namespace` guard.
    let mut dom = EcsDom::new();
    let container = dom.create_element_ownerless_fixture("div", Attributes::default());
    let input = input_with_list(&mut dom, "opts");
    let _ = dom.append_child(container, input);
    let mut attrs = Attributes::default();
    attrs.set("id", "opts");
    let svg_datalist = dom.create_element_ns(
        "datalist",
        elidex_ecs::Namespace::Svg,
        attrs,
        elidex_ecs::NewNodeOwner::ownerless_fixture(),
    );
    let _ = dom.append_child(container, svg_datalist);
    assert_eq!(resolve_input_list(&dom, input), None);
}

#[test]
fn resolve_input_list_returns_datalist_when_id_matches() {
    let mut dom = EcsDom::new();
    let container = dom.create_element_ownerless_fixture("div", Attributes::default());
    let input = input_with_list(&mut dom, "opts");
    let _ = dom.append_child(container, input);
    let datalist = datalist_with_id(&mut dom, "opts");
    let _ = dom.append_child(container, datalist);
    assert_eq!(resolve_input_list(&dom, input), Some(datalist));
}

#[test]
fn resolve_input_list_picks_tree_order_first_when_duplicate_id() {
    // Both matches are datalists. HTML §4.10.5.3.9 uses the first in tree order.
    let mut dom = EcsDom::new();
    let container = dom.create_element_ownerless_fixture("div", Attributes::default());
    let input = input_with_list(&mut dom, "opts");
    let _ = dom.append_child(container, input);
    let earlier = datalist_with_id(&mut dom, "opts");
    let _ = dom.append_child(container, earlier);
    let later = datalist_with_id(&mut dom, "opts");
    let _ = dom.append_child(container, later);
    assert_eq!(resolve_input_list(&dom, input), Some(earlier));
}

#[test]
fn resolve_input_list_id_match_is_case_sensitive() {
    // HTML §6.13.2: id attribute is case-sensitive.
    let mut dom = EcsDom::new();
    let container = dom.create_element_ownerless_fixture("div", Attributes::default());
    let input = input_with_list(&mut dom, "FOO");
    let _ = dom.append_child(container, input);
    let datalist = datalist_with_id(&mut dom, "foo");
    let _ = dom.append_child(container, datalist);
    assert_eq!(resolve_input_list(&dom, input), None);
}

#[test]
fn resolve_input_list_skips_non_datalist_match_then_finds_datalist() {
    // HTML §4.10.5.3.9 yields no suggestions source because the div matches first.
    // This test records the later datalist returned by the engine (#11-input-list-first-id-match).
    let mut dom = EcsDom::new();
    let mut div_attrs = Attributes::default();
    div_attrs.set("id", "opts");
    let div_root = dom.create_element_ownerless_fixture("div", div_attrs);
    let input = input_with_list(&mut dom, "opts");
    let _ = dom.append_child(div_root, input);
    let datalist = datalist_with_id(&mut dom, "opts");
    let _ = dom.append_child(div_root, datalist);
    assert_eq!(resolve_input_list(&dom, input), Some(datalist));
}

#[test]
fn resolve_input_list_returns_none_when_input_detached() {
    // Detached input → `find_tree_root` returns the input itself;
    // descendant walk is empty.  Tree-scope contract: no datalist
    // outside the input's tree is ever matched.
    let mut dom = EcsDom::new();
    let input = input_with_list(&mut dom, "opts");
    // Datalist exists in the world but in a different tree.
    let other_root = dom.create_element_ownerless_fixture("div", Attributes::default());
    let datalist = datalist_with_id(&mut dom, "opts");
    let _ = dom.append_child(other_root, datalist);
    assert_eq!(resolve_input_list(&dom, input), None);
}

#[test]
fn resolve_input_list_returns_none_when_input_self_references() {
    // `<input id="x" list="x">` detached.  `find_tree_root` returns
    // the input itself; the explicit root check is gated by the
    // tag-first filter in `matches_datalist_with_id`, so the input
    // (not a `<datalist>`) is rejected.
    let mut dom = EcsDom::new();
    let mut attrs = Attributes::default();
    attrs.set("id", "x");
    attrs.set("list", "x");
    let input = dom.create_element_ownerless_fixture("input", attrs);
    assert_eq!(resolve_input_list(&dom, input), None);
}

#[test]
fn resolve_input_list_does_not_trim_whitespace() {
    // HTML §4.10.5.3.9 matches an ID *equal to* the list value, i.e.
    // an exact compare (e.g. `list=" foo "` does NOT match
    // `id="foo"`).
    let mut dom = EcsDom::new();
    let container = dom.create_element_ownerless_fixture("div", Attributes::default());
    let input = input_with_list(&mut dom, " foo ");
    let _ = dom.append_child(container, input);
    let datalist = datalist_with_id(&mut dom, "foo");
    let _ = dom.append_child(container, datalist);
    assert_eq!(resolve_input_list(&dom, input), None);
}

#[test]
fn resolve_input_list_skips_datalist_with_empty_id_then_matches_next() {
    // An earlier `<datalist id="">` does not match `list="opts"`
    // (empty id ≠ "opts"); the walk continues and finds the next
    // datalist with the matching id.
    let mut dom = EcsDom::new();
    let container = dom.create_element_ownerless_fixture("div", Attributes::default());
    let input = input_with_list(&mut dom, "opts");
    let _ = dom.append_child(container, input);
    let empty_id = datalist_with_id(&mut dom, "");
    let _ = dom.append_child(container, empty_id);
    let target = datalist_with_id(&mut dom, "opts");
    let _ = dom.append_child(container, target);
    assert_eq!(resolve_input_list(&dom, input), Some(target));
}

/// Helper: build an `<input type=T list="opts">` (attr path — no
/// `FormControlState` attached) and a matching `<datalist id="opts">`
/// in a shared tree; return `(input, datalist)`.
fn input_with_type_and_list_plus_datalist(dom: &mut EcsDom, input_type: &str) -> (Entity, Entity) {
    let container = dom.create_element_ownerless_fixture("div", Attributes::default());
    let mut input_attrs = Attributes::default();
    input_attrs.set("type", input_type);
    input_attrs.set("list", "opts");
    let input = dom.create_element_ownerless_fixture("input", input_attrs);
    let _ = dom.append_child(container, input);
    let datalist = datalist_with_id(dom, "opts");
    let _ = dom.append_child(container, datalist);
    (input, datalist)
}

#[test]
fn resolve_input_list_returns_none_for_hidden_type() {
    // HTML §4.10.5 applicability table: `list` does not apply to the Hidden state.
    let mut dom = EcsDom::new();
    let (input, _datalist) = input_with_type_and_list_plus_datalist(&mut dom, "hidden");
    assert_eq!(resolve_input_list(&dom, input), None);
}

#[test]
fn resolve_input_list_returns_none_for_checkbox_type() {
    let mut dom = EcsDom::new();
    let (input, _datalist) = input_with_type_and_list_plus_datalist(&mut dom, "checkbox");
    assert_eq!(resolve_input_list(&dom, input), None);
}

#[test]
fn resolve_input_list_returns_none_for_radio_type() {
    let mut dom = EcsDom::new();
    let (input, _datalist) = input_with_type_and_list_plus_datalist(&mut dom, "radio");
    assert_eq!(resolve_input_list(&dom, input), None);
}

#[test]
fn resolve_input_list_returns_none_for_file_type() {
    let mut dom = EcsDom::new();
    let (input, _datalist) = input_with_type_and_list_plus_datalist(&mut dom, "file");
    assert_eq!(resolve_input_list(&dom, input), None);
}

#[test]
fn resolve_input_list_returns_none_for_password_type() {
    let mut dom = EcsDom::new();
    let (input, _datalist) = input_with_type_and_list_plus_datalist(&mut dom, "password");
    assert_eq!(resolve_input_list(&dom, input), None);
}

#[test]
fn resolve_input_list_returns_none_for_button_types() {
    // HTML §4.10.5 excludes list in each of the Submit Button, Reset Button,
    // Button and Image Button states.
    for ty in ["submit", "reset", "button", "image"] {
        let mut dom = EcsDom::new();
        let (input, _datalist) = input_with_type_and_list_plus_datalist(&mut dom, ty);
        assert_eq!(
            resolve_input_list(&dom, input),
            None,
            "list should not apply to <input type={ty}>"
        );
    }
}

#[test]
fn resolve_input_list_applies_to_search_url_email_tel() {
    // Allow-list spot check: types that are NOT TextInput-fallback
    // but DO carry their own variants resolve correctly.
    for ty in [
        "search", "url", "email", "tel", "number", "date", "color", "range",
    ] {
        let mut dom = EcsDom::new();
        let (input, datalist) = input_with_type_and_list_plus_datalist(&mut dom, ty);
        assert_eq!(
            resolve_input_list(&dom, input),
            Some(datalist),
            "list should apply to <input type={ty}>"
        );
    }
}

#[test]
fn resolve_input_list_ignores_stale_form_control_state_when_attr_excludes() {
    // Stale-state guard: the IDL accessor must reflect the current
    // `type` content attribute (HTML §4.10.5, applicability table) — a cached
    // `FormControlState.kind` that disagrees with the current
    // attribute must not override.  This locks against the
    // Copilot R2 regression where preferring `state.kind` over
    // the attribute let a fresh `setAttribute('type', 'hidden')`
    // mutation incorrectly resolve a datalist.
    let mut dom = EcsDom::new();
    let container = dom.create_element_ownerless_fixture("div", Attributes::default());
    let mut input_attrs = Attributes::default();
    input_attrs.set("type", "hidden");
    input_attrs.set("list", "opts");
    let input = dom.create_element_ownerless_fixture("input", input_attrs.clone());
    // Attach a state whose `kind` DISAGREES with the attribute
    // (TextInput would be the createElement default before any
    // type-change sync) to prove the attribute wins.
    let stale_attrs = Attributes::default();
    let stale_state = FormControlState::from_element("input", &stale_attrs).unwrap();
    assert_eq!(stale_state.kind, FormControlKind::TextInput);
    let _ = dom.world_mut().insert_one(input, stale_state);
    let _ = dom.append_child(container, input);
    let datalist = datalist_with_id(&mut dom, "opts");
    let _ = dom.append_child(container, datalist);
    assert_eq!(resolve_input_list(&dom, input), None);
}

#[test]
fn resolve_input_list_returns_none_for_image_type() {
    // R2 regression: the HTML §4.10.5 applicability table excludes Image Button even
    // though `from_type_str` maps `image` to TextInput
    // (#11-input-type-keyword-state-mapping). The raw keyword check excludes it.
    let mut dom = EcsDom::new();
    let (input, _datalist) = input_with_type_and_list_plus_datalist(&mut dom, "image");
    assert_eq!(resolve_input_list(&dom, input), None);
}

#[test]
fn resolve_input_list_type_match_is_case_insensitive_via_attr() {
    // HTML §3.2.6.5: enumerated attributes are ASCII case-insensitive.
    // `<input type="HIDDEN" list="opts">` should still be excluded.
    let mut dom = EcsDom::new();
    let (input, _datalist) = input_with_type_and_list_plus_datalist(&mut dom, "HIDDEN");
    assert_eq!(resolve_input_list(&dom, input), None);
}

#[test]
fn readonly_selection_rejects_deletion_and_replacement() {
    for mut state in [text_state("abcd", 3), textarea_state("abcd", 3)] {
        state.readonly = true;
        state.selection_start = 1;
        state.selection_end = 3;
        for key in ["Backspace", "Delete", "あ", "Enter"] {
            assert_eq!(
                form_control_key_input_action(&mut state, key, ""),
                KeyAction::None,
                "{key}"
            );
            assert_eq!(state.value, "abcd");
            assert_eq!((state.selection_start, state.selection_end), (1, 3));
            assert_eq!(state.cursor_pos, 3);
        }
    }
}

#[test]
fn navigation_keys_leave_a_selection_at_its_edges() {
    for (key, expected) in [("ArrowLeft", 1), ("ArrowRight", 3), ("Home", 0), ("End", 4)] {
        for direction in [SelectionDirection::Backward, SelectionDirection::Forward] {
            let mut s = text_state("abcd", 0);
            s.set_selection_range(1, 3, direction);
            assert_eq!(
                form_control_key_input_action(&mut s, key, key),
                KeyAction::Consumed,
                "{key}"
            );
            assert_eq!(s.cursor_pos, expected, "{key}");
            assert_eq!(
                (s.selection_start, s.selection_end),
                (expected, expected),
                "{key}"
            );
        }
    }
    // The selection is dropped even where the cursor cannot move.
    for (key, cursor) in [("Home", 0), ("End", 2)] {
        let mut s = text_state("ab", cursor);
        (s.selection_start, s.selection_end) = (0, 2);
        assert_eq!(
            form_control_key_input_action(&mut s, key, key),
            KeyAction::Consumed
        );
        assert_eq!((s.selection_start, s.selection_end), (cursor, cursor));
    }
}

#[test]
fn edits_leave_an_empty_selection_at_the_cursor() {
    for (key, selection, value, cursor) in [
        ("x", (2, 2), "abxcd", 3),
        ("Backspace", (2, 2), "acd", 1),
        ("Delete", (2, 2), "abd", 2),
        ("x", (1, 3), "axd", 2),
        ("Backspace", (1, 3), "ad", 1),
        ("Delete", (1, 3), "ad", 1),
    ] {
        let mut s = text_state("abcd", selection.1);
        (s.selection_start, s.selection_end) = selection;
        assert_eq!(
            form_control_key_input_action(&mut s, key, key),
            KeyAction::Consumed
        );
        assert_eq!(s.value, value, "{key}");
        assert_eq!(s.cursor_pos, cursor, "{key}");
        assert_eq!(
            (s.selection_start, s.selection_end),
            (cursor, cursor),
            "{key}"
        );
    }
}

#[test]
fn enter_in_a_textarea_replaces_the_selection() {
    use SelectionDirection::{Backward, Forward};
    for (selection, maxlength, expected, value, cursor) in [
        ((0, 1, Forward), None, KeyAction::Consumed, "\nbé", 1),
        ((0, 1, Backward), None, KeyAction::Consumed, "\nbé", 1),
        ((1, 4, Forward), None, KeyAction::Consumed, "a\n", 2),
        // Only the text outside the selection counts, in characters.
        ((1, 4, Forward), Some(3), KeyAction::Consumed, "a\n", 2),
        ((1, 4, Forward), Some(1), KeyAction::None, "abé", 4),
        ((4, 4, Forward), Some(4), KeyAction::Consumed, "abé\n", 5),
        ((4, 4, Forward), Some(3), KeyAction::None, "abé", 4),
    ] {
        let mut s = textarea_state("abé", 0);
        s.set_selection_range(selection.0, selection.1, selection.2);
        s.maxlength = maxlength;
        let case = format!("{selection:?} {maxlength:?}");
        let action = form_control_key_input_action(&mut s, "Enter", "Enter");
        assert_eq!(action, expected, "{case}");
        assert_eq!(s.value, value, "{case}");
        assert_eq!(s.cursor_pos, cursor, "{case}");
    }
}
