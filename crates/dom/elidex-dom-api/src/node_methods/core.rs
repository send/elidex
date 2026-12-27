//! Core Node interface methods: contains, compareDocumentPosition, normalize,
//! isConnected, getRootNode, ownerDocument, isSameNode, isEqualNode.
//!
//! `compareDocumentPosition` and `isEqualNode` are marshalling-only
//! delegates over [`elidex_ecs::EcsDom::compare_document_position`] /
//! [`elidex_ecs::EcsDom::nodes_equal`].  Algorithmic concerns
//! (bitmask construction, Attr-vs-Attr handling, light-tree
//! traversal, deep equality) live in `elidex-ecs` per the CLAUDE.md
//! Layering mandate.

use elidex_ecs::{EcsDom, Entity, NodeKind, TextContent};
use elidex_plugin::JsValue;
use elidex_script_session::{ComponentKind, DomApiError, DomApiHandler, JsObjectRef, SessionCore};

use super::{find_root, find_root_non_composed, resolve_optional_entity};
use crate::util::{not_found_error, require_object_ref_arg};

// ---------------------------------------------------------------------------
// 1. Contains
// ---------------------------------------------------------------------------

/// `node.contains(other)` — check if this node contains the argument node.
pub struct Contains;

impl DomApiHandler for Contains {
    fn method_name(&self) -> &str {
        "contains"
    }

    fn invoke(
        &self,
        this: Entity,
        args: &[JsValue],
        session: &mut SessionCore,
        dom: &mut EcsDom,
    ) -> Result<JsValue, DomApiError> {
        let target = resolve_optional_entity(args, 0, session)?;
        let Some(target) = target else {
            return Ok(JsValue::Bool(false));
        };
        Ok(JsValue::Bool(dom.is_ancestor_or_self(this, target)))
    }
}

// ---------------------------------------------------------------------------
// 2. CompareDocumentPosition
// ---------------------------------------------------------------------------

/// `node.compareDocumentPosition(other)` — returns a WHATWG DOM §4.4
/// bitmask describing `other`'s position relative to `this`.
///
/// Marshalling-only: delegates to
/// [`elidex_ecs::EcsDom::compare_document_position`] for the actual
/// algorithm (bitmask, Attr-substitute-ownerElement, light-tree
/// traversal, disconnected entity-bits ordering).
pub struct CompareDocumentPosition;

impl DomApiHandler for CompareDocumentPosition {
    fn method_name(&self) -> &str {
        "compareDocumentPosition"
    }

    fn invoke(
        &self,
        this: Entity,
        args: &[JsValue],
        session: &mut SessionCore,
        dom: &mut EcsDom,
    ) -> Result<JsValue, DomApiError> {
        let other_ref = require_object_ref_arg(args, 0)?;
        let (other, _) = session
            .identity_map()
            .get(JsObjectRef::from_raw(other_ref))
            .ok_or_else(|| not_found_error("other node not found"))?;
        Ok(JsValue::Number(f64::from(
            dom.compare_document_position(this, other),
        )))
    }
}

// ---------------------------------------------------------------------------
// 4. Normalize
// ---------------------------------------------------------------------------

/// `node.normalize()` — merge adjacent text nodes, remove empty text nodes.
pub struct Normalize;

impl Normalize {
    pub(crate) fn normalize_entity(entity: Entity, dom: &mut EcsDom) {
        let mut current = dom.get_first_child(entity);
        while let Some(child) = current {
            current = dom.get_next_sibling(child);
            match dom.node_kind(child) {
                Some(NodeKind::Text) => {
                    current = Self::normalize_run(dom, entity, child, current);
                }
                Some(NodeKind::Element | NodeKind::DocumentFragment) => {
                    Self::normalize_entity(child, dom);
                }
                _ => {}
            }
        }
    }

    // DOM §4.4 normalize() steps 1–5. Prepare every append under
    // shared borrows before even an empty sibling can trigger dispatch.
    fn normalize_run(
        dom: &mut EcsDom,
        parent: Entity,
        first: Entity,
        mut current: Option<Entity>,
    ) -> Option<Entity> {
        let survivor = dom.world().get::<&TextContent>(first).ok();
        let Some(survivor) = survivor.filter(|t| !t.0.is_empty()) else {
            Self::remove_text(dom, parent, first);
            return current;
        };
        let mut appends = Vec::new();
        let mut units = Vec::new();
        let mut cuts = Vec::new();
        while let Some(child) = current {
            if dom.node_kind(child) != Some(NodeKind::Text) {
                break;
            }
            current = dom.get_next_sibling(child);
            let text = dom.world().get::<&TextContent>(child).ok();
            if let Some(text) = text.filter(|t| !t.0.is_empty()) {
                if units.is_empty() {
                    // Avoid copying a lone survivor, even with empty followers.
                    units.extend(survivor.0.units());
                } else {
                    cuts.push(units.len());
                }
                appends.push((child, units.len()));
                units.extend(text.0.units());
            }
        }
        drop(survivor);

        // Validate the whole run before mutating it. Each nonempty follower
        // gets exactly one value, including the final owned string.
        let prefixes = if appends.is_empty() {
            Vec::new()
        } else {
            let Some(values) = elidex_plugin::DomString::prefixes(units, &cuts)
                .filter(|values| values.len() == appends.len())
            else {
                // Leave the run intact if preparation failed.
                return current;
            };
            values
        };
        let mut pending = appends.into_iter().zip(prefixes).peekable();
        // The remaining siblings stay linked until their own removal.
        // Walk to the saved boundary, including empty nodes between appends.
        let mut next = dom.get_next_sibling(first);
        while let Some(child) = next.filter(|&id| Some(id) != current) {
            next = dom.get_next_sibling(child);
            if let Some(((_, length), prefix)) = pending.next_if(|((id, _), _)| *id == child) {
                let index = dom.index_in_parent(child);
                // Step 5. The survivor still holds the previous value here
                // for future observer capture (#11-normalize-mutation-records).
                let _ = dom.set_text_data(first, prefix);
                // Steps 6–9 migrate both endpoints before step 10 detaches
                // the child. Removal adjusts later parent offsets once.
                dom.fire_normalize_merge(child, first, length, Some(parent), index);
            }
            Self::remove_text(dom, parent, child);
        }
        current
    }

    fn remove_text(dom: &mut EcsDom, parent: Entity, child: Entity) {
        let ok = dom.remove_child(parent, child);
        debug_assert!(ok, "remove_child: child from get_first_child walk");
        dom.rev_version_preserving_assignment(parent);
    }
}

impl DomApiHandler for Normalize {
    fn method_name(&self) -> &str {
        "normalize"
    }

    fn invoke(
        &self,
        this: Entity,
        _args: &[JsValue],
        _session: &mut SessionCore,
        dom: &mut EcsDom,
    ) -> Result<JsValue, DomApiError> {
        Self::normalize_entity(this, dom);
        Ok(JsValue::Undefined)
    }
}

// ---------------------------------------------------------------------------
// 5. IsConnected
// ---------------------------------------------------------------------------

/// DOM §4.4 `node.isConnected` tests whether the shadow-including root is a Document.
pub struct IsConnected;

impl DomApiHandler for IsConnected {
    fn method_name(&self) -> &str {
        "isConnected.get"
    }

    fn invoke(
        &self,
        this: Entity,
        _args: &[JsValue],
        _session: &mut SessionCore,
        dom: &mut EcsDom,
    ) -> Result<JsValue, DomApiError> {
        let root = find_root(this, dom);
        let is_doc = dom.node_kind(root) == Some(NodeKind::Document);
        Ok(JsValue::Bool(is_doc))
    }
}

// ---------------------------------------------------------------------------
// 6. GetRootNode
// ---------------------------------------------------------------------------

/// `node.getRootNode(options?)` — return the root node.
pub struct GetRootNode;

impl DomApiHandler for GetRootNode {
    fn method_name(&self) -> &str {
        "getRootNode"
    }

    fn invoke(
        &self,
        this: Entity,
        args: &[JsValue],
        session: &mut SessionCore,
        dom: &mut EcsDom,
    ) -> Result<JsValue, DomApiError> {
        let composed = matches!(args.first(), Some(JsValue::Bool(true)));

        let root = if composed {
            find_root(this, dom)
        } else {
            find_root_non_composed(this, dom)
        };

        // Unreachable: `this` passed the node brand check and `link_node` asserts
        // every tree child carries a `NodeKind`, so the climbed root has one.
        let Some(nk) = dom.node_kind(root) else {
            return Err(DomApiError {
                kind: elidex_script_session::DomApiErrorKind::NotFoundError,
                message: "getRootNode: root is not a live node".into(),
            });
        };
        let kind = ComponentKind::from_node_kind(nk);
        let obj_ref = session.get_or_create_wrapper(root, kind);
        Ok(JsValue::ObjectRef(obj_ref.to_raw()))
    }
}

// ---------------------------------------------------------------------------
// 10. OwnerDocument
// ---------------------------------------------------------------------------

/// `node.ownerDocument` getter (WHATWG DOM §4.4, `#dom-node-ownerdocument`):
/// null for a Document, else this's node document
/// ([`EcsDom::owner_document`], which reads [`EcsDom::node_document`]). A node
/// without a node document (its document destroyed, or created ownerless:
/// a fragment parse whose context has none, or creation on behalf of a
/// non-node source) reads null; nothing is
/// derived from the tree position or the bound document.
pub struct OwnerDocument;

impl DomApiHandler for OwnerDocument {
    fn method_name(&self) -> &str {
        "ownerDocument.get"
    }

    fn invoke(
        &self,
        this: Entity,
        _args: &[JsValue],
        session: &mut SessionCore,
        dom: &mut EcsDom,
    ) -> Result<JsValue, DomApiError> {
        let doc = dom.owner_document(this);
        match doc {
            Some(d) => {
                let obj_ref = session.get_or_create_wrapper(d, ComponentKind::Document);
                Ok(JsValue::ObjectRef(obj_ref.to_raw()))
            }
            None => Ok(JsValue::Null),
        }
    }
}

// ---------------------------------------------------------------------------
// 11. IsSameNode
// ---------------------------------------------------------------------------

/// `node.isSameNode(other)` — identity comparison.
pub struct IsSameNode;

impl DomApiHandler for IsSameNode {
    fn method_name(&self) -> &str {
        "isSameNode"
    }

    fn invoke(
        &self,
        this: Entity,
        args: &[JsValue],
        session: &mut SessionCore,
        dom: &mut EcsDom,
    ) -> Result<JsValue, DomApiError> {
        let other = resolve_optional_entity(args, 0, session)?;
        let _ = dom;
        match other {
            None => Ok(JsValue::Bool(false)),
            Some(other_entity) => Ok(JsValue::Bool(this == other_entity)),
        }
    }
}

// ---------------------------------------------------------------------------
// 12. IsEqualNode
// ---------------------------------------------------------------------------

/// `node.isEqualNode(other)` — deep structural equality.
///
/// Marshalling-only: delegates to [`elidex_ecs::EcsDom::nodes_equal`]
/// for the iterative-stack equality walk + per-NodeKind payload
/// comparison.
pub struct IsEqualNode;

impl DomApiHandler for IsEqualNode {
    fn method_name(&self) -> &str {
        "isEqualNode"
    }

    fn invoke(
        &self,
        this: Entity,
        args: &[JsValue],
        session: &mut SessionCore,
        dom: &mut EcsDom,
    ) -> Result<JsValue, DomApiError> {
        let other = resolve_optional_entity(args, 0, session)?;
        Ok(JsValue::Bool(
            other.is_some_and(|b| dom.nodes_equal(this, b)),
        ))
    }
}
