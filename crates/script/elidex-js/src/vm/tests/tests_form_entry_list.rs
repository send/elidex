//! The entry list of a form (HTML §4.10.22.4) as `new FormData(form, submitter)`
//! (XHR §4) and `form.requestSubmit(submitter)` give it.

#![cfg(feature = "engine")]

use elidex_ecs::EcsDom;
use elidex_script_session::SessionCore;

use super::super::test_helpers::bind_vm;
use super::super::value::JsValue;
use super::super::Vm;

/// Run each script in turn in a document with `markup` in its body, and give the
/// string of the last one.
///
/// `$(id)` is an element and `f` is the form with that ID. `text(data)` gives the
/// entries of a `FormData`, `sent(submitter)` those of a new one of `f`, `posted(b)`
/// those that the `formdata` event of `f.requestSubmit(b)` carries, and `thrown(run)`
/// the name of what `run` throws, after its interface if that is `DOMException`.
pub(super) fn run(markup: &str, scripts: &[&str]) -> String {
    run_with(markup, |_| (), scripts)
}

/// [`run`] in a VM that `prepare` has changed.
pub(super) fn run_with(markup: &str, prepare: fn(&mut Vm), scripts: &[&str]) -> String {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let html = dom.create_element_ownerless_fixture("html", elidex_ecs::Attributes::default());
    let body = dom.create_element_ownerless_fixture("body", elidex_ecs::Attributes::default());
    assert!(dom.append_child(doc, html));
    assert!(dom.append_child(html, body));
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    prepare(&mut vm);
    vm.eval(&format!(
        "document.body.innerHTML = `{markup}`; \
         var $ = function(id) {{ return document.getElementById(id); }}; \
         var f = $('f'); \
         var text = function(data) {{ var all = []; \
             data.forEach(function(v, k) {{ all.push(k + '=' + v); }}); return all.join('&'); }}; \
         var sent = function(submitter) {{ return text(new FormData(f, submitter)); }}; \
         var posted = function(submitter) {{ var seen = 'no formdata'; \
             var listen = function(e) {{ seen = text(e.formData); }}; \
             f.addEventListener('formdata', listen); f.requestSubmit(submitter); \
             f.removeEventListener('formdata', listen); return seen; }}; \
         var thrown = function(run) {{ try {{ run(); return 'none'; }} \
             catch (e) {{ return (e instanceof DOMException ? 'DOMException ' : '') + e.name; }} }};"
    ))
    .unwrap();
    let mut result = JsValue::Undefined;
    for script in scripts {
        result = vm.eval(script).unwrap();
    }
    let JsValue::String(sid) = result else {
        panic!("expected string, got {result:?}")
    };
    let out = vm.inner.strings.get_utf8(sid);
    vm.unbind();
    out
}

const FORM: &str = "<form id=f><input name=a value=1>\
     <button id=s name=s value=go>label</button><button name=t value=no></button>\
     <input type=reset name=r><input id=text name=b value=2></form>\
     <form id=g><button id=other></button></form>";

#[test]
fn the_constructor_and_request_submit_have_the_submitter_at_its_place() {
    let out = run(
        FORM,
        &["[sent($('s')), posted($('s')), sent(), sent(null)].join('|')"],
    );
    assert_eq!(out, "a=1&s=go&b=2|a=1&s=go&b=2|a=1&b=2|a=1&b=2");
}

/// Both refuse the same submitters with the same exceptions.
#[test]
fn a_submitter_is_a_submit_button_of_the_form() {
    let out = run(
        FORM,
        &["['text', 'other'].map(function(id) { \
              return [thrown(function() { new FormData(f, $(id)); }), \
                      thrown(function() { f.requestSubmit($(id)); })].join(); }).join('|')"],
    );
    assert_eq!(
        out,
        "TypeError,TypeError|DOMException NotFoundError,DOMException NotFoundError"
    );
}

#[test]
fn the_constructor_converts_both_arguments_first() {
    // An `svg` element and a `form` element of its namespace.
    let markup = format!("{FORM}<svg id=svg><form id=drawn></form></svg>");
    let out = run(
        &markup,
        &["var svg = $('svg'); \
           [[null], [document.createElement('div')], [{}], [1], [$('drawn')], \
            [undefined, {}], [undefined, svg], [f, svg], [f, document], [f, 'x']] \
           .map(function(args) { return thrown(function() { \
               new FormData(args[0], args[1]); }); }).join()"],
    );
    assert_eq!(out, ["TypeError"; 10].join(","));
}

/// Without a document no object is an element.
#[test]
fn the_constructor_converts_its_arguments_also_without_a_document() {
    let mut vm = Vm::new();
    let result = vm
        .eval(
            "[[{}], [undefined, {}], [null]].map(function(args) { \
                 try { new FormData(args[0], args[1]); return 'none'; } \
                 catch (e) { return e.name; } }).join()",
        )
        .unwrap();
    let JsValue::String(sid) = result else {
        panic!("expected string, got {result:?}")
    };
    assert_eq!(
        vm.inner.strings.get_utf8(sid),
        "TypeError,TypeError,TypeError"
    );
}

#[test]
fn a_submitter_without_a_form_makes_an_empty_list() {
    let out = run(
        FORM,
        &[
            "[text(new FormData(undefined, $('s'))), text(new FormData(undefined, $('text'))), \
            text(new FormData())].join('|')",
        ],
    );
    assert_eq!(out, "||");
}

/// Step 5.4 leaves out a submitter without a name, step 5.1 a disabled one, which is
/// no error.
#[test]
fn a_submitter_without_a_name_or_disabled_has_no_entry() {
    let out = run(
        "<form id=f><input name=a value=1><button id=u></button>\
         <button id=d name=d value=1 disabled></button>\
         <fieldset id=set disabled><button id=e name=e value=1></button></fieldset>\
         <input name=b value=2></form>",
        &["var all = [$('u'), $('d'), $('e')].map(function(b) { \
              return sent(b) + ' ' + posted(b); }); \
           $('d').disabled = false; $('set').disabled = false; \
           all.push(sent($('d')), posted($('e'))); all.join('|')"],
    );
    assert_eq!(
        out,
        "a=1&b=2 a=1&b=2|a=1&b=2 a=1&b=2|a=1&b=2 a=1&b=2|a=1&d=1&b=2|a=1&e=1&b=2"
    );
}

#[test]
fn a_submitter_that_a_submit_listener_moves_has_no_entry() {
    let out = run(
        FORM,
        &[
            "f.addEventListener('submit', function() { $('s').setAttribute('form', 'g'); }); \
           posted($('s'))",
        ],
    );
    assert_eq!(out, "a=1&b=2");
}

#[test]
fn an_empty_file_input_has_an_empty_file() {
    let markup = "<form id=f><input type=file name=up></form>";
    let out = run(
        markup,
        &["var file = new FormData(f).get('up'); \
           [file instanceof File, file.name === '', file.type, file.size].join()"],
    );
    assert_eq!(out, "true,true,application/octet-stream,0");
    // The part of the file in a multipart body has its name.
    let out = run(
        markup,
        &[
            "var body = ''; new Response(new FormData(f)).text().then(function(t) { body = t; });",
            "String(body.includes('name=\"up\"; filename=\"\"\\r\\n\
             Content-Type: application/octet-stream'))",
        ],
    );
    assert_eq!(out, "true");
}

/// Step 5.10 sends the value of the element: of an `input`, the value that a script
/// set before the type became `submit`; of a `button`, its `value` attribute.
#[test]
fn the_value_of_a_submitter_is_the_value_of_the_element() {
    let out = run(
        "<form id=f><input id=dirty name=s></form>",
        &[
            "var s = $('dirty'); s.value = 'd'; s.type = 'submit'; s.value = 'x'; \
           var all = [sent(s), posted(s), s.value]; \
           f.reset(); all.push(sent(s)); all.join('|')",
        ],
    );
    assert_eq!(out, "s=d|s=d|x|s=x");
    let out = run(
        "<form id=f><input id=s name=s><button id=b name=b value=v></button></form>",
        &[
            "var s = $('s'), b = $('b'); s.type = 'submit'; s.value = 'x'; \
           var all = [sent(s), sent(b)]; \
           b.value = 'x'; all.push(posted(b)); \
           b.setAttribute('value', 'y'); all.push(posted(b)); all.join('|')",
        ],
    );
    assert_eq!(out, "s=x|b=v|b=x|b=y");
}

/// HTML §4.10.11: the value of a textarea follows its child text until it is dirty.
#[test]
fn a_textarea_has_the_entry_of_its_value() {
    let out = run(
        "<form id=f><textarea id=t name=t>a</textarea></form>",
        &["var t = $('t'); t.textContent = 'b'; var all = [sent()]; \
           t.value = 'x'; t.textContent = 'c'; all.push(sent()); all.join('|')"],
    );
    assert_eq!(out, "t=b|t=x");
}

/// Step 5.1 leaves a field in a `datalist` out of the entry list only; a reset still
/// reaches it.
#[test]
fn a_reset_reaches_a_field_in_a_datalist() {
    let out = run(
        "<form id=f><datalist><input id=a name=a value=1></datalist></form>",
        &[
            "var a = $('a'); a.value = 'z'; var all = [sent()]; f.reset(); \
           all.push(a.value); all.join('|')",
        ],
    );
    assert_eq!(out, "|1");
}
