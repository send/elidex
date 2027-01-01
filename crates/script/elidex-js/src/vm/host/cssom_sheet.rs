//! `CSSStyleSheet` / `CSSRuleList` / `CSSStyleRule` / `StyleSheetList`
//! prototype installation and methods (CSSOM §§6.1.2, 6.4.1, 6.4.3 and 6.2.2, respectively).
//!
//! Thin bindings to `elidex_dom_api::cssom_sheet` per the CLAUDE.md Layering
//! mandate — most bodies are a single [`invoke_dom_api`] dispatch or a direct
//! allocator helper. The `StyleSheetList` natives (`length` / `item` /
//! indexed exotic) and `<style>.sheet` getter additionally call the
//! engine-independent walker [`elidex_dom_api::collect_stylesheet_owners`]
//! (and `EcsDom::has_tag` for the per-element brand) directly — same shape
//! as PR-A's `getComputedStyle` host binding, which reads `ComputedStyle` /
//! tag info via dom-api helpers without an `invoke_dom_api` round-trip.
//!
//! ## Wrapper allocators
//!
//! - [`VmInner::alloc_or_cached_stylesheet`] — `<style>.sheet` identity
//!   cached per `<style>` entity.
//! - Rule lists are interned per sheet or grouping rule.
//! - [`VmInner::alloc_rule`] — `(<style> Entity, rule_id)`
//!   identity so `sheet.cssRules[i] === sheet.cssRules[i]`.
//! - [`VmInner::alloc_or_cached_rule_style`] — `(<style> Entity, rule_id)`
//!   identity for `r.style` (CSSStyleDeclaration source=Rule).
//! - [`VmInner::alloc_style_sheet_list`] — fresh-alloc per
//!   `document.styleSheets` access.
//!
//! ## Brand-check sharing with `CSSStyleDeclaration`
//!
//! `CSSRuleStyleDeclaration` chains to the same `CSSStyleDeclaration.prototype`
//! installed in PR-A so `r.style.getPropertyValue(...)` resolves through the
//! shared method table.  The native bodies in `css_style_declaration.rs` are
//! extended to accept both `ObjectKind::CSSStyleDeclaration` and
//! `ObjectKind::CSSRuleStyleDeclaration` receivers; the kind tag distinguishes
//! the backing store at dispatch time.

#![cfg(feature = "engine")]

mod grouping;
mod media;
use super::super::shape;
use super::super::value::{
    JsValue, NativeContext, Object, ObjectId, ObjectKind, PropertyStorage, VmError,
};
use super::super::wrapper_intern::{WrapperKey, WrapperKind};
use super::super::{NativeFn, VmInner};
use super::dom_bridge::{coerce_first_arg_to_string_id, invoke_dom_api};
use elidex_css::RuleKind;
use elidex_dom_api::cssom_sheet::rule_sheet;
pub(super) use media::media_length;

use elidex_ecs::Entity;

/// Encode a CSSOM rule_id as a JS `Number` argument for engine-agnostic
/// dom-api dispatch. rule_ids transit through `JsValue::Number` so the
/// dom-api layer stays JS-engine-independent (it has no concept of a
/// branded `RuleId` type). The `f64` cast is precision-lossy beyond
/// `2^53` rule_ids; in practice a single sheet would need 9×10¹⁵
/// `insertRule` calls to reach that bound, so the lossy cast is
/// accepted. Localising the `#[allow]` here keeps the call sites quiet.
#[allow(clippy::cast_precision_loss)]
pub(super) fn rule_id_to_js(rule_id: u64) -> JsValue {
    JsValue::Number(rule_id as f64)
}

// ---------------------------------------------------------------------------
// Prototype install + wrapper allocators
// ---------------------------------------------------------------------------

impl VmInner {
    /// Install the `CSSStyleSheet` / `CSSRuleList` / `CSSStyleRule` /
    /// `StyleSheetList` prototypes.  Must run after
    /// `register_object_prototype`. The declaration prototype is lazy.
    pub(in crate::vm) fn register_cssom_sheet_prototypes(&mut self) {
        self.install_css_stylesheet_prototype();
        self.install_css_rule_list_prototype();
        self.install_rule_interfaces();
        self.install_style_sheet_list_prototype();
    }

    /// Allocate an `Ordinary` prototype chained to `Object.prototype`,
    /// install the listed accessor pairs (RO WebIDL semantics) and
    /// methods, and return its `ObjectId`. Centralises the four
    /// CSSOM-prototype shells (CSSStyleSheet / CSSRuleList /
    /// CSSStyleRule / StyleSheetList) which differ only in their
    /// property tables.
    fn alloc_simple_prototype(
        &mut self,
        accessors: &[(super::super::value::StringId, NativeFn, Option<NativeFn>)],
        methods: &[(super::super::value::StringId, NativeFn, u8)],
    ) -> ObjectId {
        let obj_proto = self.object_prototype;
        let proto = self.alloc_object(Object {
            kind: ObjectKind::Ordinary,
            storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
            prototype: obj_proto,
            extensible: true,
        });
        let ro = shape::PropertyAttrs::WEBIDL_RO_ACCESSOR;
        for &(sid, getter, setter) in accessors {
            self.install_accessor_pair(proto, sid, getter, setter, ro);
        }
        for &(name_sid, func, arity) in methods {
            // Web IDL §3.7.7. Operation length counts required arguments.
            let name = self.strings.get_utf8(name_sid);
            let method = self.create_native_with_arity(&name, func, arity);
            self.define_shaped_property(
                proto,
                super::super::value::PropertyKey::String(name_sid),
                super::super::value::PropertyValue::Data(JsValue::Object(method)),
                shape::PropertyAttrs::DATA,
            );
        }
        proto
    }

    fn install_css_stylesheet_prototype(&mut self) {
        let proto = self.alloc_simple_prototype(
            &[
                (self.well_known.css_rules, native_sheet_css_rules_get, None),
                (
                    self.well_known.owner_node,
                    native_sheet_owner_node_get,
                    None,
                ),
                (self.well_known.r#type, native_sheet_type_get, None),
                (
                    self.well_known.disabled,
                    native_sheet_disabled_get,
                    Some(native_sheet_disabled_set),
                ),
                (self.well_known.href, native_sheet_href_get, None),
            ],
            &[
                (self.well_known.insert_rule, native_sheet_insert_rule, 1),
                (self.well_known.delete_rule, native_sheet_delete_rule, 1),
            ],
        );
        self.css_stylesheet_prototype = Some(proto);
    }

    fn install_css_rule_list_prototype(&mut self) {
        let proto = self.alloc_simple_prototype(
            &[(self.well_known.length, native_rule_list_length_get, None)],
            &[(self.well_known.item, native_rule_list_item, 1)],
        );
        self.css_list_interface("CSSRuleList", proto);
        self.css_rule_list_prototype = Some(proto);
    }

    fn install_style_sheet_list_prototype(&mut self) {
        let proto = self.alloc_simple_prototype(
            &[(
                self.well_known.length,
                native_style_sheet_list_length_get,
                None,
            )],
            &[(self.well_known.item, native_style_sheet_list_item, 1)],
        );
        self.style_sheet_list_prototype = Some(proto);
    }

    /// Intern the sheet wrapper for a style or loaded stylesheet link element.
    /// CSSOM §6.3.2 defines the associated sheet returned by `LinkStyle.sheet`.
    pub(crate) fn alloc_or_cached_stylesheet(&mut self, owner: Entity) -> ObjectId {
        self.intern_wrapper(WrapperKey::entity(owner, WrapperKind::StyleSheet), |vm| {
            let proto = vm
                .css_stylesheet_prototype
                .expect("alloc_or_cached_stylesheet before register_cssom_sheet_prototypes");
            vm.alloc_object(Object {
                kind: ObjectKind::CSSStyleSheet {
                    entity_bits: owner.to_bits().get(),
                },
                storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
                prototype: Some(proto),
                extensible: false,
            })
        })
    }

    /// Child lists participate in the same lifetime as their parent rule.
    pub(crate) fn alloc_css_rule_list(&mut self, owner: Entity, parent: Option<u64>) -> ObjectId {
        if let Some(id) = parent {
            return self.intern_wrapper(
                WrapperKey::entity_rule(owner, WrapperKind::ChildRuleList, id),
                |vm| vm.new_css_rule_list(owner, parent),
            );
        }
        self.intern_wrapper(WrapperKey::entity(owner, WrapperKind::RootRuleList), |vm| {
            vm.new_css_rule_list(owner, None)
        })
    }

    fn new_css_rule_list(&mut self, owner: Entity, parent: Option<u64>) -> ObjectId {
        let proto = self
            .css_rule_list_prototype
            .expect("alloc_css_rule_list before register_cssom_sheet_prototypes");
        self.alloc_object(Object {
            kind: ObjectKind::CSSRuleList {
                sheet_entity_bits: owner.to_bits().get(),
                parent,
            },
            storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
            prototype: Some(proto),
            extensible: true,
        })
    }

    /// Allocate (or return cached) `CSSStyleRule` wrapper for
    /// `(sheet, rule_id)`.
    pub(crate) fn alloc_or_cached_css_style_rule(
        &mut self,
        sheet: Entity,
        rule_id: u64,
    ) -> ObjectId {
        self.alloc_rule(sheet, rule_id, RuleKind::Style)
    }

    fn alloc_rule(&mut self, sheet: Entity, rule_id: u64, kind: RuleKind) -> ObjectId {
        self.intern_wrapper(
            WrapperKey::entity_rule(sheet, WrapperKind::CssStyleRule, rule_id),
            |vm| {
                let proto = match kind {
                    RuleKind::Style => vm.css_style_rule_prototype,
                    RuleKind::Media => vm.css_media_rule_prototype,
                    RuleKind::Supports => vm.css_supports_rule_prototype,
                }
                .expect("CSS rule prototype");
                vm.alloc_object(Object {
                    kind: ObjectKind::CSSRule {
                        kind,
                        sheet_entity_bits: sheet.to_bits().get(),
                        rule_id,
                    },
                    storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
                    prototype: Some(proto),
                    extensible: true,
                })
            },
        )
    }

    /// Allocate (or return cached) Rule-source `CSSStyleDeclaration` wrapper
    /// for `(sheet, rule_id)`.  Chains to the shared
    /// `CSSStyleDeclaration.prototype` from PR-A.
    pub(crate) fn alloc_or_cached_rule_style(&mut self, sheet: Entity, rule_id: u64) -> ObjectId {
        self.intern_wrapper(
            WrapperKey::entity_rule(sheet, WrapperKind::RuleStyle, rule_id),
            |vm| {
                let proto = vm.ensure_style_prototype();
                vm.alloc_object(Object {
                    kind: ObjectKind::CSSRuleStyleDeclaration {
                        sheet_entity_bits: sheet.to_bits().get(),
                        rule_id,
                    },
                    storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
                    prototype: Some(proto),
                    extensible: true,
                })
            },
        )
    }

    /// Allocate a fresh `StyleSheetList` wrapper.  Not cached.
    pub(crate) fn alloc_style_sheet_list(&mut self, document: Entity) -> ObjectId {
        let proto = self
            .style_sheet_list_prototype
            .expect("alloc_style_sheet_list before register_cssom_sheet_prototypes");
        self.alloc_object(Object {
            kind: ObjectKind::StyleSheetList {
                document_entity_bits: document.to_bits().get(),
            },
            storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
            prototype: Some(proto),
            extensible: true,
        })
    }
}

// ---------------------------------------------------------------------------
// Brand-check helpers
// ---------------------------------------------------------------------------

/// Brand-check a JS receiver and decode its branded payload via
/// `decode`. `Illegal invocation` covers both "wrong receiver type" and
/// "stale entity bits" — distinguishing the two is not observable. The bits
/// carry no World: a bind to another World is refused (`WorldBinding`), and
/// nothing is checked here. Returning a single TypeError matches the WebIDL
/// §3.10 brand-check shape.
fn require_branded<T>(
    ctx: &NativeContext<'_>,
    this: JsValue,
    class: &'static str,
    method: &'static str,
    decode: impl FnOnce(&ObjectKind) -> Option<T>,
) -> Result<T, VmError> {
    let illegal = || {
        VmError::type_error(format!(
            "Failed to execute '{method}' on '{class}': Illegal invocation"
        ))
    };
    let JsValue::Object(id) = this else {
        return Err(illegal());
    };
    decode(&ctx.vm.get_object(id).kind).ok_or_else(illegal)
}

fn require_sheet_receiver(
    ctx: &NativeContext<'_>,
    this: JsValue,
    method: &'static str,
) -> Result<Entity, VmError> {
    require_branded(ctx, this, "CSSStyleSheet", method, |kind| {
        if let ObjectKind::CSSStyleSheet { entity_bits } = kind {
            Entity::from_bits(*entity_bits)
        } else {
            None
        }
    })
}

fn require_rule_list_receiver(
    ctx: &NativeContext<'_>,
    this: JsValue,
    method: &'static str,
) -> Result<(Entity, Option<u64>), VmError> {
    require_branded(ctx, this, "CSSRuleList", method, |kind| {
        if let ObjectKind::CSSRuleList {
            sheet_entity_bits,
            parent,
        } = kind
        {
            Some((Entity::from_bits(*sheet_entity_bits)?, *parent))
        } else {
            None
        }
    })
}

fn require_style_rule_receiver(
    ctx: &NativeContext<'_>,
    this: JsValue,
    method: &'static str,
) -> Result<(Entity, u64), VmError> {
    require_branded(ctx, this, "CSSStyleRule", method, |kind| {
        if let ObjectKind::CSSRule {
            kind: RuleKind::Style,
            sheet_entity_bits,
            rule_id,
        } = kind
        {
            Entity::from_bits(*sheet_entity_bits).map(|e| (e, *rule_id))
        } else {
            None
        }
    })
}

fn require_style_sheet_list_receiver(
    ctx: &NativeContext<'_>,
    this: JsValue,
    method: &'static str,
) -> Result<Entity, VmError> {
    require_branded(ctx, this, "StyleSheetList", method, |kind| {
        if let ObjectKind::StyleSheetList {
            document_entity_bits,
        } = kind
        {
            Entity::from_bits(*document_entity_bits)
        } else {
            None
        }
    })
}

// ---------------------------------------------------------------------------
// CSSStyleSheet natives
// ---------------------------------------------------------------------------

fn native_sheet_css_rules_get(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let entity = require_sheet_receiver(ctx, this, "cssRules")?;
    check_access(ctx, entity, None)?;
    let id = ctx.vm.alloc_css_rule_list(entity, None);
    Ok(JsValue::Object(id))
}

fn native_sheet_owner_node_get(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let entity = require_sheet_receiver(ctx, this, "ownerNode")?;
    let Some(hd) = ctx.host_if_bound() else {
        return Ok(JsValue::Null);
    };
    if hd.dom().node_kind(entity).is_none() {
        return Ok(JsValue::Null);
    }
    let id = ctx.vm.create_element_wrapper(entity);
    Ok(JsValue::Object(id))
}

fn native_sheet_type_get(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let _ = require_sheet_receiver(ctx, this, "type")?;
    let sid = ctx.vm.strings.intern("text/css");
    Ok(JsValue::String(sid))
}

fn native_sheet_disabled_get(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    // PR-B does not propagate `disabled` to the cascade — the bit is stored
    // as a property on the wrapper (extensibility=false prevents that on
    // instances) so we always return `false`.  Surfacing a real disabled
    // bit lands in slot `#11-stylesheet-disabled` alongside cascade
    // invalidation plumbing.
    let _ = require_sheet_receiver(ctx, this, "disabled")?;
    Ok(JsValue::Boolean(false))
}

fn native_sheet_disabled_set(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    // Silent no-op as far as cascade plumbing — see
    // `native_sheet_disabled_get`.  ToBoolean is infallible (Symbol
    // and every other type coerce to a boolean per ECMA-262 §7.1.2); we
    // still call it for shape consistency with the would-be
    // observable spec algorithm, even though no value is recorded.
    // A real WebIDL strict-boolean conversion path lands with the
    // cascade-disabled wiring (slot `#11-stylesheet-disabled`).
    let _ = require_sheet_receiver(ctx, this, "disabled")?;
    let arg = args.first().copied().unwrap_or(JsValue::Undefined);
    let _ = super::super::coerce::to_boolean(ctx.vm, arg);
    Ok(JsValue::Undefined)
}

fn native_sheet_href_get(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    // CSSOM §6.1.1 `StyleSheet.href`: the location of the style sheet.
    // `<link>`-loaded sheets carry the resolved absolute URL (read from
    // the engine-independent `LinkStylesheet` component via dom-api);
    // `<style>` sheets have no href and return null.
    let entity = require_sheet_receiver(ctx, this, "href")?;
    let Some(hd) = ctx.host_if_bound() else {
        return Ok(JsValue::Null);
    };
    let Some(href) = elidex_dom_api::link_sheet_href(entity, hd.dom()) else {
        return Ok(JsValue::Null);
    };
    let sid = ctx.vm.strings.intern(&href);
    Ok(JsValue::String(sid))
}

fn native_sheet_insert_rule(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let entity = require_sheet_receiver(ctx, this, "insertRule")?;
    insert_rule(ctx, entity, None, args)
}

fn insert_rule(
    ctx: &mut NativeContext<'_>,
    entity: Entity,
    parent: Option<u64>,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    if args.is_empty() {
        return Err(VmError::type_error("insertRule requires a rule"));
    }
    let rule_sid = coerce_first_arg_to_string_id(ctx, args)?;
    // CSSOM IDL: `insertRule(CSSOMString rule, optional unsigned long index = 0)`.
    // Missing arg defaults to 0; otherwise apply WebIDL `unsigned long` →
    // ToUint32 coercion before forwarding to the dom-api handler so callers
    // like `insertRule(rule, '1')` land at index 1, not 0.
    let index_value = match args.get(1).copied() {
        None | Some(JsValue::Undefined) => JsValue::Number(0.0),
        Some(v) => JsValue::Number(f64::from(super::super::coerce::to_uint32(ctx.vm, v)?)),
    };
    if ctx.host_if_bound().is_none() {
        return Ok(JsValue::Number(0.0));
    }
    invoke_dom_api(
        ctx,
        "stylesheet.insertRule",
        entity,
        &[
            JsValue::String(rule_sid),
            index_value,
            parent.map_or(JsValue::Undefined, rule_id_to_js),
        ],
    )
}

fn native_sheet_delete_rule(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let entity = require_sheet_receiver(ctx, this, "deleteRule")?;
    delete_rule(ctx, entity, None, args)
}

fn delete_rule(
    ctx: &mut NativeContext<'_>,
    entity: Entity,
    parent: Option<u64>,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    // CSSOM IDL: `deleteRule(unsigned long index)` — required arg.
    // Missing arg → WebIDL TypeError; provided → ToUint32 coercion.
    let Some(arg) = args.first().copied() else {
        return Err(VmError::type_error(
            "Failed to execute 'deleteRule' on 'CSSStyleSheet': 1 argument required, but only 0 present.",
        ));
    };
    let idx = super::super::coerce::to_uint32(ctx.vm, arg)?;
    if ctx.host_if_bound().is_none() {
        return Ok(JsValue::Undefined);
    }
    let result = invoke_dom_api(
        ctx,
        "stylesheet.deleteRule",
        entity,
        &[
            JsValue::Number(f64::from(idx)),
            parent.map_or(JsValue::Undefined, rule_id_to_js),
        ],
    )?;
    if let JsValue::Number(root) = result {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        discard_unobserved(ctx, entity, root as u64);
    }
    Ok(JsValue::Undefined)
}

/// Do not wait for a VM allocation or GC to reclaim never-wrapped rules.
fn discard_unobserved(ctx: &mut NativeContext<'_>, owner: Entity, root: u64) {
    let Some(hd) = ctx.host_if_bound() else {
        return;
    };
    let Some(tree) = hd.session().detached_rules.get(owner, root) else {
        return;
    };
    let ids = tree.rule_ids().collect::<Vec<_>>();
    if !ids.into_iter().any(|id| {
        [
            WrapperKind::CssStyleRule,
            WrapperKind::RuleStyle,
            WrapperKind::ChildRuleList,
            WrapperKind::MediaList,
        ]
        .into_iter()
        .any(|kind| {
            hd.wrapper_store
                .contains_key(&WrapperKey::entity_rule(owner, kind, id))
        })
    }) {
        hd.session().detached_rules.discard(owner, root);
    }
}

// ---------------------------------------------------------------------------
// CSSRuleList natives
// ---------------------------------------------------------------------------

pub(super) fn check_access(
    ctx: &mut NativeContext<'_>,
    owner: Entity,
    target: Option<u64>,
) -> Result<(), VmError> {
    let Some(hd) = ctx.host_if_bound() else {
        return Ok(());
    };
    hd.with_session_and_dom(|session, dom| {
        elidex_dom_api::cssom_sheet::check_rule_access(owner, target, session, dom)
    })
    .map_err(|err| super::dom_bridge::dom_api_error_to_vm_error(ctx.vm, err))
}

fn read<R>(
    ctx: &mut NativeContext<'_>,
    owner: Entity,
    parent: Option<u64>,
    project: impl FnOnce(&elidex_css::Stylesheet) -> R,
) -> Result<Option<R>, VmError> {
    let Some(hd) = ctx.host_if_bound() else {
        return Ok(None);
    };
    hd.with_session_and_dom(|session, dom| rule_sheet(owner, parent, session, dom).map(project))
        .map(Some)
        .map_err(|err| super::dom_bridge::dom_api_error_to_vm_error(ctx.vm, err))
}

fn list_length(len: usize) -> JsValue {
    JsValue::Number(f64::from(u32::try_from(len).unwrap_or(u32::MAX)))
}

pub(super) fn native_rule_list_length_get(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _: &[JsValue],
) -> Result<JsValue, VmError> {
    let (owner, parent) = require_rule_list_receiver(ctx, this, "length")?;
    Ok(list_length(
        read(ctx, owner, parent, |s| s.visible_rules(parent).count())?.unwrap_or(0),
    ))
}

fn item_index(ctx: &mut NativeContext<'_>, args: &[JsValue]) -> Result<u32, VmError> {
    let arg = args
        .first()
        .copied()
        .ok_or_else(|| VmError::type_error("item requires an index"))?;
    super::super::coerce::to_uint32(ctx.vm, arg)
}

fn native_rule_list_item(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let (owner, parent) = require_rule_list_receiver(ctx, this, "item")?;
    let index = item_index(ctx, args)?;
    Ok(rule_at(ctx, owner, parent, index)?.unwrap_or(JsValue::Null))
}

fn rule_at(
    ctx: &mut NativeContext<'_>,
    owner: Entity,
    parent: Option<u64>,
    index: u32,
) -> Result<Option<JsValue>, VmError> {
    let Some((id, kind)) = read(ctx, owner, parent, |s| {
        s.visible_rules(parent).nth(index as usize)
    })?
    .flatten() else {
        return Ok(None);
    };
    Ok(Some(JsValue::Object(ctx.vm.alloc_rule(owner, id, kind))))
}

/// Indexed-property exotic dispatch from `ops_element::get_element` — `list[i]`
/// returns the same wrapper as `list.item(i)` for supported indices only.
/// Web IDL #LegacyPlatformObjectGetOwnProperty and CSSOM
/// #the-cssrulelist-interface leave other keys to ordinary lookup.
pub(crate) fn try_indexed_get_rule_list(
    vm: &mut VmInner,
    id: ObjectId,
    key: JsValue,
) -> Option<Result<JsValue, VmError>> {
    let idx = match key {
        // ECMA-262 §7.1.22 canonical numeric-index string range is
        // `[0, 2^32-2]` — the same bound that
        // `coerce_format::parse_array_index_u32` and
        // `class_list::try_indexed_get` enforce for ES array-index
        // semantics.  Without the upper-bound guard, `list[2^32-1]`
        // would be intercepted as an index access and route through
        // `item` (returning null) instead of falling through to
        // ordinary [[Get]] / the prototype chain.
        JsValue::Number(n) if n.is_finite() && (0.0..=f64::from(u32::MAX - 1)).contains(&n) => {
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let i = n as u32;
            if f64::from(i) != n {
                return None;
            }
            i
        }
        JsValue::String(sid) => {
            let units = vm.strings.get(sid);
            super::super::coerce_format::parse_array_index_u32(units)?
        }
        _ => return None,
    };
    if !vm.is_bound() {
        return None;
    }
    let mut ctx = NativeContext::new_call(vm);
    match ctx.vm.get_object(id).kind {
        ObjectKind::CSSRuleList {
            sheet_entity_bits,
            parent,
        } => rule_at(&mut ctx, Entity::from_bits(sheet_entity_bits)?, parent, idx).transpose(),
        ObjectKind::MediaList {
            sheet_entity_bits,
            rule_id,
        } => media::indexed(
            &mut ctx,
            Entity::from_bits(sheet_entity_bits)?,
            rule_id,
            idx,
        )
        .transpose(),
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// CSSStyleRule natives
// ---------------------------------------------------------------------------

fn native_style_rule_css_text_get(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let (sheet, rule_id, _) = grouping::rule(ctx, this, "cssText")?;
    if ctx.host_if_bound().is_none() {
        return Ok(JsValue::String(ctx.vm.well_known.empty));
    }
    invoke_dom_api(ctx, "rule.cssText.get", sheet, &[rule_id_to_js(rule_id)])
}

fn native_style_rule_selector_text_get(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let (sheet, rule_id) = require_style_rule_receiver(ctx, this, "selectorText")?;
    if ctx.host_if_bound().is_none() {
        return Ok(JsValue::String(ctx.vm.well_known.empty));
    }
    invoke_dom_api(
        ctx,
        "rule.selectorText.get",
        sheet,
        &[rule_id_to_js(rule_id)],
    )
}

fn native_style_rule_selector_text_set(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let (sheet, rule_id) = require_style_rule_receiver(ctx, this, "selectorText")?;
    let text = coerce_first_arg_to_string_id(ctx, args)?;
    if ctx.host_if_bound().is_none() {
        return Ok(JsValue::Undefined);
    }
    invoke_dom_api(
        ctx,
        "rule.selectorText.set",
        sheet,
        &[rule_id_to_js(rule_id), JsValue::String(text)],
    )
}

fn native_style_rule_style_get(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let (sheet, rule_id) = require_style_rule_receiver(ctx, this, "style")?;
    check_access(ctx, sheet, Some(rule_id))?;
    let id = ctx.vm.alloc_or_cached_rule_style(sheet, rule_id);
    Ok(JsValue::Object(id))
}

fn native_style_rule_parent_style_sheet_get(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let (sheet, rule_id, _) = grouping::rule(ctx, this, "parentStyleSheet")?;
    check_access(ctx, sheet, Some(rule_id))?;
    let Some(sheet) = ctx.host_if_bound().and_then(|hd| {
        elidex_dom_api::cssom_sheet::parent_style_sheet(sheet, rule_id, hd.session())
    }) else {
        return Ok(JsValue::Null);
    };
    let id = ctx.vm.alloc_or_cached_stylesheet(sheet);
    Ok(JsValue::Object(id))
}

// ---------------------------------------------------------------------------
// StyleSheetList natives
// ---------------------------------------------------------------------------

pub(super) fn native_style_sheet_list_length_get(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let document = require_style_sheet_list_receiver(ctx, this, "length")?;
    let Some(hd) = ctx.host_if_bound() else {
        return Ok(JsValue::Number(0.0));
    };
    let count = elidex_dom_api::count_stylesheet_owners(document, hd.dom());
    #[allow(clippy::cast_precision_loss)]
    Ok(JsValue::Number(count as f64))
}

fn native_style_sheet_list_item(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let document = require_style_sheet_list_receiver(ctx, this, "item")?;
    let arg = args.first().copied().unwrap_or(JsValue::Undefined);
    let idx = super::super::coerce::to_uint32(ctx.vm, arg)?;
    let Some(hd) = ctx.host_if_bound() else {
        return Ok(JsValue::Null);
    };
    let owners = elidex_dom_api::collect_stylesheet_owners(document, hd.dom());
    let Some(&owner) = owners.get(idx as usize) else {
        return Ok(JsValue::Null);
    };
    let id = ctx.vm.alloc_or_cached_stylesheet(owner);
    Ok(JsValue::Object(id))
}

/// CSSOM #the-stylesheetlist-interface. Outside the supported range,
/// only the explicit `item` method returns null.
pub(crate) fn try_indexed_get_style_sheet_list(
    vm: &mut VmInner,
    id: ObjectId,
    key: JsValue,
) -> Option<Result<JsValue, VmError>> {
    let ObjectKind::StyleSheetList {
        document_entity_bits,
    } = vm.get_object(id).kind
    else {
        return None;
    };
    let document = Entity::from_bits(document_entity_bits)?;
    let idx = match key {
        // ECMA-262 §7.1.22 canonical numeric-index string range is
        // `[0, 2^32-2]` — the same bound that
        // `coerce_format::parse_array_index_u32` and
        // `class_list::try_indexed_get` enforce for ES array-index
        // semantics.  Without the upper-bound guard, `list[2^32-1]`
        // would be intercepted as an index access and route through
        // `item` (returning null) instead of falling through to
        // ordinary [[Get]] / the prototype chain.
        JsValue::Number(n) if n.is_finite() && (0.0..=f64::from(u32::MAX - 1)).contains(&n) => {
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let i = n as u32;
            if f64::from(i) != n {
                return None;
            }
            i
        }
        JsValue::String(sid) => {
            let units = vm.strings.get(sid);
            super::super::coerce_format::parse_array_index_u32(units)?
        }
        _ => return None,
    };
    let owner_opt = match vm.host_data.as_deref_mut() {
        Some(hd) if hd.is_bound() => elidex_dom_api::collect_stylesheet_owners(document, hd.dom())
            .get(idx as usize)
            .copied(),
        _ => return None,
    };
    let owner = owner_opt?;
    let wrapper = vm.alloc_or_cached_stylesheet(owner);
    Some(Ok(JsValue::Object(wrapper)))
}

/// `HTMLStyleElement.prototype.sheet` getter (CSSOM §6.3.2). Returns the
/// cached `CSSStyleSheet` wrapper for `<style>`. Foreign
/// receivers (`getter.call(<div>)` etc.) throw `TypeError` per WebIDL
/// brand-check semantics — `<style>.sheet` is a HTMLStyleElement IDL
/// member, so the prototype install lives on `html_style_proto.rs`
/// (slot `#11-tags-T2b-passive`). Link elements have their own sheet getter.
pub(super) fn native_html_style_get_sheet(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let entity =
        super::event_target::require_receiver(ctx, this, "HTMLStyleElement", "sheet", |kind| {
            matches!(kind, elidex_ecs::NodeKind::Element)
        })?
        .ok_or_else(|| {
            VmError::type_error(
                "Failed to execute 'sheet' on 'HTMLStyleElement': Illegal invocation",
            )
        })?;
    let Some(hd) = ctx.host_if_bound() else {
        return Ok(JsValue::Null);
    };
    // ASCII case-insensitive tag match per WHATWG DOM §4.2.6.2.
    // Mirrors `first_child_with_tag`'s `eq_ignore_ascii_case` pattern
    // — accepts raw `create_element_with_owner("STYLE", ..)` callers and any
    // future XML / mixed-case path.
    let is_style = hd.dom().with_tag_name(entity, |t| {
        t.is_some_and(|t| t.eq_ignore_ascii_case("style"))
    });
    if !is_style {
        return Err(VmError::type_error(
            "Failed to execute 'sheet' on 'HTMLStyleElement': Illegal invocation",
        ));
    }
    let id = ctx.vm.alloc_or_cached_stylesheet(entity);
    Ok(JsValue::Object(id))
}

// ---------------------------------------------------------------------------
// Document.styleSheets accessor — installed on Document.prototype.
// ---------------------------------------------------------------------------

/// `Document.prototype.styleSheets` getter. CSSOM §6.2.3 specifies
/// `[SameObject]`. This implementation allocates a fresh list wrapper on each read.
pub(super) fn native_document_get_style_sheets(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let entity =
        super::event_target::require_receiver(ctx, this, "Document", "styleSheets", |kind| {
            matches!(kind, elidex_ecs::NodeKind::Document)
        })?;
    // Mirror sibling Document accessors (`head` / `body` / etc.):
    // post-unbind / non-Document-receiver paths produce `Ok(None)`
    // here and surface a safe default rather than `TypeError`. The
    // brand-check `Err` path (a wrong-kind HostObject) still throws
    // through `require_receiver`'s own error.
    let Some(entity) = entity else {
        return Ok(JsValue::Null);
    };
    let id = ctx.vm.alloc_style_sheet_list(entity);
    Ok(JsValue::Object(id))
}
