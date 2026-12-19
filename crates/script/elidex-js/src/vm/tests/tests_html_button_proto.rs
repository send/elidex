//! Slot `#11-tags-T1-v2` Phase 5 — `HTMLButtonElement.prototype`
//! coverage.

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
    run_with_fixture(script, |_, _| None)
}

fn run_with_fixture(
    script: &str,
    fixture: impl FnOnce(&mut EcsDom, elidex_ecs::Entity) -> Option<(&'static str, elidex_ecs::Entity)>,
) -> String {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = build_doc(&mut dom);
    let extra = fixture(&mut dom, doc);
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    if let Some((name, element)) = extra {
        let wrapper = vm.inner.create_element_wrapper(element);
        vm.set_global(name, JsValue::Object(wrapper));
    }
    let result = vm.eval(script).unwrap();
    let JsValue::String(sid) = result else {
        panic!("expected string, got {result:?}")
    };
    let out = vm.inner.strings.get_utf8(sid);
    vm.unbind();
    out
}

#[test]
fn button_type_default_submit() {
    let out = run("var b = document.createElement('button'); b.type;");
    assert_eq!(out, "submit");
}

#[test]
fn button_type_reset_round_trip() {
    let out = run("var b = document.createElement('button'); \
         b.type = 'reset'; \
         b.type;");
    assert_eq!(out, "reset");
}

#[test]
fn button_type_invalid_falls_back_to_submit() {
    let out = run("var b = document.createElement('button'); \
         b.type = 'whatever'; \
         b.type;");
    assert_eq!(out, "submit");
}

#[test]
fn button_type_button_round_trip() {
    let out = run("var b = document.createElement('button'); \
         b.type = 'button'; \
         b.type;");
    assert_eq!(out, "button");
}

#[test]
fn button_disabled_round_trip() {
    let out = run("var b = document.createElement('button'); \
         b.disabled = true; \
         '' + b.hasAttribute('disabled');");
    assert_eq!(out, "true");
}

#[test]
fn button_name_round_trip() {
    let out = run("var b = document.createElement('button'); \
         b.name = 'btn1'; \
         b.name;");
    assert_eq!(out, "btn1");
}

#[test]
fn button_value_round_trip() {
    let out = run("var b = document.createElement('button'); \
         b.value = 'send'; \
         b.value;");
    assert_eq!(out, "send");
}

#[test]
fn button_form_action_round_trip() {
    let out = run("var b = document.createElement('button'); \
         b.formAction = '/x'; \
         b.formAction + '/' + b.getAttribute('formaction');");
    assert_eq!(out, "/x//x");
}

#[test]
fn button_form_no_validate_round_trip() {
    let out = run("var b = document.createElement('button'); \
         b.formNoValidate = true; \
         '' + b.hasAttribute('formnovalidate');");
    assert_eq!(out, "true");
}

#[test]
fn button_autofocus_round_trip() {
    let out = run("var b = document.createElement('button'); \
         b.autofocus = true; \
         '' + b.hasAttribute('autofocus');");
    assert_eq!(out, "true");
}

#[test]
fn button_form_null_without_form_ancestor() {
    let out = run("var b = document.createElement('button'); \
         (b.form === null) ? 'null' : 'non-null';");
    assert_eq!(out, "null");
}

#[test]
fn button_form_resolves_via_form_ancestor() {
    let out = run("var f = document.createElement('form'); \
         var b = document.createElement('button'); \
         f.appendChild(b); \
         (b.form === f) ? 'same' : 'diff';");
    assert_eq!(out, "same");
}

#[test]
fn button_labels_returns_collection() {
    // A numeric length alone cannot verify the live list's identity
    // or membership (HTML §4.10.4, #11-form-labels-walker).
    let out = run("var b = document.createElement('button'); \
         (b.labels != null && typeof b.labels.length === 'number') ? 'ok' : 'bad';");
    assert_eq!(out, "ok");
}

#[test]
fn button_brand_check_throws_on_non_button_receiver() {
    let out = run("var d = document.createElement('div'); \
         var b = document.createElement('button'); \
         var getter = Object.getOwnPropertyDescriptor(\
             Object.getPrototypeOf(b), 'value').get; \
         try { getter.call(d); 'no-throw'; } \
         catch (e) { e instanceof TypeError ? 'type' : 'other'; }");
    assert_eq!(out, "type");
}

// HTML §2.6.1 DOMString getter steps 4.1–4.2 reflect the state defined
// by §4.10.19.6: missing has no state, invalid has a canonical keyword.
#[test]
fn button_form_method_default_when_missing_is_empty_string() {
    let out = run("var b = document.createElement('button'); b.formMethod;");
    assert_eq!(out, "");
}

#[test]
fn button_form_method_canonicalises_uppercase_to_lowercase() {
    let out = run("var b = document.createElement('button'); \
         b.setAttribute('formmethod', 'POST'); b.formMethod;");
    assert_eq!(out, "post");
}

#[test]
fn button_form_method_invalid_reflects_get() {
    let out = run("var b = document.createElement('button'); \
         b.setAttribute('formmethod', 'bogus'); b.formMethod;");
    assert_eq!(out, "get");
}

#[test]
fn button_form_enctype_default_when_missing_is_empty_string() {
    let out = run("var b = document.createElement('button'); b.formEnctype;");
    assert_eq!(out, "");
}

#[test]
fn button_form_enctype_canonicalises_multipart() {
    let out = run("var b = document.createElement('button'); \
         b.setAttribute('formenctype', 'MULTIPART/FORM-DATA'); b.formEnctype;");
    assert_eq!(out, "multipart/form-data");
}

#[test]
fn button_form_enctype_invalid_reflects_urlencoded() {
    let out = run("var b = document.createElement('button'); \
         b.setAttribute('formenctype', 'application/json'); b.formEnctype;");
    assert_eq!(out, "application/x-www-form-urlencoded");
}

// HTML §4.10.6. A change to Auto need not change the control's display kind.
#[test]
fn auto_button_type_reads_live_attributes() {
    let out = run(r"
        var b = document.createElement('button'), seen = [];
        document.body.appendChild(b);
        b.setAttribute('commandfor', '');
        seen.push(b.type);
        b.setAttribute('command', 'show-popover');
        b.removeAttribute('commandfor');
        seen.push(b.type);
        b.removeAttribute('command');
        seen.push(b.type);
        b.setAttribute('command', '');
        b.type = 'SuBmIt';
        seen.push(b.type);
        b.type = 'bogus';
        seen.push(b.type);
        b.type = 'submit';
        seen.push(b.type);
        b.removeAttribute('type');
        seen.push(b.type);
        seen.join(',');
    ");
    assert_eq!(out, "button,button,submit,submit,button,submit,button");
}

#[test]
fn auto_button_type_preserves_invalid_content_attribute() {
    let out = run(r"
        var b = document.createElement('button'), seen = [];
        document.body.appendChild(b);
        ['', ' submit ', 'bogus', '\uD800'].forEach(function(value) {
            b.setAttribute('type', value);
            seen.push(b.type);
            b.setAttribute('commandfor', 'missing');
            seen.push(b.type, b.getAttribute('type') === value);
            b.removeAttribute('commandfor');
        });
        seen.join(',');
    ");
    assert_eq!(out, ["submit,button,true"; 4].join(","));
}

#[test]
fn auto_button_type_reads_direct_html_parent_only() {
    let out = run_with_fixture(
        r"
        var b = document.createElement('button'), s = document.createElement('select');
        var f = document.createElement('form'), d = document.createElement('div');
        document.body.appendChild(f);
        f.appendChild(s);
        f.appendChild(b);
        var seen = [b.type];
        s.appendChild(b);
        seen.push(b.type);
        s.appendChild(d);
        s.appendChild(b);
        seen.push(b.type);
        b.setAttribute('command', '');
        b.setAttribute('commandfor', '');
        b.type = 'SuBmIt';
        seen.push(b.type);
        b.removeAttribute('type');
        b.removeAttribute('command');
        b.removeAttribute('commandfor');
        d.appendChild(b);
        seen.push(b.type);
        svg.appendChild(b);
        seen.push(b.type);
        f.appendChild(b);
        seen.push(b.type);
        f.removeChild(b);
        seen.push(b.type);
        seen.join(',');
    ",
        |dom, doc| {
            // The VM does not expose createElementNS yet (#11-vm-create-element-ns-missing).
            let owner = dom.node_document_for_new_nodes(doc);
            let select = dom.create_element_ns(
                "select",
                elidex_ecs::Namespace::Svg,
                elidex_ecs::Attributes::default(),
                owner,
            );
            Some(("svg", select))
        },
    );
    assert_eq!(
        out,
        "submit,button,button,submit,submit,submit,submit,submit"
    );
}
