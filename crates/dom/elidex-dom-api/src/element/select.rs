//! `HTMLSelectElement` / `HTMLOptionsCollection` option tree-mutation handlers.
//!
//! HTML §2.6.4.3 `HTMLOptionsCollection` `add(element, before)` /
//! remove-an-option(index) / `length` setter (`#dom-htmloptionscollection-add` /
//! `#dom-htmloptionscollection-remove` / `#dom-htmloptionscollection-length`).
//! `HTMLSelectElement.add(element, before?)` / `remove(index)` (HTML §4.10.7
//! `#dom-select-add` / `#dom-select-remove`) "act like" the options-collection
//! namesakes, so ONE handler serves both receivers — the VM/boa receiver
//! brand-check resolves both to the same `<select>` entity (the collection root),
//! which is `this` here.
//!
//! # Convergence (B1.2b-2-select)
//!
//! These handlers are the single algorithm home for ALL runtimes (boa/wasm and,
//! post-S5, the VM): they run the §2.6.4.3 add/remove/length steps and mutate
//! through the record-producing `apply_insert_before` / `apply_append_child` /
//! `apply_remove_child` primitives so an option insert/move/remove produces the
//! same `MutationRecord`s as `appendChild`/`insertBefore`/`removeChild` (a move
//! yields the §4.5-adopt source-removal record alongside the destination, NOT
//! suppressed). The VM natives (`vm/host/html_select_proto.rs` +
//! `html_options_collection.rs`) are now thin dispatchers that brand-check the
//! receiver, resolve the WebIDL unions (the `(HTMLElement or long)?` `before`
//! discrimination + `ToInt32`/`ToUint32`), then route here; the prior VM
//! re-implementation of the algorithm is gone (One-issue-one-way).
//!
//! The `before` `(HTMLElement or long)?` discrimination is engine-bound
//! marshalling (it inspects `JsValue`/`ObjectKind` identity to decide the
//! element-vs-long arm) and stays VM-side, mirroring
//! `vm/host/element_insert_adjacent.rs::require_element_arg`. The VM hands this
//! handler EITHER an element `ObjectRef`, a `Number` (the `ToInt32` index), or
//! `Null` — never the raw union. The `element` union (option | optgroup) brand is
//! likewise checked VM-side for the detached-vs-wrong-type message; the
//! `require_option_or_optgroup` tag-guard here is the engine-independent half
//! (sole protection for boa/wasm + defense-in-depth on the VM path).

use elidex_ecs::{Attributes, EcsDom, Entity, TagType};
use elidex_plugin::JsValue;
use elidex_script_session::{
    apply_append_child, apply_insert_before, apply_insertion, apply_remove_child,
    apply_remove_children_reversed, apply_replace_child_checked, DomApiError, DomApiErrorKind,
    DomApiHandler, JsObjectRef, SessionCore,
};

use super::tree::hierarchy_error;
use crate::util::{not_found_error, require_object_ref_arg};
use crate::{CollectionFilter, CollectionKind, LiveCollection};

/// HTML §2.6.4.3, options length setter step 2.1.
const MAX_OPTIONS: usize = 100_000;

/// Build a fresh `Options` live collection rooted at `select`.
fn options_collection(select: Entity) -> LiveCollection {
    LiveCollection::new(
        select,
        CollectionFilter::Options,
        CollectionKind::HtmlCollection,
    )
}

/// WebIDL `(HTMLOptionElement or HTMLOptGroupElement)` union: the resolved
/// `element` entity must be an `<option>` or `<optgroup>`. Anything else is a
/// union-conversion failure → **TypeError** (NOT HierarchyRequestError — the
/// pre-convergence VM mis-mapped this). Engine-independent guard: the sole
/// protection on the boa/wasm path (where a `<div>` resolved through the identity
/// map would otherwise be relinked into the select) and defense-in-depth on the
/// VM path, which additionally brand-checks the wrapper to distinguish a detached
/// handle (marshalling the dom-api layer cannot perform).
fn require_option_or_optgroup(dom: &EcsDom, element: Entity) -> Result<(), DomApiError> {
    let is_member = dom
        .world()
        .get::<&TagType>(element)
        .is_ok_and(|t| t.0.eq_ignore_ascii_case("option") || t.0.eq_ignore_ascii_case("optgroup"));
    if is_member {
        Ok(())
    } else {
        Err(DomApiError {
            kind: DomApiErrorKind::TypeError,
            message: "Failed to execute 'add' on 'HTMLOptionsCollection': The element provided \
                      is not an HTMLOptionElement or HTMLOptGroupElement."
                .into(),
        })
    }
}

/// Resolve a WebIDL `long` index `f64` to a non-negative collection index;
/// negative → `None` (= append for `add`, no-op for `remove`). Runs the full
/// `ToInt32` conversion via [`crate::util::webidl_long`] (NaN/±∞ → 0, wrap modulo
/// 2³²) so a handler-direct boa/wasm caller forwarding a raw number is spec-correct
/// — e.g. `options.add(opt, 2³²)` targets `options[0]` and `options.remove(NaN)`
/// removes `options[0]`, not append / no-op. The VM pre-coerces (`ToInt32`
/// idempotent), so its path is unaffected.
#[expect(clippy::cast_sign_loss)] // guarded: the `< 0` branch returns before the cast.
fn long_to_index(index: f64) -> Option<usize> {
    let n = crate::util::webidl_long(index);
    if n < 0 {
        None
    } else {
        Some(n as usize)
    }
}

/// Resolve the `index`th option in `select`'s `Options` live collection
/// (HTML §2.6.4.3 — "the beforeth node in this" / "the indexth element in
/// collection"). A negative index has no node (`add` → append; `remove` → no-op).
/// Single index→node home, folding the deleted VM `resolve_options_index`.
fn options_index_to_node(select: Entity, index: f64, dom: &EcsDom) -> Option<Entity> {
    options_collection(select).item(long_to_index(index)?, dom)
}

// ---------------------------------------------------------------------------
// options.add (HTML §2.6.4.3 `#dom-htmloptionscollection-add`)
// ---------------------------------------------------------------------------

/// `HTMLOptionsCollection.add` / `HTMLSelectElement.add` — `this` is the
/// `<select>` element (the collection root, resolved VM/boa-side).
pub struct OptionsAdd;

impl DomApiHandler for OptionsAdd {
    fn method_name(&self) -> &str {
        "options.add"
    }

    fn invoke(
        &self,
        this: Entity,
        args: &[JsValue],
        session: &mut SessionCore,
        dom: &mut EcsDom,
    ) -> Result<JsValue, DomApiError> {
        let select = this;
        let elem_ref = require_object_ref_arg(args, 0)?;
        let (element, _) = session
            .identity_map()
            .get(JsObjectRef::from_raw(elem_ref))
            .ok_or_else(|| not_found_error("element not found"))?;

        // WebIDL union `element` type: option | optgroup, else TypeError.
        require_option_or_optgroup(dom, element)?;

        // step 1: element is an ancestor of select → HierarchyRequestError.
        // (`is_ancestor_or_self` covers the impossible element == select degenerate
        // case as a hierarchy error too — element is an option/optgroup, never the
        // select itself.)
        if dom.is_ancestor_or_self(element, select) {
            return Err(DomApiError {
                kind: DomApiErrorKind::HierarchyRequestError,
                message: "add: element is an ancestor of this select".into(),
            });
        }

        // Resolve `before` per the VM's `(HTMLElement or long)?` marshalling:
        // ObjectRef (an element node, spec step 5 "before is a node"), Number (the
        // `ToInt32` index, step 5 "beforeth node in this"), or Null/absent (append).
        let reference: Option<Entity> = match args.get(1) {
            None | Some(JsValue::Null | JsValue::Undefined) => None,
            Some(JsValue::ObjectRef(r)) => {
                let (before, _) = session
                    .identity_map()
                    .get(JsObjectRef::from_raw(*r))
                    .ok_or_else(|| not_found_error("before not found"))?;
                // step 2: before is an element not a descendant of select → NotFound.
                if !(dom.is_ancestor_or_self(select, before) && before != select) {
                    return Err(not_found_error(
                        "add: before is not a descendant of this select",
                    ));
                }
                // step 3: element == before → return (no-op).
                if element == before {
                    return Ok(JsValue::Undefined);
                }
                Some(before)
            }
            // step 5: integer `before` → beforeth node (None ⇒ append on out-of-range).
            Some(JsValue::Number(n)) => options_index_to_node(select, *n, dom),
            Some(_) => {
                // The VM marshals `before` to ObjectRef | Number | Null exclusively;
                // any other shape means a caller bypassed marshalling.
                return Err(DomApiError::type_error(
                    "add: before must be an Element, integer, or null",
                ));
            }
        };

        // steps 6-7: parent = reference's parent (or select); pre-insert element.
        let records = match reference {
            Some(ref_child) => {
                let parent = dom.get_parent(ref_child).unwrap_or(select);
                apply_insert_before(dom, parent, element, ref_child)
            }
            None => apply_append_child(dom, select, element),
        };
        if records.is_empty() {
            return Err(hierarchy_error("add"));
        }
        for record in records {
            session.push_notify_record(record);
        }
        Ok(JsValue::Undefined)
    }
}

// ---------------------------------------------------------------------------
// options.remove (HTML §2.6.4.3 remove-an-option / `#dom-htmloptionscollection-remove`)
// ---------------------------------------------------------------------------

/// `HTMLOptionsCollection.remove(index)` / `HTMLSelectElement.remove(index)` —
/// `this` is the `<select>`. Out-of-range / empty is a silent no-op (no record).
pub struct OptionsRemove;

impl DomApiHandler for OptionsRemove {
    fn method_name(&self) -> &str {
        "options.remove"
    }

    fn invoke(
        &self,
        this: Entity,
        args: &[JsValue],
        session: &mut SessionCore,
        dom: &mut EcsDom,
    ) -> Result<JsValue, DomApiError> {
        let select = this;
        let Some(JsValue::Number(index)) = args.first() else {
            // The VM marshals the index through `ToInt32` → Number before dispatch.
            return Err(DomApiError::type_error("remove: index must be an integer"));
        };
        let index = *index;

        if let Some(idx) = long_to_index(index) {
            remove_option(select, idx, session, dom);
        }
        Ok(JsValue::Undefined)
    }
}

// HTML §2.6.4.3 "remove an option". Indexed setters take unsigned indices.
fn remove_option(select: Entity, idx: usize, session: &mut SessionCore, dom: &mut EcsDom) {
    let mut opts = options_collection(select);
    // step 3-4: remove the indexth element from its parent.
    let Some(target) = opts.item(idx, dom) else {
        return;
    };
    if let Some(parent) = dom.get_parent(target) {
        if let Some(record) = apply_remove_child(dom, parent, target) {
            session.push_notify_record(record);
        }
    }
}

fn append_blank_options(select: Entity, n: usize, session: &mut SessionCore, dom: &mut EcsDom) {
    // §2.6.4.3 "append new option elements to a select element select given
    // count": fragment whose node document is select's, append count options
    // to it, append the fragment to select. The fragment-append is ONE
    // §4.2.3 childList insertion → ONE coalesced record on select (addedNodes
    // = all the new options), matching the spec algorithm — NOT one record
    // per option.

    let owner = dom.node_document_for_new_nodes(select);
    let fragment = dom.create_document_fragment_with_owner(owner);
    let options: Vec<_> = (0..n)
        .map(|_| dom.create_element_with_owner("option", Attributes::default(), owner))
        .collect();
    if dom.insert_children_before(fragment, &options, None) {
        for record in apply_append_child(dom, select, fragment) {
            session.push_notify_record(record);
        }
    } else {
        for option in options {
            if dom.get_parent(option).is_none() {
                let _ = dom.destroy_entity(option);
            }
        }
    }
    crate::child_node::destroy_temp_fragment(
        dom,
        fragment,
        crate::child_node::FragmentContents::Private,
    );
}

/// HTML §2.6.4.3 setting new and existing indexed properties.
pub struct OptionsSetIndex;

impl DomApiHandler for OptionsSetIndex {
    fn method_name(&self) -> &str {
        "options.index.set"
    }
    fn invoke(
        &self,
        select: Entity,
        args: &[JsValue],
        session: &mut SessionCore,
        dom: &mut EcsDom,
    ) -> Result<JsValue, DomApiError> {
        let Some(JsValue::Number(raw)) = args.first() else {
            return Err(DomApiError::type_error("Expected an option index"));
        };
        let index = crate::util::webidl_unsigned_long(*raw);
        if matches!(args.get(1), Some(JsValue::Null | JsValue::Undefined)) {
            remove_option(select, index, session, dom);
            return Ok(JsValue::Undefined);
        }
        let handle = require_object_ref_arg(args, 1)?;
        let (element, _) = session
            .identity_map()
            .get(JsObjectRef::from_raw(handle))
            .ok_or_else(|| not_found_error("option not found"))?;
        if !dom.is_html_namespace(element)
            || !dom
                .world()
                .get::<&TagType>(element)
                .is_ok_and(|t| t.0.eq_ignore_ascii_case("option"))
        {
            return Err(DomApiError::type_error("Expected an HTMLOptionElement"));
        }
        let mut opts = options_collection(select);
        let length = opts.length(dom);
        let (complete, records) = if let Some(old) = opts.item(index, dom) {
            let parent = dom
                .get_parent(old)
                .ok_or_else(|| not_found_error("missing option parent"))?;
            if element == old {
                // DOM §4.2.3 replace steps 6–10 and §4.5 adopt step 2.
                // Adoption removes old before the suppressed removal step.
                // Insert at the saved position with old already detached.
                let next = dom.next_exposed_sibling(old);
                let removal = apply_remove_child(dom, parent, old)
                    .ok_or_else(|| hierarchy_error("options.index.set"))?;
                session.push_notify_record(removal);
                apply_insertion(dom, parent, element, next)
            } else {
                apply_replace_child_checked(dom, parent, element, old)
            }
        } else {
            let gap = index - length;
            // VM-defined allocation guard. HTML §2.6.4.3 steps 3–5
            // would fill any gap. Reject more than 100,000 new blanks
            // before mutation, independent of the final length.
            if gap > MAX_OPTIONS {
                return Err(DomApiError::type_error("Option allocation limit exceeded"));
            }
            if gap > 0 {
                append_blank_options(select, gap, session, dom);
            }
            apply_insertion(dom, select, element, None)
        };
        for record in records {
            session.push_notify_record(record);
        }
        if !complete {
            return Err(hierarchy_error("options.index.set"));
        }
        Ok(JsValue::Undefined)
    }
}

// ---------------------------------------------------------------------------
// options.length.set (HTML §2.6.4.3 length setter / `#dom-htmloptionscollection-length`)
// ---------------------------------------------------------------------------

/// `HTMLOptionsCollection.length` setter — `this` is the `<select>`. Grows by
/// appending bare `<option>`s (spec's fragment-append sub-algorithm → ONE
/// coalesced record) or truncates the last *n* options (per-node → *n* records).
pub struct OptionsSetLength;

impl DomApiHandler for OptionsSetLength {
    fn method_name(&self) -> &str {
        "options.length.set"
    }

    fn invoke(
        &self,
        this: Entity,
        args: &[JsValue],
        session: &mut SessionCore,
        dom: &mut EcsDom,
    ) -> Result<JsValue, DomApiError> {
        let select = this;
        let Some(JsValue::Number(value)) = args.first() else {
            // The VM marshals the value through `ToUint32` → Number before dispatch.
            return Err(DomApiError::type_error("length: value must be an integer"));
        };
        // `value` is a non-negative integral f64 in u32 range (VM `ToUint32`);
        // `webidl_unsigned_long` re-applies the `unsigned long` conversion so a
        // boa/wasm caller forwarding a raw number is handled identically.
        let target = crate::util::webidl_unsigned_long(*value);

        // step 1: current = number of options. Hold one collection instance so the
        // truncate path's `snapshot` reuses this `length` walk (version unchanged
        // → cache hit) instead of walking the child tree a second time.
        let mut opts = options_collection(select);
        let current = opts.length(dom);

        if target > current {
            // Step 2.1 applies only when growing the list.
            if target > MAX_OPTIONS {
                return Ok(JsValue::Undefined);
            }
            // step 2.2: append (target − current) new option elements to select.
            append_blank_options(select, target - current, session, dom);
        } else if target < current {
            // step 3: remove the last (current − target) nodes from their parents —
            // per-node removal (the spec loops), so each is a distinct record.
            apply_remove_children_reversed(dom, &opts.snapshot(dom)[target..], |record| {
                session.push_notify_record(record);
            });
        }
        Ok(JsValue::Undefined)
    }
}

#[cfg(test)]
mod fragment_tests {
    use super::*;

    #[test]
    fn blank_options_reclaim_the_private_fragment_even_if_append_fails() {
        let mut dom = EcsDom::new();
        let document = dom.create_document_root();
        let owner = dom.node_document_for_new_nodes(document);
        let select = dom.create_element_with_owner("select", Attributes::default(), owner);
        let mut session = SessionCore::new();
        let before = dom.world().len();
        append_blank_options(select, 2, &mut session, &mut dom);
        assert_eq!(dom.world().len(), before + 2);
        assert!(dom.despawn_subtree(select));
        let before = dom.world().len();
        append_blank_options(select, 2, &mut session, &mut dom);
        assert_eq!(dom.world().len(), before);
    }
}
