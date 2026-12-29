//! Core Node interface methods: contains, compareDocumentPosition, normalize,
//! isConnected, getRootNode, ownerDocument, isSameNode, isEqualNode.
//!
//! For tree nodes, position and equality are marshalling-only
//! delegates over [`elidex_ecs::EcsDom::compare_document_position`] /
//! [`elidex_ecs::EcsDom::nodes_equal`].  Algorithmic concerns
//! (bitmask construction, light-tree
//! traversal, deep equality) live in `elidex-ecs` per the CLAUDE.md
//! Layering mandate.

use elidex_ecs::{EcsDom, Entity, NodeKind, TextContent};
use elidex_plugin::{DomString, JsValue};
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
/// algorithm (bitmask, light-tree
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

struct NormalizeFrame {
    parent: Entity,
    children: std::vec::IntoIter<Entity>,
    previous: Option<Entity>,
}

impl NormalizeFrame {
    fn new(dom: &EcsDom, parent: Entity) -> Self {
        let mut children = Vec::new();
        dom.visit_authored_children(parent, |child| children.push(child));
        Self {
            parent,
            children: children.into_iter(),
            previous: None,
        }
    }

    fn remove_text(&self, dom: &mut EcsDom, session: &mut SessionCore, child: Entity) -> bool {
        let Some(mut record) = elidex_script_session::apply_remove_child(dom, self.parent, child)
        else {
            return false;
        };
        // DOM §4.2.3 remove steps 5–6 and 16. Use authored neighbors
        // after earlier removals, excluding generated Text until BX-3.
        record.previous_sibling = self.previous;
        record.next_sibling = self.children.as_slice().first().copied();
        session.push_notify_record(record);
        dom.rev_version_preserving_assignment(self.parent);
        true
    }

    // DOM §4.4 normalize() steps 1–5. Prepare the run before dispatch.
    fn normalize_run(&mut self, dom: &mut EcsDom, session: &mut SessionCore, first: Entity) {
        let survivor = dom.world().get::<&TextContent>(first).ok();
        let Some(survivor) = survivor.filter(|t| !t.0.is_empty()) else {
            let removed = self.remove_text(dom, session, first);
            debug_assert!(removed, "empty Text from authored snapshot");
            if !removed {
                self.previous = Some(first);
            }
            return;
        };
        self.previous = Some(first);
        let current = self.children.as_slice();
        let mut appends = Vec::new();
        let mut units = Vec::new();
        let mut cuts = Vec::new();
        let count = current
            .iter()
            .take_while(|&&child| dom.node_kind(child) == Some(NodeKind::Text))
            .count();
        let followers = &current[..count];
        for &child in followers {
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
                self.skip_retained(count);
                return;
            };
            values
        };
        let mut pending = appends.into_iter().zip(prefixes).peekable();
        for remaining in (0..count).rev() {
            let child = self.children.next().expect("counted follower");
            if let Some(((_, length), prefix)) = pending.next_if(|((id, _), _)| *id == child) {
                let index = dom.index_in_parent(child);
                // Step 5, DOM §4.10 replace data step 4. Move the old
                // payload into the session before migrating live ranges.
                let Some((old, _)) = dom.swap_text_data(first, prefix) else {
                    debug_assert!(false, "survivor lost its Text payload");
                    self.previous = Some(child);
                    self.skip_retained(remaining);
                    return;
                };
                session
                    .push_notify_record(elidex_script_session::character_data_record(first, old));
                dom.fire_normalize_merge(child, first, length, Some(self.parent), index);
            }
            // Step 1 for an empty follower, step 10 after an append.
            if !self.remove_text(dom, session, child) {
                debug_assert!(false, "Text follower from authored snapshot");
                self.previous = Some(child);
                self.skip_retained(remaining);
                return;
            }
        }
    }

    fn skip_retained(&mut self, count: usize) {
        if count > 0 {
            self.previous = self.children.nth(count - 1);
        }
    }
}

impl Normalize {
    fn normalize_entity(entity: Entity, session: &mut SessionCore, dom: &mut EcsDom) {
        // DOM §4.4 visits descendants in tree order. Keep pending siblings
        // on the heap so depth is independent of the native stack.
        let mut stack = vec![NormalizeFrame::new(dom, entity)];
        while let Some(frame) = stack.last_mut() {
            let Some(child) = frame.children.next() else {
                stack.pop();
                continue;
            };
            match dom.node_kind(child) {
                Some(NodeKind::Text) => frame.normalize_run(dom, session, child),
                Some(NodeKind::Element | NodeKind::DocumentFragment) => {
                    frame.previous = Some(child);
                    stack.push(NormalizeFrame::new(dom, child));
                }
                _ => frame.previous = Some(child),
            }
        }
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
        session: &mut SessionCore,
        dom: &mut EcsDom,
    ) -> Result<JsValue, DomApiError> {
        Self::normalize_entity(this, session, dom);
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

/// DOM §4.4 inputs when either node is an attribute. Keys are stable
/// within a caller and distinguish detached attributes without entities.
pub enum NodeInput {
    /// A node in the ECS.
    Tree { key: u32, entity: Entity },
    /// Attribute data in the current namespace-free model.
    Attribute {
        key: u32,
        owner: Option<Entity>,
        name: DomString,
        /// Only equality requires the attribute value.
        value: Option<DomString>,
    },
}

impl NodeInput {
    fn key(&self) -> u32 {
        match self {
            Self::Tree { key, .. } | Self::Attribute { key, .. } => *key,
        }
    }

    fn location(&self) -> Option<(Entity, Option<&DomString>)> {
        match self {
            Self::Tree { entity, .. } => Some((*entity, None)),
            Self::Attribute { owner, name, .. } => owner.map(|e| (e, Some(name))),
        }
    }
}

impl IsSameNode {
    /// DOM §4.4. Attribute identity is independent of its value.
    #[must_use]
    pub fn with_attributes(this: &NodeInput, other: Option<&NodeInput>) -> bool {
        other.is_some_and(|node| this.key() == node.key())
    }
}

impl Contains {
    /// DOM §4.4. An attribute has no ancestors or descendants except itself inclusively.
    #[must_use]
    pub fn with_attributes(this: &NodeInput, other: Option<&NodeInput>) -> bool {
        IsSameNode::with_attributes(this, other)
    }
}

impl IsEqualNode {
    /// DOM §4.4. Compare local name and value in the absence of namespaces.
    #[must_use]
    pub fn with_attributes(this: &NodeInput, other: Option<&NodeInput>) -> bool {
        matches!((this, other), (
            NodeInput::Attribute {name: a, value: Some(x), ..},
            Some(NodeInput::Attribute {name: b, value: Some(y), ..})
        ) if a == b && x == y)
    }
}

impl CompareDocumentPosition {
    /// DOM §4.4 steps 1–10. Substitute owners before comparing tree order.
    #[must_use]
    pub fn with_attributes(dom: Option<&EcsDom>, this: &NodeInput, other: &NodeInput) -> u32 {
        use elidex_ecs::{
            DOCUMENT_POSITION_DISCONNECTED, DOCUMENT_POSITION_FOLLOWING,
            DOCUMENT_POSITION_IMPLEMENTATION_SPECIFIC, DOCUMENT_POSITION_PRECEDING,
        };
        if IsSameNode::with_attributes(this, Some(other)) {
            return 0;
        }
        if let (Some(dom), Some((a, left)), Some((b, right))) =
            (dom, this.location(), other.location())
        {
            if let Some(order) = compare_with_attributes(dom, a, left, b, right) {
                return order;
            }
        }
        DOCUMENT_POSITION_DISCONNECTED
            | DOCUMENT_POSITION_IMPLEMENTATION_SPECIFIC
            | if this.key() < other.key() {
                DOCUMENT_POSITION_FOLLOWING
            } else {
                DOCUMENT_POSITION_PRECEDING
            }
    }
}

/// DOM §4.4 steps 4–10 for distinct nodes with known locations.
fn compare_with_attributes(
    dom: &EcsDom,
    this: Entity,
    this_attr: Option<&DomString>,
    other: Entity,
    other_attr: Option<&DomString>,
) -> Option<u32> {
    use elidex_ecs::{
        Attributes, DOCUMENT_POSITION_CONTAINED_BY as BY, DOCUMENT_POSITION_CONTAINS as HAS,
        DOCUMENT_POSITION_FOLLOWING as AFTER, DOCUMENT_POSITION_IMPLEMENTATION_SPECIFIC as IMPL,
        DOCUMENT_POSITION_PRECEDING as BEFORE,
    };
    if this == other {
        return match (this_attr, other_attr) {
            (Some(a), Some(b)) => {
                dom.world()
                    .get::<&Attributes>(this)
                    .ok()?
                    .iter()
                    .find_map(|(name, _)| {
                        if name == b {
                            Some(IMPL | BEFORE)
                        } else if name == a {
                            Some(IMPL | AFTER)
                        } else {
                            None
                        }
                    })
            }
            (Some(_), None) => Some(HAS | BEFORE),
            (None, Some(_)) => Some(BY | AFTER),
            (None, None) => Some(0),
        };
    }
    let mut position = dom.compare_document_position(this, other);
    if this_attr.is_some() {
        position &= !BY;
    }
    if other_attr.is_some() {
        position &= !HAS;
    }
    Some(position)
}

#[cfg(test)]
mod normalize_failure {
    use super::*;
    use elidex_ecs::Attributes;

    #[test]
    fn normalize_failed_removal_keeps_parent_version_and_session() {
        let mut dom = EcsDom::new();
        let parent = dom.create_element_ownerless_fixture("p", Attributes::default());
        let outside = dom.create_text_ownerless_fixture("");
        let mut session = SessionCore::new();
        let frame = NormalizeFrame::new(&dom, parent);
        let version = dom.inclusive_descendants_version(parent);
        assert!(!frame.remove_text(&mut dom, &mut session, outside));
        assert_eq!(dom.inclusive_descendants_version(parent), version);
        assert!(dom.get_parent(outside).is_none());
        assert!(session.take_notify_records().is_empty());
    }
}
