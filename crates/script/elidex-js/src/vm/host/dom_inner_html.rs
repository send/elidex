//! `Element` / `ShadowRoot` `innerHTML`, `outerHTML`, `setHTMLUnsafe`,
//! and `getHTML` natives (HTML §8.5, DOM parsing and serialization APIs).
//!
//! The innerHTML getter and setter, setHTMLUnsafe, and getHTML route through
//! shared `*_for` helpers parameterised by a brand-check function
//! pointer; only Element exposes `outerHTML` (per spec ShadowRoot has
//! none — it is a DocumentFragment-rooted tree without a containing
//! element to serialize).  The actual mutation / serialization is
//! implemented engine-indep in [`elidex_script_session`] /
//! [`elidex_dom_api`] — VM bodies here perform brand-checks, argument
//! coercion, and the borrow choreography between `HostData`, the DOM,
//! and the string pool.

#![cfg(feature = "engine")]

use std::collections::HashSet;

use elidex_dom_api::{
    serialize_inner_html_with_options, serialize_outer_html_with_options, SerializeOptions,
};
use elidex_ecs::Entity;
use elidex_script_session::{apply_set_inner_html, apply_set_outer_html, SetInnerHtmlOptions};

use super::super::value::{JsValue, NativeContext, ObjectKind, VmError};
use super::super::webidl_sequence::{webidl_sequence_to_vec, SeqMessages};
use super::super::VmInner;

/// Brand-check predicate for the shared `*_for` helpers. `fn` pointer
/// rather than a generic so the four flavours (Element/ShadowRoot ×
/// inner/setHTMLUnsafe/getHTML) share one monomorphisation.
type BrandCheck = fn(&VmInner, Entity) -> bool;

fn brand_element(vm: &VmInner, entity: Entity) -> bool {
    vm.host_data
        .as_deref()
        .is_some_and(|hd| hd.is_element_entity(entity))
}

pub(super) fn require_element_receiver(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    method: &'static str,
) -> Result<Option<Entity>, VmError> {
    require_brand(ctx, this, method, "Element", brand_element)
}

fn brand_shadow_root(vm: &VmInner, entity: Entity) -> bool {
    vm.host_data
        .as_deref()
        .is_some_and(|hd| hd.is_shadow_root_entity(entity))
}

/// WebIDL branded-receiver gate.
///
/// Returns `Ok(None)` only for the elidex unbound-receiver case — the
/// receiver is a `HostObject` wrapper but the VM has been `unbind`'d,
/// so `entity_from_this` declines to decode entity bits (silent no-op
/// matches retained-wrapper policy elsewhere). Throws TypeError for
/// non-wrapper receivers ("Illegal invocation"), for wrappers whose
/// backing entity has been destroyed in the live DOM ("the node is
/// detached (invalid entity)"), and for wrappers whose brand does not
/// match ("Illegal invocation"). The detached / wrong-brand split
/// mirrors [`event_target::require_receiver`](super::event_target::require_receiver) so debugger messages
/// line up across the receiver-helper surface.
// Argument order matches the WebIDL error-message form `Failed to
// execute '<accessor>' on '<interface>'`: accessor (the member name
// being invoked) comes first, interface (the receiver brand) second —
// so every call site reads naturally as `require_brand(ctx, this,
// "innerHTML", "Element", check)`. The earlier draft had these
// parameters swapped, which produced TypeError messages reading
// "Failed to execute 'Element' on 'innerHTML'" (PR201 Copilot R2).
fn require_brand(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    accessor: &'static str,
    interface: &'static str,
    check: BrandCheck,
) -> Result<Option<Entity>, VmError> {
    if !super::event_target::this_is_node_wrapper(ctx.vm, this) {
        return Err(VmError::type_error(format!(
            "Failed to execute '{accessor}' on '{interface}': Illegal invocation"
        )));
    }
    let Some(entity) = super::event_target::entity_from_this(ctx, this) else {
        return Ok(None);
    };
    // Differentiate destroyed entity from wrong-brand receiver so the
    // surfaced error message matches the actual failure mode.
    let is_live = ctx
        .host_if_bound()
        .is_some_and(|hd| hd.dom().contains(entity));
    if !is_live {
        return Err(VmError::type_error(format!(
            "Failed to execute '{accessor}' on '{interface}': \
             the node is detached (invalid entity)."
        )));
    }
    if !check(ctx.vm, entity) {
        return Err(VmError::type_error(format!(
            "Failed to execute '{accessor}' on '{interface}': Illegal invocation"
        )));
    }
    Ok(Some(entity))
}

// ---------------------------------------------------------------------------
// innerHTML getter (shared between Element and ShadowRoot)
// ---------------------------------------------------------------------------

fn get_inner_html_for(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    interface: &'static str,
    check: BrandCheck,
) -> Result<JsValue, VmError> {
    let Some(entity) = require_brand(ctx, this, "innerHTML", interface, check)? else {
        let empty = ctx.vm.strings.intern("");
        return Ok(JsValue::String(empty));
    };
    let serialize_opts = SerializeOptions {
        scripting: ctx
            .host_if_bound()
            .expect("bound by require_brand")
            .scripting_context(),
        ..SerializeOptions::default()
    };
    let Some((dom, strings)) = ctx.dom_and_strings_if_bound() else {
        let empty = ctx.vm.strings.intern("");
        return Ok(JsValue::String(empty));
    };
    let html = serialize_inner_html_with_options(entity, dom, &serialize_opts);
    let sid = strings.intern_utf16(&html.units().collect::<Vec<_>>());
    Ok(JsValue::String(sid))
}

// ---------------------------------------------------------------------------
// innerHTML / setHTMLUnsafe setter (shared)
// ---------------------------------------------------------------------------

fn set_inner_html_for(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
    interface: &'static str,
    accessor: &'static str,
    allow_declarative_shadow: bool,
    check: BrandCheck,
) -> Result<JsValue, VmError> {
    let Some(entity) = require_brand(ctx, this, accessor, interface, check)? else {
        return Ok(JsValue::Undefined);
    };
    let raw_arg = args.first().copied().unwrap_or(JsValue::Undefined);
    let html_sid = super::super::coerce::to_string(ctx.vm, raw_arg)?;
    let html = elidex_plugin::DomString::from_units(ctx.get_u16(html_sid).to_vec());
    let host_data = ctx
        .vm
        .host_data
        .as_deref_mut()
        .expect("bound by require_brand");
    let opts = SetInnerHtmlOptions {
        allow_declarative_shadow,
        scripting: host_data.scripting_context(),
        whole_document: false,
    };
    let record = host_data
        .with_session_and_dom(|_session, dom| apply_set_inner_html(dom, entity, &html, opts));
    if let Some(rec) = record {
        // Queue for §4.3 microtask delivery (not synchronous-in-setter) —
        // unified with every other producer through `queue_mutation_record`.
        ctx.vm.queue_mutation_record(rec);
    }
    Ok(JsValue::Undefined)
}

// ---------------------------------------------------------------------------
// getHTML (Element and ShadowRoot) — HTML §8.5.4, HTML serialization methods
// ---------------------------------------------------------------------------

/// Parsed `GetHTMLOptions` dictionary. The spec defines two fields:
/// `serializableShadowRoots` (default false) and `shadowRoots`
/// (default empty sequence). Missing / undefined `options` argument
/// produces the defaults.
struct GetHtmlOptions {
    serializable: bool,
    explicit: HashSet<Entity>,
}

impl GetHtmlOptions {
    fn defaults() -> Self {
        Self {
            serializable: false,
            explicit: HashSet::new(),
        }
    }
}

fn parse_get_html_options(
    ctx: &mut NativeContext<'_>,
    raw: JsValue,
    interface: &'static str,
) -> Result<GetHtmlOptions, VmError> {
    if matches!(raw, JsValue::Undefined | JsValue::Null) {
        return Ok(GetHtmlOptions::defaults());
    }
    // WebIDL §3.2.17 dictionary conversion: non-Object / non-null /
    // non-undefined argument throws TypeError. Mirrors the
    // `attachShadow` init-dict precedent at `element_shadow.rs::parse_shadow_init`.
    let JsValue::Object(opts_id) = raw else {
        return Err(VmError::type_error(format!(
            "Failed to execute 'getHTML' on '{interface}': \
             parameter 1 is not of type 'GetHTMLOptions'."
        )));
    };
    // `serializableShadowRoots` — WebIDL boolean (ToBoolean coercion).
    let sid_serializable = ctx.vm.strings.intern("serializableShadowRoots");
    let key_serializable = super::super::value::PropertyKey::String(sid_serializable);
    let raw_serializable = ctx.vm.get_property_value(opts_id, key_serializable)?;
    let serializable = if matches!(raw_serializable, JsValue::Undefined) {
        false
    } else {
        super::super::coerce::to_boolean(ctx.vm, raw_serializable)
    };
    // `shadowRoots` — WebIDL `sequence<ShadowRoot>`. Per WebIDL
    // dictionary-member semantics, ONLY `undefined` triggers the
    // member default (empty sequence); `null` is passed to the
    // sequence converter which rejects it (sequences are not
    // nullable). The TypeError is generated downstream by
    // [`parse_shadow_root_sequence`]'s non-Object guard.
    let sid_shadow_roots = ctx.vm.strings.intern("shadowRoots");
    let key_shadow_roots = super::super::value::PropertyKey::String(sid_shadow_roots);
    let raw_shadow_roots = ctx.vm.get_property_value(opts_id, key_shadow_roots)?;
    let explicit = if matches!(raw_shadow_roots, JsValue::Undefined) {
        HashSet::new()
    } else {
        parse_shadow_root_sequence(ctx, raw_shadow_roots, interface)?
    };
    Ok(GetHtmlOptions {
        serializable,
        explicit,
    })
}

/// Hard cap for an array-like `shadowRoots` sequence passed to
/// `getHTML`. The realistic ceiling is "all shadow hosts the caller
/// knows about in the current document" — orders of magnitude below
/// even 4096. Cap chosen to bound the indexed-fetch CPU + string
/// interning cost of a hostile `{length: ...}` without blocking
/// legitimate callers.
const SHADOW_ROOTS_SEQ_CAP: usize = 4096;

/// Brand-check a single sequence element. Returns the validated
/// `Entity` or a `TypeError` whose message names the supplied index.
fn validate_shadow_root_seq_element(
    ctx: &mut NativeContext<'_>,
    index: usize,
    elem: JsValue,
    interface: &'static str,
) -> Result<Entity, VmError> {
    let not_a_shadow_root = || -> VmError {
        VmError::type_error(format!(
            "Failed to execute 'getHTML' on '{interface}': \
             'shadowRoots[{index}]' is not a ShadowRoot."
        ))
    };
    let detached = || -> VmError {
        VmError::type_error(format!(
            "Failed to execute 'getHTML' on '{interface}': \
             'shadowRoots[{index}]' is detached (invalid entity)."
        ))
    };
    let JsValue::Object(obj_id) = elem else {
        return Err(not_a_shadow_root());
    };
    let ObjectKind::HostObject { entity_bits } = ctx.vm.get_object(obj_id).kind else {
        return Err(not_a_shadow_root());
    };
    let entity = Entity::from_bits(entity_bits).ok_or_else(detached)?;
    // Separate "wrapper points at a destroyed entity" from "wrong
    // brand" so the error message matches the actual failure mode
    // — same split `require_brand` performs and `event_target::
    // require_receiver` performs for receivers.
    if !ctx
        .host_if_bound()
        .is_some_and(|hd| hd.dom().contains(entity))
    {
        return Err(detached());
    }
    if !super::event_target::is_shadow_root_entity(ctx.vm, entity) {
        return Err(not_a_shadow_root());
    }
    Ok(entity)
}

fn parse_shadow_root_sequence(
    ctx: &mut NativeContext<'_>,
    raw: JsValue,
    interface: &'static str,
) -> Result<HashSet<Entity>, VmError> {
    let prefix = format!("Failed to execute 'getHTML' on '{interface}'");
    let not_iterable = format!("{prefix}: 'shadowRoots' is not iterable.");
    let iter_not_object = format!("{prefix}: '@@iterator' must return an object.");
    let cap_exceeded =
        format!("{prefix}: 'shadowRoots' exceeds the maximum of {SHADOW_ROOTS_SEQ_CAP} entries.");
    let msgs = SeqMessages {
        not_iterable: &not_iterable,
        iter_not_object: &iter_not_object,
        cap_exceeded: &cap_exceeded,
    };
    let entries =
        webidl_sequence_to_vec(ctx, raw, SHADOW_ROOTS_SEQ_CAP, &msgs, |ctx, idx, elem| {
            validate_shadow_root_seq_element(ctx, idx, elem, interface)
        })?;
    Ok(entries.into_iter().collect())
}

fn get_html_for(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
    interface: &'static str,
    check: BrandCheck,
) -> Result<JsValue, VmError> {
    let Some(entity) = require_brand(ctx, this, "getHTML", interface, check)? else {
        let empty = ctx.vm.strings.intern("");
        return Ok(JsValue::String(empty));
    };
    let raw_opts = args.first().copied().unwrap_or(JsValue::Undefined);
    let opts = parse_get_html_options(ctx, raw_opts, interface)?;
    let serialize_opts = SerializeOptions {
        serializable_shadow_roots: opts.serializable,
        explicit_shadow_roots: opts.explicit,
        scripting: ctx
            .host_if_bound()
            .expect("bound by require_brand")
            .scripting_context(),
    };
    let Some((dom, strings)) = ctx.dom_and_strings_if_bound() else {
        let empty = ctx.vm.strings.intern("");
        return Ok(JsValue::String(empty));
    };
    let html = serialize_inner_html_with_options(entity, dom, &serialize_opts);
    let sid = strings.intern_utf16(&html.units().collect::<Vec<_>>());
    Ok(JsValue::String(sid))
}

// ---------------------------------------------------------------------------
// Element-only natives — outerHTML getter / setter
// ---------------------------------------------------------------------------

pub(super) fn native_element_get_outer_html(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let Some(entity) = require_brand(ctx, this, "outerHTML", "Element", brand_element)? else {
        let empty = ctx.vm.strings.intern("");
        return Ok(JsValue::String(empty));
    };
    let serialize_opts = SerializeOptions {
        scripting: ctx
            .host_if_bound()
            .expect("bound by require_brand")
            .scripting_context(),
        ..SerializeOptions::default()
    };
    let Some((dom, strings)) = ctx.dom_and_strings_if_bound() else {
        let empty = ctx.vm.strings.intern("");
        return Ok(JsValue::String(empty));
    };
    let html = serialize_outer_html_with_options(entity, dom, &serialize_opts);
    let sid = strings.intern_utf16(&html.units().collect::<Vec<_>>());
    Ok(JsValue::String(sid))
}

pub(super) fn native_element_set_outer_html(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let Some(entity) = require_brand(ctx, this, "outerHTML", "Element", brand_element)? else {
        return Ok(JsValue::Undefined);
    };
    let raw_arg = args.first().copied().unwrap_or(JsValue::Undefined);
    let html_sid = super::super::coerce::to_string(ctx.vm, raw_arg)?;
    let html = elidex_plugin::DomString::from_units(ctx.get_u16(html_sid).to_vec());
    let host_data = ctx
        .vm
        .host_data
        .as_deref_mut()
        .expect("bound by require_brand");
    let scripting = host_data.scripting_context();
    let result = host_data
        .with_session_and_dom(|_session, dom| apply_set_outer_html(dom, entity, &html, scripting));
    match result {
        Ok(rec) => {
            ctx.vm.queue_mutation_record(rec);
            Ok(JsValue::Undefined)
        }
        // Only variant today; the enum is `#[non_exhaustive]` so this
        // matches future spec-derived rejections (e.g. fragment parse
        // errors) into the same DOMException slot until they earn
        // their own message.
        Err(_) => Err(VmError::dom_exception(
            ctx.vm.well_known.dom_exc_no_modification_allowed_error,
            "Failed to set 'outerHTML' on 'Element': \
             This element has no parent, or its parent is the Document."
                .to_string(),
        )),
    }
}

// ---------------------------------------------------------------------------
// Element natives — thin wrappers over the shared helpers
// ---------------------------------------------------------------------------

pub(super) fn native_element_get_inner_html(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    get_inner_html_for(ctx, this, "Element", brand_element)
}

pub(super) fn native_element_set_inner_html(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    set_inner_html_for(
        ctx,
        this,
        args,
        "Element",
        "innerHTML",
        false,
        brand_element,
    )
}

pub(super) fn native_element_set_html_unsafe(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    set_inner_html_for(
        ctx,
        this,
        args,
        "Element",
        "setHTMLUnsafe",
        true,
        brand_element,
    )
}

pub(super) fn native_element_get_html(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    get_html_for(ctx, this, args, "Element", brand_element)
}

// ---------------------------------------------------------------------------
// ShadowRoot natives — thin wrappers over the shared helpers
// ---------------------------------------------------------------------------

pub(super) fn native_shadow_root_get_inner_html(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    get_inner_html_for(ctx, this, "ShadowRoot", brand_shadow_root)
}

pub(super) fn native_shadow_root_set_inner_html(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    set_inner_html_for(
        ctx,
        this,
        args,
        "ShadowRoot",
        "innerHTML",
        false,
        brand_shadow_root,
    )
}

pub(super) fn native_shadow_root_set_html_unsafe(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    set_inner_html_for(
        ctx,
        this,
        args,
        "ShadowRoot",
        "setHTMLUnsafe",
        true,
        brand_shadow_root,
    )
}

pub(super) fn native_shadow_root_get_html(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    get_html_for(ctx, this, args, "ShadowRoot", brand_shadow_root)
}
