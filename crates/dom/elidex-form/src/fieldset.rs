//! Fieldset disabled propagation to descendant form controls (the push
//! system).
//!
//! The pull predicates (`first_legend_child` / `is_in_first_legend` /
//! `is_fieldset_disabled`) live in `elidex-form-core`; this module calls
//! [`first_legend_child`] cross-crate (UP→DOWN, sound: `elidex-form`
//! depends on `elidex-form-core`).

use elidex_ecs::{Attributes, EcsDom, ElementNameQuery, ElementState, Entity, MAX_ANCESTOR_DEPTH};

use crate::{first_legend_child, FormControlState};

/// Propagate `<fieldset disabled>` to descendant form controls.
///
/// Per HTML §4.10.19.5, controls inside a disabled fieldset are disabled,
/// except those inside the first `<legend>` child.
pub fn propagate_fieldset_disabled(dom: &mut EcsDom) {
    let fieldsets: Vec<Entity> = dom
        .world()
        .query::<(Entity, &Attributes)>()
        .iter()
        .filter(|(_, attributes)| attributes.contains("disabled"))
        .map(|(entity, _)| entity)
        .filter(|&entity| dom.matches_element_name(entity, ElementNameQuery::Html("fieldset")))
        .collect();

    for fs_entity in fieldsets {
        let first_legend = first_legend_child(dom, fs_entity);
        disable_descendants(dom, fs_entity, first_legend, 0);
    }
}

fn disable_descendants(
    dom: &mut EcsDom,
    entity: Entity,
    first_legend: Option<Entity>,
    depth: usize,
) {
    if depth > MAX_ANCESTOR_DEPTH {
        return;
    }
    let children: Vec<Entity> = {
        let mut v = Vec::new();
        let mut child = dom.get_first_child(entity);
        while let Some(c) = child {
            v.push(c);
            child = dom.get_next_sibling(c);
        }
        v
    };

    for child in children {
        // Skip the first legend and its descendants.
        if first_legend == Some(child) {
            continue;
        }
        // If the child is a form control, disable it.
        let has_fcs = dom.world().get::<&FormControlState>(child).is_ok();
        if has_fcs {
            if let Ok(mut fcs) = dom.world_mut().get::<&mut FormControlState>(child) {
                fcs.disabled = true;
            }
            if let Ok(mut es) = dom.world_mut().get::<&mut ElementState>(child) {
                es.insert(ElementState::DISABLED);
            }
        }
        disable_descendants(dom, child, None, depth + 1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use elidex_ecs::{Attributes, EcsDom};

    #[test]
    fn fieldset_disables_descendants() {
        let mut dom = EcsDom::new();
        let mut fs_attrs = Attributes::default();
        fs_attrs.set("disabled", "");
        let fs = dom.create_element_ownerless_fixture("fieldset", fs_attrs);
        let input = dom.create_element_ownerless_fixture("input", Attributes::default());
        let fcs = FormControlState::from_element("input", &Attributes::default()).unwrap();
        let _ = dom.world_mut().insert_one(input, fcs);
        let _ = dom.world_mut().insert_one(input, ElementState::default());
        let _ = dom.append_child(fs, input);

        propagate_fieldset_disabled(&mut dom);

        assert!(
            dom.world()
                .get::<&FormControlState>(input)
                .unwrap()
                .disabled
        );
        assert!(dom
            .world()
            .get::<&ElementState>(input)
            .unwrap()
            .contains(ElementState::DISABLED));
    }

    #[test]
    fn first_legend_exempted() {
        let mut dom = EcsDom::new();
        let mut fs_attrs = Attributes::default();
        fs_attrs.set("disabled", "");
        let fs = dom.create_element_ownerless_fixture("fieldset", fs_attrs);
        let legend = dom.create_element_ownerless_fixture("legend", Attributes::default());
        let input_in_legend = dom.create_element_ownerless_fixture("input", Attributes::default());
        let fcs = FormControlState::from_element("input", &Attributes::default()).unwrap();
        let _ = dom.world_mut().insert_one(input_in_legend, fcs);
        let _ = dom
            .world_mut()
            .insert_one(input_in_legend, ElementState::default());
        let _ = dom.append_child(legend, input_in_legend);
        let _ = dom.append_child(fs, legend);

        let input_outside = dom.create_element_ownerless_fixture("input", Attributes::default());
        let fcs2 = FormControlState::from_element("input", &Attributes::default()).unwrap();
        let _ = dom.world_mut().insert_one(input_outside, fcs2);
        let _ = dom
            .world_mut()
            .insert_one(input_outside, ElementState::default());
        let _ = dom.append_child(fs, input_outside);

        propagate_fieldset_disabled(&mut dom);

        // Input in legend should NOT be disabled.
        assert!(
            !dom.world()
                .get::<&FormControlState>(input_in_legend)
                .unwrap()
                .disabled
        );
        // Input outside legend should be disabled.
        assert!(
            dom.world()
                .get::<&FormControlState>(input_outside)
                .unwrap()
                .disabled
        );
    }

    #[test]
    fn non_disabled_fieldset_no_effect() {
        let mut dom = EcsDom::new();
        let fs = dom.create_element_ownerless_fixture("fieldset", Attributes::default());
        let input = dom.create_element_ownerless_fixture("input", Attributes::default());
        let fcs = FormControlState::from_element("input", &Attributes::default()).unwrap();
        let _ = dom.world_mut().insert_one(input, fcs);
        let _ = dom.world_mut().insert_one(input, ElementState::default());
        let _ = dom.append_child(fs, input);

        propagate_fieldset_disabled(&mut dom);
        assert!(
            !dom.world()
                .get::<&FormControlState>(input)
                .unwrap()
                .disabled
        );
    }

    #[test]
    fn nested_fieldset_disabled() {
        let mut dom = EcsDom::new();
        let mut fs_attrs = Attributes::default();
        fs_attrs.set("disabled", "");
        let fs = dom.create_element_ownerless_fixture("fieldset", fs_attrs);
        let div = dom.create_element_ownerless_fixture("div", Attributes::default());
        let input = dom.create_element_ownerless_fixture("input", Attributes::default());
        let fcs = FormControlState::from_element("input", &Attributes::default()).unwrap();
        let _ = dom.world_mut().insert_one(input, fcs);
        let _ = dom.world_mut().insert_one(input, ElementState::default());
        let _ = dom.append_child(div, input);
        let _ = dom.append_child(fs, div);

        propagate_fieldset_disabled(&mut dom);
        assert!(
            dom.world()
                .get::<&FormControlState>(input)
                .unwrap()
                .disabled
        );
    }

    #[test]
    fn a_foreign_fieldset_disables_nothing() {
        for (foreign, expected) in [(false, true), (true, false)] {
            let mut dom = EcsDom::new();
            let mut attributes = Attributes::default();
            attributes.set("disabled", "");
            let fieldset = dom.create_element_ownerless_fixture("fieldset", attributes);
            let input = dom.create_element_ownerless_fixture("input", Attributes::default());
            assert!(dom.append_child(fieldset, input));
            if foreign {
                let world = dom.world_mut();
                world
                    .insert_one(fieldset, elidex_ecs::Namespace::Svg)
                    .unwrap();
            }
            crate::init_form_controls(&mut dom);
            let state = dom.world().get::<&FormControlState>(input).unwrap();
            assert_eq!(state.disabled, expected);
        }
    }
}
