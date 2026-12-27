//! `WebAssembly.CompileError` / `LinkError` / `RuntimeError` install
//! plus the [`wasm_error_to_js_value`] marshalling helper —
//! slot `#11-wasm-vm` / D-16, plan-memo §5 Stage 2.2.
//!
//! Per WASM JS API §5.10 "Error Objects", the 3 classes are
//! Error-subclass constructors with `name` / `message` / `stack` —
//! `instanceof Error` holds because each prototype chains to
//! `Error.prototype`.  §5.10 only enumerates the class set; the
//! cause→class mapping is:
//!
//! - `CompileError`: §5.1 step 3 ("If module is error, throw a
//!   CompileError exception") + §5.2 validate inner step 3 (when
//!   the prose flags compile failure)
//! - `LinkError`: `instantiate the core of a WebAssembly module`
//!   inner step 3 + setup-time link failure
//! - `RuntimeError`: §7.1 stack overflow (impl-defined per spec; elidex
//!   convention) + §7.2 OOM (impl-defined; `RangeError` is
//!   spec-prescribed only for `Memory.grow` / `Table.grow`
//!   algorithm-internal failures) + trap mapping
//!
//! See plan-memo §3 / §6 for the full per-row spec-prose citations
//! and `feedback_helper-prefer-upstream-machine-readable.md` for the
//! `webref body wasm-js-api-2 <anchor>` verification discipline.

use elidex_wasm_runtime::{WasmError, WasmErrorKind};

use super::super::super::error::{ErrorClass, VmError};
use super::super::super::natives::native_error_constructor;
use super::super::super::shape::PropertyAttrs;
use super::super::super::value::{JsValue, NativeContext, ObjectId, PropertyKey, PropertyValue};
use super::super::super::{NativeFn, VmInner};

impl VmInner {
    /// Install `CompileError`, `LinkError` and `RuntimeError` (WebAssembly
    /// JavaScript Interface §5.10) on `wasm_namespace`.
    ///
    /// # Panics
    ///
    /// Panics if `register_error_constructors` has not run.
    pub(in crate::vm) fn install_wasm_error_classes(&mut self, wasm_namespace: ObjectId) {
        let classes: [(ErrorClass, NativeFn); 3] = [
            (
                ErrorClass::WasmCompileError,
                native_error_constructor::<{ ErrorClass::WasmCompileError as usize }>,
            ),
            (
                ErrorClass::WasmLinkError,
                native_error_constructor::<{ ErrorClass::WasmLinkError as usize }>,
            ),
            (
                ErrorClass::WasmRuntimeError,
                native_error_constructor::<{ ErrorClass::WasmRuntimeError as usize }>,
            ),
        ];
        for (class, steps) in classes {
            let constructor = self.install_error_class(class, steps, PropertyAttrs::BUILTIN);
            let name = self.strings.intern(class.name());
            self.define_shaped_property(
                wasm_namespace,
                PropertyKey::String(name),
                PropertyValue::Data(JsValue::Object(constructor)),
                PropertyAttrs::METHOD,
            );
        }
    }
}

/// Marshal a [`WasmError`] from the engine-bridge layer into a JS
/// `WebAssembly.<class>` instance per WASM JS API §5.10 + the
/// elidex impl-defined trap-class convention (§7.1 stack-overflow /
/// §7.2 runtime OOM both map to `RuntimeError`).
///
/// Returns the constructed Error instance as a `JsValue::Object`.
/// The instance carries an own non-enumerable `message` data property
/// matching [`WasmError::message`]; `name` is inherited from the
/// matching prototype (`WebAssembly.CompileError.prototype.name` etc.).
///
/// # Spec-prose anchors
///
/// - `Compile`: WASM JS API §5.1 step 3 (`If module is error, throw
///   a CompileError exception`, anchor `#dom-module-module`)
/// - `Link`: WASM JS API §5.2 `instantiate the core of a WebAssembly
///   module` inner step 3 (anchor
///   `#instantiate-the-core-of-a-webassembly-module`)
/// - `Runtime`: WASM JS API §7.1 stack overflow (`#stack-overflow`,
///   impl-defined exception class) + §7.2 OOM (`#out-of-memory`) +
///   trap mapping (`§5.6 Exported Functions` trap conversion)
///
/// `WasmErrorKind` is `#[non_exhaustive]` per F1 R11 F12 — the
/// catch-all arm covers future-proposal kinds (e.g. Exception Handling
/// proposal `WasmException`) by mapping to `RuntimeError` until the
/// matching JS-side surface is added (defer slot
/// `#11-wasm-exception-handling`).
pub(crate) fn wasm_error_to_js_value(ctx: &mut NativeContext<'_>, err: &WasmError) -> JsValue {
    // `WasmErrorKind` is `#[non_exhaustive]` per F1 R11 F12.  We list
    // every known variant explicitly so the addition of a future
    // proposal kind (Exception Handling `WasmException` etc.) is a
    // compile-time review prompt — the wildcard arm is reserved for
    // the truly-unmatchable case and triggers `debug_assert!` so
    // dev/test builds catch silent JS-class drift.
    let class = match err.kind() {
        WasmErrorKind::Compile => ErrorClass::WasmCompileError,
        WasmErrorKind::Link => ErrorClass::WasmLinkError,
        WasmErrorKind::Runtime => ErrorClass::WasmRuntimeError,
        _ => {
            debug_assert!(
                false,
                "new WasmErrorKind variant unmapped to JS class — wire a Compile/Link/Runtime fanout decision per #11-wasm-exception-handling"
            );
            ErrorClass::WasmRuntimeError
        }
    };
    let prototype = ctx.vm.error_prototype_of(class);
    let instance = ctx.vm.create_error_object(prototype);
    let message_sid = ctx.intern(err.message());
    let message_key = PropertyKey::String(ctx.vm.well_known.message);
    ctx.vm.define_shaped_property(
        instance,
        message_key,
        PropertyValue::Data(JsValue::String(message_sid)),
        PropertyAttrs::METHOD,
    );
    JsValue::Object(instance)
}

/// Convenience: build a [`VmError::throw`] from a [`WasmError`] —
/// hands the caller a `Result<_, VmError>` that propagates the
/// constructed instance up the native call stack.
pub(crate) fn wasm_error_to_vm_error(ctx: &mut NativeContext<'_>, err: &WasmError) -> VmError {
    VmError::throw(wasm_error_to_js_value(ctx, err))
}
