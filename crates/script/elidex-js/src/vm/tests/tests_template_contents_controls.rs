//! The form controls of template contents that the parser of a fragment created (HTML
//! §4.10.5, §4.12.3): what they hold before an insertion places them, and after it.

#![cfg(feature = "engine")]

use elidex_ecs::{Attributes, EcsDom};
use elidex_script_session::SessionCore;

use super::super::test_helpers::bind_vm;
use super::super::value::JsValue;
use super::super::Vm;

/// The value of the function body `script`. In it `c` is the contents of a template with
/// `markup`, `i` the first element with the class `x` in it, `on` an element in the page and
/// `off` a disabled `fieldset` in the page.
fn run(markup: &str, script: &str) -> String {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let html = dom.create_element_ownerless_fixture("html", Attributes::default());
    let body = dom.create_element_ownerless_fixture("body", Attributes::default());
    assert!(dom.append_child(doc, html) && dom.append_child(html, body));
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    let source = format!(
        "document.body.innerHTML = '<div id=host></div><div id=on></div><fieldset id=off disabled></fieldset>';
         const [host, on, off] = ['host', 'on', 'off'].map(id => document.getElementById(id));
         host.innerHTML = `<template>{markup}</template>`;
         const t = host.firstChild, c = t.content, i = c.querySelector('.x');
         const all = (e, ...names) => names.map(n => e.matches(n)).join();
         String((() => {{ {script} }})());"
    );
    let result = vm.eval(&source).unwrap();
    let JsValue::String(sid) = result else {
        panic!("expected string, got {result:?}")
    };
    let out = vm.inner.strings.get_utf8(sid);
    vm.unbind();
    out
}

fn check(rows: &[(&str, &str, &str)]) {
    for (markup, script, expected) in rows {
        assert_eq!(run(markup, script), *expected, "{markup} {script}");
    }
}

const TEXT: &str = "<div><input class=x value=v></div><p></p>";
const CHECKED: &str = "<input class=x type=checkbox checked>";
const RADIOS: &str = "<input class=x type=radio name=g checked><input type=radio name=g checked>";
const SELECT: &str = "<select class=x><option>a<option selected>b</select>";

#[test]
fn a_control_has_its_value_before_it_is_placed() {
    check(&[
        (TEXT, "return i.value;", "v"),
        (TEXT, "i.value = 'typed'; return i.value;", "typed"),
        ("<textarea class=x>v</textarea>", "return i.value;", "v"),
        ("<textarea class=x></textarea>", "i.textContent = 'w'; return i.value;", "w"),
        (CHECKED, "return i.checked + ',' + i.matches(':checked');", "true,true"),
        (CHECKED, "i.checked = false; return i.checked;", "false"),
        // The last of a radio button group stays checked (HTML §4.10.5.1.16).
        (RADIOS, "return i.checked + ',' + c.lastChild.checked;", "false,true"),
        ("<input class=x required>", "return i.willValidate + ',' + i.checkValidity();", "true,false"),
        ("<fieldset disabled><input class=x required></fieldset>", "return i.willValidate + ',' + i.checkValidity();", "false,true"),
        // Contents in contents, and a shadow tree.
        ("<template><input class=x value=v></template>", "return c.firstChild.content.firstChild.value;", "v"),
        ("", "const s = host.attachShadow({mode: 'open'}); s.setHTMLUnsafe('<template><input value=v></template>'); return s.firstChild.content.firstChild.value;", "v"),
        ("<svg><input class=x value=v></input></svg>", "return i.value;", "undefined"),
    ]);
}

/// A tree that left the contents is in no document. Its radio buttons are one group, also
/// the one that no insertion placed and the one that a script made.
#[test]
fn a_radio_button_group_in_a_tree_that_left_the_contents() {
    let markup = "<div><input class=x type=radio name=g checked></div>";
    let leave = "const d = c.firstChild, k = document.createElement('input');
         k.type = 'radio'; k.name = 'g'; d.appendChild(k); d.remove();";
    let both = "return i.checked + ',' + k.checked;";
    for (script, expected) in [
        (format!("{leave} {both}"), "true,false"),
        (format!("{leave} k.checked = true; {both}"), "false,true"),
        (
            format!("{leave} k.checked = true; on.appendChild(d); {both}"),
            "false,true",
        ),
        (
            format!("{leave} k.required = true; return k.validity.valueMissing;"),
            "false",
        ),
    ] {
        assert_eq!(run(markup, &script), expected, "{script}");
    }
}

#[test]
fn an_insertion_keeps_what_a_control_holds() {
    check(&[
        (TEXT, "on.appendChild(c); return i.value;", "v"),
        (TEXT, "i.value = 'typed'; on.appendChild(c); return i.value;", "typed"),
        (TEXT, "i.value = 'typed'; on.appendChild(i); i.value = 'again'; c.appendChild(i); return i.value;", "again"),
        ("<textarea class=x>v</textarea>", "i.value = 'typed'; on.appendChild(c); return i.value;", "typed"),
        (CHECKED, "i.checked = false; on.appendChild(c); return i.checked;", "false"),
        (RADIOS, "const last = c.lastChild; on.appendChild(c); return i.checked + ',' + last.checked;", "false,true"),
        (SELECT, "i.selectedIndex = -1; on.appendChild(c); return i.selectedIndex;", "-1"),
        ("<select class=x required></select>", "i.innerHTML = '<option selected>x</option>'; on.appendChild(c); return i.value + ',' + i.validity.valueMissing;", "x,false"),
    ]);
}

#[test]
fn a_clone_of_a_control_that_is_not_placed_has_its_value() {
    check(&[
        (TEXT, "i.value = 'typed'; return i.cloneNode().value;", "typed"),
        (TEXT, "i.value = 'typed'; return c.cloneNode(true).querySelector('.x').value;", "typed"),
        (TEXT, "i.value = 'typed'; return t.cloneNode(true).content.querySelector('.x').value;", "typed"),
        (TEXT, "i.value = 'typed'; return document.importNode(c, true).querySelector('.x').value;", "typed"),
        (CHECKED, "i.checked = false; return i.cloneNode().checked;", "false"),
        ("<textarea class=x>v</textarea>", "i.value = 'typed'; return i.cloneNode(true).value;", "typed"),
        (SELECT, "const n = i.cloneNode(true); off.appendChild(n); return n.value + ',' + n.matches(':disabled');", "b,true"),
    ]);
}

/// The state that the pseudo-classes of this test read starts at the insertion.
#[test]
fn the_first_insertion_decides_the_state_of_the_place() {
    let flags = "all(i, ':disabled', ':required', ':read-only')";
    let before = "all(i, ':disabled', ':required', ':valid')";
    let set = "for (const n of ['disabled', 'required', 'readonly']) i.setAttribute(n, '');";
    let clear = "for (const n of ['disabled', 'required', 'readonly']) i.removeAttribute(n);";
    let every = "<input class=x disabled required readonly>";
    for (markup, script, expected) in [
        (every, format!("return {before};"), "false,false,false"),
        (SELECT, "return i.matches(':read-only');".into(), "true"),
        (TEXT, format!("off.appendChild(c); return {flags};"), "true,false,true"),
        (TEXT, format!("on.appendChild(c); return {flags};"), "false,false,false"),
        (every, format!("on.appendChild(c); return {flags};"), "true,true,true"),
        (TEXT, format!("{set} on.appendChild(c); return {flags};"), "true,true,true"),
        (every, format!("{clear} on.appendChild(c); return {flags};"), "false,false,false"),
        // An attribute that the element does not have.
        ("<select class=x></select>", format!("{set} i.disabled = false; on.appendChild(c); return {flags};"), "false,true,false"),
        ("<button class=x></button>", format!("{set} on.appendChild(c); return {flags};"), "true,false,true"),
        ("<output class=x></output>", format!("{set} on.appendChild(c); return {flags};"), "false,false,false"),
        // A fieldset in the contents, and one around the template.
        ("<fieldset disabled><input class=x></fieldset>", "on.appendChild(i); return i.matches(':disabled');".into(), "false"),
        ("<fieldset disabled><input class=x></fieldset>", "on.appendChild(c); return i.matches(':disabled');".into(), "true"),
        ("<fieldset disabled><legend><input class=x></legend></fieldset>", "on.appendChild(c); return i.matches(':disabled');".into(), "false"),
        (TEXT, "off.appendChild(t); on.appendChild(i); return i.matches(':disabled');".into(), "false"),
        // A clone of the control itself is placed by its own insertion, and a descendant of
        // a clone by the one in the clone.
        (TEXT, "const n = i.cloneNode(); off.appendChild(n); return n.matches(':disabled');".into(), "true"),
        ("<textarea class=x></textarea>", "const n = i.cloneNode(true); off.appendChild(n); return n.matches(':disabled');".into(), "true"),
        (TEXT, "const n = i.cloneNode(); on.appendChild(n); off.appendChild(n); return n.matches(':disabled');".into(), "false"),
        (TEXT, "const n = c.cloneNode(true); const k = n.querySelector('.x'); off.appendChild(n); return k.matches(':disabled');".into(), "false"),
        // A move in the contents is an insertion.
        (TEXT, "c.lastChild.appendChild(c.firstChild); off.appendChild(i); return i.matches(':disabled');".into(), "false"),
    ] {
        assert_eq!(run(markup, &script), expected, "{markup} {script}");
    }
}
