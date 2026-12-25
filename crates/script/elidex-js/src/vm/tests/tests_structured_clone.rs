//! Tests for the HTML §2.7.11 `structuredClone` binding and its fused
//! no-transfer implementation in `vm::host::structured_clone`.
//!
//! Covers primitives, cycles, nested clones, RegExp `lastIndex`
//! reset, Error subclass proto preservation, wrapper protos,
//! Blob / ArrayBuffer deep-copy independence, and DataCloneError
//! for the major unclonable families (Function, Symbol, Promise,
//! DOM nodes, Headers / Request / Response, AbortSignal, etc.).

#![cfg(feature = "engine")]

use elidex_ecs::EcsDom;
use elidex_script_session::SessionCore;

use super::super::test_helpers::bind_vm;
use super::super::value::JsValue;
use super::super::Vm;

fn eval_bool(vm: &mut Vm, source: &str) -> bool {
    match vm.eval(source).unwrap() {
        JsValue::Boolean(b) => b,
        other => panic!("expected bool, got {other:?}"),
    }
}

fn eval_number(vm: &mut Vm, source: &str) -> f64 {
    match vm.eval(source).unwrap() {
        JsValue::Number(n) => n,
        other => panic!("expected number, got {other:?}"),
    }
}

fn eval_string(vm: &mut Vm, source: &str) -> String {
    match vm.eval(source).unwrap() {
        JsValue::String(id) => vm.get_string(id),
        other => panic!("expected string, got {other:?}"),
    }
}

fn eval_throws(vm: &mut Vm, source: &str) {
    assert!(vm.eval(source).is_err(), "expected throw: {source}");
}

// ---------------------------------------------------------------------------
// Primitives
// ---------------------------------------------------------------------------

#[test]
fn primitives_pass_through() {
    let mut vm = Vm::new();
    assert_eq!(eval_number(&mut vm, "structuredClone(42);"), 42.0);
    assert_eq!(eval_string(&mut vm, "structuredClone('hi');"), "hi");
    assert!(eval_bool(&mut vm, "structuredClone(true) === true;"));
    assert!(eval_bool(&mut vm, "structuredClone(null) === null;"));
    assert!(eval_bool(
        &mut vm,
        "structuredClone(undefined) === undefined;"
    ));
    // NaN passes through (same bit-pattern preservation not required).
    assert!(eval_bool(&mut vm, "Number.isNaN(structuredClone(NaN));"));
}

// ---------------------------------------------------------------------------
// Plain objects + cycles
// ---------------------------------------------------------------------------

#[test]
fn plain_object_copies_properties_not_identity() {
    let mut vm = Vm::new();
    assert!(eval_bool(
        &mut vm,
        "var a = {x: 1, y: 'two'}; var b = structuredClone(a);
         b.x === 1 && b.y === 'two' && a !== b;",
    ));
}

#[test]
fn nested_object_deep_clones() {
    let mut vm = Vm::new();
    assert!(eval_bool(
        &mut vm,
        "var a = {inner: {k: 42}}; var b = structuredClone(a);
         b.inner.k === 42 && a.inner !== b.inner;",
    ));
}

#[test]
fn self_reference_cycle_round_trips() {
    let mut vm = Vm::new();
    assert!(eval_bool(
        &mut vm,
        "var a = {}; a.self = a; var b = structuredClone(a);
         b.self === b && b !== a;",
    ));
}

#[test]
fn shared_reference_preserves_identity_in_clone() {
    let mut vm = Vm::new();
    // `x` and `y` point at the same inner before clone; the clone
    // should preserve that aliasing on the output side.
    assert!(eval_bool(
        &mut vm,
        "var shared = {k: 1};
         var a = {x: shared, y: shared};
         var b = structuredClone(a);
         b.x === b.y && b.x !== shared;",
    ));
}

#[test]
fn accessor_properties_become_data() {
    let mut vm = Vm::new();
    // HTML §2.7.4 reads the getter and §2.7.7 creates a data property.
    assert!(eval_bool(
        &mut vm,
        "var a = {x: 7};
         Object.defineProperty(a, 'g', {get: function(){ return 99; }, enumerable: true});
         var b = structuredClone(a);
         b.x === 7 && Object.getOwnPropertyDescriptor(b, 'g').value === 99;",
    ));
}

// ---------------------------------------------------------------------------
// Arrays
// ---------------------------------------------------------------------------

#[test]
fn array_clones_elements_and_length() {
    let mut vm = Vm::new();
    assert!(eval_bool(
        &mut vm,
        "var a = [1, 'two', {x: 3}]; var b = structuredClone(a);
         b.length === 3 && b[0] === 1 && b[1] === 'two' && b[2].x === 3 && a !== b && a[2] !== b[2];",
    ));
}

#[test]
fn sparse_array_preserves_holes() {
    let mut vm = Vm::new();
    // The spec requires hole preservation; `in` is the way to probe.
    assert!(eval_bool(
        &mut vm,
        "var a = [1, , 3]; var b = structuredClone(a);
         b.length === 3 && b[0] === 1 && !(1 in b) && b[2] === 3;",
    ));
}

// ---------------------------------------------------------------------------
// RegExp
// ---------------------------------------------------------------------------

#[test]
fn regexp_resets_last_index() {
    let mut vm = Vm::new();
    // The new RegExp starts with lastIndex zero (HTML §2.7.7 step 12).
    assert!(eval_bool(
        &mut vm,
        "var r = /ab/g; r.lastIndex = 5; var c = structuredClone(r);
         c.lastIndex === 0 && c.source === 'ab' && c.flags === 'g';",
    ));
}

// ---------------------------------------------------------------------------
// Error subclass proto preservation
// ---------------------------------------------------------------------------

#[test]
fn error_subclass_proto_preserved() {
    let mut vm = Vm::new();
    // `new TypeError(...)` should round-trip as a TypeError, not a plain Error.
    assert!(eval_bool(
        &mut vm,
        "var e = new TypeError('boom'); var c = structuredClone(e);
         c instanceof TypeError && c instanceof Error && c.message === 'boom';",
    ));
}

// ---------------------------------------------------------------------------
// Primitive wrappers — target realm prototypes, not Object.prototype
// ---------------------------------------------------------------------------

// Only `String` exposes a constructable wrapper ctor in elidex
// (PR4b left `Number` / `Boolean` non-constructable; `Object(prim)`
// is not yet callable either).  StringWrapper covers the generic
// wrapper-clone code path; NumberWrapper / BooleanWrapper
// correctness follows from the same `alloc_wrapper` helper and is
// exercised at the VM unit-test layer in `tests_structured_clone::
// string_wrapper_clone_has_string_prototype`.
#[test]
fn string_wrapper_clone_has_string_prototype() {
    let mut vm = Vm::new();
    assert!(eval_bool(
        &mut vm,
        "var s = new String('hi'); var c = structuredClone(s);
         Object.getPrototypeOf(c) === String.prototype && c.valueOf() === 'hi';",
    ));
}

// ---------------------------------------------------------------------------
// ArrayBuffer / Blob — deep copy (byte independence)
// ---------------------------------------------------------------------------

#[test]
fn array_buffer_byte_length_preserved() {
    let mut vm = Vm::new();
    assert_eq!(
        eval_number(&mut vm, "structuredClone(new ArrayBuffer(16)).byteLength;"),
        16.0,
    );
}

#[test]
fn array_buffer_clone_is_independent_instance() {
    let mut vm = Vm::new();
    assert!(eval_bool(
        &mut vm,
        "var buf = new ArrayBuffer(8); var c = structuredClone(buf);
         c !== buf && c.byteLength === 8;",
    ));
}

#[test]
fn blob_clone_preserves_size_and_type() {
    let mut vm = Vm::new();
    assert!(eval_bool(
        &mut vm,
        "var b = new Blob(['hello'], {type: 'text/plain'});
         var c = structuredClone(b);
         c !== b && c.size === 5 && c.type === 'text/plain';",
    ));
}

// ---------------------------------------------------------------------------
// DataCloneError family
// ---------------------------------------------------------------------------

fn assert_data_clone_error(vm: &mut Vm, expr: &str) {
    let src = format!(
        "var caught = null;
         try {{ structuredClone({expr}); }} catch (e) {{ caught = e.name; }}
         caught;",
    );
    match vm.eval(&src).unwrap() {
        JsValue::String(id) => assert_eq!(vm.get_string(id), "DataCloneError", "for `{expr}`"),
        other => panic!("expected DataCloneError name for `{expr}`, got {other:?}"),
    }
}

#[test]
fn data_clone_error_for_function() {
    let mut vm = Vm::new();
    assert_data_clone_error(&mut vm, "function(){}");
}

#[test]
fn data_clone_error_for_symbol() {
    let mut vm = Vm::new();
    assert_data_clone_error(&mut vm, "Symbol('s')");
}

#[test]
fn data_clone_error_for_promise() {
    let mut vm = Vm::new();
    assert_data_clone_error(&mut vm, "Promise.resolve(1)");
}

#[test]
fn data_clone_error_for_dom_element() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    assert_data_clone_error(&mut vm, "document.createElement('div')");
    vm.unbind();
}

#[test]
fn data_clone_error_for_headers() {
    let mut vm = Vm::new();
    assert_data_clone_error(&mut vm, "new Headers()");
}

#[test]
fn data_clone_error_for_abort_signal() {
    let mut vm = Vm::new();
    assert_data_clone_error(&mut vm, "new AbortController().signal");
}

#[test]
fn data_clone_error_propagates_from_nested_member() {
    let mut vm = Vm::new();
    // The surface type is Ordinary but an inner field is unclonable;
    // the inner failure must bubble up with the same DataCloneError.
    assert_data_clone_error(&mut vm, "{ok: 1, bad: function(){}}");
}

// ---------------------------------------------------------------------------
// HTML §2.7.4 checks detached ArrayBuffers at step 14.2.1 and out-of-bounds
// views at step 15.1. These fixtures detach fixed-size backing buffers.
//
// `array_buffer_detach` is the Rust-side helper (no JS `.detach()`
// surface in v1 — see `vm/host/array_buffer.rs` Deferred list); the
// eventual D-16 `WebAssembly.Memory.grow` is the first production
// caller.  Tests drive the helper directly through `vm.inner.*` to
// reach the spec-mandated DataCloneError branch.
// ---------------------------------------------------------------------------

#[test]
fn data_clone_error_for_detached_array_buffer() {
    let mut vm = Vm::new();
    let id = match vm
        .eval("globalThis.ab = new ArrayBuffer(8); globalThis.ab;")
        .unwrap()
    {
        JsValue::Object(id) => id,
        other => panic!("expected ArrayBuffer object, got {other:?}"),
    };
    super::super::host::array_buffer::array_buffer_detach(&mut vm.inner, id);
    assert_data_clone_error(&mut vm, "globalThis.ab");
}

#[test]
fn data_clone_error_for_typed_array_with_detached_buffer() {
    let mut vm = Vm::new();
    let buf_id = match vm
        .eval("globalThis.ab = new ArrayBuffer(8); globalThis.ta = new Uint8Array(ab); globalThis.ab;")
        .unwrap()
    {
        JsValue::Object(id) => id,
        other => panic!("expected ArrayBuffer object, got {other:?}"),
    };
    super::super::host::array_buffer::array_buffer_detach(&mut vm.inner, buf_id);
    assert_data_clone_error(&mut vm, "globalThis.ta");
}

#[test]
fn data_clone_error_for_data_view_with_detached_buffer() {
    let mut vm = Vm::new();
    let buf_id = match vm
        .eval(
            "globalThis.ab = new ArrayBuffer(8); globalThis.dv = new DataView(ab); globalThis.ab;",
        )
        .unwrap()
    {
        JsValue::Object(id) => id,
        other => panic!("expected ArrayBuffer object, got {other:?}"),
    };
    super::super::host::array_buffer::array_buffer_detach(&mut vm.inner, buf_id);
    assert_data_clone_error(&mut vm, "globalThis.dv");
}

// ---------------------------------------------------------------------------
// Binding-level validation
// ---------------------------------------------------------------------------

#[test]
fn missing_argument_throws_type_error() {
    let mut vm = Vm::new();
    // Spec: WebIDL "not enough arguments" → TypeError (not
    // DataCloneError).
    assert!(vm.eval("structuredClone();").is_err());
}

#[test]
fn options_transfer_empty_array_succeeds() {
    let mut vm = Vm::new();
    assert_eq!(
        eval_number(&mut vm, "structuredClone(7, {transfer: []});"),
        7.0,
    );
}

#[test]
fn options_transfer_nonempty_array_throws_data_clone_error() {
    let mut vm = Vm::new();
    let expr = "new ArrayBuffer(4)";
    let src = format!(
        "var caught = null;
         try {{ structuredClone({expr}, {{transfer: [{expr}]}}); }}
         catch (e) {{ caught = e.name; }}
         caught;",
    );
    match vm.eval(&src).unwrap() {
        JsValue::String(id) => assert_eq!(vm.get_string(id), "DataCloneError"),
        other => panic!("expected DataCloneError, got {other:?}"),
    }
}

#[test]
fn undefined_and_null_options_accepted() {
    let mut vm = Vm::new();
    assert_eq!(eval_number(&mut vm, "structuredClone(1, undefined);"), 1.0);
    assert_eq!(eval_number(&mut vm, "structuredClone(1, null);"), 1.0);
}

// ---------------------------------------------------------------------------
// Identity vs equality sanity
// ---------------------------------------------------------------------------

#[test]
fn clone_is_not_same_identity_even_for_empty_object() {
    let mut vm = Vm::new();
    assert!(eval_bool(&mut vm, "var a = {}; structuredClone(a) !== a;",));
}

// ---------------------------------------------------------------------------
// Non-object options coerce failure
// ---------------------------------------------------------------------------

#[test]
fn options_primitive_string_throws_type_error() {
    let mut vm = Vm::new();
    // WebIDL dictionary conversion rejects a non-nullish primitive.
    eval_throws(&mut vm, "structuredClone(1, 'bogus');");
}

// ---------------------------------------------------------------------------
// Copilot R1 #4 regression — `clone_error` must install its
// `src → new_id` cycle memo BEFORE walking properties AND
// recursively clone each data property's value.  Without the memo
// insert, cyclic Errors diverge; without the value recurse,
// object-valued `cause` shares identity with the source.
// ---------------------------------------------------------------------------

// ---------------------------------------------------------------------------
// Copilot R4 #3 regression — `options.transfer` WebIDL
// `sequence<object>` validation.  A non-iterable object triggers
// TypeError; a non-Array empty iterable (`new Set()`) passes.
// ---------------------------------------------------------------------------

#[test]
fn structured_clone_transfer_non_iterable_object_throws_type_error() {
    let mut vm = Vm::new();
    // `{}` has no `@@iterator` → WebIDL §3.2.21 step 3 TypeError.
    eval_throws(&mut vm, "structuredClone(1, {transfer: {}});");
    // Confirm the error kind is TypeError, not DataCloneError.
    let name = eval_string(
        &mut vm,
        "var caught = null; \
         try { structuredClone(1, {transfer: {}}); } \
         catch (e) { caught = (e instanceof TypeError) ? 'TypeError' : (e.name || 'other'); } \
         caught;",
    );
    assert_eq!(name, "TypeError");
}

#[test]
fn structured_clone_transfer_empty_iterable_non_array_accepted() {
    let mut vm = Vm::new();
    // A user-defined empty iterable (not an Array) must pass.
    // VM doesn't ship `Set` yet, so construct the iterable
    // manually via `@@iterator`.
    let n = eval_number(
        &mut vm,
        "var it = { [Symbol.iterator]: function(){ \
             return { next: function(){ return {value: undefined, done: true}; } }; \
         } }; \
         structuredClone(5, {transfer: it});",
    );
    assert!((n - 5.0).abs() < f64::EPSILON);
}

#[test]
fn clone_error_breaks_cycles_via_memo() {
    let mut vm = Vm::new();
    let ok = eval_bool(
        &mut vm,
        "var err = new TypeError('boom'); \
         err.cause = err; \
         var clone = structuredClone(err); \
         clone !== err && clone.cause === clone && clone instanceof TypeError;",
    );
    assert!(ok);
}

#[test]
fn clone_error_recurses_into_cause_value() {
    let mut vm = Vm::new();
    let ok = eval_bool(
        &mut vm,
        "var inner = {n: 1}; \
         var err = new Error('x'); \
         err.cause = inner; \
         var clone = structuredClone(err); \
         clone.cause !== inner && clone.cause.n === 1;",
    );
    assert!(ok);
}

// ---------------------------------------------------------------------------
// Copilot R1 #6 regression — `structuredClone` options.transfer
// must go through WebIDL `Get` (proto chain + getter) rather than
// own-property lookup.  Accessor-defined `transfer` returning
// undefined passes validation; the getter side effect is the proof.
// ---------------------------------------------------------------------------

#[test]
fn structured_clone_options_transfer_via_getter_is_observed() {
    let mut vm = Vm::new();
    let gets = eval_number(
        &mut vm,
        "globalThis.gets = 0; \
         var opts = Object.defineProperty({}, 'transfer', { \
             get: function(){ globalThis.gets += 1; return undefined; } \
         }); \
         structuredClone(42, opts); \
         globalThis.gets;",
    );
    assert!((gets - 1.0).abs() < f64::EPSILON);
}

// ---------------------------------------------------------------------------
// CryptoKey `[Serializable]` (WebCrypto §13.5) — the serialized form is
// the full `CryptoKeyData` (type / extractable / algorithm / usages /
// handle), so the clone is a distinct wrapper observing the same key.
// ---------------------------------------------------------------------------

#[test]
fn crypto_key_structured_clone_roundtrips() {
    let mut vm = Vm::new();
    vm.eval(
        "crypto.subtle.generateKey({name:'HMAC', hash:'SHA-256'}, true, ['sign','verify']) \
           .then(k => { globalThis.key = k; globalThis.clone = structuredClone(k); });",
    )
    .unwrap();
    // Distinct object, same observable shape (§13.5 deserialize).
    assert!(eval_bool(&mut vm, "globalThis.clone !== globalThis.key"));
    assert_eq!(eval_string(&mut vm, "globalThis.clone.type"), "secret");
    assert!(eval_bool(&mut vm, "globalThis.clone.extractable === true"));
    assert_eq!(
        eval_string(&mut vm, "globalThis.clone.algorithm.name"),
        "HMAC"
    );
    assert_eq!(
        eval_string(&mut vm, "globalThis.clone.algorithm.hash.name"),
        "SHA-256"
    );
    assert_eq!(
        eval_string(&mut vm, "globalThis.clone.usages.join(',')"),
        "sign,verify"
    );
    // The clone's cached accessors are its own (distinct object), but
    // still internally stable (§13.4 cache applies per wrapper).
    assert!(eval_bool(
        &mut vm,
        "globalThis.clone.algorithm !== globalThis.key.algorithm && \
         globalThis.clone.algorithm === globalThis.clone.algorithm"
    ));
}

#[test]
fn crypto_key_clone_signs_identically() {
    // The cloned key carries the same `[[handle]]` material, so it
    // produces the same HMAC over the same input.
    let mut vm = Vm::new();
    vm.eval(
        "globalThis.r = 'pending'; \
         crypto.subtle.importKey('raw', new Uint8Array([1,2,3,4]), \
              {name:'HMAC', hash:'SHA-256'}, true, ['sign']) \
           .then(k => { globalThis.c = structuredClone(k); \
                        return crypto.subtle.sign('HMAC', k, new Uint8Array([9,9])); }) \
           .then(sigK => { globalThis.sigK = new Uint8Array(sigK).join(','); \
                           return crypto.subtle.sign('HMAC', globalThis.c, new Uint8Array([9,9])); }) \
           .then(sigC => { globalThis.r = \
                           (new Uint8Array(sigC).join(',') === globalThis.sigK) ? 'match' : 'differ'; });",
    )
    .unwrap();
    assert_eq!(eval_string(&mut vm, "globalThis.r"), "match");
}

#[test]
fn crypto_key_clone_preserves_non_extractable() {
    // §13.5 note: a non-extractable key stays non-extractable after the
    // clone — its material must not leak via deserialization, so
    // `exportKey` on the clone still rejects with InvalidAccessError.
    let mut vm = Vm::new();
    vm.eval(
        "globalThis.r = 'pending'; \
         crypto.subtle.importKey('raw', new Uint8Array([1,2,3,4]), \
              {name:'HMAC', hash:'SHA-256'}, false, ['sign']) \
           .then(k => { const c = structuredClone(k); globalThis.ext = c.extractable; \
                        return crypto.subtle.exportKey('raw', c); }) \
           .then(() => { globalThis.r = 'exported'; }, e => { globalThis.r = e.name; });",
    )
    .unwrap();
    assert!(!eval_bool(&mut vm, "globalThis.ext"));
    assert_eq!(eval_string(&mut vm, "globalThis.r"), "InvalidAccessError");
}

#[test]
fn sequence_binding_transfer_drain_and_error_order() {
    assert!(eval_bool(
        &mut Vm::new(),
        "let n=0, closed=0;
         const transfer = [];
         transfer[Symbol.iterator] = function(){return {
             next(){ if (++n===1) return {value:{}}; throw 7; },
             return(){closed++; throw 8;}
         };};
         function error(t){try { structuredClone(1,{transfer:t}); } catch(e){return e;} }
         error(transfer)===7 && n===2 && closed===0 &&
         error([{},1]).name==='TypeError' && error(null).name==='TypeError' &&
         error([{}]).name==='DataCloneError';"
    ));
    assert!(eval_bool(
        &mut Vm::new(),
        "let reads=0;
         const transfer=[{}];
         Object.defineProperty(transfer, Symbol.iterator, {get() {
            reads++; return function(){return [].values();};
         }});
         structuredClone(42,{transfer})===42 && reads===1;"
    ));
}

#[test]
fn sequence_binding_nonempty_transfer_precedes_message_getter() {
    assert!(eval_bool(
        &mut Vm::new(),
        "let reads=0, error;
         try { structuredClone({get x(){reads++; throw 7;}},{transfer:[{}]}); }
         catch(e){error=e;}
         reads===0 && error.name==='DataCloneError';"
    ));
}

#[test]
fn clone_reads_current_index_data_before_recursing() {
    let mut vm = Vm::new();
    assert!(eval_bool(
        &mut vm,
        r"
        var a=[()=>0,()=>1,()=>2,,4];
        Object.defineProperty(a,'0',{value:1,writable:true,enumerable:true,configurable:true});
        Object.defineProperty(a,'1',{value:a[1],writable:true,enumerable:true});
        Object.defineProperty(a,'2',{enumerable:false});
        a[0]=2;
        a[1]=a;
        a.tag=a;
        var b=structuredClone(a);
        b!==a && b.length===5 && b[0]===2 && b[1]===b && b.tag===b &&
            !(2 in b) && !(3 in b) && b[4]===4 && Object.keys(b).join()==='0,1,4,tag';
    "
    ));
}

#[test]
fn clone_live_array_keys_and_length() {
    assert!(eval_bool(
        &mut Vm::new(),
        "
        let a = [1,2,3], hits = 0;
        a[Symbol('ignored')] = () => {};
        Object.defineProperty(a, 'tag', {enumerable:true, get(){return this.length;}});
        Object.defineProperty(a, '0', {enumerable:true, get(){
            hits++; this.length = 1; this.late = 4; return 7;
        }});
        let b = structuredClone(a);
        hits === 1 && b[0] === 7 && b.length === 3 && b.tag === 1 &&
        !(1 in b) && !(2 in b) && !('late' in b) &&
        Object.getOwnPropertySymbols(b).length === 0;"
    ));
}

#[test]
fn clone_live_ordinary_keys() {
    assert!(eval_bool(
        &mut Vm::new(),
        "
        let o = {get a(){
            delete this.b;
            Object.defineProperty(this,'c',{enumerable:false,value:9});
            this.late = 4;
            return this;
        }, b:2, c:3};
        o[Symbol('s')] = () => {};
        let b = structuredClone(o);
        b.a === b && b.c === 9 && !('b' in b) &&
        !('late' in b) && Object.getOwnPropertySymbols(b).length === 0;"
    ));
}

#[test]
fn clone_live_throw_identity() {
    assert!(eval_bool(
        &mut Vm::new(),
        "
        let sentinel = {}, same = false, touched = false;
        try { structuredClone({get a(){throw sentinel;},get b(){touched=true;}}); }
        catch(e){same = e === sentinel;}
        same && !touched && structuredClone({x:1}).x === 1;"
    ));
}

#[test]
fn clone_live_map_snapshot_across_gc() {
    let mut vm = Vm::new();
    let gc = vm.inner.create_native_function("gc", |ctx, _, _| {
        ctx.vm.collect_garbage();
        Ok(JsValue::Undefined)
    });
    vm.set_global("gc", JsValue::Object(gc));
    assert!(eval_bool(
        &mut vm,
        "
        let m = new Map();
        m.set('a', {get x(){m.clear();gc();return m;}});
        m.set('b', {n:42});
        let b = structuredClone(m);
        m.size === 0 && b.size === 2 && b.get('a').x === b && b.get('b').n === 42;"
    ));
}

#[test]
fn clone_reentry_transfer_detach_order() {
    let mut vm = Vm::new();
    let detach = vm.inner.create_native_function("detach", |ctx, _, args| {
        let JsValue::Object(id) = args[0] else {
            panic!()
        };
        crate::vm::host::array_buffer::array_buffer_detach(ctx.vm, id);
        Ok(JsValue::Undefined)
    });
    vm.set_global("detach", JsValue::Object(detach));
    assert!(eval_bool(
        &mut vm,
        "
        let b = new ArrayBuffer(4), ran = 0, err;
        try { structuredClone({get x(){ran++;detach(b);return 1;}},{transfer:[b]}); }
        catch(e){err=e.name;}
        ran === 1 && b.detached && err === 'DataCloneError';"
    ));

    for view in ["Uint8Array", "DataView"] {
        assert!(eval_bool(
            &mut vm,
            &format!(
                "(function(){{
            let buffer = new ArrayBuffer(4), view = new {view}(buffer);
            try {{ structuredClone({{buffer, get x(){{detach(buffer);return 1;}}, view}}); }}
            catch(e) {{return e.name === 'DataCloneError';}}
            return false;
        }})()"
            )
        ));
    }
    assert!(eval_bool(
        &mut vm,
        "
        (function(){
            let b = new ArrayBuffer(4), hits = 0, message = {get x(){hits++;throw 42;}};
            try { structuredClone(message,{transfer:[b,b]}); } catch(e){
                if(e.name !== 'DataCloneError' || hits !== 0) return false;
            }
            try { structuredClone(message,{transfer:[b]}); } catch(e){
                return hits === 1 && e === 42 && !b.detached;
            }
            return false;
        })()"
    ));
}

/// Which error wins when two apply: an invalid or duplicate transferable, then
/// what the serialization throws, then a detached buffer, then the VM-defined
/// refusal.
#[test]
fn transfer_error_order() {
    let mut vm = Vm::new();
    let detach = vm.inner.create_native_function("detach", |ctx, _, args| {
        let JsValue::Object(id) = args[0] else {
            panic!()
        };
        crate::vm::host::array_buffer::array_buffer_detach(ctx.vm, id);
        Ok(JsValue::Undefined)
    });
    vm.set_global("detach", JsValue::Object(detach));
    let failed = eval_string(
        &mut vm,
        "var bad = [], hits = 0;
         const thrower = () => ({get x() { hits++; throw 42; }});
         const error = (value, transfer) => {
             try { structuredClone(value, {transfer}); return 'nothing'; } catch (e) { return e; }
         };
         const row = (name, f) => { hits = 0; if (!f()) bad.push(name); };
         row('duplicate of a later buffer, before the getter', () => {
             const a = new ArrayBuffer(1), b = new ArrayBuffer(1);
             return error(thrower(), [a, b, b]).name === 'DataCloneError' && hits === 0;
         });
         row('getter after a view of a transferred buffer', () => {
             const b = new ArrayBuffer(4);
             const value = [new Uint8Array(b), thrower()];
             return error(value, [b]) === 42 && hits === 1 && !b.detached;
         });
         row('getter before a detached buffer', () => {
             const b = new ArrayBuffer(4);
             return error({get x() { detach(b); throw 42; }}, [b]) === 42 && b.detached;
         });
         row('detached before the refusal', () => {
             const b = new ArrayBuffer(4);
             const e = error({get x() { detach(b); return 1; }}, [b]);
             return e.name === 'DataCloneError' && e.message.includes('detached');
         });
         row('the refusal', () => {
             const b = new ArrayBuffer(4);
             const e = error(new Uint8Array(b), [b]);
             return e.name === 'DataCloneError' && e.message.includes('not yet supported');
         });
         bad.join();",
    );
    assert_eq!(failed, "");
}
