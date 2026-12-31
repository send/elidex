//! Disabledness of a form control, with that of its fieldsets — legend lookup +
//! disabled-ancestry pull predicates (HTML §4.10.19.5).
//!
//! Pure read-only derivations (no `&mut EcsDom`). The push-propagation
//! system (`propagate_fieldset_disabled` / `disable_descendants`) lives in
//! `elidex-form`, which calls [`first_legend_child`] cross-crate (UP→DOWN).

use elidex_ecs::{EcsDom, ElementNameQuery, Entity, MAX_ANCESTOR_DEPTH};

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

/// Check if an entity is inside the first legend of a fieldset.
#[must_use]
pub fn is_in_first_legend(dom: &EcsDom, entity: Entity, first_legend: Entity) -> bool {
    let mut current = Some(entity);
    for _ in 0..MAX_ANCESTOR_DEPTH {
        let Some(e) = current else { return false };
        if e == first_legend {
            return true;
        }
        current = dom.get_parent(e);
    }
    false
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

/// Check if an entity is inside a disabled `<fieldset>` ancestor.
///
/// Per HTML §4.10.19.5, a form control is disabled if it is a descendant of a
/// disabled `<fieldset>` element AND is not a descendant of that fieldset's
/// first `<legend>` child.
#[must_use]
pub fn is_fieldset_disabled(entity: Entity, dom: &EcsDom) -> bool {
    let mut current = dom.get_parent(entity);
    for _ in 0..MAX_ANCESTOR_DEPTH {
        let Some(ancestor) = current else {
            return false;
        };
        let is_disabled_fieldset = dom
            .matches_element_name(ancestor, ElementNameQuery::Html("fieldset"))
            && dom.has_attribute(ancestor, "disabled");
        if is_disabled_fieldset {
            // Check first-legend exemption: if the entity is inside the first
            // <legend> child of this fieldset, it is NOT disabled.
            let first_legend = first_legend_child(dom, ancestor);
            if let Some(legend) = first_legend {
                if is_in_first_legend(dom, entity, legend) {
                    // Exempt — but keep walking; an outer fieldset may still disable it.
                    current = dom.get_parent(ancestor);
                    continue;
                }
            }
            return true;
        }
        current = dom.get_parent(ancestor);
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use elidex_ecs::{Attributes, EcsDom};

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

    #[test]
    fn is_in_first_legend_true() {
        let mut dom = EcsDom::new();
        let legend = dom.create_element_ownerless_fixture("legend", Attributes::default());
        let input = dom.create_element_ownerless_fixture("input", Attributes::default());
        let _ = dom.append_child(legend, input);
        assert!(is_in_first_legend(&dom, input, legend));
    }

    #[test]
    fn is_in_first_legend_false() {
        let mut dom = EcsDom::new();
        let legend = dom.create_element_ownerless_fixture("legend", Attributes::default());
        let other = dom.create_element_ownerless_fixture("div", Attributes::default());
        assert!(!is_in_first_legend(&dom, other, legend));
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
