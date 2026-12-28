//! Range content manipulation methods (WHATWG DOM §5.6 "Interface Range").

use elidex_ecs::{EcsDom, Entity, NodeKind, TextContent};
use elidex_plugin::DomString;
use elidex_script_session::{
    apply_append_child, apply_insert_before, apply_remove_child, apply_replace_data, DomApiError,
    DomApiErrorKind, MutationRecord,
};

use super::containment::{
    boundary_after_removal, contained_roots, contained_text_nodes, is_text_node, resolve,
};
use super::{LiveRangeRef, Range};

impl Range {
    /// DOM §5.6 Range stringifier. Resolve both exposed boundary paths
    /// before collecting partial and fully contained text in tree order.
    #[must_use]
    pub fn to_string(&self, dom: &EcsDom) -> DomString {
        let Some(resolved) = resolve(self.into(), dom) else {
            return DomString::default();
        };
        let (start, from) = resolved.bounds.start;
        let (end, to) = resolved.bounds.end;
        // DOM §5.6 stringifier steps 2–5. Cuts may split a surrogate pair.
        if start == end && is_text_node(start, dom) {
            return dom
                .world()
                .get::<&TextContent>(start)
                .ok()
                .and_then(|text| text.0.slice(from..to))
                .unwrap_or_default();
        }
        let mut units = Vec::new();
        if is_text_node(start, dom) {
            if let Ok(text) = dom.world().get::<&TextContent>(start) {
                units.extend(text.0.units().skip(from));
            }
        }
        for node in contained_text_nodes(&resolved, dom) {
            if let Ok(text) = dom.world().get::<&TextContent>(node) {
                units.extend(text.0.units());
            }
        }
        if is_text_node(end, dom) {
            if let Ok(text) = dom.world().get::<&TextContent>(end) {
                units.extend(text.0.units().take(to));
            }
        }
        DomString::from_units(units)
    }

    /// Surround the range contents with a new parent node.
    ///
    /// The VM reports `NotSupportedError` until the DOM §5.6 `surroundContents`
    /// algorithm is implemented (`#11-range-full-impl`).
    pub fn surround_contents(&mut self, _dom: &mut EcsDom, _new_parent: Entity) -> Option<()> {
        None
    }

    /// HTML §8.5.8 `createContextualFragment()` obtains a trusted input string
    /// and options. Steps 3–6 choose the context element. A null context, or an
    /// HTML-namespace `html` element in an HTML document, selects a new HTML
    /// `body` element. Step 7 returns the fragment parsing result.
    /// The VM reports NotSupportedError until implemented (`#11-range-full-impl`).
    #[must_use]
    pub fn create_contextual_fragment(&self, _markup: &str, _dom: &mut EcsDom) -> Option<Entity> {
        None
    }
}

pub(super) fn invalid_range() -> DomApiError {
    DomApiError {
        kind: DomApiErrorKind::InvalidStateError,
        message: "Range boundaries do not describe an ordered tree interval".into(),
    }
}

fn invalid_insertion() -> DomApiError {
    DomApiError {
        kind: DomApiErrorKind::HierarchyRequestError,
        message: "Cannot insert this node at the range start".into(),
    }
}

/// Delete a UTF-16 interval (DOM §5.6 deleteContents).
fn splice(
    dom: &mut EcsDom,
    node: Entity,
    from: usize,
    to: Option<usize>,
) -> Option<MutationRecord> {
    let old = crate::char_data::get_char_data(node, dom).ok()?;
    let end = to.unwrap_or(old.len());
    apply_replace_data(dom, node, from, end - from, &DomString::default(), old)
}

impl LiveRangeRef {
    /// DOM §5.6 deleteContents. An invalid engine interval is a no-op.
    pub fn delete_contents(&self, dom: &mut EcsDom) -> Vec<MutationRecord> {
        let mut records = Vec::new();
        let Some(range) = self.read(dom) else {
            return records;
        };
        if range.collapsed() {
            return records;
        }
        let Some(resolved) = resolve((&range).into(), dom) else {
            return records;
        };
        let (start, from) = resolved.bounds.start;
        let (end, to) = resolved.bounds.end;
        // Step 3: replace data itself adjusts the registered boundaries.
        if start == end
            && matches!(
                dom.node_kind(start),
                Some(
                    NodeKind::Text
                        | NodeKind::CdataSection
                        | NodeKind::Comment
                        | NodeKind::ProcessingInstruction
                )
            )
        {
            records.extend(splice(dom, start, from, Some(to)));
            return records;
        }
        // Steps 4–8: publish the collapse before the bridge sees a mutation.
        let roots = contained_roots(&resolved);
        let (node, offset) = boundary_after_removal(&resolved);
        self.set_start_and_end(node, offset);
        // Steps 9–11.
        records.extend(splice(dom, start, from, None));
        for &child in roots {
            if let Some(parent) = dom.get_parent(child) {
                records.extend(apply_remove_child(dom, parent, child));
            }
        }
        records.extend(splice(dom, end, 0, Some(to)));
        records
    }

    /// DOM §5.6 insert a node into a live range.
    ///
    /// # Errors
    /// Rejects a missing registration or an invalid insertion point.
    pub fn insert_node(
        &self,
        dom: &mut EcsDom,
        node: Entity,
    ) -> Result<Vec<MutationRecord>, DomApiError> {
        let range = self.read(dom).ok_or_else(invalid_range)?;
        let start = range.start_container;
        let offset = range.start_offset;
        if start == node
            || matches!(
                dom.node_kind(start),
                Some(NodeKind::Comment | NodeKind::ProcessingInstruction)
            )
        {
            return Err(invalid_insertion());
        }
        let text = is_text_node(start, dom);
        let parent = if text {
            dom.get_parent(start).ok_or_else(invalid_insertion)?
        } else {
            start
        };
        // Check the destination before splitting Text or removing a source
        // node. The unchecked child snapshot also represents a missing
        // relation as an empty list, which cannot prove a valid append gap.
        let mut reference = {
            let children = dom.admit_child_list(parent).ok_or_else(invalid_insertion)?;
            if text {
                if !children.contains(&start) {
                    return Err(invalid_insertion());
                }
                Some(start)
            } else {
                children.get(offset).copied()
            }
        };
        // Step 6 precedes splitting, including the session's shadow-root refusal.
        crate::child_node::ensure_pre_insertion_validity(parent, node, reference, dom)?;
        if dom.is_shadow_root(node) {
            return Err(invalid_insertion());
        }
        let mut records = Vec::new();
        if text {
            let (tail, split) =
                crate::char_data::split_text::split_text_at_offset(start, offset, dom)
                    .map_err(|_| invalid_range())?;
            reference = Some(tail);
            records = split;
        }
        // Steps 8–9 apply even when the move restores the same child order.
        if reference == Some(node) {
            reference = dom.next_exposed_sibling(node);
        }
        if let Some(source) = dom.get_parent(node) {
            records.push(apply_remove_child(dom, source, node).ok_or_else(invalid_insertion)?);
        }
        // Steps 10–11 use the post-removal position and pre-insertion width.
        let children = dom.child_list_uncapped(parent);
        let index = match reference {
            Some(child) => children
                .iter()
                .position(|&n| n == child)
                .ok_or_else(invalid_range)?,
            None => children.len(),
        };
        let width = if dom.node_kind(node) == Some(NodeKind::DocumentFragment) {
            dom.child_list_uncapped(node).len()
        } else {
            1
        };
        let inserted = match reference {
            Some(child) => apply_insert_before(dom, parent, node, child),
            None => apply_append_child(dom, parent, node),
        };
        if inserted.is_empty() && width != 0 {
            return Err(invalid_insertion());
        }
        records.extend(inserted);
        // Step 13 tests the live range after insertion.
        if self.read(dom).is_some_and(|r| r.collapsed()) {
            self.set_end(parent, index + width);
        }
        Ok(records)
    }
}
