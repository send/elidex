//! The DOM getter delegates to [`EcsDom::is_contenteditable`], which also
//! supplies the inherited editing state for CSS :read-write and :read-only.

use elidex_ecs::{EcsDom, Entity};

/// Resolve `isContentEditable` for `entity` (HTML §6.8.1).
///
/// The walker checks the element and its ancestors for a `contenteditable`
/// attribute. It recognizes the empty string, `true` and `plaintext-only` as
/// editable, matching keywords ASCII case-insensitively. An explicit `false`
/// stops the walk. Invalid and missing values inherit from the parent.
/// The walk returns false if it finds no explicit state.
///
/// Defect (#11-ancestor-walk-depth-cap-default): after checking the element,
/// the walker visits at most [`elidex_ecs::MAX_ANCESTOR_DEPTH`] parent edges. It returns
/// `false` if it exhausts that limit before reaching an editable ancestor.
/// HTML §6.8.1 applies inheritance at every depth.
#[must_use]
pub fn is_content_editable(dom: &EcsDom, entity: Entity) -> bool {
    dom.is_contenteditable(entity)
}

#[cfg(test)]
mod tests {
    use super::*;
    use elidex_ecs::{Attributes, EcsDom, MAX_ANCESTOR_DEPTH};

    fn dom_with_chain(states: &[Option<&str>]) -> (EcsDom, Vec<Entity>) {
        // Build a parent → ... → leaf chain, with each entry assigning
        // the contenteditable attribute (or none).  Returns the chain
        // entities root-first.
        let mut dom = EcsDom::new();
        let entities: Vec<Entity> = states
            .iter()
            .map(|state| {
                let mut attrs = Attributes::default();
                if let Some(value) = state {
                    attrs.set("contenteditable", *value);
                }
                dom.create_element_ownerless_fixture("div", attrs)
            })
            .collect();
        // Leaf first: an insertion walks up to the root, so linking a deep
        // chain root first costs the square of its depth.
        for link in entities.windows(2).rev() {
            assert!(dom.append_child(link[0], link[1]));
        }
        (dom, entities)
    }

    #[test]
    fn no_attribute_anywhere_returns_false() {
        let (dom, entities) = dom_with_chain(&[None, None, None]);
        let leaf = *entities.last().unwrap();
        assert!(!is_content_editable(&dom, leaf));
    }

    #[test]
    fn explicit_true_on_self_returns_true() {
        let (dom, entities) = dom_with_chain(&[None, Some("true")]);
        let leaf = *entities.last().unwrap();
        assert!(is_content_editable(&dom, leaf));
    }

    #[test]
    fn explicit_false_on_self_returns_false_even_with_true_ancestor() {
        let (dom, entities) = dom_with_chain(&[Some("true"), Some("false")]);
        let leaf = *entities.last().unwrap();
        assert!(!is_content_editable(&dom, leaf));
    }

    #[test]
    fn ancestor_true_inherits_when_self_unset() {
        let (dom, entities) = dom_with_chain(&[Some("true"), None, None]);
        let leaf = *entities.last().unwrap();
        assert!(is_content_editable(&dom, leaf));
    }

    #[test]
    fn plaintext_only_treated_as_editable() {
        let (dom, entities) = dom_with_chain(&[Some("plaintext-only")]);
        let leaf = *entities.last().unwrap();
        assert!(is_content_editable(&dom, leaf));
    }

    #[test]
    fn empty_string_treated_as_editable() {
        // HTML enumerated attribute: empty string maps to the canonical
        // (non-default) state.
        let (dom, entities) = dom_with_chain(&[Some("")]);
        let leaf = *entities.last().unwrap();
        assert!(is_content_editable(&dom, leaf));
    }

    #[test]
    fn case_insensitive_match() {
        let (dom, entities) = dom_with_chain(&[Some("TRUE")]);
        let leaf = *entities.last().unwrap();
        assert!(is_content_editable(&dom, leaf));
    }

    #[test]
    fn invalid_keywords_inherit_the_nearest_explicit_state() {
        let (dom, nodes) = dom_with_chain(&[
            Some("true"),
            Some("bogus"),
            None,
            Some("FALSE"),
            Some(" true "),
        ]);
        assert!(is_content_editable(&dom, nodes[1]));
        assert!(is_content_editable(&dom, nodes[2]));
        assert!(!is_content_editable(&dom, nodes[4]));
    }

    #[test]
    fn caps_walk_at_max_ancestor_depth() {
        // HTML §6.8.1 makes this leaf editable through its editable root at
        // any depth. The root is one edge beyond the walk limit, so the
        // assertion records the cap's defect (#11-ancestor-walk-depth-cap-default).
        let chain_len = MAX_ANCESTOR_DEPTH + 2;
        let mut states: Vec<Option<&str>> = Vec::with_capacity(chain_len);
        states.push(Some("true"));
        for _ in 1..chain_len {
            states.push(None);
        }
        let (dom, entities) = dom_with_chain(&states);
        let leaf = *entities.last().unwrap();
        assert!(!is_content_editable(&dom, leaf));
    }

    #[test]
    fn reaches_ancestor_exactly_at_max_ancestor_depth() {
        // Boundary companion: an ancestor at exactly `MAX_ANCESTOR_DEPTH`
        // parent-edges from the entity IS reachable (the cap bounds
        // ancestor parent-edges walked, not total entities visited).
        // Mirrors the sibling `is_option_disabled` convention.
        let chain_len = MAX_ANCESTOR_DEPTH + 1;
        let mut states: Vec<Option<&str>> = Vec::with_capacity(chain_len);
        states.push(Some("true"));
        for _ in 1..chain_len {
            states.push(None);
        }
        let (dom, entities) = dom_with_chain(&states);
        let leaf = *entities.last().unwrap();
        assert!(is_content_editable(&dom, leaf));
    }
}
