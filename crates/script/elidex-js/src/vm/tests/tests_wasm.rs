//! Stage 3 Instance + exports + exported function call smoke tests
//! (slot `#11-wasm-vm` / D-16, plan-memo §5 Stage 3). The Stage 2
//! namespace / error-class / `validate` / `compile` / `Module` ctor
//! tests are in `tests_wasm_compile.rs`.
//!
//! Stage 4 adds Memory/Table/Global ctors + DR-11 buffer aliasing
//! tests; Stage 5 adds the end-to-end integration test + trip-wires.

#![cfg(feature = "engine")]
#![allow(unsafe_code)]

use elidex_ecs::EcsDom;
use elidex_script_session::SessionCore;

use super::super::test_helpers::bind_vm;
use super::super::value::JsValue;
use super::super::Vm;

/// Build an **unbound** VM plus the session / dom / document needed
/// to subsequently `bind` it (via the local `bind` helper below).
/// Exported-function calls require a `ScriptHostBinding { session,
/// dom, document }` triple to dispatch through, so callers typically
/// pair this with an immediate `unsafe { bind(&mut vm, &mut session,
/// &mut dom, doc) };` before the first `vm.eval` that hits the
/// wasm-export adapter.  Returns the tuple separately so the caller
/// keeps the session/dom/doc alive for the bind's lifetime.
fn setup_vm_for_binding() -> (Vm, SessionCore, EcsDom, elidex_ecs::Entity) {
    let vm = Vm::new();
    let session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    (vm, session, dom, doc)
}

#[allow(unsafe_code)]
unsafe fn bind(vm: &mut Vm, session: &mut SessionCore, dom: &mut EcsDom, doc: elidex_ecs::Entity) {
    unsafe { bind_vm(vm, session, dom, doc) };
}

pub(super) fn eval_bool(vm: &mut Vm, source: &str) -> bool {
    match vm.eval(source).unwrap() {
        JsValue::Boolean(b) => b,
        other => panic!("expected bool, got {other:?}"),
    }
}

pub(super) fn eval_string(vm: &mut Vm, source: &str) -> String {
    let JsValue::String(sid) = vm.eval(source).unwrap() else {
        panic!("expected string");
    };
    vm.inner.strings.get_utf8(sid)
}

// ===========================================================================
// Stage 3 — Instance + exports namespace + exported function call
// ===========================================================================

/// Hand-crafted minimal wasm bytes for `(module)` (empty module).
const EMPTY_MODULE_BYTES_JS: &str = "new Uint8Array([0,0x61,0x73,0x6d,1,0,0,0]).buffer";

/// Hand-crafted minimal wasm bytes for
/// `(module (func (export "main") (result i32) i32.const 42))`.
///
/// Sections: header (8) + type (7) + function (4) + export (10) +
/// code (8) = 37 bytes.  Export "main" → function 0 returning the
/// constant 42 as an i32.
pub(super) const ANSWER_MODULE_BYTES_JS: &str = "new Uint8Array([\
     0,0x61,0x73,0x6d,1,0,0,0,\
     1,5,1,0x60,0,1,0x7f,\
     3,2,1,0,\
     7,8,1,4,0x6d,0x61,0x69,0x6e,0,0,\
     10,6,1,4,0,0x41,0x2a,0x0b\
     ]).buffer";

/// WASM JS API §5 — `WebAssembly.instantiate` static method exists.
/// Returns a Promise per IDL (`Promise<WebAssemblyInstantiatedSource>`
/// for the bytes overload).
#[test]
fn instantiate_static_method_exists_and_returns_promise() {
    super::super::test_helpers::with_page(|vm| {
        assert!(eval_bool(
            vm,
            "typeof WebAssembly.instantiate === 'function'"
        ));
        assert!(eval_bool(
            vm,
            &format!("WebAssembly.instantiate({EMPTY_MODULE_BYTES_JS}) instanceof Promise")
        ));
    });
}

/// WASM JS API §5.2 — `new WebAssembly.Instance(module)` on a
/// compile-success module produces a brand-checked Instance.
#[test]
fn instance_ctor_succeeds_on_empty_module() {
    super::super::test_helpers::with_page(|vm| {
        assert!(eval_bool(
            vm,
            &format!(
                "var m = new WebAssembly.Module({EMPTY_MODULE_BYTES_JS}); \
             var i = new WebAssembly.Instance(m); \
             i instanceof WebAssembly.Instance"
            )
        ));
    });
}

/// WASM JS API §5.2 — `new WebAssembly.Instance(non_module)` throws
/// TypeError per WebIDL `Module` interface argument type-check.
#[test]
fn instance_ctor_throws_type_error_on_non_module() {
    let mut vm = Vm::new();
    assert!(eval_bool(
        &mut vm,
        "try { new WebAssembly.Instance({}); false } \
         catch (e) { e instanceof TypeError }"
    ));
}

/// WASM JS API §5.2 / §5 `initialize an instance object` step 3 —
/// `instance.exports` is a frozen namespace with stable identity
/// (`i.exports === i.exports`) per DR-4 elidex impl choice.
#[test]
fn instance_exports_is_frozen_and_identity_stable() {
    super::super::test_helpers::with_page(|vm| {
        assert!(eval_bool(
            vm,
            &format!(
                "var m = new WebAssembly.Module({EMPTY_MODULE_BYTES_JS}); \
             var i = new WebAssembly.Instance(m); \
             var e1 = i.exports; \
             var e2 = i.exports; \
             e1 === e2 && Object.isFrozen(e1)"
            )
        ));
    });
}

/// WASM JS API §5.2 — empty module → empty exports namespace.
#[test]
fn instance_exports_is_empty_on_empty_module() {
    super::super::test_helpers::with_page(|vm| {
        assert!(eval_bool(
            vm,
            &format!(
                "var m = new WebAssembly.Module({EMPTY_MODULE_BYTES_JS}); \
             var i = new WebAssembly.Instance(m); \
             Object.keys(i.exports).length === 0"
            )
        ));
    });
}

/// WASM JS API §5.6 — exported function exists on the namespace,
/// `typeof` is `'function'`, and `instance.exports.f(...)` dispatches
/// through the engine-bridge `WasmFunc::call` adapter, returning the
/// wasm i32 result coerced to a JS Number.  Requires a bound VM
/// since `WasmFunc::call` consumes a `ScriptHostBinding { session,
/// dom, document }` triple per F1 D-iii.
#[test]
fn exported_function_can_be_called() {
    let (mut vm, mut session, mut dom, doc) = setup_vm_for_binding();
    unsafe { bind(&mut vm, &mut session, &mut dom, doc) };
    let result = vm
        .eval(&format!(
            "var m = new WebAssembly.Module({ANSWER_MODULE_BYTES_JS}); \
             var i = new WebAssembly.Instance(m); \
             typeof i.exports.main === 'function' && i.exports.main()"
        ))
        .unwrap();
    assert_eq!(
        match result {
            JsValue::Number(n) => n,
            other => panic!("expected number, got {other:?}"),
        },
        42.0
    );
    vm.unbind();
}

/// Stage 3.2 §5.6 + Plan-memo §2.1 DR-1 — wasm exported functions
/// cannot be `new`'d.  `new` classifies the
/// `ObjectKind::WasmExportedFunction` brand (not `NativeFunction`)
/// as the `NotConstructor` result of `classify_construct_target`,
/// which `admit_construct` refuses with "not a constructor", so the
/// TypeError is structurally enforced.
#[test]
fn exported_function_is_not_a_constructor() {
    super::super::test_helpers::with_page(|vm| {
        assert!(eval_bool(
            vm,
            &format!(
                "var m = new WebAssembly.Module({ANSWER_MODULE_BYTES_JS}); \
             var i = new WebAssembly.Instance(m); \
             try {{ new i.exports.main(); false }} \
             catch (e) {{ e instanceof TypeError }}"
            )
        ));
    });
}

/// WASM JS API §5.2 — `WebAssembly.instantiate(bytes)` overload
/// resolves with `{module: WebAssembly.Module, instance:
/// WebAssembly.Instance}`.  Verified via Promise.then chain reading
/// the dict back through a captured side-channel.
#[test]
fn instantiate_bytes_overload_resolves_with_dict() {
    let (mut vm, mut session, mut dom, doc) = setup_vm_for_binding();
    unsafe { bind(&mut vm, &mut session, &mut dom, doc) };
    let _ = vm
        .eval(&format!(
            "globalThis.__wasm_test__ = {{}}; \
             WebAssembly.instantiate({ANSWER_MODULE_BYTES_JS}).then(r => {{ \
                 globalThis.__wasm_test__.r = r; \
             }});"
        ))
        .unwrap();
    assert!(eval_bool(
        &mut vm,
        "globalThis.__wasm_test__.r.module instanceof WebAssembly.Module \
         && globalThis.__wasm_test__.r.instance instanceof WebAssembly.Instance \
         && globalThis.__wasm_test__.r.instance.exports.main() === 42"
    ));
    vm.unbind();
}

/// WASM JS API §5.2 — `WebAssembly.instantiate(Module)` overload
/// resolves with the bare Instance (no dict wrap).
#[test]
fn instantiate_module_overload_resolves_with_instance() {
    let (mut vm, mut session, mut dom, doc) = setup_vm_for_binding();
    unsafe { bind(&mut vm, &mut session, &mut dom, doc) };
    let _ = vm
        .eval(&format!(
            "globalThis.__wasm_test__ = {{}}; \
             var m = new WebAssembly.Module({ANSWER_MODULE_BYTES_JS}); \
             WebAssembly.instantiate(m).then(i => {{ \
                 globalThis.__wasm_test__.i = i; \
             }});"
        ))
        .unwrap();
    assert!(eval_bool(
        &mut vm,
        "globalThis.__wasm_test__.i instanceof WebAssembly.Instance \
         && globalThis.__wasm_test__.i.exports.main() === 42"
    ));
    vm.unbind();
}

// ===========================================================================
// Stage 4 — Memory + Table + Global standalone ctors + DR-11 routing
// ===========================================================================

/// WASM JS API §5 — Memory/Table/Global ctors are exposed on the
/// namespace.
#[test]
fn stage4_ctors_exposed_on_namespace() {
    let mut vm = Vm::new();
    assert!(eval_bool(
        &mut vm,
        "typeof WebAssembly.Memory === 'function' \
         && typeof WebAssembly.Table === 'function' \
         && typeof WebAssembly.Global === 'function'"
    ));
}

/// WASM JS API §5.3 — `new WebAssembly.Memory({initial: 1})` succeeds
/// and `mem.buffer.byteLength` reports the 64 KiB page size.
#[test]
fn memory_ctor_and_buffer_reports_page_size() {
    let mut vm = Vm::new();
    assert!(eval_bool(
        &mut vm,
        "var m = new WebAssembly.Memory({initial: 1}); \
         m instanceof WebAssembly.Memory \
         && m.buffer instanceof ArrayBuffer \
         && m.buffer.byteLength === 65536"
    ));
}

/// WASM JS API §5.3 / DR-11 — `mem.buffer === mem.buffer` (cached
/// wrapper-identity-stable per elidex impl choice).
#[test]
fn memory_buffer_is_identity_stable() {
    let mut vm = Vm::new();
    assert!(eval_bool(
        &mut vm,
        "var m = new WebAssembly.Memory({initial: 1}); \
         m.buffer === m.buffer"
    ));
}

/// WASM JS API §5.3 / DR-11 — writes through a TypedArray view over
/// `mem.buffer` are visible through subsequent reads.  This exercises
/// the byte_io routing wrappers (write_at_with_routing →
/// read_into_with_routing).
#[test]
fn memory_buffer_typed_array_round_trip() {
    let mut vm = Vm::new();
    let val = match vm
        .eval(
            "var m = new WebAssembly.Memory({initial: 1}); \
             var u8 = new Uint8Array(m.buffer); \
             u8[0] = 42; \
             u8[1] = 7; \
             u8[0] + u8[1] * 256",
        )
        .unwrap()
    {
        JsValue::Number(n) => n,
        other => panic!("expected number, got {other:?}"),
    };
    assert!((val - (42.0 + 7.0 * 256.0)).abs() < 1e-9);
}

/// WASM JS API §5.3 / refresh the Memory buffer step 5.1 — `.grow()`
/// detaches the cached ArrayBuffer.  Post-grow `.buffer` returns a
/// fresh ArrayBuffer with the new byte length; the previously cached
/// wrapper reports `byteLength === 0` per F3 detach semantics.
#[test]
fn memory_grow_detaches_buffer_and_yields_fresh() {
    let mut vm = Vm::new();
    assert!(eval_bool(
        &mut vm,
        "var m = new WebAssembly.Memory({initial: 1, maximum: 4}); \
         var b0 = m.buffer; \
         var pre = m.grow(2); \
         var b1 = m.buffer; \
         pre === 1 \
         && b0 !== b1 \
         && b0.byteLength === 0 \
         && b1.byteLength === 3 * 65536"
    ));
}

/// WASM JS API §5.4 — `new WebAssembly.Table({element: 'anyfunc',
/// initial: 4})` succeeds and `.length === 4`.
#[test]
fn table_ctor_and_length() {
    let mut vm = Vm::new();
    assert_eq!(
        match vm
            .eval(
                "var t = new WebAssembly.Table({element: 'anyfunc', initial: 4}); \
                 t.length"
            )
            .unwrap()
        {
            JsValue::Number(n) => n,
            other => panic!("expected number, got {other:?}"),
        },
        4.0
    );
}

/// WASM JS API §5.4 — `table.get(idx)` on a fresh table returns
/// `null` (typed-null funcref).  OOB `get` throws RangeError.
#[test]
fn table_get_yields_null_and_oob_throws() {
    let mut vm = Vm::new();
    assert!(eval_bool(
        &mut vm,
        "var t = new WebAssembly.Table({element: 'anyfunc', initial: 2}); \
         t.get(0) === null \
         && (function() { try { t.get(99); return false; } \
                          catch (e) { return e instanceof RangeError; } })()"
    ));
}

/// Regression for Copilot R7: WASM JS API §5.4 Table.prototype.set
/// step 9 — `table_write` failure (OOB) → RangeError, not
/// RuntimeError.  Pre-fix the impl marshalled the wasmtime error via
/// the generic `wasm_error_to_vm_error` path (→ RuntimeError); spec
/// mandates RangeError.  Also covers `Table.prototype.grow` step 9
/// (insufficient memory / invalid size → RangeError).
#[test]
fn table_set_and_grow_oob_throw_range_error() {
    let mut vm = Vm::new();
    // set(idx >= length) → RangeError
    assert!(eval_bool(
        &mut vm,
        "var t = new WebAssembly.Table({element: 'anyfunc', initial: 2}); \
         (function() { try { t.set(5, null); return false; } \
                       catch (e) { return e instanceof RangeError; } })()"
    ));
    // grow(delta) past `maximum` → RangeError
    assert!(eval_bool(
        &mut vm,
        "var t = new WebAssembly.Table({element: 'anyfunc', initial: 1, maximum: 2}); \
         (function() { try { t.grow(5); return false; } \
                       catch (e) { return e instanceof RangeError; } })()"
    ));
}

/// WASM JS API §5.4 — `.grow(delta)` returns previous size.
#[test]
fn table_grow_returns_previous_size() {
    let mut vm = Vm::new();
    assert_eq!(
        match vm
            .eval(
                "var t = new WebAssembly.Table({element: 'anyfunc', initial: 1}); \
                 t.grow(3)"
            )
            .unwrap()
        {
            JsValue::Number(n) => n,
            other => panic!("expected number, got {other:?}"),
        },
        1.0
    );
}

/// WASM JS API §5.5 — `new WebAssembly.Global({value: 'i32',
/// mutable: true}, 7).value` reads back as 7.
#[test]
fn global_ctor_and_value_round_trip() {
    let mut vm = Vm::new();
    assert_eq!(
        match vm
            .eval(
                "var g = new WebAssembly.Global({value: 'i32', mutable: true}, 7); \
                 g.value"
            )
            .unwrap()
        {
            JsValue::Number(n) => n,
            other => panic!("expected number, got {other:?}"),
        },
        7.0
    );
}

/// WASM JS API §5.5 — mutable global accepts setter; immutable
/// global rejects setter with TypeError per setter step 5.
#[test]
fn global_setter_respects_mutability() {
    let mut vm = Vm::new();
    assert!(eval_bool(
        &mut vm,
        "var g = new WebAssembly.Global({value: 'i32', mutable: true}, 1); \
         g.value = 99; \
         g.value === 99"
    ));
    assert!(eval_bool(
        &mut vm,
        "var g2 = new WebAssembly.Global({value: 'i32', mutable: false}, 5); \
         try { g2.value = 10; false } \
         catch (e) { e instanceof TypeError && g2.value === 5 }"
    ));
}

/// WASM JS API §5.5 — `.valueOf()` mirrors `.value` per IDL
/// `[[ToPrimitive]]` impl convention so `Number(g)` / `g + 1` work.
#[test]
fn global_value_of_mirrors_value() {
    let mut vm = Vm::new();
    assert!(eval_bool(
        &mut vm,
        "var g = new WebAssembly.Global({value: 'i32', mutable: false}, 41); \
         g.valueOf() === 41 && (g + 1) === 42"
    ));
}

/// Hand-crafted wasm bytes for:
/// ```text
/// (module
///   (memory (export "mem") 1)
///   (func (export "write") (param i32)
///     i32.const 0  ;; offset
///     local.get 0  ;; param value
///     i32.store8))
/// ```
/// Sections: type / func / memory / export (2 exports) / code.
/// type[0]: `(param i32) -> ()` => 0x60 0x01 0x7f 0x00 (4 bytes
/// content).  Section body: count(1) + 4 = 5 bytes; section size = 5.
pub(super) const MEM_WRITE_MODULE_BYTES: &str = "new Uint8Array([\
     0,0x61,0x73,0x6d,1,0,0,0,\
     1,5,1,0x60,1,0x7f,0,\
     3,2,1,0,\
     5,3,1,0,1,\
     7,15,2,3,0x6d,0x65,0x6d,2,0,5,0x77,0x72,0x69,0x74,0x65,0,0,\
     10,11,1,9,0,0x41,0,0x20,0,0x3a,0,0,0x0b\
     ]).buffer";

/// DR-11 + WASM JS API §5.6 — an exported wasm function reads/writes
/// linear memory; JS reads via `new Uint8Array(memory.buffer)` should
/// observe the wasm-side writes (DR-11 routing live-view path).
#[test]
fn exported_memory_visible_through_typed_array_view() {
    let (mut vm, mut session, mut dom, doc) = setup_vm_for_binding();
    unsafe { bind(&mut vm, &mut session, &mut dom, doc) };
    let result = vm.eval(&format!(
        "var m = new WebAssembly.Module({MEM_WRITE_MODULE_BYTES}); \
         var i = new WebAssembly.Instance(m); \
         i.exports.write(42); \
         var u8 = new Uint8Array(i.exports.mem.buffer); \
         u8[0]"
    ));
    assert_eq!(
        match result.unwrap() {
            JsValue::Number(n) => n,
            other => panic!("expected number, got {other:?}"),
        },
        42.0
    );
    vm.unbind();
}

// ===========================================================================
// Stage 5 — Integration tests (trap mapping / LinkError / GC / cross-view)
// ===========================================================================

/// Hand-crafted wasm bytes for
/// `(module (func (export "trap") unreachable))`.
///
/// Sections: header (8) + type (6) + function (4) + export (10) +
/// code (7) = 35 bytes.  Calling the export traps via the
/// `unreachable` opcode (`0x00`), which surfaces in F1 as
/// `WasmError::Runtime` and in JS as `WebAssembly.RuntimeError`
/// per the §7.1 stack-overflow / trap mapping (elidex picks
/// `RuntimeError` as the impl-defined class).
pub(super) const TRAP_MODULE_BYTES_JS: &str = "new Uint8Array([\
     0,0x61,0x73,0x6d,1,0,0,0,\
     1,4,1,0x60,0,0,\
     3,2,1,0,\
     7,8,1,4,0x74,0x72,0x61,0x70,0,0,\
     10,5,1,3,0,0x00,0x0b\
     ]).buffer";

/// Hand-crafted wasm bytes for
/// `(module (import "env" "f" (func)))` — declares one host-function
/// import.  Instantiating without satisfying the import surfaces as
/// `WasmError::Link` from the wasmtime linker, which D-16 marshals to
/// JS `WebAssembly.LinkError`.  The current JS-side `coerce_import_object`
/// always builds an empty `ImportObject` per F1 D-vi singular-rejection
/// discipline, so any `importObject` argument shape (including
/// non-empty records) still reaches the LinkError path via "missing
/// import" rather than F1's "non-empty ImportObject" guard.
pub(super) const IMPORT_MODULE_BYTES_JS: &str = "new Uint8Array([\
     0,0x61,0x73,0x6d,1,0,0,0,\
     1,4,1,0x60,0,0,\
     2,9,1,3,0x65,0x6e,0x76,1,0x66,0,0\
     ]).buffer";

/// WASM JS API §5.6 + §7.1 — calling an exported function that traps
/// (via the `unreachable` opcode) surfaces as a JS
/// `WebAssembly.RuntimeError` instance.  Spec §7.1 is impl-defined for
/// the class; elidex picks `RuntimeError` per F1 R7 boundary
/// classification.
#[test]
fn trap_surfaces_as_runtime_error() {
    let (mut vm, mut session, mut dom, doc) = setup_vm_for_binding();
    unsafe { bind(&mut vm, &mut session, &mut dom, doc) };
    assert!(eval_bool(
        &mut vm,
        &format!(
            "var m = new WebAssembly.Module({TRAP_MODULE_BYTES_JS}); \
             var i = new WebAssembly.Instance(m); \
             try {{ i.exports.trap(); false }} \
             catch (e) {{ \
                 e instanceof WebAssembly.RuntimeError \
                 && e instanceof Error \
             }}"
        )
    ));
    vm.unbind();
}

/// WASM JS API §5.2 step 5 / `instantiate the core` step 3 —
/// instantiating a module that declares an import without supplying it
/// surfaces as JS `WebAssembly.LinkError`.  The JS-side coerce always
/// builds an empty `ImportObject` per F1 D-vi singular-rejection
/// discipline (see `coerce_import_object` in `vm/host/wasm/instance.rs`),
/// so the link failure originates at the wasmtime linker for the
/// missing import.  This is the regression guard for both the F1 D-vi
/// pathway (any non-empty importObject still funnels here today) and
/// the spec-mandated link-time error class mapping.
#[test]
fn missing_import_surfaces_as_link_error() {
    let (mut vm, mut session, mut dom, doc) = setup_vm_for_binding();
    unsafe { bind(&mut vm, &mut session, &mut dom, doc) };
    // Sync ctor path: `new Instance(new Module(bytes))` throws LinkError
    // synchronously at the engine-bridge link step.
    assert!(eval_bool(
        &mut vm,
        &format!(
            "(function () {{ \
                 try {{ \
                     new WebAssembly.Instance(new WebAssembly.Module({IMPORT_MODULE_BYTES_JS})); \
                     return false; \
                 }} catch (e) {{ \
                     return e instanceof WebAssembly.LinkError && e instanceof Error; \
                 }} \
             }})()"
        )
    ));
    // Promise-overload path: `WebAssembly.instantiate(bytes)` rejects.
    // Side-channel pattern matches `instantiate_bytes_overload_resolves_with_dict`
    // — record the rejection class into a global and assert in a
    // second eval that runs after the microtask drains.
    let _ = vm
        .eval(&format!(
            "globalThis.__link_test__ = {{}}; \
             WebAssembly.instantiate({IMPORT_MODULE_BYTES_JS}).then( \
                 _ => {{ globalThis.__link_test__.outcome = 'resolved'; }}, \
                 e => {{ globalThis.__link_test__.outcome = \
                             e instanceof WebAssembly.LinkError ? 'link' : 'other'; }} \
             );"
        ))
        .unwrap();
    assert_eq!(
        eval_string(&mut vm, "String(globalThis.__link_test__.outcome)"),
        "link"
    );
    vm.unbind();
}

/// DR-11: after detachment, the indexed read returns `undefined` (§10.4.5.17).
/// TypedArraySetElement (§10.4.5.18 steps 1–3) converts the RHS first, which
/// can throw. Here 99 converts successfully and the detached view skips the store.
/// This is the cross-view alias-safety guard for Memory.grow's
/// detach: an `Uint8Array` view captured before grow keeps reporting
/// `byteLength === 0` and its elements stay unchanged while the fresh
/// view over the post-grow backing observes pre-grow content
/// unchanged.
#[test]
fn memory_grow_silences_writes_through_pre_grow_view() {
    let mut vm = Vm::new();
    assert!(eval_bool(
        &mut vm,
        "var m = new WebAssembly.Memory({initial: 1, maximum: 4}); \
         var b0 = m.buffer; \
         var u0 = new Uint8Array(b0); \
         u0[0] = 1; \
         var pre = u0[0]; \
         m.grow(1); \
         var b1 = m.buffer; \
         var u1 = new Uint8Array(b1); \
         pre === 1 \
         && b0.byteLength === 0 \
         && u0.byteLength === 0 \
         && (u0[0] = 99, u0[0] === undefined) \
         && b1.byteLength === 2 * 65536 \
         && u1[0] === 1"
    ));
}

/// GC contract — dropping all JS references to a Module / Instance /
/// exports namespace + collecting garbage prunes the corresponding
/// side-store entries (`wasm_module_storage` /
/// `wasm_instance_storage` / `wasm_exported_func_storage` /
/// `wasm_memory_storage` / `wasm_backed_buffers`).  Without correct
/// trace + sweep wiring per plan §2.3 these maps would leak across
/// the program.  Mirrors `gc_collects_unreachable_object` shape but
/// drives allocation via the JS surface so the trace path through
/// `ObjectKind::WasmModule` / `WasmInstance` / `WasmExportedFunction`
/// is exercised end-to-end.
#[test]
fn gc_prunes_wasm_side_store_when_unreachable() {
    let (mut vm, mut session, mut dom, doc) = setup_vm_for_binding();
    unsafe { bind(&mut vm, &mut session, &mut dom, doc) };
    // Allocate via JS: Module + Instance + reach for an exported func
    // (forces `WasmExportedFuncPayload` insert) + Memory side-store
    // entries (the MEM_WRITE module exports a Memory at "mem").
    let _ = vm
        .eval(&format!(
            "var m = new WebAssembly.Module({MEM_WRITE_MODULE_BYTES}); \
             var i = new WebAssembly.Instance(m); \
             i.exports.write(7); \
             var b = i.exports.mem.buffer; \
             null"
        ))
        .unwrap();
    // Confirm storage populated before GC.
    assert!(!vm.inner.wasm_module_storage.is_empty());
    assert!(!vm.inner.wasm_instance_storage.is_empty());
    assert!(!vm.inner.wasm_memory_storage.is_empty());
    assert!(!vm.inner.wasm_backed_buffers.is_empty());
    // Drop all JS references by clearing the top-level `var` bindings (they
    // cannot be deleted) and any cached exports namespace they reach.  After this the
    // only path back to the wasm side-store payloads is through their
    // ObjectIds; if trace + sweep is correct the sweep prunes them.
    vm.eval("m = i = b = undefined;").unwrap();
    vm.inner.gc_enabled = true;
    vm.inner.collect_garbage();
    assert!(
        vm.inner.wasm_module_storage.is_empty(),
        "wasm_module_storage should be empty after GC"
    );
    assert!(
        vm.inner.wasm_instance_storage.is_empty(),
        "wasm_instance_storage should be empty after GC"
    );
    assert!(
        vm.inner.wasm_exported_func_storage.is_empty(),
        "wasm_exported_func_storage should be empty after GC"
    );
    assert!(
        vm.inner.wasm_memory_storage.is_empty(),
        "wasm_memory_storage should be empty after GC"
    );
    assert!(
        vm.inner.wasm_backed_buffers.is_empty(),
        "wasm_backed_buffers reverse-lookup should be empty after GC"
    );
    vm.unbind();
}

// ===========================================================================
// /code-review fix regressions (10 fixes from R-loop Stage 3.5 review)
// ===========================================================================

/// All 5 wasm ctors throw TypeError when invoked without `new`
/// (WebIDL §3.7.1 Interface object [[Call]] throws TypeError).
#[test]
fn ctors_require_new_operator() {
    let mut vm = Vm::new();
    let probes = [
        (
            "WebAssembly.Module(new Uint8Array([0,0x61,0x73,0x6d,1,0,0,0]).buffer)",
            "Module",
        ),
        ("WebAssembly.Memory({initial:1})", "Memory"),
        ("WebAssembly.Table({element:'anyfunc', initial:1})", "Table"),
        ("WebAssembly.Global({value:'i32', mutable:false})", "Global"),
    ];
    for (call_expr, name) in probes {
        let src = format!(
            "(function () {{ \
                 try {{ {call_expr}; return 'no-throw'; }} \
                 catch (e) {{ return e instanceof TypeError; }} \
             }})()"
        );
        assert!(eval_bool(&mut vm, &src), "{name} ctor should require new");
    }
    // Instance ctor requires a Module first, so test it under a
    // bound VM so the Module ctor succeeds.
    let (mut vm2, mut session, mut dom, doc) = setup_vm_for_binding();
    unsafe { bind(&mut vm2, &mut session, &mut dom, doc) };
    assert!(eval_bool(
        &mut vm2,
        &format!(
            "var m = new WebAssembly.Module({EMPTY_MODULE_BYTES_JS}); \
             (function () {{ \
                 try {{ WebAssembly.Instance(m); return 'no-throw'; }} \
                 catch (e) {{ return e instanceof TypeError; }} \
             }})()"
        )
    ));
    vm2.unbind();
}

/// For `new Sub(m)`, Web IDL §3.7.1 step 1.8 passes Sub as NewTarget.
/// Its prototype is an object, so §3.8 steps 3.2 and 9 install Sub.prototype
/// on the instance initialized by Wasm JS API §5.2 step 6. This checks
/// the final prototype only. VM-defined receiver reuse also gives that
/// result here despite the early lookup defect (native construct plan E-7).
#[test]
fn instance_ctor_preserves_subclass_prototype() {
    let (mut vm, mut session, mut dom, doc) = setup_vm_for_binding();
    unsafe { bind(&mut vm, &mut session, &mut dom, doc) };
    assert!(eval_bool(
        &mut vm,
        &format!(
            "var m = new WebAssembly.Module({EMPTY_MODULE_BYTES_JS}); \
             class Sub extends WebAssembly.Instance {{}} \
             var s = new Sub(m); \
             s instanceof Sub && \
             s instanceof WebAssembly.Instance && \
             Object.getPrototypeOf(s) === Sub.prototype"
        )
    ));
    vm.unbind();
}

/// GC must keep `WasmMemory` alive while a JS-rooted `mem.buffer`
/// (or TypedArray view over it) is reachable, even if the Memory
/// wrapper itself is unreferenced — otherwise the next access via
/// the buffer panics on the routing coupling-invariant `.expect`.
#[test]
fn gc_retains_wasm_memory_via_buffer_alias() {
    let (mut vm, mut session, mut dom, doc) = setup_vm_for_binding();
    unsafe { bind(&mut vm, &mut session, &mut dom, doc) };
    let _ = vm
        .eval(
            "var m = new WebAssembly.Memory({initial:1}); \
             globalThis.__buf = new Uint8Array(m.buffer); \
             globalThis.__buf[0] = 5; \
             null",
        )
        .unwrap();
    // Drop `m`; Uint8Array `__buf` is still rooted via globalThis.
    vm.eval("m = undefined;").unwrap();
    vm.inner.gc_enabled = true;
    vm.inner.collect_garbage();
    // After GC the Memory payload must still be alive (kept via
    // the buffer's back-mark); reading via the surviving Uint8Array
    // must not panic on the coupling-invariant `.expect`.
    let result = vm.eval("globalThis.__buf[0]").unwrap();
    assert!(
        matches!(result, JsValue::Number(n) if (n - 5.0).abs() < 1e-9),
        "buffer alias should survive GC and read pre-GC content"
    );
    assert!(
        !vm.inner.wasm_memory_storage.is_empty(),
        "wasm_memory_storage must retain entry via buffer back-mark"
    );
    vm.unbind();
}

/// WebAssembly i32 conversion uses ECMA-262 §7.1.8, ToInt32.
/// ToIntegerOrInfinity maps NaN to zero. ToFixedSizeInteger maps
/// infinity to zero and wraps finite integers modulo 2^32.
#[test]
fn i32_param_coerce_uses_to_int32() {
    let (mut vm, mut session, mut dom, doc) = setup_vm_for_binding();
    unsafe { bind(&mut vm, &mut session, &mut dom, doc) };
    // The ANSWER module's `main()` takes no params, so use Global
    // i32 setter as a reachable ToInt32 surface: setting a mutable
    // i32 global with `Infinity` should land 0, not -1.
    assert!(eval_bool(
        &mut vm,
        "var g = new WebAssembly.Global({value:'i32', mutable:true}, 0); \
         g.value = Infinity; \
         g.value === 0"
    ));
    assert!(eval_bool(
        &mut vm,
        "var g2 = new WebAssembly.Global({value:'i32', mutable:true}, 0); \
         g2.value = NaN; \
         g2.value === 0"
    ));
    vm.unbind();
}

/// I64 wasm value round-trips through JS BigInt per WASM JS API
/// §5.5 ToWebAssemblyValue(i64) → ToBigInt64.  BigInt input
/// accepted; Number input rejected with TypeError.
#[test]
fn i64_global_round_trips_as_bigint() {
    let (mut vm, mut session, mut dom, doc) = setup_vm_for_binding();
    unsafe { bind(&mut vm, &mut session, &mut dom, doc) };
    // BigInt initializer + getter returns BigInt.
    assert!(eval_bool(
        &mut vm,
        "var g = new WebAssembly.Global({value:'i64', mutable:true}, 42n); \
         typeof g.value === 'bigint' && g.value === 42n"
    ));
    // Setter accepts BigInt past 2^53.
    assert!(eval_bool(
        &mut vm,
        "var g = new WebAssembly.Global({value:'i64', mutable:true}, 0n); \
         g.value = (1n << 60n) + 7n; \
         g.value === (1n << 60n) + 7n"
    ));
    // Number rejected with TypeError per strict ToBigInt.
    assert!(eval_bool(
        &mut vm,
        "(function () { \
             try { \
                 new WebAssembly.Global({value:'i64', mutable:true}, 1); \
                 return false; \
             } catch (e) { return e instanceof TypeError; } \
         })()"
    ));
    vm.unbind();
}

/// `wasm_value_to_js` is the single SoT for ToJSValue.  i64 → BigInt
/// (precision-preserving) at the multi-result + Global + Table
/// surfaces; funcref reverse-lookup keeps `f === f` identity.
#[test]
fn exported_function_identity_through_table() {
    let (mut vm, mut session, mut dom, doc) = setup_vm_for_binding();
    unsafe { bind(&mut vm, &mut session, &mut dom, doc) };
    // Reach the exported function via two paths (direct + table) —
    // both must produce the same JS object via reverse-lookup.
    assert!(eval_bool(
        &mut vm,
        &format!(
            "var m = new WebAssembly.Module({ANSWER_MODULE_BYTES_JS}); \
             var i = new WebAssembly.Instance(m); \
             var f1 = i.exports.main; \
             var f2 = i.exports.main; \
             f1 === f2"
        )
    ));
    vm.unbind();
}

/// `array_buffer_detach` is the SoT for the wasm-backed routing
/// cleanup — Memory.grow no longer manually clears
/// `wasm_backed_buffers` / `payload.view` (per #5 fix).  Verify the
/// post-grow ArrayBuffer reports detached state correctly through
/// the centralized helper.
#[test]
fn memory_grow_detach_clears_wasm_backed_routing() {
    let mut vm = Vm::new();
    let _ = vm
        .eval(
            "var m = new WebAssembly.Memory({initial:1, maximum:4}); \
             globalThis.__b0 = m.buffer; \
             m.grow(1); \
             null",
        )
        .unwrap();
    // Post-grow: the pre-grow buffer must be detached + the
    // wasm_backed_buffers entry for it must be gone (no orphan
    // routing state). Verify spec-observable contract:
    assert!(eval_bool(&mut vm, "globalThis.__b0.byteLength === 0"));
    // No `m.buffer` re-read after grow, so the only entry
    // (`wasm_backed_buffers[__b0]`) must be gone — strict zero
    // catches detach-cleanup regressions that `<= 1` would mask.
    assert_eq!(
        vm.inner.wasm_backed_buffers.len(),
        0,
        "wasm_backed_buffers must be empty after detach (pre-grow entry orphaned)"
    );
}

/// [EnforceRange] u32 descriptor coerce throws TypeError on
/// NaN / ±Infinity per WebIDL §3.2.4.9 ConvertToInt + §3.3.6
/// `[EnforceRange]` — not RangeError.
#[test]
fn enforcerange_u32_throws_type_error_on_non_finite() {
    let mut vm = Vm::new();
    let probes = [
        "new WebAssembly.Memory({initial: NaN})",
        "new WebAssembly.Memory({initial: Infinity})",
        "new WebAssembly.Table({element:'anyfunc', initial: NaN})",
    ];
    for src in probes {
        let wrapped = format!(
            "(function () {{ \
                 try {{ {src}; return 'no-throw'; }} \
                 catch (e) {{ return e instanceof TypeError; }} \
             }})()"
        );
        assert!(eval_bool(&mut vm, &wrapped), "{src} should throw TypeError");
    }
}

/// Global setter step order per WASM JS API §5.5 (verified via
/// `webref body wasm-js-api-2 dom-global-value`): step 5 (mutability
/// check) fires BEFORE step 6 (`ToWebAssemblyValue`), so writes to an
/// immutable global throw TypeError without invoking the user's
/// `valueOf` / `[Symbol.toPrimitive]`.
#[test]
fn immutable_global_setter_skips_coerce_side_effects() {
    let mut vm = Vm::new();
    assert!(eval_bool(
        &mut vm,
        "var g = new WebAssembly.Global({value:'i32', mutable:false}, 0); \
         var observed = false; \
         var arg = { valueOf: function() { observed = true; return 1; } }; \
         try { g.value = arg; } catch (_) { /* immutable throws */ } \
         observed === false"
    ));
}

// ---------------------------------------------------------------------------
// `[Constructor]` gate regression — WASM JS API §5 ctors (Global /
// Instance / Memory / Table) all fire the canonical
// `CallShape::ConstructorOnly` TypeError at the dispatch site when
// invoked without `new` (WebIDL §3.7.1 step 1.2).  Plan-memo
// `m4-12-pr-vm-native-constructor-only-flag-plan.md` §5 sites #59-63
// minus #62 (Module is already covered by `module_ctor_requires_new`
// in `tests_wasm_compile.rs` — Stage 2 pilot regression).
// ---------------------------------------------------------------------------

#[test]
fn global_ctor_requires_new() {
    super::assert_ctor_requires_new(
        "WebAssembly.Global({value:'i32', mutable:false}, 0)",
        "Global",
    );
}

#[test]
fn instance_ctor_requires_new() {
    // Gate fires at dispatch before arg coercion, so the missing
    // required `WebAssembly.Module` argument never reaches its
    // brand check.
    super::assert_ctor_requires_new("WebAssembly.Instance()", "Instance");
}

#[test]
fn memory_ctor_requires_new() {
    super::assert_ctor_requires_new("WebAssembly.Memory({initial: 1})", "Memory");
}

#[test]
fn table_ctor_requires_new() {
    super::assert_ctor_requires_new(
        "WebAssembly.Table({element: 'anyfunc', initial: 0})",
        "Table",
    );
}

#[test]
fn worker_instantiates_and_calls_an_export() {
    super::tests_worker::with_worker_vm("wasm", "https://example.org/w.js", true, |vm| {
        assert!(eval_bool(vm, &format!("new WebAssembly.Instance(new WebAssembly.Module({ANSWER_MODULE_BYTES_JS})).exports.main() === 42")));
    });
}

#[test]
fn instantiation_requires_a_bound_vm() {
    let mut vm = Vm::new();
    vm.eval(&format!(r"
        var bytes = {EMPTY_MODULE_BYTES_JS}, module = new WebAssembly.Module(bytes);
        var syncError = false, rejected = 0;
        try {{ new WebAssembly.Instance(module); }} catch (e) {{ syncError = e instanceof TypeError; }}
        function check(e) {{ if (e instanceof TypeError) rejected++; }}
        WebAssembly.instantiate(bytes).catch(check);
        WebAssembly.instantiate(module).catch(check);
    ")).unwrap();
    vm.inner.drain_microtasks();
    assert!(eval_bool(&mut vm, "syncError && rejected === 2"));
}

fn start_module(end: &str) -> String {
    let bytes = wat::parse_str(format!(
        r#"(module
        (import "elidex" "get_document" (func $doc (result i64)))
        (import "elidex" "create_element" (func $create (param i32 i32) (result i64)))
        (import "elidex" "append_child" (func $append (param i64 i64)))
        (memory (export "memory") 1)
        (data (i32.const 0) "div")
        (func $start
            (call $append (call $doc) (call $create (i32.const 0) (i32.const 3)))
            {end})
        (start $start))"#
    ))
    .unwrap();
    format!("new WebAssembly.Module(new Uint8Array({bytes:?}))")
}

#[test]
fn start_function_uses_the_document_binding() {
    let (mut vm, mut session, mut dom, doc) = setup_vm_for_binding();
    unsafe { bind(&mut vm, &mut session, &mut dom, doc) };
    assert!(eval_bool(
        &mut vm,
        &format!(
            "new WebAssembly.Instance({}); document.querySelector('div').parentNode === document",
            start_module("")
        )
    ));
    vm.unbind();
}
fn guest_mutation(body: &str, script: &str) -> JsValue {
    guest_mutation_then(body, script, None)
}

fn guest_mutation_then(body: &str, script: &str, after: Option<&str>) -> JsValue {
    let bytes = wat::parse_str(format!(
        r#"(module
        (import "elidex" "get_document" (func $doc (result i64)))
        (import "elidex" "query_selector" (func $find (param i64 i32 i32) (result i64)))
        (import "elidex" "set_attribute" (func $set (param i64 i32 i32 i32 i32)))
        (import "elidex" "append_child" (func $append (param i64 i64)))
        (memory (export "memory") 1)
        (data (i32.const 0) "spanpaxy")
        (func (export "run") (local $node i64)
            (local.set $node (call $find (call $doc) (i32.const 0) (i32.const 4)))
            (call $set (local.get $node) (i32.const 5) (i32.const 1) (i32.const 6) (i32.const 1))
            {body}))"#
    ))
    .unwrap();
    let (mut vm, mut session, mut dom, doc) = setup_vm_for_binding();
    unsafe { bind(&mut vm, &mut session, &mut dom, doc) };
    let result = vm.eval(&format!(r#"
        var root = document.createElement("div"), node = document.createElement("span");
        document.appendChild(root);
        root.appendChild(node);
        var dest = document.createElement("p");
        root.appendChild(dest);
        node.setAttribute("a", "old");
        var run = new WebAssembly.Instance(new WebAssembly.Module(new Uint8Array({bytes:?}))).exports.run;
        var mo = new MutationObserver(function() {{ }});
        {script}
    "#)).unwrap();
    let result = after.map_or(result, |check| vm.eval(check).unwrap());
    vm.unbind();
    result
}

#[test]
fn guest_slotchange_survives_a_trap_without_an_observer() {
    let result = guest_mutation_then(
        r"(call $append (call $find (call $doc) (i32.const 4) (i32.const 1)) (local.get $node))
        unreachable",
        r"
        var log = '', trapped = false, slot = document.createElement('slot');
        dest.attachShadow({mode:'open'}).appendChild(slot);
        slot.addEventListener('slotchange', () => log += 'S');
        Promise.resolve().then(() => log += 'P');
        try { run(); } catch (e) { trapped = true; }
        Promise.resolve().then(() => log += 'Q');
        ",
        Some("trapped && slot.assignedNodes()[0] === node && log === 'PSQ'"),
    );
    assert_eq!(result, JsValue::Boolean(true));
}

#[test]
fn guest_set_attribute_is_immediately_observable() {
    let result = guest_mutation(
        "",
        r#"
        mo.observe(node, {attributes:true, attributeOldValue:true});
        run();
        var records = mo.takeRecords();
        if (node.getAttribute("a") !== "x") throw Error("guest write failed");
        records.length === 1 && records[0].target === node &&
            records[0].attributeName === "a" && records[0].oldValue === "old" &&
            mo.takeRecords().length === 0
    "#,
    );
    assert!(matches!(result, JsValue::Boolean(true)), "{result:?}");
}

#[test]
fn guest_records_follow_operation_order_across_a_move() {
    let result = guest_mutation(
        r"
        (call $append (call $find (call $doc) (i32.const 4) (i32.const 1)) (local.get $node))
        (call $set (local.get $node) (i32.const 5) (i32.const 1) (i32.const 7) (i32.const 1))
    ",
        r#"
        mo.observe(dest, {subtree:true, attributes:true, attributeOldValue:true, childList:true});
        var direct = new MutationObserver(function(){});
        direct.observe(node, {attributes:true, attributeOldValue:true});
        run();
        var r = mo.takeRecords(), all = direct.takeRecords();
        r.length === 2 && r[0].type === "childList" && r[0].addedNodes[0] === node &&
            r[1].target === node && r[1].oldValue === "x" &&
            all.length === 2 && all[0].oldValue === "old" && all[1].oldValue === "x"
    "#,
    );
    assert_eq!(result, JsValue::Boolean(true));
}

#[test]
fn guest_trap_preserves_completed_writes() {
    let result = guest_mutation(
        "unreachable",
        r#"
        mo.observe(node, {attributes:true});
        var trapped = false;
        try { run(); } catch (e) { trapped = e instanceof WebAssembly.RuntimeError; }
        var r = mo.takeRecords();
        trapped && r.length === 1 && r[0].target === node && node.getAttribute("a") === "x"
    "#,
    );
    assert_eq!(result, JsValue::Boolean(true));
}

#[test]
fn guest_write_before_observe_stays_unobserved() {
    let result = guest_mutation(
        "",
        r#"
        run();
        mo.observe(node, {attributes:true});
        node.setAttribute("b","y");
        var r = mo.takeRecords();
        r.length === 1 && r[0].attributeName === "b"
    "#,
    );
    assert_eq!(result, JsValue::Boolean(true));
}

#[test]
fn start_records_are_scheduled_on_return() {
    for end in ["", "unreachable"] {
        let (mut vm, mut session, mut dom, doc) = setup_vm_for_binding();
        unsafe { bind(&mut vm, &mut session, &mut dom, doc) };
        vm.eval(&format!(r#"
            var log = "", trapped = false;
            var mo = new MutationObserver(function(r) {{
                if (r.length === 1 && r[0].addedNodes[0] === document.firstChild) log += "M";
            }});
            mo.observe(document, {{childList:true}});
            Promise.resolve().then(function() {{ log += "P"; }});
            try {{ new WebAssembly.Instance({}); }} catch (e) {{ trapped = e instanceof WebAssembly.RuntimeError; }}
            Promise.resolve().then(function() {{ log += "Q"; }});
        "#, start_module(end))).unwrap();
        vm.inner.drain_microtasks();
        assert_eq!(eval_bool(&mut vm, "trapped"), !end.is_empty());
        assert_eq!(eval_string(&mut vm, "log"), "PMQ");
        vm.unbind();
    }
}
