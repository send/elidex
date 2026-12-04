//! Pseudo-element (`::before`/`::after`) generation for style resolution.

use elidex_css::media::MediaEnvironment;
use elidex_css::PseudoElement;
use elidex_ecs::{EcsDom, Entity, PseudoElementMarker};
use elidex_plugin::{ComputedStyle, ContentValue, Display};

use crate::cascade::collect_and_cascade_pseudo;
use crate::resolve::{build_style_for_subject, ResolveContext, StyleSubject};

/// Remove all pseudo-element child entities from a parent.
///
/// Called before generating new pseudo-elements to avoid stale entities
/// from a previous style resolution pass.
pub(crate) fn remove_pseudo_entities(dom: &mut EcsDom, parent: Entity) -> bool {
    for child in dom.checked_physical_children(parent).0 {
        if dom.world().get::<&PseudoElementMarker>(child).is_ok() && !dom.destroy_entity(child) {
            return false;
        }
    }
    true
}

/// Generate a pseudo-element entity (`::before` or `::after`) if the
/// originating element has matching CSS rules with non-empty content.
#[allow(clippy::too_many_arguments)]
pub(crate) fn generate_pseudo_entity(
    dom: &mut EcsDom,
    entity: Entity,
    stylesheets: crate::cascade::ElementSheets<'_>,
    shadow: &crate::cascade::ShadowCascade<'_>,
    parent_style: &ComputedStyle,
    ctx: &ResolveContext,
    media_env: &MediaEnvironment,
    effective_parent: Option<Display>,
    pseudo: PseudoElement,
) {
    // CSS Shadow 1 §3.2.4: a tree-abiding pseudo following ::slotted() belongs to
    // the admitted leaf when its origin and argument match.
    let winners = collect_and_cascade_pseudo(entity, dom, stylesheets, pseudo, shadow, media_env);
    if winners.is_empty() {
        return;
    }

    // Build computed style for the pseudo-element (inherits from originating element).
    let mut resolved = crate::resolve::resolve_candidates(&winners, parent_style);
    let custom = std::mem::take(&mut resolved.custom);
    let winners = resolved.ordinary();
    let mut pe_style = build_style_for_subject(
        &winners,
        parent_style,
        ctx,
        StyleSubject::Element,
        effective_parent,
    );

    pe_style.custom_properties = custom;

    // CSS Generated Content §2: on pseudo-elements, `content: normal` computes
    // to `none`.  Both `normal` and `none` suppress generation.
    if !matches!(pe_style.content, ContentValue::Items(_)) {
        return;
    }

    // Create the entity with empty text — the pre-layout generated-content pass
    // (`generated_content::resolve_generated_content`) is the single resolver of
    // `content` (string / attr() / counter() / counters()) and fills the
    // `TextContent` in document order. `create_text_with_owner` gives the
    // entity a `TreeRelation` (required for `append_child` /
    // `destroy_entity`) and the originating element's node document.
    let owner = dom.node_document_for_new_nodes(entity);
    let pe_entity = dom.create_text_with_owner(String::new(), owner);
    let _ = dom.world_mut().insert_one(pe_entity, pe_style);
    let _ = dom.world_mut().insert_one(pe_entity, PseudoElementMarker);

    // Insert as first child (::before) or last child (::after).
    match pseudo {
        PseudoElement::Before => {
            let first_child = dom.get_first_child(entity);
            if let Some(fc) = first_child {
                let _ = dom.insert_before(entity, pe_entity, fc);
            } else {
                let _ = dom.append_child(entity, pe_entity);
            }
        }
        PseudoElement::After => {
            let _ = dom.append_child(entity, pe_entity);
        }
    }
}
