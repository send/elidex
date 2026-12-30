//! Pseudo-element (`::before`/`::after`) generation for style resolution.

use elidex_css::media::MediaEnvironment;
use elidex_css::PseudoElement;
use elidex_ecs::{BackgroundOwner, EcsDom, Entity, PseudoElementMarker};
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

    let pe_style = resolve_pseudo_style(
        &winners,
        parent_style,
        ctx,
        effective_parent,
        stylesheets.base,
    );

    // CSS Content 3 §1: only a content list generates this pseudo-element.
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
    dom.put_style_output(pe_entity, pe_style);
    let _ = dom.world_mut().insert(
        pe_entity,
        match pseudo {
            PseudoElement::Before => (PseudoElementMarker::Before, BackgroundOwner::before(entity)),
            PseudoElement::After => (PseudoElementMarker::After, BackgroundOwner::after(entity)),
        },
    );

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

/// Resolve the pair's computed values before deciding whether it generates content.
fn resolve_pseudo_style(
    winners: &[crate::cascade::CascadeEntry<'_>],
    parent_style: &ComputedStyle,
    ctx: &ResolveContext,
    effective_parent: Option<Display>,
    base: Option<(&url::Url, &std::cell::Cell<bool>)>,
) -> ComputedStyle {
    // Build computed style for the pseudo-element (inherits from originating element).
    let resolved = crate::resolve::resolve_in_context(winners, parent_style, false, base);
    let winners = resolved.ordinary();
    let mut pe_style = build_style_for_subject(
        &winners,
        parent_style,
        ctx,
        StyleSubject::BeforeOrAfter,
        effective_parent,
    );

    pe_style.custom_properties = resolved.custom;

    pe_style
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cascade::{ElementSheets, ShadowCascade};
    use elidex_css::{parse_stylesheet, Origin};
    use elidex_ecs::Attributes;
    use elidex_plugin::ContentItem;

    #[test]
    fn pair_content_before_generation() {
        let mut dom = EcsDom::new();
        let div = dom.create_element_ownerless_fixture("div", Attributes::default());
        let items = ContentValue::Items(vec![ContentItem::String("kept".into())]);
        for (declaration, inherited, expected) in [
            ("color: red", ContentValue::Normal, ContentValue::None),
            ("content: normal", ContentValue::Normal, ContentValue::None),
            ("content: initial", items.clone(), ContentValue::None),
            ("content: unset", items.clone(), ContentValue::None),
            ("content: inherit", ContentValue::Normal, ContentValue::None),
            ("content: inherit", items.clone(), items.clone()),
        ] {
            let sheet = parse_stylesheet(
                &format!("div::before, div::after {{ {declaration} }}"),
                Origin::Author,
            );
            let parent = ComputedStyle {
                content: inherited,
                ..ComputedStyle::default()
            };
            let sheets = [&sheet];
            for pseudo in [PseudoElement::Before, PseudoElement::After] {
                let candidates = collect_and_cascade_pseudo(
                    div,
                    &dom,
                    ElementSheets::document(&sheets),
                    pseudo,
                    &ShadowCascade::default(),
                    &MediaEnvironment::default(),
                );
                assert!(!candidates.is_empty(), "{declaration}");
                let style = resolve_pseudo_style(
                    &candidates,
                    &parent,
                    &ResolveContext::default(),
                    None,
                    None,
                );
                assert_eq!(style.content, expected, "{declaration}");
            }
        }
    }
}
