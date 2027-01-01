//! The radio button group (HTML §4.10.5.1.16).

use elidex_ecs::{EcsDom, Entity};
use elidex_plugin::DomString;

use crate::{resolve_form_owner, AwaitsPlacement, FormControlKind, FormControlState};

/// Find the radio button group of `radio` (HTML §4.10.5.1.16 "radio button
/// group"), in tree order, including `radio` itself.
///
/// Another radio `b` is in `radio`'s group iff all of the spec's conditions
/// hold: `b` is a radio, both have the same form owner (or both none), both
/// are in the same tree (same [`EcsDom::find_tree_root`]), and both have a
/// non-empty, equal `name`. An unnamed (or empty-named) radio therefore has
/// no other members: the result is just `[radio]`. Returns an empty vector
/// when `radio` is not a radio control.
///
/// Each candidate's form owner is resolved at read time (`resolve_form_owner`).
#[must_use]
pub fn find_radio_group_scoped(dom: &EcsDom, radio: Entity) -> Vec<Entity> {
    let Some(name) = dom
        .world()
        .get::<&FormControlState>(radio)
        .ok()
        .filter(|fcs| fcs.kind == FormControlKind::Radio)
        .map(|fcs| fcs.name.clone())
    else {
        return Vec::new();
    };
    let mut group = other_members(dom, radio, &name, |_| true);
    group.push(radio);
    // Sort by tree order (pre-order traversal) for consistent DOM-order traversal.
    group.sort_by(|a, b| dom.tree_order_cmp(*a, *b));
    group
}

/// The checked members of the radio button group of `radio` other than `radio`,
/// if `radio` is a checked radio button, in no particular order: the ones that
/// HTML §4.10.5.1.16 unchecks.
#[must_use]
pub fn checked_radio_group_members(dom: &EcsDom, radio: Entity) -> Vec<Entity> {
    let name = dom
        .world()
        .get::<&FormControlState>(radio)
        .ok()
        .filter(|fcs| fcs.kind == FormControlKind::Radio && fcs.checked)
        .map(|fcs| fcs.name.clone());
    name.map_or_else(Vec::new, |name| {
        other_members(dom, radio, &name, |fcs| fcs.checked)
    })
}

/// The members of the radio button group of `radio`, whose name is `name`,
/// other than `radio`, whose state passes `wanted`, in no particular order.
fn other_members(
    dom: &EcsDom,
    radio: Entity,
    name: &DomString,
    wanted: impl Fn(&FormControlState) -> bool,
) -> Vec<Entity> {
    if name.is_empty() {
        return Vec::new();
    }
    // Collect candidates by their own state first, then filter by tree and
    // form owner.
    let may_be_member = |&(e, fcs): &(Entity, &FormControlState)| {
        e != radio && fcs.kind == FormControlKind::Radio && fcs.name == *name && wanted(fcs)
    };
    let world = dom.world();
    let mut candidates: Vec<Entity> = world
        .query::<(Entity, &FormControlState)>()
        .without::<&AwaitsPlacement>()
        .iter()
        .filter(may_be_member)
        .map(|(e, _)| e)
        .collect();
    // The tree of a document has no marked control.
    if !dom.is_connected(radio) {
        candidates.extend(
            world
                .query::<(Entity, &FormControlState)>()
                .with::<&AwaitsPlacement>()
                .iter()
                .filter(may_be_member)
                .map(|(e, _)| e),
        );
    }
    if candidates.is_empty() {
        return candidates;
    }
    let form_owner = resolve_form_owner(dom, radio);
    let root = dom.find_tree_root(radio);
    candidates
        .into_iter()
        .filter(|&e| dom.find_tree_root(e) == root && resolve_form_owner(dom, e) == form_owner)
        .collect()
}

/// Whether another member of the group of `radio`, whose state is `state`, is checked.
pub(crate) fn group_is_checked(dom: &EcsDom, radio: Entity, state: &FormControlState) -> bool {
    !other_members(dom, radio, &state.name, |other| other.checked).is_empty()
}

/// Whether a radio button with this state is suffering from being missing: it is
/// required and no member of its group is checked. `others` tells whether another
/// member is; it is asked only if the answer depends on it.
///
/// By HTML §4.10.5.1.16 a required member makes the others missing too. That
/// needs the controls of a form owner, the candidates of validation and the entry
/// list to agree first (`#11-form-owner-ecs-component`).
pub(crate) fn is_radio_missing(state: &FormControlState, others: impl FnOnce() -> bool) -> bool {
    state.required && !state.checked && !others()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::validate_control;
    use elidex_ecs::Attributes;

    fn radio(dom: &mut EcsDom, parent: Entity, name: &str, flags: &[&str]) -> Entity {
        let mut attrs = Attributes::default();
        attrs.set("type", "radio");
        attrs.set("name", name);
        for flag in flags {
            attrs.set(*flag, "");
        }
        let state = FormControlState::from_element("input", &attrs).unwrap();
        let entity = dom.create_element_ownerless_fixture("input", attrs);
        let _ = dom.world_mut().insert_one(entity, state);
        let _ = dom.append_child(parent, entity);
        entity
    }

    fn missing(dom: &EcsDom, entity: Entity) -> bool {
        let state = dom.world().get::<&FormControlState>(entity).unwrap();
        validate_control(&state, entity, dom).value_missing
    }

    fn two_forms() -> (EcsDom, Entity, Entity) {
        let mut dom = EcsDom::new();
        let doc = dom.create_document_root();
        let a = dom.create_element_ownerless_fixture("form", Attributes::default());
        let b = dom.create_element_ownerless_fixture("form", Attributes::default());
        let _ = dom.append_child(doc, a);
        let _ = dom.append_child(doc, b);
        (dom, a, b)
    }

    /// A search from the tree of a document passes the controls that wait for a place by.
    #[test]
    fn a_control_that_awaits_a_place_is_looked_at_only_from_outside_of_a_document() {
        let mut dom = EcsDom::new();
        let doc = dom.create_document_root();
        let div = dom.create_element_ownerless_fixture("div", Attributes::default());
        for (parent, members) in [(doc, 1), (div, 2)] {
            let asking = radio(&mut dom, parent, "g", &[]);
            let waiting = radio(&mut dom, parent, "g", &["checked"]);
            let _ = dom.world_mut().insert_one(waiting, AwaitsPlacement);
            assert_eq!(find_radio_group_scoped(&dom, asking).len(), members);
        }
    }

    #[test]
    fn a_checked_member_satisfies_the_required_ones() {
        let (mut dom, form, _) = two_forms();
        let required = radio(&mut dom, form, "g", &["required"]);
        let checked = radio(&mut dom, form, "g", &["checked"]);
        assert!(!missing(&dom, required));
        assert!(!missing(&dom, checked));
    }

    #[test]
    fn a_required_member_of_an_unchecked_group_is_missing() {
        let (mut dom, form, _) = two_forms();
        let disabled = radio(&mut dom, form, "g", &["required", "disabled"]);
        let plain = radio(&mut dom, form, "g", &[]);
        assert!(missing(&dom, disabled));
        assert!(!missing(&dom, plain));
    }

    #[test]
    fn a_radio_of_another_group_does_not_count() {
        let (mut dom, form, other_form) = two_forms();
        let required = radio(&mut dom, form, "g", &["required"]);
        let other_name = radio(&mut dom, form, "h", &["checked"]);
        let other_owner = radio(&mut dom, other_form, "g", &["checked"]);
        let unrelated = radio(&mut dom, other_form, "h", &[]);
        assert!(missing(&dom, required));
        assert!(!missing(&dom, other_name));
        assert!(!missing(&dom, other_owner));
        assert!(!missing(&dom, unrelated));
    }

    #[test]
    fn a_foreign_form_does_not_part_a_group() {
        let (mut dom, form, _) = two_forms();
        let foreign = dom.create_element_ownerless_fixture("form", Attributes::default());
        let _ = dom
            .world_mut()
            .insert_one(foreign, elidex_ecs::Namespace::Svg);
        let _ = dom.append_child(form, foreign);
        let inner = radio(&mut dom, foreign, "g", &["required"]);
        let checked = radio(&mut dom, form, "g", &["checked"]);
        assert_eq!(find_radio_group_scoped(&dom, inner), [inner, checked]);
        assert!(!missing(&dom, inner));
    }

    #[test]
    fn a_radio_without_a_name_is_alone() {
        let (mut dom, form, _) = two_forms();
        let required = radio(&mut dom, form, "", &["required"]);
        let checked = radio(&mut dom, form, "", &["checked"]);
        let plain = radio(&mut dom, form, "", &[]);
        assert!(missing(&dom, required));
        assert!(!missing(&dom, checked));
        assert!(!missing(&dom, plain));
    }
}
