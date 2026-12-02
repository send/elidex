//! Additional `Document` property handlers.

use elidex_ecs::{Attributes, EcsDom, Entity, PseudoElementMarker, TagType, TextContent};
use elidex_plugin::JsValue;
use elidex_script_session::{ComponentKind, DomApiError, DomApiHandler, SessionCore};

use crate::util::require_string_arg;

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
        _this: Entity,
        _args: &[JsValue],
        session: &mut SessionCore,
        _dom: &mut EcsDom,
    ) -> Result<JsValue, DomApiError> {
        Ok(JsValue::String(
            session.document_ready_state.as_str().into(),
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

/// `document.characterSet` getter — returns `"UTF-8"`.
pub struct GetCharacterSet;

impl DomApiHandler for GetCharacterSet {
    fn method_name(&self) -> &str {
        "document.characterSet.get"
    }

    fn invoke(
        &self,
        _this: Entity,
        _args: &[JsValue],
        _session: &mut SessionCore,
        _dom: &mut EcsDom,
    ) -> Result<JsValue, DomApiError> {
        Ok(JsValue::String("UTF-8".into()))
    }
}

/// Find the first child element of `parent` whose tag matches
/// `tag_name` ASCII case-insensitively.  Mirrors
/// [`EcsDom::first_child_with_tag`] — HTML elements are identified
/// by their localName per WHATWG, but `TagType` stores the raw
/// (parser- or API-supplied) tag string which may not yet be
/// normalised, so accessor lookups must compare without regard to
/// case.
fn find_child_element(dom: &EcsDom, parent: Entity, tag_name: &str) -> Option<Entity> {
    dom.first_child_with_tag(parent, tag_name)
}

/// Find the first child of `html` that is a `<body>` or `<frameset>`
/// element, in document order, ASCII case-insensitively.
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
    dom.children_iter(html).find(|child| {
        dom.world()
            .get::<&TagType>(*child)
            .is_ok_and(|t| t.0.eq_ignore_ascii_case("body") || t.0.eq_ignore_ascii_case("frameset"))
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
        for child in dom.children_iter(this) {
            if dom.world().get::<&TagType>(child).is_ok() {
                let obj_ref = session.get_or_create_wrapper(child, ComponentKind::Element);
                return Ok(JsValue::ObjectRef(obj_ref.to_raw()));
            }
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
        let Some(html) = find_child_element(dom, this, "html") else {
            return Ok(JsValue::Null);
        };
        let Some(head) = find_child_element(dom, html, "head") else {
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
        let Some(html) = find_child_element(dom, this, "html") else {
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
pub fn child_text_content(entity: Entity, dom: &EcsDom) -> String {
    let mut result = String::new();
    for child in dom.child_list_uncapped(entity) {
        if dom.world().get::<&PseudoElementMarker>(child).is_ok() {
            continue;
        }
        if let Ok(tc) = dom.world().get::<&TextContent>(child) {
            result.push_str(&tc.0);
        }
    }
    result
}

/// `document.title` getter — finds `<title>` in `<head>`, strips and collapses whitespace.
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
        let Some(html) = find_child_element(dom, this, "html") else {
            return Ok(JsValue::String(String::new()));
        };
        let Some(head) = find_child_element(dom, html, "head") else {
            return Ok(JsValue::String(String::new()));
        };
        let Some(title_elem) = find_child_element(dom, head, "title") else {
            return Ok(JsValue::String(String::new()));
        };

        let raw = child_text_content(title_elem, dom);
        // WHATWG HTML §dom-document-title: "strip and collapse ASCII
        // whitespace" — only U+0009 / U+000A / U+000C / U+000D /
        // U+0020 collapse to a single SPACE.  Rust's `split_whitespace`
        // would also collapse NBSP / ideographic space / other Unicode
        // whitespace, which mangles localized titles (`is_ascii_whitespace`
        // matches the spec set exactly).
        let collapsed: String = raw
            .split(|c: char| c.is_ascii_whitespace())
            .filter(|seg| !seg.is_empty())
            .collect::<Vec<_>>()
            .join(" ");
        Ok(JsValue::String(collapsed))
    }
}

/// `document.title` setter — finds or creates `<title>` in `<head>`, sets text content.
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
        let title_text = require_string_arg(args, 0)?;

        let Some(html) = find_child_element(dom, this, "html") else {
            return Ok(JsValue::Undefined);
        };
        let Some(head) = find_child_element(dom, html, "head") else {
            return Ok(JsValue::Undefined);
        };

        let title_elem = if let Some(e) = find_child_element(dom, head, "title") {
            e
        } else {
            // Anchor the new <title> to the receiver Document (WHATWG
            // DOM §4.4 "node document") so a setter call on a cloned
            // doc puts the synthesised element under the clone, not
            // the bound document.
            let t = dom.create_element_with_owner(
                "title",
                Attributes::default(),
                dom.node_document_for_new_nodes(this),
            );
            let ok = dom.append_child(head, t);
            debug_assert!(ok, "append_child: head verified");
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
                dom.create_text_with_owner(&title_text, dom.node_document_for_new_nodes(this));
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
        let data = require_string_arg(args, 0)?;
        let entity = dom.create_comment_with_owner(&data, dom.node_document_for_new_nodes(this));
        let obj_ref = session.get_or_create_wrapper(entity, ComponentKind::Comment);
        Ok(JsValue::ObjectRef(obj_ref.to_raw()))
    }
}
