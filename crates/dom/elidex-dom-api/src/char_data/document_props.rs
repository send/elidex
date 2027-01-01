//! Additional `Document` property handlers.

use elidex_ecs::{Attributes, EcsDom, ElementNameQuery, Entity, Namespace};
use elidex_plugin::JsValue;
use elidex_script_session::{ComponentKind, DomApiError, DomApiHandler, SessionCore};

use crate::util::require_dom_string_arg;

// ===========================================================================
// Document property handlers
// ===========================================================================

/// `document.URL` getter — returns `"about:blank"` for now.
pub struct GetDocumentUrl;

impl DomApiHandler for GetDocumentUrl {
    fn method_name(&self) -> &str {
        "document.URL.get"
    }

    fn invoke(
        &self,
        _this: Entity,
        _args: &[JsValue],
        _session: &mut SessionCore,
        _dom: &mut EcsDom,
    ) -> Result<JsValue, DomApiError> {
        Ok(JsValue::String("about:blank".into()))
    }
}

/// `document.baseURI` getter (WHATWG DOM §4.4 Interface Node
/// `baseURI` getter, anchor `#dom-node-baseuri`).  Returns the
/// document's current base URL (cached
/// [`elidex_ecs::DocumentBaseUrl`] component maintained by
/// [`crate::BaseUrlMaintainer`]).
pub struct GetDocumentBaseURI;

impl DomApiHandler for GetDocumentBaseURI {
    fn method_name(&self) -> &str {
        "document.baseURI.get"
    }

    fn invoke(
        &self,
        this: Entity,
        _args: &[JsValue],
        _session: &mut SessionCore,
        dom: &mut EcsDom,
    ) -> Result<JsValue, DomApiError> {
        let url = crate::element::document_base::document_base_url(dom, this);
        Ok(JsValue::String(url.as_str().into()))
    }
}

/// `Node.prototype.baseURI` getter (WHATWG DOM §4.4 Interface Node).
/// Resolves to the **node document's** base URL via
/// [`EcsDom::node_document`] (a Document is its own node document); a
/// node without a node document reads `about:blank`.
pub struct GetNodeBaseURI;

impl DomApiHandler for GetNodeBaseURI {
    fn method_name(&self) -> &str {
        "node.baseURI.get"
    }

    fn invoke(
        &self,
        this: Entity,
        _args: &[JsValue],
        _session: &mut SessionCore,
        dom: &mut EcsDom,
    ) -> Result<JsValue, DomApiError> {
        let url = crate::element::document_base::node_document_base_url(dom, this);
        Ok(JsValue::String(url.as_str().into()))
    }
}

/// `document.readyState` getter.
pub struct GetReadyState;

impl DomApiHandler for GetReadyState {
    fn method_name(&self) -> &str {
        "document.readyState.get"
    }

    fn invoke(
        &self,
        this: Entity,
        _args: &[JsValue],
        _session: &mut SessionCore,
        dom: &mut EcsDom,
    ) -> Result<JsValue, DomApiError> {
        Ok(JsValue::String(
            dom.document_ready_state(this).as_str().into(),
        ))
    }
}

/// `document.compatMode` getter — returns `"CSS1Compat"` (standards mode).
pub struct GetCompatMode;

impl DomApiHandler for GetCompatMode {
    fn method_name(&self) -> &str {
        "document.compatMode.get"
    }

    fn invoke(
        &self,
        _this: Entity,
        _args: &[JsValue],
        _session: &mut SessionCore,
        _dom: &mut EcsDom,
    ) -> Result<JsValue, DomApiError> {
        Ok(JsValue::String("CSS1Compat".into()))
    }
}

/// The `characterSet` getter and its aliases `charset` and `inputEncoding` (DOM §4.5): the
/// name of the document's encoding.
pub struct GetCharacterSet;

impl DomApiHandler for GetCharacterSet {
    fn method_name(&self) -> &str {
        "document.characterSet.get"
    }

    fn invoke(
        &self,
        this: Entity,
        _args: &[JsValue],
        _session: &mut SessionCore,
        dom: &mut EcsDom,
    ) -> Result<JsValue, DomApiError> {
        Ok(JsValue::String(dom.document_encoding(this).name().into()))
    }
}

/// Find the first child of `html` that is a `<body>` or `<frameset>`
/// element, in document order. Both must be in the HTML namespace.
///
/// Shared between `GetBody::invoke` (this module) and the VM-side
/// focus-fallback walker in
/// `crates/script/elidex-js/src/vm/host/document.rs::
/// native_document_get_active_element` (currently on the
/// `#11-focus-management-hoist` deferral).  Centralising the
/// body-or-frameset match keeps the two accessors locked together —
/// PR #156 R6 drifted them once when activeElement inlined a private
/// two-pass fallback that lost document order.
///
/// **Internal integration helper.**  The visibility is `pub` only so
/// the elidex-js crate can call it; callers outside the elidex
/// workspace should not depend on it.  No semver stability — the
/// signature may change when the focus walker is fully hoisted.
#[doc(hidden)]
#[must_use]
pub fn first_body_or_frameset_child(dom: &EcsDom, html: Entity) -> Option<Entity> {
    dom.children_iter(html).find(|&child| {
        dom.matches_element_name(child, ElementNameQuery::Html("body"))
            || dom.matches_element_name(child, ElementNameQuery::Html("frameset"))
    })
}

/// `document.documentElement` getter — first Element child of the document.
pub struct GetDocumentElement;

impl DomApiHandler for GetDocumentElement {
    fn method_name(&self) -> &str {
        "document.documentElement.get"
    }

    fn invoke(
        &self,
        this: Entity,
        _args: &[JsValue],
        session: &mut SessionCore,
        dom: &mut EcsDom,
    ) -> Result<JsValue, DomApiError> {
        if let Some(child) = dom.first_element_child(this) {
            let obj_ref = session.get_or_create_wrapper(child, ComponentKind::Element);
            return Ok(JsValue::ObjectRef(obj_ref.to_raw()));
        }
        Ok(JsValue::Null)
    }
}

/// `document.head` getter — finds `<html>` child, then `<head>` child.
pub struct GetHead;

impl DomApiHandler for GetHead {
    fn method_name(&self) -> &str {
        "document.head.get"
    }

    fn invoke(
        &self,
        this: Entity,
        _args: &[JsValue],
        session: &mut SessionCore,
        dom: &mut EcsDom,
    ) -> Result<JsValue, DomApiError> {
        let Some(html) = dom.first_child_with_tag(this, "html") else {
            return Ok(JsValue::Null);
        };
        let Some(head) = dom.first_child_with_tag(html, "head") else {
            return Ok(JsValue::Null);
        };
        let obj_ref = session.get_or_create_wrapper(head, ComponentKind::Element);
        Ok(JsValue::ObjectRef(obj_ref.to_raw()))
    }
}

/// `document.body` getter — finds `<html>` child, then first `<body>` or `<frameset>` child.
pub struct GetBody;

impl DomApiHandler for GetBody {
    fn method_name(&self) -> &str {
        "document.body.get"
    }

    fn invoke(
        &self,
        this: Entity,
        _args: &[JsValue],
        session: &mut SessionCore,
        dom: &mut EcsDom,
    ) -> Result<JsValue, DomApiError> {
        let Some(html) = dom.first_child_with_tag(this, "html") else {
            return Ok(JsValue::Null);
        };
        let Some(body) = first_body_or_frameset_child(dom, html) else {
            return Ok(JsValue::Null);
        };
        let obj_ref = session.get_or_create_wrapper(body, ComponentKind::Element);
        Ok(JsValue::ObjectRef(obj_ref.to_raw()))
    }
}

/// DOM `#concept-child-text-content`: concatenate the data of Text children in tree order.
#[must_use]
pub fn child_text_content(entity: Entity, dom: &EcsDom) -> elidex_plugin::DomString {
    dom.child_text_content(entity)
}

// HTML §3.1.7 #dom-document-title. Only an SVG svg document element
// changes the search from document order to direct children.
fn document_title(dom: &EcsDom, doc: Entity, root: Entity) -> Option<Entity> {
    if dom.matches_element_name(root, ElementNameQuery::Svg("svg")) {
        return dom
            .children_iter(root)
            .find(|&e| dom.matches_element_name(e, ElementNameQuery::Svg("title")));
    }
    let mut result = None;
    dom.traverse_descendants(doc, |e| {
        result = dom
            .matches_element_name(e, ElementNameQuery::Html("title"))
            .then_some(e);
        result.is_none()
    });
    result
}

/// `document.title` getter.
pub struct GetTitle;

impl DomApiHandler for GetTitle {
    fn method_name(&self) -> &str {
        "document.title.get"
    }

    fn invoke(
        &self,
        this: Entity,
        _args: &[JsValue],
        _session: &mut SessionCore,
        dom: &mut EcsDom,
    ) -> Result<JsValue, DomApiError> {
        let Some(title_elem) = dom
            .first_element_child(this)
            .and_then(|root| document_title(dom, this, root))
        else {
            return Ok(JsValue::String(elidex_plugin::DomString::default()));
        };
        let raw = child_text_content(title_elem, dom);
        // HTML document.title strips and collapses ASCII whitespace.
        Ok(JsValue::String(raw.collapse_ascii_whitespace()))
    }
}

/// `document.title` setter (HTML §3.1.7 #dom-document-title).
pub struct SetTitle;

impl DomApiHandler for SetTitle {
    fn method_name(&self) -> &str {
        "document.title.set"
    }

    fn invoke(
        &self,
        this: Entity,
        args: &[JsValue],
        _session: &mut SessionCore,
        dom: &mut EcsDom,
    ) -> Result<JsValue, DomApiError> {
        let title_text = require_dom_string_arg(args, 0)?;

        let Some(root) = dom.first_element_child(this) else {
            return Ok(JsValue::Undefined);
        };
        let svg = dom.matches_element_name(root, ElementNameQuery::Svg("svg"));
        if !svg && dom.namespace_of(root) != Namespace::Html {
            return Ok(JsValue::Undefined);
        }
        let title_elem = if let Some(e) = document_title(dom, this, root) {
            e
        } else {
            let (parent, ns, before) = if svg {
                (root, Namespace::Svg, dom.get_first_child(root))
            } else {
                let Some(head) = dom
                    .first_child_with_tag(this, "html")
                    .and_then(|html| dom.first_child_with_tag(html, "head"))
                else {
                    return Ok(JsValue::Undefined);
                };
                (head, Namespace::Html, None)
            };
            let t = dom.create_element_ns(
                "title",
                ns,
                Attributes::default(),
                dom.node_document_for_new_nodes(this),
            );
            let ok = if let Some(first) = before {
                dom.insert_before(parent, t, first)
            } else {
                dom.append_child(parent, t)
            };
            debug_assert!(ok);
            t
        };

        // Remove existing children of <title>.
        let children: Vec<Entity> = dom.children_iter(title_elem).collect();
        for child in children {
            let ok = dom.remove_child(title_elem, child);
            debug_assert!(ok, "remove_child: child from children_iter");
        }

        // Add text node — same owner-anchoring contract as the
        // synthesised <title> above.
        if !title_text.is_empty() {
            let text_node =
                dom.create_text_with_owner(title_text, dom.node_document_for_new_nodes(this));
            let ok = dom.append_child(title_elem, text_node);
            debug_assert!(ok, "append_child: title_elem verified");
        }

        Ok(JsValue::Undefined)
    }
}

/// `document.createDocumentFragment()`.
pub struct CreateDocumentFragment;

impl DomApiHandler for CreateDocumentFragment {
    fn method_name(&self) -> &str {
        "createDocumentFragment"
    }

    fn invoke(
        &self,
        this: Entity,
        _args: &[JsValue],
        session: &mut SessionCore,
        dom: &mut EcsDom,
    ) -> Result<JsValue, DomApiError> {
        let entity = dom.create_document_fragment_with_owner(dom.node_document_for_new_nodes(this));
        let obj_ref = session.get_or_create_wrapper(entity, ComponentKind::DocumentFragment);
        Ok(JsValue::ObjectRef(obj_ref.to_raw()))
    }
}

/// `document.createComment(data)`.
pub struct CreateComment;

impl DomApiHandler for CreateComment {
    fn method_name(&self) -> &str {
        "createComment"
    }

    fn invoke(
        &self,
        this: Entity,
        args: &[JsValue],
        session: &mut SessionCore,
        dom: &mut EcsDom,
    ) -> Result<JsValue, DomApiError> {
        let data = require_dom_string_arg(args, 0)?;
        let entity = dom.create_comment_with_owner(data, dom.node_document_for_new_nodes(this));
        let obj_ref = session.get_or_create_wrapper(entity, ComponentKind::Comment);
        Ok(JsValue::ObjectRef(obj_ref.to_raw()))
    }
}
