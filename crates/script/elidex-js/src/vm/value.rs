//! JS value types for the elidex-js VM.
//!
//! All values are handle-based: strings and objects are indices into
//! VM-owned tables, making `JsValue` `Copy` and trivially `Send + Sync`.

mod dictionary;
pub use dictionary::PropertyDictionary;

use std::fmt;
use std::sync::Arc;

use super::frame::ThisEnvId;

// Coroutine runtime types live in `coroutine_types.rs` (split out to keep
// this file under the 1000-line convention).  Re-exported here so the
// ObjectKind variants + external callers resolve them via `value::` paths.
pub use super::coroutine_types::*;

// `VmError` / `VmErrorKind` live in `vm/error.rs` for the same reason.
// Re-exported here so the long-established `value::VmError` import path
// keeps working for downstream code without churn.
pub use super::error::{VmError, VmErrorKind};

// `ObjectKind` lives in `vm/object_kind.rs` (split out for the same
// 1000-line reason).  Re-exported so `value::ObjectKind` keeps
// resolving for the dozens of host modules and tests that import it.
pub use super::object_kind::ObjectKind;
#[cfg(feature = "engine")]
pub use super::object_kind::ObserverKind;

// ---------------------------------------------------------------------------
// Handle types (u32 indices into Vm tables)
// ---------------------------------------------------------------------------

/// Index into `Vm::strings` (StringPool).
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct StringId(pub(crate) u32);

impl fmt::Debug for StringId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "StringId({})", self.0)
    }
}

/// Index into `Vm::objects`.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct ObjectId(pub(crate) u32);

impl fmt::Debug for ObjectId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ObjectId({})", self.0)
    }
}

/// Index into `Vm::compiled_functions`.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct FuncId(pub(crate) u32);

impl fmt::Debug for FuncId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "FuncId({})", self.0)
    }
}

/// Index into `Vm::upvalues`.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct UpvalueId(pub(crate) u32);

impl fmt::Debug for UpvalueId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "UpvalueId({})", self.0)
    }
}

/// Index into `Vm::symbols`.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct SymbolId(pub(crate) u32);

impl fmt::Debug for SymbolId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "SymbolId({})", self.0)
    }
}

/// Index into `VmInner::bigints`.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct BigIntId(pub(crate) u32);

impl fmt::Debug for BigIntId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "BigIntId({})", self.0)
    }
}

/// A Symbol record stored in the VM's symbol table.
pub struct SymbolRecord {
    /// Optional description (e.g., `Symbol("foo")` → `"foo"`).
    pub description: Option<StringId>,
}

// ---------------------------------------------------------------------------
// PropertyKey — String or Symbol key for object properties
// ---------------------------------------------------------------------------

/// A property key: either a string name or a symbol.
/// Used as the key type in `Object.properties`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum PropertyKey {
    String(StringId),
    Symbol(SymbolId),
}

// ---------------------------------------------------------------------------
// JsValue — the core runtime value (16 bytes, Copy)
// ---------------------------------------------------------------------------

/// A JavaScript value. All heap-allocated data (strings, objects) is
/// represented as a handle into VM-owned storage, making this type `Copy`.
#[derive(Clone, Copy, Debug)]
pub enum JsValue {
    /// Sparse array hole sentinel — never observable from JS code.
    /// Reading a hole returns `Undefined`; the distinction matters for
    /// `in`, `for-in`, `delete`, and `JSON.stringify`.
    Empty,
    Undefined,
    Null,
    Boolean(bool),
    Number(f64),
    String(StringId),
    Symbol(SymbolId),
    BigInt(BigIntId),
    Object(ObjectId),
}

impl JsValue {
    /// Returns `true` for the array-hole sentinel.
    #[inline]
    pub fn is_empty(self) -> bool {
        matches!(self, Self::Empty)
    }

    /// Convert a sparse hole to `Undefined`. Used at all read boundaries
    /// so that `Empty` never leaks to JS code.
    #[inline]
    #[must_use]
    pub fn or_undefined(self) -> Self {
        if self.is_empty() {
            Self::Undefined
        } else {
            self
        }
    }

    /// Extract the `f64` payload if this is a `Number`.
    #[inline]
    pub fn as_number(self) -> Option<f64> {
        match self {
            Self::Number(n) => Some(n),
            _ => None,
        }
    }

    /// Returns `true` if the value is `undefined` or `null`.
    /// Empty is treated as nullish as a safety net.
    #[inline]
    pub fn is_nullish(self) -> bool {
        matches!(self, Self::Empty | Self::Undefined | Self::Null)
    }

    /// Returns `true` if the value is the boolean `false`, numeric `0`/`NaN`,
    /// `null`, `undefined`, or the empty string. The empty-string check
    /// requires access to the string pool and is handled in `Vm::to_boolean`.
    #[inline]
    pub fn is_primitive_falsy(self) -> bool {
        match self {
            Self::Empty | Self::Undefined | Self::Null => true,
            Self::Boolean(b) => !b,
            Self::Number(n) => n == 0.0 || n.is_nan(),
            // BigIntPool guarantees canonical 0n at BigIntId(0).
            Self::BigInt(id) => id.0 == 0,
            Self::String(_) | Self::Symbol(_) | Self::Object(_) => false,
        }
    }
}

impl PartialEq for JsValue {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Empty, Self::Empty)
            | (Self::Undefined, Self::Undefined)
            | (Self::Null, Self::Null) => true,
            (Self::Boolean(a), Self::Boolean(b)) => a == b,
            (Self::Number(a), Self::Number(b)) => {
                // JS strict equality: NaN !== NaN, +0 === -0
                a == b
            }
            (Self::String(a), Self::String(b)) => a == b,
            (Self::Symbol(a), Self::Symbol(b)) => a == b,
            (Self::BigInt(a), Self::BigInt(b)) => a == b,
            (Self::Object(a), Self::Object(b)) => a == b,
            _ => false,
        }
    }
}

/// SameValue (ECMA-262 §7.2.9): differs from strict equality in that
/// `NaN` is considered equal to `NaN` and `+0` is not the same as `-0`.
pub fn same_value(a: JsValue, b: JsValue) -> bool {
    match (a, b) {
        (JsValue::Number(x), JsValue::Number(y)) => {
            if x.is_nan() && y.is_nan() {
                return true;
            }
            if x == 0.0 && y == 0.0 {
                return x.to_bits() == y.to_bits();
            }
            x == y
        }
        _ => a == b,
    }
}

// ---------------------------------------------------------------------------
// Object model
// ---------------------------------------------------------------------------

/// A JS object stored in `Vm::objects`.
pub struct Object {
    pub kind: ObjectKind,
    /// Property storage — either Shape-based (fast) or Dictionary (fallback).
    pub storage: PropertyStorage,
    /// Prototype chain link (`__proto__`).
    pub prototype: Option<ObjectId>,
    /// Whether new properties can be added (§10.1.1). Starts `true`; set to
    /// `false` by `Object.preventExtensions`, `Object.seal`, `Object.freeze`.
    pub extensible: bool,
}

/// Iterator over property entries that avoids heap allocation.
///
/// Each variant wraps the concrete iterator type from one of the
/// [`PropertyStorage`] representations (Shaped vs Dictionary).
pub enum PropertyIter<S, D> {
    Shaped(S),
    Dictionary(D),
}

impl<S, D, T> Iterator for PropertyIter<S, D>
where
    S: Iterator<Item = T>,
    D: Iterator<Item = T>,
{
    type Item = T;
    fn size_hint(&self) -> (usize, Option<usize>) {
        match self {
            Self::Shaped(s) => s.size_hint(),
            Self::Dictionary(d) => d.size_hint(),
        }
    }
    #[inline]
    fn next(&mut self) -> Option<T> {
        match self {
            Self::Shaped(s) => s.next(),
            Self::Dictionary(d) => d.next(),
        }
    }
}

/// Property storage for an object.
///
/// New objects use shared shapes. Deletion or a transition that would exceed
/// the limit switches the receiver to its own insertion-ordered dictionary.
pub enum PropertyStorage {
    /// Shape-based storage: the Shape defines property names, order and
    /// attributes; `slots[i]` holds the value for `shape.ordered_entries[i]`.
    Shaped {
        shape: super::shape::ShapeId,
        /// Shape changes since installation. Receivers sharing a shape can
        /// have different budgets left (e.g. an intrinsic and a plain object).
        transitions: u16,
        slots: Vec<PropertyValue>,
    },
    /// Keyed fallback with stable insertion order.
    Dictionary(allocator_api2::boxed::Box<PropertyDictionary>),
}

impl PropertyStorage {
    /// Create a new Shaped storage with the given shape and no slots.
    #[inline]
    pub fn shaped(shape: super::shape::ShapeId) -> Self {
        Self::Shaped {
            shape,
            transitions: 0,
            slots: Vec::new(),
        }
    }

    /// Create a new empty Dictionary storage.
    #[inline]
    pub fn dictionary() -> Self {
        Self::Dictionary(allocator_api2::boxed::Box::default())
    }

    /// Return the shape ID if in Shaped mode.
    #[inline]
    pub fn shape_id(&self) -> Option<super::shape::ShapeId> {
        match self {
            Self::Shaped { shape, .. } => Some(*shape),
            Self::Dictionary(_) => None,
        }
    }

    /// Whether positions cached for `layout` hold in this storage.
    #[inline]
    pub(super) fn has_layout(&self, layout: super::ic::LayoutId) -> bool {
        use super::ic::LayoutId;
        match (self, layout) {
            (Self::Shaped { shape, .. }, LayoutId::Shape(cached)) => *shape == cached,
            (Self::Dictionary(dict), LayoutId::Dictionary(cached)) => dict.layout() == cached,
            _ => false,
        }
    }

    /// The layout an inline cache records. A dictionary without a number takes
    /// the next one.
    pub(super) fn layout_id(&mut self, next_dictionary: &mut u64) -> super::ic::LayoutId {
        match self {
            Self::Shaped { shape, .. } => super::ic::LayoutId::Shape(*shape),
            Self::Dictionary(dict) => {
                super::ic::LayoutId::Dictionary(dict.assign_layout(next_dictionary))
            }
        }
    }

    /// The value of `key` and the position where [`Self::value_at`] finds it.
    pub(super) fn find(
        &self,
        key: PropertyKey,
        shapes: &[super::shape::Shape],
    ) -> Option<(usize, &PropertyValue)> {
        match self {
            Self::Shaped { shape, slots, .. } => {
                let position = usize::from(shapes[*shape as usize].lookup(key)?.0);
                Some((position, &slots[position]))
            }
            Self::Dictionary(dict) => dict.find(key).map(|(position, p)| (position, &p.slot)),
        }
    }

    /// The value at a position that holds in this storage.
    #[inline]
    pub(super) fn value_at(&self, position: u16) -> PropertyValue {
        match self {
            Self::Shaped { slots, .. } => slots[usize::from(position)],
            Self::Dictionary(dict) => dict.at(usize::from(position)).slot,
        }
    }

    /// The value of the property at a position that holds in this storage, to
    /// be replaced. `None` if it is read-only or an accessor. The attributes
    /// are read here because a dictionary keeps its layout when they change.
    #[inline]
    pub(super) fn writable_data_at(
        &mut self,
        position: u16,
        shapes: &[super::shape::Shape],
    ) -> Option<&mut JsValue> {
        let position = usize::from(position);
        let (slot, writable) = match self {
            Self::Shaped { shape, slots, .. } => {
                let attrs = shapes[*shape as usize].ordered_entries[position].1;
                (&mut slots[position], attrs.writable)
            }
            Self::Dictionary(dict) => {
                let property = dict.at_mut(position);
                (&mut property.slot, property.writable)
            }
        };
        match slot {
            PropertyValue::Data(value) if writable => Some(value),
            _ => None,
        }
    }

    /// Iterate all properties in insertion order as `(key, &value, attrs)`.
    pub fn iter_properties<'a>(
        &'a self,
        shapes: &'a [super::shape::Shape],
    ) -> PropertyIter<
        impl Iterator<Item = (PropertyKey, &'a PropertyValue, super::shape::PropertyAttrs)> + 'a,
        impl Iterator<Item = (PropertyKey, &'a PropertyValue, super::shape::PropertyAttrs)> + 'a,
    > {
        match self {
            Self::Shaped { shape, slots, .. } => {
                let s = &shapes[*shape as usize];
                PropertyIter::Shaped(
                    s.ordered_entries
                        .iter()
                        .enumerate()
                        .map(move |(i, (key, attrs))| (*key, &slots[i], *attrs)),
                )
            }
            Self::Dictionary(dict) => {
                PropertyIter::Dictionary(dict.iter().map(|(k, p)| (*k, &p.slot, p.attrs())))
            }
        }
    }

    /// Iterate all keys in insertion order as `(key, attrs)`.
    pub fn iter_keys<'a>(
        &'a self,
        shapes: &'a [super::shape::Shape],
    ) -> PropertyIter<
        impl Iterator<Item = (PropertyKey, super::shape::PropertyAttrs)> + 'a,
        impl Iterator<Item = (PropertyKey, super::shape::PropertyAttrs)> + 'a,
    > {
        match self {
            Self::Shaped { shape, .. } => {
                let s = &shapes[*shape as usize];
                PropertyIter::Shaped(s.ordered_entries.iter().copied())
            }
            Self::Dictionary(dict) => {
                PropertyIter::Dictionary(dict.iter().map(|(k, p)| (*k, p.attrs())))
            }
        }
    }

    /// O(1) property lookup by key.
    pub fn get(
        &self,
        key: PropertyKey,
        shapes: &[super::shape::Shape],
    ) -> Option<(&PropertyValue, super::shape::PropertyAttrs)> {
        match self {
            Self::Shaped { shape, slots, .. } => {
                let s = &shapes[*shape as usize];
                s.lookup(key)
                    .map(|(idx, attrs)| (&slots[idx as usize], attrs))
            }
            Self::Dictionary(dict) => dict.get(key).map(|p| (&p.slot, p.attrs())),
        }
    }

    /// O(1) mutable slot access.  Returns the mutable value reference and attrs.
    pub fn get_mut(
        &mut self,
        key: PropertyKey,
        shapes: &[super::shape::Shape],
    ) -> Option<(&mut PropertyValue, super::shape::PropertyAttrs)> {
        match self {
            Self::Shaped { shape, slots, .. } => {
                let s = &shapes[*shape as usize];
                s.lookup(key)
                    .map(move |(idx, attrs)| (&mut slots[idx as usize], attrs))
            }
            Self::Dictionary(dict) => dict.get_mut(key).map(|p| {
                let attrs = p.attrs();
                (&mut p.slot, attrs)
            }),
        }
    }

    /// Check whether a property exists.
    pub fn has(&self, key: PropertyKey, shapes: &[super::shape::Shape]) -> bool {
        match self {
            Self::Shaped { shape, .. } => shapes[*shape as usize].has(key),
            Self::Dictionary(dict) => dict.get(key).is_some(),
        }
    }
}

/// Element type discriminator for `ObjectKind::TypedArray` (ECMA-262 §23.2).
///
/// Each variant identifies both the in-memory byte layout (`bytes_per_element`)
/// and the JS-visible element-value domain (integer / float / BigInt, signed /
/// unsigned / clamped).  The enum is unconditional (no `#[cfg]` gate) so
/// `ObjectKind::TypedArray` stays in the always-available value model as
/// well.  TypedArray-specific feature-flagged logic (host methods, Fetch
/// body init, etc.) gates at its own call sites, not on this type.
///
/// The VM stores these elements in little-endian byte order. See the byte-order
/// convention in `vm/host/typed_array.rs`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ElementKind {
    Int8,
    Uint8,
    Uint8Clamped,
    Int16,
    Uint16,
    Int32,
    Uint32,
    Float32,
    Float64,
    BigInt64,
    BigUint64,
}

impl ElementKind {
    /// Number of concrete TypedArray kinds implemented by this VM (11). The current
    /// specification also lists Float16Array.
    pub const COUNT: usize = 11;

    /// Stable 0-based index in [`Self::COUNT`] range, used to
    /// address per-subclass tables (per-subclass prototypes,
    /// future per-subclass install flags) without relying on the
    /// implicit enum discriminant.  Mapping is by convention only —
    /// the explicit match is what guarantees stability across
    /// reorderings; nothing here is layout-dependent.  When a new
    /// variant is added, bump [`Self::COUNT`] and add the matching
    /// arm; the static `SUBCLASS_TABLE` declared as
    /// `[SubclassEntry; ElementKind::COUNT]` then refuses to
    /// compile until its length matches.
    #[inline]
    #[must_use]
    pub const fn index(self) -> usize {
        match self {
            Self::Int8 => 0,
            Self::Uint8 => 1,
            Self::Uint8Clamped => 2,
            Self::Int16 => 3,
            Self::Uint16 => 4,
            Self::Int32 => 5,
            Self::Uint32 => 6,
            Self::Float32 => 7,
            Self::Float64 => 8,
            Self::BigInt64 => 9,
            Self::BigUint64 => 10,
        }
    }

    /// Stable inverse-mapping table — entry at position `i` is the
    /// `ElementKind` whose [`Self::index`] returns `i`.  Defined
    /// alongside `index()` so the `Some(_)` arms of [`Self::from_index`]
    /// are derived from this single source rather than a parallel
    /// hand-rolled match (Copilot R2 lesson: parallel matches drift
    /// silently when a variant is added — bumping `Self::COUNT`
    /// then rebuilding will fail to compile here until this array
    /// is also extended).
    const KINDS: [Self; Self::COUNT] = [
        Self::Int8,
        Self::Uint8,
        Self::Uint8Clamped,
        Self::Int16,
        Self::Uint16,
        Self::Int32,
        Self::Uint32,
        Self::Float32,
        Self::Float64,
        Self::BigInt64,
        Self::BigUint64,
    ];

    /// Inverse of [`Self::index`].  Returns `None` for `idx >=
    /// COUNT`, so the caller can fall through to a subclass-not-
    /// found error rather than panicking on a malformed lookup.
    /// Used by the static `%TypedArray%.of` / `.from` natives to
    /// decode `subclass_array_ctors`'s position back into a
    /// concrete `ElementKind`.
    #[inline]
    #[must_use]
    pub const fn from_index(idx: usize) -> Option<Self> {
        if idx < Self::COUNT {
            Some(Self::KINDS[idx])
        } else {
            None
        }
    }

    /// Byte width of this kind. TypedArrayElementSize uses Table 71 in §23.2.
    #[inline]
    #[must_use]
    pub const fn bytes_per_element(self) -> u8 {
        match self {
            Self::Int8 | Self::Uint8 | Self::Uint8Clamped => 1,
            Self::Int16 | Self::Uint16 => 2,
            Self::Int32 | Self::Uint32 | Self::Float32 => 4,
            Self::Float64 | Self::BigInt64 | Self::BigUint64 => 8,
        }
    }

    /// `true` when elements are BigInt (i.e. `BigInt64Array` /
    /// `BigUint64Array`).  Used at the indexed-write call site to route
    /// coercion through `ToBigInt64` (§7.1.17) or `ToBigUint64` (§7.1.18).
    #[inline]
    #[must_use]
    pub const fn is_bigint(self) -> bool {
        matches!(self, Self::BigInt64 | Self::BigUint64)
    }

    /// Spec-shaped subclass name (e.g. `"Uint8Array"`) used as the
    /// `[[TypedArrayName]]` slot value returned by
    /// `%TypedArray%.prototype[@@toStringTag]` (ECMA-262 §23.2.3.38).
    #[inline]
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Int8 => "Int8Array",
            Self::Uint8 => "Uint8Array",
            Self::Uint8Clamped => "Uint8ClampedArray",
            Self::Int16 => "Int16Array",
            Self::Uint16 => "Uint16Array",
            Self::Int32 => "Int32Array",
            Self::Uint32 => "Uint32Array",
            Self::Float32 => "Float32Array",
            Self::Float64 => "Float64Array",
            Self::BigInt64 => "BigInt64Array",
            Self::BigUint64 => "BigUint64Array",
        }
    }
}

/// A compiled JS function with captured upvalues.
pub struct FunctionObject {
    /// Index into `Vm::compiled_functions`.
    pub func_id: FuncId,
    /// Captured upvalue handles (shared via `Arc` to avoid clone overhead).
    pub upvalue_ids: Arc<[UpvalueId]>,
    /// How `this` is resolved.
    pub this_mode: ThisMode,
    /// Function name (for stack traces / `.name` property).
    pub name: Option<StringId>,
    /// For an arrow that observes the this-environment (the compiler's
    /// `CompiledFunction::observes_this_environment`): the handle of the
    /// enclosing function's record, boxed at closure creation and shared
    /// with that frame.  `None` for every other function.
    pub this_env: Option<ThisEnvId>,
    /// A class constructor's public instance fields; `None` if it has none.
    pub(crate) instance_elements: Option<Box<super::instance_elements::InstanceElements>>,
}

/// How `this` is bound for a function.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThisMode {
    /// Arrow function: inherits `this` from enclosing scope.
    Lexical,
    /// Strict function: `this` is exactly what was passed.
    Strict,
}

/// How the active call frame was invoked: `[[Call]]` mode (plain
/// `F(...)`) or `[[Construct]]` mode (`new F(...)`), with `new.target`
/// carried inside the `Construct` variant per ECMA-262 §10.2.2 step 4
/// (`[[Construct]]` threads `newTarget` through `PrepareForOrdinaryCall`).
///
/// Single SoT for per-frame construct discipline: the `Construct`
/// variant's `new_target` field is the spec-level constructor function
/// (the outermost-invoked class on a `new` chain, propagated unchanged
/// through nested `super()` per §13.3.7.1 step 1). Encoding it inside
/// the enum makes the "construct iff new.target is set" invariant
/// type-level — `Call` cannot carry a new_target by construction.
///
/// Frame-level field on `CallFrame::mode`; mirrored on `NativeContext::mode`
/// (baked at the construct-time of the context via
/// `NativeContext::new_call` / `new_construct` helpers) so native
/// builtins observe the same construct/call discipline a JS callee
/// frame would.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CallMode {
    /// `[[Call]]` mode — invoked without `new`. `NewTarget` is
    /// undefined per §9.4.5 `GetNewTarget`.
    Call,
    /// `[[Construct]]` mode — invoked via `new F(...)` /
    /// `super(...)` / a native ctor branch. `new_target` is the
    /// outermost-invoked constructor (§10.2.2 step 4).
    Construct {
        /// The `new.target` value for this construct chain
        /// (§13.3.7.1 step 1 — propagated unchanged through nested
        /// `super()` invocations).
        new_target: ObjectId,
    },
}

impl CallMode {
    /// Returns `Some(new_target)` for `Construct`, `None` for `Call`.
    /// Matches the pre-CallMode `Option<ObjectId>` surface so callers
    /// that only need the new_target ObjectId stay terse.
    #[inline]
    pub fn new_target(self) -> Option<ObjectId> {
        match self {
            CallMode::Construct { new_target } => Some(new_target),
            CallMode::Call => None,
        }
    }

    /// Returns `true` when invoked via `[[Construct]]`.
    #[inline]
    pub fn is_construct(self) -> bool {
        matches!(self, CallMode::Construct { .. })
    }
}

/// Extracted callee info for JS function calls via the single dispatcher.
/// Produced by `extract_js_callee`, consumed by `push_js_call_frame`.
pub struct JsCalleeInfo {
    pub func_id: FuncId,
    pub upvalue_ids: Arc<[UpvalueId]>,
    pub this_mode: ThisMode,
    pub this_env: Option<ThisEnvId>,
    /// The closure JS object being invoked. Carried so
    /// `push_js_call_frame` can derive `CallFrame::home_class` from
    /// the closure's `is_class_ctor` flag without an extra trailing
    /// parameter at every call site (D-17b §3.1(c) home_class
    /// threading).
    pub callee_obj_id: ObjectId,
}

/// Which call modes a native function accepts.  Three-valued
/// discriminator replacing the older `constructable: bool` — the new
/// `ConstructorOnly` variant captures the WebIDL `[Constructor]`-only
/// mandate (NewTarget-required) that the bool form could not express,
/// which is what allowed the 67 per-body `if !ctx.is_construct()`
/// guards to drift independently before this refactor.
///
/// * [`CallShape::Ordinary`] — both `[[Call]]` and `[[Construct]]` are
///   accepted (ECMA-262 §10.3 built-in functions; `Array`, `Object`,
///   `Error`, etc.).
/// * [`CallShape::CallableOnly`] — VM admission rejects construction with a
///   VM-defined TypeError message. VM defect (#11-vm-symbol-bigint-class-heritage):
///   this shape also covers
///   `Symbol` and `BigInt`. Both have `[[Construct]]` (§10.3), so
///   `IsConstructor` (§7.2.4) returns true and both are valid class heritage.
///   Their constructor bodies throw for a defined NewTarget (§20.4.1.1
///   and §21.2.1.1, step 1).
/// * [`CallShape::ConstructorOnly`] — `[[Construct]]` only; `[[Call]]`
///   throws TypeError per the WebIDL §3.7.1 (Interface object) creation
///   algorithm step 1.2 ("If NewTarget is undefined, then throw a
///   TypeError").  Every Interface-object ctor that DOES declare a
///   constructor operation, plus the core-VM Promise ctor (ECMA-262
///   §27.5.3.1 step 1).
/// * [`CallShape::IllegalConstructor`] — neither `[[Call]]` nor
///   `[[Construct]]`; BOTH modes throw TypeError per the WebIDL §3.7.1
///   (Interface object) creation algorithm step 1.1 ("If I was not
///   declared with a constructor operation, then throw a TypeError" — the prose adds
///   "Interface objects whose interfaces are not declared with a
///   constructor operation will throw when called, both as a function
///   and as a constructor").  Interface objects exposed for
///   `instanceof` / prototype-chain identity but never user-
///   constructible: `Crypto`, `SubtleCrypto`, `Storage`, `Selection`,
///   `TreeWalker`, `NodeIterator`, `CustomElementRegistry`,
///   `ReadableStreamDefaultController`, `BeforeUnloadEvent`,
///   `FileList`, `TouchList`, `DataTransferItem(List)`,
///   `CanvasRenderingContext2D`, `OffscreenCanvasRenderingContext2D`,
///   `AbortSignal` (no `constructor()` in its WebIDL — instances come
///   from `new AbortController().signal` / the static `AbortSignal.abort`
///   / `.timeout` / `.any` factories).
///   `CallableOnly` permits `[[Call]]`. On construction, VM constructor admission
///   produces the diagnostic `"<name> is not a constructor"`. The WebIDL gate
///   throws in *both* modes with the WebIDL "Illegal constructor"
///   message.  The thrown text is not spec-prescribed (§3.7.1 mandates
///   only "throw a TypeError"); the wording matches Chrome's WebIDL
///   surface.
///
/// Deliberately NOT `Default`-derived — every `NativeFunction` literal
/// site must spell out its `shape:` explicitly so an accidental
/// `..Default::default()` cannot silently fall back to a more
/// permissive variant and bypass the dispatch gate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CallShape {
    Ordinary,
    CallableOnly,
    ConstructorOnly,
    IllegalConstructor,
}

/// The single, shared `func` body for every [`CallShape::IllegalConstructor`]
/// native (a WebIDL interface object that declares no constructor operation).
///
/// Both gate chokepoints — `VmInner::admit_construct`
/// (`vm/construct_admission.rs`, `[[Construct]]`) and `call_dispatch`
/// (`[[Call]]`) — reject an `IllegalConstructor` native via
/// [`VmError::illegal_constructor`] (keyed on the function's own
/// [`NativeFunction::name`]) *before* its `func` is ever read, so this body
/// is unreachable. A native function's identity is its [`ObjectId`], not its
/// `func` pointer, so all 16 interface objects sharing one body is sound
/// (`Crypto !== Storage` still holds). One shared sentinel replaces what
/// would otherwise be 16 identical per-interface `unreachable!()` stubs —
/// the unification's true endpoint (see the regression trip-wire
/// `.claude/tools/native-ctor-guard-trip-wire.sh`).
#[cfg(feature = "engine")]
pub(crate) fn native_illegal_constructor_unreachable(
    _ctx: &mut NativeContext<'_>,
    _this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    unreachable!(
        "CallShape::IllegalConstructor gate throws in admit_construct / call_dispatch \
         before this body runs"
    )
}

/// A native function callable from JS.
///
/// The signature takes `&mut Vm` (via a wrapper in `interpreter_call.rs`) so that
/// native functions can allocate objects, intern strings, etc.
/// The `this` argument and positional args are passed as `JsValue`.
pub struct NativeFunction {
    pub name: StringId,
    pub func: fn(&mut NativeContext<'_>, JsValue, &[JsValue]) -> Result<JsValue, VmError>,
    /// Which call modes are accepted (see [`CallShape`]).  `[[Call]]` /
    /// `[[Construct]]` mismatches are detected and rejected at the
    /// `vm/interpreter_call.rs::call_dispatch` NativeFunction arm, so per-ctor
    /// bodies never need an entry-guard for the WebIDL §3.7.1 step 1.2
    /// mandate.
    pub shape: CallShape,
    /// Key bound to this native accessor (e.g. the handler-name SID for an
    /// event-handler IDL attribute). The native call path stages it into the
    /// VM (`active_bound_key`) so a single shared backend fn recovers which
    /// property it serves, instead of one monomorphized fn per property.
    /// `None` for ordinary natives. WebIDL §3.7.6 (Attributes).
    pub bound_key: Option<StringId>,
    /// Set on a getter that only answers one object of the realm: a read may
    /// take that answer without the call (`VmInner::call_getter`).
    #[cfg(feature = "engine")]
    pub(crate) realm_object: Option<super::host::window::RealmObject>,
}

/// Context passed to native functions, providing mutable access to the VM.
/// Defined here, implemented in `mod.rs`.
///
/// `mode` is baked at construction time (via `NativeContext::new_call`
/// or `NativeContext::new_construct` — both `pub(crate)`) so the
/// public `is_construct` / `new_target` reads do not depend on an
/// out-of-band side channel — the same construct discipline that
/// drives [`super::frame::CallFrame::mode`] is mirrored here for native builtins.
/// Sub-contexts spawned by callbacks default to [`CallMode::Call`]
/// (re-entrant native body lives in its own scope; the outer construct
/// context belongs to the entry frame the dispatcher set up).
pub struct NativeContext<'a> {
    pub(crate) vm: &'a mut super::VmInner,
    pub(crate) mode: CallMode,
}

impl<'a> NativeContext<'a> {
    /// Build a `NativeContext` in `[[Call]]` mode — the default for
    /// re-entrant callbacks the dispatcher spawns inside a native body
    /// (the construct context belongs to the entry frame, not to a
    /// nested helper).
    ///
    /// **Pre-D-17b-r1 vs post-r1**: pre-r1 sub-contexts implicitly
    /// inherited the outer construct mode via `native_construct_stack.last()`
    /// top-of-stack read at observation time. Post-r1 this default is
    /// a deliberate semantic narrowing matching ECMA-262 §10.2.1 — a
    /// callback fired from inside a `[[Construct]]`-mode native body
    /// is itself a fresh `[[Call]]`, not `[[Construct]]`. Only the
    /// primary native-dispatch site (`call_dispatch`'s NativeFunction
    /// arm) bakes the outer mode via [`Self::new_construct`]; every
    /// other sub-context site (~70) uses this `Call` default.
    #[inline]
    pub(crate) fn new_call(vm: &'a mut super::VmInner) -> Self {
        Self {
            vm,
            mode: CallMode::Call,
        }
    }

    /// Build a `NativeContext` in `[[Construct]]` mode — used by the
    /// primary native-dispatch site when the outer `with_call_mode`
    /// boundary supplied `CallMode::Construct { new_target }`.
    #[inline]
    pub(crate) fn new_construct(vm: &'a mut super::VmInner, new_target: ObjectId) -> Self {
        Self {
            vm,
            mode: CallMode::Construct { new_target },
        }
    }
}

/// The value slot of a property: either a data value or an accessor pair.
#[derive(Clone, Copy, Debug)]
pub enum PropertyValue {
    /// A plain data value.
    Data(JsValue),
    /// An accessor property with optional getter/setter functions.
    Accessor {
        getter: Option<ObjectId>,
        setter: Option<ObjectId>,
    },
}

/// A property descriptor on an object.
#[derive(Clone, Copy, Debug)]
pub struct Property {
    pub slot: PropertyValue,
    /// Only meaningful for `PropertyValue::Data`; ignored for `Accessor`
    /// (§6.2.5.1: accessor descriptors have no `[[Writable]]`).
    pub writable: bool,
    /// Meaningful for both Data and Accessor descriptors (§6.2.5).
    pub enumerable: bool,
    /// Meaningful for both Data and Accessor descriptors (§6.2.5).
    pub configurable: bool,
}

impl Property {
    /// Create a writable, enumerable, configurable data property.
    pub fn data(value: JsValue) -> Self {
        Self {
            slot: PropertyValue::Data(value),
            writable: true,
            enumerable: true,
            configurable: true,
        }
    }

    /// Create a non-enumerable, non-configurable, non-writable property (for built-ins).
    pub fn builtin(value: JsValue) -> Self {
        Self {
            slot: PropertyValue::Data(value),
            writable: false,
            enumerable: false,
            configurable: false,
        }
    }

    /// Create a writable, non-enumerable, configurable property (for built-in methods).
    pub fn method(value: JsValue) -> Self {
        Self {
            slot: PropertyValue::Data(value),
            writable: true,
            enumerable: false,
            configurable: true,
        }
    }

    /// Create a configurable accessor property with the given enumerability.
    pub fn accessor(getter: Option<ObjectId>, setter: Option<ObjectId>, enumerable: bool) -> Self {
        Self {
            slot: PropertyValue::Accessor { getter, setter },
            writable: false,
            enumerable,
            configurable: true,
        }
    }

    /// Return the data value, or `Undefined` for accessor properties.
    pub fn data_value(&self) -> JsValue {
        match self.slot {
            PropertyValue::Data(v) => v,
            PropertyValue::Accessor { .. } => JsValue::Undefined,
        }
    }

    /// Extract `PropertyAttrs` from this property descriptor.
    pub fn attrs(&self) -> super::shape::PropertyAttrs {
        super::shape::PropertyAttrs {
            writable: self.writable,
            enumerable: self.enumerable,
            configurable: self.configurable,
            is_accessor: matches!(self.slot, PropertyValue::Accessor { .. }),
        }
    }

    /// Construct a `Property` from a `PropertyValue` and `PropertyAttrs`.
    pub fn from_attrs(value: PropertyValue, attrs: super::shape::PropertyAttrs) -> Self {
        Self {
            slot: value,
            writable: attrs.writable,
            enumerable: attrs.enumerable,
            configurable: attrs.configurable,
        }
    }
}

// ---------------------------------------------------------------------------
// ForInState / ArrayIterState
// ---------------------------------------------------------------------------

/// State for a `for-in` iterator.
pub struct ForInState {
    /// The cursor traces only the current object. Keys are pool IDs or
    /// integer indices and therefore have no GC edges.
    pub(super) current: Option<ObjectId>,
    pub(super) cursor: Option<Box<ForInCursor>>,
}

#[derive(Default)]
pub(super) struct ForInCursor {
    pub(super) remaining:
        Option<std::iter::Enumerate<std::vec::IntoIter<super::array_index::OwnKey>>>,
    pub(super) visited: hashbrown::HashSet<StringId>,
    pub(super) hops: usize,
}

/// Iterator kind for `ArrayIterState`.
/// 0 = Values (default), 1 = Keys, 2 = Entries.
pub type ArrayIterKind = u8;

/// `ArrayIterKind::Values` discriminant. See [`ArrayIterKind`] for
/// variant encoding.
pub const ARRAY_ITER_KIND_VALUES: ArrayIterKind = 0;

/// State for an array/iterable iterator.
pub struct ArrayIterState {
    /// Iterated object, released permanently on completion.
    pub array_id: Option<ObjectId>,
    /// Current safe-integer index, including on 32-bit builds.
    pub index: u64,
    /// 0 = Values, 1 = Keys, 2 = Entries.
    pub kind: ArrayIterKind,
}

/// State for a string iterator (yields individual code points).
pub struct StringIterState {
    /// The interned string being iterated (avoids O(n) clone).
    pub string_id: StringId,
    /// Current UTF-16 index.
    pub index: usize,
}

// `VmError` / `VmErrorKind` moved to `vm/error.rs` (re-exported above
// so existing `value::VmError` import paths still resolve).
