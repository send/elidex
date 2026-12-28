//! Custom element upgrade algorithm (WHATWG HTML §4.13.5 "upgrade an
//! element") — engine-indep state-machine half.
//!
//! The constructor invocation itself is engine-bound (it runs user
//! JS), so this module ships the surrounding state transitions +
//! reaction-queue manipulation + connectedness-driven Connected
//! enqueue. The VM-side `invoke_upgrade` (in
//! `elidex-js/src/vm/host/custom_elements/upgrade.rs`) is now a thin
//! shim that:
//!
//! 1. Calls [`prepare_upgrade`] to early-return for entities whose upgrade
//!    has begun or unregistered definitions, and to retrieve the
//!    `constructor_id` + `observed_attributes`.
//! 2. Calls [`begin_upgrade`], which queues the element's first reactions.
//! 3. Performs the engine-bound steps (constructor.prototype Object
//!    validation, element-wrapper allocation, `ctx.vm.call`).
//! 4. Ends with [`finalize_success`] / [`finalize_failure`].

use elidex_ecs::{Attributes, CloneScope, EcsDom, Entity, TagType};
use elidex_plugin::DomString;

use crate::reaction::{enqueue_reaction, CustomElementReaction, ElementQueues};
use crate::registry::CustomElementRegistry;
use crate::state::{CEState, CustomElementState};

/// Outcome of [`prepare_upgrade`] — whether the caller should run the
/// engine-bound constructor invocation or short-circuit.
pub enum UpgradeResolution {
    /// Entity is not eligible — its upgrade has begun or ended (HTML
    /// §4.13.5 step 1), it has no `CustomElementState`, or its definition is not
    /// registered. Caller should return without invoking the
    /// constructor.
    Skip,
    /// Engine-bound caller should look up the constructor via
    /// `constructor_id` and run the upgrade algorithm; pass
    /// `observed_attributes` straight through to
    /// [`begin_upgrade`].
    Proceed {
        constructor_id: u64,
        observed_attributes: Vec<DomString>,
    },
}

/// Phase 1 of HTML §4.13.5 "upgrade an element": resolve the
/// registered definition for `entity` and short-circuit when the
/// entity's upgrade has begun or ended (step 1).
///
/// Pure read — does not mutate the world or the registry. The
/// returned `Vec<DomString>` clones the registry's observed-attribute
/// list because the registry mutex is released as soon as this
/// function returns.
#[must_use]
pub fn prepare_upgrade(
    dom: &EcsDom,
    registry: &CustomElementRegistry,
    entity: Entity,
) -> UpgradeResolution {
    let Ok(state) = dom.world().get::<&CustomElementState>(entity) else {
        return UpgradeResolution::Skip;
    };
    if !matches!(state.state, CEState::Undefined | CEState::Uncustomized) {
        return UpgradeResolution::Skip;
    }
    // A null-registry element is outside every registry — DOM §4.9:
    // the definition lookup against its (null) registry is always
    // null, so NO upgrade path (creation, define()-walk, insertion,
    // customElements.upgrade(), clone) may resolve a definition for
    // it. Gated here defensively so every caller of the upgrade
    // machinery inherits the rule.
    if matches!(state.registry, crate::RegistryAssociation::Null) {
        return UpgradeResolution::Skip;
    }
    let Some(def) = state.registry_key().and_then(|key| registry.get(key)) else {
        return UpgradeResolution::Skip;
    };
    // Reject a mismatched `is=` candidate the parser legitimately marked
    // (e.g. `<div is="plastic-button">` under `{ extends: "button" }`, or a
    // `<div is="my-el">` under an autonomous `define("my-el", …)`). The
    // local-name match rule lives on the definition
    // (`CustomElementDefinition::upgrade_matches_local_name`) so this VM gate
    // and the boa shell's upgrade walks share one implementation. The parser
    // cannot pre-filter it: `extends` is unknown until `define()` runs.
    let local_name = dom
        .world()
        .get::<&TagType>(entity)
        .map(|t| t.0.clone())
        .unwrap_or_default();
    if !def.upgrade_matches_local_name(&local_name) {
        return UpgradeResolution::Skip;
    }
    UpgradeResolution::Proceed {
        constructor_id: def.constructor_id,
        observed_attributes: def.observed_attributes().to_vec(),
    }
}

/// DOM §4.4 "clone a single node" routes every copy through *create
/// an element* with `synchronousCustomElements = false` — apply the
/// creation-time custom-element semantics that depend on the registry
/// to a FRESH clone subtree (Codex PR331 R14):
///
/// - §4.9 step 5.2 (async **autonomous** definition-found branch):
///   the copy is created with a **null is value** — so a source that
///   legitimately retained a creation-time `is` (created before
///   `define()`) must NOT leak it onto a clone made after the
///   definition registered. The customized-built-in branch (step 4.2)
///   passes `is` through and keeps it.
/// - step 5.2.2 / 4.4: enqueue a custom element upgrade reaction for
///   every copy whose definition lookup is non-null — returned to the
///   caller (the consumer's `SubtreeCreated` arm), which owns the
///   element queues.
///
/// Candidacy is resolved via [`prepare_upgrade`] (registry-association
/// gate + `upgrade_matches_local_name` included), so null-registry
/// clones and `is` mismatches are skipped by the same rule every other
/// upgrade path uses.
///
/// MUST only be called on the root of a `SubtreeCreated` event with the
/// cause `Clone(scope)`, with that `scope`, during its dispatch: every visited element (the set
/// and order of [`elidex_ecs::EcsDom::for_each_clone_created`]) is a
/// just-created copy, which is what makes the is-value clear safe (a
/// define()-time walk over pre-existing elements must NOT clear — those
/// legitimately retain their creation-time `is`).
pub(crate) fn apply_clone_creation_ce_semantics(
    dom: &mut EcsDom,
    registry: &CustomElementRegistry,
    clone_root: Entity,
    scope: CloneScope,
) -> Vec<Entity> {
    let mut candidates: Vec<Entity> = Vec::new();
    dom.for_each_clone_created(clone_root, scope, &mut |e| {
        if matches!(
            prepare_upgrade(dom, registry, e),
            UpgradeResolution::Proceed { .. }
        ) {
            candidates.push(e);
        }
    });
    for &entity in &candidates {
        let autonomous = {
            let Ok(state) = dom.world().get::<&CustomElementState>(entity) else {
                continue;
            };
            let Ok(tag) = dom.world().get::<&TagType>(entity) else {
                continue;
            };
            state
                .registry_key()
                .is_some_and(|key| crate::sync_autonomous_definition_matches(registry, key, &tag.0))
        };
        if autonomous {
            if let Ok(mut state) = dom.world_mut().get::<&mut CustomElementState>(entity) {
                state.is_value = None;
            }
        }
    }
    candidates
}

/// The upgrade succeeded: `entity` is custom (HTML §4.13.5 step 13).
pub fn finalize_success(dom: &mut EcsDom, entity: Entity) {
    set_state(dom, entity, CEState::Custom);
}

/// Begin the upgrade of `entity` before any page code runs: queue
/// `attributeChangedCallback` for each attribute, in list order, and
/// `connectedCallback` if the element is connected (HTML §4.13.5 steps 4, 5).
/// They run when the constructor has returned, or inside it if an operation
/// there queues an upgrade of the element again. The state becomes
/// [`CEState::Precustomized`] here, for steps 3 ("failed") and 11.2 alike.
/// The set filters observed names (HTML §4.13.7 “enqueue a custom element
/// callback reaction” step 5.2).
pub fn begin_upgrade(
    dom: &mut EcsDom,
    queues: &ElementQueues,
    registry: &CustomElementRegistry,
    entity: Entity,
    observed_attributes: &[DomString],
) {
    set_state(dom, entity, CEState::Precustomized);
    if !observed_attributes.is_empty() {
        // O(attrs) membership via HashSet — observed_attributes is
        // bounded by MAX_OBSERVED_ATTRIBUTES=1000 and typical N<20
        // so a per-upgrade HashSet alloc is cheaper than the O(attrs
        // × observed) nested linear search.
        let observed_set: std::collections::HashSet<&DomString> =
            observed_attributes.iter().collect();
        let to_enqueue: Vec<(DomString, DomString)> = match dom.world().get::<&Attributes>(entity) {
            Ok(attrs) => attrs
                .iter()
                .filter(|(name, _)| observed_set.contains(*name))
                .map(|(name, value)| (name.clone(), value.clone()))
                .collect(),
            Err(_) => Vec::new(),
        };
        for (name, value) in to_enqueue {
            enqueue_reaction(
                dom,
                queues,
                registry,
                CustomElementReaction::AttributeChanged {
                    entity,
                    name,
                    old_value: None,
                    new_value: Some(value),
                },
            );
        }
    }
    if dom.is_connected(entity) {
        enqueue_reaction(
            dom,
            queues,
            registry,
            CustomElementReaction::Connected(entity),
        );
    }
}

/// HTML §4.13.5 step 11 clears the definition and reaction queue on
/// exception and rethrows. The state remains failed (step 3) or
/// precustomized (step 11.2), depending on when the exception arose.
/// A constructor throw (11.3) or a SameValue mismatch (11.4) leaves
/// the element precustomized. This helper always sets [`CEState::Failed`]
/// (`#11-ce-upgrade-returned-object-typeerror`) and empties the element's
/// reaction queue. The element stays listed in the [`ElementQueues`]; the run
/// finds nothing on it.
pub fn finalize_failure(dom: &mut EcsDom, entity: Entity) {
    set_state(dom, entity, CEState::Failed);
}

fn set_state(dom: &mut EcsDom, entity: Entity, new_state: CEState) {
    let defined_changed = {
        let Ok(mut state) = dom.world().get::<&mut CustomElementState>(entity) else {
            return;
        };
        let previous = std::mem::replace(&mut state.state, new_state);
        if new_state == CEState::Failed {
            state.reactions.clear();
        }
        previous.is_defined() != new_state.is_defined()
    };
    // :defined can change style without touching slot assignment inputs.
    if defined_changed {
        dom.rev_version_preserving_assignment(entity);
    }
}

/// HTML §4.13.3 definition lookup: an autonomous definition must match
/// the element's local name. DOM §4.9 uses this decision when creating
/// an element with a null is value.
#[must_use]
pub fn sync_autonomous_definition_matches(
    registry: &crate::CustomElementRegistry,
    definition_name: &str,
    local_name: &str,
) -> bool {
    definition_name == local_name
        && registry
            .get(definition_name)
            .is_some_and(|def| def.upgrade_matches_local_name(local_name))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry::CustomElementDefinition;
    use elidex_ecs::Attributes;

    fn proceeds(r: &UpgradeResolution) -> bool {
        matches!(r, UpgradeResolution::Proceed { .. })
    }

    fn mark(dom: &mut EcsDom, entity: Entity, definition_name: &str) {
        let _ = dom
            .world_mut()
            .insert_one(entity, CustomElementState::undefined(definition_name));
    }

    #[test]
    fn only_crossing_the_defined_boundary_advances_the_revision() {
        let mut dom = EcsDom::new();
        let el = dom.create_element_ownerless_fixture("x-box", Attributes::default());
        mark(&mut dom, el, "x-box");
        for (next, changed) in [
            (CEState::Precustomized, false),
            (CEState::Failed, false),
            (CEState::Uncustomized, true),
            (CEState::Custom, false),
            (CEState::Undefined, true),
        ] {
            let before = dom.authored_revision();
            set_state(&mut dom, el, next);
            assert_eq!(dom.authored_revision() != before, changed, "{next:?}");
        }
    }

    #[test]
    fn customized_builtin_upgrades_only_matching_base_local_name() {
        // Codex #329 R5 (P2): the parser marks any `is=`-bearing element as a
        // candidate, but a customized built-in upgrades only when its local
        // name matches the definition's `extends` base (HTML §4.13.1.4).
        let mut dom = EcsDom::new();
        let div = dom.create_element_ownerless_fixture("div", Attributes::default());
        let button = dom.create_element_ownerless_fixture("button", Attributes::default());
        mark(&mut dom, div, "plastic-button");
        mark(&mut dom, button, "plastic-button");

        let mut registry = CustomElementRegistry::new();
        registry
            .define(CustomElementDefinition::new(
                "plastic-button".to_string(),
                1,
                vec![],
                Some("button".to_string()),
            ))
            .expect("define plastic-button");

        assert!(
            !proceeds(&prepare_upgrade(&dom, &registry, div)),
            "<div is=plastic-button> must NOT upgrade (base is <button>)"
        );
        assert!(
            proceeds(&prepare_upgrade(&dom, &registry, button)),
            "<button is=plastic-button> must upgrade"
        );
    }

    #[test]
    fn autonomous_upgrades_only_matching_tag() {
        let mut dom = EcsDom::new();
        let widget = dom.create_element_ownerless_fixture("my-widget", Attributes::default());
        let div = dom.create_element_ownerless_fixture("div", Attributes::default());
        mark(&mut dom, widget, "my-widget");
        mark(&mut dom, div, "my-widget");

        let mut registry = CustomElementRegistry::new();
        registry
            .define(CustomElementDefinition::new(
                "my-widget".to_string(),
                2,
                vec![],
                None,
            ))
            .expect("define my-widget");

        assert!(
            proceeds(&prepare_upgrade(&dom, &registry, widget)),
            "<my-widget> must upgrade"
        );
        assert!(
            !proceeds(&prepare_upgrade(&dom, &registry, div)),
            "<div is=my-widget> must NOT upgrade an autonomous definition"
        );
    }
}

#[cfg(test)]
mod clone_creation_pass_tests {
    use super::*;
    use crate::registry::CustomElementDefinition;

    fn marked(dom: &mut EcsDom, tag: &str, is: Option<&str>) -> Entity {
        let el = dom.create_element_ownerless_fixture(tag, Attributes::default());
        dom.world_mut()
            .insert_one(
                el,
                CustomElementState::for_created_element(
                    tag,
                    is.map(DomString::from).as_ref(),
                    elidex_ecs::Namespace::Html,
                )
                .unwrap(),
            )
            .unwrap();
        el
    }

    #[test]
    fn clone_keeps_is_when_same_name_builtin_definition_does_not_match() {
        let mut registry = CustomElementRegistry::new();
        registry
            .define(CustomElementDefinition::new(
                "plastic-button".to_owned(),
                1,
                vec![],
                Some("button".to_owned()),
            ))
            .unwrap();
        let mut dom = EcsDom::new();
        let el = marked(&mut dom, "plastic-button", Some("other-el"));
        let candidates =
            apply_clone_creation_ce_semantics(&mut dom, &registry, el, CloneScope::Subtree);
        assert!(candidates.is_empty());
        let state = dom.world().get::<&CustomElementState>(el).unwrap();
        assert_eq!(state.is_value(), Some(&"other-el".into()));
    }

    #[test]
    fn autonomous_defined_clone_clears_is_and_is_candidate() {
        // Codex PR331 R14 / DOM §4.9 step 5.2: the async autonomous
        // branch creates the copy with a NULL is value, and the copy
        // gets an upgrade reaction.
        let mut registry = CustomElementRegistry::new();
        registry
            .define(CustomElementDefinition::new(
                "my-el".to_string(),
                1,
                vec![],
                None,
            ))
            .unwrap();
        let mut dom = EcsDom::new();
        let el = marked(&mut dom, "my-el", Some("other-el"));
        let candidates =
            apply_clone_creation_ce_semantics(&mut dom, &registry, el, CloneScope::Subtree);
        assert_eq!(candidates, vec![el], "defined copy is an upgrade candidate");
        let state = dom.world().get::<&CustomElementState>(el).unwrap();
        assert_eq!(
            state.is_value(),
            None,
            "async autonomous creation passes a null is value (§4.9 step 5.2)"
        );
    }

    fn define_my_el(registry: &mut CustomElementRegistry, name: &str) {
        registry
            .define(CustomElementDefinition::new(
                name.to_string(),
                1,
                vec![],
                None,
            ))
            .unwrap();
    }

    #[test]
    fn self_only_scope_visits_shadow_children_not_light_children() {
        // `cloneNode(false)` of a clonable shadow host: step 5 did not run
        // (no light children created) but step 6.7 did (the shadow child
        // exists). A light child custom element in the tree is NOT part of the
        // clone, so it must not be a candidate; the shadow child is.
        let mut registry = CustomElementRegistry::new();
        define_my_el(&mut registry, "my-el");
        let mut dom = EcsDom::new();
        let host = dom.create_element_ownerless_fixture("section", Attributes::default());
        let light = marked(&mut dom, "my-el", None);
        let _ = dom.append_child(host, light);
        let sr = dom
            .attach_shadow_with_init(
                host,
                elidex_ecs::ShadowInit {
                    clonable: true,
                    ..elidex_ecs::ShadowInit::default()
                },
            )
            .unwrap();
        let shadow_child = marked(&mut dom, "my-el", None);
        let _ = dom.append_child(sr, shadow_child);
        let candidates =
            apply_clone_creation_ce_semantics(&mut dom, &registry, host, CloneScope::SelfOnly);
        assert_eq!(candidates, vec![shadow_child]);
        let subtree =
            apply_clone_creation_ce_semantics(&mut dom, &registry, host, CloneScope::Subtree);
        assert!(
            subtree.contains(&light) && subtree.contains(&shadow_child),
            "Subtree scope covers light and shadow children"
        );
    }

    #[test]
    fn template_root_contents_yield_no_candidate() {
        // Umbrella §4.3 condition 6: a `<template>` root's content fragment is
        // not a shadow-including descendant, so a defined custom element in the
        // contents gets no upgrade candidate from the clone walk. Interim
        // (the walk's shape): slot `#11-document-null-registry-adopt-reset`,
        // RC-2a plan §3.
        let mut registry = CustomElementRegistry::new();
        define_my_el(&mut registry, "my-el");
        let mut dom = EcsDom::new();
        let tpl = dom.create_element_ownerless_fixture("template", Attributes::default());
        let fragment = dom.attach_template_contents(tpl, dom.node_document_for_new_nodes(tpl));
        let inner = marked(&mut dom, "my-el", None);
        let _ = dom.append_child(fragment, inner);
        let candidates =
            apply_clone_creation_ce_semantics(&mut dom, &registry, tpl, CloneScope::Subtree);
        assert!(candidates.is_empty(), "template contents are not walked");
    }

    #[test]
    fn customized_builtin_clone_keeps_is() {
        // The customized-built-in branch (§4.9 step 4.2) passes `is`
        // through — the clone keeps it.
        let mut registry = CustomElementRegistry::new();
        registry
            .define(CustomElementDefinition::new(
                "my-btn".to_string(),
                1,
                vec![],
                Some("button".to_string()),
            ))
            .unwrap();
        let mut dom = EcsDom::new();
        let el = marked(&mut dom, "button", Some("my-btn"));
        let candidates =
            apply_clone_creation_ce_semantics(&mut dom, &registry, el, CloneScope::Subtree);
        assert_eq!(candidates, vec![el]);
        let state = dom.world().get::<&CustomElementState>(el).unwrap();
        assert_eq!(
            state.is_value(),
            Some(&"my-btn".into()),
            "built-in branch keeps is"
        );
    }

    #[test]
    fn undefined_name_keeps_is_and_no_candidate() {
        let registry = CustomElementRegistry::new();
        let mut dom = EcsDom::new();
        let el = marked(&mut dom, "my-el", Some("other-el"));
        let candidates =
            apply_clone_creation_ce_semantics(&mut dom, &registry, el, CloneScope::Subtree);
        assert!(candidates.is_empty(), "no definition → no reaction");
        let state = dom.world().get::<&CustomElementState>(el).unwrap();
        assert_eq!(state.is_value(), Some(&"other-el".into()));
    }

    #[test]
    fn null_registry_clone_untouched() {
        // prepare_upgrade's registry gate excludes null-registry
        // copies — neither candidate nor is-clear.
        let mut registry = CustomElementRegistry::new();
        registry
            .define(CustomElementDefinition::new(
                "my-el".to_string(),
                1,
                vec![],
                None,
            ))
            .unwrap();
        let mut dom = EcsDom::new();
        let el = marked(&mut dom, "my-el", Some("other-el"));
        dom.world_mut()
            .get::<&mut CustomElementState>(el)
            .unwrap()
            .registry = crate::RegistryAssociation::Null;
        let candidates =
            apply_clone_creation_ce_semantics(&mut dom, &registry, el, CloneScope::Subtree);
        assert!(candidates.is_empty());
        let state = dom.world().get::<&CustomElementState>(el).unwrap();
        assert_eq!(state.is_value(), Some(&"other-el".into()));
    }
}
