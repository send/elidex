//! Controls that are barred from constraint validation and have no entry in the
//! entry list: a disabled one (HTML §4.10.19.5) and one with a datalist
//! ancestor (HTML §4.10.8, §4.10.22.4 step 5.1). Validation and the entry list
//! each ask these two questions of the tree as it is at that time.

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

/// Build a form with `markup`, run `script`, and give: the validity of the form,
/// the number of `invalid` events, the number of `submit` events, the entries.
fn outcome(markup: &str, script: &str) -> String {
    run(&format!(
        "var f = document.createElement('form'); \
         f.innerHTML = `{markup}`; \
         var invalid = 0, submit = 0; \
         f.querySelectorAll('input').forEach(function(i) {{ \
             i.addEventListener('invalid', function() {{ invalid++; }}); \
         }}); \
         f.addEventListener('submit', function(e) {{ submit++; e.preventDefault(); }}); \
         {script}; \
         var valid = f.checkValidity(); \
         f.requestSubmit(); \
         var entries = []; \
         new FormData(f).forEach(function(v, k) {{ entries.push(k + '=' + v); }}); \
         [valid, invalid, submit, entries.join('&')].join(' ');"
    ))
}

const EMPTY: &str = "<input name=a value=1><input name=q required>";

#[test]
fn an_enabled_control_is_validated_and_sent() {
    assert_eq!(outcome(EMPTY, ""), "false 2 0 a=1&q=");
}

#[test]
fn a_control_in_a_datalist_is_neither_validated_nor_sent() {
    let markup = "<input name=a value=1><datalist><p><input name=q required></p></datalist>";
    assert_eq!(outcome(markup, ""), "true 0 1 a=1");
}

#[test]
fn a_control_that_leaves_a_datalist_is_validated_and_sent() {
    let markup = "<input name=a value=1><datalist><input name=q required></datalist>";
    let script = "f.appendChild(f.querySelector('[name=q]'))";
    assert_eq!(outcome(markup, script), "false 2 0 a=1&q=");
}

/// The fieldset is disabled after its control was made, and the first legend is
/// exempt.
#[test]
fn a_fieldset_that_becomes_disabled_bars_its_controls() {
    let markup = "<input name=a value=1><fieldset><legend><input name=l value=2></legend>\
                  <input name=q required></fieldset>";
    let script = "f.querySelector('fieldset').disabled = true";
    assert_eq!(outcome(markup, script), "true 0 1 a=1&l=2");
}

#[test]
fn a_fieldset_that_becomes_enabled_bars_none() {
    let markup = "<input name=a value=1><fieldset disabled><input name=q required></fieldset>";
    let script = "f.querySelector('fieldset').disabled = false";
    assert_eq!(outcome(markup, script), "false 2 0 a=1&q=");
}

#[test]
fn a_control_that_leaves_a_disabled_fieldset_is_validated_and_sent() {
    let markup = "<input name=a value=1><fieldset disabled><input name=q required></fieldset>";
    let script = "f.appendChild(f.querySelector('[name=q]'))";
    assert_eq!(outcome(markup, script), "false 2 0 a=1&q=");
}

/// The first legend changes, and with it which control is exempt.
#[test]
fn a_new_first_legend_moves_the_exemption() {
    let markup = "<input name=a value=1><fieldset disabled>\
                  <legend><input name=l value=2></legend></fieldset>";
    let script = "var g = document.createElement('legend'); \
                  g.innerHTML = '<input name=m value=3>'; \
                  f.querySelector('fieldset').prepend(g)";
    assert_eq!(outcome(markup, script), "true 0 1 a=1&m=3");
}

/// A fieldset disables its descendants, which are in its own node tree.
#[test]
fn a_fieldset_around_a_shadow_host_leaves_the_form_in_the_shadow_tree_alone() {
    let out = run(
        "var s = document.createElement('fieldset'); s.innerHTML = '<div></div>'; \
         var root = s.firstChild.attachShadow({mode: 'open'}); \
         root.innerHTML = '<form><input name=q required></form>'; \
         s.disabled = true; \
         var f = root.querySelector('form'); \
         [f.checkValidity(), new FormData(f).has('q')].join(' ');",
    );
    assert_eq!(out, "false true");
}
