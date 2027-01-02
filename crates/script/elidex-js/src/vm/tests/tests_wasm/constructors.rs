use super::{eval_bool, Vm, ANSWER_MODULE_BYTES_JS, EMPTY_MODULE_BYTES_JS};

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
    super::super::assert_ctor_requires_new(
        "WebAssembly.Global({value:'i32', mutable:false}, 0)",
        "Global",
    );
}

#[test]
fn instance_ctor_requires_new() {
    // Gate fires at dispatch before arg coercion, so the missing
    // required `WebAssembly.Module` argument never reaches its
    // brand check.
    super::super::assert_ctor_requires_new("WebAssembly.Instance()", "Instance");
}

#[test]
fn memory_ctor_requires_new() {
    super::super::assert_ctor_requires_new("WebAssembly.Memory({initial: 1})", "Memory");
}

#[test]
fn table_ctor_requires_new() {
    super::super::assert_ctor_requires_new(
        "WebAssembly.Table({element: 'anyfunc', initial: 0})",
        "Table",
    );
}

#[test]
fn worker_instantiates_and_calls_an_export() {
    super::super::tests_worker::with_worker_vm("wasm", "https://example.org/w.js", true, |vm| {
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
