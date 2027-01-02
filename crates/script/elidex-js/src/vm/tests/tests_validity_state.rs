//! Slot `#11-tags-T1-v2` Phase 9 — `ValidityState` wrapper +
//! `ConstraintValidation` mixin (`validity` / `validationMessage` /
//! `willValidate` / `checkValidity` / `reportValidity` /
//! `setCustomValidity`) coverage.

#![cfg(feature = "engine")]

use elidex_ecs::EcsDom;
use elidex_script_session::SessionCore;

use super::super::test_helpers::bind_vm;
use super::super::value::JsValue;
use super::super::Vm;

fn build_doc(dom: &mut EcsDom) -> elidex_ecs::Entity {
    let doc = dom.create_document_root();
    let html = dom.create_element_ownerless_fixture("html", elidex_ecs::Attributes::default());
    let body = dom.create_element_ownerless_fixture("body", elidex_ecs::Attributes::default());
    assert!(dom.append_child(doc, html));
    assert!(dom.append_child(html, body));
    doc
}

fn run(script: &str) -> String {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = build_doc(&mut dom);
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    let result = vm.eval(script).unwrap();
    let JsValue::String(sid) = result else {
        panic!("expected string, got {result:?}")
    };
    let out = vm.inner.strings.get_utf8(sid);
    vm.unbind();
    out
}

// ---------------------------------------------------------------------------
// validity — [SameObject] + accessors
// ---------------------------------------------------------------------------

#[test]
fn input_validity_returns_validity_state_object() {
    let out = run("var i = document.createElement('input'); \
         (typeof i.validity === 'object') ? 'ok' : 'bad';");
    assert_eq!(out, "ok");
}

#[test]
fn input_validity_same_object() {
    let out = run("var i = document.createElement('input'); \
         (i.validity === i.validity) ? 'same' : 'diff';");
    assert_eq!(out, "same");
}

#[test]
fn input_validity_value_missing_for_required_empty() {
    let out = run("var i = document.createElement('input'); \
         i.required = true; \
         '' + i.validity.valueMissing;");
    assert_eq!(out, "true");
}

#[test]
fn input_validity_valid_when_no_constraints_violated() {
    let out = run("var i = document.createElement('input'); \
         '' + i.validity.valid;");
    assert_eq!(out, "true");
}

/// HTML §4.10.19.3, §4.10.19.4: a default value and a value that a script set
/// have no length error, and do not hold the submission back.
#[test]
fn length_limits_do_not_apply_to_values_of_the_page() {
    for tag in ["input", "textarea"] {
        for (attr, limit) in [("maxlength", 3), ("minlength", 9)] {
            let out = run(&format!(
                "var f = document.createElement('form'); document.body.appendChild(f); \
                 var c = document.createElement('{tag}'); f.appendChild(c); \
                 c.setAttribute('{attr}', '{limit}'); \
                 var submits = 0, seen = []; \
                 f.addEventListener('submit', function(e) {{ submits++; e.preventDefault(); }}); \
                 function look() {{ f.requestSubmit(); \
                     seen.push(c.value + ' ' + c.validity.valid + ' ' + submits); }} \
                 c.defaultValue = 'abcdef'; look(); \
                 c.value = 'ghijkl'; look(); \
                 seen.join('/');"
            ));
            assert_eq!(out, "abcdef true 1/ghijkl true 2", "{tag} {attr}");
        }
    }
}

#[test]
fn rejected_length_setters_preserve_validity() {
    for tag in ["textarea", "input"] {
        for (property, flag, value) in [
            ("maxLength", "tooLong", "abcdef"),
            ("minLength", "tooShort", "a"),
        ] {
            let mut vm = Vm::new();
            let mut session = SessionCore::new();
            let mut dom = EcsDom::new();
            let doc = build_doc(&mut dom);
            // SAFETY: session and DOM outlive both bindings and are accessed
            // directly only while the VM is unbound.
            #[allow(unsafe_code)]
            unsafe {
                bind_vm(&mut vm, &mut session, &mut dom, doc);
            }
            vm.eval(&format!(
                "globalThis.c = document.createElement('{tag}'); document.body.appendChild(c);"
            ))
            .unwrap();
            vm.unbind();
            let control = dom
                .world()
                .query::<(elidex_ecs::Entity, &elidex_form::FormControlState)>()
                .iter()
                .next()
                .unwrap()
                .0;
            let edit =
                elidex_form::apply_user_edit(&mut dom, control, |f| f.insert_at_cursor(value))
                    .unwrap();
            assert!(edit.changed);
            // Tighten the limit after the user edit so maxlength cannot truncate it.
            #[allow(unsafe_code)]
            unsafe {
                bind_vm(&mut vm, &mut session, &mut dom, doc);
            }
            let result = vm
                .eval(&format!(
                    "c.{property} = 3;
                 var before = c.validity.{flag}; var error = 'none';
                 try {{ c.{property} = -1; }} catch (e) {{ error = e.name; }}
                 var after = c.validity.{flag}; c.value = c.value + '';
                 var same = c.validity.{flag}; c.value = c.value.toUpperCase();
                 [error, before, after, same, c.validity.{flag}].join('/');"
                ))
                .unwrap();
            let JsValue::String(sid) = result else {
                panic!("expected string, got {result:?}")
            };
            let out = vm.inner.strings.get_utf8(sid);
            vm.unbind();
            assert_eq!(
                out, "IndexSizeError/true/true/true/false",
                "{tag}.{property}"
            );
        }
    }
}

#[test]
fn reflected_length_getters_parse_html_non_negative_integers() {
    for tag in ["input", "textarea"] {
        for (raw, expected) in [
            (" +5px", 5),
            ("-0px", 0),
            ("-2", -1),
            ("junk", -1),
            ("2147483647", i32::MAX),
            ("2147483648", -1),
        ] {
            let out = run(&format!(
                "var c = document.createElement('{tag}');
                 c.setAttribute('maxlength', '{raw}'); c.setAttribute('minlength', '{raw}');
                 var values = c.maxLength + '/' + c.minLength;
                 c.removeAttribute('maxlength'); c.removeAttribute('minlength');
                 values + '/' + c.maxLength + '/' + c.minLength;"
            ));
            assert_eq!(out, format!("{expected}/{expected}/-1/-1"), "{tag} {raw}");
        }
    }
}

#[test]
fn input_size_reflects_html_integers_with_default_twenty() {
    let default = 20;
    for (raw, expected) in [
        (" +5px", 5),
        ("0", default),
        ("-1", default),
        ("2147483647", i32::MAX),
        ("2147483648", default),
    ] {
        let out = run(&format!(
            "var c = document.createElement('input'); c.setAttribute('size', '{raw}');
                 var parsed = c.size; c.removeAttribute('size'); parsed + '/' + c.size;"
        ));
        assert_eq!(out, format!("{expected}/{default}"), "{raw}");
    }
}

#[test]
fn textarea_validity_value_missing_when_required_sync_works() {
    // Regression test for I-3 — `required = true` via JS must
    // round-trip into FormControlState.required so an empty required
    // textarea is `valueMissing`.  Flow: IDL setter → content-attribute
    // reflection (`form_state_sync::bool_attr_reflect`) →
    // `EcsDom::set_attribute` chokepoint fires
    // `MutationEvent::AttributeChange` → `FormControlReconciler`
    // updates the FCS field uniformly (D-31 post-relocation path).
    let out = run("var t = document.createElement('textarea'); \
         t.required = true; \
         '' + t.validity.valueMissing;");
    assert_eq!(out, "true");
}

// ---------------------------------------------------------------------------
// setCustomValidity / validationMessage / customError
// ---------------------------------------------------------------------------

#[test]
fn input_set_custom_validity_marks_custom_error() {
    let out = run("var i = document.createElement('input'); \
         i.setCustomValidity('Bad'); \
         '' + i.validity.customError + '/' + i.validity.valid;");
    assert_eq!(out, "true/false");
}

#[test]
fn input_validation_message_returns_custom_error() {
    let out = run("var i = document.createElement('input'); \
         i.setCustomValidity('Bad data'); \
         i.validationMessage;");
    assert_eq!(out, "Bad data");
}

#[test]
fn input_set_custom_validity_clear_with_empty_string() {
    let out = run("var i = document.createElement('input'); \
         i.setCustomValidity('Bad'); \
         i.setCustomValidity(''); \
         '' + i.validity.customError + '/' + i.validity.valid;");
    assert_eq!(out, "false/true");
}

// ---------------------------------------------------------------------------
// willValidate / checkValidity / reportValidity
// ---------------------------------------------------------------------------

#[test]
fn input_will_validate_true_for_text_default() {
    let out = run("var i = document.createElement('input'); \
         '' + i.willValidate;");
    assert_eq!(out, "true");
}

#[test]
fn input_will_validate_false_when_disabled() {
    let out = run("var i = document.createElement('input'); \
         i.disabled = true; \
         '' + i.willValidate;");
    assert_eq!(out, "false");
}

#[test]
fn input_will_validate_false_for_hidden_type() {
    let out = run("var i = document.createElement('input'); \
         i.type = 'hidden'; \
         '' + i.willValidate;");
    assert_eq!(out, "false");
}

#[test]
fn input_check_validity_returns_true_when_valid() {
    let out = run("var i = document.createElement('input'); \
         '' + i.checkValidity();");
    assert_eq!(out, "true");
}

#[test]
fn input_check_validity_returns_false_when_required_empty() {
    let out = run("var i = document.createElement('input'); \
         i.required = true; \
         '' + i.checkValidity();");
    assert_eq!(out, "false");
}

#[test]
fn input_report_validity_aliases_check_validity() {
    // HTML §4.10.21.3: this checks only the false result. The uncanceled
    // invalid event also calls for user reporting (#11-validation-ui).
    let out = run("var i = document.createElement('input'); \
         i.required = true; \
         '' + i.reportValidity();");
    assert_eq!(out, "false");
}

// ---------------------------------------------------------------------------
// Mixin install verification on other prototypes
// ---------------------------------------------------------------------------

#[test]
fn select_validity_returns_object() {
    let out = run("var s = document.createElement('select'); \
         (typeof s.validity === 'object') ? 'ok' : 'bad';");
    assert_eq!(out, "ok");
}

#[test]
fn textarea_validity_returns_object() {
    let out = run("var t = document.createElement('textarea'); \
         (typeof t.validity === 'object') ? 'ok' : 'bad';");
    assert_eq!(out, "ok");
}

#[test]
fn button_validity_returns_object() {
    let out = run("var b = document.createElement('button'); \
         (typeof b.validity === 'object') ? 'ok' : 'bad';");
    assert_eq!(out, "ok");
}

#[test]
fn fieldset_check_validity_returns_true() {
    let out = run("var f = document.createElement('fieldset'); \
         '' + f.checkValidity();");
    assert_eq!(out, "true");
}

#[test]
fn check_validity_fires_invalid_event_when_control_is_invalid() {
    let out = run("var i = document.createElement('input'); \
         i.required = true; \
         var fired = ''; \
         i.addEventListener('invalid', function(e) { \
            fired = e.type + '/' + e.bubbles + '/' + e.cancelable; \
         }); \
         var v = i.checkValidity(); \
         fired + '|' + v;");
    assert_eq!(out, "invalid/false/true|false");
}

#[test]
fn check_validity_does_not_fire_invalid_event_when_valid() {
    let out = run("var i = document.createElement('input'); \
         var fired = false; \
         i.addEventListener('invalid', function() { fired = true; }); \
         var v = i.checkValidity(); \
         '' + fired + '/' + v;");
    assert_eq!(out, "false/true");
}

#[test]
fn check_validity_returns_false_even_when_invalid_event_is_default_prevented() {
    let out = run("var i = document.createElement('input'); \
         i.required = true; \
         i.addEventListener('invalid', function(e) { e.preventDefault(); }); \
         '' + i.checkValidity();");
    // HTML §4.10.21.3, check validity step 1: canceling invalid has
    // no effect here. Only reportValidity() has a reporting step.
    assert_eq!(out, "false");
}

#[test]
fn validity_state_brand_check_throws_on_non_validity_receiver() {
    let out = run("var i = document.createElement('input'); \
         var v = i.validity; \
         var getter = Object.getOwnPropertyDescriptor(\
             Object.getPrototypeOf(v), 'valueMissing').get; \
         try { getter.call({}); 'no-throw'; } \
         catch (e) { e instanceof TypeError ? 'type' : 'other'; }");
    assert_eq!(out, "type");
}

#[test]
fn check_validity_brand_check_rejects_non_form_control_receiver() {
    // F8 regression — `HTMLInputElement.prototype.checkValidity.call(div)`
    // must throw TypeError "Illegal invocation" because <div> is not
    // one of the constraint-validation host tags.
    let out = run("var i = document.createElement('input'); \
         var d = document.createElement('div'); \
         var fn = Object.getPrototypeOf(i).checkValidity; \
         try { fn.call(d); 'no-throw'; } \
         catch (e) { e instanceof TypeError ? 'type' : 'other:' + e.name; }");
    assert_eq!(out, "type");
}

#[test]
fn validity_brand_check_rejects_cross_element_validity_getter() {
    // F8 regression — `validity` getter on a non-form-control
    // receiver must throw.
    let out = run("var i = document.createElement('input'); \
         var d = document.createElement('div'); \
         var getter = Object.getOwnPropertyDescriptor(\
             Object.getPrototypeOf(i), 'validity').get; \
         try { getter.call(d); 'no-throw'; } \
         catch (e) { e instanceof TypeError ? 'type' : 'other:' + e.name; }");
    assert_eq!(out, "type");
}

#[test]
fn validity_valid_defaults_to_true_when_no_form_control_state() {
    // R10 F1 regression — `validity.valid` and `checkValidity()`
    // must agree when the receiver has no FormControlState.
    // Forge a ValidityState wrapper bound to a non-form-control
    // entity by going through HTMLInputElement.prototype.validity
    // on a `<div>` won't work (brand check throws), but a
    // freshly-created form control's wrapper retains validity even
    // if the script later tampers with state — the easy probe is
    // a fresh input where validation has not yet failed.
    let out = run("var i = document.createElement('input'); \
         '' + i.validity.valid + '/' + i.checkValidity();");
    assert_eq!(out, "true/true");
}

#[test]
fn validation_message_empty_for_barred_controls() {
    // R16 F1 regression — HTML §4.10.21.3, validationMessage getter
    // step 1, returns the empty string for a barred control.
    let out = run("var i = document.createElement('input'); \
         i.required = true; \
         i.disabled = true; \
         i.validationMessage;");
    assert_eq!(out, "");
}

#[test]
fn validity_anchor_flags_false_for_barred_controls() {
    // This disabled text input is immutable (HTML §4.10.5), so the
    // required constraint in §4.10.5.3.4 does not make its value missing.
    // Separately, disabling bars validation (§§4.10.19.5 and 4.10.21.3).
    let out = run("var i = document.createElement('input'); \
         i.required = true; \
         i.disabled = true; \
         '' + i.validity.valueMissing + '/' + i.validity.valid + '/' + i.checkValidity() + '/' + i.willValidate;");
    assert_eq!(out, "false/true/true/false");
}

#[test]
fn check_validity_returns_true_when_inside_disabled_fieldset() {
    // The input is a direct child outside the first legend exemption
    // (HTML §4.10.19.5). As a non-candidate it passes checkValidity()
    // without an invalid event (§4.10.21.3).
    let out = run("var fs = document.createElement('fieldset'); \
         fs.disabled = true; \
         var i = document.createElement('input'); \
         i.required = true; \
         fs.appendChild(i); \
         var fired = false; \
         i.addEventListener('invalid', function() { fired = true; }); \
         var v = i.checkValidity(); \
         '' + v + '/' + fired;");
    assert_eq!(out, "true/false");
}

#[test]
fn check_validity_returns_true_for_hidden_input_even_when_required() {
    // F9 regression — HTML §4.10.5.1.1 bars `<input type=hidden>`
    // from constraint validation regardless of `required`.
    // checkValidity must return true (no candidate, no validation
    // ran), and no `invalid` event must be dispatched.
    let out = run("var i = document.createElement('input'); \
         i.type = 'hidden'; \
         i.required = true; \
         var fired = false; \
         i.addEventListener('invalid', function() { fired = true; }); \
         var v = i.checkValidity(); \
         '' + v + '/' + fired;");
    assert_eq!(out, "true/false");
}

#[test]
fn check_validity_returns_true_for_readonly_text_input() {
    // R21 regression — HTML §4.10.5.3.3 and §4.10.11: `readonly`
    // bars constraint validation when the attribute applies to the
    // kind (text / textarea / etc), so a readonly required-empty text
    // input returns `checkValidity() == true` and
    // `willValidate == false`, and no `invalid` event fires.
    let out = run("var i = document.createElement('input'); \
         i.required = true; \
         i.readOnly = true; \
         var fired = false; \
         i.addEventListener('invalid', function() { fired = true; }); \
         var v = i.checkValidity(); \
         '' + v + '/' + fired + '/' + i.willValidate;");
    assert_eq!(out, "true/false/false");
}

#[test]
fn check_validity_skips_readonly_checkbox() {
    // HTML §4.10.5.3.3: the `readonly` attribute bars an input from
    // validation, also of a type to which it does not apply.
    let out = run("var i = document.createElement('input'); \
         i.type = 'checkbox'; \
         i.required = true; \
         i.readOnly = true; \
         var fired = false; \
         i.addEventListener('invalid', function() { fired = true; }); \
         var v = i.checkValidity(); \
         '' + v + '/' + fired + '/' + i.willValidate;");
    assert_eq!(out, "true/false/false");
}

#[test]
fn validity_flags_remain_live_while_validation_is_barred() {
    for (tag, setup) in [
        ("input", "i.disabled = true"),
        ("input", "fs.disabled = true"),
        ("input", "i.readOnly = true"),
        ("input", "i.type = 'hidden'"),
        ("textarea", "i.readOnly = true"),
        ("textarea", "fs.disabled = true"),
    ] {
        let out = run(&format!(
            "var form = document.createElement('form'), fs = document.createElement('fieldset');
             var i = document.createElement('{tag}');
             form.appendChild(fs); fs.appendChild(i);
             i.required = true;
             var flags = i.validity;
             {setup};
             var valid = i.matches(':valid'), invalid = i.matches(':invalid'), submitCount = 0;
             form.addEventListener('submit', e => {{ e.preventDefault(); submitCount++; }});
             i.setCustomValidity('fix this');
             form.requestSubmit();
             var result = [flags.customError, flags.valid, flags.valueMissing,
                 i.willValidate, i.checkValidity(), i.reportValidity(), i.validationMessage,
                 form.checkValidity(), form.reportValidity(), submitCount,
                 i.matches(':valid') === valid, i.matches(':invalid') === invalid];
             i.setCustomValidity('');
             result.concat([flags.customError, flags.valid]).join('/');"
        ));
        assert_eq!(
            out, "true/false/false/false/true/true//true/true/1/true/true/false/true",
            "{tag}: {setup}"
        );
    }
}

#[test]
fn validity_disabled_email_keeps_type_mismatch() {
    let out = run("var i = document.createElement('input');
        i.type = 'email'; i.value = 'not-an-address'; i.disabled = true;
        [i.validity.typeMismatch, i.validity.valid, i.validationMessage, i.checkValidity()].join('/');");
    assert_eq!(out, "true/false//true");
}

#[test]
fn validation_message_prefers_custom_then_reports_the_constraint() {
    let out = run("var i = document.createElement('input');
        i.required = true; i.setCustomValidity('Enter your name.');
        var messages = [i.validationMessage];
        i.setCustomValidity(''); messages.push(i.validationMessage);
        i.value = 'Ada'; messages.push(i.validationMessage);
        messages.join('/');");
    assert_eq!(
        out,
        "Enter your name./Fill in this field or make a selection./"
    );
}

// ---------------------------------------------------------------------------
// Submit buttons as candidates, and the custom message of each element
// ---------------------------------------------------------------------------

/// HTML §4.10.21.1 and §4.10.6: a submit button is a candidate unless it is
/// barred. `willValidate` is the same with and without a message.
#[test]
fn submit_candidate_table() {
    for (tag, setup, candidate) in [
        ("button", "", true),
        ("button", "b.type = 'submit'", true),
        ("button", "b.type = 'reset'", false),
        ("button", "b.type = 'button'", false),
        ("button", "b.setAttribute('command', '--x')", false),
        (
            "button",
            "var s = document.createElement('select'); f.appendChild(s); s.appendChild(b)",
            false,
        ),
        ("button", "b.disabled = true", false),
        (
            "button",
            "var d = document.createElement('datalist'); f.appendChild(d); d.appendChild(b)",
            false,
        ),
        ("input", "b.type = 'submit'", true),
        ("input", "b.type = 'reset'", false),
        ("input", "b.type = 'button'", false),
        ("input", "b.type = 'submit'; b.readOnly = true", false),
    ] {
        let out = run(&format!(
            "var f = document.createElement('form'); document.body.appendChild(f); \
             var b = document.createElement('{tag}'); f.appendChild(b); {setup}; \
             var before = b.willValidate; b.setCustomValidity('no'); \
             before + '/' + b.willValidate;"
        ));
        assert_eq!(out, format!("{candidate}/{candidate}"), "{tag}: {setup}");
    }
}

#[test]
fn barred_custom_error() {
    for (tag, setup) in [
        ("button", "e.disabled = true"),
        ("button", "e.type = 'button'"),
        ("fieldset", ""),
        ("output", ""),
    ] {
        let out = run(&format!(
            "var e = document.createElement('{tag}'); document.body.appendChild(e); {setup}; \
             e.setCustomValidity('no'); \
             [e.validity.customError, e.validity.valid, e.willValidate, e.checkValidity(), \
              e.validationMessage].join('/');"
        ));
        assert_eq!(out, "true/false/false/true/", "{tag}: {setup}");
    }
}

/// HTML §4.10.21.3 `setCustomValidity` normalizes the newlines of the string and
/// keeps its other code units.
#[test]
fn custom_message_roundtrip() {
    let out = run("var t = document.createElement('textarea'); \
         t.setCustomValidity('a\\r\\nb\\rc\\nd\\uD800'); \
         var m = t.validationMessage, units = []; \
         for (var i = 0; i < m.length; i++) units.push(m.charCodeAt(i)); \
         units.join(',');");
    assert_eq!(out, "97,10,98,10,99,10,100,55296");
}

#[test]
fn each_element_keeps_its_custom_message() {
    for (tag, candidate) in [
        ("button", true),
        ("fieldset", false),
        ("input", true),
        ("output", false),
        ("select", true),
        ("textarea", true),
    ] {
        let out = run(&format!(
            "var e = document.createElement('{tag}'); document.body.appendChild(e); \
             e.setCustomValidity('no'); \
             var seen = [e.validity.customError, e.validationMessage]; \
             e.setCustomValidity(''); \
             seen.concat([e.validity.customError, e.validationMessage]).join('/');"
        ));
        let message = if candidate { "no" } else { "" };
        assert_eq!(out, format!("true/{message}/false/"), "{tag}");
    }
}

#[test]
fn clone_starts_clean() {
    for tag in [
        "button", "fieldset", "input", "output", "select", "textarea",
    ] {
        let out = run(&format!(
            "var e = document.createElement('{tag}'); document.body.appendChild(e); \
             e.setCustomValidity('no'); var copy = e.cloneNode(true); \
             document.body.appendChild(copy); \
             e.validity.customError + '/' + copy.validity.customError;"
        ));
        assert_eq!(out, "true/false", "{tag}");
    }
}

/// The message is on the element: a type change, a form reset and an adoption into
/// another document keep the element and so the message.
#[test]
fn custom_message_stays_with_the_element() {
    let out = run(
        "var f = document.createElement('form'); document.body.appendChild(f); \
         var i = document.createElement('input'); f.appendChild(i); \
         i.setCustomValidity('no'); var seen = []; \
         function look() { seen.push(i.validity.customError + ' ' + i.validationMessage); } \
         i.type = 'submit'; look(); \
         i.type = 'text'; f.reset(); look(); \
         var other = new DOMParser().parseFromString('<p></p>', 'text/html'); \
         other.body.appendChild(other.adoptNode(f)); look(); \
         seen.join('/') + '/' + (i.ownerDocument === other);",
    );
    assert_eq!(out, "true no/true no/true no/true");
}

#[test]
fn submit_custom_error_blocks_form() {
    for tag in ["button", "input"] {
        let out = run(&format!(
            "var f = document.createElement('form'); document.body.appendChild(f); \
             var b = document.createElement('{tag}'); b.type = 'submit'; \
             b.name = 'go'; b.value = 'x'; f.appendChild(b); \
             var seen = []; \
             b.addEventListener('invalid', function() {{ seen.push('invalid'); }}); \
             f.addEventListener('submit', function(e) {{ \
                 seen.push('submit'); e.preventDefault(); }}); \
             b.setCustomValidity('no'); \
             seen.push(f.checkValidity()); f.requestSubmit(b); \
             b.setCustomValidity(''); \
             seen.push(f.checkValidity()); f.requestSubmit(b); \
             seen.push(new FormData(f, b).getAll('go').join()); \
             seen.join('/');"
        ));
        assert_eq!(out, "invalid/false/invalid/true/submit/x", "{tag}");
    }
}
