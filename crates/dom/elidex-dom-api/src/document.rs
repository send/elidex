//! Document-level DOM API handlers: querySelector, getElementById, createElement, createTextNode,
//! adoptNode.

use elidex_css::{parse_selector_from_str, Selector};
use elidex_ecs::{Attributes, EcsDom, Entity, NodeKind, TagType};
use elidex_plugin::JsValue;
use elidex_script_session::{
    apply_adopt_node_checked, ComponentKind, DomApiError, DomApiErrorKind, DomApiHandler,
    JsObjectRef, SessionCore,
};

use crate::util::{
    not_found_error, require_dom_string_arg, require_object_ref_arg, require_string_arg,
};

// ---------------------------------------------------------------------------
// querySelector
// ---------------------------------------------------------------------------

/// `document.querySelector(selector)` — returns the first matching element or null.
pub struct QuerySelector;

impl DomApiHandler for QuerySelector {
    fn method_name(&self) -> &str {
        "querySelector"
    }

    fn invoke(
        &self,
        this: Entity,
        args: &[JsValue],
        session: &mut SessionCore,
        dom: &mut EcsDom,
    ) -> Result<JsValue, DomApiError> {
        let selector_str = require_string_arg(args, 0)?;
        let selectors = parse_selector_from_str(&selector_str).map_err(|()| DomApiError {
            kind: DomApiErrorKind::SyntaxError,
            message: format!("Invalid selector: {selector_str}"),
        })?;
        reject_shadow_pseudos(&selectors)?;
        let mut matched = None;
        dom.traverse_descendants(this, |entity| {
            if dom.world().get::<&TagType>(entity).is_ok()
                && selectors.iter().any(|sel| sel.matches(entity, dom))
            {
                matched = Some(entity);
                false
            } else {
                true
            }
        });
        match matched {
            Some(entity) => {
                let obj_ref = session.get_or_create_wrapper(entity, ComponentKind::Element);
                Ok(JsValue::ObjectRef(obj_ref.to_raw()))
            }
            None => Ok(JsValue::Null),
        }
    }
}

// ---------------------------------------------------------------------------
// querySelectorAll (standalone helper — returns Vec<Entity>)
// ---------------------------------------------------------------------------

/// Find all elements matching any of the given selectors under `root`.
///
/// Returns entities in document order (pre-order DFS).
/// This is a standalone function (not a `DomApiHandler`) because it returns
/// multiple entities; the boa bridge converts the result to a JS array.
pub fn query_selector_all(
    root: Entity,
    selector_str: &str,
    dom: &EcsDom,
) -> Result<Vec<Entity>, DomApiError> {
    let selectors = parse_selector_from_str(selector_str).map_err(|()| DomApiError {
        kind: DomApiErrorKind::SyntaxError,
        message: format!("Invalid selector: {selector_str}"),
    })?;
    reject_shadow_pseudos(&selectors)?;
    let mut result = Vec::new();
    dom.traverse_descendants(root, |entity| {
        if dom.world().get::<&TagType>(entity).is_ok()
            && selectors.iter().any(|sel| sel.matches(entity, dom))
        {
            result.push(entity);
        }
        true
    });
    Ok(result)
}

// ---------------------------------------------------------------------------
// getElementById
// ---------------------------------------------------------------------------

/// DOM §4.2.4. Search the receiving document or fragment for the first matching ID.
pub struct GetElementById;

impl DomApiHandler for GetElementById {
    fn method_name(&self) -> &str {
        "getElementById"
    }

    fn invoke(
        &self,
        this: Entity,
        args: &[JsValue],
        session: &mut SessionCore,
        dom: &mut EcsDom,
    ) -> Result<JsValue, DomApiError> {
        let id = require_dom_string_arg(args, 0)?;
        // DOM §4.9 (#concept-id): an empty id attribute gives the element no ID.
        if id.is_empty() {
            return Ok(JsValue::Null);
        }
        match dom.find_by_id(this, id) {
            Some(entity) => {
                let obj_ref = session.get_or_create_wrapper(entity, ComponentKind::Element);
                Ok(JsValue::ObjectRef(obj_ref.to_raw()))
            }
            None => Ok(JsValue::Null),
        }
    }
}

// ---------------------------------------------------------------------------
// createElement
// ---------------------------------------------------------------------------

/// `document.createElement(tagName)` — creates a new element.
pub struct CreateElement;

/// Validates that a tag name contains only ASCII alphanumeric, `-`, `_`, and `.`.
///
/// `pub` because the engine bindings run the same check BEFORE the
/// flatten-algorithm NotSupportedError gates: DOM §4.5 `createElement`
/// step 1 throws `InvalidCharacterError` before step 3 "flatten
/// element creation options" raises its conflict / foreign-registry
/// errors (WebIDL *conversion* TypeErrors still precede both — they
/// happen at argument-conversion time). The handler below re-checks
/// (it stays self-contained for direct callers); this fn is the
/// single shared predicate.
pub fn is_valid_element_tag_name(name: &str) -> bool {
    is_valid_tag_name(name)
}

fn is_valid_tag_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_' || b == b'.')
}

impl DomApiHandler for CreateElement {
    fn method_name(&self) -> &str {
        "createElement"
    }

    fn invoke(
        &self,
        this: Entity,
        args: &[JsValue],
        session: &mut SessionCore,
        dom: &mut EcsDom,
    ) -> Result<JsValue, DomApiError> {
        let tag = require_string_arg(args, 0)?;
        if !is_valid_tag_name(&tag) {
            // WHATWG DOM §4.5 "Interface Document" (`createElement`
            // method steps, step 1): an invalid local name throws
            // `InvalidCharacterError`, NOT `SyntaxError`.
            // `SyntaxError` is reserved for selector / URL / CSS-OM
            // parse failures (legacy code 12 per the WebIDL error
            // names table) and would surface the wrong
            // `DOMException.name` to JS
            // (`e.name === "InvalidCharacterError"` vs `"SyntaxError"`).
            return Err(DomApiError {
                kind: DomApiErrorKind::InvalidCharacterError,
                message: format!("Invalid tag name: {tag}"),
            });
        }
        // Optional second arg = the flattened creation options (WHATWG
        // DOM §4.5 createElement step 3 "flatten element creation
        // options") — the engine host MUST discriminate the WebIDL
        // `(DOMString or ElementCreationOptions)` union and pass only
        // the flattened result here; forwarding raw JS args verbatim
        // would let a DOMString `options` masquerade as an is value.
        // Encoding: `String` = the is value (no validity check — DOM
        // §4.9 step 6.3 marks on non-null `is` regardless of name
        // validity); `Null` = an explicit `customElementRegistry:
        // null` (mutually exclusive with `is` by the flatten step
        // 3.2.1 conflict, so one positional slot carries both).
        let is_value = match args.get(1) {
            Some(JsValue::String(s)) => Some(s),
            _ => None,
        };
        let null_registry = matches!(args.get(1), Some(JsValue::Null));
        // Single canonical local name: both the TagType and the
        // custom-element derivation read the same folded binding —
        // feeding the pre-fold `tag` into the derivation would skip
        // CE marking for `createElement('MY-EL')` (valid custom
        // element names are lowercase-first).
        let local_name = tag.to_ascii_lowercase();
        // Anchor the new node's "node document" (WHATWG DOM §4.4) to
        // the receiver Document so `newEl.ownerDocument` reports the
        // creating document even before insertion — critical for
        // clones and iframes where the bound global and the receiver
        // differ.  Pre-VM dispatch this lived in
        // `vm/host/document.rs::native_document_create_element` as an
        // explicit `create_element_with_owner` call; the handler now
        // owns the spec-precise behaviour so both boa and VM paths
        // observe the same ownerDocument semantics.
        // WHATWG DOM §4.9 "create an element" intrinsic-component derivation,
        // via the single canonical `derive_created_element_components` shared
        // with the parser's `attach_derived` (One-issue-one-way). Computed
        // before the entity spawn so `local_name` can move into
        // `create_element_with_owner`. `createElement` creates with NO
        // attributes (DOM §4.5 has no `is`/attribute step), so an `<iframe>`
        // derives a *present default* `IframeData` — the later
        // `setAttribute("src",…)` then populates it through the presence-gated
        // reconcile seam, and without it a script-created iframe is invisible
        // to the shell loader. The `is` value here comes from the options
        // argument; serialization compensates the absent `is` content
        // attribute via the HTML §13.3 is-value step in `serialize_node`.
        let components = elidex_custom_elements::derive_created_element_components(
            &local_name,
            elidex_ecs::Namespace::Html,
            is_value,
            &Attributes::default(),
        );
        let mut ce_state = components.custom_element_state;
        // DOM §4.9 "create an element internal" step 1: the created
        // element's custom element registry is the caller-supplied
        // one — an explicit null puts the element outside every
        // registry (never upgraded; the bindings' routing and the
        // define()/upgrade() walks all gate on this field).
        if null_registry {
            if let Some(state) = ce_state.as_mut() {
                state.registry = elidex_custom_elements::RegistryAssociation::Null;
            }
        }
        let is_template = local_name == "template";
        let entity = dom.create_element_with_owner(
            local_name,
            Attributes::default(),
            dom.node_document_for_new_nodes(this),
        );
        if let Some(ce_state) = ce_state {
            let _ = dom.world_mut().insert_one(entity, ce_state);
        }
        // HTML §4.8.5: attach the derived `IframeData` (present-default on the
        // no-attrs createElement path) so the reconcile seam can populate
        // src/srcdoc and the iframe is *discoverable* as an iframe.
        //
        // NB: this is the DOM-side prerequisite, not the whole story for
        // *loading* a script-created iframe. The shell's `detect_iframe_mutations`
        // only loads iframes it sees in `SessionCore::flush()` mutation records,
        // but tree mutations (`appendChild`/`insertBefore`) bypass
        // `record_mutation` today (see `child_node/mutations.rs` module doc:
        // "tracked for a future milestone"), so `createElement('iframe')` +
        // `appendChild` produces no ChildList record and the iframe does not yet
        // load on connection. Routing tree mutations through `record_mutation`
        // (which also fires CE connected/disconnected callbacks) is the coupled
        // dependency tracked at `#11-tree-mutation-record-pipeline`.
        if let Some(iframe_data) = components.iframe_data {
            let _ = dom.world_mut().insert_one(entity, iframe_data);
        }
        // HTML §4.12.3: a `<template>` element has an associated content
        // `DocumentFragment` "created when the template element is created", so
        // `createElement('template')` gets an (empty) fragment up front — the
        // same eager attach the parser tiers do, via the one shared helper
        // (One-issue-one-way). The helper maps the element's node document to
        // its appropriate template contents owner document (establishing
        // step 1).
        if is_template {
            let _ = dom.attach_template_contents(entity, dom.node_document_for_new_nodes(entity));
        }
        let obj_ref = session.get_or_create_wrapper(entity, ComponentKind::Element);
        Ok(JsValue::ObjectRef(obj_ref.to_raw()))
    }
}

// ---------------------------------------------------------------------------
// createTextNode
// ---------------------------------------------------------------------------

/// `document.createTextNode(data)` — creates a new text node.
pub struct CreateTextNode;

impl DomApiHandler for CreateTextNode {
    fn method_name(&self) -> &str {
        "createTextNode"
    }

    fn invoke(
        &self,
        this: Entity,
        args: &[JsValue],
        session: &mut SessionCore,
        dom: &mut EcsDom,
    ) -> Result<JsValue, DomApiError> {
        let text = crate::util::require_dom_string_arg(args, 0)?;
        let entity = dom.create_text_with_owner(text, dom.node_document_for_new_nodes(this));
        let obj_ref = session.get_or_create_wrapper(entity, ComponentKind::TextNode);
        Ok(JsValue::ObjectRef(obj_ref.to_raw()))
    }
}

// ---------------------------------------------------------------------------
// adoptNode
// ---------------------------------------------------------------------------

/// `document.adoptNode(node)` — DOM §4.5 (`#dom-document-adoptnode`) steps
/// 1–4: a Document → `NotSupportedError`; a shadow root →
/// `HierarchyRequestError`; *adopt* `node` into `this`; return `node`.
///
/// Any other node is adoptable, a host-linked DocumentFragment (a
/// template's contents) included: the method has no exclusion for it. The
/// only record is the source-parent removal's when `node` is parented
/// (DOM §4.2.3 *remove* step 16, `#concept-node-remove`; through
/// [`apply_adopt_node_checked`]). The `Adopted` and `Disconnected` reactions
/// are queued here; the binding runs them before the method returns (HTML
/// §4.13.7 `[CEReactions]` step 4).
pub struct AdoptNode;

impl DomApiHandler for AdoptNode {
    fn method_name(&self) -> &str {
        "adoptNode"
    }

    fn invoke(
        &self,
        this: Entity,
        args: &[JsValue],
        session: &mut SessionCore,
        dom: &mut EcsDom,
    ) -> Result<JsValue, DomApiError> {
        let node_ref = require_object_ref_arg(args, 0)?;
        let (node, _) = session
            .identity_map()
            .get(JsObjectRef::from_raw(node_ref))
            .ok_or_else(|| not_found_error("node not found"))?;
        // Step 1.
        if dom.node_kind(node) == Some(NodeKind::Document) {
            return Err(DomApiError {
                kind: DomApiErrorKind::NotSupportedError,
                message: "adoptNode: a document cannot be adopted".into(),
            });
        }
        // Step 2.
        if dom.is_shadow_root(node) {
            return Err(DomApiError {
                kind: DomApiErrorKind::HierarchyRequestError,
                message: "adoptNode: a shadow root cannot be adopted".into(),
            });
        }
        // Step 3.
        let (complete, records) = apply_adopt_node_checked(dom, node, this);
        for record in records {
            session.push_notify_record(record);
        }
        if !complete {
            return Err(DomApiError {
                kind: DomApiErrorKind::HierarchyRequestError,
                message: "adoptNode could not complete".into(),
            });
        }
        // Step 4.
        Ok(JsValue::ObjectRef(node_ref))
    }
}

// ---------------------------------------------------------------------------
// DOM tree walk helpers
// ---------------------------------------------------------------------------

/// Check that no selector uses shadow-scoped pseudos (`:host`, `::slotted()`).
///
/// These are invalid in `querySelector` / `querySelectorAll` /
/// `Element.matches` / `Element.closest` per CSS Scoping §3 — the
/// pseudos are only valid inside a shadow tree's scoped style or
/// when the selector is being matched from a `ShadowRoot`.  Shared
/// across selector-accepting handlers in this crate (intentional
/// `pub(crate)` visibility — no `elidex-dom-api` external caller
/// has a reason to validate selector shape independently of a handler).
pub(crate) fn reject_shadow_pseudos(selectors: &[Selector]) -> Result<(), DomApiError> {
    if selectors.iter().any(Selector::has_shadow_pseudo) {
        return Err(DomApiError {
            kind: DomApiErrorKind::SyntaxError,
            // API-neutral wording — the helper is shared across
            // `querySelector` / `querySelectorAll` / `matches` /
            // `closest`, so naming a single API in the message
            // misleads callers of the others.
            message: ":host and ::slotted() are only valid inside a shadow tree".to_string(),
        });
    }
    Ok(())
}

#[cfg(test)]
#[allow(unused_must_use)] // Test setup calls dom.append_child() etc. without checking return values
mod tests {
    use super::*;

    fn setup_dom() -> (EcsDom, Entity) {
        let mut dom = EcsDom::new();
        let doc = dom.create_document_root();
        let html = dom.create_element_ownerless_fixture("html", Attributes::default());
        let body = dom.create_element_ownerless_fixture("body", Attributes::default());
        dom.append_child(doc, html);
        dom.append_child(html, body);

        let mut div_attrs = Attributes::default();
        div_attrs.set("id", "target");
        div_attrs.set("class", "box");
        let div = dom.create_element_ownerless_fixture("div", div_attrs);
        dom.append_child(body, div);

        let span = dom.create_element_ownerless_fixture("span", Attributes::default());
        dom.append_child(div, span);

        let p = dom.create_element_ownerless_fixture("p", Attributes::default());
        dom.append_child(body, p);

        (dom, doc)
    }

    #[test]
    fn pseudo_class_admission_precedes_dom_traversal() {
        use crate::child_node::{Closest, Matches};
        let (mut dom, doc) = setup_dom();
        let span = query_selector_all(doc, "span", &dom).unwrap()[0];
        assert_eq!(
            query_selector_all(doc, "span:first-child:not(.absent)", &dom).unwrap(),
            [span]
        );
        assert!(query_selector_all(doc, "span:first-child:not(span)", &dom)
            .unwrap()
            .is_empty());
        let mut session = SessionCore::new();
        for selector in [
            "span:first-child, :x-unknown",
            "span:first-child:not(:x-unknown)",
            ":x-unknown, span:first-child",
            "span.probe:x-unknown",
            "span:first-child, span:nth-child(1 of .probe, :x-unknown)",
            "span:nth-last-child(1 of :x-unknown, .probe), span",
            "span.probe:nth-child(2 of .probe,)",
            "span:not(:nth-last-child(1 of ::after))",
            "span, :not(:host)",
            "span:nth-child(1 of .probe, :host)",
            "span:nth-last-child(1 of :not(:host(.x)))",
            "span:nth-child(1 of .probe, :nth-child(2 of :host))",
        ] {
            let args = [JsValue::String(selector.into())];
            for result in [
                Matches.invoke(span, &args, &mut session, &mut dom),
                Closest.invoke(span, &args, &mut session, &mut dom),
                QuerySelector.invoke(doc, &args, &mut session, &mut dom),
                QuerySelector.invoke(span, &args, &mut session, &mut dom),
            ] {
                assert_eq!(
                    result.unwrap_err().kind,
                    DomApiErrorKind::SyntaxError,
                    "{selector}"
                );
            }
            for root in [doc, span] {
                assert_eq!(
                    query_selector_all(root, selector, &dom).unwrap_err().kind,
                    DomApiErrorKind::SyntaxError,
                    "{selector}"
                );
            }
        }
    }

    #[test]
    fn child_positions_filter_against_ancestors_outside_query_root() {
        use crate::child_node::{Closest, Matches};
        let (mut dom, doc) = setup_dom();
        let parent = query_selector_all(doc, "#target", &dom).unwrap()[0];
        let second = dom.create_element_ownerless_fixture("span", Attributes::default());
        let inner = dom.create_element_ownerless_fixture("i", Attributes::default());
        assert!(dom.append_child(parent, second));
        assert!(dom.append_child(second, inner));
        let css = "span:nth-child(2 of body .box > span, #missing)";
        let args = [JsValue::String(css.into())];
        let mut session = SessionCore::new();
        let wrapper = session.get_or_create_wrapper(second, ComponentKind::Element);
        let expected = JsValue::ObjectRef(wrapper.to_raw());
        assert_eq!(query_selector_all(parent, css, &dom).unwrap(), [second]);
        assert_eq!(
            QuerySelector
                .invoke(parent, &args, &mut session, &mut dom)
                .unwrap(),
            expected
        );
        assert_eq!(
            Matches
                .invoke(second, &args, &mut session, &mut dom)
                .unwrap(),
            JsValue::Bool(true)
        );
        assert_eq!(
            Closest
                .invoke(inner, &args, &mut session, &mut dom)
                .unwrap(),
            expected
        );
    }

    #[test]
    fn typed_positions_query_current_prefix_and_return_static_results() {
        use crate::child_node::{Closest, Matches};
        let (mut dom, doc) = setup_dom();
        let mut session = SessionCore::new();
        let parent = query_selector_all(doc, "#target", &dom).unwrap()[0];
        let first = query_selector_all(doc, "span", &dom).unwrap()[0];
        let child = dom.create_element_ownerless_fixture("i", Attributes::default());
        assert!(dom.append_child(first, child));
        let args = [JsValue::String("span:nth-last-of-type(1)".into())];
        let snapshot = query_selector_all(parent, "span:nth-last-of-type(1)", &dom).unwrap();
        let other = dom.create_element_ownerless_fixture("span", Attributes::default());
        for last in [first, other] {
            if last == other {
                assert!(dom.append_child(parent, other));
            }
            let wrapper = session.get_or_create_wrapper(last, ComponentKind::Element);
            let expected = JsValue::ObjectRef(wrapper.to_raw());
            assert_eq!(
                QuerySelector
                    .invoke(parent, &args, &mut session, &mut dom)
                    .unwrap(),
                expected
            );
            assert_eq!(
                query_selector_all(parent, "span:nth-last-of-type(1)", &dom).unwrap(),
                [last]
            );
            assert_eq!(
                Matches
                    .invoke(first, &args, &mut session, &mut dom)
                    .unwrap(),
                JsValue::Bool(first == last)
            );
            assert_eq!(
                Closest
                    .invoke(child, &args, &mut session, &mut dom)
                    .unwrap(),
                if first == last {
                    expected
                } else {
                    JsValue::Null
                }
            );
            assert_eq!(snapshot, [first]);
        }
        assert_eq!(
            query_selector_all(doc, "span:nth-of-type(2)", &dom).unwrap(),
            [other]
        );
    }

    #[test]
    fn query_selector_by_tag() {
        let (mut dom, doc) = setup_dom();
        let mut session = SessionCore::new();
        let handler = QuerySelector;
        let result = handler
            .invoke(
                doc,
                &[JsValue::String("span".into())],
                &mut session,
                &mut dom,
            )
            .unwrap();
        assert!(matches!(result, JsValue::ObjectRef(_)));
    }

    #[test]
    fn query_selector_by_id() {
        let (mut dom, doc) = setup_dom();
        let mut session = SessionCore::new();
        let handler = QuerySelector;
        let result = handler
            .invoke(
                doc,
                &[JsValue::String("#target".into())],
                &mut session,
                &mut dom,
            )
            .unwrap();
        assert!(matches!(result, JsValue::ObjectRef(_)));
    }

    #[test]
    fn query_selector_no_match() {
        let (mut dom, doc) = setup_dom();
        let mut session = SessionCore::new();
        let handler = QuerySelector;
        let result = handler
            .invoke(
                doc,
                &[JsValue::String("article".into())],
                &mut session,
                &mut dom,
            )
            .unwrap();
        assert_eq!(result, JsValue::Null);
    }

    #[test]
    fn query_selector_invalid_selector() {
        let (mut dom, doc) = setup_dom();
        let mut session = SessionCore::new();
        let handler = QuerySelector;
        let result = handler.invoke(
            doc,
            &[JsValue::String(">>>".into())],
            &mut session,
            &mut dom,
        );
        assert!(result.is_err());
        assert_eq!(result.unwrap_err().kind, DomApiErrorKind::SyntaxError);
    }

    #[test]
    fn query_selector_all_multiple() {
        let (dom, doc) = setup_dom();
        let matches = query_selector_all(doc, "div, p", &dom).unwrap();
        assert_eq!(matches.len(), 2);
    }

    #[test]
    fn get_element_by_id_found() {
        let (mut dom, doc) = setup_dom();
        let mut session = SessionCore::new();
        let handler = GetElementById;
        let result = handler
            .invoke(
                doc,
                &[JsValue::String("target".into())],
                &mut session,
                &mut dom,
            )
            .unwrap();
        assert!(matches!(result, JsValue::ObjectRef(_)));
    }

    #[test]
    fn get_element_by_id_not_found() {
        let (mut dom, doc) = setup_dom();
        let mut session = SessionCore::new();
        let handler = GetElementById;
        let result = handler
            .invoke(
                doc,
                &[JsValue::String("nonexistent".into())],
                &mut session,
                &mut dom,
            )
            .unwrap();
        assert_eq!(result, JsValue::Null);
    }

    #[test]
    fn create_element_returns_ref() {
        let (mut dom, doc) = setup_dom();
        let mut session = SessionCore::new();
        let handler = CreateElement;
        let result = handler
            .invoke(
                doc,
                &[JsValue::String("section".into())],
                &mut session,
                &mut dom,
            )
            .unwrap();
        assert!(matches!(result, JsValue::ObjectRef(_)));
    }

    #[test]
    fn create_text_node_returns_ref() {
        let (mut dom, doc) = setup_dom();
        let mut session = SessionCore::new();
        let handler = CreateTextNode;
        let result = handler
            .invoke(
                doc,
                &[JsValue::String("hello world".into())],
                &mut session,
                &mut dom,
            )
            .unwrap();
        assert!(matches!(result, JsValue::ObjectRef(_)));
    }

    #[test]
    fn query_selector_missing_arg() {
        let (mut dom, doc) = setup_dom();
        let mut session = SessionCore::new();
        let handler = QuerySelector;
        let result = handler.invoke(doc, &[], &mut session, &mut dom);
        assert!(result.is_err());
    }

    // --- M2: Shadow pseudo rejection in querySelector ---

    #[test]
    fn query_selector_host_rejected() {
        let (mut dom, doc) = setup_dom();
        let mut session = SessionCore::new();
        let handler = QuerySelector;
        let result = handler.invoke(
            doc,
            &[JsValue::String(":host".into())],
            &mut session,
            &mut dom,
        );
        assert!(result.is_err());
        assert_eq!(result.unwrap_err().kind, DomApiErrorKind::SyntaxError);
    }

    #[test]
    fn query_selector_slotted_rejected() {
        let (dom, doc) = setup_dom();
        let result = query_selector_all(doc, "::slotted(div)", &dom);
        assert!(result.is_err());
        assert_eq!(result.unwrap_err().kind, DomApiErrorKind::SyntaxError);
    }

    #[test]
    fn create_element_invalid_tag_name_throws_invalid_character_error() {
        // WHATWG DOM §4.5 "Interface Document" (`createElement`
        // method steps, step 1): an invalid local name throws
        // `InvalidCharacterError` — *not* `SyntaxError`, which is
        // reserved for selector / URL / CSS-OM parse failures
        // (legacy code 12 per the WebIDL error names table).  A space
        // in the tag name is the simplest invalid-name input that
        // trips `is_valid_tag_name`.
        let (mut dom, doc) = setup_dom();
        let mut session = SessionCore::new();
        let handler = CreateElement;
        let result = handler.invoke(
            doc,
            &[JsValue::String("bad tag".into())],
            &mut session,
            &mut dom,
        );
        assert!(result.is_err());
        assert_eq!(
            result.unwrap_err().kind,
            DomApiErrorKind::InvalidCharacterError
        );
    }

    // -------------------------------------------------------------------
    // createElement — CustomElementState derivation (DOM §4.9 step 6.3)
    // -------------------------------------------------------------------

    use crate::test_util::entity_of as created_entity;

    #[test]
    fn create_element_autonomous_gets_undefined_ce_state() {
        let (mut dom, doc) = setup_dom();
        let mut session = SessionCore::new();
        let r = CreateElement
            .invoke(
                doc,
                &[JsValue::String("my-x".into())],
                &mut session,
                &mut dom,
            )
            .unwrap();
        let entity = created_entity(&r, &session);
        let ce = dom
            .world()
            .get::<&elidex_custom_elements::CustomElementState>(entity)
            .expect("autonomous custom element marked at creation");
        assert_eq!(ce.state, elidex_custom_elements::CEState::Undefined);
        assert_eq!(ce.definition_name, "my-x");
    }

    #[test]
    fn create_element_plain_builtin_unmarked() {
        let (mut dom, doc) = setup_dom();
        let mut session = SessionCore::new();
        let r = CreateElement
            .invoke(
                doc,
                &[JsValue::String("div".into())],
                &mut session,
                &mut dom,
            )
            .unwrap();
        let entity = created_entity(&r, &session);
        assert!(dom
            .world()
            .get::<&elidex_custom_elements::CustomElementState>(entity)
            .is_err());
    }

    #[test]
    fn create_element_with_is_marks_customized_builtin_no_attr() {
        // The is value lands in the component only — DOM §4.5
        // createElement has no step that sets an `is` content
        // attribute (serialization compensates per HTML §13.3).
        let (mut dom, doc) = setup_dom();
        let mut session = SessionCore::new();
        let r = CreateElement
            .invoke(
                doc,
                &[
                    JsValue::String("button".into()),
                    JsValue::String("my-btn".into()),
                ],
                &mut session,
                &mut dom,
            )
            .unwrap();
        let entity = created_entity(&r, &session);
        let ce = dom
            .world()
            .get::<&elidex_custom_elements::CustomElementState>(entity)
            .expect("customized built-in marked at creation");
        assert_eq!(ce.definition_name, "my-btn");
        assert_eq!(dom.get_attribute(entity, "is"), None);
    }

    #[test]
    fn create_element_invalid_is_still_marks_undefined() {
        // Validity-free per step 6.3 — a host-side validity gate
        // filtering before the handler would turn this red.
        let (mut dom, doc) = setup_dom();
        let mut session = SessionCore::new();
        let r = CreateElement
            .invoke(
                doc,
                &[
                    JsValue::String("button".into()),
                    JsValue::String("notvalid".into()),
                ],
                &mut session,
                &mut dom,
            )
            .unwrap();
        let entity = created_entity(&r, &session);
        let ce = dom
            .world()
            .get::<&elidex_custom_elements::CustomElementState>(entity)
            .expect("non-null invalid is still marks Undefined");
        assert_eq!(ce.definition_name, "notvalid");
        assert_eq!(dom.get_attribute(entity, "is"), None);
    }

    #[test]
    fn create_element_case_folds_before_derivation() {
        // The folded local name feeds BOTH the TagType and the CE
        // derivation — `createElement('MY-EL')` must mark.
        let (mut dom, doc) = setup_dom();
        let mut session = SessionCore::new();
        let r = CreateElement
            .invoke(
                doc,
                &[JsValue::String("MY-EL".into())],
                &mut session,
                &mut dom,
            )
            .unwrap();
        let entity = created_entity(&r, &session);
        let ce = dom
            .world()
            .get::<&elidex_custom_elements::CustomElementState>(entity)
            .expect("case-folded tag marks CE state");
        assert_eq!(ce.definition_name, "my-el");
    }
}
