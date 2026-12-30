//! Label association for form controls.

use elidex_ecs::{Attributes, EcsDom, ElementNameQuery, Entity};

use crate::FormControlState;

mod index;
pub use index::{ensure_label_index, labels_for_control};

/// HTML §2.1.3 and §4.10.2 define the built-in labelable elements. For
/// inputs, check the state or fall back to the type attribute to exclude
/// Hidden. Form-associated custom elements are also labelable
/// (`#11-element-internals`).
#[must_use]
pub fn is_labelable_element(dom: &EcsDom, entity: Entity) -> bool {
    if !dom.is_html_namespace(entity) {
        return false;
    }
    let by_name = dom.with_tag_name(entity, |tag| match tag {
        Some("button" | "meter" | "output" | "progress" | "select" | "textarea") => Some(true),
        Some("input") => None,
        _ => Some(false),
    });
    if let Some(labelable) = by_name {
        return labelable;
    }
    // `<input type=hidden>` is explicitly NOT labelable.  Prefer
    // `FormControlState.kind` (already ASCII-lowered at attach
    // time); fall back to the raw content attribute for
    // JS-created inputs without state.
    if let Ok(state) = dom.world().get::<&FormControlState>(entity) {
        return state.kind != crate::FormControlKind::Hidden;
    }
    if let Ok(attrs) = dom.world().get::<&Attributes>(entity) {
        if attrs
            .get("type")
            .and_then(elidex_plugin::DomString::as_scalar)
            .is_some_and(|v| v.eq_ignore_ascii_case("hidden"))
        {
            return false;
        }
    }
    true
}

/// HTML §4.10.4 considers only the first element in the label's tree
/// whose ID matches `for`. If that element is not labelable, the label
/// has no labeled control.
#[must_use]
pub fn resolve_label_for(dom: &EcsDom, label_entity: Entity) -> Option<Entity> {
    let id = dom.get_attribute(label_entity, "for")?;
    explicit_target(dom, &id, |id| first_with_id(dom, label_entity, id))
}

fn first_with_id(dom: &EcsDom, label: Entity, id: &elidex_plugin::DomString) -> Option<Entity> {
    let root = dom.find_tree_root(label);
    first_matching(dom, root, |node| {
        dom.world()
            .get::<&Attributes>(node)
            .is_ok_and(|attrs| attrs.get("id") == Some(id))
    })
}

// Follow light-tree links in both directions so even a wide parent
// needs no child buffer. Each node is entered and left exactly once.
// Bound the walk by the world size in case of corrupt links.
fn tree_steps(dom: &EcsDom, root: Entity) -> impl Iterator<Item = (Entity, bool)> + '_ {
    let mut step = Some((root, false));
    let mut remaining = u64::from(dom.world().len()) * 2;
    std::iter::from_fn(move || {
        let (node, leaving) = step?;
        remaining = remaining.checked_sub(1)?;
        step = if !leaving {
            Some(
                dom.first_exposed_child(node)
                    .map_or((node, true), |child| (child, false)),
            )
        } else if node == root {
            None
        } else if let Some(next) = dom.next_exposed_sibling(node) {
            Some((next, false))
        } else {
            dom.get_parent(node).map(|parent| (parent, true))
        };
        Some((node, leaving))
    })
}

fn first_matching(dom: &EcsDom, root: Entity, matches: impl Fn(Entity) -> bool) -> Option<Entity> {
    tree_steps(dom, root).find_map(|(node, leaving)| (!leaving && matches(node)).then_some(node))
}

fn explicit_target(
    dom: &EcsDom,
    id: &elidex_plugin::DomString,
    lookup: impl FnOnce(&elidex_plugin::DomString) -> Option<Entity>,
) -> Option<Entity> {
    if id.is_empty() {
        return None;
    }
    lookup(id).filter(|&first| is_labelable_element(dom, first))
}

/// HTML §4.10.4 uses the first labelable descendant in tree order only
/// when `for` is absent.
#[must_use]
pub fn find_label_target(dom: &EcsDom, label: Entity) -> Option<Entity> {
    find_label_target_with(
        dom,
        label,
        |id| first_with_id(dom, label, id),
        || {
            first_matching(dom, label, |node| {
                node != label && is_labelable_element(dom, node)
            })
        },
    )
}

// Single association rule for label.control, activation and the reverse
// index. The index supplies precomputed tree-order lookups.
fn find_label_target_with(
    dom: &EcsDom,
    label: Entity,
    first_with_id: impl FnOnce(&elidex_plugin::DomString) -> Option<Entity>,
    first_descendant: impl FnOnce() -> Option<Entity>,
) -> Option<Entity> {
    match dom.get_attribute(label, "for") {
        Some(id) => explicit_target(dom, &id, first_with_id),
        None => first_descendant(),
    }
}

/// The `form` getter of a label (HTML §4.10.4): the form owner of its labeled
/// control. `<meter>` and `<progress>` are labelable but not form-associated
/// (§4.10.2), so a label of one has no form.
#[must_use]
pub fn label_form_owner(dom: &EcsDom, label: Entity) -> Option<Entity> {
    find_label_target(dom, label)
        .filter(|&control| {
            let is = |name| dom.matches_element_name(control, ElementNameQuery::Html(name));
            !is("meter") && !is("progress")
        })
        .and_then(|control| crate::resolve_form_owner(dom, control))
}

/// Check if an entity is a `<label>` element.
#[must_use]
pub fn is_label(dom: &EcsDom, entity: Entity) -> bool {
    dom.matches_element_name(entity, ElementNameQuery::Html("label"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use elidex_ecs::EcsDom;

    #[test]
    fn resolve_label_for_attribute() {
        let mut dom = EcsDom::new();

        // HTML §4.10.4 restricts `for=` lookup to the same tree as
        // the label.  Build a tiny shared container so both nodes
        // share a tree root.
        let container = dom.create_element_ownerless_fixture("div", Attributes::default());
        let mut input_attrs = Attributes::default();
        input_attrs.set("id", "name");
        let input = dom.create_element_ownerless_fixture("input", input_attrs.clone());
        let _ = dom.world_mut().insert_one(
            input,
            FormControlState::from_element("input", &input_attrs).unwrap(),
        );
        let _ = dom.append_child(container, input);

        let mut label_attrs = Attributes::default();
        label_attrs.set("for", "name");
        let label = dom.create_element_ownerless_fixture("label", label_attrs);
        let _ = dom.append_child(container, label);

        assert_eq!(resolve_label_for(&dom, label), Some(input));
    }

    #[test]
    fn resolve_label_for_returns_none_when_not_in_same_tree() {
        // HTML §4.10.4 — `for=` must resolve to an entity in the
        // same tree as the label.  Detached label + detached target
        // share no tree, so the lookup returns None even when an `id`
        // match exists somewhere else in the world.
        let mut dom = EcsDom::new();
        let mut input_attrs = Attributes::default();
        input_attrs.set("id", "name");
        let _input = dom.create_element_ownerless_fixture("input", input_attrs);

        let mut label_attrs = Attributes::default();
        label_attrs.set("for", "name");
        let label = dom.create_element_ownerless_fixture("label", label_attrs);

        assert_eq!(resolve_label_for(&dom, label), None);
    }

    #[test]
    fn resolve_label_for_rejects_hidden_input_target() {
        // HTML §4.10.2 excludes this Hidden input from the labelable
        // category even though it has FormControlState.
        let mut dom = EcsDom::new();
        let container = dom.create_element_ownerless_fixture("div", Attributes::default());

        let mut input_attrs = Attributes::default();
        input_attrs.set("id", "hidden");
        input_attrs.set("type", "hidden");
        let input = dom.create_element_ownerless_fixture("input", input_attrs.clone());
        let _ = dom.world_mut().insert_one(
            input,
            FormControlState::from_element("input", &input_attrs).unwrap(),
        );
        let _ = dom.append_child(container, input);

        let mut label_attrs = Attributes::default();
        label_attrs.set("for", "hidden");
        let label = dom.create_element_ownerless_fixture("label", label_attrs);
        let _ = dom.append_child(container, label);

        assert_eq!(resolve_label_for(&dom, label), None);
    }

    #[test]
    fn find_label_target_descendant_skips_hidden_input() {
        // R11 F2 regression — `find_first_descendant_control` must
        // also use the labelable predicate exclusively (no
        // FormControlState fallback) so a wrapping label with a
        // hidden input as descendant doesn't pick it up.
        let mut dom = EcsDom::new();
        let label = dom.create_element_ownerless_fixture("label", Attributes::default());

        let mut input_attrs = Attributes::default();
        input_attrs.set("type", "hidden");
        let hidden = dom.create_element_ownerless_fixture("input", input_attrs.clone());
        let _ = dom.world_mut().insert_one(
            hidden,
            FormControlState::from_element("input", &input_attrs).unwrap(),
        );
        let _ = dom.append_child(label, hidden);

        // Append a real labelable later so we can verify the
        // hidden input is skipped, not just absent.
        let textarea_attrs = Attributes::default();
        let textarea = dom.create_element_ownerless_fixture("textarea", textarea_attrs);
        let _ = dom.append_child(label, textarea);

        assert_eq!(find_label_target(&dom, label), Some(textarea));
    }

    #[test]
    fn resolve_label_for_stops_at_non_labelable_first_match() {
        // HTML §4.10.4 stops at the matching div and yields no control.
        let mut dom = EcsDom::new();
        // Root <div id="foo"> — has matching id but not labelable.
        let mut div_attrs = Attributes::default();
        div_attrs.set("id", "foo");
        let div_root = dom.create_element_ownerless_fixture("div", div_attrs);
        // The input shares the ID but comes after the div in tree order.
        let mut input_attrs = Attributes::default();
        input_attrs.set("id", "foo");
        let input = dom.create_element_ownerless_fixture("input", input_attrs);
        let _ = dom.append_child(div_root, input);

        // Label sits inside the same tree.
        let mut label_attrs = Attributes::default();
        label_attrs.set("for", "foo");
        let label = dom.create_element_ownerless_fixture("label", label_attrs);
        let _ = dom.append_child(div_root, label);

        assert_eq!(resolve_label_for(&dom, label), None);

        // Exercise the descendant search with the same collision.
        let outer = dom.create_element_ownerless_fixture("div", Attributes::default());
        assert!(dom.append_child(outer, div_root));
        assert_eq!(resolve_label_for(&dom, label), None);
    }

    #[test]
    fn resolve_label_for_includes_tree_root() {
        // R8 F1 regression — `find_by_id` only searches descendants,
        // so when the label's `for=` target is the tree root itself
        // (a button containing the label), the lookup must
        // explicitly check the root before falling back to
        // descendant DFS.
        let mut dom = EcsDom::new();
        let mut button_attrs = Attributes::default();
        button_attrs.set("id", "btn");
        let button = dom.create_element_ownerless_fixture("button", button_attrs);

        let mut label_attrs = Attributes::default();
        label_attrs.set("for", "btn");
        let label = dom.create_element_ownerless_fixture("label", label_attrs);
        let _ = dom.append_child(button, label);

        assert_eq!(resolve_label_for(&dom, label), Some(button));
    }

    #[test]
    fn resolve_label_for_returns_first_in_document_order() {
        // The first ID match here is itself labelable (HTML §4.10.4).
        let mut dom = EcsDom::new();
        let container = dom.create_element_ownerless_fixture("div", Attributes::default());

        let mut earlier = Attributes::default();
        earlier.set("id", "x");
        let first = dom.create_element_ownerless_fixture("input", earlier);
        let _ = dom.append_child(container, first);

        // Sibling later in tree order also has the same id (invalid
        // markup, but the match must pick the first one).
        let mut later = Attributes::default();
        later.set("id", "x");
        let second = dom.create_element_ownerless_fixture("textarea", later);
        let _ = dom.append_child(container, second);

        let mut label_attrs = Attributes::default();
        label_attrs.set("for", "x");
        let label = dom.create_element_ownerless_fixture("label", label_attrs);
        let _ = dom.append_child(container, label);

        assert_eq!(resolve_label_for(&dom, label), Some(first));
    }

    #[test]
    fn find_label_target_wrapping() {
        let mut dom = EcsDom::new();

        let label = dom.create_element_ownerless_fixture("label", Attributes::default());

        let input_attrs = Attributes::default();
        let input = dom.create_element_ownerless_fixture("input", input_attrs.clone());
        let _ = dom.world_mut().insert_one(
            input,
            FormControlState::from_element("input", &input_attrs).unwrap(),
        );

        let _ = dom.append_child(label, input);

        assert_eq!(find_label_target(&dom, label), Some(input));
    }

    #[test]
    fn no_label_target() {
        let mut dom = EcsDom::new();
        let label = dom.create_element_ownerless_fixture("label", Attributes::default());
        assert_eq!(find_label_target(&dom, label), None);
    }

    #[test]
    fn is_labelable_element_excludes_hidden_input_via_state() {
        let mut dom = EcsDom::new();
        let mut attrs = Attributes::default();
        attrs.set("type", "hidden");
        let input = dom.create_element_ownerless_fixture("input", attrs.clone());
        let _ = dom.world_mut().insert_one(
            input,
            FormControlState::from_element("input", &attrs).unwrap(),
        );
        assert!(!is_labelable_element(&dom, input));
    }

    #[test]
    fn is_labelable_element_excludes_hidden_input_via_attribute() {
        // JS-created element without FormControlState — falls back
        // to the raw `type` attribute.
        let mut dom = EcsDom::new();
        let mut attrs = Attributes::default();
        attrs.set("type", "Hidden"); // ASCII-CI
        let input = dom.create_element_ownerless_fixture("input", attrs);
        assert!(!is_labelable_element(&dom, input));
    }

    #[test]
    fn is_labelable_element_accepts_text_input_without_state() {
        let mut dom = EcsDom::new();
        let input = dom.create_element_ownerless_fixture("input", Attributes::default());
        assert!(is_labelable_element(&dom, input));
    }

    #[test]
    fn is_labelable_element_accepts_button_select_textarea() {
        let mut dom = EcsDom::new();
        let button = dom.create_element_ownerless_fixture("button", Attributes::default());
        let select = dom.create_element_ownerless_fixture("select", Attributes::default());
        let textarea = dom.create_element_ownerless_fixture("textarea", Attributes::default());
        assert!(is_labelable_element(&dom, button));
        assert!(is_labelable_element(&dom, select));
        assert!(is_labelable_element(&dom, textarea));
    }

    #[test]
    fn is_labelable_element_rejects_non_labelable_tags() {
        let mut dom = EcsDom::new();
        let div = dom.create_element_ownerless_fixture("div", Attributes::default());
        let label = dom.create_element_ownerless_fixture("label", Attributes::default());
        assert!(!is_labelable_element(&dom, div));
        assert!(!is_labelable_element(&dom, label));
    }

    #[test]
    fn label_association_requires_exact_html_local_names() {
        let mut dom = EcsDom::new();
        let upper_label = dom.create_element_ownerless_fixture("LABEL", Attributes::default());
        assert!(!is_label(&dom, upper_label));
        let upper_input = dom.create_element_ownerless_fixture("INPUT", Attributes::default());
        let mixed_button = dom.create_element_ownerless_fixture("BuTToN", Attributes::default());
        let upper_textarea =
            dom.create_element_ownerless_fixture("TEXTAREA", Attributes::default());
        assert!(!is_labelable_element(&dom, upper_input));
        assert!(!is_labelable_element(&dom, mixed_button));
        assert!(!is_labelable_element(&dom, upper_textarea));
    }
}
