//! [`FormControlReconciler`] — derived-state reconciler for
//! [`FormControlState`].
//!
//! Subscribes to [`MutationEvent::AttributeChange`] (per-attr partial
//! reconciliation of FCS fields), [`MutationEvent::Insert`]
//! (FCS-absence-guarded attach for newly-inserted form-control
//! elements) and [`MutationEvent::SubtreeCreated`] (for a clone, the HTML
//! §4.10.5 / §4.10.11 cloning steps, run at dispatch inside the cloner) via the D-31 `ConsumerDispatcher` typed composer (plain
//! `pub fn handle`, per sibling-consumer convention).
//!
//! ECS-native first: `FormControlState` is a derived component
//! (source-of-truth = `Attributes` content attribute). Per ECS first
//! principles, derived-state reconciliation belongs to a system
//! subscribed to mutations of the source state, NOT a side effect of
//! every IDL setter. Single reconciler path covers IDL setter /
//! `setAttribute` / parser / `innerHTML` / future Custom Element
//! attribute callback uniformly via the [`EcsDom::set_attribute`] /
//! [`EcsDom::remove_attribute`] chokepoint.
//!
//! Per-attr arms cite their respective HTML sections (§4.10.5.3.x for
//! input-common attrs, §4.10.19.x for naming/disabled/autofill).

use elidex_ecs::{
    CreationCause, EcsDom, ElementNameQuery, Entity, MutationEvent, TemplateContentsWalk,
};

use elidex_form_core::{
    checked_attribute_changed, selectedness_attribute_changed, settle_created_selects,
    uncheck_other_members, update_nearest_selects, AwaitsPlacement,
};

use crate::init::{create_states_in_template_contents, place_control};
use crate::value_mode::apply_type_change_value_migration;
use crate::{create_form_control_state, parse_positive_with_fallback, sanitize_for_type_change};
use crate::{FormControlKind, FormControlState};

/// [`MutationEvent`] consumer maintaining [`FormControlState`] derived
/// fields against attribute mutations.
///
/// Plain unit struct (no state) — all state lives in the
/// [`FormControlState`] ECS component on form-control entities.
/// Composed as a typed field of `elidex_js::vm::consumer_dispatcher::ConsumerDispatcher`.
pub struct FormControlReconciler;

impl FormControlReconciler {
    /// Single-method dispatch entry invoked by
    /// `elidex_js::vm::consumer_dispatcher::ConsumerDispatcher`.
    pub fn handle(&mut self, event: &MutationEvent<'_>, dom: &mut EcsDom) {
        match *event {
            MutationEvent::Insert { node, parent, .. } => {
                handle_insert(node, dom);
                update_nearest_selects(dom, node, parent);
                sync_child_text(dom, parent);
            }
            MutationEvent::Remove { node, parent, .. } => {
                update_nearest_selects(dom, node, parent);
                sync_child_text(dom, parent);
            }
            MutationEvent::TextChange { node, .. } | MutationEvent::ReplaceData { node, .. } => {
                if let Some(parent) = dom.get_parent(node) {
                    sync_child_text(dom, parent);
                }
            }
            MutationEvent::AttributeChange {
                node,
                name,
                old_value,
                new_value,
            } => {
                if let Some(name) = name.as_scalar() {
                    let (was, is) = (old_value.is_some(), new_value.is_some());
                    selectedness_attribute_changed(dom, node, name, was, is);
                    handle_attribute_change(node, name, new_value, dom);
                }
            }
            MutationEvent::SubtreeCreated { root, cause } => match cause {
                CreationCause::Clone(scope) => {
                    crate::clone::apply_clone_form_state(dom, root, scope);
                    settle_created_selects(dom, root);
                }
                CreationCause::FragmentParse => {
                    let templates = settle_created_selects(dom, root);
                    // A parser-created resettable element (HTML §4.10.2) that is not a
                    // form-associated custom element is reset (HTML §4.10.23) at its
                    // creation (HTML §13.2.6.1 *create an element for a token* step
                    // 28), which elidex does by attaching `FormControlState`. When
                    // a fragment parsed after the bind is placed in the tree, the
                    // `Insert` arm attaches it. Its walk does not enter template
                    // contents (HTML §4.12.3), whose controls get their state here.
                    // `DOMParser`'s build sends no `Insert`: `parse_into_inert_document`
                    // attaches it in a walk of its own, template contents included. The
                    // form *cloning steps* (HTML §4.10.5, §4.10.11; DOM §4.4 *clone a
                    // node* step 3) are the `Clone` arm's.
                    create_states_in_template_contents(dom, &templates);
                    //
                    // The window in which no consumer acts on this cause, and what
                    // ends it: T3-pre memo DoD item 7.
                }
            },
            _ => {}
        }
    }
}

fn sync_child_text(dom: &mut EcsDom, parent: Entity) {
    crate::select::refresh_ancestor_labels(dom, Some(parent));
    let Ok(mut state) = dom.world().get::<&mut FormControlState>(parent) else {
        return;
    };
    if state.kind == FormControlKind::TextArea {
        let text = elidex_dom_api::char_data::child_text_content(parent, dom);
        if state.dirty_value {
            state.default_value = text;
        } else {
            state.set_dom_value_initial(text);
        }
    }
}

/// WHATWG DOM §4.2.3 "insert" runs the insertion steps for `node` **and
/// its shadow-inclusive descendants**, and HTML §4.10.18.3 associates
/// each form-associated element on insertion.  `MutationEvent::Insert`
/// fires once per mutation root (a single subtree append is one event),
/// so this walks the inserted subtree and attaches `FormControlState` to
/// every form-control descendant — not just the root.  Without the walk,
/// nested `<input>`/`<select>`/`<textarea>` in a dynamically-inserted
/// subtree (`innerHTML`, `appendChild` of a built fragment) never receive
/// FCS.  Mirrors the shadow-inclusive descendant walk
/// `CustomElementReactionConsumer` uses for the same reason.
///
/// Defers to [`create_form_control_state`], a no-op for non-form-control
/// tags (returns `false` after the `FormControlState::from_element` tag
/// dispatch returns `None`).
///
/// Per-entity FCS-absence-guarded: `create_form_control_state` is NOT
/// idempotent — it `insert_one`s unconditionally, overwriting any
/// existing FCS and destroying `dirty_value` / user-edit state.  The
/// guard is applied per descendant so a DocumentFragment-move (re-parent
/// of a subtree whose controls already carry FCS) preserves their
/// user-edit state. A control that has a state and the [`AwaitsPlacement`] marker gets
/// only what its place decides.
///
/// Foreign-namespace elements are excluded centrally by
/// [`create_form_control_state`]'s HTML-namespace gate (form controls are
/// HTML elements). This matters precisely because the subtree walk now
/// reaches nested foreign content: `innerHTML = "<svg><input></svg>"` keeps
/// `input` SVG-namespaced (it is not in the SVG breakout list), so without
/// the gate the SVG node would wrongly receive `FormControlState`.
fn handle_insert(node: Entity, dom: &mut EcsDom) {
    // Two-phase: collect the subtree under the read-only walker, then
    // mutate (the walker borrows `&self`; FCS attach needs `&mut`).
    let mut subtree = Vec::new();
    dom.for_each_shadow_inclusive_descendant(node, &mut |e| subtree.push(e));
    // Every marked control under `node` is placed.
    let waits = dom
        .world()
        .query::<&AwaitsPlacement>()
        .iter()
        .next()
        .is_some();
    if waits {
        dom.for_each_uncapped_shadow_inclusive(node, TemplateContentsWalk::Exclude, &mut |e| {
            if dom.world().satisfies::<&AwaitsPlacement>(e) {
                subtree.push(e);
            }
        });
    }
    for entity in subtree {
        if dom.world().get::<&FormControlState>(entity).is_err() {
            let _ = create_form_control_state(dom, entity);
        } else if dom.world().get::<&AwaitsPlacement>(entity).is_ok() {
            place_control(dom, entity);
        }
    }
}

/// HTML §4.10.5.1.13 continuous Range correction: when a **grid-affecting**
/// Recheck Range bounds and step alignment when constraints or the
/// step base change, even for a dirty value. HTML §4.10.5.1.13 requires
/// correction on a step mismatch if an eligible aligned value exists.
/// The shared tolerance can mask a mismatch (#11-input-number-decimal-precision).
/// Other kinds retain their values for validation here.
fn recorrect_range(fcs: &mut FormControlState) {
    if fcs.kind == FormControlKind::Range {
        fcs.settle_value();
    }
}

/// WHATWG DOM §4.9 attribute change steps — partial re-derivation of
/// [`FormControlState`] fields based on attribute name.  `new_value`
/// `None` = removed (reset to default); `Some(v)` = set to `v`.
fn handle_attribute_change(
    node: Entity,
    name: &str,
    new_value: Option<&elidex_plugin::DomString>,
    dom: &mut EcsDom,
) {
    let scalar = || new_value.map(elidex_plugin::DomString::to_scalar);
    if matches!(name, "label" | "alt") {
        crate::select::refresh_label_for_attribute(dom, node, name);
        return;
    }
    if name == "type" {
        reconcile_type_change(dom, node, new_value);
        return;
    }
    if name == "checked" {
        checked_attribute_changed(dom, node, new_value.is_some());
        return;
    }

    let Ok(mut fcs) = dom.world().get::<&mut FormControlState>(node) else {
        return;
    };

    // `value` and `pattern` live outside the match because their
    // guard-conditional bodies create no-op branches that clippy's
    // match-arm-collapsing rule would flag as duplicate of the
    // wildcard.  `value`: the dirty value flag (HTML §4.10.18.1) suppresses
    // the IDL `value` update.  `pattern`: the same-value short-circuit below
    // is elidex's own (it skips re-compiling an unchanged regex); the spec
    // (§4.10.5.3.6) does not specify it.
    if name == "value" {
        if matches!(
            fcs.kind,
            FormControlKind::TextArea | FormControlKind::Select
        ) && !dom.matches_element_name(node, ElementNameQuery::Html("input"))
        {
            return;
        }
        let raw = new_value.cloned().unwrap_or_default();
        // For `<input>`, `defaultValue` reflects the `value` content
        // attribute (HTML §4.10.5.4 — the IDL attribute "must reflect
        // the value content attribute"), so `default_value` must track
        // every `value` attribute mutation INCLUDING while the dirty
        // value flag suppresses the IDL `value` update — otherwise
        // anything reading the step base off this field (`input.rs`
        // `step_base`, §4.10.5.3.8) sees a stale base for a dirty input
        // whose `value` attribute was later changed.  `<textarea>` /
        // `<select>` / `<output>` take their default value from child
        // text content, NOT a `value` attribute, so their
        // `default_value` must not be driven by it (the `!dirty_value`
        // branch below preserves their pre-existing handling).
        if !fcs.dirty_value
            || !matches!(
                fcs.kind,
                FormControlKind::TextArea
                    | FormControlKind::Select
                    | FormControlKind::Output
                    | FormControlKind::Meter
                    | FormControlKind::Progress
            )
        {
            fcs.default_value.clone_from(&raw);
        }
        if fcs.dirty_value {
            // Dirty: the live value is suppressed (dirty-value-flag), but
            // for a Range control a convertible `value` content attribute
            // supplies the step base if `min` is missing or fails conversion
            // (§4.10.5.3.8). Changing the attribute can therefore
            // shift the step grid under the dirty value and leave it off-grid.
            // Range must continuously correct that (§4.10.5.1.13).
            recorrect_range(&mut fcs);
        } else {
            // HTML §4.10.5: "When the value content attribute is added,
            // set, or removed, if the control's dirty value flag is false,
            // the user agent must set the value of the element to the value
            // of the value content attribute … and then run the value
            // sanitization algorithm."  This content-attribute replacement is
            // a "relevant value change" with NO explicit cursor-move policy
            // (unlike the IDL `value` setter §4.10.5.4 step 5), so HTML
            // §4.10.20 applies: the cursor / selection are only CLAMPED into
            // the (possibly shorter) replacement value — positions and
            // selection direction otherwise preserved — which is exactly
            // `settle_value`.  Inside `!dirty_value`: a `value`-attribute
            // change never re-sanitizes a dirty live value (R2).
            fcs.value = raw;
            fcs.settle_value();
        }
        return;
    }
    if name == "pattern" {
        let pattern = scalar();
        if pattern.as_deref() != fcs.pattern.as_deref() {
            fcs.update_pattern(pattern.as_deref());
        }
        return;
    }

    match name {
        // HTML §4.10.19.1 "Naming form controls: the `name` attribute".
        "name" => fcs.name = new_value.cloned().unwrap_or_default(),

        // Boolean attributes (HTML §2.3.2 — presence ⇒ true).
        // HTML §4.10.19.5 disabled / §4.10.5.3.4 required /
        // §4.10.5.3.3 readonly /
        // §4.10.5.3.5 multiple.
        "disabled" => fcs.disabled = new_value.is_some(),
        "required" => fcs.required = new_value.is_some(),
        "readonly" => fcs.readonly = new_value.is_some(),

        "multiple" => {
            fcs.multiple = new_value.is_some();
            // HTML §4.10.5.1.5 (Email state): "When the multiple attribute
            // is set or removed, the user agent must run the value
            // sanitization algorithm" — the Email state switches between
            // single (strip+trim) and comma-list sanitization, so the
            // stored value must be re-sanitized.  This trigger is
            // EMAIL-SPECIFIC (it lives in the Email-state section): `multiple`
            // does not affect any other kind's sanitization, so gating on
            // Email avoids an irrelevant re-sanitize (e.g. a `multiple`
            // toggle must not clamp a range value that an earlier min/max
            // change deliberately left out of range — min/max are not
            // sanitization triggers).  Runs unconditionally on the live
            // value (NOT gated on `!dirty_value`, unlike the `value`-arm):
            // a dirty `" x , y "` must become single-mode `"x , y"` when
            // `multiple` is removed.
            if fcs.kind == FormControlKind::Email {
                fcs.settle_value();
            }
        }

        // HTML §4.10.19.3–4: missing or unparseable lengths impose no constraint.
        "maxlength" => fcs.maxlength = crate::parse_nonnegative_integer(scalar().as_deref()),
        "minlength" => fcs.minlength = crate::parse_nonnegative_integer(scalar().as_deref()),

        "size" if dom.matches_element_name(node, ElementNameQuery::Html("input")) => {
            fcs.size = elidex_form_core::input_visible_size(scalar().as_deref());
        }

        // HTML §4.10.5.3.10 "The `placeholder` attribute".
        "placeholder" => fcs.placeholder = scalar().unwrap_or_default().into_owned(),

        // HTML §4.10.19.7 "Autofill".
        "autocomplete" => fcs.autocomplete = scalar().unwrap_or_default().into_owned(),

        // HTML §4.10.5.3.7 min/max / §4.10.5.3.8 step.
        "min" | "max" | "step" => {
            let v = scalar().map(std::borrow::Cow::into_owned);
            match name {
                "min" => fcs.min = v,
                "max" => fcs.max = v,
                _ => fcs.step = v,
            }
            recorrect_range(&mut fcs);
        }

        // HTML §4.10.11 `#attr-textarea-rows` / `#attr-textarea-cols`; reflection
        // rule §2.6.1 (non-negative, > 0, with fallback). `ReflectDefault` 2 / 20.
        // Shared `parse_positive_with_fallback` = same maintainer as init.
        "rows" => fcs.rows = parse_positive_with_fallback(scalar().as_deref(), 2),
        "cols" => fcs.cols = parse_positive_with_fallback(scalar().as_deref(), 20),

        // Attribute not in FormControlState — ignore.
        _ => {}
    }
}

// HTML §4.10.5 input type changes update the existing control state in place.
// The same branch reclassifies button types under §4.10.6.
fn reconcile_type_change(
    dom: &mut EcsDom,
    node: Entity,
    new_value: Option<&elidex_plugin::DomString>,
) {
    // Missing and invalid input use the same default for the type keyword grammar.
    let keyword = new_value.and_then(elidex_plugin::DomString::as_scalar);
    let new_kind = match dom.html_name_among(node, &["input", "button"]) {
        Some("input") => FormControlKind::of_input(keyword),
        Some(_) => FormControlKind::of_button(keyword),
        None => return,
    };
    // Read the old kind before any mutation (short borrow, dropped
    // before the migration's `&mut EcsDom` calls).
    let Ok(old_kind) = dom.world().get::<&FormControlState>(node).map(|s| s.kind) else {
        return;
    };
    // HTML §4.10.5 attribute change steps 3.2: only another state updates.
    if new_kind == old_kind {
        return;
    }
    // HTML §4.10.5 type-change steps 1–3: value-mode value migration.
    // Run migration before replacing the kind and settling the new value.
    // Step 1 writes the `value` content attribute via the
    // non-dispatching primitive (re-entry contract — see fn docs).
    apply_type_change_value_migration(old_kind, new_kind, dom, node);
    // Step 4 sets the state. Step 5 signals the change to the radio button
    // group (§4.10.5.1.16).
    if let Ok(mut state) = dom.world_mut().get::<&mut FormControlState>(node) {
        state.kind = new_kind;
    }
    uncheck_other_members(dom, node);
    // Settle the value (step 6), and move the cursor when the input becomes
    // selectable (steps 7–9).
    if let Ok(mut state) = dom.world_mut().get::<&mut FormControlState>(node) {
        sanitize_for_type_change(&mut state, old_kind);
    }
}

#[cfg(test)]
#[path = "reconciler_tests.rs"]
mod tests;
