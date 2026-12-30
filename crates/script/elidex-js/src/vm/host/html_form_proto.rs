//! `HTMLFormElement.prototype` intrinsic — per-tag prototype layer
//! for `<form>` wrappers (HTML §4.10.3).
//!
//! ## Layering
//!
//! Per CLAUDE.md "Layering mandate", form submission and reset
//! algorithms live in [`elidex_form::submit`](elidex_form) (`reset_form` /
//! `read_form_attrs` / `find_form_ancestor`).  This module reflects
//! content attributes, dispatches the cancelable `reset` event, and
//! delegates the reset side-effect to elidex-form.
//!
//! ## Members installed
//!
//! Reflected USVString: `action`.
//! Reflected DOMString attributes: `method`, `enctype`,
//! `encoding` (alias of `enctype`), `target`, `name`, `acceptCharset`,
//! `autocomplete`, `rel`.
//!
//! Reflected boolean: `noValidate`.
//!
//! Read-only:
//! - HTML §4.10.3 defines `elements` as a `[SameObject]`
//!   `HTMLFormControlsCollection` and `length` as its count. The VM uses
//!   an `HTMLCollection` over a descendant tag filter. See
//!   `native_form_get_elements` for the membership differences.
//!
//! Methods:
//! - `submit()` — currently a no-op. HTML §4.10.22.3 skips validation and the
//!   `submit` event for this method, then constructs the entry list if submission
//!   proceeds. See `native_form_submit` for the current gap.
//! - `requestSubmit(submitter?)` checks an explicit submit button and its
//!   form owner (HTML §4.10.3). The VM omits the navigation checks in
//!   §4.10.22.3 (`#11-form-navigation`), so even disconnected forms can
//!   reach validation and event dispatch. See `native_form_request_submit`
//!   for the separate gap in passing the submitter to entry-list construction.
//! - `reset()` fires a bubbling, cancelable `reset` event and delegates to
//!   [`elidex_form::reset_form`] only if the event was not canceled
//!   (HTML §4.10.23). See `native_form_reset` for the missing method lock.
//! - HTML §4.10.3 calls for static validation in `checkValidity()` and
//!   interactive validation in `reportValidity()`. Both currently use
//!   [`run_form_check_validity`], which returns only the boolean outcome.

#![cfg(feature = "engine")]

use super::super::shape;
use super::super::value::{JsValue, NativeContext, Object, ObjectKind, PropertyStorage, VmError};
use super::super::{NativeFn, VmInner};
use elidex_dom_api::element::enumerated_reflect::{
    FORM_ENCTYPE_DEFAULT, FORM_ENCTYPE_VALUES, FORM_METHOD_DEFAULT, FORM_METHOD_VALUES,
};

use elidex_ecs::{Entity, NodeKind};
use elidex_form::FormControlState;

impl VmInner {
    pub(in crate::vm) fn register_html_form_prototype(&mut self) {
        let parent = self
            .html_element_prototype
            .expect("register_html_form_prototype called before register_html_element_prototype");
        let proto_id = self.alloc_object(Object {
            kind: ObjectKind::Ordinary,
            storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
            prototype: Some(parent),
            extensible: true,
        });
        self.html_form_prototype = Some(proto_id);

        let attrs = shape::PropertyAttrs::WEBIDL_RO_ACCESSOR;

        // String reflect pairs: (idl_sid, html_attr_name).
        let pairs: [(super::super::StringId, &'static str); 8] = [
            (self.well_known.action, "action"),
            (self.well_known.method_attr, "method"),
            (self.well_known.enctype, "enctype"),
            (self.well_known.target, "target"),
            (self.well_known.name, "name"),
            (self.well_known.accept_charset, "accept-charset"),
            (self.well_known.autocomplete, "autocomplete"),
            (self.well_known.rel, "rel"),
        ];
        for (name_sid, attr_name) in pairs {
            let getter = string_reflect_getter_for(attr_name);
            let setter = string_reflect_setter_for(attr_name);
            self.install_accessor_pair(proto_id, name_sid, getter, Some(setter), attrs);
        }
        // `encoding` is a legacy alias for `enctype` (HTML §4.10.3).
        self.install_accessor_pair(
            proto_id,
            self.well_known.encoding,
            form_get_enctype,
            Some(form_set_enctype),
            attrs,
        );

        // noValidate boolean reflect.
        self.install_accessor_pair(
            proto_id,
            self.well_known.no_validate,
            native_form_get_no_validate,
            Some(native_form_set_no_validate),
            attrs,
        );

        // length / elements — live, backed by FormControls collection.
        self.install_accessor_pair(
            proto_id,
            self.well_known.length,
            native_form_get_length,
            None,
            attrs,
        );
        self.install_accessor_pair(
            proto_id,
            self.well_known.elements_attr,
            native_form_get_elements,
            None,
            attrs,
        );

        // Methods.
        let method_attrs = shape::PropertyAttrs::METHOD;
        self.install_native_method(
            proto_id,
            self.well_known.submit_method,
            native_form_submit,
            method_attrs,
        );
        self.install_native_method(
            proto_id,
            self.well_known.request_submit,
            native_form_request_submit,
            method_attrs,
        );
        self.install_native_method(
            proto_id,
            self.well_known.reset_method,
            native_form_reset,
            method_attrs,
        );
        self.install_native_method(
            proto_id,
            self.well_known.check_validity,
            native_form_check_validity,
            method_attrs,
        );
        self.install_native_method(
            proto_id,
            self.well_known.report_validity,
            native_form_report_validity,
            method_attrs,
        );
    }
}

// ---------------------------------------------------------------------------
// Brand check
// ---------------------------------------------------------------------------

fn require_form_receiver(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    method: &str,
) -> Result<Option<Entity>, VmError> {
    let Some(entity) =
        super::event_target::require_receiver(ctx, this, "HTMLFormElement", method, |k| {
            k == NodeKind::Element
        })?
    else {
        return Ok(None);
    };
    if !ctx.host().tag_matches_ascii_case(entity, "form") {
        return Err(VmError::type_error(format!(
            "Failed to execute '{method}' on 'HTMLFormElement': Illegal invocation"
        )));
    }
    Ok(Some(entity))
}

// ---------------------------------------------------------------------------
// String reflect helpers
// ---------------------------------------------------------------------------

fn string_reflect_getter_for(attr_name: &'static str) -> NativeFn {
    match attr_name {
        "action" => form_get_action,
        "method" => form_get_method,
        "enctype" => form_get_enctype,
        "target" => form_get_target,
        "name" => form_get_name,
        "accept-charset" => form_get_accept_charset,
        "autocomplete" => form_get_autocomplete,
        "rel" => form_get_rel,
        _ => unreachable!("string_reflect_getter_for called with unsupported attr {attr_name}"),
    }
}

fn string_reflect_setter_for(attr_name: &'static str) -> NativeFn {
    match attr_name {
        "action" => form_set_action,
        "method" => form_set_method,
        "enctype" => form_set_enctype,
        "target" => form_set_target,
        "name" => form_set_name,
        "accept-charset" => form_set_accept_charset,
        "autocomplete" => form_set_autocomplete,
        "rel" => form_set_rel,
        _ => unreachable!("string_reflect_setter_for called with unsupported attr {attr_name}"),
    }
}

macro_rules! form_string_attr {
    ($get:ident, $set:ident, $attr:expr, $label:expr) => {
        fn $get(
            ctx: &mut NativeContext<'_>,
            this: JsValue,
            _args: &[JsValue],
        ) -> Result<JsValue, VmError> {
            let empty = ctx.vm.well_known.empty;
            let Some(entity) = require_form_receiver(ctx, this, $label)? else {
                return Ok(JsValue::String(empty));
            };
            let sid = match ctx.dom_and_strings_if_bound() {
                Some((dom, strings)) => dom.with_attribute(entity, $attr, |v| {
                    v.map_or(empty, |s| strings.intern_dom(s))
                }),
                None => empty,
            };
            Ok(JsValue::String(sid))
        }

        fn $set(
            ctx: &mut NativeContext<'_>,
            this: JsValue,
            args: &[JsValue],
        ) -> Result<JsValue, VmError> {
            let Some(entity) = require_form_receiver(ctx, this, $label)? else {
                return Ok(JsValue::Undefined);
            };
            let val = args.first().copied().unwrap_or(JsValue::Undefined);
            let sid = super::super::coerce::to_string(ctx.vm, val)?;
            let s = ctx.vm.strings.dom_string(sid);
            super::element_attrs::attr_set(ctx, entity, $attr, s);
            Ok(JsValue::Undefined)
        }
    };
}

super::element_attrs::usv_string_attr!(
    require_form_receiver,
    form_get_action,
    form_set_action,
    "action",
    "action"
);
form_string_attr!(form_get_target, form_set_target, "target", "target");
form_string_attr!(form_get_name, form_set_name, "name", "name");
form_string_attr!(
    form_get_accept_charset,
    form_set_accept_charset,
    "accept-charset",
    "acceptCharset"
);
form_string_attr!(form_get_rel, form_set_rel, "rel", "rel");

// `form.method` — HTML §4.10.19.6: enumerated keyword attribute,
// values `get` / `post` / `dialog`, missing-value default = "get",
// invalid-value default = "get".  Setter stores the raw value
// (which `value` returns the next time the IDL getter normalises).
fn form_get_method(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let Some(entity) = require_form_receiver(ctx, this, "method")? else {
        return Ok(JsValue::String(ctx.vm.strings.intern(FORM_METHOD_DEFAULT)));
    };
    let sid = super::element_attrs::enumerated_attr_reflect(
        ctx,
        entity,
        "method",
        FORM_METHOD_VALUES,
        FORM_METHOD_DEFAULT,
    );
    Ok(JsValue::String(sid))
}

fn form_set_method(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let Some(entity) = require_form_receiver(ctx, this, "method")? else {
        return Ok(JsValue::Undefined);
    };
    let val = args.first().copied().unwrap_or(JsValue::Undefined);
    let sid = super::super::coerce::to_string(ctx.vm, val)?;
    let s = ctx.vm.strings.dom_string(sid);
    super::element_attrs::attr_set(ctx, entity, "method", s);
    Ok(JsValue::Undefined)
}

// `form.enctype` — HTML §4.10.19.6: enumerated keyword attribute,
// values `application/x-www-form-urlencoded` / `multipart/form-data`
// / `text/plain`, missing- and invalid-value default both
// `application/x-www-form-urlencoded`.
fn form_get_enctype(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let Some(entity) = require_form_receiver(ctx, this, "enctype")? else {
        return Ok(JsValue::String(ctx.vm.strings.intern(FORM_ENCTYPE_DEFAULT)));
    };
    let sid = super::element_attrs::enumerated_attr_reflect(
        ctx,
        entity,
        "enctype",
        FORM_ENCTYPE_VALUES,
        FORM_ENCTYPE_DEFAULT,
    );
    Ok(JsValue::String(sid))
}

fn form_set_enctype(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let Some(entity) = require_form_receiver(ctx, this, "enctype")? else {
        return Ok(JsValue::Undefined);
    };
    let val = args.first().copied().unwrap_or(JsValue::Undefined);
    let sid = super::super::coerce::to_string(ctx.vm, val)?;
    let s = ctx.vm.strings.dom_string(sid);
    super::element_attrs::attr_set(ctx, entity, "enctype", s);
    Ok(JsValue::Undefined)
}

// `form.autocomplete` — HTML §4.10.18.7: enumerated boolean,
// values `on` / `off`, missing- and invalid-value default both
// `on`.  (Distinct from `<input>.autocomplete` whose value space
// is the autofill-detail-token grammar.)
fn form_get_autocomplete(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let Some(entity) = require_form_receiver(ctx, this, "autocomplete")? else {
        return Ok(JsValue::String(ctx.vm.strings.intern("on")));
    };
    let sid = super::element_attrs::enumerated_attr_reflect(
        ctx,
        entity,
        "autocomplete",
        &["on", "off"],
        "on",
    );
    Ok(JsValue::String(sid))
}

fn form_set_autocomplete(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let Some(entity) = require_form_receiver(ctx, this, "autocomplete")? else {
        return Ok(JsValue::Undefined);
    };
    let val = args.first().copied().unwrap_or(JsValue::Undefined);
    let sid = super::super::coerce::to_string(ctx.vm, val)?;
    let s = ctx.vm.strings.dom_string(sid);
    super::element_attrs::attr_set(ctx, entity, "autocomplete", s);
    Ok(JsValue::Undefined)
}

// ---------------------------------------------------------------------------
// noValidate boolean reflect
// ---------------------------------------------------------------------------

fn native_form_get_no_validate(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let Some(entity) = require_form_receiver(ctx, this, "noValidate")? else {
        return Ok(JsValue::Boolean(false));
    };
    Ok(JsValue::Boolean(
        ctx.host().dom().has_attribute(entity, "novalidate"),
    ))
}

fn native_form_set_no_validate(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let Some(entity) = require_form_receiver(ctx, this, "noValidate")? else {
        return Ok(JsValue::Undefined);
    };
    let val = args.first().copied().unwrap_or(JsValue::Undefined);
    let flag = super::super::coerce::to_boolean(ctx.vm, val);
    if flag {
        super::element_attrs::attr_set(ctx, entity, "novalidate", "");
    } else {
        super::element_attrs::attr_remove(ctx, entity, "novalidate");
    }
    Ok(JsValue::Undefined)
}

// ---------------------------------------------------------------------------
// length / elements (live FormControls collection)
// ---------------------------------------------------------------------------

fn native_form_get_length(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let Some(entity) = require_form_receiver(ctx, this, "length")? else {
        return Ok(JsValue::Number(0.0));
    };
    // HTML §4.10.3 counts the nodes in form.elements. This temporary
    // collection repeats the getter's filter and its membership gaps.
    let mut coll = elidex_dom_api::LiveCollection::new(
        entity,
        elidex_dom_api::CollectionFilter::FormControls,
        elidex_dom_api::CollectionKind::HtmlCollection,
    );
    let len = coll.length(ctx.host().dom());
    Ok(JsValue::Number(
        u32::try_from(len).unwrap_or(u32::MAX).into(),
    ))
}

/// HTML §4.10.3 selects listed elements owned by this form from its tree
/// root, excluding inputs in the Image Button state. Starting at the form
/// misses external controls (`#11-form-elements-cross-tree`). The shared
/// filter checks neither owner (`#11-form-owner-ecs-component`) nor input
/// type (`#11-form-elements-image-exclusion`).
fn native_form_get_elements(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let entity = require_form_receiver(ctx, this, "elements")?;
    // HTML §4.10.3 requires the same object on repeated reads. The
    // wrapper currently lacks the HTMLFormControlsCollection namedItem
    // override (HTML §2.6.4.2, #11-tags-radionodelist).
    let id = super::dom_collection::cached_form_collection(
        ctx.vm,
        entity,
        elidex_dom_api::CollectionFilter::FormControls,
        super::dom_collection::FormCollectionCache::FormControls,
    );
    Ok(JsValue::Object(id))
}

// ---------------------------------------------------------------------------
// submit / requestSubmit / reset
// ---------------------------------------------------------------------------

/// HTML §4.10.3 sets the submitted-from-submit() flag. HTML §4.10.22.3
/// therefore skips interactive validation and the `submit` event. If submission
/// reaches entry-list construction, HTML §4.10.22.4 still fires `formdata`.
/// This binding currently returns after the receiver check, omitting entry-list
/// construction and its event. Navigation is tracked by `#11-form-navigation`.
fn native_form_submit(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let _ = require_form_receiver(ctx, this, "submit")?;
    Ok(JsValue::Undefined)
}

/// `form.requestSubmit(submitter?)` — HTML §4.10.3 (submitter checks), §4.10.22.3
/// (submission) and §4.10.22.4 (entry-list construction).
///
/// VM sequence. After the argument checks, HTML §4.10.3 step 3 starts
/// submission. A disconnected form cannot navigate (§4.6.5), so §4.10.22.3
/// step 1 should return before validation or events. The VM skips this
/// check and the rechecks after dispatch (steps 5.9 and 9, `#11-form-navigation`).
///
/// 1. Brand check (require form receiver).
/// 2. If `submitter` argument is provided (non-null, non-undefined):
///    - HTML §4.10.3 step 1.1: must be a submit button (`is_submit_button`) →
///      otherwise throw `TypeError`.
///    - HTML §4.10.3 step 1.2: must be owned by this form (`is_form_owner`) →
///      otherwise throw `NotFoundError` `DOMException`.
/// 3. Unless the no-validate state applies, check the form. A negative
///    result aborts before `submit` and `formdata` (HTML §4.10.22.3
///    step 5.4). Interactive reporting is missing (`#11-validation-ui`).
/// 4. Dispatch cancelable `submit` event with `submitter` slot.
///    If a listener calls `preventDefault()` the submission is
///    cancelled and `requestSubmit` returns `undefined` without
///    firing the `formdata` event.
/// 5. Construct `FormData` from this form's controls via the same
///    code path as `new FormData(form)` ([`build_form_data_from_form`](super::form_data::build_form_data_from_form)).
///    Spec defect: HTML §4.10.22.3 step 7 passes the submitter to entry-list
///    construction. This call passes only the form, so an eligible named
///    submit button's entry is missing from the event payload.
///    `#11-form-requestsubmit-submitter-entry`
/// 6. Dispatch non-cancelable `formdata` event with the FormData.
///
/// The VM stops after event dispatch. Navigation remains deferred
/// (`#11-form-navigation`).
fn native_form_request_submit(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let Some(form_entity) = require_form_receiver(ctx, this, "requestSubmit")? else {
        return Ok(JsValue::Undefined);
    };

    // Step 2: validate optional submitter argument.
    let submitter_arg = args.first().copied().unwrap_or(JsValue::Undefined);
    let submitter_entity = match submitter_arg {
        JsValue::Undefined | JsValue::Null => None,
        _ => {
            let entity =
                super::event_target::entity_from_this(ctx, submitter_arg).ok_or_else(|| {
                    VmError::type_error(
                        "Failed to execute 'requestSubmit' on 'HTMLFormElement': \
                         parameter 1 is not of type 'HTMLElement'.",
                    )
                })?;
            if !elidex_form::is_submit_button(ctx.host().dom(), entity) {
                return Err(VmError::type_error(
                    "Failed to execute 'requestSubmit' on 'HTMLFormElement': \
                     The specified element is not a submit button.",
                ));
            }
            if !elidex_form::is_form_owner(ctx.host().dom(), entity, form_entity) {
                return Err(VmError::dom_exception(
                    ctx.vm.well_known.dom_exc_not_found_error,
                    "Failed to execute 'requestSubmit' on 'HTMLFormElement': \
                     The specified element is not owned by this form element.",
                ));
            }
            Some(entity)
        }
    };

    // HTML §4.10.22.3 step 5.4: even if listeners cancel every invalid
    // event, a negative result still aborts submission (§4.10.21.2).
    // See run_form_check_validity for the control set and dispatch order.
    // The per-form submission guard is tracked by
    // `#11-form-requestsubmit-reentrancy-guard`.
    let skip_validation = {
        let dom = ctx.host().dom();
        dom.has_attribute(form_entity, "novalidate")
            || submitter_entity.is_some_and(|e| dom.has_attribute(e, "formnovalidate"))
    };
    if !skip_validation {
        let all_valid = run_form_check_validity(ctx, form_entity)?;
        if !all_valid {
            return Ok(JsValue::Undefined);
        }
    }

    // VM step 4. HTML §4.10.22.3 steps 5.5–5.6 expose null on the
    // event when the form itself is the submitter, otherwise the button.
    let submitter_value = submitter_entity.map_or(JsValue::Null, |e| {
        JsValue::Object(ctx.vm.create_element_wrapper(e))
    });
    let cancelled =
        super::event_target_dispatch::dispatch_submit_event(ctx, form_entity, submitter_value)?;
    if cancelled {
        return Ok(JsValue::Undefined);
    }

    // VM steps 5–6. HTML §4.10.22.3 step 5.9 would return here if a
    // submit listener disconnected the form. The VM goes straight to
    // entry-list construction at step 7 (#11-form-navigation).
    let form_data_id = super::form_data::build_form_data_from_form(ctx, form_entity);
    let _ = super::event_target_dispatch::dispatch_formdata_event(ctx, form_entity, form_data_id)?;

    Ok(JsValue::Undefined)
}

/// HTML §4.10.3 reset() steps 1–4 lock this form for the duration of
/// reset. A nested call on the same form must return before dispatch.
/// This method omits the lock (`#11-form-reset-reentrancy-lock`).
///
/// HTML §4.10.23 fires reset first. Cancellation skips the per-element
/// reset algorithms. [`elidex_form::reset_form`] describes which controls
/// the current walk reaches after an uncanceled event.
fn native_form_reset(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let Some(entity) = require_form_receiver(ctx, this, "reset")? else {
        return Ok(JsValue::Undefined);
    };
    let type_sid = ctx.vm.well_known.reset_event;
    let cancelled = super::event_target_dispatch::dispatch_simple_event(
        ctx, entity, type_sid, /*bubbles=*/ true, /*cancelable=*/ true,
    )?;
    if cancelled {
        return Ok(JsValue::Undefined);
    }
    let records = elidex_form::reset_form(ctx.host().dom(), entity);
    ctx.vm.commit_notify_records(records);
    Ok(JsValue::Undefined)
}

// ---------------------------------------------------------------------------
// checkValidity / reportValidity (HTML §4.10.3)
// ---------------------------------------------------------------------------

/// HTML §4.10.21.2 static validation step 1 selects submittable elements
/// by form owner. This descendant walk leaves out a control that another form
/// owns, but it can miss externally associated controls
/// (`#11-form-owner-ecs-component`). The snapshot fixes membership
/// only. Step 3 must collect all failures before step 6 fires `invalid` in
/// tree order. Here a listener can change a later control before its check
/// (`#11-form-validation-snapshot-before-invalid-events`).
fn run_form_check_validity(ctx: &mut NativeContext<'_>, entity: Entity) -> Result<bool, VmError> {
    let mut coll = elidex_dom_api::LiveCollection::new(
        entity,
        elidex_dom_api::CollectionFilter::FormControls,
        elidex_dom_api::CollectionKind::HtmlCollection,
    );
    let snap: Vec<Entity> = coll.snapshot(ctx.host().dom()).to_vec();

    let mut all_valid = true;
    for control in snap {
        let dom = ctx.host().dom();
        if elidex_form::resolve_form_owner(dom, control) != Some(entity) {
            continue;
        }
        let Some(state) = dom.world().get::<&FormControlState>(control).ok() else {
            continue;
        };
        // HTML §4.10.21.2 static validation step 3.1 — skip
        // non-candidates, centralised in
        // `elidex_form::is_constraint_validation_candidate`.
        if !elidex_form::is_constraint_validation_candidate(&state, control, dom) {
            continue;
        }
        let valid = elidex_form::validate_control(&state, control, dom).is_valid();
        drop(state);
        if !valid {
            all_valid = false;
            let invalid_sid = ctx.vm.well_known.invalid_event;
            // HTML §4.10.21.2 steps 6–7: canceling invalid keeps this
            // control off the unhandled list. The result stays negative.
            // This loop discards the dispatch result. Form entry-list
            // fe3 tracks collecting unhandled controls for reportValidity()
            // and requestSubmit().
            let _ = super::event_target_dispatch::dispatch_simple_event(
                ctx,
                control,
                invalid_sid,
                /*bubbles=*/ false,
                /*cancelable=*/ true,
            )?;
        }
    }
    Ok(all_valid)
}

fn native_form_check_validity(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    let Some(entity) = require_form_receiver(ctx, this, "checkValidity")? else {
        return Ok(JsValue::Boolean(true));
    };
    let valid = run_form_check_validity(ctx, entity)?;
    Ok(JsValue::Boolean(valid))
}

fn native_form_report_validity(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    // HTML §4.10.21.2 interactive step 3 requires reporting at least
    // one unhandled control's problems when that list is nonempty.
    // This path only returns the validation result (#11-validation-ui).
    let Some(entity) = require_form_receiver(ctx, this, "reportValidity")? else {
        return Ok(JsValue::Boolean(true));
    };
    let valid = run_form_check_validity(ctx, entity)?;
    Ok(JsValue::Boolean(valid))
}
