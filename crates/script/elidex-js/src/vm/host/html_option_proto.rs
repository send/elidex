//! `HTMLOptionElement.prototype` intrinsic — per-tag prototype layer
//! for `<option>` wrappers (HTML §4.10.10).
//!
//! ## Layering
//!
//! Per CLAUDE.md "Layering mandate", this file contains only the
//! engine-bound responsibilities: prototype install, brand check,
//! reflected attribute shaping, and JsValue↔Entity marshalling.
//! HTML §4.10.10 distinguishes the `selected` content attribute
//! from the option's current selectedness.
//!
//! ## Members installed
//!
//! - `disabled` — reflects this option's own attribute. A disabled optgroup
//!   can disable the option while this property remains false (HTML §4.10.10).
//! - `label` — returns the attribute even when empty. Only a missing
//!   attribute falls back to the same text as `option.text`.
//! - `value` — DOMString reflect; falls back to `text` when absent.
//! - `text` — the getter collects HTML-aware text under HTML §4.10.10,
//!   collapsing ASCII whitespace (`#11-option-text-algorithm`).
//!   The setter uses Node.textContent to perform string replace all.
//! - `defaultSelected` — boolean reflect of the `selected` content
//!   attribute.
//! - `selected` — the selectedness.
//! - `index` — read-only position in the select element’s list of options,
//!   or zero if this option belongs to no such list.
//! - `form` — read-only, via the nearest ancestor select (HTML §4.10.10).

#![cfg(feature = "engine")]

use super::super::shape;
use super::super::value::{JsValue, NativeContext, Object, ObjectKind, PropertyStorage, VmError};
use super::super::VmInner;

use elidex_ecs::{Entity, NodeKind};

impl VmInner {
    /// Allocate `HTMLOptionElement.prototype` chained to
    /// `HTMLElement.prototype`.
    pub(in crate::vm) fn register_html_option_prototype(&mut self) {
        let parent = self
            .html_element_prototype
            .expect("register_html_option_prototype called before register_html_element_prototype");
        let proto_id = self.alloc_object(Object {
            kind: ObjectKind::Ordinary,
            storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
            prototype: Some(parent),
            extensible: true,
        });
        self.html_option_prototype = Some(proto_id);

        let attrs = shape::PropertyAttrs::WEBIDL_RO_ACCESSOR;

        // Bind the boolean reflector here. The ancestor check belongs
        // to the separate option disabledness algorithm (HTML §4.10.10).
        self.install_accessor_pair(
            proto_id,
            self.well_known.disabled,
            native_option_get_disabled,
            Some(native_option_set_disabled),
            attrs,
        );
        // HTML §4.10.10: the label getter preserves an empty attribute.
        self.install_accessor_pair(
            proto_id,
            self.well_known.label_attr,
            native_option_get_label,
            Some(native_option_set_label),
            attrs,
        );
        // value — DOMString reflect (falls back to text when absent).
        self.install_accessor_pair(
            proto_id,
            self.well_known.value,
            native_option_get_value,
            Some(native_option_set_value),
            attrs,
        );
        // HTML §4.10.10 text getter uses HTML-aware text without image alt.
        self.install_accessor_pair(
            proto_id,
            self.well_known.text,
            native_option_get_text,
            Some(native_option_set_text),
            attrs,
        );
        // HTML §4.10.10: defaultSelected reflects the selected attribute.
        self.install_accessor_pair(
            proto_id,
            self.well_known.default_selected,
            native_option_get_default_selected,
            Some(native_option_set_default_selected),
            attrs,
        );
        self.install_accessor_pair(
            proto_id,
            self.well_known.selected,
            native_option_get_selected,
            Some(native_option_set_selected),
            attrs,
        );
        // index — read-only.
        self.install_accessor_pair(
            proto_id,
            self.well_known.index,
            native_option_get_index,
            None,
            attrs,
        );
        // form — read-only.
        self.install_accessor_pair(
            proto_id,
            self.well_known.form_attr,
            native_option_get_form,
            None,
            attrs,
        );
    }
}

fn require_option_receiver(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    method: &str,
) -> Result<Option<Entity>, VmError> {
    let Some(entity) =
        super::event_target::require_receiver(ctx, this, "HTMLOptionElement", method, |k| {
            k == NodeKind::Element
        })?
    else {
        return Ok(None);
    };
    if !ctx.host().tag_matches_ascii_case(entity, "option") {
        return Err(VmError::type_error(format!(
            "Failed to execute '{method}' on 'HTMLOptionElement': Illegal invocation"
        )));
    }
    Ok(Some(entity))
}

// ---------------------------------------------------------------------------
// Boolean reflect helpers
// ---------------------------------------------------------------------------

fn bool_reflect_get(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    method: &str,
    attr: &str,
) -> Result<JsValue, VmError> {
    let Some(entity) = require_option_receiver(ctx, this, method)? else {
        return Ok(JsValue::Boolean(false));
    };
    Ok(JsValue::Boolean(
        ctx.host().dom().has_attribute(entity, attr),
    ))
}

fn bool_reflect_set(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
    method: &str,
    attr: &str,
) -> Result<JsValue, VmError> {
    let Some(entity) = require_option_receiver(ctx, this, method)? else {
        return Ok(JsValue::Undefined);
    };
    let val = args.first().copied().unwrap_or(JsValue::Undefined);
    let flag = super::super::coerce::to_boolean(ctx.vm, val);
    if flag {
        super::element_attrs::attr_set(ctx, entity, attr, "");
    } else {
        super::element_attrs::attr_remove(ctx, entity, attr);
    }
    Ok(JsValue::Undefined)
}

fn native_option_get_disabled(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    bool_reflect_get(ctx, this, "disabled", "disabled")
}

fn native_option_set_disabled(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    bool_reflect_set(ctx, this, args, "disabled", "disabled")
}

fn native_option_get_default_selected(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    bool_reflect_get(ctx, this, "defaultSelected", "selected")
}

fn native_option_set_default_selected(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    bool_reflect_set(ctx, this, args, "defaultSelected", "selected")
}

// ---------------------------------------------------------------------------
// label / value — DOMString reflect with `text` fallback
// ---------------------------------------------------------------------------

fn native_option_get_label(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let empty = ctx.vm.well_known.empty;
    let Some(entity) = require_option_receiver(ctx, this, "label")? else {
        return Ok(JsValue::String(empty));
    };
    let attr_present = ctx.host().dom().has_attribute(entity, "label");
    if attr_present {
        let sid = match ctx.dom_and_strings_if_bound() {
            Some((dom, strings)) => dom.with_attribute(entity, "label", |v| {
                v.map_or(empty, |s| strings.intern_dom(s))
            }),
            None => empty,
        };
        return Ok(JsValue::String(sid));
    }
    // HTML §4.10.10 label getter steps 1–3: only a missing attribute
    // reaches the label algorithm with includeAltText = false. An empty
    // label already returned above, unlike the display fallback (§15.5.16).
    option_text_value(ctx, entity)
}

fn native_option_set_label(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let Some(entity) = require_option_receiver(ctx, this, "label")? else {
        return Ok(JsValue::Undefined);
    };
    let val = args.first().copied().unwrap_or(JsValue::Undefined);
    let sid = super::super::coerce::to_string(ctx.vm, val)?;
    let s = ctx.vm.strings.dom_string(sid);
    super::element_attrs::attr_set(ctx, entity, "label", s);
    Ok(JsValue::Undefined)
}

fn native_option_get_value(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let empty = ctx.vm.well_known.empty;
    let Some(entity) = require_option_receiver(ctx, this, "value")? else {
        return Ok(JsValue::String(empty));
    };
    let attr_present = ctx.host().dom().has_attribute(entity, "value");
    if attr_present {
        let sid = match ctx.dom_and_strings_if_bound() {
            Some((dom, strings)) => dom.with_attribute(entity, "value", |v| {
                v.map_or(empty, |s| strings.intern_dom(s))
            }),
            None => empty,
        };
        return Ok(JsValue::String(sid));
    }
    // With no value attribute, use HTML-aware text (§4.10.10, #11-option-text-algorithm).
    option_text_value(ctx, entity)
}

fn native_option_set_value(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let Some(entity) = require_option_receiver(ctx, this, "value")? else {
        return Ok(JsValue::Undefined);
    };
    let val = args.first().copied().unwrap_or(JsValue::Undefined);
    let sid = super::super::coerce::to_string(ctx.vm, val)?;
    let s = ctx.vm.strings.dom_string(sid);
    super::element_attrs::attr_set(ctx, entity, "value", s);
    Ok(JsValue::Undefined)
}

// ---------------------------------------------------------------------------
// text — Node.textContent shim
// ---------------------------------------------------------------------------

fn option_text_value(ctx: &mut NativeContext<'_>, entity: Entity) -> Result<JsValue, VmError> {
    let text = elidex_form::option_text(ctx.host().dom(), entity);
    Ok(JsValue::String(
        ctx.intern_utf16(&text.units().collect::<Vec<_>>()),
    ))
}

fn native_option_get_text(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let Some(entity) = require_option_receiver(ctx, this, "text")? else {
        return Ok(JsValue::String(ctx.vm.well_known.empty));
    };
    option_text_value(ctx, entity)
}

fn native_option_set_text(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let Some(entity) = require_option_receiver(ctx, this, "text")? else {
        return Ok(JsValue::Undefined);
    };
    let val = args.first().copied().unwrap_or(JsValue::Undefined);
    let coerced = JsValue::String(super::super::coerce::to_string(ctx.vm, val)?);
    super::dom_bridge::invoke_dom_api(ctx, "textContent.set", entity, &[coerced])?;
    Ok(JsValue::Undefined)
}

// ---------------------------------------------------------------------------
// selected
// ---------------------------------------------------------------------------

fn native_option_get_selected(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let Some(entity) = require_option_receiver(ctx, this, "selected")? else {
        return Ok(JsValue::Boolean(false));
    };
    Ok(JsValue::Boolean(elidex_form::is_selected(
        ctx.host().dom(),
        entity,
    )))
}

fn native_option_set_selected(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let Some(entity) = require_option_receiver(ctx, this, "selected")? else {
        return Ok(JsValue::Undefined);
    };
    let val = args.first().copied().unwrap_or(JsValue::Undefined);
    let selected = JsValue::Boolean(super::super::coerce::to_boolean(ctx.vm, val));
    super::dom_bridge::invoke_dom_api(ctx, "option.selected.set", entity, &[selected])
}

// ---------------------------------------------------------------------------
// index / form
// ---------------------------------------------------------------------------

fn native_option_get_index(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let Some(entity) = require_option_receiver(ctx, this, "index")? else {
        return Ok(JsValue::Number(-1.0));
    };
    // HTML #concept-option-index gives zero for options outside a list.
    let idx = elidex_form::find_option_index_in_tree(ctx.host().dom(), entity).unwrap_or(0);
    Ok(JsValue::Number(f64::from(idx)))
}

fn native_option_get_form(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let Some(entity) = require_option_receiver(ctx, this, "form")? else {
        return Ok(JsValue::Null);
    };
    // HTML §4.10.10 form getter steps 1–2: return null if there is
    // no nearest ancestor select.
    let dom = ctx.host().dom();
    let Some(select_entity) = elidex_form::find_option_select(dom, entity) else {
        return Ok(JsValue::Null);
    };
    // Step 3: return the select's form owner.
    let form = elidex_form::resolve_form_owner(dom, select_entity);
    Ok(super::dom_bridge::wrap_entity_or_null(ctx.vm, form))
}
