//! End-to-end integration tests for `elidex-wasm-runtime`.
//!
//! Exercises the public API surface from a downstream-crate viewpoint:
//! compile → instantiate → call → introspect → trap-map. Tests that
//! need user-defined host-fn imports (`WasmImportValue::Func` built
//! from a Rust closure) are deferred — F1 scope ships engine-indep
//! conversion + dispatch but does not expose a host-fn builder
//! (D-16 builds host fns via the JS engine, not Rust closures; the
//! Rust-closure path is tracked as `#11-wasm-user-import-host-fn-builder`).

use elidex_wasm_runtime::{
    HeapType, ImportExportKind, ImportObject, RefType, WasmErrorKind, WasmExportItem,
    WasmGlobalDescriptor, WasmImportValue, WasmMemoryDescriptor, WasmRef, WasmRuntime,
    WasmTableDescriptor, WasmValue, WasmValueType,
};

fn rt() -> WasmRuntime {
    WasmRuntime::new().expect("WasmRuntime::new failed")
}

fn instantiate(
    rt: &WasmRuntime,
    module: &elidex_wasm_runtime::WasmModule,
    imports: &ImportObject,
) -> Result<elidex_wasm_runtime::WasmInstance, elidex_wasm_runtime::WasmError> {
    let mut dom = elidex_ecs::EcsDom::new();
    let document = dom.create_document_root();
    rt.instantiate(
        module,
        imports,
        elidex_wasm_runtime::ScriptHostBinding {
            effects: None,
            session: &mut elidex_script_session::SessionCore::new(),
            dom: &mut dom,
            document,
        },
    )
}

fn compile(rt: &WasmRuntime, wat: &str) -> elidex_wasm_runtime::WasmModule {
    let bytes = wat::parse_str(wat).unwrap();
    rt.compile(&bytes).unwrap()
}

// ---------------------------------------------------------------------------
// 1. Minimal end-to-end: compile + instantiate + call
// ---------------------------------------------------------------------------

#[test]
fn end_to_end_i32_const_returns_42() {
    let rt = rt();
    let module = compile(
        &rt,
        r#"(module
            (func (export "main") (result i32) i32.const 42)
        )"#,
    );
    let instance = instantiate(&rt, &module, &ImportObject::default()).expect("instantiate failed");

    let main = instance.get_func("main").expect("export 'main' not found");

    // Spec coverage: §5.6 Exported Functions invocation. Stub session
    // / dom — host fn callbacks aren't invoked by this wasm so the
    // pointers stay unused throughout the call.
    let mut session = elidex_script_session::SessionCore::new();
    let mut dom = elidex_ecs::EcsDom::new();
    let document = dom.create_document_root();
    let bridge = elidex_wasm_runtime::ScriptHostBinding {
        effects: None,
        session: &mut session,
        dom: &mut dom,
        document,
    };
    let results = main.call(&[], bridge).unwrap();
    assert_eq!(results.len(), 1);
    match &results[0] {
        WasmValue::I32(42) => {}
        other => panic!("expected I32(42), got {other:?}"),
    }
}

// ---------------------------------------------------------------------------
// 2. Module introspection
// ---------------------------------------------------------------------------

#[test]
fn module_imports_exports_introspection() {
    let rt = rt();
    let module = compile(
        &rt,
        r#"(module
            (import "env" "host_log" (func (param i32)))
            (func (export "main") (result i32) i32.const 0)
            (memory (export "mem") 1)
            (global (export "g") i32 (i32.const 7))
        )"#,
    );

    let imports = module.imports();
    assert_eq!(imports.len(), 1);
    assert_eq!(imports[0].module, "env");
    assert_eq!(imports[0].name, "host_log");
    assert_eq!(imports[0].kind, ImportExportKind::Function);

    let exports = module.exports();
    // Order is module-declared order; build a set to compare kinds robustly.
    let names: Vec<_> = exports.iter().map(|e| e.name.as_str()).collect();
    assert!(names.contains(&"main"));
    assert!(names.contains(&"mem"));
    assert!(names.contains(&"g"));

    let kind_of = |n: &str| {
        exports
            .iter()
            .find(|e| e.name == n)
            .map(|e| e.kind)
            .unwrap()
    };
    assert_eq!(kind_of("main"), ImportExportKind::Function);
    assert_eq!(kind_of("mem"), ImportExportKind::Memory);
    assert_eq!(kind_of("g"), ImportExportKind::Global);
}

// ---------------------------------------------------------------------------
// 3. Memory grow + buffer_handle_invalidated signal
// ---------------------------------------------------------------------------

#[test]
fn memory_grow_signals_unconditional_invalidation() {
    let rt = rt();
    let module = compile(
        &rt,
        r#"(module
            (memory (export "mem") 1)
        )"#,
    );
    let instance = instantiate(&rt, &module, &ImportObject::default()).unwrap();

    let mut mem = instance.get_memory("mem").expect("export 'mem' not found");

    let initial_size = mem.byte_size();
    assert_eq!(initial_size, 64 * 1024); // 1 page = 64 KiB

    // Per WASM JS API §5.3 grow algorithm, the buffer is
    // unconditionally detached on every successful grow regardless of
    // whether wasmtime relocated the backing store.
    let result = mem.grow(1).expect("grow failed");
    assert_eq!(result.pre_pages, 1);
    let post_size = mem.byte_size();
    assert_eq!(post_size, 2 * 64 * 1024);
    assert!(
        result.buffer_handle_invalidated,
        "spec §5.3 requires unconditional detach on grow"
    );
}

#[test]
fn memory_with_data_reads_bytes() {
    let rt = rt();
    let module = compile(
        &rt,
        r#"(module
            (memory (export "mem") 1)
            (data (i32.const 0) "hello")
        )"#,
    );
    let instance = instantiate(&rt, &module, &ImportObject::default()).unwrap();
    let mem = instance.get_memory("mem").unwrap();
    let first5: Vec<u8> = mem.with_data(|data| data[0..5].to_vec());
    assert_eq!(&first5, b"hello");
}

// ---------------------------------------------------------------------------
// 4. Trap mapping → RuntimeError
// ---------------------------------------------------------------------------

#[test]
fn unreachable_trap_maps_to_runtime_error() {
    let rt = rt();
    let module = compile(
        &rt,
        r#"(module
            (func (export "boom") unreachable)
        )"#,
    );
    let instance = instantiate(&rt, &module, &ImportObject::default()).unwrap();

    let boom = instance.get_func("boom").unwrap();
    let mut session = elidex_script_session::SessionCore::new();
    let mut dom = elidex_ecs::EcsDom::new();
    let document = dom.create_document_root();
    let bridge = elidex_wasm_runtime::ScriptHostBinding {
        effects: None,
        session: &mut session,
        dom: &mut dom,
        document,
    };

    let err = boom.call(&[], bridge).unwrap_err();
    // Per WASM JS API §5.2 `instantiate the core of a WebAssembly module`
    // step 3: traps become RuntimeError regardless of the call-site's
    // default kind. Error class definitions are in §5.10.
    assert!(matches!(err.kind(), WasmErrorKind::Runtime));
    // Source preserved (D-9 + deviation D-iii: Option<wasmtime::Error>
    // is Some for any wasmtime-originated error).
    assert!(err.source_err().is_some());
}

// ---------------------------------------------------------------------------
// 5. Exports iteration via the new engine-indep API
// ---------------------------------------------------------------------------

#[test]
fn instance_exports_yields_engine_indep_items() {
    let rt = rt();
    let module = compile(
        &rt,
        r#"(module
            (func (export "f") (result i32) i32.const 1)
            (memory (export "m") 1)
            (global (export "g") i32 (i32.const 0))
        )"#,
    );
    let instance = instantiate(&rt, &module, &ImportObject::default()).unwrap();

    let exports = instance.exports();
    let mut saw_func = false;
    let mut saw_memory = false;
    let mut saw_global = false;
    for (name, item) in &exports {
        match (name.as_str(), item) {
            ("f", WasmExportItem::Func(_)) => saw_func = true,
            ("m", WasmExportItem::Memory(_)) => saw_memory = true,
            ("g", WasmExportItem::Global(_)) => saw_global = true,
            _ => {}
        }
    }
    assert!(saw_func, "expected Func export 'f'");
    assert!(saw_memory, "expected Memory export 'm'");
    assert!(saw_global, "expected Global export 'g'");
}

// ---------------------------------------------------------------------------
// 6. Non-empty ImportObject fails fast with LinkError (D-16 deferral)
// ---------------------------------------------------------------------------

#[test]
fn instantiate_rejects_non_empty_imports_with_link_error() {
    let rt = rt();
    // Donor module: produces a `WasmFunc` we can stash in an
    // `ImportObject`. Its store is private to this instance — passing
    // the func to a *second* `instantiate` is the cross-store case the
    // D-16 deferral guard rejects.
    let donor = compile(
        &rt,
        r#"(module (func (export "f") (result i32) i32.const 0))"#,
    );
    let donor_inst = instantiate(&rt, &donor, &ImportObject::default()).unwrap();
    let donor_func = donor_inst.get_func("f").expect("donor 'f' missing");

    let mut imports = ImportObject::new();
    imports.define("env", "f", WasmImportValue::Func(donor_func));

    let target = compile(
        &rt,
        r#"(module
            (import "env" "f" (func (result i32)))
            (func (export "wrap") (result i32) call 0)
        )"#,
    );
    let err = instantiate(&rt, &target, &imports).unwrap_err();
    assert!(matches!(err.kind(), WasmErrorKind::Link));
    assert!(
        err.message().contains("ImportObject"),
        "expected guard message, got: {}",
        err.message()
    );
}

// ---------------------------------------------------------------------------
// F2 standalone surface — Memory ctor + view detach interlock + Table /
// Global ctors. Mirrors WASM JS API §5.3 / §5.4 / §5.5 engine-side
// behaviour that D-16 will wrap JS-side.
// ---------------------------------------------------------------------------

#[test]
fn standalone_memory_view_round_trip_with_grow_detach() {
    let rt = rt();
    let mut mem = rt
        .new_memory(WasmMemoryDescriptor {
            initial: 1,
            maximum: Some(4),
        })
        .unwrap();
    let view = mem.view();
    assert!(!view.is_detached());
    assert_eq!(view.byte_size().unwrap(), 64 * 1024);

    view.write(0, b"hello").unwrap();
    assert_eq!(view.read(0, 5).unwrap(), b"hello".to_vec());

    let g = mem.grow(1).unwrap();
    assert_eq!(g.pre_pages, 1);
    assert!(g.buffer_handle_invalidated);

    // Pre-grow view is detached; post-grow view is live and observes
    // the new size + the prior writes (wasmtime resizes the backing
    // store in-place when possible, but spec-side the view aliasing
    // must use a fresh view post-grow).
    assert!(view.is_detached());
    let fresh = mem.view();
    assert!(!fresh.is_detached());
    assert_eq!(fresh.byte_size().unwrap(), 2 * 64 * 1024);
    assert_eq!(fresh.read(0, 5).unwrap(), b"hello".to_vec());
}

#[test]
fn standalone_table_and_global_round_trip() {
    let rt = rt();

    let table = rt
        .new_table(
            WasmTableDescriptor {
                element: RefType {
                    nullable: true,
                    heap: HeapType::Func,
                },
                initial: 2,
                maximum: None,
            },
            WasmRef::Null(HeapType::Func),
        )
        .unwrap();
    assert_eq!(table.length().unwrap(), 2);
    assert_eq!(
        table.element_kind().unwrap(),
        WasmValueType::Ref(RefType {
            nullable: true,
            heap: HeapType::Func,
        })
    );

    let mut g = rt
        .new_global(
            WasmGlobalDescriptor {
                value_type: WasmValueType::I64,
                mutable: true,
            },
            WasmValue::I64(123),
        )
        .unwrap();
    assert!(g.mutable());
    match g.get() {
        WasmValue::I64(v) => assert_eq!(v, 123),
        other => panic!("expected I64, got {other:?}"),
    }
    g.set(WasmValue::I64(456)).unwrap();
    match g.get() {
        WasmValue::I64(v) => assert_eq!(v, 456),
        other => panic!("expected I64, got {other:?}"),
    }
}
