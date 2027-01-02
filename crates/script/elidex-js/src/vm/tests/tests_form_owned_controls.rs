//! Submission, reset and validation of a form go through the controls that it owns
//! (HTML §4.10.18.3), each from a list of its own moment.

#![cfg(feature = "engine")]

use elidex_ecs::EcsDom;
use elidex_script_session::SessionCore;

use super::super::test_helpers::bind_vm;
use super::super::value::JsValue;
use super::super::Vm;

/// Run `script` in a document with `markup` in its body, and give the string `out()`.
///
/// `$(id)` is an element, and `f` and `g` are the forms with these IDs. `log` holds
/// each `invalid` and `submit` event with the ID of its target, and the entries that a
/// `formdata` event of `f` carries. `sent(form)` gives the entries of a new `FormData`,
/// whose construction fires that event.
fn run(markup: &str, script: &str, out: &str) -> String {
    run_in(&mut EcsDom::new(), markup, script, out)
}

fn run_in(dom: &mut EcsDom, markup: &str, script: &str, out: &str) -> String {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let doc = dom.create_document_root();
    let html = dom.create_element_ownerless_fixture("html", elidex_ecs::Attributes::default());
    let body = dom.create_element_ownerless_fixture("body", elidex_ecs::Attributes::default());
    assert!(dom.append_child(doc, html));
    assert!(dom.append_child(html, body));
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, dom, doc);
    }
    let source = format!(
        "document.body.innerHTML = `{markup}`; \
         var $ = function(id) {{ return document.getElementById(id); }}; \
         var f = $('f'), g = $('g'), log = []; \
         var text = function(data) {{ var all = []; \
             data.forEach(function(v, k) {{ all.push(k + '=' + v); }}); return all.join('&'); }}; \
         var sent = function(form) {{ return text(new FormData(form)); }}; \
         document.body.querySelectorAll('*').forEach(function(e) {{ \
             e.addEventListener('invalid', function() {{ log.push('invalid ' + e.id); }}); }}); \
         f.addEventListener('submit', function() {{ log.push('submit f'); }}); \
         f.addEventListener('formdata', function(e) {{ log.push(text(e.formData)); }}); \
         {script}; \
         String({out});"
    );
    let result = vm.eval(&source).unwrap();
    let JsValue::String(sid) = result else {
        panic!("expected string, got {result:?}")
    };
    let out = vm.inner.strings.get_utf8(sid);
    vm.unbind();
    out
}

const G: &str = "<form id=g></form>";

#[test]
fn the_entries_are_those_of_the_owned_controls_in_tree_order() {
    let markup = format!(
        "<input form=f name=a value=1>\
         <form id=f><input name=b value=2><input form=f name=c value=3>\
         <input form=g name=d value=4></form>\
         <select form=f name=s><option value=5>x</option><option value=6 selected>y</option></select>\
         <textarea form=f name=t>7</textarea>{G}"
    );
    assert_eq!(
        run(&markup, "f.requestSubmit()", "[log[1], sent(g)].join('|')"),
        "a=1&b=2&c=3&s=6&t=7|d=4"
    );
}

#[test]
fn a_reset_reaches_the_owned_controls() {
    let markup = format!(
        "<input id=a form=f value=1>\
         <form id=f><input id=b form=g value=2><output id=o form=g>3</output></form>\
         <output id=p form=f>4</output>{G}"
    );
    let script = "['a', 'b', 'o', 'p'].forEach(function(id) { $(id).value = 'x'; }); f.reset()";
    let out = "[$('a').value, $('b').value, $('o').textContent, $('p').textContent]";
    assert_eq!(run(&markup, script, out), "1,x,x,4");
}

#[test]
fn a_control_outside_of_its_form_is_validated() {
    let markup = "<input id=a form=f required><form id=f></form>";
    assert_eq!(
        run(markup, "log.push(f.checkValidity())", "log"),
        "invalid a,false"
    );
    assert_eq!(run(markup, "f.requestSubmit()", "log"), "invalid a");
    assert_eq!(
        run(markup, "f.noValidate = true; f.requestSubmit()", "log"),
        "submit f,"
    );
}

#[test]
fn a_control_of_another_form_is_not_validated() {
    let markup = format!("<form id=f><input id=a form=g required></form>{G}");
    let script = "log.push(f.checkValidity()); f.requestSubmit(); log.push(g.checkValidity())";
    assert_eq!(
        run(&markup, script, "log"),
        "true,submit f,,invalid a,false"
    );
}

const TWO: &str = "<form id=f><input id=a required><input id=b required></form>";

#[test]
fn the_failures_are_complete_before_the_first_event() {
    for listener in [
        // The second control becomes valid, leaves the document, or loses its owner.
        "$('b').value = 'x'",
        "$('b').remove()",
        "$('b').setAttribute('form', 'g')",
    ] {
        let script = format!(
            "$('a').addEventListener('invalid', function() {{ {listener}; }}); \
             log.push(f.checkValidity())"
        );
        assert_eq!(
            run(TWO, &script, "log"),
            "invalid a,invalid b,false",
            "{listener}"
        );
    }
    let script = "$('b').value = 'x'; \
        $('a').addEventListener('invalid', function() { $('b').value = ''; }); \
        log.push(f.checkValidity())";
    assert_eq!(run(TWO, script, "log"), "invalid a,false");
}

/// The entry list is made after the `submit` event, without a second validation.
#[test]
fn the_entries_are_those_after_the_submit_event() {
    let markup = format!("<form id=f><input id=a name=a value=1></form>{G}");
    let script = "f.addEventListener('submit', function() { \
            $('a').setAttribute('form', 'g'); \
            var n = document.createElement('input'); n.name = 'n'; n.required = true; \
            n.addEventListener('invalid', function() { log.push('invalid n'); }); \
            n.setAttribute('form', 'f'); document.body.appendChild(n); }); \
        f.requestSubmit(); log.push(sent(f), sent(g))";
    assert_eq!(run(&markup, script, "log"), "submit f,n=,n=,n=,a=1");
}

#[test]
fn a_reset_reaches_the_controls_after_the_reset_event() {
    let markup = format!("<input id=a form=f value=1><form id=f><input id=b value=2></form>{G}");
    let script = "$('a').value = 'x'; $('b').value = 'y'; \
        f.addEventListener('reset', function() { \
            $('a').setAttribute('form', 'g'); $('b').setAttribute('form', 'g'); }); \
        f.reset(); log.push($('a').value, $('b').value); \
        g.reset(); log.push($('a').value, $('b').value)";
    assert_eq!(run(&markup, script, "log"), "x,y,1,2");
}

#[test]
fn an_outside_control_in_a_datalist_is_only_reset() {
    let markup = "<datalist><input id=a name=a form=f required></datalist><form id=f></form>";
    let script = "f.requestSubmit(); $('a').value = 'x'; log.push(sent(f)); \
        f.reset(); log.push('[' + $('a').value + ']')";
    assert_eq!(run(markup, script, "log"), "submit f,,,,[]");
}

#[test]
fn a_control_in_a_shadow_tree_is_neither_validated_nor_sent() {
    let markup = "<form id=f><div id=h></div></form>";
    let script = "$('h').attachShadow({mode: 'open'}).innerHTML = \
            `<input name=a value=1><input name=b required>`; \
        log.push(f.checkValidity(), '[' + sent(f) + ']')";
    assert_eq!(run(markup, script, "log"), ",true,[]");
}

/// Answers that do not depend on where the controls of a form are looked for.
mod pins {
    use super::*;

    /// The length limits hold only for a value that a user edit was the last to change.
    #[test]
    fn an_outside_control_with_a_long_value_of_the_page_is_valid() {
        let markup = "<input id=a form=f maxlength=3 value=hello><form id=f></form>";
        for script in ["", "$('a').value = 'a script'; "] {
            let script = format!("{script}f.requestSubmit()");
            assert_eq!(run(markup, &script, "log"), "submit f,");
        }
    }

    #[test]
    fn an_outside_control_in_a_disabled_fieldset_is_neither_validated_nor_sent() {
        let markup = "<fieldset id=s><input id=a name=a form=f required></fieldset>\
                      <form id=f></form>";
        let script = "$('s').disabled = true; log.push(f.checkValidity()); f.requestSubmit()";
        assert_eq!(run(markup, script, "log"), "true,submit f,");
    }

    #[test]
    fn an_outside_select_with_a_disabled_selected_option_has_no_entry() {
        let markup = "<select form=f name=s><option value=1 selected disabled>x</option>\
                      <option value=2>y</option></select><form id=f></form>";
        assert_eq!(run(markup, "", "'[' + sent(f) + ']'"), "[]");
    }

    #[test]
    fn buttons_have_no_entry_without_a_submitter() {
        let markup = "<form id=f><input name=a value=1><button name=b value=2>x</button>\
                      <input type=reset name=c value=3><input type=submit name=d value=4></form>";
        assert_eq!(run(markup, "", "sent(f)"), "a=1");
    }

    #[test]
    fn a_button_that_does_not_submit_is_no_candidate() {
        let markup = "<form id=f><button type=reset>x</button><button type=button>x</button>\
                      <input type=reset><input type=button></form>";
        let script = "f.querySelectorAll('button, input').forEach(function(b) { \
                b.setCustomValidity('x'); log.push(b.willValidate); }); \
            log.push(f.checkValidity()); f.requestSubmit()";
        assert_eq!(
            run(markup, script, "log"),
            "false,false,false,false,true,submit f,"
        );
    }
}

/// The parser of `innerHTML` makes the contents. No insertion has placed the controls.
#[test]
fn a_form_in_the_contents_of_a_template_has_its_controls() {
    let markup = "<form id=f></form><template id=t><form><input name=a>\
                  <output><b>old</b></output></form></template>";
    let script = "var inner = $('t').content.querySelector('form'); inner.reset()";
    let mut dom = EcsDom::new();
    let out = run_in(
        &mut dom,
        markup,
        script,
        "inner.querySelector('output').innerHTML",
    );
    assert_eq!(out, "old");

    let template = dom.query_by_tag("template")[0];
    let contents = dom.template_contents_fragment(template).unwrap();
    let form = dom.get_first_child(contents).unwrap();
    let controls = elidex_form::form_owned_controls(&dom, form);
    let names: Vec<_> = controls
        .iter()
        .map(|&control| dom.html_name_among(control, &["input", "output"]))
        .collect();
    assert_eq!(names, [Some("input"), Some("output")]);
    assert!(dom
        .world()
        .get::<&elidex_form::AwaitsPlacement>(controls[0])
        .is_ok());
}
