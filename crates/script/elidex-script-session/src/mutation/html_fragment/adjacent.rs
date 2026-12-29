//! DOM §4.9 adjacent insertion positions and HTML §8.5.7 fragment insertion.
use super::{empty_record, MutationKind, MutationRecord};
use crate::{DomApiError, DomApiErrorKind};
use elidex_ecs::{EcsDom, Entity};

/// The resolved insertion site for the WHATWG DOM "insert adjacent" algorithm
/// (`#insert-adjacent`), computed read-only (no tree mutation).
pub enum AdjacentSite {
    /// `beforebegin`/`afterend` on a parent-less element: the spec returns null
    /// (a silent no-op), NOT an error.
    NoOp,
    /// Insert the node into `parent`, before `before` (`None` = append at end).
    Into {
        parent: Entity,
        before: Option<Entity>,
    },
}

/// First authored child after the anchor, or the first child at the start.
fn authored_after(dom: &EcsDom, parent: Entity, anchor: Option<Entity>) -> Option<Entity> {
    let mut previous = None;
    let mut next = None;
    dom.visit_authored_children(parent, |child| {
        if previous == anchor {
            next = Some(child);
        }
        previous = Some(child);
    });
    next
}

/// Resolve `position` against `this` into an [`AdjacentSite`] per the four
/// WHATWG "insert adjacent" cases (`#insert-adjacent`), read-only and
/// ASCII-case-insensitive. The "Otherwise" branch is a SyntaxError. `this` must
/// be an Element (an InvalidStateError otherwise — the VM/boa receiver
/// brand-checks uphold this; the guard is defense-in-depth).
pub fn resolve_adjacent_site(
    this: Entity,
    position: &str,
    dom: &EcsDom,
) -> Result<AdjacentSite, DomApiError> {
    if !dom.is_element(this) {
        return Err(DomApiError {
            kind: DomApiErrorKind::InvalidStateError,
            message: "insertAdjacent: context node must be an Element".into(),
        });
    }
    // Resolve reference positions against exposed siblings (DOM §4.8).
    Ok(match position.to_ascii_lowercase().as_str() {
        "beforebegin" => match dom.get_parent(this) {
            Some(parent) => AdjacentSite::Into {
                parent,
                before: Some(this),
            },
            None => AdjacentSite::NoOp,
        },
        "afterbegin" => AdjacentSite::Into {
            parent: this,
            before: authored_after(dom, this, None),
        },
        "beforeend" => AdjacentSite::Into {
            parent: this,
            before: None,
        },
        "afterend" => match dom.get_parent(this) {
            Some(parent) => AdjacentSite::Into {
                parent,
                before: authored_after(dom, parent, Some(this)),
            },
            None => AdjacentSite::NoOp,
        },
        _ => {
            return Err(DomApiError {
                kind: DomApiErrorKind::SyntaxError,
                message: format!(
                    "insertAdjacent: invalid position '{position}' (expected beforebegin, \
                     afterbegin, beforeend, afterend)"
                ),
            });
        }
    })
}

/// HTML §8.5.7 step 4. Only parsing uses the substitute body. The
/// insertion parent and its public siblings remain the original ones.
fn adjacent_context(dom: &mut EcsDom, parent: Entity) -> Entity {
    if !dom.is_element(parent)
        || (dom.namespace_of(parent) == elidex_ecs::Namespace::Html && dom.has_tag(parent, "html"))
    {
        // Documents use the HTML parser until #11-domparser-xml-real-parsing.
        let owner = dom.node_document_for_new_nodes(parent);
        dom.create_element_with_owner("body", elidex_ecs::Attributes::default(), owner)
    } else {
        parent
    }
}

/// HTML §8.5.7 steps 2–6. Return the single child-list record, if any.
pub fn apply_insert_adjacent_html(
    dom: &mut EcsDom,
    entity: Entity,
    position: &str,
    html: &elidex_plugin::DomString,
) -> Result<Option<MutationRecord>, DomApiError> {
    let (parent, before) = match resolve_adjacent_site(entity, position, dom)? {
        AdjacentSite::Into { parent, before }
            if dom.node_kind(parent) != Some(elidex_ecs::NodeKind::Document) =>
        {
            (parent, before)
        }
        _ => {
            return Err(DomApiError {
                kind: DomApiErrorKind::NoModificationAllowedError,
                message: "insertAdjacentHTML requires a non-Document parent for an outer position"
                    .into(),
            })
        }
    };
    let context = adjacent_context(dom, parent);
    let parsed = elidex_html_parser::parse_fragment_progressive_checked(
        html,
        context,
        dom,
        elidex_html_parser::ParseFragmentOptions::default(),
    );
    if context != parent {
        let _ = dom.destroy_entity(context);
    }
    let added_nodes = parsed.ok_or_else(|| DomApiError::syntax_error("Fragment parsing failed"))?;
    if added_nodes.is_empty() {
        return Ok(None);
    }
    // DOM §4.2.3 insert steps 3, 6–9: snapshot public siblings before insertion.
    let mut previous_sibling = None;
    let mut reached_reference = false;
    dom.visit_authored_children(parent, |child| {
        reached_reference |= Some(child) == before;
        if !reached_reference {
            previous_sibling = Some(child);
        }
    });
    let parent_was_connected = dom.is_connected(parent);
    if !dom.insert_children_before(parent, &added_nodes, before) {
        return Err(DomApiError {
            kind: DomApiErrorKind::HierarchyRequestError,
            message: "Cannot insert fragment at the requested position".into(),
        });
    }
    Ok(Some(MutationRecord {
        added_nodes,
        previous_sibling,
        next_sibling: before,
        parent_was_connected,
        ..empty_record(MutationKind::ChildList, parent)
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use elidex_ecs::Attributes;

    #[test]
    fn adjacent_svg_preserves_namespace_and_local_name() {
        let mut dom = EcsDom::new();
        let document = dom.create_document_root();
        let owner = dom.node_document_for_new_nodes(document);
        let svg = dom.create_element_ns(
            "svg",
            elidex_ecs::Namespace::Svg,
            Attributes::default(),
            owner,
        );
        let record =
            apply_insert_adjacent_html(&mut dom, svg, "beforeend", &"<linearGradient/>".into())
                .unwrap()
                .unwrap();
        let child = record.added_nodes[0];
        assert_eq!(dom.namespace_of(child), elidex_ecs::Namespace::Svg);
        assert!(dom.has_tag(child, "linearGradient"));
        assert_eq!(dom.owner_document(child), Some(document));
    }

    #[test]
    fn adjacent_body_context_has_the_document_of_the_insertion_site() {
        let mut dom = EcsDom::new();
        let document = dom.create_document_root();
        let owner = dom.node_document_for_new_nodes(document);
        let fragment = dom.create_document_fragment_with_owner(owner);
        let html = dom.create_element_with_owner("html", Attributes::default(), owner);
        for parent in [fragment, html] {
            let context = adjacent_context(&mut dom, parent);
            assert!(dom.has_tag(context, "body"));
            assert_eq!(dom.owner_document(context), Some(document));
            assert_eq!(dom.get_parent(context), None);
        }
    }
}
