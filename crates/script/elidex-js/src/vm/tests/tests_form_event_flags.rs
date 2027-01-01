//! `formdata` of `new FormData(form)` (XHR §4), and the two flags of a form that a listener
//! of `invalid`, `submit` and `formdata` meets (HTML §4.10.22.3 and §4.10.22.4).
//!
//! A listener that submits or constructs again counts its runs and stops at the third.

#![cfg(feature = "engine")]

use super::super::value::JsValue;
use super::super::Vm;
use super::tests_form_entry_list::{run, run_with};

const FORM: &str = "<form id=f><input id=a name=a value=1><button id=s></button></form>\
     <form id=g><input name=b value=2><button id=other></button></form><div id=d></div>";

/// Counts the events at `el` in `n[type]`, and runs `steps` in the first two.
const COUNT: &str = "var n = { invalid: 0, submit: 0, formdata: 0 }; \
     var on = function(el, type, steps) { el.addEventListener(type, function(e) { \
         n[type] += 1; if (steps && n[type] < 3) steps(e); }); }; \
     var counts = function() { return [n.invalid, n.submit, n.formdata].join(); };";

/// The result of `script` after [`COUNT`] on [`FORM`].
fn flags(script: &str) -> String {
    run(FORM, &[COUNT, script])
}

/// XHR §4 constructor step 1.2 and HTML §4.10.22.4 step 7.
#[test]
fn the_constructor_fires_formdata_at_the_form() {
    assert_eq!(
        flags(
            "var seen = []; var listen = function(e) { seen.push([e.target === f, e.bubbles, \
                 e.cancelable, e instanceof FormDataEvent, e.formData instanceof FormData, \
                 text(e.formData)].join()); }; \
             f.addEventListener('formdata', listen); document.addEventListener('formdata', listen); \
             new FormData(f); seen.join(' ')"
        ),
        "true,true,false,true,true,a=1 true,true,false,true,true,a=1"
    );
    assert_eq!(
        flags("on(document, 'formdata'); new FormData(); counts()"),
        "0,0,0"
    );
}

/// HTML §4.10.22.4 steps 6 and 9: the listeners share one object, and the result is a copy
/// of its list after the event.
#[test]
fn the_list_of_the_event_is_copied_after_the_listeners() {
    for (script, expected) in [
        (
            "on(f, 'formdata', function(e) { e.formData.append('x', 'y'); \
                 e.formData.delete('a'); }); text(new FormData(f))",
            "x=y",
        ),
        (
            "var saved = []; var save = function(e) { saved.push(e.formData); }; \
             on(f, 'formdata', save); on(f, 'formdata', save); var made = new FormData(f); \
             saved[0].append('late', 1); made.append('mine', 2); \
             [saved[0] === saved[1], saved[0] === made, text(saved[0]), text(made)].join()",
            "true,false,a=1&late=1,a=1&mine=2",
        ),
        (
            "var file = new File(['x'], 'n'); \
             on(f, 'formdata', function(e) { e.formData.append('file', file); }); \
             String(new FormData(f).get('file') === file)",
            "true",
        ),
        (
            "on(f, 'formdata', function() { $('a').value = 'new'; }); \
             text(new FormData(f)) + ' ' + $('a').value",
            "a=1 new",
        ),
    ] {
        assert_eq!(flags(script), expected, "{script}");
    }
}

/// HTML §4.10.22.4 step 1, which the constructor answers with an exception (XHR §4
/// constructor step 1.3). The flag is the one of the form.
#[test]
fn a_form_has_one_construction_at_a_time() {
    for (script, expected) in [
        (
            "var inner; on(f, 'formdata', function() { \
                 inner = thrown(function() { new FormData(f); }); }); \
             text(new FormData(f)) + ' ' + inner + ' ' + counts()",
            "a=1 DOMException InvalidStateError 0,0,1",
        ),
        (
            "var inner; on(f, 'formdata', function() { inner = text(new FormData($('g'))); }); \
             new FormData(f); inner",
            "b=2",
        ),
        (
            "var inner; on(f, 'formdata', function() { \
                 inner = text(new FormData(f.cloneNode(true))); }); \
             new FormData(f); inner",
            "a=1",
        ),
        (
            "on(f, 'formdata', function() { throw new Error('listener'); }); \
             new FormData(f); text(new FormData(f)) + ' ' + counts()",
            "a=1 0,0,2",
        ),
    ] {
        assert_eq!(flags(script), expected, "{script}");
    }
}

/// HTML §4.10.22.3 steps 2 and 5.1: a submission of a form inside its own events returns
/// before the validation.
#[test]
fn a_form_is_not_submitted_inside_its_own_events() {
    for type_ in ["submit", "formdata"] {
        let script = format!(
            "var inner = []; on(f, 'submit'); on(f, 'formdata'); \
             f.addEventListener('{type_}', function() {{ \
                 if (n.{type_} < 3) inner.push(String(f.requestSubmit())); }}); \
             f.requestSubmit(); inner.join() + ' ' + counts()"
        );
        assert_eq!(flags(&script), "undefined 0,1,1", "{type_}");
    }
    // The constructor sets the other flag only.
    assert_eq!(
        flags(
            "on(f, 'submit'); on(f, 'formdata', function() { f.requestSubmit(); }); \
             new FormData(f); counts()"
        ),
        "0,0,1"
    );
}

/// HTML §4.10.22.3 step 5.4 runs under the flag, and the negative result stands although
/// the listener has repaired the control.
#[test]
fn a_form_is_not_submitted_inside_its_validation() {
    let invalid = |repair: &str| {
        format!(
            "$('a').required = true; $('a').value = ''; on(f, 'submit'); on(f, 'formdata'); \
             on($('a'), 'invalid', function() {{ {repair} f.requestSubmit(); }}); \
             f.requestSubmit(); var first = counts(); f.requestSubmit(); first + ' ' + counts()"
        )
    };
    assert_eq!(flags(&invalid("$('a').value = 'x';")), "1,0,0 1,1,1");
    assert_eq!(flags(&invalid("")), "1,0,0 2,0,0");
}

#[test]
fn another_form_is_submitted_inside_the_events() {
    for (type_, set_up) in [
        ("invalid", "$('a').required = true; $('a').value = '';"),
        ("submit", ""),
        ("formdata", ""),
    ] {
        let script = format!(
            "{set_up} var g = $('g'); on(g, 'submit'); on(g, 'formdata'); \
             var ran = false; f.addEventListener('{type_}', function() {{ \
                 if (!ran) {{ ran = true; g.requestSubmit(); }} }}, true); \
             f.requestSubmit(); counts()"
        );
        assert_eq!(flags(&script), "0,1,1", "{type_}");
    }
}

/// HTML §4.10.22.3 steps 5.4.1 and 5.7: every end of the events clears the flag.
#[test]
fn a_form_is_submitted_again_after_its_events() {
    for (script, expected) in [
        (
            "on(f, 'submit', function(e) { e.preventDefault(); }); on(f, 'formdata'); \
             f.requestSubmit(); f.requestSubmit(); counts()",
            "0,2,0",
        ),
        (
            "$('a').required = true; $('a').value = ''; on($('a'), 'invalid'); \
             on(f, 'submit'); on(f, 'formdata'); f.requestSubmit(); $('a').value = 'x'; \
             f.requestSubmit(); counts()",
            "1,1,1",
        ),
        (
            "var fail = function() { throw new Error('listener'); }; \
             on(f, 'submit', fail); on(f, 'formdata', fail); \
             f.requestSubmit(); f.requestSubmit(); counts()",
            "0,2,2",
        ),
        // The flag stays on a form that leaves its tree, comes back or changes its document.
        (
            "var seen = []; on(f, 'submit', function() { \
                 f.remove(); seen.push(f.parentNode === null); document.body.append(f); \
                 f.requestSubmit(); seen.push(n.submit); f.remove(); }); \
             f.requestSubmit(); document.body.append(f); f.requestSubmit(); seen.join()",
            "true,1,true,2",
        ),
        (
            "var other = new DOMParser().parseFromString('<p>', 'text/html'), seen = []; \
             on(f, 'formdata', function() { other.body.append(f); \
                 seen.push(f.parentNode === other.body, f.ownerDocument === other, \
                     thrown(function() { new FormData(f); })); }); \
             new FormData(f); text(new FormData(f)) + ' ' + seen.join() + ' ' + counts()",
            "a=1 true,true,DOMException InvalidStateError,\
             true,true,DOMException InvalidStateError 0,0,2",
        ),
    ] {
        assert_eq!(flags(script), expected, "{script}");
    }
}

/// The three algorithms read no flag of each other, except for a submission.
#[test]
fn a_construction_and_a_reset_run_inside_submit() {
    assert_eq!(
        flags(
            "var inner; on(f, 'formdata'); \
             on(f, 'submit', function(e) { e.preventDefault(); inner = text(new FormData(f)); }); \
             f.requestSubmit(); inner + ' ' + counts()"
        ),
        "a=1 0,1,1"
    );
    assert_eq!(
        flags(
            "$('a').value = 'new'; on(f, 'formdata'); \
             on(f, 'submit', function() { f.reset(); }); \
             f.requestSubmit(); var value = $('a').value; f.requestSubmit(); \
             value + ' ' + counts()"
        ),
        "1 0,2,2"
    );
}

/// HTML §4.10.3 `requestSubmit` step 1 and XHR §4 constructor step 1.1 come before the
/// flags, the type of the button before its form owner.
#[test]
fn a_wrong_submitter_throws_inside_the_events() {
    for type_ in ["submit", "formdata"] {
        let script = format!(
            "var got = []; f.addEventListener('{type_}', function() {{ \
                 if (got.length) return; \
                 [$('d'), $('other')].forEach(function(button) {{ \
                     got.push(thrown(function() {{ f.requestSubmit(button); }})); \
                     got.push(thrown(function() {{ new FormData(f, button); }})); }}); }}); \
             f.requestSubmit(); got.join()"
        );
        assert_eq!(
            flags(&script),
            "TypeError,TypeError,DOMException NotFoundError,DOMException NotFoundError",
            "{type_}"
        );
    }
}

/// A collection in a listener keeps what the construction uses after the event. `collect`
/// gets a new object, so a collection that ran takes the allocated bytes from nonzero to zero.
#[test]
fn a_collection_in_a_listener_keeps_the_list_and_the_result() {
    let prepare = |vm: &mut Vm| {
        let collect = vm.inner.create_native_function("collect", |ctx, _, _| {
            let allocated = ctx.vm.gc_bytes_since_last;
            ctx.vm.collect_garbage();
            Ok(JsValue::Boolean(
                allocated > 0 && ctx.vm.gc_bytes_since_last == 0,
            ))
        });
        vm.set_global("collect", JsValue::Object(collect));
    };
    assert_eq!(
        run_with(
            "<form id=f><input name=a value=1><input type=file name=file></form>",
            prepare,
            &[
                COUNT,
                "var inside; on(f, 'formdata', function(e) { \
                     e.formData.append('k', new File(['abc'], 'made' + n.formdata)); \
                     inside = collect({}); }); \
                 var made = new FormData(f), after = collect({}), file = made.get('k'); \
                 [inside, after, made instanceof FormData, made.get('a'), \
                  made.get('file') instanceof File, file.name, file.size, n.formdata].join()"
            ],
        ),
        "true,true,true,1,true,made1,3,1"
    );
}
