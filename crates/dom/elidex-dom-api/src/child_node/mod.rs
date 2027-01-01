//! ChildNode/ParentNode mixin handlers, pre-insertion validation, and Element
//! selector methods (`matches`, `closest`).
//!
//! Implements WHATWG DOM Living Standard:
//! - `ChildNode` mixin (before, after, remove, replaceWith)
//! - `ParentNode` mixin (prepend, append, replaceChildren)
//! - Element selector methods (matches, closest)
//! - Pre-insertion validation (WHATWG DOM §4.2.3 Mutation algorithms)

mod mutations;
mod selectors;

pub(crate) use mutations::{destroy_temp_fragment, FragmentContents};

pub use mutations::{
    After, Append, Before, ChildNodeRemove, Prepend, ReplaceChildren, ReplaceWith,
};
pub use selectors::{Closest, Matches};

use elidex_ecs::{EcsDom, Entity, NodeKind};
use elidex_plugin::JsValue;
use elidex_script_session::{
    apply_insertion, DomApiError, DomApiErrorKind, JsObjectRef, SessionCore,
};

use crate::util::not_found_error;

// ---------------------------------------------------------------------------
// Pre-insertion validation (WHATWG DOM §4.2.3 Mutation algorithms)
// ---------------------------------------------------------------------------

/// Hierarchy request error helper.
fn hierarchy_error(message: &str) -> DomApiError {
    DomApiError {
        kind: DomApiErrorKind::HierarchyRequestError,
        message: message.into(),
    }
}

/// Validate parent node kind (step 1 shared by pre-insertion and replace).
pub fn validate_parent_kind(kind: Option<NodeKind>) -> Result<NodeKind, DomApiError> {
    match kind {
        Some(kind @ (NodeKind::Document | NodeKind::DocumentFragment | NodeKind::Element)) => {
            Ok(kind)
        }
        _ => Err(hierarchy_error(
            "parent must be Document, DocumentFragment, or Element",
        )),
    }
}

/// DOM §4.8. The internal host edge is not a node-tree parent edge.
fn tree_parent(dom: &EcsDom, child: Entity) -> Option<Entity> {
    if dom.is_shadow_root(child) {
        None
    } else {
        dom.get_parent(child)
    }
}

/// DOM §4.2.3 pre-remove step 1, before the storage operation.
pub(crate) fn ensure_pre_remove_validity(
    parent: Entity,
    child: Entity,
    dom: &EcsDom,
) -> Result<(), DomApiError> {
    validate_pre_remove(tree_parent(dom, child) == Some(parent))
}

/// Shared with the VM's Attr receiver, which can never have children.
pub fn validate_pre_remove(is_child: bool) -> Result<(), DomApiError> {
    if is_child {
        Ok(())
    } else {
        Err(not_found_error("child is not a child of this element"))
    }
}

/// Validate node type (step 4 shared by pre-insertion and replace).
fn validate_node_type(node: Entity, dom: &EcsDom) -> Result<NodeKind, DomApiError> {
    match dom.node_kind(node) {
        Some(
            kind @ (NodeKind::DocumentFragment
            | NodeKind::DocumentType
            | NodeKind::Element
            | NodeKind::Text
            | NodeKind::ProcessingInstruction
            | NodeKind::Comment
            | NodeKind::CdataSection),
        ) => Ok(kind),
        _ => Err(hierarchy_error("node type not allowed for insertion")),
    }
}

/// Validate `DocumentType` and `Text` placement (step 5.1 doctype, step 6 Text; shared).
fn validate_doctype_and_text(
    parent_kind: NodeKind,
    node_kind: NodeKind,
) -> Result<(), DomApiError> {
    if node_kind == NodeKind::DocumentType && parent_kind != NodeKind::Document {
        return Err(hierarchy_error(
            "DocumentType can only be a child of a Document",
        ));
    }
    // WHATWG DOM §4.2.3 ensure pre-insert validity step 6 (node is a Text node;
    // CDATASection is a Text node — §4.11 #exclusive-text-node).
    if parent_kind == NodeKind::Document
        && matches!(node_kind, NodeKind::Text | NodeKind::CdataSection)
    {
        return Err(hierarchy_error("cannot insert Text node under Document"));
    }
    Ok(())
}

/// Check if a doctype child follows `child` in parent's child list.
fn has_doctype_following(_parent: Entity, child: Option<Entity>, dom: &EcsDom) -> bool {
    let Some(ref_child) = child else {
        return false;
    };
    let mut cursor = dom.get_next_sibling(ref_child);
    while let Some(sib) = cursor {
        if dom.is_document_type(sib) {
            return true;
        }
        cursor = dom.get_next_sibling(sib);
    }
    false
}

/// DOM §4.2.3, pre-insertion validity. Stop at the first disqualifying
/// child. Only a malformed sibling cycle can outlast the entity count.
fn document_children(parent: Entity, dom: &EcsDom) -> impl Iterator<Item = Entity> + '_ {
    std::iter::successors(dom.first_exposed_child(parent), move |&child| {
        dom.next_exposed_sibling(child)
    })
    .take(dom.world().len() as usize)
}

/// Check if an element child precedes `child` in parent's child list.
fn has_element_preceding(parent: Entity, child: Option<Entity>, dom: &EcsDom) -> bool {
    let Some(ref_child) = child else {
        // No reference child — check if any element exists among parent's children.
        return document_children(parent, dom).any(|c| dom.is_element(c));
    };
    let mut cursor = dom.get_prev_sibling(ref_child);
    while let Some(sib) = cursor {
        if dom.is_element(sib) {
            return true;
        }
        cursor = dom.get_prev_sibling(sib);
    }
    false
}

/// DOM §4.2.3: the reference child and childrenToExclude go together.
/// Ordinary insertion excludes nothing, even when moving an existing child.
#[derive(Clone, Copy)]
enum Insertion {
    Before(Option<Entity>),
    Replace(Entity),
    ReplaceChildren,
}

impl Insertion {
    fn reference(self) -> Option<Entity> {
        match self {
            Self::Before(child) => child,
            Self::Replace(child) => Some(child),
            Self::ReplaceChildren => None,
        }
    }
}

/// DOM §4.2.3 ensure pre-insert validity, steps 7–11.
fn validate_document_element_constraint(
    parent: Entity,
    node: Entity,
    node_kind: NodeKind,
    insertion: Insertion,
    dom: &EcsDom,
) -> Result<(), DomApiError> {
    // Step 8 checks the incoming fragment even if every old child is excluded.
    if node_kind == NodeKind::DocumentFragment {
        let mut has_element = false;
        for child in dom.children(node) {
            match dom.node_kind(child) {
                Some(NodeKind::Text | NodeKind::CdataSection) => {
                    return Err(hierarchy_error(
                        "DocumentFragment has Text child nodes; cannot insert under Document",
                    ));
                }
                Some(NodeKind::Element) if has_element => {
                    return Err(hierarchy_error(
                        "DocumentFragment has more than one element child for Document parent",
                    ));
                }
                Some(NodeKind::Element) => has_element = true,
                _ => {}
            }
        }
        if !has_element {
            return Ok(());
        }
    }

    // replaceChildren step 2 supplies null and all of the parent's children.
    // No existing child can violate step 9 or 11 in that case.
    let excluded = match insertion {
        Insertion::ReplaceChildren => return Ok(()),
        Insertion::Replace(child) => Some(child),
        Insertion::Before(_) => None,
    };
    let child = insertion.reference();
    match node_kind {
        NodeKind::Element | NodeKind::DocumentFragment => {
            if document_children(parent, dom).any(|c| Some(c) != excluded && dom.is_element(c)) {
                return Err(hierarchy_error("Document already has an element child"));
            }
            if (child != excluded && child.is_some_and(|c| dom.is_document_type(c)))
                || has_doctype_following(parent, child, dom)
            {
                return Err(hierarchy_error(
                    "cannot insert Element before a DocumentType",
                ));
            }
        }
        NodeKind::DocumentType => {
            if document_children(parent, dom)
                .any(|c| Some(c) != excluded && dom.is_document_type(c))
            {
                return Err(hierarchy_error("Document already has a DocumentType child"));
            }
            if has_element_preceding(parent, child, dom) {
                return Err(hierarchy_error(
                    "cannot insert DocumentType after an Element",
                ));
            }
        }
        _ => {}
    }
    Ok(())
}

/// Validate that a pre-insertion operation is permitted per WHATWG DOM §4.2.3.
pub(crate) fn ensure_pre_insertion_validity(
    parent: Entity,
    node: Entity,
    child: Option<Entity>,
    dom: &EcsDom,
) -> Result<(), DomApiError> {
    ensure_validity(parent, node, Insertion::Before(child), dom)
}

fn ensure_validity(
    parent: Entity,
    node: Entity,
    insertion: Insertion,
    dom: &EcsDom,
) -> Result<(), DomApiError> {
    let child = insertion.reference();
    let parent_kind = validate_parent_kind(dom.node_kind(parent))?;

    // Step 2: node must not be a host-including inclusive ancestor of parent.
    if dom.is_host_including_ancestor_or_self(node, parent) {
        return Err(hierarchy_error(
            "node is an ancestor of parent (would create cycle)",
        ));
    }

    // Step 3: child must be a child of parent.
    if let Some(ref_child) = child {
        if tree_parent(dom, ref_child) != Some(parent) {
            return Err(not_found_error("reference child is not a child of parent"));
        }
    }

    let node_kind = validate_node_type(node, dom)?;
    validate_doctype_and_text(parent_kind, node_kind)?;

    // Steps 7–11: Document parent element constraints.
    if parent_kind == NodeKind::Document {
        validate_document_element_constraint(parent, node, node_kind, insertion, dom)?;
    }

    Ok(())
}

// ---------------------------------------------------------------------------
// Node conversion helpers
// ---------------------------------------------------------------------------

/// Convert `JsValue` arguments into entities.
///
/// - `String` values are converted to new text nodes, created in `this`'s
///   node document (WHATWG DOM §4.2.6 *convert nodes into a node* step 1:
///   "a new Text node whose data is node and node document is document").
/// - `ObjectRef` values are resolved via the session identity map.
/// - `Null` and `Undefined` values are skipped.
pub(crate) fn collect_nodes(
    this: Entity,
    args: &[JsValue],
    session: &mut SessionCore,
    dom: &mut EcsDom,
) -> Result<Vec<Entity>, DomApiError> {
    let owner = dom.node_document_for_new_nodes(this);
    let mut entities = Vec::with_capacity(args.len());
    for arg in args {
        match arg {
            JsValue::String(s) => {
                let text_node = dom.create_text_with_owner(s.clone(), owner);
                entities.push(text_node);
            }
            JsValue::ObjectRef(id) => {
                let (entity, _) = session
                    .identity_map()
                    .get(JsObjectRef::from_raw(*id))
                    .ok_or_else(|| not_found_error("node not found in identity map"))?;
                // A ShadowRoot is bound to its host by the immovable host edge (§4.8)
                // and is not a movable node. Reject it HERE — before `convert_nodes_into_node`
                // wraps the variadic args via the raw, non-expanding `EcsDom::append_child`,
                // which would reparent the shadow root into the temporary fragment and on
                // into the destination (the `apply_*` ShadowRoot guard only sees the temp
                // fragment, not its shadow-root child). `collect_nodes` is the shared
                // engine-independent resolution point for every ChildNode/ParentNode mixin
                // arg (VM + boa + wasm), so the rejection covers all runtimes. (Codex PR393 R6.)
                if dom.is_shadow_root(entity) {
                    return Err(hierarchy_error(
                        "a ShadowRoot cannot be inserted into the light DOM",
                    ));
                }
                entities.push(entity);
            }
            JsValue::Null | JsValue::Undefined => {}
            other => {
                // Coerce other primitives to string (matching DOMString IDL).
                let text_node = dom.create_text_with_owner(other.to_string(), owner);
                entities.push(text_node);
            }
        }
    }
    Ok(entities)
}

/// If there is a single node, return it directly. If multiple, wrap them in a
/// `DocumentFragment` and return that.
///
/// **Side effects**: When multiple nodes are provided, all are reparented under
/// a newly created `DocumentFragment`. Callers must compute any position-dependent
/// anchors (e.g., `viable_prev_sibling`) before conversion, then resolve the
/// insertion position in the resulting tree.
///
/// Returns `(entity, is_temp)` where `is_temp` is true if a temporary
/// `DocumentFragment` was created.
///
/// For the multi-node (wrapper) case, each arg is appended to the temp fragment per
/// WHATWG DOM §4.2.6 step 4 ("append node to fragment" = the DOM mutation "append" =
/// a §4.2.3 insert into the wrapper). The wrapper is transient/unobserved so its
/// destination records are irrelevant, BUT the spec also queues unsuppressed **source**
/// records the observer DOES see — an already-parented arg's §4.5 adopt source-parent
/// removal, and a `DocumentFragment` arg's §4.2.3 step-4.2 fragment record — so those
/// are pushed to `session` here (captured by the insertion operation).
/// (The single-node case returns the arg directly and lets `apply_*` produce its
/// records, so no source push is needed there.)
pub(crate) fn convert_nodes_into_node(
    this: Entity,
    nodes: Vec<Entity>,
    session: &mut SessionCore,
    dom: &mut EcsDom,
) -> Result<(Entity, bool), DomApiError> {
    if nodes.len() == 1 {
        return Ok((nodes[0], false));
    }
    // §4.2.6 *convert nodes into a node* step 3: a new DocumentFragment whose
    // node document is `this`'s node document.
    let owner = dom.node_document_for_new_nodes(this);
    let fragment = dom.create_document_fragment_with_owner(owner);
    for node in nodes {
        // DOM §4.2.6 conversion step 4 appends to this fragment. Each caller
        // validates the resulting node against its eventual parent afterwards.
        if let Err(error) = ensure_pre_insertion_validity(fragment, node, None, dom) {
            destroy_temp_fragment(dom, fragment, FragmentContents::UserNodes);
            return Err(error);
        }
        let (complete, records) = apply_insertion(dom, fragment, node, None);
        for record in records {
            if record.target != fragment {
                session.push_notify_record(record);
            }
        }
        if !complete {
            return Err(hierarchy_error("could not move argument into the fragment"));
        }
    }
    Ok((fragment, true))
}

/// Walk next siblings of `entity`, skipping any in `exclude`. Returns the first
/// sibling not in the exclude list, or `None`.
pub(crate) fn viable_next_sibling(
    entity: Entity,
    exclude: &[Entity],
    dom: &EcsDom,
) -> Option<Entity> {
    // Walk the **exposed** sibling chain (`next_exposed_sibling` skips internal
    // `ShadowRoot` entities, §4.8) so a shadow host's shadow root can never become a
    // reference child — otherwise it would leak into `MutationRecord.nextSibling`,
    // which the Node accessors hide from `firstChild`/`nextSibling`. (Codex PR393 R2.)
    let mut current = dom.next_exposed_sibling(entity);
    while let Some(sibling) = current {
        if !exclude.contains(&sibling) {
            return Some(sibling);
        }
        current = dom.next_exposed_sibling(sibling);
    }
    None
}

/// Walk previous siblings of `entity`, skipping any in `exclude` (and internal
/// `ShadowRoot` entities — see [`viable_next_sibling`]). Returns the first viable
/// exposed sibling, or `None`.
pub(crate) fn viable_prev_sibling(
    entity: Entity,
    exclude: &[Entity],
    dom: &EcsDom,
) -> Option<Entity> {
    let mut current = dom.prev_exposed_sibling(entity);
    while let Some(sibling) = current {
        if !exclude.contains(&sibling) {
            return Some(sibling);
        }
        current = dom.prev_exposed_sibling(sibling);
    }
    None
}

/// Validate that a replace operation is permitted per WHATWG DOM §4.2.3.
pub(crate) fn ensure_replace_validity(
    parent: Entity,
    node: Entity,
    child: Entity,
    dom: &EcsDom,
) -> Result<(), DomApiError> {
    ensure_validity(parent, node, Insertion::Replace(child), dom)
}

#[cfg(test)]
#[allow(unused_must_use)] // Test setup calls dom.append_child() etc. without checking return values
mod tests;
