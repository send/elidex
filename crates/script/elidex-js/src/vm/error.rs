//! [`VmError`] / [`VmErrorKind`] — VM execution errors.
//!
//! Extracted from `vm/value.rs` to keep that file under the
//! 1000-line convention.  Re-exported from `value` so downstream
//! code that uses `value::VmError` keeps compiling unchanged.

use std::fmt;

use super::coerce;
use super::script_table::ScriptId;
use super::value::{JsValue, ObjectId, ObjectKind, PropertyKey, StringId, ThrowScript};
use super::VmInner;

/// The message of the [`VmErrorKind::ResourceLimit`] error of a stack probe
/// and of the limit on JS frames and the value stack, and
/// of the `RangeError` it materialises as (P0 umbrella §4 C-3,
/// `docs/plans/2026-11-vm-stack-safety-guard-p0.md`).  VM-defined wording:
/// no spec defines a resource limit.
pub const STACK_EXHAUSTED_MSG: &str = "Maximum call stack size exceeded";

/// The message of the [`VmErrorKind::ResourceLimit`] error of a concatenation
/// that the string pool has no room for.  VM-defined wording: ECMA-262 sets no
/// limit on the strings of an agent.  `WellKnownStrings` holds it, so the pool has
/// it whenever the error is made.
pub(crate) const CONCATENATION_LIMIT_MSG: &str = "There is no room for the concatenated string";

/// The classes of error object that the VM makes (ECMA-262 §20.5; WebAssembly
/// JavaScript Interface §5.10).  Each has its prototype in
/// `VmInner::error_prototypes`, read with `VmInner::error_prototype_of`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ErrorClass {
    Error,
    EvalError,
    RangeError,
    ReferenceError,
    SyntaxError,
    TypeError,
    UriError,
    AggregateError,
    #[cfg(feature = "engine")]
    WasmCompileError,
    #[cfg(feature = "engine")]
    WasmLinkError,
    #[cfg(feature = "engine")]
    WasmRuntimeError,
}

impl ErrorClass {
    #[cfg(feature = "engine")]
    pub(crate) const COUNT: usize = Self::WasmRuntimeError as usize + 1;
    #[cfg(not(feature = "engine"))]
    pub(crate) const COUNT: usize = Self::AggregateError as usize + 1;

    /// The `name` of the class.
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Error => "Error",
            Self::EvalError => "EvalError",
            Self::RangeError => "RangeError",
            Self::ReferenceError => "ReferenceError",
            Self::SyntaxError => "SyntaxError",
            Self::TypeError => "TypeError",
            Self::UriError => "URIError",
            Self::AggregateError => "AggregateError",
            #[cfg(feature = "engine")]
            Self::WasmCompileError => "CompileError",
            #[cfg(feature = "engine")]
            Self::WasmLinkError => "LinkError",
            #[cfg(feature = "engine")]
            Self::WasmRuntimeError => "RuntimeError",
        }
    }
}

/// An error raised during VM execution.
#[derive(Debug)]
pub struct VmError {
    pub kind: VmErrorKind,
    pub message: Box<str>,
    /// The script that was active when the exception was thrown. Set once
    /// (`VmInner::record_script`), and nothing on the way changes it.
    pub(super) script: ThrowScript,
}

#[cfg(target_pointer_width = "64")]
const _: () = assert!(
    size_of::<VmError>() == 40 && size_of::<Result<JsValue, VmError>>() == 40,
    "every call returns one"
);

/// The kind of VM error.
#[derive(Debug)]
pub enum VmErrorKind {
    TypeError,
    ReferenceError,
    RangeError,
    SyntaxError,
    /// A URI encoding/decoding error.
    UriError,
    /// A user `throw` value — the thrown JS value is preserved.
    ThrowValue(JsValue),
    /// Internal VM error (should not occur in correct programs).
    InternalError,
    /// Compilation error.
    CompileError,
    /// A stack probe failed, a frame or the value stack reached its limit
    /// (`resource_limit::check_frame`), compilation exceeded a bytecode
    /// limit, or the string pool has no room for a concatenation.
    /// The step was interrupted there (a throw completion; P0
    /// umbrella §4 C-1, `docs/plans/2026-11-vm-stack-safety-guard-p0.md`).
    /// Built by [`VmError::resource_limit`],
    /// `VmError::no_room_for_concatenation`, and from a compiler error of
    /// that kind, whose text it keeps; nothing rewrites it, so
    /// [`VmError::is_resource_limit`] holds until a consumer surfaces it
    /// (C-3).  `vm_error_to_thrown` materialises it as a `RangeError` with
    /// the same message.  Not a spec error kind: no spec defines a
    /// resource limit (VM-defined).
    ResourceLimit,
    /// A DOMException (WHATWG WebIDL §3.14).  The `name` field holds
    /// the interned spec name (e.g. `"SyntaxError"`,
    /// `"HierarchyRequestError"`) — distinct from JS `SyntaxError`
    /// even when they share the literal string.  `message` lives on
    /// the parent `VmError.message` field.
    ///
    /// `vm_error_to_thrown` materialises the variant into a proper
    /// `DOMException` instance with `DOMException.prototype` in its
    /// chain and `name` / `message` / `code` resolvable through
    /// prototype accessors (side-table `dom_exception_states`).
    DomException {
        name: StringId,
    },
}

impl fmt::Display for VmError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let prefix: &str = match &self.kind {
            VmErrorKind::ThrowValue(_) => "Uncaught",
            VmErrorKind::InternalError => "InternalError",
            VmErrorKind::CompileError => "CompileError",
            // Display uses a fixed label — the actual interned name is
            // consumed when `vm_error_to_thrown` builds the JS-visible
            // instance.  Rust-side logging (swallowed-callback traces)
            // just sees `"DOMException: <message>"`.
            VmErrorKind::DomException { .. } => "DOMException",
            kind => kind.error_class().map_or("Error", ErrorClass::name),
        };
        write!(f, "{prefix}: {}", self.message)
    }
}

impl std::error::Error for VmError {}

/// What went wrong while compiling keeps its kind and its text.  The kind
/// matters because a resource limit is not a verdict about the source
/// (ECMA-262 §17 paragraph 3: not an early error).
impl From<crate::compiler::CompileError> for VmError {
    fn from(error: crate::compiler::CompileError) -> Self {
        use crate::compiler::CompileErrorKind;
        let kind = match error.kind {
            CompileErrorKind::Syntax => VmErrorKind::CompileError,
            CompileErrorKind::ResourceLimit => VmErrorKind::ResourceLimit,
        };
        Self::new(kind, error.message)
    }
}

impl VmErrorKind {
    /// The error class a kind materialises as in `vm_error_to_thrown`
    /// (ECMA-262 §20.5.5 Native Error Types Used in This Standard), or
    /// `None` for a kind with no such class of its own (`ThrowValue`,
    /// `InternalError`, `DomException`).  The one mapping
    /// shared by `Display` and `vm_error_to_thrown`.
    pub(crate) fn error_class(&self) -> Option<ErrorClass> {
        match self {
            Self::TypeError => Some(ErrorClass::TypeError),
            Self::ReferenceError => Some(ErrorClass::ReferenceError),
            Self::RangeError | Self::ResourceLimit => Some(ErrorClass::RangeError),
            // A source that does not parse is a SyntaxError (ECMA-262 §16.1.5).
            Self::SyntaxError | Self::CompileError => Some(ErrorClass::SyntaxError),
            Self::UriError => Some(ErrorClass::UriError),
            _ => None,
        }
    }
}

impl VmInner {
    /// The prototype of `class`; `None` before the class is registered.
    pub(crate) fn error_prototype_of(&self, class: ErrorClass) -> Option<ObjectId> {
        self.error_prototypes[class as usize]
    }

    /// The entry point of HTML *report an exception* (§8.1.4.6) that P0a-1's
    /// callers use, for an error that has no caller to surface to: a
    /// classic script that failed (`ElidexJsEngine::eval`), a
    /// listener that threw, an event handler whose source does not parse, a promise reaction whose owner is already settled,
    /// an `unhandledrejection` listener that threw.  Reporters that do not
    /// come here are the remainder of `#11-html-report-an-exception`: the timer
    /// callback (`natives_timer.rs`) and observer callbacks
    /// (`host/observer_common.rs`), which call [`Self::write_to_console`], and
    /// the `queueMicrotask` callback (`natives_promise.rs` `run_callback`),
    /// custom-element callbacks (`host/custom_elements/flush.rs`) and the
    /// `Uncaught (in promise)` line, which print directly.
    ///
    /// Implements step 7.3 only in part: the developer-console report, whose
    /// stand-in is one `[<origin>] <`[`Self::exception_text`]`>` line on
    /// stderr (the embedder-side channel is `#11-embedder-diagnostic-channel`);
    /// and a no-script reading of step 2's error information
    /// ([`Self::exception_text`]; its text format is VM-defined).  Step 7.1
    /// ("set errorInfo\[error\] to null") is moot for a text-only stand-in: the
    /// report carries no error object.  Missing:
    /// step 1 (`notHandled`), steps 3-5 (the running script, muted errors,
    /// `omitError`), step 6 (error reporting mode and the `ErrorEvent` fired
    /// at the global, with its `notHandled` result) and step 7.2 (the worker's
    /// error event) — receiver `#11-html-report-an-exception`.
    pub(crate) fn report_exception(&mut self, origin: &str, error: &VmError) {
        #[cfg(test)]
        report_count::bump();
        let text = self.exception_text(error);
        self.write_to_console(&format!("[{origin}] {text}"));
    }

    /// Write one line about a page's error to the stand-in of the developer
    /// console, stderr (`#11-embedder-diagnostic-channel`).
    #[cfg_attr(
        not(test),
        expect(clippy::unused_self, reason = "the line belongs to one VM")
    )]
    pub(crate) fn write_to_console(&mut self, text: &str) {
        #[cfg(test)]
        self.console_lines.push(text.to_owned());
        eprintln!("{text}");
    }

    /// The diagnostic text of `error`, running NO user script (the report
    /// path must not re-enter the script that just failed).  The text is
    /// VM-defined (HTML §8.1.4.6 *extract error information* step 3
    /// asks for "implementation-defined values derived from exception").
    ///
    /// A non-`ThrowValue` error is its `Display` text.  A thrown primitive is
    /// formatted directly.  A thrown object is not asked whether it is an
    /// error:
    ///
    /// 1. a DOMException reads its `name` / `message` from
    ///    `dom_exception_states` (engine feature);
    /// 2. any other object renders from its `name` / `message`
    ///    ([`Self::name_message_text`]);
    /// 3. if that gives no text, the `Debug` form.
    pub(crate) fn exception_text(&mut self, error: &VmError) -> String {
        let VmErrorKind::ThrowValue(value) = &error.kind else {
            return error.to_string();
        };
        let text = match *value {
            JsValue::Object(id) => self
                .dom_exception_text(id)
                .or_else(|| self.name_message_text(id)),
            primitive => {
                let id = coerce::to_display_string(self, primitive);
                Some(self.strings.get_utf8(id))
            }
        };
        match text {
            Some(text) => format!("Uncaught {text}"),
            None => format!("{error:?}"),
        }
    }

    /// The text of a thrown object from its `name` and `message`, each read
    /// only as a data property holding a primitive, own or inherited
    /// ([`Self::data_property_text`]): an accessor or an object-valued
    /// property would need a getter call or a `ToString`, so it reads as
    /// absent.  They are joined as `Error.prototype.toString` (ECMA-262
    /// §20.5.3.4 steps 4 and 6-9) joins them, an unreadable `name` being
    /// `"Error"` and an unreadable `message` empty.  `None` when neither is
    /// readable (there the default `"Error"` would misname the object) or
    /// when the joined text is empty.
    fn name_message_text(&mut self, id: ObjectId) -> Option<String> {
        let name = self.data_property_text(id, self.well_known.name);
        let message = self.data_property_text(id, self.well_known.message);
        if name.is_none() && message.is_none() {
            return None;
        }
        let name = name.unwrap_or_else(|| "Error".to_string());
        let message = message.unwrap_or_default();
        Some(join_name_message(name, message)).filter(|text| !text.is_empty())
    }

    /// Whether `id` has an `[[ErrorData]]` slot: an object an Error constructor
    /// made (ECMA-262 §20.5.4), or a DOMException (WebIDL §3.14.1).
    pub(crate) fn has_error_data(&self, id: ObjectId) -> bool {
        match self.get_object(id).kind {
            ObjectKind::Error => true,
            #[cfg(feature = "engine")]
            ObjectKind::PlatformObject(slots) => slots.error_data(),
            _ => false,
        }
    }

    /// A thrown DOMException's text, read from its engine-side state
    /// (`dom_exception_states`: its `name` / `message` are prototype accessors,
    /// which [`Self::name_message_text`] does not call), joined as
    /// `Error.prototype.toString` joins them.  `None` for any other object.
    #[cfg(feature = "engine")]
    fn dom_exception_text(&self, id: ObjectId) -> Option<String> {
        let state = self.dom_exception_states.get(&id)?;
        Some(join_name_message(
            self.strings.get_utf8(state.name),
            self.strings.get_utf8(state.message),
        ))
    }

    #[cfg(not(feature = "engine"))]
    #[allow(clippy::unused_self)]
    fn dom_exception_text(&self, _id: ObjectId) -> Option<String> {
        None
    }

    /// The text of `id`'s `key` property when it is a data property holding a
    /// primitive other than `undefined`; `None` for an accessor, an
    /// object-valued property, or an absent one.  Calls no getter and no
    /// `toString`. Only primitives reach the formatter.
    fn data_property_text(&mut self, id: ObjectId, key: StringId) -> Option<String> {
        match super::property_lookup::data_without_getters_or_host(
            self,
            id,
            PropertyKey::String(key),
        )? {
            JsValue::Empty | JsValue::Undefined | JsValue::Object(_) => None,
            primitive => {
                let id = coerce::to_display_string(self, primitive);
                Some(self.strings.get_utf8(id))
            }
        }
    }
}

impl VmError {
    pub(super) fn new(kind: VmErrorKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into().into_boxed_str(),
            script: ThrowScript::UNSET,
        }
    }

    /// The same error, with `script` as its script if it has none yet.
    pub(super) fn or_script(mut self, script: Option<ScriptId>) -> Self {
        if self.script == ThrowScript::UNSET {
            self.script = script.into();
        }
        self
    }

    /// Build a VmError carrying a user-thrown JS value.  Used to propagate
    /// `throw expr` and reject-forwarded reasons through the call stack
    /// without coercing them back to strings.
    ///
    /// A generic `message` is attached for diagnostic paths that log via
    /// the `Display` impl (timer / microtask callback swallow paths) —
    /// otherwise `"Uncaught: "` with an empty tail would hit stderr.
    /// Callers that want a richer message (e.g. the value's display form)
    /// can build a `VmError` directly.
    pub fn throw(value: JsValue) -> Self {
        Self::new(VmErrorKind::ThrowValue(value), "JavaScript value thrown")
    }

    /// The thrown JS value, or `undefined` for an error that holds none. For
    /// rooting an error across a call that may collect.
    pub(crate) fn thrown_value(&self) -> JsValue {
        match self.kind {
            VmErrorKind::ThrowValue(value) => value,
            _ => JsValue::Undefined,
        }
    }

    pub fn type_error(message: impl Into<String>) -> Self {
        Self::new(VmErrorKind::TypeError, message)
    }

    /// Single source of truth for the `"Failed to construct '{name}':
    /// Illegal constructor"` TypeError raised for a
    /// [`super::value::CallShape::IllegalConstructor`] native — a WebIDL
    /// interface object that declares no constructor operation and so
    /// throws in BOTH `[[Call]]` and `[[Construct]]` modes (WebIDL §3.7.1
    /// (Interface object) creation algorithm step 1.1).  Called from the
    /// two gate chokepoints (`call_dispatch` bare-call arm +
    /// `VmInner::admit_construct`, which both `[[Construct]]` entries
    /// -- `do_new` and `construct_synchronous` -- call); keeping the
    /// message here prevents the two sites from drifting (the
    /// two-chokepoint hazard).  The wording is
    /// not spec-prescribed (§3.7.1 mandates only "throw a TypeError");
    /// matches Chrome's WebIDL surface.
    pub fn illegal_constructor(name: &str) -> Self {
        Self::new(
            VmErrorKind::TypeError,
            format!("Failed to construct '{name}': Illegal constructor"),
        )
    }

    pub fn reference_error(message: impl Into<String>) -> Self {
        Self::new(VmErrorKind::ReferenceError, message)
    }

    pub fn syntax_error(message: impl Into<String>) -> Self {
        Self::new(VmErrorKind::SyntaxError, message)
    }

    pub fn range_error(message: impl Into<String>) -> Self {
        Self::new(VmErrorKind::RangeError, message)
    }

    /// The resource-limit error (P0 umbrella §4 C-1): kind
    /// [`VmErrorKind::ResourceLimit`], message `STACK_EXHAUSTED_MSG`.
    pub fn resource_limit() -> Self {
        Self::new(VmErrorKind::ResourceLimit, STACK_EXHAUSTED_MSG)
    }

    /// The string pool has no room for a concatenation: kind
    /// [`VmErrorKind::ResourceLimit`], message `CONCATENATION_LIMIT_MSG`.
    pub(crate) fn no_room_for_concatenation() -> Self {
        Self::new(VmErrorKind::ResourceLimit, CONCATENATION_LIMIT_MSG)
    }

    /// True for a [`VmErrorKind::ResourceLimit`] error only — the one test a
    /// consumer applies (P0 umbrella §4 "Applying it").  A script's own
    /// `RangeError` (kind `RangeError`, or a thrown `RangeError` object as
    /// `ThrowValue`) is not one.
    pub fn is_resource_limit(&self) -> bool {
        matches!(self.kind, VmErrorKind::ResourceLimit)
    }

    pub fn uri_error(message: impl Into<String>) -> Self {
        Self::new(VmErrorKind::UriError, message)
    }

    pub fn internal(message: impl Into<String>) -> Self {
        Self::new(VmErrorKind::InternalError, message)
    }

    /// Build a DOMException-flavoured `VmError`.  `name` is a
    /// pre-interned `StringId` (lookup on `WellKnownStrings` —
    /// `dom_exc_*` fields) — the call site stays allocation-free on
    /// the hot throw path.  `vm_error_to_thrown` consumes the variant
    /// and hands the caller a `DOMException` instance whose
    /// `.name` / `.message` / `.code` accessors read from
    /// `VmInner::dom_exception_states` (WebIDL §3.6.8).
    pub fn dom_exception(name: StringId, message: impl Into<String>) -> Self {
        Self::new(VmErrorKind::DomException { name }, message)
    }
}

/// `Error.prototype.toString` (ECMA-262 §20.5.3.4) steps 7-9: an empty part
/// is dropped.
fn join_name_message(name: String, message: String) -> String {
    match (name.is_empty(), message.is_empty()) {
        (true, _) => message,
        (false, true) => name,
        (false, false) => format!("{name}: {message}"),
    }
}

/// Test-only: read [`VmInner::write_to_console`] and script in one order.
#[cfg(test)]
impl VmInner {
    /// Define the global function `mark(text)`, which adds `text` to the lines.
    pub(crate) fn install_console_mark(&mut self) {
        use super::shape::PropertyAttrs;
        use super::value::PropertyValue;

        let mark = self.create_native_function("mark", |ctx, _, args| {
            let text = args.first().copied().unwrap_or(JsValue::Undefined);
            let id = coerce::to_string(ctx.vm, text)?;
            let text = ctx.vm.strings.get_utf8(id);
            ctx.vm.console_lines.push(text);
            Ok(JsValue::Undefined)
        });
        let name = self.strings.intern("mark");
        self.define_global_property(
            name,
            PropertyValue::Data(JsValue::Object(mark)),
            PropertyAttrs::DATA,
        );
    }

    /// The lines and marks since the last call, in order.
    pub(crate) fn take_console_lines(&mut self) -> Vec<String> {
        std::mem::take(&mut self.console_lines)
    }
}

/// Test-only count of [`VmInner::report_exception`] calls on this thread, so a
/// cell can assert a report happened (or, for a non-final owner, did not).
#[cfg(test)]
pub(crate) mod report_count {
    use std::cell::Cell;

    thread_local! {
        static REPORTS: Cell<u32> = const { Cell::new(0) };
    }

    pub(super) fn bump() {
        REPORTS.with(|n| n.set(n.get() + 1));
    }

    /// Run `body` and return its value with the number of reports it made.
    pub(crate) fn count<R>(body: impl FnOnce() -> R) -> (R, u32) {
        let before = REPORTS.with(Cell::get);
        let value = body();
        (value, REPORTS.with(Cell::get) - before)
    }
}
