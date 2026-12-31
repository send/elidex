//! HTML §4.10.10 — the option element's disabledness.

use elidex_ecs::{EcsDom, Entity, MAX_ANCESTOR_DEPTH};

/// HTML §4.10.10: an option's own disabled attribute wins. Otherwise,
/// the first HTML optgroup decides even if enabled. An intervening HTML
/// select, hr, datalist or option ends the search with false.
/// The depth cap can miss a more distant disabled optgroup
/// (`#11-capped-walker-deep-element-processing`).
#[must_use]
pub fn is_option_disabled(dom: &EcsDom, entity: Entity) -> bool {
    if !dom.matches_element_name(entity, elidex_ecs::ElementNameQuery::Html("option")) {
        return false;
    }
    if dom.has_attribute(entity, "disabled") {
        return true;
    }
    let mut current = dom.get_parent(entity);
    for _ in 0..MAX_ANCESTOR_DEPTH {
        let Some(ancestor) = current else { break };
        if dom.is_shadow_root(ancestor) {
            break;
        }
        if dom.is_html_namespace(ancestor) {
            let decision = dom.with_element_name(ancestor, |_, tag| match tag {
                "select" | "hr" | "datalist" | "option" => Some(false),
                "optgroup" => Some(dom.has_attribute(ancestor, "disabled")),
                _ => None,
            });
            if let Some(Some(disabled)) = decision {
                return disabled;
            }
        }
        current = dom.get_parent(ancestor);
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use elidex_ecs::Attributes;

    #[test]
    fn via_own_attribute() {
        let mut dom = EcsDom::new();
        let mut attrs = Attributes::default();
        attrs.set("disabled", "");
        let opt = dom.create_element_ownerless_fixture("option", attrs);
        assert!(is_option_disabled(&dom, opt));
    }

    #[test]
    fn via_optgroup_ancestor() {
        let mut dom = EcsDom::new();
        let mut grp_attrs = Attributes::default();
        grp_attrs.set("disabled", "");
        let grp = dom.create_element_ownerless_fixture("optgroup", grp_attrs);
        let opt = dom.create_element_ownerless_fixture("option", Attributes::default());
        assert!(dom.append_child(grp, opt));
        assert!(is_option_disabled(&dom, opt));
    }

    #[test]
    fn returns_false_when_neither_set() {
        let mut dom = EcsDom::new();
        let grp = dom.create_element_ownerless_fixture("optgroup", Attributes::default());
        let opt = dom.create_element_ownerless_fixture("option", Attributes::default());
        assert!(dom.append_child(grp, opt));
        assert!(!is_option_disabled(&dom, opt));
    }

    #[test]
    fn returns_false_for_non_option_tag() {
        // Defensive tag gate: a `<div disabled>` (or any non-option)
        // must not be reported as option-disabled even when the
        // attribute matches.
        let mut dom = EcsDom::new();
        let mut attrs = Attributes::default();
        attrs.set("disabled", "");
        let div = dom.create_element_ownerless_fixture("div", attrs);
        assert!(!is_option_disabled(&dom, div));
    }

    #[test]
    fn stops_at_enclosing_select() {
        // A `disabled` attribute on the enclosing `<select>` must NOT
        // propagate to options — that's a `<fieldset>`-style concern.
        let mut dom = EcsDom::new();
        let mut sel_attrs = Attributes::default();
        sel_attrs.set("disabled", "");
        let sel = dom.create_element_ownerless_fixture("select", sel_attrs);
        let opt = dom.create_element_ownerless_fixture("option", Attributes::default());
        assert!(dom.append_child(sel, opt));
        assert!(!is_option_disabled(&dom, opt));
    }

    #[test]
    fn first_html_boundary_stops_disabled_optgroup_inheritance() {
        for tag in ["optgroup", "select", "hr", "datalist", "option"] {
            let mut dom = EcsDom::new();
            let outer = dom.create_element_ownerless_fixture("optgroup", Attributes::default());
            dom.set_attribute(outer, "disabled", "");
            let boundary = dom.create_element_ownerless_fixture(tag, Attributes::default());
            let opt = dom.create_element_ownerless_fixture("option", Attributes::default());
            assert!(dom.append_child(outer, boundary));
            assert!(dom.append_child(boundary, opt));
            assert!(!is_option_disabled(&dom, opt), "{tag}");
            dom.set_attribute(opt, "disabled", "");
            assert!(is_option_disabled(&dom, opt), "{tag}");
        }
    }

    #[test]
    fn shadow_host_ancestors_do_not_disable_option() {
        let mut dom = EcsDom::new();
        let outer = dom.create_element_ownerless_fixture("optgroup", Attributes::default());
        dom.set_attribute(outer, "disabled", "");
        let host = dom.create_element_ownerless_fixture("div", Attributes::default());
        assert!(dom.append_child(outer, host));
        let shadow = dom
            .attach_shadow(host, elidex_ecs::ShadowRootMode::Open)
            .unwrap();
        let opt = dom.create_element_ownerless_fixture("option", Attributes::default());
        assert!(dom.append_child(shadow, opt));
        assert!(!is_option_disabled(&dom, opt));
    }

    #[test]
    fn nested_wrapper_with_disabled_optgroup_disables() {
        // `<select><optgroup disabled><div><option>...` — JS-driven
        // mutation can introduce arbitrary wrappers; the walker must
        // still climb past them and find the disabled optgroup.
        let mut dom = EcsDom::new();
        let sel = dom.create_element_ownerless_fixture("select", Attributes::default());
        let mut grp_attrs = Attributes::default();
        grp_attrs.set("disabled", "");
        let grp = dom.create_element_ownerless_fixture("optgroup", grp_attrs);
        let wrapper = dom.create_element_ownerless_fixture("div", Attributes::default());
        let opt = dom.create_element_ownerless_fixture("option", Attributes::default());
        assert!(dom.append_child(sel, grp));
        assert!(dom.append_child(grp, wrapper));
        assert!(dom.append_child(wrapper, opt));
        assert!(is_option_disabled(&dom, opt));
    }
}
