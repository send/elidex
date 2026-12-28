//! The VM's builtin prototypes and host objects are traced by the collector:
//! they stay usable after a collection, whatever script has done to the global
//! bindings through which they were first reachable.

#![cfg(feature = "engine")]
#![allow(unsafe_code)]

use elidex_api_sw::{SwClientUpdate, SwState};
use elidex_ecs::{Attributes, EcsDom};
use elidex_script_session::SessionCore;

use super::super::test_helpers::bind_vm;
use super::super::value::{ErrorClass, JsValue, ObjectId};
use super::super::Vm;
use super::tests_service_worker_client::{deliver_registered, url, with_vm, SCOPE};
use super::tests_wasm::{IMPORT_MODULE_BYTES_JS, TRAP_MODULE_BYTES_JS};

/// `(module (table 1 funcref) (memory 1) (global i32 (i32.const 7))`
/// `(export "m" (memory 0)) (export "t" (table 0)) (export "g" (global 0)))`
const EXPORTS_MODULE_BYTES_JS: &str = "new Uint8Array([\
     0,0x61,0x73,0x6d,1,0,0,0,\
     4,4,1,0x70,0,1,\
     5,3,1,0,1,\
     6,6,1,0x7f,0,0x41,7,0x0b,\
     7,13,3,1,0x6d,2,0,1,0x74,1,0,1,0x67,3,0\
     ]).buffer";

fn with_doc_vm(f: impl FnOnce(&mut Vm)) {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let html = dom.create_element_ownerless_fixture("html", Attributes::default());
    assert!(dom.append_child(doc, html));
    unsafe { bind_vm(&mut vm, &mut session, &mut dom, doc) };
    f(&mut vm);
    vm.unbind();
}

fn collect(vm: &mut Vm) {
    vm.inner.gc_enabled = true;
    vm.inner.collect_garbage();
}

fn assert_retained(vm: &Vm, id: ObjectId, what: &str) {
    assert!(
        vm.inner.objects[id.0 as usize].is_some(),
        "{what} must survive a collection"
    );
}

fn assert_true(vm: &mut Vm, source: &str) {
    let value = vm.eval(source).unwrap();
    assert!(
        matches!(value, JsValue::Boolean(true)),
        "`{source}` evaluated to {value:?}"
    );
}

fn assert_prototype(vm: &mut Vm, expr: &str, expected: ObjectId) {
    let value = vm.eval(&format!("Object.getPrototypeOf({expr})")).unwrap();
    assert!(
        matches!(value, JsValue::Object(id) if id == expected),
        "prototype of `{expr}`: {value:?}, expected {expected:?}"
    );
}

/// Run `setup`, replace the binding `global`, collect, check that `prototype`
/// is retained, then run `make` (which leaves the object in `globalThis.made`)
/// and check the object's prototype and `usable`.
fn check_prototype(
    prototype: impl FnOnce(&Vm) -> Option<ObjectId>,
    global: &str,
    setup: &str,
    make: &str,
    usable: &str,
) {
    with_doc_vm(|vm| {
        let proto = prototype(vm).expect("prototype registered");
        vm.eval(setup).unwrap();
        vm.eval(&format!("{global} = 1;")).unwrap();
        collect(vm);
        assert_retained(vm, proto, "the interface prototype");
        vm.eval(make).unwrap();
        assert_prototype(vm, "made", proto);
        assert_true(vm, usable);
    });
}

#[test]
fn file_list_prototype_traced_for_data_transfer_files() {
    check_prototype(
        |vm| vm.inner.file_list_prototype,
        "FileList",
        "",
        "globalThis.made = new DataTransfer().files;",
        "made.length === 0 && made.item(0) === null",
    );
}

#[test]
fn file_list_prototype_traced_for_input_files() {
    check_prototype(
        |vm| vm.inner.file_list_prototype,
        "FileList",
        "globalThis.input = document.createElement('input'); input.type = 'file';",
        "globalThis.made = input.files;",
        "made.length === 0 && made.item(0) === null",
    );
}

#[test]
fn wasm_module_prototype_traced() {
    check_prototype(
        |vm| vm.inner.wasm_module_prototype,
        "WebAssembly",
        "globalThis.compile = WebAssembly.compile;",
        &format!("compile({EXPORTS_MODULE_BYTES_JS}).then(m => {{ globalThis.made = m; }});"),
        "typeof made === 'object'",
    );
}

/// [`check_prototype`] for the object `pick` takes from an instantiation of
/// the exporting module.
fn check_instantiated(prototype: impl FnOnce(&Vm) -> Option<ObjectId>, pick: &str, usable: &str) {
    check_prototype(
        prototype,
        "WebAssembly",
        "globalThis.instantiate = WebAssembly.instantiate;",
        &format!(
            "instantiate({EXPORTS_MODULE_BYTES_JS}).then(r => {{ globalThis.made = {pick}; }});"
        ),
        usable,
    );
}

#[test]
fn wasm_instance_prototype_traced() {
    check_instantiated(
        |vm| vm.inner.wasm_instance_prototype,
        "r.instance",
        "typeof made.exports === 'object'",
    );
}

#[test]
fn wasm_memory_prototype_traced() {
    check_instantiated(
        |vm| vm.inner.wasm_memory_prototype,
        "r.instance.exports.m",
        "made.buffer.byteLength === 65536",
    );
}

#[test]
fn wasm_table_prototype_traced() {
    check_instantiated(
        |vm| vm.inner.wasm_table_prototype,
        "r.instance.exports.t",
        "made.length === 1",
    );
}

#[test]
fn wasm_global_prototype_traced() {
    check_instantiated(
        |vm| vm.inner.wasm_global_prototype,
        "r.instance.exports.g",
        "made.value === 7",
    );
}

#[test]
fn wasm_compile_error_prototype_traced() {
    check_prototype(
        |vm| vm.inner.error_prototype_of(ErrorClass::WasmCompileError),
        "WebAssembly",
        "globalThis.compile = WebAssembly.compile;",
        "compile(new Uint8Array([1, 2, 3, 4]).buffer).catch(e => { globalThis.made = e; });",
        "made instanceof Error && made.name === 'CompileError'",
    );
}

#[test]
fn wasm_link_error_prototype_traced() {
    check_prototype(
        |vm| vm.inner.error_prototype_of(ErrorClass::WasmLinkError),
        "WebAssembly",
        "globalThis.instantiate = WebAssembly.instantiate;",
        &format!("instantiate({IMPORT_MODULE_BYTES_JS}).catch(e => {{ globalThis.made = e; }});"),
        "made instanceof Error && made.name === 'LinkError'",
    );
}

#[test]
fn wasm_runtime_error_prototype_traced() {
    check_prototype(
        |vm| vm.inner.error_prototype_of(ErrorClass::WasmRuntimeError),
        "WebAssembly",
        "globalThis.instantiate = WebAssembly.instantiate;",
        &format!(
            "instantiate({TRAP_MODULE_BYTES_JS}).then(r => {{ \
                 try {{ r.instance.exports.trap(); }} catch (e) {{ globalThis.made = e; }} \
             }});"
        ),
        "made instanceof Error && made.name === 'RuntimeError'",
    );
}

/// [`check_prototype`] for the object `pick` takes from a registration
/// resolved after the collection.
fn check_service_worker_prototype(
    prototype: impl FnOnce(&Vm) -> Option<ObjectId>,
    global: &str,
    pick: &str,
    usable: &str,
) {
    with_vm(|vm| {
        let proto = prototype(vm).expect("prototype registered");
        vm.eval(&format!("{global} = 1;")).unwrap();
        collect(vm);
        assert_retained(vm, proto, "the interface prototype");
        vm.eval(&format!(
            "navigator.serviceWorker.register('sw.js').then(r => {{ globalThis.made = {pick}; }});"
        ))
        .unwrap();
        vm.drain_sw_client_requests();
        deliver_registered(vm, SwState::Installing);
        assert_prototype(vm, "made", proto);
        assert_true(vm, usable);
    });
}

#[test]
fn sw_registration_prototype_traced() {
    check_service_worker_prototype(
        |vm| vm.inner.sw_registration_prototype,
        "ServiceWorkerRegistration",
        "r",
        "typeof made.update === 'function'",
    );
}

#[test]
fn sw_worker_prototype_traced() {
    check_service_worker_prototype(
        |vm| vm.inner.sw_worker_prototype,
        "ServiceWorker",
        "r.installing",
        "made.state === 'installing'",
    );
}

#[test]
fn sw_container_traced() {
    with_vm(|vm| {
        vm.eval("navigator.serviceWorker.register('sw.js');")
            .unwrap();
        vm.drain_sw_client_requests();
        deliver_registered(vm, SwState::Activated);
        let container = vm.inner.sw_container.expect("container");
        vm.eval(
            "navigator.serviceWorker.tag = 'kept'; \
             navigator.serviceWorker.oncontrollerchange = function () { \
                 globalThis.seen = this.tag; \
             }; \
             navigator = 1;",
        )
        .unwrap();
        collect(vm);
        assert_retained(vm, container, "the ServiceWorkerContainer");
        vm.deliver_sw_client_update(SwClientUpdate::ControllerSet {
            scope: Some(url(SCOPE)),
        });
        assert_true(vm, "globalThis.seen === 'kept'");
    });
}
