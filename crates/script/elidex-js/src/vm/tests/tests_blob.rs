//! `Blob` tests (File API §3, minimal Phase 2 form).
//!
//! Covers ctor (parts / options), `size` + `type` IDL attrs,
//! `slice` (range + type override), and the Promise-returning
//! body reads (`text()` / `arrayBuffer()`).

#![cfg(feature = "engine")]

use super::super::value::JsValue;
use super::super::Vm;

fn eval_bool(vm: &mut Vm, source: &str) -> bool {
    match vm.eval(source).unwrap() {
        JsValue::Boolean(b) => b,
        other => panic!("expected bool, got {other:?}"),
    }
}

fn eval_string(vm: &mut Vm, source: &str) -> String {
    match vm.eval(source).unwrap() {
        JsValue::String(id) => vm.get_string(id),
        other => panic!("expected string, got {other:?}"),
    }
}

fn eval_number(vm: &mut Vm, source: &str) -> f64 {
    match vm.eval(source).unwrap() {
        JsValue::Number(n) => n,
        other => panic!("expected number, got {other:?}"),
    }
}

fn eval_global_string(source: &str, name: &str) -> String {
    let mut vm = Vm::new();
    vm.eval(source).unwrap();
    match vm.get_global(name) {
        Some(JsValue::String(id)) => vm.get_string(id),
        other => panic!("expected global {name} to be a string, got {other:?}"),
    }
}

fn eval_global_number(source: &str, name: &str) -> f64 {
    let mut vm = Vm::new();
    vm.eval(source).unwrap();
    match vm.get_global(name) {
        Some(JsValue::Number(n)) => n,
        other => panic!("expected global {name} to be a number, got {other:?}"),
    }
}

#[test]
fn ctor_empty_size_zero() {
    let mut vm = Vm::new();
    assert_eq!(eval_number(&mut vm, "new Blob().size;"), 0.0);
}

#[test]
fn ctor_from_string_parts_concatenates() {
    let mut vm = Vm::new();
    // "hi" (2) + " " (1) + "world" (5) = 8 bytes.
    assert_eq!(
        eval_number(&mut vm, "new Blob(['hi', ' ', 'world']).size;"),
        8.0
    );
}

#[test]
fn ctor_options_type_lowercased() {
    let mut vm = Vm::new();
    assert_eq!(
        eval_string(&mut vm, "new Blob(['x'], {type: 'Text/Plain'}).type;"),
        "text/plain"
    );
}

#[test]
fn ctor_missing_type_defaults_to_empty_string() {
    let mut vm = Vm::new();
    assert_eq!(eval_string(&mut vm, "new Blob(['x']).type;"), "");
}

#[test]
fn blob_slice_returns_new_blob() {
    let mut vm = Vm::new();
    assert_eq!(
        eval_number(&mut vm, "new Blob(['hello world']).slice(0, 5).size;"),
        5.0
    );
}

#[test]
fn blob_slice_content_type_override() {
    let mut vm = Vm::new();
    assert_eq!(
        eval_string(
            &mut vm,
            "new Blob(['hi'], {type: 'text/plain'}).slice(0, 1, 'Text/Html').type;"
        ),
        "text/html"
    );
}

#[test]
fn blob_text_async_decodes_utf8() {
    assert_eq!(
        eval_global_string(
            "globalThis.r = ''; \
             new Blob(['hello']).text().then(v => { globalThis.r = v; });",
            "r",
        ),
        "hello"
    );
}

#[test]
fn blob_array_buffer_round_trip() {
    assert_eq!(
        eval_global_number(
            "globalThis.size = 0; \
             new Blob(['abcde']).arrayBuffer().then(buf => { globalThis.size = buf.byteLength; });",
            "size",
        ),
        5.0
    );
}

#[test]
fn blob_ctor_requires_new_operator() {
    super::assert_ctor_requires_new("Blob(['x'])", "Blob");
}

#[test]
fn ctor_accepts_custom_iterable_blob_parts() {
    let mut vm = Vm::new();
    // WebIDL `blobParts` is `sequence<BlobPart>` — any iterable is
    // accepted, not only VM Array instances.  Custom
    // `[Symbol.iterator]` yielding two strings → Blob contains
    // their concatenated UTF-8 bytes (R21.1).  Previously this
    // threw TypeError.
    assert_eq!(
        eval_number(
            &mut vm,
            "var src = { [Symbol.iterator]() { \
                 var parts = ['hi', ' there']; \
                 var i = 0; \
                 return { next() { \
                     return i < parts.length \
                         ? { value: parts[i++], done: false } \
                         : { value: undefined, done: true }; \
                 } }; \
             } }; \
             new Blob(src).size;"
        ),
        8.0
    );
}

#[test]
fn ctor_rejects_non_iterable_blob_parts() {
    let mut vm = Vm::new();
    // A plain number has no `@@iterator` and fails WebIDL sequence
    // conversion with TypeError (R21.1).  Contrasts with `new Blob()`
    // (no args, empty Blob) and `new Blob([])` (empty iterable).
    assert!(eval_bool(
        &mut vm,
        "var r = false; try { new Blob(42); } \
         catch (e) { r = e instanceof TypeError; } r;"
    ));
}

#[test]
fn ctor_rejects_string_primitive_blob_parts() {
    let mut vm = Vm::new();
    // WebIDL §3.2.21 step 1: a string primitive is NOT an Object, so the
    // `sequence<BlobPart>` conversion throws a TypeError *before* the string
    // can be iterated per code point.  `new Blob('abc')` must reject — it
    // must NOT silently build a 3-byte "abc" Blob from the characters
    // (this is the cross-cutting reason the shared converter
    // gained step 1 over PR201's step-1-less behaviour).
    assert!(eval_bool(
        &mut vm,
        "var r = false; try { new Blob('abc'); } \
         catch (e) { r = e instanceof TypeError; } r;"
    ));
}

#[test]
fn ctor_honours_array_iterator_override() {
    // WebIDL §3.2.21 step 2 reads the iterator method, including an
    // Array instance's override.
    let mut vm = Vm::new();
    assert_eq!(
        eval_number(
            &mut vm,
            "var arr = ['a', 'b', 'c']; \
             arr[Symbol.iterator] = function() { \
                 var done = false; \
                 return { next: function() { \
                     if (done) return { value: undefined, done: true }; \
                     done = true; \
                     return { value: 'xy', done: false }; \
                 } }; \
             }; \
             new Blob(arr).size;"
        ),
        2.0
    );
}

#[test]
fn ctor_blob_parts_conversion_error_propagates_without_close() {
    let mut vm = Vm::new();
    // Web IDL §3.2.21.1 step 3.3 propagates the Symbol conversion error.
    assert!(eval_bool(
        &mut vm,
        "globalThis.returnCalled = false; \
         var src = { [Symbol.iterator]() { \
             var step = 0; \
             return { \
                 next() { \
                     step++; \
                     if (step === 1) return { value: 'a', done: false }; \
                     return { value: Symbol('x'), done: false }; \
                 }, \
                 return() { \
                     globalThis.returnCalled = true; \
                     return { value: undefined, done: true }; \
                 } \
             }; \
         } }; \
         var threw = false; \
         try { new Blob(src); } \
         catch (e) { threw = e instanceof TypeError; } \
         threw && !globalThis.returnCalled;"
    ));
}

#[test]
fn ctor_converts_parts_before_options() {
    let mut vm = Vm::new();
    assert_eq!(
        eval_string(
            &mut vm,
            r#"
        var log = [];
        new Blob([{toString(){log.push("part");return "x";}}], {
            get type(){log.push("type");return "";},
            get endings(){log.push("endings");return "native";}
        });
        log.join(",");
    "#
        ),
        "part,endings,type"
    );
}

#[test]
fn ctor_copies_view_after_options() {
    assert_eq!(
        eval_global_string(
            r#"
        var view = new Uint8Array([65]);
        var b = new Blob([view], {get type(){view[0]=66;return "";}});
        b.text().then(s=>{globalThis.result=s;});
    "#,
            "result"
        ),
        "B"
    );
}

#[test]
fn ctor_detach_during_options_leaves_empty_buffer_parts() {
    let mut vm = Vm::new();
    // structuredClone does not support transfer yet. Exercise its detach
    // effect directly from the getter, including a view of the same buffer.
    let detach = vm.inner.create_native_function("detach", |ctx, _, args| {
        let JsValue::Object(id) = args[0] else {
            unreachable!()
        };
        super::super::host::array_buffer::array_buffer_detach(ctx.vm, id);
        Ok(JsValue::Undefined)
    });
    vm.set_global("detach", JsValue::Object(detach));
    assert!(eval_bool(
        &mut vm,
        r#"
        function check(file) {
            const buf = new ArrayBuffer(4);
            const parts = [buf, new Uint8Array(buf), "x"];
            const opts = {get type(){
                detach(buf);
                return "";
            }};
            const result = file ? new File(parts,"x",opts) : new Blob(parts,opts);
            return buf.byteLength===0 && result.size===1;
        }
        check(false) && check(true);
    "#
    ));
}

#[test]
fn conversion_native_endings_are_applied_per_part() {
    for constructor in ["new Blob(parts, opts)", "new File(parts, 'x', opts)"] {
        for endings in ["native", "transparent"] {
            let source = format!(
                r"
                var parts = ['\r', '\n'], opts = {{endings: '{endings}'}};
                {constructor}.text().then(v => {{globalThis.result = v;}});
            "
            );
            let expected = match endings {
                "transparent" => "\r\n",
                _ if cfg!(windows) => "\r\n\r\n",
                _ => "\n\n",
            };
            assert_eq!(eval_global_string(&source, "result"), expected);
        }
    }
}
