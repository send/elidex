//! Element access operations: bracket-indexed `obj[key]` reads and
//! writes, including the TypedArray integer-indexed exotic dispatch
//! and Array / Arguments / StringWrapper dense-storage fast paths.
//!
//! Split from [`super::ops_property`] to keep both files below the
//! 1000-line convention (cleanup tranche 2).  The moved entry points
//! ([`super::VmInner::get_element`] / [`super::VmInner::set_element`])
//! delegate to the same property-access primitives
//! ([`super::VmInner::resolve_property`] /
//! [`super::VmInner::set_property_val`] /
//! [`super::VmInner::ordinary_set`] /
//! [`super::VmInner::lookup_on_proto`]) that named-property reads and
//! writes use, so the precedence ordering is unchanged: TypedArray
//! integer-indexed exotic → Array / Arguments dense fast path →
//! StringWrapper / String index → live DOM collection / NamedNodeMap →
//! ordinary property + prototype chain.
//!
//! ## TypedArray key classification
//!
//! ECMA-262 §10.4.5 + §7.1.23 (`CanonicalNumericIndexString`) splits
//! property keys against a TypedArray receiver into three buckets:
//!
//! - **`IntegerIndex(u32)`** — non-negative integer in `[0, u32::MAX]`.
//!   In-range writes go through
//!   `super::host::typed_array::write_element_raw` (engine-only); reads through
//!   `super::host::typed_array::read_element_raw` (engine-only).  Out-of-range
//!   reads return undefined and writes convert the RHS without storing it.
//!   The raw writer checks for detachment after conversion.
//! - **`CanonicalNonInteger`** — canonical numeric string that ISN'T a
//!   valid integer index (`"-0"` / `"NaN"` / `"Infinity"` /
//!   `"-Infinity"` / negative integer / fractional / exponential with
//!   canonical round-trip). Reads return `undefined`. Writes skip the store
//!   and create no own property. They still convert the RHS.
//! - **`NotNumeric`** — falls through to ordinary property storage.
//!
//! The classification helpers (`classify_typed_array_number_key` /
//! `classify_typed_array_string_key`), both engine-only, are private to this module
//! since they're only consumed by the element-access methods.

use super::coerce::to_string;
#[cfg(feature = "engine")]
use super::value::StringId;
use super::value::{JsValue, ObjectKind, PropertyKey, VmError};
use super::VmInner;

use super::ops::{parse_array_index_u16, try_as_array_index};

/// A canonical numeric key on a TypedArray (§10.4.5.16).
#[cfg(feature = "engine")]
#[derive(Clone, Copy)]
pub(super) enum TypedIndex {
    Invalid,
    Valid(u32),
}

/// Classification of a WTF-16 string key against the TypedArray
/// integer-indexed exotic object contract (ECMA-262 §10.4.5 + §7.1.23
/// `CanonicalNumericIndexString`).
#[cfg(feature = "engine")]
enum TypedArrayStringKey {
    /// Non-negative integer in [0, u32::MAX].  Dispatches to
    /// `read_element_raw` / `write_element_raw`.  If the caller's
    /// stored-count check fails, Get returns `undefined` and Set skips the
    /// store after converting the RHS.
    IntegerIndex(u32),
    /// Canonical numeric string that is NOT a valid integer index
    /// (`"-0"`, `"Infinity"`, `"-Infinity"`, `"NaN"`, negative
    /// integer, fractional, exponential with canonical round-trip).
    /// Get returns `undefined` (§10.4.5.17 step 1). Set skips the store
    /// (§10.4.5.18 step 3). Steps 1–2 still convert the RHS.
    CanonicalNonInteger,
    /// Not a canonical numeric string — falls through to ordinary
    /// property storage.
    NotNumeric,
}

/// Classify a Number key against the TypedArray integer-indexed
/// exotic contract.  A Number key `n` is treated as if ToString'd —
/// non-negative integers up to `u32::MAX` map to their index; all
/// other numeric forms (`NaN`, ±`Infinity`, negative, fractional,
/// out-of-u32-range) are canonical-numeric-but-not-integer, which
/// yield undefined on read (§10.4.5.17 step 1) and skip the store
/// (§10.4.5.18 step 3).
#[cfg(feature = "engine")]
fn classify_typed_array_number_key(n: f64) -> TypedArrayStringKey {
    #[allow(clippy::cast_sign_loss, clippy::cast_possible_truncation)]
    {
        if n.is_finite() && n >= 0.0 && n <= f64::from(u32::MAX) {
            let as_u32 = n as u32;
            if f64::from(as_u32) == n {
                return TypedArrayStringKey::IntegerIndex(as_u32);
            }
        }
    }
    TypedArrayStringKey::CanonicalNonInteger
}

/// Parse a WTF-16 string as a TypedArray integer index (0..=u32::MAX).
/// Distinct from `parse_array_index_u16` (capped at 2^32−2 per the
/// Array `[[HasOwnProperty]]` contract); TypedArray permits the full
/// u32 range.
#[cfg(feature = "engine")]
fn parse_typed_array_index_u32(units: &[u16]) -> Option<u32> {
    if units.is_empty() {
        return None;
    }
    if units.len() > 1 && units[0] == u16::from(b'0') {
        return None;
    }
    let mut n: u64 = 0;
    for &u in units {
        let digit = u.wrapping_sub(u16::from(b'0'));
        if digit > 9 {
            return None;
        }
        n = n.checked_mul(10)?.checked_add(u64::from(digit))?;
    }
    u32::try_from(n).ok()
}

#[cfg(feature = "engine")]
fn classify_typed_array_string_key(vm: &mut VmInner, sid: StringId) -> TypedArrayStringKey {
    {
        let units = vm.strings.get(sid);
        if let Some(idx) = parse_typed_array_index_u32(units) {
            return TypedArrayStringKey::IntegerIndex(idx);
        }
        // ECMA-262 §7.1.23 step 1 hard-codes `"-0"` as canonical numeric
        // (returns -0) even though ToString(-0) = "0" — the round-trip
        // check below would otherwise miss it.
        if units == [u16::from(b'-'), u16::from(b'0')] {
            return TypedArrayStringKey::CanonicalNonInteger;
        }
    }
    // Slow path: round-trip via ES Number::toString.  If
    // ToString(ToNumber(key)) == key, the key is canonical numeric
    // (the fast path above already handles non-negative integers, so
    // any remaining canonical form — `"Infinity"`, `"NaN"`, negative
    // integer, fractional — is non-integer-valid).  `to_number` takes
    // `&mut vm` for the §7.1.4 step 8 Object path, so the early borrow
    // above is dropped before this call and re-acquired below.
    let n = super::coerce::to_number(vm, JsValue::String(sid)).unwrap_or(f64::NAN);
    let mut roundtrip = String::new();
    if n.is_nan() {
        roundtrip.push_str("NaN");
    } else if n.is_infinite() {
        roundtrip.push_str(if n > 0.0 { "Infinity" } else { "-Infinity" });
    } else {
        super::coerce_format::write_number_es(n, &mut roundtrip);
    }
    let units = vm.strings.get(sid);
    if units.len() == roundtrip.len()
        && units
            .iter()
            .zip(roundtrip.as_bytes())
            .all(|(&u, &b)| u == u16::from(b))
    {
        TypedArrayStringKey::CanonicalNonInteger
    } else {
        TypedArrayStringKey::NotNumeric
    }
}

impl VmInner {
    /// Load `obj[key]`, returning the **converted** key alongside the value so a
    /// following store reuses it (`Op::GetElemRef`).
    ///
    /// ECMA-262 §6.2.5.5 GetValue step 3.c.i sets `[[ReferencedName]]` to
    /// `ToPropertyKey`'s result *on the Reference Record*, so the `PutValue` of a
    /// compound assignment (§13.15.2 step 9) reuses that key instead of running
    /// user `toString`/`@@toPrimitive` a second time.  Without the memoization a
    /// stateful key makes the read and the write target different properties.
    ///
    /// Step 3.a (base coercion) precedes step 3.c, so the base is rejected before
    /// the key is converted: `null[k] += 1` is a `TypeError` even when
    /// `k.toString()` would also throw.
    ///
    /// Only an **object** key can invoke user code, so primitives are returned
    /// unchanged — re-converting them is side-effect-free, and normalising
    /// `Number` to a string key would forfeit the array / TypedArray index fast
    /// paths in [`Self::get_element`] for no observable gain.
    pub(crate) fn get_element_keeping_key(
        &mut self,
        obj: JsValue,
        key: JsValue,
    ) -> Result<(JsValue, JsValue), VmError> {
        // §7.2.1 RequireObjectCoercible rejects the same nullish bases as
        // §6.2.5.5 step 3.a's `ToObject` — that step's ordering guarantee.
        self.require_readable_base(obj, key)?;
        let key = self.element_key(key)?;
        let value = self.get_element(obj, key)?;
        Ok((key, value))
    }

    /// Preserve numeric indices for dense lookup. Only object keys can run
    /// script, so convert them before any host lookup or ordinary fallback.
    fn element_key(&mut self, key: JsValue) -> Result<JsValue, VmError> {
        match key {
            JsValue::Number(_) | JsValue::String(_) | JsValue::Symbol(_) => Ok(key),
            _ => self.to_property_key(key).map(JsValue::from),
        }
    }

    /// ECMA-262 §7.3.3 GetV. Element lookup handles string indices and
    /// starts primitive prototype walks with the original receiver.
    pub(super) fn get_v(&mut self, value: JsValue, key: PropertyKey) -> Result<JsValue, VmError> {
        self.get_element(value, key.into())
    }

    pub(crate) fn get_element(&mut self, obj: JsValue, key: JsValue) -> Result<JsValue, VmError> {
        self.lookup_element(obj, key, JsValue::Undefined)
    }

    /// ECMA-262 §7.3.11 followed immediately by §7.3.2. A single lookup
    /// distinguishes holes from present undefined without probing host
    /// collections twice. Only a present property invokes its getter.
    pub(super) fn get_present_index(
        &mut self,
        id: super::value::ObjectId,
        key: JsValue,
    ) -> Result<Option<JsValue>, VmError> {
        let value = self.lookup_element(JsValue::Object(id), key, JsValue::Empty)?;
        Ok((!value.is_empty()).then_some(value))
    }

    // Web IDL §3.9.1. A missing virtual property falls through to
    // ordinary lookup, including when the wrapper is a prototype.
    #[cfg(feature = "engine")]
    pub(super) fn try_host_property(
        &mut self,
        id: super::value::ObjectId,
        key: JsValue,
    ) -> Option<Result<JsValue, VmError>> {
        use super::host;
        match self.get_object(id).kind {
            ObjectKind::HtmlCollection | ObjectKind::NodeList | ObjectKind::NamedNodeMap => {
                // Non-index numbers use the ordinary name probe below.
                // NodeList has no named getter.
                if matches!(key, JsValue::Number(n) if try_as_array_index(n).is_none()) {
                    return None;
                }
                // Visibility can query other host objects. Finish it before
                // borrowing the DOM for the indexed or named lookup.
                if let JsValue::String(sid) = key {
                    if !matches!(self.get_object(id).kind, ObjectKind::NodeList)
                        && super::coerce_format::parse_array_index_u32(self.strings.get(sid))
                            .is_none()
                    {
                        match host::named_property_exotic::visible_for_get(self, id, sid) {
                            Ok(false) => return None,
                            Err(e) => return Some(Err(e)),
                            Ok(true) => {}
                        }
                    }
                }
                let is_live_collection =
                    !matches!(self.get_object(id).kind, ObjectKind::NamedNodeMap);
                // A live collection goes through `with_collection`, which
                // answers for the unbound and the released states and ends
                // its DOM borrow itself.
                //
                // `NamedNodeMap` is looked up in two phases:
                //
                //   1. With a shared `&EcsDom` borrow (obtained
                //      through a raw-pointer detach from
                //      `HostData::dom_shared`), call the typed
                //      helper to produce `(owner, qname_sid)`.  The
                //      helper must not itself allocate wrappers —
                //      doing so would mutably reborrow `host_data`
                //      (`wrapper_cache` / `attr_states`) while
                //      the `&EcsDom` derived from the same
                //      `HostData` reborrow chain is still live,
                //      a Stacked Borrows violation.
                //   2. Drop the `&EcsDom` borrow, then allocate
                //      the wrapper on the clean `&mut VmInner`.
                //
                // `dom_shared()` panics when `HostData` is unbound, and
                // a wrapper can outlive `Vm::unbind()`, so an unbound
                // lookup falls through to normal prototype lookup.
                let entity_hit: Option<elidex_ecs::Entity>;
                let nnm_hit: Option<(elidex_ecs::Entity, super::value::StringId)>;
                if is_live_collection {
                    entity_hit = match super::host::dom_collection::try_indexed_get(self, id, key) {
                        Ok(hit) => hit,
                        Err(e) => return Some(Err(e)),
                    };
                    nnm_hit = None;
                } else if let Some(hd) = self.host_data.as_deref().filter(|h| h.is_bound()) {
                    #[allow(unsafe_code)]
                    let dom_ptr: *const elidex_ecs::EcsDom = hd.dom_shared();
                    #[allow(unsafe_code)]
                    let dom = unsafe { &*dom_ptr };
                    entity_hit = None;
                    nnm_hit = super::host::named_node_map::try_indexed_get(self, dom, id, key);
                    // `dom` / `dom_ptr` fall out of scope here
                    // — subsequent wrapper allocation runs with
                    // no outstanding DOM borrow aliasing
                    // `host_data`.
                } else {
                    entity_hit = None;
                    nnm_hit = None;
                }
                if let Some(e) = entity_hit {
                    return Some(Ok(JsValue::Object(self.create_element_wrapper(e))));
                }
                if let Some((owner, qname_sid)) = nnm_hit {
                    let attr_id = self.cached_or_alloc_attr_live(owner, qname_sid);
                    return Some(Ok(JsValue::Object(attr_id)));
                }
                None
            }
            ObjectKind::FileList
            | ObjectKind::DOMStringList(_)
            | ObjectKind::TouchList
            | ObjectKind::DataTransferItemList { .. } => {
                let index = match key {
                    JsValue::Number(n) => u32::try_from(try_as_array_index(n)?).ok()?,
                    JsValue::String(sid) => {
                        super::coerce_format::parse_array_index_u32(self.strings.get(sid))?
                    }
                    _ => return None,
                };
                host::legacy_own::list_item(self, id, index).map(Ok)
            }
            ObjectKind::DOMTokenList { .. } => host::class_list::try_indexed_get(self, id, key),
            ObjectKind::DOMStringMap { .. } => {
                match host::named_property_exotic::coerce_key_or_none(self, key)? {
                    Ok(sid) => host::dataset::try_get(self, id, sid),
                    Err(e) => Some(Err(e)),
                }
            }
            ObjectKind::CSSStyleDeclaration { .. } | ObjectKind::CSSRuleStyleDeclaration { .. } => {
                host::css_style_declaration::try_indexed_get(self, id, key)
            }
            ObjectKind::CSSRuleList { .. } | ObjectKind::MediaList { .. } => {
                host::cssom_sheet::try_indexed_get_rule_list(self, id, key)
            }
            ObjectKind::StyleSheetList { .. } => {
                host::cssom_sheet::try_indexed_get_style_sheet_list(self, id, key)
            }
            #[cfg(feature = "compat-webapi")]
            ObjectKind::Storage { .. } => host::storage::try_get(self, id, key),
            _ => None,
        }
    }

    #[allow(clippy::too_many_lines)]
    fn lookup_element(
        &mut self,
        obj: JsValue,
        key: JsValue,
        missing: JsValue,
    ) -> Result<JsValue, VmError> {
        self.require_readable_base(obj, key)?;
        let key = self.element_key(key)?;
        if let JsValue::Object(id) = obj {
            // A Number key on a TypedArray uses indexed access before ordinary
            // lookup. A valid index reads its element. An invalid index returns
            // undefined (§10.4.5.17 step 1), including NaN and fractions.
            #[cfg(feature = "engine")]
            if let JsValue::Number(n) = key {
                if let ObjectKind::TypedArray {
                    buffer_id,
                    byte_offset,
                    byte_length,
                    element_kind,
                } = self.get_object(id).kind
                {
                    match classify_typed_array_number_key(n) {
                        TypedArrayStringKey::IntegerIndex(i) => {
                            let len_elem =
                                byte_length / u32::from(element_kind.bytes_per_element());
                            if i < len_elem
                                && !super::host::array_buffer::is_detached_buffer(self, buffer_id)
                            {
                                return Ok(super::host::typed_array::read_element_raw(
                                    self,
                                    buffer_id,
                                    byte_offset,
                                    i,
                                    element_kind,
                                ));
                            }
                            return Ok(missing);
                        }
                        TypedArrayStringKey::CanonicalNonInteger => return Ok(missing),
                        TypedArrayStringKey::NotNumeric => {}
                    }
                }
            }
            // Numeric index for arrays / Arguments / StringWrapper.
            if let JsValue::Number(n) = key {
                if let Some(idx) = try_as_array_index(n) {
                    let obj_ref = self.get_object(id);
                    match &obj_ref.kind {
                        ObjectKind::Array { store } => {
                            if let Some(p) = store.property(idx) {
                                return self.resolve_slot(p.slot, obj);
                            }
                        }
                        ObjectKind::Arguments { values } => {
                            if let Some(&v) = values.get(idx).filter(|v| !v.is_empty()) {
                                return Ok(v);
                            }
                        }
                        ObjectKind::StringWrapper(sid) => {
                            if let Some(&unit) = self.strings.get(*sid).get(idx) {
                                let ch_id = self.strings.intern_utf16(&[unit]);
                                return Ok(JsValue::String(ch_id));
                            }
                        }
                        _ => {}
                    }
                }
            }

            #[cfg(feature = "engine")]
            if let Some(result) = super::virtual_own::get_element(self, id, key) {
                return result;
            }
            // Symbol key -> direct property lookup.
            if let JsValue::Symbol(sid) = key {
                let pk = PropertyKey::Symbol(sid);
                return match self.lookup_property(id, pk)? {
                    Some(result) => self.resolve_property(result, obj),
                    None => Ok(missing),
                };
            }
            // Indexed exotics have already had their turn. Ordinary storage
            // can only contain interned keys. Probing a hole must not create
            // a permanent entry (#11-vm-wtf16-interner-exhaustion).
            let key_id = match key {
                JsValue::Number(n) if n.is_finite() => {
                    let mut name = String::with_capacity(24);
                    super::coerce_format::write_number_es(n, &mut name);
                    if let Some(sid) = self.strings.lookup(&name) {
                        sid
                    } else if let Some(i) = try_as_array_index(n) {
                        if let Some(p) = super::array_index::lookup_for_get(self, id, i, None)? {
                            return self.resolve_slot(p.slot, obj);
                        }
                        return Ok(missing);
                    } else {
                        // §7.1.21 step 3. Only a supported name needs an ID
                        // for Web IDL visibility and the normal property walk.
                        #[cfg(feature = "engine")]
                        let supported =
                            super::host::legacy_own::supports_uninterned_name(self, id, &name)?;
                        #[cfg(not(feature = "engine"))]
                        let supported = false;
                        if !supported {
                            return Ok(missing);
                        }
                        self.strings.intern(&name)
                    }
                }
                _ => to_string(self, key)?,
            };
            // StringWrapper: index access and length
            if let ObjectKind::StringWrapper(sid) = self.get_object(id).kind {
                if key_id == self.well_known.length {
                    #[allow(clippy::cast_precision_loss)]
                    let len = self.strings.get(sid).len() as f64;
                    return Ok(JsValue::Number(len));
                }
                let key_units = self.strings.get(key_id);
                if let Some(idx) = parse_array_index_u16(key_units) {
                    if let Some(&unit) = self.strings.get(sid).get(idx) {
                        let ch_id = self.strings.intern_utf16(&[unit]);
                        return Ok(JsValue::String(ch_id));
                    }
                }
            }
            // A canonical numeric string (§7.1.23) bypasses ordinary lookup.
            // A valid index such as "0" reads the element. Invalid indices,
            // including "-0" and "NaN", return undefined (§10.4.5.17 step 1).
            #[cfg(feature = "engine")]
            {
                if let ObjectKind::TypedArray {
                    buffer_id,
                    byte_offset,
                    byte_length,
                    element_kind,
                } = self.get_object(id).kind
                {
                    match classify_typed_array_string_key(self, key_id) {
                        TypedArrayStringKey::IntegerIndex(i) => {
                            let len_elem =
                                byte_length / u32::from(element_kind.bytes_per_element());
                            if i < len_elem
                                && !super::host::array_buffer::is_detached_buffer(self, buffer_id)
                            {
                                return Ok(super::host::typed_array::read_element_raw(
                                    self,
                                    buffer_id,
                                    byte_offset,
                                    i,
                                    element_kind,
                                ));
                            }
                            return Ok(missing);
                        }
                        TypedArrayStringKey::CanonicalNonInteger => {
                            return Ok(missing);
                        }
                        TypedArrayStringKey::NotNumeric => {}
                    }
                }
            }
            let pk = PropertyKey::String(key_id);
            if let Some(i) = parse_array_index_u16(self.strings.get(key_id)) {
                return match super::array_index::lookup_for_get(self, id, i, Some(pk))? {
                    Some(p) => self.resolve_slot(p.slot, obj),
                    None => Ok(missing),
                };
            }
            match self.lookup_property(id, pk)? {
                Some(result) => self.resolve_property(result, obj),
                None => Ok(missing),
            }
        } else if let JsValue::String(sid) = obj {
            // String bracket access: str[index] returns a single UTF-16 code unit.
            if let JsValue::Number(n) = key {
                #[allow(clippy::cast_sign_loss, clippy::cast_possible_truncation)]
                let idx = n as usize;
                #[allow(clippy::cast_precision_loss)]
                if n >= 0.0 && (idx as f64) == n {
                    let unit = self.strings.get(sid).get(idx).copied();
                    if let Some(u) = unit {
                        let id = self.strings.intern_utf16(&[u]);
                        return Ok(JsValue::String(id));
                    }
                }
            } else if let JsValue::String(key_sid) = key {
                let unit = {
                    let key_units = self.strings.get(key_sid);
                    parse_array_index_u16(key_units)
                        .and_then(|idx| self.strings.get(sid).get(idx).copied())
                };
                if let Some(u) = unit {
                    let ch_id = self.strings.intern_utf16(&[u]);
                    return Ok(JsValue::String(ch_id));
                }
            }
            let pk = self.to_property_key(key)?;
            if pk == PropertyKey::String(self.well_known.length) {
                #[allow(clippy::cast_precision_loss)]
                let len = self.strings.get(sid).len() as f64;
                return Ok(JsValue::Number(len));
            }
            if let Some(proto_id) = self.string_prototype {
                match self.lookup_property(proto_id, pk)? {
                    Some(result) => self.resolve_property(result, obj),
                    None => Ok(JsValue::Undefined),
                }
            } else {
                Ok(JsValue::Undefined)
            }
        } else if matches!(
            obj,
            JsValue::Number(_) | JsValue::Boolean(_) | JsValue::BigInt(_) | JsValue::Symbol(_)
        ) {
            let proto = match obj {
                JsValue::Number(_) => self.number_prototype,
                JsValue::BigInt(_) => self.bigint_prototype,
                JsValue::Symbol(_) => self.symbol_prototype,
                _ => self.boolean_prototype,
            };
            let pk = self.to_property_key(key)?;
            self.lookup_on_proto(proto, pk, obj)
        } else {
            Ok(JsValue::Undefined)
        }
    }

    #[cfg(feature = "engine")]
    pub(super) fn is_canonical_numeric_name(&mut self, sid: StringId) -> bool {
        // Only numeric spellings, NaN and Infinity can be canonical.
        // Avoid a number round trip for ordinary prototype method names.
        matches!(
            self.strings
                .get(sid)
                .first()
                .and_then(|&c| u8::try_from(c).ok()),
            Some(b'-' | b'0'..=b'9' | b'I' | b'N')
        ) && !matches!(
            classify_typed_array_string_key(self, sid),
            TypedArrayStringKey::NotNumeric
        )
    }

    // §§10.4.5.6–7. None for non-numeric names, otherwise whether the index is invalid.
    #[cfg(feature = "engine")]
    pub(super) fn invalid_typed_index(
        &mut self,
        id: super::value::ObjectId,
        key: PropertyKey,
    ) -> Option<bool> {
        self.typed_index(id, key)
            .map(|index| matches!(index, TypedIndex::Invalid))
    }

    #[cfg(feature = "engine")]
    pub(super) fn typed_index(
        &mut self,
        id: super::value::ObjectId,
        key: PropertyKey,
    ) -> Option<TypedIndex> {
        let PropertyKey::String(sid) = key else {
            return None;
        };
        // As in walk_property, an absent heap slot ends the lookup.
        let ObjectKind::TypedArray {
            buffer_id,
            byte_length,
            element_kind,
            ..
        } = self.objects.get(id.0 as usize)?.as_ref()?.kind
        else {
            return None;
        };
        match classify_typed_array_string_key(self, sid) {
            TypedArrayStringKey::NotNumeric => None,
            TypedArrayStringKey::IntegerIndex(i)
                if i < byte_length / u32::from(element_kind.bytes_per_element())
                    && !super::host::array_buffer::is_detached_buffer(self, buffer_id) =>
            {
                Some(TypedIndex::Valid(i))
            }
            _ => Some(TypedIndex::Invalid),
        }
    }

    // A hole can reach a setter even when the receiver is non-extensible.
    pub(super) fn plain_array_chain(&self, id: super::value::ObjectId) -> bool {
        let (Some(array), Some(object)) = (self.array_prototype, self.object_prototype) else {
            return false;
        };
        let receiver = self.get_object(id);
        let a = self.get_object(array);
        let o = self.get_object(object);
        receiver.prototype==Some(array) && a.prototype==Some(object) && o.prototype.is_none()
            && matches!(receiver.storage,super::value::PropertyStorage::Shaped{..})
            && matches!(&a.kind,ObjectKind::Array{store} if store.occupied==0 && store.sparse.as_ref().is_none_or(|t|t.is_empty()))
            && matches!(o.kind,ObjectKind::Ordinary)
            && [a,o].iter().all(|obj|matches!(obj.storage,super::value::PropertyStorage::Shaped{shape,..} if !self.shapes[shape as usize].has_index))
    }

    fn set_array_index(
        &mut self,
        id: super::value::ObjectId,
        idx: usize,
        val: JsValue,
    ) -> Result<(), VmError> {
        use super::value::PropertyValue;
        let obj = self.get_object(id);
        let ObjectKind::Array { store } = &obj.kind else {
            unreachable!()
        };
        if store.dense(idx).is_some() {
            return self.write_array_index(id, idx, val);
        }
        let descriptor = if let Some(own) = store.property(idx) {
            Some(own)
        } else if self.plain_array_chain(id) {
            None
        } else {
            let proto = obj.prototype;
            let key = self.strings.lookup_index(idx).map(PropertyKey::String);
            match super::array_index::lookup(self, proto, idx, key)? {
                #[cfg(feature = "engine")]
                super::array_index::Lookup::InvalidTypedIndex => return Ok(()),
                #[cfg(feature = "engine")]
                super::array_index::Lookup::Virtual { writable: false } => {
                    return Err(self.read_only_index_error(idx));
                }
                #[cfg(feature = "engine")]
                super::array_index::Lookup::Virtual { writable: true } => None,
                other => other.property(),
            }
        };
        if let Some(p) = descriptor {
            if let PropertyValue::Accessor {
                setter: Some(s), ..
            } = p.slot
            {
                self.call(s, JsValue::Object(id), &[val])?;
                return Ok(());
            }
            if !p.writable || matches!(p.slot, PropertyValue::Accessor { .. }) {
                return Err(self.read_only_index_error(idx));
            }
        }
        self.set_receiver_index(id, idx, val)
    }

    fn read_only_index_error(&mut self, idx: usize) -> VmError {
        let key = PropertyKey::String(self.strings.intern(&idx.to_string()));
        self.read_only_error(key)
    }

    /// ECMA-262 §10.4.5.18 TypedArraySetElement. Only non-numeric keys
    /// fall through to ordinary property assignment.
    #[cfg(feature = "engine")]
    pub(super) fn try_typed_array_element_set(
        &mut self,
        id: super::value::ObjectId,
        key: JsValue,
        val: JsValue,
    ) -> Option<Result<(), VmError>> {
        use super::host::typed_array::{coerce_element_to_le_bytes, write_element_raw};
        let ObjectKind::TypedArray {
            buffer_id,
            byte_offset,
            byte_length,
            element_kind,
        } = self.get_object(id).kind
        else {
            return None;
        };
        let index = match key {
            JsValue::Number(n) => classify_typed_array_number_key(n),
            JsValue::String(sid) => classify_typed_array_string_key(self, sid),
            _ => return None,
        };
        let mut ctx = super::value::NativeContext::new_call(self);
        let len = byte_length / u32::from(element_kind.bytes_per_element());
        match index {
            TypedArrayStringKey::NotNumeric => None,
            TypedArrayStringKey::IntegerIndex(i) if i < len => Some(write_element_raw(
                &mut ctx,
                buffer_id,
                byte_offset,
                i,
                element_kind,
                val,
            )),
            // Steps 1–2 can run user code or throw even if step 3 cannot
            // write. Never compute a byte offset for an invalid index.
            _ => Some(
                coerce_element_to_le_bytes(&mut ctx, element_kind, val, &mut [0; 8]).map(|_| ()),
            ),
        }
    }

    pub(crate) fn set_element(
        &mut self,
        obj: JsValue,
        key: JsValue,
        val: JsValue,
    ) -> Result<(), VmError> {
        // §7.2.1 RequireObjectCoercible: `null[k] = v` / `undefined[k] = v` throw.
        super::coerce::require_object_coercible(obj)?;
        let key = if matches!(key, JsValue::Object(_)) {
            let mut roots = self.push_stack_scope();
            roots.stack.extend([obj, key, val]);
            roots.element_key(key)?
        } else {
            self.element_key(key)?
        };
        if let JsValue::Object(id) = obj {
            #[cfg(feature = "engine")]
            if self.remote_window(id).is_some() {
                return Err(self.deny_window_access());
            }
            // TypedArray integer-indexed write dispatches ahead of
            // the Array / Arguments fast path — see
            // `try_typed_array_element_set` for rationale.
            #[cfg(feature = "engine")]
            if let Some(result) = self.try_typed_array_element_set(id, key, val) {
                return result;
            }
            // Numeric key → Array/Arguments dense-storage fast path.
            if let JsValue::Number(n) = key {
                if let Some(idx) = try_as_array_index(n) {
                    let obj_ref = self.get_object_mut(id);
                    match &mut obj_ref.kind {
                        ObjectKind::Array { .. } => return self.set_array_index(id, idx, val),
                        ObjectKind::Arguments { ref mut values }
                            if values.get(idx).is_some_and(|v| !v.is_empty()) =>
                        {
                            values[idx] = val;
                            return Ok(());
                        }
                        _ => {}
                    }
                }
            }
            // Symbol key → §10.1.9 OrdinarySet directly (no string conversion).
            if let JsValue::Symbol(sid) = key {
                let pk = PropertyKey::Symbol(sid);
                return self.ordinary_set(id, pk, val, obj);
            }
            let key_id = to_string(self, key)?;
            // Numeric-string key on Array → dense-storage fast path.
            if matches!(self.get_object(id).kind, ObjectKind::Array { .. }) {
                let key_units = self.strings.get(key_id);
                if let Some(idx) = parse_array_index_u16(key_units) {
                    return self.set_array_index(id, idx, val);
                }
            }
            return self.set_property_val(obj, key_id, val);
        }

        // Primitive base (after RequireObjectCoercible): box for descriptor
        // lookup per §6.2.5.6 PutValue step 3.a, keeping the original base
        // as Receiver so `ordinary_set` rejects data writes via §10.1.9.2
        // step 2.b.  (Array-style fast paths don't apply: primitive
        // wrappers are never `ObjectKind::Array`.)
        if let JsValue::Symbol(sid) = key {
            let target = super::coerce::to_object(self, obj)?;
            self.ordinary_set(target, PropertyKey::Symbol(sid), val, obj)?;
            return Ok(());
        }
        let key_id = to_string(self, key)?;
        self.set_property_val(obj, key_id, val)
    }
}
