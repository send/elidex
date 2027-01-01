//! Disabledness of a form control, with that of its fieldsets — legend lookup +
//! disabled-ancestry pull predicates (HTML §4.10.19.5).
//!
//! Pure read-only derivations (no `&mut EcsDom`). The push-propagation
//! system (`propagate_fieldset_disabled` / `disable_descendants`) lives in
//! `elidex-form`, which calls [`first_legend_child`] cross-crate (UP→DOWN).

use elidex_ecs::{EcsDom, ElementNameQuery, Entity};

/// Find the first `<legend>` child of a fieldset.
#[must_use]
pub fn first_legend_child(dom: &EcsDom, fieldset: Entity) -> Option<Entity> {
    let mut child = dom.get_first_child(fieldset)?;
    loop {
        if dom.matches_element_name(child, ElementNameQuery::Html("legend")) {
            return Some(child);
        }
        child = dom.get_next_sibling(child)?;
    }
}

/// Whether a form control is disabled (HTML §4.10.19.5): by its own `disabled`
/// attribute, which counts on a button, input, select or textarea, or by a
/// fieldset. Reads the attributes and the tree as they are now.
#[must_use]
pub fn is_effectively_disabled(dom: &EcsDom, control: Entity) -> bool {
    let own = dom.has_attribute(control, "disabled")
        && ["button", "input", "select", "textarea"]
            .iter()
            .any(|name| dom.matches_element_name(control, ElementNameQuery::Html(name)));
    own || is_fieldset_disabled(control, dom)
}

/// Whether a disabled fieldset disables `entity`: it is a descendant of the
/// fieldset, in the same node tree, and not of the fieldset's first `legend`
/// element child (HTML §4.10.19.5).
///
/// A valid chain of parents has each entity at most once, so the size of the
/// world ends a corrupt one.
#[must_use]
pub fn is_fieldset_disabled(entity: Entity, dom: &EcsDom) -> bool {
    let disables = |fieldset: Entity, child: Entity| {
        dom.matches_element_name(fieldset, ElementNameQuery::Html("fieldset"))
            && dom.has_attribute(fieldset, "disabled")
            // Only an entity below a legend needs the search for the first one.
            // Each such control walks the children of the fieldset up to its first legend:
            // `#11-fieldset-first-legend-scanned-per-control`.
            && !(child != entity
                && dom.matches_element_name(child, ElementNameQuery::Html("legend"))
                && first_legend_child(dom, fieldset) == Some(child))
    };
    let mut child = entity;
    std::iter::successors(dom.get_parent(entity), |&node| dom.get_parent(node))
        .take(dom.world().len() as usize)
        .take_while(|&node| !dom.is_shadow_root(node))
        .any(|ancestor| disables(ancestor, std::mem::replace(&mut child, ancestor)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use elidex_ecs::{Attributes, EcsDom, ShadowRootMode};

    #[test]
    fn first_legend_child_found() {
        let mut dom = EcsDom::new();
        let fs = dom.create_element_ownerless_fixture("fieldset", Attributes::default());
        let legend = dom.create_element_ownerless_fixture("legend", Attributes::default());
        let _ = dom.append_child(fs, legend);
        assert_eq!(first_legend_child(&dom, fs), Some(legend));
    }

    #[test]
    fn no_legend_returns_none() {
        let mut dom = EcsDom::new();
        let fs = dom.create_element_ownerless_fixture("fieldset", Attributes::default());
        let div = dom.create_element_ownerless_fixture("div", Attributes::default());
        let _ = dom.append_child(fs, div);
        assert_eq!(first_legend_child(&dom, fs), None);
    }

    fn add(dom: &mut EcsDom, parent: Entity, tag: &str) -> Entity {
        let node = dom.create_element_ownerless_fixture(tag, Attributes::default());
        assert!(dom.append_child(parent, node));
        node
    }

    fn disabled_fieldset(dom: &mut EcsDom) -> Entity {
        let mut attributes = Attributes::default();
        attributes.set("disabled", "");
        dom.create_element_ownerless_fixture("fieldset", attributes)
    }

    #[test]
    fn only_the_first_legend_exempts_and_an_outer_fieldset_still_disables() {
        let mut dom = EcsDom::new();
        let fieldset = disabled_fieldset(&mut dom);
        let first = add(&mut dom, fieldset, "legend");
        let second = add(&mut dom, fieldset, "legend");
        let wrapper = add(&mut dom, first, "div");
        let exempt = add(&mut dom, wrapper, "input");
        let disabled = add(&mut dom, second, "input");
        assert!(!is_fieldset_disabled(exempt, &dom));
        assert!(is_fieldset_disabled(disabled, &dom));
        let outer = disabled_fieldset(&mut dom);
        assert!(dom.append_child(outer, fieldset));
        assert!(is_fieldset_disabled(exempt, &dom));
    }

    /// Ancestors are those in the node tree of the control.
    #[test]
    fn a_fieldset_outside_the_node_tree_disables_nothing() {
        let mut dom = EcsDom::new();
        let fieldset = disabled_fieldset(&mut dom);
        let host = add(&mut dom, fieldset, "div");
        let root = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
        let inside = add(&mut dom, root, "input");
        assert!(is_fieldset_disabled(host, &dom));
        assert!(!is_fieldset_disabled(inside, &dom));
    }

    #[test]
    fn every_ancestor_fieldset_counts() {
        let mut dom = EcsDom::new();
        let input = dom.create_element_ownerless_fixture("input", Attributes::default());
        let mut top = input;
        for _ in 0..20_000 {
            let parent = dom.create_element_ownerless_fixture("div", Attributes::default());
            assert!(dom.append_child(parent, top));
            top = parent;
        }
        let fieldset = disabled_fieldset(&mut dom);
        assert!(dom.append_child(fieldset, top));
        assert!(is_fieldset_disabled(input, &dom));
    }

    /// An SVG `fieldset` disables nothing, and an SVG `legend` exempts nothing.
    #[test]
    fn only_html_elements_disable_and_exempt() {
        for (foreign, disabled) in [
            (None, false),
            (Some("fieldset"), false),
            (Some("legend"), true),
        ] {
            let mut dom = EcsDom::new();
            let mut attributes = Attributes::default();
            attributes.set("disabled", "");
            let fieldset = dom.create_element_ownerless_fixture("fieldset", attributes);
            let legend = dom.create_element_ownerless_fixture("legend", Attributes::default());
            let inside = dom.create_element_ownerless_fixture("input", Attributes::default());
            let outside = dom.create_element_ownerless_fixture("input", Attributes::default());
            assert!(dom.append_child(fieldset, legend));
            assert!(dom.append_child(legend, inside));
            assert!(dom.append_child(fieldset, outside));
            let element = match foreign {
                Some("fieldset") => Some(fieldset),
                Some(_) => Some(legend),
                None => None,
            };
            if let Some(element) = element {
                let world = dom.world_mut();
                world
                    .insert_one(element, elidex_ecs::Namespace::Svg)
                    .unwrap();
            }
            assert_eq!(is_fieldset_disabled(inside, &dom), disabled, "{foreign:?}");
            let expected = foreign != Some("fieldset");
            assert_eq!(is_fieldset_disabled(outside, &dom), expected, "{foreign:?}");
        }
    }
}
