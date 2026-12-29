//! Attribute-related handlers: hasAttribute, toggleAttribute, getAttributeNames,
//! className, id, dataset.

use elidex_ecs::{Attributes, EcsDom, Entity};
use elidex_plugin::{DomString, JsValue};
use elidex_script_session::{
    apply_remove_attribute, apply_set_attribute, DomApiError, DomApiErrorKind, DomApiHandler,
    SessionCore,
};

use super::tree::validate_attribute_name;
use crate::util::{require_attrs, require_dom_string_arg, require_live_element};

/// DOM §4.9: whether the attribute list is nonempty.
pub struct HasAttributes;

impl DomApiHandler for HasAttributes {
    fn method_name(&self) -> &str {
        "hasAttributes"
    }

    fn invoke(
        &self,
        this: Entity,
        _args: &[JsValue],
        _session: &mut SessionCore,
        dom: &mut EcsDom,
    ) -> Result<JsValue, DomApiError> {
        require_live_element(dom, this)?;
        Ok(JsValue::Bool(
            dom.world()
                .get::<&Attributes>(this)
                .is_ok_and(|attrs| !attrs.is_empty()),
        ))
    }
}

// hasAttribute (§7i)
// ---------------------------------------------------------------------------

/// `element.hasAttribute(name)` — returns true if the attribute exists.
pub struct HasAttribute;

impl DomApiHandler for HasAttribute {
    fn method_name(&self) -> &str {
        "hasAttribute"
    }

    fn invoke(
        &self,
        this: Entity,
        args: &[JsValue],
        _session: &mut SessionCore,
        dom: &mut EcsDom,
    ) -> Result<JsValue, DomApiError> {
        // DOM §4.9 hasAttribute() step 1: HTML-namespace-gated lowercase via
        // the single canonical resolver (B2-Slice-3).
        let raw = require_dom_string_arg(args, 0)?;
        let name = dom.resolve_attribute_qname(this, &raw);
        let attrs = require_attrs(this, dom)?;
        Ok(JsValue::Bool(attrs.contains(name.as_ref())))
    }
}

// ---------------------------------------------------------------------------
// toggleAttribute (§7i)
// ---------------------------------------------------------------------------

/// `element.toggleAttribute(name, force?)` — toggles a boolean attribute.
pub struct ToggleAttribute;

impl DomApiHandler for ToggleAttribute {
    fn method_name(&self) -> &str {
        "toggleAttribute"
    }

    fn invoke(
        &self,
        this: Entity,
        args: &[JsValue],
        session: &mut SessionCore,
        dom: &mut EcsDom,
    ) -> Result<JsValue, DomApiError> {
        let raw_name = require_dom_string_arg(args, 0)?;
        // §4.9 step 1 validates the qualified name (unlike removeAttribute);
        // keep that. The name is then resolved through the single canonical
        // `EcsDom::resolve_attribute_qname` (HTML-namespace-gated lowercase,
        // SVG / MathML case-preserved) — B2-Slice-3 folds the whole surface.
        validate_attribute_name(&raw_name)?;
        let name = dom.resolve_attribute_qname(this, &raw_name).into_owned();

        let force = match args.get(1) {
            Some(JsValue::Bool(b)) => Some(*b),
            _ => None,
        };

        // Preserve the "stale / non-Element receiver → NotFoundError"
        // contract uniformly across every branch. The `has` probe below
        // collapses both "live element, attribute absent" and "dead
        // receiver" to `false`, and the forced-removal branch reaches no
        // chokepoint that could report the dead receiver — so guard up
        // front (the prior `require_attrs_mut` borrow surfaced this error).
        require_live_element(dom, this)?;

        let has = dom
            .world()
            .get::<&Attributes>(this)
            .is_ok_and(|a| a.contains(&name));

        // Route the set/remove through the record-producing
        // `apply_set_attribute` / `apply_remove_attribute` seams — the
        // canonical `EcsDom` chokepoints (so `toggleAttribute('style')`
        // invalidates the lazily-hydrated `InlineStyle` cache and every toggle
        // bumps `rev_version` + dispatches `MutationEvent::AttributeChange`)
        // PLUS the §4.9 "attributes" MutationObserver record (B2-Slice-1).
        // Boolean attributes are stored with an empty value per the HTML
        // serialization of a present boolean attribute. The receiver is a
        // confirmed live Element and each arm only mutates when it flips
        // presence, so each `apply_*` returns `Some` in the arm that runs.
        let result = match force {
            Some(true) => {
                if !has {
                    if let Some(record) = apply_set_attribute(dom, this, &name, "") {
                        session.push_notify_record(record);
                    }
                }
                true
            }
            Some(false) => {
                if has {
                    if let Some(record) = apply_remove_attribute(dom, this, &name) {
                        session.push_notify_record(record);
                    }
                }
                false
            }
            None => {
                if has {
                    if let Some(record) = apply_remove_attribute(dom, this, &name) {
                        session.push_notify_record(record);
                    }
                    false
                } else {
                    if let Some(record) = apply_set_attribute(dom, this, &name, "") {
                        session.push_notify_record(record);
                    }
                    true
                }
            }
        };
        Ok(JsValue::Bool(result))
    }
}

// ---------------------------------------------------------------------------
// getAttributeNames (§7i)
// ---------------------------------------------------------------------------

/// `element.getAttributeNames()` — returns attribute names in insertion order,
/// joined by `\0` (the JS bridge will split).
pub struct GetAttributeNames;

impl DomApiHandler for GetAttributeNames {
    fn method_name(&self) -> &str {
        "getAttributeNames"
    }

    fn invoke(
        &self,
        this: Entity,
        _args: &[JsValue],
        _session: &mut SessionCore,
        dom: &mut EcsDom,
    ) -> Result<JsValue, DomApiError> {
        let attrs = require_attrs(this, dom)?;
        let mut units = Vec::new();
        for (name, _) in attrs.iter() {
            if !units.is_empty() {
                units.push(0);
            }
            units.extend(name.units());
        }
        Ok(JsValue::String(DomString::from_units(units)))
    }
}

// ---------------------------------------------------------------------------
// className getter/setter (§7i)
// ---------------------------------------------------------------------------

/// `element.className` getter — returns the `class` attribute value.
pub struct GetClassName;

impl DomApiHandler for GetClassName {
    fn method_name(&self) -> &str {
        "className.get"
    }

    fn invoke(
        &self,
        this: Entity,
        _args: &[JsValue],
        _session: &mut SessionCore,
        dom: &mut EcsDom,
    ) -> Result<JsValue, DomApiError> {
        let attrs = require_attrs(this, dom)?;
        Ok(JsValue::String(
            attrs.get("class").cloned().unwrap_or_default(),
        ))
    }
}

/// `element.className` setter — sets the `class` attribute.
pub struct SetClassName;

impl DomApiHandler for SetClassName {
    fn method_name(&self) -> &str {
        "className.set"
    }

    fn invoke(
        &self,
        this: Entity,
        args: &[JsValue],
        _session: &mut SessionCore,
        dom: &mut EcsDom,
    ) -> Result<JsValue, DomApiError> {
        let value = require_dom_string_arg(args, 0)?;
        // Route through the canonical `EcsDom::set_attribute` chokepoint (not a
        // direct `Attributes` write) so the write bumps `rev_version` AND
        // dispatches `MutationEvent::AttributeChange` (DOM §4.9 "handle
        // attribute changes" → §4.3.2 queue a mutation record) — the prior
        // direct path skipped the mutation event. `require_live_element`
        // preserves the "stale / non-Element receiver → NotFoundError" contract
        // the chokepoint's silent-`false` return would otherwise drop (mirrors
        // `ToggleAttribute`).
        require_live_element(dom, this)?;
        dom.set_attribute(this, "class", value);
        Ok(JsValue::Undefined)
    }
}

// ---------------------------------------------------------------------------
// id getter/setter (§7i)
// ---------------------------------------------------------------------------

/// `element.id` getter — returns the `id` attribute value.
pub struct GetId;

impl DomApiHandler for GetId {
    fn method_name(&self) -> &str {
        "id.get"
    }

    fn invoke(
        &self,
        this: Entity,
        _args: &[JsValue],
        _session: &mut SessionCore,
        dom: &mut EcsDom,
    ) -> Result<JsValue, DomApiError> {
        let attrs = require_attrs(this, dom)?;
        Ok(JsValue::String(
            attrs.get("id").cloned().unwrap_or_default(),
        ))
    }
}

/// `element.id` setter — sets the `id` attribute.
pub struct SetId;

impl DomApiHandler for SetId {
    fn method_name(&self) -> &str {
        "id.set"
    }

    fn invoke(
        &self,
        this: Entity,
        args: &[JsValue],
        _session: &mut SessionCore,
        dom: &mut EcsDom,
    ) -> Result<JsValue, DomApiError> {
        let value = require_dom_string_arg(args, 0)?;
        // Chokepoint-route (see `SetClassName`): fires `MutationEvent` + bumps
        // `rev_version`; `require_live_element` keeps the dead-receiver error.
        require_live_element(dom, this)?;
        dom.set_attribute(this, "id", value);
        Ok(JsValue::Undefined)
    }
}

// ---------------------------------------------------------------------------
// Dataset helpers (§7i)
// ---------------------------------------------------------------------------

/// Convert a `data-*` attribute name to camelCase.
///
/// `"data-foo-bar"` → `"fooBar"`. The `"data-"` prefix is stripped, then
/// each `-x` sequence is converted to uppercase `X`.
#[must_use]
pub fn data_attr_to_camel(name: &DomString) -> DomString {
    let skip = if has_data_prefix(name) { 5 } else { 0 };
    let mut units = name.units().skip(skip).peekable();
    let mut result = Vec::new();
    while let Some(unit) = units.next() {
        // HTML §3.2.6.6: only consume a hyphen immediately before a
        // lowercase ASCII letter. In x--foo the first hyphen survives.
        if unit == 0x2d {
            if let Some(letter) = units.next_if(|next| (0x61..=0x7a).contains(next)) {
                result.push(letter - 0x20);
                continue;
            }
        }
        result.push(unit);
    }
    DomString::from_units(result)
}

/// Convert a dataset property name back to a content attribute.
#[must_use]
pub fn camel_to_data_attr(name: &DomString) -> DomString {
    let mut result: Vec<_> = "data-".encode_utf16().collect();
    for unit in name.units() {
        if (0x41..=0x5a).contains(&unit) {
            result.extend([0x2d, unit + 0x20]);
        } else {
            result.push(unit);
        }
    }
    DomString::from_units(result)
}

fn has_data_prefix(name: &DomString) -> bool {
    name.units().take(5).eq("data-".encode_utf16())
}

/// Whether a `data-*` **content-attribute** name contributes a
/// DOMStringMap name-value pair (HTML §3.2.6.6 "get a DOMStringMap's
/// name-value pairs" step 2): it begins with the string `data-` and its
/// remaining characters contain no ASCII upper alpha.
///
/// A `data-*` attribute whose remainder holds an uppercase letter — e.g.
/// `data-fooBar`, reachable via `setAttributeNS()` or on foreign / XML
/// content where attribute names are not ASCII-lowercased — is
/// intentionally excluded from `dataset`, and stays reachable only via
/// `getAttribute("data-fooBar")`.
fn is_dataset_pair_name(name: &DomString) -> bool {
    has_data_prefix(name) && !name.units().skip(5).any(|u| (0x41..=0x5a).contains(&u))
}

/// Whether a DOMStringMap **property** name contains a U+002D
/// HYPHEN-MINUS immediately followed by an ASCII lower alpha — the
/// HTML §3.2.6.6 setter step-1 `SyntaxError` trigger.  Such a name has
/// no round-tripping `data-*` form (the `-x` would re-derive as the
/// camelCase `X`), so writing it is rejected rather than silently
/// aliased onto a different property.
fn dataset_name_has_dash_lower(name: &DomString) -> bool {
    name.units()
        .zip(name.units().skip(1))
        .any(|(a, b)| a == 0x2d && (0x61..=0x7a).contains(&b))
}

// ---------------------------------------------------------------------------
// dataset.get / dataset.set / dataset.delete / dataset.keys
// ---------------------------------------------------------------------------

/// `element.dataset.get(key)` — read a data-* attribute by camelCase key.
pub struct DatasetGet;

impl DomApiHandler for DatasetGet {
    fn method_name(&self) -> &str {
        "dataset.get"
    }

    fn invoke(
        &self,
        this: Entity,
        args: &[JsValue],
        _session: &mut SessionCore,
        dom: &mut EcsDom,
    ) -> Result<JsValue, DomApiError> {
        let key = require_dom_string_arg(args, 0)?;
        // HTML §3.2.6.6. A dash followed by ASCII lowercase never
        // survives the supported-name conversion (foo-bar becomes fooBar).
        if dataset_name_has_dash_lower(&key) {
            return Ok(JsValue::Undefined);
        }
        let attr_name = camel_to_data_attr(&key);
        let attrs = require_attrs(this, dom)?;
        match attrs.get(&attr_name) {
            Some(val) => Ok(JsValue::String(val.clone())),
            None => Ok(JsValue::Undefined),
        }
    }
}

/// `element.dataset.set(key, value)` — set a data-* attribute by camelCase key.
pub struct DatasetSet;

impl DomApiHandler for DatasetSet {
    fn method_name(&self) -> &str {
        "dataset.set"
    }

    fn invoke(
        &self,
        this: Entity,
        args: &[JsValue],
        session: &mut SessionCore,
        dom: &mut EcsDom,
    ) -> Result<JsValue, DomApiError> {
        let key = require_dom_string_arg(args, 0)?;
        let value = require_dom_string_arg(args, 1)?;
        // HTML §3.2.6.6 DOMStringMap setter step 1: a `-` followed by an
        // ASCII lower alpha in the property name is a `SyntaxError` (no
        // valid round-tripping `data-*` form exists).
        if dataset_name_has_dash_lower(&key) {
            let key = key.to_scalar();
            return Err(DomApiError {
                kind: DomApiErrorKind::SyntaxError,
                message: format!(
                    "Failed to set the '{key}' property on 'DOMStringMap': \
                     '{key}' is not a valid property name."
                ),
            });
        }
        // Steps 2–3: fold each ASCII upper alpha to `-` + lowercase, then
        // prepend `data-`.
        let attr_name = camel_to_data_attr(&key);
        // Step 4: the derived name must be a valid attribute local name
        // (DOM §1.4) — reuse the single canonical `setAttribute` predicate
        // ([`validate_attribute_name`]) so an invalid character
        // (`dataset["a b"]` / `dataset["a=b"]`) throws `InvalidCharacterError`.
        validate_attribute_name(&attr_name)?;
        // Step 5: set the attribute value.
        //
        // Record-producing chokepoint-route (B2-Slice-2, HTML §3.2.6.6
        // data-* attributes). `camel_to_data_attr` emits the converted
        // lowercase `data-*` local name, so the §4.9 "attributes" record's
        // `attributeName` is the content-attr name (`data-foo-bar`), NOT the
        // JS camelCase key (invariant I4). `apply_set_attribute` always
        // records on a landed write; push only — `invoke_dom_api` drains
        // (Phase 2.5).
        require_live_element(dom, this)?;
        if let Some(record) = apply_set_attribute(dom, this, &attr_name, value) {
            session.push_notify_record(record);
        }
        Ok(JsValue::Undefined)
    }
}

/// `element.dataset.delete(key)` — remove a data-* attribute by camelCase key.
pub struct DatasetDelete;

impl DomApiHandler for DatasetDelete {
    fn method_name(&self) -> &str {
        "dataset.delete"
    }

    fn invoke(
        &self,
        this: Entity,
        args: &[JsValue],
        session: &mut SessionCore,
        dom: &mut EcsDom,
    ) -> Result<JsValue, DomApiError> {
        let key = require_dom_string_arg(args, 0)?;
        // HTML §3.2.6.6. A dash followed by ASCII lowercase never
        // survives the supported-name conversion (foo-bar becomes fooBar).
        if dataset_name_has_dash_lower(&key) {
            return Ok(JsValue::Undefined);
        }
        let attr_name = camel_to_data_attr(&key);
        // Record-producing chokepoint-route (B2-Slice-2, HTML §3.2.6.6
        // data-* attributes): `apply_remove_attribute` routes through
        // `EcsDom::remove_attribute` (fires `MutationEvent` only when the
        // attribute was actually present per DOM §4.9, bumps `rev_version`,
        // runs the reconcile seam) and builds the §4.9 step-1 record from the
        // removed value — recording ONLY when something was removed
        // (delete-of-absent → `None` → no record, invariant I11). Push only —
        // `invoke_dom_api` drains (Phase 2.5).
        require_live_element(dom, this)?;
        if let Some(record) = apply_remove_attribute(dom, this, &attr_name) {
            session.push_notify_record(record);
        }
        Ok(JsValue::Undefined)
    }
}

/// `element.dataset.keys()` — return all data-* attribute keys as camelCase,
/// each terminated by a zero unit, including an empty name.
pub struct DatasetKeys;

impl DomApiHandler for DatasetKeys {
    fn method_name(&self) -> &str {
        "dataset.keys"
    }

    fn invoke(
        &self,
        this: Entity,
        _args: &[JsValue],
        _session: &mut SessionCore,
        dom: &mut EcsDom,
    ) -> Result<JsValue, DomApiError> {
        let attrs = require_attrs(this, dom)?;
        // HTML §3.2.6.6 "get a DOMStringMap's name-value pairs" step 2:
        // only `data-*` attributes whose remainder holds no ASCII upper
        // alpha are exposed (step 3 then camelCases each `-x` run).
        let mut units = Vec::new();
        for (name, _) in attrs.iter().filter(|(name, _)| is_dataset_pair_name(name)) {
            units.extend(data_attr_to_camel(name).units());
            units.push(0);
        }
        Ok(JsValue::String(DomString::from_units(units)))
    }
}

/// Decode the DatasetKeys result. The terminator distinguishes a single
/// empty property from an empty list. Valid attribute names exclude NUL.
pub fn decode_dataset_keys(encoded: &DomString) -> impl Iterator<Item = DomString> + '_ {
    let mut units = encoded.units();
    std::iter::from_fn(move || {
        let mut name = Vec::new();
        for unit in units.by_ref() {
            if unit == 0 {
                return Some(DomString::from_units(name));
            }
            name.push(unit);
        }
        None
    })
}
