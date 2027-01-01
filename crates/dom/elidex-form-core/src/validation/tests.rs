use super::*;
use elidex_ecs::Attributes;

fn text_input(value: &str, required: bool) -> FormControlState {
    let mut attrs = Attributes::default();
    if required {
        attrs.set("required", "");
    }
    if !value.is_empty() {
        attrs.set("value", value);
    }
    FormControlState::from_element("input", &attrs).unwrap()
}

#[test]
fn valid_text_input() {
    let state = text_input("hello", false);
    let v = validate_detached(&state);
    assert!(v.is_valid());
}

#[test]
fn required_empty_is_invalid() {
    let state = text_input("", true);
    let v = validate_detached(&state);
    assert!(!v.is_valid());
    assert!(v.value_missing);
}

#[test]
fn required_with_value_is_valid() {
    let state = text_input("hello", true);
    let v = validate_detached(&state);
    assert!(v.is_valid());
}

#[test]
fn required_checkbox_unchecked() {
    let mut attrs = Attributes::default();
    attrs.set("type", "checkbox");
    attrs.set("required", "");
    let state = FormControlState::from_element("input", &attrs).unwrap();
    let v = validate_detached(&state);
    assert!(v.value_missing);
}

#[test]
fn required_checkbox_checked() {
    let mut attrs = Attributes::default();
    attrs.set("type", "checkbox");
    attrs.set("required", "");
    attrs.set("checked", "");
    let state = FormControlState::from_element("input", &attrs).unwrap();
    let v = validate_detached(&state);
    assert!(v.is_valid());
}

#[test]
fn button_always_valid() {
    let attrs = Attributes::default();
    let state = FormControlState::from_element("button", &attrs).unwrap();
    let v = validate_detached(&state);
    assert!(v.is_valid());
}

#[test]
fn password_required_empty() {
    let mut attrs = Attributes::default();
    attrs.set("type", "password");
    attrs.set("required", "");
    let state = FormControlState::from_element("input", &attrs).unwrap();
    let v = validate_detached(&state);
    assert!(v.value_missing);
}

#[test]
fn password_required_with_value() {
    let mut attrs = Attributes::default();
    attrs.set("type", "password");
    attrs.set("required", "");
    attrs.set("value", "secret");
    let state = FormControlState::from_element("input", &attrs).unwrap();
    let v = validate_detached(&state);
    assert!(v.is_valid());
}

#[test]
fn textarea_required_empty() {
    let mut attrs = Attributes::default();
    attrs.set("required", "");
    let state = FormControlState::from_element("textarea", &attrs).unwrap();
    let v = validate_detached(&state);
    assert!(v.value_missing);
}

#[test]
fn non_required_empty_is_valid() {
    let state = text_input("", false);
    let v = validate_detached(&state);
    assert!(v.is_valid());
}

#[test]
fn required_radio_unchecked() {
    let mut attrs = Attributes::default();
    attrs.set("type", "radio");
    attrs.set("required", "");
    let state = FormControlState::from_element("input", &attrs).unwrap();
    let v = validate_detached(&state);
    assert!(v.value_missing);
}

#[test]
fn required_select_empty() {
    let mut attrs = Attributes::default();
    attrs.set("required", "");
    let state = FormControlState::from_element("select", &attrs).unwrap();
    let v = validate_detached(&state);
    assert!(v.value_missing);
}

#[test]
fn required_date_family_empty_is_value_missing() {
    // Regression (Codex R1): date/month/week/time/datetime-local with
    // `required` and an empty value must report valueMissing
    // (HTML §4.10.5.3.4).  month/week/time previously fell back to the
    // TextInput required check; modelling them as distinct kinds must not
    // drop it.
    for ty in ["date", "datetime-local", "time", "week", "month"] {
        let mut attrs = Attributes::default();
        attrs.set("type", ty);
        attrs.set("required", "");
        let state = FormControlState::from_element("input", &attrs).unwrap();
        let v = validate_detached(&state);
        assert!(
            v.value_missing,
            "type={ty} empty+required should be value_missing"
        );
    }
}

#[test]
fn required_date_family_with_value_is_valid() {
    for (ty, val) in [
        ("date", "2025-01-15"),
        ("datetime-local", "2025-01-15T12:30"),
        ("time", "12:30"),
        ("week", "2025-W25"),
        ("month", "2025-06"),
    ] {
        let mut attrs = Attributes::default();
        attrs.set("type", ty);
        attrs.set("required", "");
        attrs.set("value", val);
        let state = FormControlState::from_element("input", &attrs).unwrap();
        let v = validate_detached(&state);
        assert!(
            !v.value_missing,
            "type={ty} value={val} should not be value_missing"
        );
    }
}

#[test]
fn validity_state_default_is_valid() {
    let v = ValidityState::default();
    assert!(v.is_valid());
}

#[test]
fn validity_state_too_short() {
    let v = ValidityState {
        too_short: true,
        ..Default::default()
    };
    assert!(!v.is_valid());
}

/// The value that a user edit left in an input with one length limit.
fn edited(attr: &str, limit: &str, value: &str) -> ValidityState {
    let mut attrs = Attributes::default();
    attrs.set(attr, limit);
    let mut state = FormControlState::from_element("input", &attrs).unwrap();
    state.set_value(value.to_string());
    state.user_edited = true;
    validate_detached(&state)
}

#[test]
fn a_length_limit_checks_the_value_of_a_user_edit() {
    assert!(edited("minlength", "5", "abc").too_short);
    assert!(!edited("minlength", "3", "abc").too_short);
    assert!(edited("maxlength", "3", "hello").too_long);
    assert!(!edited("maxlength", "5", "hello").too_long);
    // The length is in UTF-16 code units (HTML §4.10.19.3).
    assert!(edited("maxlength", "3", "a😀b").too_long);
    assert!(!edited("maxlength", "4", "a😀b").too_long);
    assert!(edited("minlength", "3", "😀").too_short);
    assert!(!edited("minlength", "2", "😀").too_short);
    // An empty value is not too short: `required` asks for one.
    assert!(!edited("minlength", "5", "").too_short);
}

#[test]
fn maxlength_ok() {
    let mut attrs = Attributes::default();
    attrs.set("maxlength", "10");
    attrs.set("value", "hello");
    let state = FormControlState::from_element("input", &attrs).unwrap();
    let v = validate_detached(&state);
    assert!(v.is_valid());
}

#[test]
fn pattern_mismatch() {
    let mut attrs = Attributes::default();
    attrs.set("pattern", "expected");
    attrs.set("value", "wrong");
    let state = FormControlState::from_element("input", &attrs).unwrap();
    let v = validate_detached(&state);
    assert!(v.pattern_mismatch);
}

#[test]
fn pattern_match() {
    let mut attrs = Attributes::default();
    attrs.set("pattern", "hello");
    attrs.set("value", "hello");
    let state = FormControlState::from_element("input", &attrs).unwrap();
    let v = validate_detached(&state);
    assert!(!v.pattern_mismatch);
}

#[test]
fn pattern_empty_skipped() {
    // Pattern is not checked on empty values.
    let mut attrs = Attributes::default();
    attrs.set("pattern", "expected");
    let state = FormControlState::from_element("input", &attrs).unwrap();
    let v = validate_detached(&state);
    assert!(!v.pattern_mismatch);
}

#[test]
fn pattern_regex_digits() {
    let mut attrs = Attributes::default();
    attrs.set("pattern", "[0-9]{3}");
    attrs.set("value", "123");
    let state = FormControlState::from_element("input", &attrs).unwrap();
    assert!(!validate_detached(&state).pattern_mismatch);

    let mut attrs = Attributes::default();
    attrs.set("pattern", "[0-9]{3}");
    attrs.set("value", "12");
    let state = FormControlState::from_element("input", &attrs).unwrap();
    assert!(validate_detached(&state).pattern_mismatch);
}

#[test]
fn pattern_regex_anchored() {
    // Pattern is implicitly anchored — partial matches should not pass.
    let mut attrs = Attributes::default();
    attrs.set("pattern", "[a-z]+");
    attrs.set("value", "abc123");
    let state = FormControlState::from_element("input", &attrs).unwrap();
    assert!(validate_detached(&state).pattern_mismatch);

    let mut attrs = Attributes::default();
    attrs.set("pattern", "[a-z]+");
    attrs.set("value", "abc");
    let state = FormControlState::from_element("input", &attrs).unwrap();
    assert!(!validate_detached(&state).pattern_mismatch);
}

#[test]
fn pattern_invalid_regex_ignored() {
    // HTML §4.10.5.3.6: step 4 leaves an invalid pattern uncompiled.
    // A pattern mismatch requires a compiled pattern.
    let mut attrs = Attributes::default();
    attrs.set("pattern", "[invalid(");
    attrs.set("value", "anything");
    let state = FormControlState::from_element("input", &attrs).unwrap();
    assert!(!validate_detached(&state).pattern_mismatch);
}

#[test]
fn custom_error() {
    let v = ValidityState {
        custom_error: true,
        ..Default::default()
    };
    assert!(!v.is_valid());
}

#[test]
fn type_mismatch_makes_invalid() {
    let v = ValidityState {
        type_mismatch: true,
        ..Default::default()
    };
    assert!(!v.is_valid());
}

/// HTML §4.10.19.3, §4.10.19.4: the length counts for a value that a user edit
/// was the last to change.
#[test]
fn length_of_a_value_that_no_user_edit_changed_is_not_checked() {
    for tag in ["input", "textarea"] {
        for (attr, limit, text) in [("maxlength", "3", "hello"), ("minlength", "5", "abc")] {
            let mut attrs = Attributes::default();
            attrs.set(attr, limit);
            let mut state = FormControlState::from_element(tag, &attrs).unwrap();
            let length_error = |state: &FormControlState| {
                let v = validate_detached(state);
                v.too_long || v.too_short
            };
            state.set_value_initial(text.to_string());
            assert!(!length_error(&state), "{tag} {attr}: default value");
            state.set_value(text.to_string());
            assert!(!length_error(&state), "{tag} {attr}: script");

            state.user_edited = true;
            assert!(length_error(&state), "{tag} {attr}: user edit");
            state.set_value(text.to_string());
            assert!(length_error(&state), "{tag} {attr}: script, same value");
            state.set_value(text.to_uppercase());
            assert!(!length_error(&state), "{tag} {attr}: script, other value");

            state.user_edited = true;
            state.set_range_text(&"X".into(), Some(0), Some(1)).unwrap();
            assert!(!length_error(&state), "{tag} {attr}: setRangeText");

            for end in [
                FormControlState::reset_value,
                FormControlState::clear_value_for_type_change,
            ] {
                state.user_edited = true;
                end(&mut state);
                assert!(!state.user_edited, "{tag} {attr}: reset or no value");
            }
        }
    }
}

/// The sanitization of a new type changes the value; no user edit did.
#[test]
fn a_type_change_that_changes_the_value_ends_the_user_edit() {
    let mut attrs = Attributes::default();
    attrs.set("maxlength", "3");
    let mut state = FormControlState::from_element("input", &attrs).unwrap();
    state.set_value("hello".to_string());
    for (kind, user_edited) in [
        (FormControlKind::Search, true),
        (FormControlKind::Color, false),
    ] {
        state.user_edited = true;
        let old = state.kind;
        state.kind = kind;
        crate::sanitize_for_type_change(&mut state, old);
        assert_eq!(state.user_edited, user_edited, "{kind:?}");
    }
}

#[test]
fn email_type_mismatch() {
    let mut state = FormControlState {
        kind: FormControlKind::Email,
        value: "notanemail".into(),
        ..FormControlState::default()
    };
    let v = validate_detached(&state);
    assert!(v.type_mismatch);

    state.value = "user@example.com".into();
    let v = validate_detached(&state);
    assert!(!v.type_mismatch);
}

#[test]
fn email_rejects_multiple_at() {
    let state = FormControlState {
        kind: FormControlKind::Email,
        value: "a@b@c".into(),
        ..FormControlState::default()
    };
    assert!(validate_detached(&state).type_mismatch);
}

#[test]
fn email_allows_dotless_domain() {
    // HTML §4.10.5.1.5: user@localhost is valid (a domain may have one label).
    let state = FormControlState {
        kind: FormControlKind::Email,
        value: "user@localhost".into(),
        ..FormControlState::default()
    };
    assert!(!validate_detached(&state).type_mismatch);
}

#[test]
fn url_type_mismatch() {
    let mut state = FormControlState {
        kind: FormControlKind::Url,
        value: "notaurl".into(),
        ..FormControlState::default()
    };
    let v = validate_detached(&state);
    assert!(v.type_mismatch);

    state.value = "https://example.com".into();
    let v = validate_detached(&state);
    assert!(!v.type_mismatch);
}

#[test]
fn url_requires_valid_absolute_url() {
    // "http://" without host is still valid per WHATWG URL Standard.
    // But a bare string with no scheme is not.
    let state = FormControlState {
        kind: FormControlKind::Url,
        value: "not-a-url".into(),
        ..FormControlState::default()
    };
    assert!(validate_detached(&state).type_mismatch);
}

#[test]
fn url_accepts_mailto() {
    // WHATWG: any valid absolute URL is accepted (mailto:, data:, etc.).
    let state = FormControlState {
        kind: FormControlKind::Url,
        value: "mailto:foo@bar".into(),
        ..FormControlState::default()
    };
    assert!(!validate_detached(&state).type_mismatch);
}

#[test]
fn number_min_max() {
    let mut state = FormControlState {
        kind: FormControlKind::Number,
        value: "3".into(),
        min: Some("5".to_string()),
        max: Some("10".to_string()),
        ..FormControlState::default()
    };
    let v = validate_detached(&state);
    assert!(v.range_underflow);
    assert!(!v.range_overflow);

    state.value = "15".into();
    let v = validate_detached(&state);
    assert!(!v.range_underflow);
    assert!(v.range_overflow);

    state.value = "7".into();
    let v = validate_detached(&state);
    assert!(!v.range_underflow);
    assert!(!v.range_overflow);
}

#[test]
fn number_infinity_is_bad_input() {
    // Rust's f64::parse accepts "inf"/"-inf"/"NaN" but HTML number inputs must not.
    for val in &["inf", "-inf", "Infinity", "NaN"] {
        let state = FormControlState {
            kind: FormControlKind::Number,
            value: val.to_string().into(),
            ..FormControlState::default()
        };
        let v = validate_detached(&state);
        assert!(v.bad_input, "expected bad_input for {val}");
    }
}

#[test]
fn textarea_ignores_pattern() {
    // HTML §4.10.11: `pattern` is absent from the textarea content attributes.
    let mut state = FormControlState {
        kind: FormControlKind::TextArea,
        value: "wrong".into(),
        pattern: Some("expected".to_string()),
        cached_pattern_regex: Some(crate::compile_pattern_regex("expected")),
        ..FormControlState::default()
    };
    state.dirty_value = true;
    let v = validate_detached(&state);
    assert!(!v.pattern_mismatch, "textarea should not check pattern");
}

#[test]
fn url_too_long_is_type_mismatch() {
    let long_url = format!("https://example.com/{}", "a".repeat(2030));
    assert!(long_url.len() > MAX_URL_INPUT_LENGTH);
    let state = FormControlState {
        kind: FormControlKind::Url,
        value: long_url.into(),
        ..FormControlState::default()
    };
    let v = validate_detached(&state);
    assert!(
        v.type_mismatch,
        "URL exceeding MAX_URL_INPUT_LENGTH should be type_mismatch"
    );
}

#[test]
fn step_mismatch_number() {
    // Only the live value is set. With no convertible min or value
    // attribute, the Number step base is zero (HTML §4.10.5.3.8).
    // The live value 12 is off that grid. A value attribute of 12
    // would instead make 12 the base.
    let state = FormControlState {
        kind: FormControlKind::Number,
        value: "12".into(),
        step: Some("5".to_string()),
        ..FormControlState::default()
    };
    let v = validate_detached(&state);
    assert!(v.step_mismatch);
}

#[test]
fn step_mismatch_number_valid() {
    // The live value 10 is two steps of 5 from the default base zero.
    let state = FormControlState {
        kind: FormControlKind::Number,
        value: "10".into(),
        step: Some("5".to_string()),
        ..FormControlState::default()
    };
    let v = validate_detached(&state);
    assert!(!v.step_mismatch);
}

#[test]
fn step_any_disables_constraint() {
    let state = FormControlState {
        kind: FormControlKind::Number,
        value: "12".into(),
        step: Some("any".to_string()),
        ..FormControlState::default()
    };
    let v = validate_detached(&state);
    assert!(!v.step_mismatch);
}

#[test]
fn step_with_min_base() {
    // The minimum 3 supplies the base. The live value 8 is one step above it.
    let state = FormControlState {
        kind: FormControlKind::Number,
        value: "8".into(),
        step: Some("5".to_string()),
        min: Some("3".to_string()),
        ..FormControlState::default()
    };
    let v = validate_detached(&state);
    assert!(!v.step_mismatch);

    // The live value 9 is six units from the same base, off the grid.
    let state2 = FormControlState {
        value: "9".into(),
        ..state.clone()
    };
    let v2 = validate_detached(&state2);
    assert!(v2.step_mismatch);
}

#[test]
fn step_decimal() {
    // The live value 0.3 is three decimal steps of 0.1 from base zero.
    let state = FormControlState {
        kind: FormControlKind::Number,
        value: "0.3".into(),
        step: Some("0.1".to_string()),
        ..FormControlState::default()
    };
    let v = validate_detached(&state);
    assert!(!v.step_mismatch);
}

#[test]
fn number_bad_input() {
    let mut state = FormControlState {
        kind: FormControlKind::Number,
        value: "abc".into(),
        ..FormControlState::default()
    };
    let v = validate_detached(&state);
    assert!(v.bad_input);

    // Valid number should not have bad_input.
    state.value = "42.5".into();
    let v = validate_detached(&state);
    assert!(!v.bad_input);

    // Empty is not bad_input (checked by required).
    state.value = elidex_plugin::DomString::default();
    let v = validate_detached(&state);
    assert!(!v.bad_input);
}

fn email_state(value: &str) -> FormControlState {
    FormControlState {
        kind: FormControlKind::Email,
        value: value.to_string().into(),
        ..FormControlState::default()
    }
}

#[test]
fn email_whatwg_valid_simple() {
    assert!(!validate_detached(&email_state("user@example.com")).type_mismatch);
}

#[test]
fn email_whatwg_valid_plus_tag() {
    assert!(!validate_detached(&email_state("user+tag@example.com")).type_mismatch);
}

#[test]
fn email_whatwg_invalid_leading_hyphen_domain() {
    // Domain label must start with [a-zA-Z0-9], not hyphen.
    assert!(validate_detached(&email_state("user@-example.com")).type_mismatch);
}

#[test]
fn email_whatwg_invalid_empty_label() {
    // "example..com" contains an empty label between the dots.
    assert!(validate_detached(&email_state("user@example..com")).type_mismatch);
}

#[test]
fn email_whatwg_invalid_no_local_part() {
    assert!(validate_detached(&email_state("@example.com")).type_mismatch);
}

#[test]
fn email_whatwg_invalid_no_domain() {
    assert!(validate_detached(&email_state("user@")).type_mismatch);
}

#[test]
fn pattern_unicode_false_digit_shorthand() {
    // HTML §4.10.5.3.6: these ASCII examples check a matching and a nonmatching
    // value. They do not exercise the Rust/ECMAScript difference for Unicode digits.
    let mut attrs = Attributes::default();
    attrs.set("pattern", r"\d{3}");
    attrs.set("value", "123");
    let state = FormControlState::from_element("input", &attrs).unwrap();
    assert!(!validate_detached(&state).pattern_mismatch);

    let mut attrs2 = Attributes::default();
    attrs2.set("pattern", r"\d{3}");
    attrs2.set("value", "12a");
    let state2 = FormControlState::from_element("input", &attrs2).unwrap();
    assert!(validate_detached(&state2).pattern_mismatch);
}

#[test]
fn candidate_text_input_default() {
    let mut dom = elidex_ecs::EcsDom::new();
    let entity = dom.create_element_ownerless_fixture("input", Attributes::default());
    let state = text_input("hello", false);
    assert!(is_constraint_validation_candidate(&state, entity, &dom));
}

#[test]
fn candidate_text_input_disabled_barred() {
    let mut dom = elidex_ecs::EcsDom::new();
    let mut attrs = Attributes::default();
    attrs.set("disabled", "");
    let entity = dom.create_element_ownerless_fixture("input", attrs);
    let state = text_input("hello", false);
    assert!(!is_constraint_validation_candidate(&state, entity, &dom));
}

#[test]
fn candidate_hidden_input_barred() {
    let mut dom = elidex_ecs::EcsDom::new();
    let entity = dom.create_element_ownerless_fixture("input", Attributes::default());
    let mut attrs = Attributes::default();
    attrs.set("type", "hidden");
    let state = FormControlState::from_element("input", &attrs).unwrap();
    assert!(!is_constraint_validation_candidate(&state, entity, &dom));
}

#[test]
fn candidate_readonly_text_input_barred() {
    // HTML §4.10.5.3.3 and §4.10.11: readonly bars constraint
    // validation when the attribute applies to the kind
    // (text/textarea/etc).
    let mut dom = elidex_ecs::EcsDom::new();
    let entity = dom.create_element_ownerless_fixture("input", Attributes::default());
    let mut state = text_input("hello", true);
    state.readonly = true;
    assert!(!is_constraint_validation_candidate(&state, entity, &dom));
}

#[test]
fn candidate_readonly_textarea_barred() {
    let mut dom = elidex_ecs::EcsDom::new();
    let entity = dom.create_element_ownerless_fixture("textarea", Attributes::default());
    let mut attrs = Attributes::default();
    attrs.set("required", "");
    let mut state = FormControlState::from_element("textarea", &attrs).unwrap();
    state.readonly = true;
    assert!(!is_constraint_validation_candidate(&state, entity, &dom));
}

#[test]
fn candidate_readonly_checkbox_barred() {
    // HTML §4.10.5.3.3 bars an input with `readonly` even if the
    // attribute does not apply to its type.
    let mut dom = elidex_ecs::EcsDom::new();
    let entity = dom.create_element_ownerless_fixture("input", Attributes::default());
    let mut attrs = Attributes::default();
    attrs.set("type", "checkbox");
    attrs.set("required", "");
    let mut state = FormControlState::from_element("input", &attrs).unwrap();
    state.readonly = true;
    assert!(!is_constraint_validation_candidate(&state, entity, &dom));
}

#[test]
fn candidate_readonly_range_barred() {
    // Same: `readonly` doesn't apply to `<input type=range>`.
    let mut dom = elidex_ecs::EcsDom::new();
    let entity = dom.create_element_ownerless_fixture("input", Attributes::default());
    let mut attrs = Attributes::default();
    attrs.set("type", "range");
    let mut state = FormControlState::from_element("input", &attrs).unwrap();
    state.readonly = true;
    assert!(!is_constraint_validation_candidate(&state, entity, &dom));
}

#[test]
fn candidate_auto_button_submits() {
    // This parentless Auto button has neither command nor commandfor,
    // so it is a submit button (HTML §4.10.6) and a candidate (§4.10.21.1).
    let mut dom = elidex_ecs::EcsDom::new();
    let entity = dom.create_element_ownerless_fixture("button", Attributes::default());
    let attrs = Attributes::default();
    let state = FormControlState::from_element("button", &attrs).unwrap();
    assert!(is_constraint_validation_candidate(&state, entity, &dom));
}

#[test]
fn validity_message_distinguishes_the_failure_flags() {
    let cases: [fn(&mut ValidityState); 9] = [
        |v| v.bad_input = true,
        |v| v.value_missing = true,
        |v| v.type_mismatch = true,
        |v| v.pattern_mismatch = true,
        |v| v.too_short = true,
        |v| v.too_long = true,
        |v| v.range_underflow = true,
        |v| v.range_overflow = true,
        |v| v.step_mismatch = true,
    ];
    let mut seen = std::collections::HashSet::new();
    for set_flag in cases {
        let mut validity = ValidityState::default();
        assert_eq!(validity.message(FormControlKind::Email), "");
        set_flag(&mut validity);
        assert!(!validity.message(FormControlKind::Email).is_empty());
        assert!(seen.insert(validity.message(FormControlKind::Email).to_owned()));
    }
}

#[test]
fn the_custom_message_comes_before_the_built_in_ones() {
    let mut dom = EcsDom::new();
    let entity = dom.create_element_ownerless_fixture("input", Attributes::default());
    let mut state = text_input("", true);
    state.kind = FormControlKind::Email;
    assert!(dom.world_mut().insert_one(entity, state).is_ok());
    assert_eq!(
        validation_message(&dom, entity),
        "Fill in this field or make a selection."
    );
    set_custom_validity(&mut dom, entity, &"Check this value.".into());
    assert_eq!(validation_message(&dom, entity), "Check this value.");
}

/// A message does not need a form state.
#[test]
fn custom_message_of_an_element_without_a_form_state() {
    let mut dom = EcsDom::new();
    let element = dom.create_element_ownerless_fixture("div", Attributes::default());
    assert!(validity(&dom, element).is_valid());

    set_custom_validity(&mut dom, element, &"no".into());
    let flags = validity(&dom, element);
    assert!(flags.custom_error && !flags.is_valid());
    assert_eq!(validation_message(&dom, element), "");

    // A form state that is made later finds the message.
    let state = text_input("", false);
    assert!(dom.world_mut().insert_one(element, state).is_ok());
    assert!(validity(&dom, element).custom_error);
    assert_eq!(validation_message(&dom, element), "no");
}

#[test]
fn custom_message_roundtrip_by_code_unit() {
    let mut dom = EcsDom::new();
    let element = dom.create_element_ownerless_fixture("div", Attributes::default());
    let given = DomString::from_units(vec![0x61, 13, 10, 0xD800, 13, 0x62, 10, 13]);
    set_custom_validity(&mut dom, element, &given);
    assert_eq!(
        custom_message(&dom, element),
        Some(DomString::from_units(vec![
            0x61, 10, 0xD800, 10, 0x62, 10, 10
        ]))
    );
}

#[test]
fn clear_removes_component() {
    let mut dom = EcsDom::new();
    let element = dom.create_element_ownerless_fixture("div", Attributes::default());
    let present = |dom: &EcsDom| dom.world().get::<&CustomValidityMessage>(element).is_ok();
    set_custom_validity(&mut dom, element, &"no".into());
    assert!(present(&dom));
    set_custom_validity(&mut dom, element, &DomString::default());
    assert!(!present(&dom));
}

/// A button that does not submit is no candidate (HTML §§4.10.5.1.20, 4.10.5.1.21 and
/// 4.10.6).
#[test]
fn candidate_buttons_barred() {
    let mut dom = elidex_ecs::EcsDom::new();
    for (tag, kind) in [
        ("button", "reset"),
        ("button", "button"),
        ("input", "reset"),
        ("input", "button"),
    ] {
        let mut attrs = Attributes::default();
        attrs.set("type", kind);
        let entity = dom.create_element_ownerless_fixture(tag, attrs.clone());
        let state = FormControlState::from_element(tag, &attrs).unwrap();
        assert!(
            !is_constraint_validation_candidate(&state, entity, &dom),
            "{tag} {kind}"
        );
    }
}
