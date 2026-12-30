//! Checkedness and indeterminateness of `<input>`: type changes, form reset and
//! the radio button group (HTML §4.10.5, §4.10.5.1.16).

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

// HTML §4.10.5: a type change keeps checkedness and indeterminateness.
#[test]
fn input_type_change_keeps_checkedness_and_indeterminateness() {
    let out = run("var out = []; \
         ['checkbox', 'radio'].forEach(function (type) { \
             var i = document.createElement('input'); \
             i.type = type; i.checked = true; i.indeterminate = true; \
             i.type = 'text'; out.push(i.checked, i.indeterminate); \
             i.type = type; out.push(i.checked, i.indeterminate); \
         }); \
         String(out.every(Boolean)) + out.length;");
    assert_eq!(out, "true8");
}

// HTML §4.10.5 step 5 and §4.10.5.1.16: a checked input that becomes a radio
// button unchecks the others of its group.
#[test]
fn input_type_change_to_radio_unchecks_the_group() {
    let out = run("var form = document.createElement('form'); \
         document.body.appendChild(form); \
         function input(type, name) { \
             var i = document.createElement('input'); \
             i.type = type; i.name = name; form.appendChild(i); return i; \
         } \
         var peer = input('radio', 'g'), other = input('radio', 'h'); \
         var plain = input('checkbox', 'g'), i = input('checkbox', 'g'); \
         peer.checked = other.checked = i.checked = true; \
         plain.type = 'radio'; \
         var before = peer.checked; \
         i.type = 'radio'; \
         [before, peer.checked, other.checked, i.checked].join();");
    assert_eq!(out, "true,false,true,true");
}

#[test]
fn form_reset_keeps_indeterminateness() {
    let out = run("var form = document.createElement('form'); \
         var i = document.createElement('input'); \
         i.type = 'checkbox'; form.appendChild(i); \
         i.checked = i.indeterminate = true; \
         form.reset(); \
         i.checked + ',' + i.indeterminate;");
    assert_eq!(out, "false,true");
}

// HTML §4.10.5.1.16: a required member makes the group missing, and one checked
// member satisfies it.
#[test]
fn a_radio_group_is_validated_as_one() {
    let out = run("var form = document.createElement('form'); \
         document.body.appendChild(form); \
         var fired = []; \
         function radio(id) { \
             var r = document.createElement('input'); \
             r.type = 'radio'; r.name = 'g'; \
             r.addEventListener('invalid', function () { fired.push(id); }); \
             form.appendChild(r); return r; \
         } \
         var a = radio('a'), b = radio('b'); \
         a.required = true; \
         var before = form.checkValidity() + ':' + fired.join(''); \
         fired = []; b.checked = true; \
         before + '|' + form.checkValidity() + ':' + fired.join('') \
             + '|' + a.validity.valueMissing + b.validity.valueMissing;");
    assert_eq!(out, "false:ab|true:|falsefalse");
}
