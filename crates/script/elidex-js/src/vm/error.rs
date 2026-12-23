//! [`VmError`] / [`VmErrorKind`] — VM execution errors.
//!
//! Extracted from `vm/value.rs` to keep that file under the
//! 1000-line convention.  Re-exported from `value` so downstream
//! code that uses `value::VmError` keeps compiling unchanged.

use std::fmt;

use super::coerce::{self, PropertyResult};
use super::value::{JsValue, ObjectId, ObjectKind, PropertyKey, StringId};
use super::VmInner;

/// The message of a stack probe's [`VmErrorKind::ResourceLimit`] error, and
/// of the `RangeError` it materialises as (P0 umbrella §4 C-3,
/// `docs/plans/2026-11-vm-stack-safety-guard-p0.md`).  VM-defined wording:
/// no spec defines a resource limit.
pub const STACK_EXHAUSTED_MSG: &str = "Maximum call stack size exceeded";

/// An error raised during VM execution.
#[derive(Debug)]
pub struct VmError {
    pub kind: VmErrorKind,
    pub message: String,
}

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
    /// A stack probe failed or compilation exceeded a bytecode limit.
    /// The step was interrupted there (a throw completion; P0
    /// umbrella §4 C-1, `docs/plans/2026-11-vm-stack-safety-guard-p0.md`).
    /// Built by [`VmError::resource_limit`], and from a compiler error of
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
            kind => kind.js_error_class().unwrap_or("Error"),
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
        Self {
            kind: match error.kind {
                CompileErrorKind::Syntax => VmErrorKind::CompileError,
                CompileErrorKind::ResourceLimit => VmErrorKind::ResourceLimit,
            },
            message: error.message,
        }
    }
}

impl VmErrorKind {
    /// The JS error class a kind materialises as in `vm_error_to_thrown`
    /// (ECMA-262 §20.5.5 Native Error Types Used in This Standard), or
    /// `None` for a kind with no such class of its own (`ThrowValue`,
    /// `InternalError`, `CompileError`, `DomException`).  The one mapping
    /// shared by `Display` and `vm_error_to_thrown`.
    pub(crate) fn js_error_class(&self) -> Option<&'static str> {
        match self {
            Self::TypeError => Some("TypeError"),
            Self::ReferenceError => Some("ReferenceError"),
            Self::RangeError | Self::ResourceLimit => Some("RangeError"),
            Self::SyntaxError => Some("SyntaxError"),
            Self::UriError => Some("URIError"),
            _ => None,
        }
    }
}

impl VmInner {
    /// The entry point of HTML *report an exception* (§8.1.4.6) that P0a-1's
    /// callers use, for an error that has no caller to surface to: a
    /// classic script that failed (`ElidexJsEngine::eval`), a
    /// listener that threw, an event handler whose source does not parse, a promise reaction whose owner is already settled,
    /// an `unhandledrejection` listener that threw.  Reporters that still
    /// print directly are the remainder of `#11-html-report-an-exception`: the
    /// `queueMicrotask` callback (`natives_promise.rs` `run_callback`), the
    /// timer callback (`natives_timer.rs`), custom-element callbacks
    /// (`host/custom_elements/flush.rs`), observer callbacks
    /// (`host/observer_common.rs`) and the `Uncaught (in promise)` line.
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
        eprintln!("[{origin}] {text}");
    }

    /// The diagnostic text of `error`, running NO user script (the report
    /// path must not re-enter the script that just failed).  A non-`ThrowValue`
    /// error is its `Display` text.  A thrown primitive is formatted directly.
    /// A thrown Error-like object ([`Self::is_error_like`]) renders as
    /// ECMA-262 `Error.prototype.toString` does, except that `name` /
    /// `message` are read with
    /// [`coerce::get_property`] and used only when they are data properties
    /// holding a primitive: an accessor or an object-valued property would
    /// need a getter call or a ToString, so it reads as absent.  A thrown
    /// DOMException reads its `name` / `message` from
    /// `dom_exception_states` (engine feature).  Any other
    /// thrown object falls back to the `Debug` form.
    pub(crate) fn exception_text(&mut self, error: &VmError) -> String {
        let VmErrorKind::ThrowValue(value) = &error.kind else {
            return error.to_string();
        };
        let text = match *value {
            JsValue::Object(id) => self
                .dom_exception_text(id)
                .or_else(|| self.error_like_text(id)),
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

    /// `Error.prototype.toString` (ECMA-262 §20.5.3.4 steps 3–9) over the
    /// no-script reads of [`Self::exception_text`]; `None` for an object that
    /// is not Error-like ([`Self::is_error_like`]) or whose `name` and
    /// `message` are both unreadable (accessors: a DOMException), where the
    /// spec's default `"Error"` would misname it.
    fn error_like_text(&mut self, id: ObjectId) -> Option<String> {
        if !self.is_error_like(id) {
            return None;
        }
        let name = self.data_property_text(id, self.well_known.name);
        let message = self.data_property_text(id, self.well_known.message);
        if name.is_none() && message.is_none() {
            return None;
        }
        let name = name.unwrap_or_else(|| "Error".to_string());
        let message = message.unwrap_or_default();
        Some(join_name_message(name, message))
    }

    /// A thrown DOMException's text, read from its engine-side state
    /// (`dom_exception_states`: its `name` / `message` are prototype accessors,
    /// which [`Self::error_like_text`] must not call), joined as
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

    /// Whether `id` carries error data: a VM-built [`ObjectKind::Error`], or
    /// an object with `Error.prototype` on its prototype chain (what the
    /// `Error` constructors allocate).  A plain prototype walk: no
    /// `Symbol.hasInstance`, no trap.
    fn is_error_like(&self, id: ObjectId) -> bool {
        let object_of = |id: ObjectId| self.objects.get(id.0 as usize).and_then(Option::as_ref);
        let Some(obj) = object_of(id) else {
            return false;
        };
        if matches!(obj.kind, ObjectKind::Error { .. }) {
            return true;
        }
        let Some(error_prototype) = self.error_prototype else {
            return false;
        };
        let mut current = obj.prototype;
        for _ in 0..coerce::PROTO_CHAIN_LIMIT {
            match current {
                Some(p) if p == error_prototype => return true,
                Some(p) => current = object_of(p).and_then(|o| o.prototype),
                None => return false,
            }
        }
        false
    }

    /// The text of `id`'s `key` property when it is a data property holding a
    /// primitive other than `undefined`; `None` for an accessor, an
    /// object-valued property, or an absent one.  Calls no getter and no
    /// `toString` ([`coerce::get_property`] returns a getter uncalled, and
    /// `to_display_string` runs script only for an object, excluded here).
    fn data_property_text(&mut self, id: ObjectId, key: StringId) -> Option<String> {
        match coerce::get_property(self, id, PropertyKey::String(key))? {
            PropertyResult::Data(JsValue::Empty | JsValue::Undefined | JsValue::Object(_))
            | PropertyResult::Getter(_) => None,
            PropertyResult::Data(primitive) => {
                let id = coerce::to_display_string(self, primitive);
                Some(self.strings.get_utf8(id))
            }
        }
    }
}

impl VmError {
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
        Self {
            kind: VmErrorKind::ThrowValue(value),
            message: "JavaScript value thrown".to_string(),
        }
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
        Self {
            kind: VmErrorKind::TypeError,
            message: message.into(),
        }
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
        Self {
            kind: VmErrorKind::TypeError,
            message: format!("Failed to construct '{name}': Illegal constructor"),
        }
    }

    pub fn reference_error(message: impl Into<String>) -> Self {
        Self {
            kind: VmErrorKind::ReferenceError,
            message: message.into(),
        }
    }

    pub fn syntax_error(message: impl Into<String>) -> Self {
        Self {
            kind: VmErrorKind::SyntaxError,
            message: message.into(),
        }
    }

    pub fn range_error(message: impl Into<String>) -> Self {
        Self {
            kind: VmErrorKind::RangeError,
            message: message.into(),
        }
    }

    /// The resource-limit error (P0 umbrella §4 C-1): kind
    /// [`VmErrorKind::ResourceLimit`], message `STACK_EXHAUSTED_MSG`.
    pub fn resource_limit() -> Self {
        Self {
            kind: VmErrorKind::ResourceLimit,
            message: STACK_EXHAUSTED_MSG.to_string(),
        }
    }

    /// True for a [`VmErrorKind::ResourceLimit`] error only — the one test a
    /// consumer applies (P0 umbrella §4 "Applying it").  A script's own
    /// `RangeError` (kind `RangeError`, or a thrown `RangeError` object as
    /// `ThrowValue`) is not one.
    pub fn is_resource_limit(&self) -> bool {
        matches!(self.kind, VmErrorKind::ResourceLimit)
    }

    pub fn uri_error(message: impl Into<String>) -> Self {
        Self {
            kind: VmErrorKind::UriError,
            message: message.into(),
        }
    }

    pub fn internal(message: impl Into<String>) -> Self {
        Self {
            kind: VmErrorKind::InternalError,
            message: message.into(),
        }
    }

    /// Build a DOMException-flavoured `VmError`.  `name` is a
    /// pre-interned `StringId` (lookup on `WellKnownStrings` —
    /// `dom_exc_*` fields) — the call site stays allocation-free on
    /// the hot throw path.  `vm_error_to_thrown` consumes the variant
    /// and hands the caller a `DOMException` instance whose
    /// `.name` / `.message` / `.code` accessors read from
    /// `VmInner::dom_exception_states` (WebIDL §3.6.8).
    pub fn dom_exception(name: StringId, message: impl Into<String>) -> Self {
        Self {
            kind: VmErrorKind::DomException { name },
            message: message.into(),
        }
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
