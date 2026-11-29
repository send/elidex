//! [`VmError`] / [`VmErrorKind`] — VM execution errors.
//!
//! Extracted from `vm/value.rs` to keep that file under the
//! 1000-line convention.  Re-exported from `value` so downstream
//! code that uses `value::VmError` keeps compiling unchanged.

use std::fmt;

use super::value::{JsValue, StringId};

/// The message of a [`VmErrorKind::ResourceLimit`] error, and of the
/// `RangeError` it materialises as (P0 umbrella §4 C-3,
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
    /// A resource limit: a probe found too little stack for the step it
    /// guards, and the step was interrupted there (a throw completion; P0
    /// umbrella §4 C-1, `docs/plans/2026-11-vm-stack-safety-guard-p0.md`).
    /// Built only by [`VmError::resource_limit`]; nothing rewrites it, so
    /// [`VmError::is_resource_limit`] holds until a consumer surfaces it
    /// (C-3).  `vm_error_to_thrown` materialises it as a `RangeError` with
    /// `STACK_EXHAUSTED_MSG`.  Not a spec error kind: no spec defines a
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

impl VmErrorKind {
    /// The JS error class a kind materialises as in `vm_error_to_thrown`
    /// (ECMA-262 §20.5.5 NativeError names + `Error`'s subclasses), or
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

impl VmError {
    /// The "report an exception" stand-in (WHATWG HTML §8.1.4.6 "report an
    /// exception") for an error that has no caller to surface to: a listener
    /// that threw, a promise reaction whose owner is already settled.  The
    /// embedder-side diagnostic channel is deferred to
    /// `#11-embedder-diagnostic-channel`; until then the report is one
    /// `[<origin>] <Debug form>` line on stderr.
    pub(crate) fn report_exception(&self, origin: &str) {
        eprintln!("[{origin}] {self:?}");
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
