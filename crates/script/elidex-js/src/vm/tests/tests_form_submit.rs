//! Slot `#11-form-submission-dispatcher` (D-29) — `form.submit()` /
//! `form.requestSubmit(submitter?)` coverage per WHATWG HTML
//! §4.10.22.3 and §4.10.3.
//!
//! These forms are disconnected. HTML §4.10.3 checks an explicit submitter
//! before submission, so E-4 and E-8 can still throw. A disconnected form
//! cannot navigate (§4.6.5), so §4.10.22.3 step 1 should return before
//! validation or submission events. The VM omits this check in requestSubmit
//! (`#11-form-navigation`). E-2, E-3, E-5, E-6, E-9 and E-10 record the
//! resulting VM behavior. E-7 calls the FormData constructor directly.
//!
//! Test catalogue
//!
//! - E-1 The VM's `form.submit()` fires neither event. HTML §4.10.22.3
//!   skips `submit` for this method, but entry-list construction still fires
//!   `formdata` when reached (§4.10.22.4).
//! - E-2 With no argument the VM fires `submit` with a null
//!   `submitter`, then `formdata`.
//! - E-3 The VM exposes the supplied button as `SubmitEvent.submitter`.
//! - E-4 `form.requestSubmit(otherFormButton)` throws `NotFoundError`
//!   DOMException (§4.10.3, requestSubmit step 1.2).
//! - E-5 Canceling the VM's `submit` event prevents `formdata`.
//! - E-6 The VM's `formdata` listener reads the named input's entry.
//! - E-7 `new FormData(formEl)` populates the entry list from the
//!   form's controls via the §C-3 single-source-of-truth path
//!   (existing FormData ctor TODO closed).
//! - E-8 `form.requestSubmit(divEl)` with a non-submit-button
//!   wrapper throws `TypeError` per HTML §4.10.3, requestSubmit step 1.1.
//! - E-9 This disconnected form cannot navigate (HTML §4.6.5).
//!   The VM skips the early return in §4.10.22.3 step 1
//!   (`#11-form-navigation`), so it reaches step 5.4 and fires `invalid`.
//! - E-10 With `form.noValidate` set and no submitter argument, the VM
//!   skips validation and fires `submit` and `formdata`.
//!
//! Cross-tree submitter validation (`form="id"` attribute path) and
//! `FormControlKind::Button` rejection (non-submit `type=button`) are
//! covered at the Rust level in
//! `crates/dom/elidex-form/src/submit.rs::tests` (`is_form_owner_*`
//! and `is_submit_button_*`).  JS-level coverage of the parser-path
//! `form="id"` attribute scenario is now structurally feasible
//! post-#208 (`FormControlReconciler::handle_insert` attaches
//! `FormControlState` to parser-created form-control entities), but
//! is deferred to slot `#11-form-navigation` (D-33 paired sweep —
//! registered in the D-29 landing memo Defer ledger) so this PR's
//! scope stays on the `submit()` / `requestSubmit()` / `formdata`
//! dispatcher surface.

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

// E-1 records the current VM behavior described above.
#[test]
fn submit_does_not_fire_submit_or_formdata_events() {
    let out = run("var f = document.createElement('form'); \
         var fired = []; \
         f.addEventListener('submit', function() { fired.push('submit'); }); \
         f.addEventListener('formdata', function() { fired.push('formdata'); }); \
         var r = f.submit(); \
         (r === undefined ? 'undef' : 'other') + '|' + fired.join(',');");
    assert_eq!(out, "undef|");
}

// E-2 — With no argument, HTML §4.10.3 step 2 uses the form as submitter.
// If submission reaches §4.10.22.3 steps 5.5–5.6, the event's submitter
// is null. The VM reaches those steps even for this disconnected form.
#[test]
fn request_submit_no_submitter_fires_submit_then_formdata() {
    let out = run("var f = document.createElement('form'); \
         var trace = []; \
         f.addEventListener('submit', function(e) { \
             trace.push('submit/' + (e.submitter === null ? 'null' : 'other')); \
         }); \
         f.addEventListener('formdata', function(e) { \
             trace.push('formdata/' + (e.formData instanceof FormData ? 'fd' : 'other')); \
         }); \
         var r = f.requestSubmit(); \
         (r === undefined ? 'undef' : 'other') + '|' + trace.join(',');");
    assert_eq!(out, "undef|submit/null,formdata/fd");
}

// E-3 — This Auto button has no command or commandfor and its parent is
// a form, so it qualifies as a submit button (HTML §4.10.6). The VM
// skips the navigation check and exposes that same button on the event
// (§4.10.22.3 steps 5.5–5.6).
#[test]
fn request_submit_with_valid_submitter_propagates_to_event() {
    let out = run("var f = document.createElement('form'); \
         var b = document.createElement('button'); \
         f.appendChild(b); \
         var got = ''; \
         f.addEventListener('submit', function(e) { \
             got = (e.submitter === b) ? 'same' : 'other'; \
         }); \
         f.requestSubmit(b); \
         got;");
    assert_eq!(out, "same");
}

// E-4 — requestSubmit(otherFormButton) → NotFoundError per
// §4.10.3, requestSubmit step 1.2.  Tree-ancestor of `btn` is form `b`, not `a`,
// and the button has no `form` IDREF — both ownership paths fail.
#[test]
fn request_submit_wrong_form_throws_not_found_error() {
    let out = run("var a = document.createElement('form'); \
         var b = document.createElement('form'); \
         var btn = document.createElement('button'); \
         b.appendChild(btn); \
         try { a.requestSubmit(btn); 'no-throw'; } \
         catch (e) { e.name === 'NotFoundError' ? 'ok' : ('other:' + e.name); }");
    assert_eq!(out, "ok");
}

// E-5 — The VM reaches submit despite the disconnected form. Canceling
// it returns at HTML §4.10.22.3 step 5.8, before entry-list construction
// at step 7 could fire formdata (§4.10.22.4 step 7).
#[test]
fn request_submit_prevent_default_suppresses_formdata() {
    let out = run("var f = document.createElement('form'); \
         var fired = []; \
         f.addEventListener('submit', function(e) { \
             fired.push('submit'); \
             e.preventDefault(); \
         }); \
         f.addEventListener('formdata', function() { fired.push('formdata'); }); \
         var r = f.requestSubmit(); \
         (r === undefined ? 'undef' : 'other') + '|' + fired.join(',');");
    assert_eq!(out, "undef|submit");
}

// E-6 — The VM reaches entry-list construction despite the disconnected
// form. The listener reads q=hello from the event's FormData (HTML
// §4.10.22.4 steps 6–7).
#[test]
fn formdata_event_carries_populated_entries() {
    let out = run("var f = document.createElement('form'); \
         var i = document.createElement('input'); \
         i.name = 'q'; \
         i.value = 'hello'; \
         f.appendChild(i); \
         var entries = []; \
         f.addEventListener('formdata', function(e) { \
             e.formData.forEach(function(v, k) { entries.push(k + '=' + v); }); \
         }); \
         f.requestSubmit(); \
         entries.join('&');");
    assert_eq!(out, "q=hello");
}

// E-7 — Like the requestSubmit fixture above, this input is a direct
// child of the form. Both exercise ordinary collection without a datalist
// ancestor (HTML §4.10.22.4 step 5.1, #11-form-entry-datalist-ancestor).
#[test]
fn new_form_data_with_form_populates_entries() {
    let out = run("var f = document.createElement('form'); \
         var i = document.createElement('input'); \
         i.name = 'q'; \
         i.value = 'world'; \
         f.appendChild(i); \
         var fd = new FormData(f); \
         var entries = []; \
         fd.forEach(function(v, k) { entries.push(k + '=' + v); }); \
         entries.join('&');");
    assert_eq!(out, "q=world");
}

// E-8 — requestSubmit(non-submit-button) → TypeError per HTML
// §4.10.3, requestSubmit step 1.1.  `<div>` passes `entity_from_this` (it has a
// HostObject wrapper) but fails `is_submit_button` because it has
// no `FormControlState`.
#[test]
fn request_submit_non_submit_button_throws_type_error() {
    let out = run("var f = document.createElement('form'); \
         var d = document.createElement('div'); \
         try { f.requestSubmit(d); 'no-throw'; } \
         catch (e) { e instanceof TypeError ? 'ok' : ('other:' + e.name); }");
    assert_eq!(out, "ok");
}

// E-9 — The input is in the form, but the form is disconnected. It cannot
// navigate (HTML §4.6.5), so §4.10.22.3 step 1 should return before any
// invalid event or reporting. The VM omits step 1 (#11-form-navigation).
// It therefore reaches step 5.4, where a negative validation result
// aborts submission before submit and formdata. The trace records the
// VM's invalid event on the empty required input.
#[test]
fn request_submit_invalid_form_skips_submit_and_fires_invalid() {
    let out = run("var f = document.createElement('form'); \
         var i = document.createElement('input'); \
         i.name = 'q'; i.required = true; \
         f.appendChild(i); \
         var trace = []; \
         i.addEventListener('invalid', function() { trace.push('invalid'); }); \
         f.addEventListener('submit', function() { trace.push('submit'); }); \
         f.addEventListener('formdata', function() { trace.push('formdata'); }); \
         f.requestSubmit(); \
         trace.join(',');");
    assert_eq!(out, "invalid");
}

// E-10 — After skipping the navigation check, the VM sees novalidate
// on the form and bypasses validation (HTML §§4.10.19.6 and 4.10.22.3
// step 5.4). No button is passed, so the submitter.formNoValidate
// branch is untested here (#11-form-requestsubmit-submitter-entry).
#[test]
fn request_submit_novalidate_skips_validation() {
    let out = run("var f = document.createElement('form'); \
         f.noValidate = true; \
         var i = document.createElement('input'); \
         i.name = 'q'; i.required = true; \
         f.appendChild(i); \
         var trace = []; \
         i.addEventListener('invalid', function() { trace.push('invalid'); }); \
         f.addEventListener('submit', function() { trace.push('submit'); }); \
         f.addEventListener('formdata', function() { trace.push('formdata'); }); \
         f.requestSubmit(); \
         trace.join(',');");
    assert_eq!(out, "submit,formdata");
}

// HTML §4.10.3 requestSubmit steps 1.1–1.2. Use connected forms here.
#[test]
fn auto_button_request_submit_checks_type_before_owner() {
    let out = run(r"
        var f = document.createElement('form'), other = document.createElement('form');
        var b = document.createElement('button'), seen = [];
        document.body.appendChild(f);
        document.body.appendChild(other);
        other.appendChild(b);
        function observe(e) { seen.push('submit'); e.preventDefault(); }
        f.addEventListener('submit', observe);
        other.addEventListener('submit', observe);
        b.setAttribute('command', '');
        try { f.requestSubmit(b); } catch (e) { seen.push(e instanceof TypeError); }
        b.removeAttribute('command');
        try { f.requestSubmit(b); } catch (e) { seen.push(e.name); }
        other.requestSubmit(b);
        seen.join(',');
    ");
    assert_eq!(out, "true,NotFoundError,submit");
}
