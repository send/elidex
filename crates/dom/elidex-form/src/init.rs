//! Form control initialization: bulk DOM walk and dynamic single-entity attach.

use elidex_ecs::{Attributes, EcsDom, ElementState, Entity, TemplateContentsWalk};
use elidex_form_core::{AwaitsPlacement, CreationFlags};

use crate::{fieldset, FormControlKind, FormControlState};

/// The tag of `entity`, if it is an HTML form control.
fn control_tag(dom: &EcsDom, entity: Entity) -> Option<&'static str> {
    let names = [
        "input", "button", "textarea", "select", "output", "meter", "progress",
    ];
    dom.html_name_among(entity, &names)
}

/// The state that `entity` starts with, if it is an HTML form control.
fn initial_state(dom: &EcsDom, entity: Entity, attrs: &Attributes) -> Option<FormControlState> {
    let mut state = FormControlState::from_element(control_tag(dom, entity)?, attrs)?;
    if state.kind == FormControlKind::TextArea {
        state.set_dom_value_initial(elidex_dom_api::char_data::child_text_content(entity, dom));
    }
    Some(state)
}

/// Walk the DOM tree and attach `FormControlState` to form control elements.
///
/// Must be called after HTML parsing, before first render. As in
/// [`create_form_control_state`], a matching local name in SVG or MathML
/// does not make an element an HTML form control.
pub fn init_form_controls(dom: &mut EcsDom) {
    let created: Vec<(Entity, FormControlState)> = dom
        .world()
        .query::<(Entity, &Attributes)>()
        .iter()
        .filter_map(|(entity, attrs)| Some((entity, initial_state(dom, entity, attrs)?)))
        .collect();

    for (entity, state) in created {
        apply_element_state_flags(dom, entity, flags_of(&state));
        let _ = dom.world_mut().insert_one(entity, state);
        let _ = dom.world_mut().remove_one::<AwaitsPlacement>(entity);
    }

    if let Some(document) = dom.document_root() {
        elidex_form_core::settle_created_selects(dom, document);
    }

    // Propagate fieldset disabled to descendant controls.
    fieldset::propagate_fieldset_disabled(dom);
}

/// Attach a `FormControlState` to a single entity (for dynamic JS element creation).
///
/// Returns `true` if a form control state was created and attached.
/// This is the single-entity equivalent of `init_form_controls()`.
pub fn create_form_control_state(dom: &mut EcsDom, entity: Entity) -> bool {
    let Some(state) = created_state(dom, entity) else {
        return false;
    };
    let flags = flags_of(&state);
    let _ = dom.world_mut().insert_one(entity, state);
    write_place(dom, entity, flags);
    true
}

/// Attach to `entity`, if it is a form control, a `FormControlState` without what its place
/// decides, and the mark of that ([`AwaitsPlacement`]).
pub(crate) fn create_unplaced_state(dom: &mut EcsDom, entity: Entity) -> bool {
    let Some(state) = created_state(dom, entity) else {
        return false;
    };
    let _ = dom.world_mut().insert(entity, (state, AwaitsPlacement));
    true
}

/// The state that `entity` starts with by its attributes, if it is a form control.
fn created_state(dom: &EcsDom, entity: Entity) -> Option<FormControlState> {
    match dom.world().get::<&Attributes>(entity) {
        Ok(attrs) => initial_state(dom, entity, &attrs),
        Err(_) => initial_state(dom, entity, &Attributes::default()),
    }
}

/// An insertion places the marked control `entity`: write what its place decides, with the
/// attributes that it has now.
pub(crate) fn place_control(dom: &mut EcsDom, entity: Entity) {
    let _ = dom.world_mut().remove_one::<AwaitsPlacement>(entity);
    let Some(tag) = control_tag(dom, entity) else {
        return;
    };
    let flags = match dom.world().get::<&Attributes>(entity) {
        Ok(attrs) => CreationFlags::of_element(tag, &attrs),
        Err(_) => CreationFlags::of_element(tag, &Attributes::default()),
    };
    write_place(dom, entity, flags);
}

/// Write the disabled state of a control, which an ancestor `fieldset` can cause, and its
/// `ElementState`.
fn write_place(dom: &mut EcsDom, entity: Entity, mut flags: CreationFlags) {
    flags.disabled = flags.disabled || crate::is_fieldset_disabled(entity, dom);
    if let Ok(mut state) = dom.world_mut().get::<&mut FormControlState>(entity) {
        state.disabled = flags.disabled;
    }
    apply_element_state_flags(dom, entity, flags);
}

/// Give a state to each control of the contents of `templates` that has none: the parser
/// created it, and no insertion places it yet.
pub(crate) fn create_states_in_template_contents(dom: &mut EcsDom, templates: &[Entity]) {
    let mut created = Vec::new();
    for fragment in templates
        .iter()
        .filter_map(|&template| dom.template_contents_fragment(template))
    {
        dom.for_each_uncapped_shadow_inclusive(fragment, TemplateContentsWalk::Exclude, &mut |e| {
            if dom.world().get::<&FormControlState>(e).is_err() {
                created.push(e);
            }
        });
    }
    for entity in created {
        if create_unplaced_state(dom, entity) {
            // In tree order, so that of a radio button group the last one stays checked
            // (HTML §4.10.5.1.16).
            elidex_form_core::uncheck_other_members(dom, entity);
        }
    }
}

fn flags_of(state: &FormControlState) -> CreationFlags {
    CreationFlags {
        disabled: state.disabled,
        readonly: state.readonly,
        required: state.required,
    }
}

/// Collect `root`'s shadow-inclusive descendants **plus** the shadow-inclusive
/// descendants of every `<template>`'s content fragment, to a fixpoint (templates
/// nest).
///
/// [`EcsDom::for_each_shadow_inclusive_descendant`] alone does NOT reach a
/// `<template>`'s contents — a detached `DocumentFragment` (HTML §4.12.3) — but a
/// JS-created form control moved into `template.content` keeps its
/// `FormControlState` (created at `createElement` time), so any FCS-touching
/// walk that must cover template-encapsulated controls (parse-into-inert-document
/// FCS attach) has to add the template-content
/// frontier itself. The whole-page parse path instead reaches these via a
/// whole-world `init_form_controls` query.
pub(crate) fn collect_template_inclusive_descendants(dom: &EcsDom, root: Entity) -> Vec<Entity> {
    let mut out: Vec<Entity> = Vec::new();
    let mut roots = vec![root];
    while let Some(r) = roots.pop() {
        let mut found: Vec<Entity> = Vec::new();
        dom.for_each_shadow_inclusive_descendant(r, &mut |e| found.push(e));
        for &e in &found {
            if let Some(fragment) = dom.template_contents_fragment(e) {
                roots.push(fragment);
            }
        }
        out.extend(found);
    }
    out
}

/// Set `ElementState` flags on the entity, which the pseudo-classes read.
fn apply_element_state_flags(dom: &mut EcsDom, entity: Entity, flags: CreationFlags) {
    let mut elem_state = dom
        .world()
        .get::<&ElementState>(entity)
        .ok()
        .map_or(ElementState::default(), |s| *s);
    if flags.disabled {
        elem_state.insert(ElementState::DISABLED);
    }
    if flags.required {
        elem_state.insert(ElementState::REQUIRED);
    }
    if flags.readonly {
        elem_state.insert(ElementState::READ_ONLY);
    }
    // All form controls start valid (validation runs later).
    elem_state.insert(ElementState::VALID);
    let _ = dom.world_mut().insert_one(entity, elem_state);
}

#[cfg(test)]
mod tests {
    use super::*;
    use elidex_ecs::EcsDom;

    fn make_dom_with_input(tag: &str, attrs: &[(&str, &str)]) -> (EcsDom, Entity) {
        let mut dom = EcsDom::new();
        let mut attr_map = Attributes::default();
        for (k, v) in attrs {
            attr_map.set(k.to_string(), v.to_string());
        }
        let entity = dom.create_element_ownerless_fixture(tag, attr_map);
        (dom, entity)
    }

    #[test]
    fn init_form_controls_attaches_state() {
        let (mut dom, entity) = make_dom_with_input("input", &[("type", "text"), ("value", "hi")]);
        init_form_controls(&mut dom);
        let state = dom.world().get::<&FormControlState>(entity).unwrap();
        assert_eq!(state.kind, FormControlKind::TextInput);
        assert_eq!(state.value, "hi");
    }

    #[test]
    fn init_form_controls_textarea_with_text() {
        let mut dom = EcsDom::new();
        let ta = dom.create_element_ownerless_fixture("textarea", Attributes::default());
        let text_node = dom.create_text_ownerless_fixture("Hello");
        let _ = dom.append_child(ta, text_node);
        init_form_controls(&mut dom);
        let state = dom.world().get::<&FormControlState>(ta).unwrap();
        assert_eq!(state.value, "Hello");
        // HTML §4.10.20: the initial text entry cursor is at the BEGINNING of
        // the control (value establishment at creation is clamp-only, not a
        // collapse to the end).
        assert_eq!(state.cursor_pos(), 0);
    }

    #[test]
    fn textarea_initialization_retains_dom_created_leading_newline() {
        let mut dom = EcsDom::new();
        let ta = dom.create_element_ownerless_fixture("textarea", Attributes::default());
        let text_node = dom.create_text_ownerless_fixture("\nHello");
        let _ = dom.append_child(ta, text_node);
        init_form_controls(&mut dom);
        let state = dom.world().get::<&FormControlState>(ta).unwrap();
        assert_eq!(state.value, "\nHello");
    }

    #[test]
    fn textarea_preserves_non_leading_newline() {
        let mut dom = EcsDom::new();
        let ta = dom.create_element_ownerless_fixture("textarea", Attributes::default());
        let text_node = dom.create_text_ownerless_fixture("Hello\nWorld");
        let _ = dom.append_child(ta, text_node);
        init_form_controls(&mut dom);
        let state = dom.world().get::<&FormControlState>(ta).unwrap();
        assert_eq!(state.value, "Hello\nWorld");
    }

    #[test]
    fn create_form_control_state_attaches_state() {
        let (mut dom, entity) =
            make_dom_with_input("input", &[("type", "text"), ("value", "hello")]);
        assert!(create_form_control_state(&mut dom, entity));
        let fcs = dom.world().get::<&FormControlState>(entity).unwrap();
        assert_eq!(fcs.kind, FormControlKind::TextInput);
        assert_eq!(fcs.value, "hello");
    }

    #[test]
    fn create_form_control_state_returns_false_for_div() {
        let (mut dom, entity) = make_dom_with_input("div", &[]);
        assert!(!create_form_control_state(&mut dom, entity));
    }

    #[test]
    fn create_form_control_state_returns_false_for_foreign_namespace() {
        // Codex #329 R4 (P2): an SVG-namespaced <input> (e.g. from
        // `innerHTML = "<svg><input></svg>"`) must NOT become a form control.
        let mut dom = EcsDom::new();
        let svg_input = dom.create_element_ns(
            "input",
            elidex_ecs::Namespace::Svg,
            Attributes::default(),
            elidex_ecs::NewNodeOwner::ownerless_fixture(),
        );
        assert!(!create_form_control_state(&mut dom, svg_input));
        assert!(dom.world().get::<&FormControlState>(svg_input).is_err());
    }

    #[test]
    fn init_form_controls_skips_foreign_namespace_control() {
        // Bulk parse-time walk must also skip foreign-namespace controls.
        let mut dom = EcsDom::new();
        let svg_input = dom.create_element_ns(
            "input",
            elidex_ecs::Namespace::Svg,
            Attributes::default(),
            elidex_ecs::NewNodeOwner::ownerless_fixture(),
        );
        let html_input = dom.create_element_ownerless_fixture("input", Attributes::default());
        init_form_controls(&mut dom);
        assert!(
            dom.world().get::<&FormControlState>(svg_input).is_err(),
            "SVG-namespaced input must not receive FormControlState"
        );
        assert!(
            dom.world().get::<&FormControlState>(html_input).is_ok(),
            "HTML input must still receive FormControlState"
        );
    }

    /// A template with an `input` for each of `attrs` in its contents, and these inputs.
    fn contents_with(dom: &mut EcsDom, attrs: &[&[(&str, &str)]]) -> (Entity, Vec<Entity>) {
        let template = dom.create_element_ownerless_fixture("template", Attributes::default());
        let fragment =
            dom.attach_template_contents(template, elidex_ecs::NewNodeOwner::ownerless_fixture());
        let controls = attrs
            .iter()
            .map(|attrs| {
                let mut map = Attributes::default();
                for (name, value) in *attrs {
                    map.set(*name, *value);
                }
                let control = dom.create_element_ownerless_fixture("input", map);
                assert!(dom.append_child(fragment, control));
                control
            })
            .collect();
        (template, controls)
    }

    fn awaits(dom: &EcsDom, entity: Entity) -> bool {
        dom.world().get::<&AwaitsPlacement>(entity).is_ok()
    }

    #[test]
    fn a_control_of_template_contents_awaits_its_place_until_an_insertion() {
        let mut dom = EcsDom::new();
        let (template, controls) = contents_with(&mut dom, &[&[("value", "v")], &[]]);
        create_states_in_template_contents(&mut dom, &[template]);
        for &control in &controls {
            assert!(awaits(&dom, control));
            assert!(dom.world().get::<&ElementState>(control).is_err());
        }
        place_control(&mut dom, controls[0]);
        assert!(!awaits(&dom, controls[0]) && awaits(&dom, controls[1]));
        assert!(dom.world().get::<&ElementState>(controls[0]).is_ok());
        // The walk of a whole page writes the state of each control of the world.
        init_form_controls(&mut dom);
        assert!(!awaits(&dom, controls[1]));
    }

    /// A disabled `fieldset` around the place disables the control for a click, too.
    #[test]
    fn the_place_decides_the_disabled_state() {
        let mut dom = EcsDom::new();
        let (template, controls) = contents_with(&mut dom, &[&[], &[]]);
        create_states_in_template_contents(&mut dom, &[template]);
        let mut attrs = Attributes::default();
        attrs.set("disabled", "");
        let fieldset = dom.create_element_ownerless_fixture("fieldset", attrs);
        assert!(dom.append_child(fieldset, controls[0]));
        for (control, disabled) in controls.into_iter().zip([true, false]) {
            place_control(&mut dom, control);
            let state = dom.world().get::<&FormControlState>(control).unwrap();
            assert_eq!(state.disabled, disabled);
        }
    }

    #[test]
    fn an_insertion_places_every_control_under_the_root() {
        let mut dom = EcsDom::new();
        let place = dom.create_document_root();
        let disabled: &[(&str, &str)] = &[("disabled", "")];
        let (template, controls) = contents_with(&mut dom, &[disabled; 3]);
        create_states_in_template_contents(&mut dom, &[template]);
        let mut div = || dom.create_element_ownerless_fixture("div", Attributes::default());
        let (root, host, mut outer) = (div(), div(), div());
        let shadow = dom
            .attach_shadow(host, elidex_ecs::ShadowRootMode::Open)
            .unwrap();
        assert!(dom.append_child(outer, controls[0]));
        for _ in 0..12_000 {
            let parent = dom.create_element_ownerless_fixture("div", Attributes::default());
            assert!(dom.append_child(parent, outer));
            outer = parent;
        }
        assert!(dom.append_child(shadow, controls[1]));
        for child in [outer, host, controls[2]] {
            assert!(dom.append_child(root, child));
        }
        assert!(dom.append_child(place, root));
        let event = elidex_ecs::MutationEvent::Insert {
            node: root,
            parent: place,
            index: 0,
            was_connected: false,
        };
        crate::FormControlReconciler.handle(&event, &mut dom);
        for control in controls {
            assert!(!awaits(&dom, control));
            let bits = dom.world().get::<&ElementState>(control).map(|bits| *bits);
            assert!(bits.unwrap().contains(ElementState::DISABLED));
        }
    }

    #[test]
    fn a_control_of_template_contents_that_has_a_state_keeps_it() {
        let mut dom = EcsDom::new();
        let (template, controls) = contents_with(&mut dom, &[&[("value", "v")]]);
        assert!(create_form_control_state(&mut dom, controls[0]));
        let edit = |state: &mut FormControlState| state.value = "typed".into();
        edit(
            &mut dom
                .world_mut()
                .get::<&mut FormControlState>(controls[0])
                .unwrap(),
        );
        create_states_in_template_contents(&mut dom, &[template]);
        let state = dom.world().get::<&FormControlState>(controls[0]).unwrap();
        assert_eq!(state.value, "typed");
        assert!(!awaits(&dom, controls[0]));
    }

    /// Of a radio button group the last checked one stays checked (HTML §4.10.5.1.16).
    #[test]
    fn one_radio_button_of_a_group_in_template_contents_is_checked() {
        let mut dom = EcsDom::new();
        let radio: &[(&str, &str)] = &[("type", "radio"), ("name", "g"), ("checked", "")];
        let (template, controls) = contents_with(&mut dom, &[radio, radio, radio]);
        create_states_in_template_contents(&mut dom, &[template]);
        let checked: Vec<bool> = controls
            .iter()
            .map(|&e| dom.world().get::<&FormControlState>(e).unwrap().checked)
            .collect();
        assert_eq!(checked, [false, false, true]);
    }
}
