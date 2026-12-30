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

// HTML §4.10.5 attribute change steps 3.2: a new spelling of the same state is
// no type change.
#[test]
fn a_type_of_the_same_state_does_not_change_the_group() {
    let out = run("var form = document.createElement('form'); \
         function radio() { \
             var r = document.createElement('input'); \
             r.type = 'radio'; r.name = 'g'; form.appendChild(r); return r; \
         } \
         var a = radio(), b = radio(); \
         a.checked = true; b.checked = true; \
         a.type = 'RADIO'; \
         String(b.checked);");
    assert_eq!(out, "true");
}

// HTML §4.10.5.3.3: `readonly` bars a radio button although it does not apply to
// it. The button stays in its group.
#[test]
fn a_readonly_radio_is_no_candidate_but_a_member() {
    let out = run("var form = document.createElement('form'); \
         function radio() { \
             var r = document.createElement('input'); \
             r.type = 'radio'; r.name = 'g'; form.appendChild(r); return r; \
         } \
         var a = radio(), b = radio(); \
         a.required = a.disabled = true; \
         b.setAttribute('readonly', ''); \
         [a.willValidate, b.willValidate, b.validity.valueMissing, \
             form.checkValidity()].join();");
    assert_eq!(out, "false,false,true,true");
}

// HTML §4.10.5.1.16: a radio button that is checked, for whatever reason, unchecks
// the others of its group.
#[test]
fn checking_a_radio_by_script_or_reset_unchecks_the_group() {
    let out = run("var form = document.createElement('form'); \
         function radio(name) { \
             var r = document.createElement('input'); \
             r.type = 'radio'; r.name = name; form.appendChild(r); return r; \
         } \
         var a = radio('g'), b = radio('g'), other = radio('h'); \
         function state() { \
             return [a, b, other].map(function (r) { \
                 return +r.checked + (r.matches(':checked') ? 'm' : '-'); \
             }).join(''); \
         } \
         other.checked = a.checked = true; \
         b.checked = true; var out = [state()]; \
         a.checked = true; a.checked = false; out.push(state()); \
         a.defaultChecked = b.defaultChecked = true; \
         form.reset(); out.push(state()); \
         out.join();");
    assert_eq!(out, "0-1m1m,0-0-1m,0-1m0-");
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

// HTML §4.10.21.2 static validation step 1: a control inside the form that another
// form owns is not validated with it.
#[test]
fn a_control_that_another_form_owns_does_not_stop_the_form() {
    let out = run("function form(id) { \
             var f = document.createElement('form'); f.id = id; \
             document.body.appendChild(f); return f; \
         } \
         function radio(parent) { \
             var r = document.createElement('input'); \
             r.type = 'radio'; r.name = 'g'; parent.appendChild(r); return r; \
         } \
         var a = form('A'), b = form('B'); \
         var inner = radio(a); inner.setAttribute('form', 'B'); \
         var required = radio(b); required.required = required.disabled = true; \
         [inner.validity.valueMissing, a.checkValidity()].join();");
    assert_eq!(out, "true,true");
}

// HTML §4.10.5 attribute change steps 2 and the cloning steps: the `checked`
// attribute moves the checkedness until a script or the user has set it.
#[test]
fn the_checked_attribute_counts_until_the_checkedness_is_dirty() {
    let out = run("var form = document.createElement('form'); \
         function radio() { \
             var r = document.createElement('input'); \
             r.type = 'radio'; r.name = 'g'; form.appendChild(r); return r; \
         } \
         var a = radio(), b = radio(), out = []; \
         a.required = true; \
         b.setAttribute('checked', ''); \
         out.push(b.checked, form.checkValidity()); \
         b.removeAttribute('checked'); \
         out.push(b.checked, form.checkValidity()); \
         b.checked = true; \
         var copy = b.cloneNode(); \
         [b, copy].forEach(function (r) { \
             r.setAttribute('checked', ''); r.removeAttribute('checked'); \
             out.push(r.checked); \
         }); \
         form.reset(); b.setAttribute('checked', ''); out.push(b.checked); \
         out.join();");
    assert_eq!(out, "true,true,false,false,true,true,true");
}

// HTML §4.10.23 step 2: a reset leaves a control alone that another form owns, and
// so the group of that control.
#[test]
fn a_reset_leaves_the_radio_of_another_form_alone() {
    let out = run("function form(id) { \
             var f = document.createElement('form'); f.id = id; \
             document.body.appendChild(f); return f; \
         } \
         function radio(parent) { \
             var r = document.createElement('input'); \
             r.type = 'radio'; r.name = 'g'; parent.appendChild(r); return r; \
         } \
         var a = form('A'), b = form('B'); \
         var x = radio(a); x.setAttribute('form', 'B'); x.defaultChecked = true; \
         var y = radio(b); y.checked = true; \
         var before = [x.checked, y.checked]; \
         a.reset(); \
         before.concat(x.checked, y.checked).join();");
    assert_eq!(out, "false,true,false,true");
}
