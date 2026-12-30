//! DOM tree walking for style resolution.

use std::sync::Arc;

use elidex_css::media::MediaEnvironment;
use elidex_css::{parse_stylesheet_with_registry, Declaration, Origin, PseudoElement, Stylesheet};
use elidex_css_anim::resolve::{resolve_anim_property, ANIM_LONGHAND_NAMES};
use elidex_css_anim::style::AnimStyle;
use elidex_ecs::{EcsDom, Entity, Namespace, PseudoElementMarker};
use elidex_plugin::component_values::ComputedCustomProperties;
use elidex_plugin::{ComputedStyle, CssValue, Display, Overflow, ViewportOverflow};

use crate::cascade::{
    collect_and_cascade, get_inline_declarations, ElementSheets, ShadowCascade, SlotRuleScope,
};
use crate::pseudo::{generate_pseudo_entity, remove_pseudo_entities};
use crate::resolve::{build_style_for_subject, ResolveContext, StyleSubject};

mod traversal;
pub(crate) use traversal::{resolve_path, walk_tree};

/// Shared inputs and the current inheritance context for style resolution.
pub(crate) struct WalkState<'a> {
    pub ctx: ResolveContext,
    /// The media-query environment (`@media` cascade gate, CSS Conditional §2).
    /// `Copy`, built once per resolve from the same `viewport` device-fact
    /// `ctx` derives from (a derived view, not a competing SoT). Constant across
    /// the walk — unlike `ctx`, it is not recomputed per level.
    pub media_env: MediaEnvironment,
    pub hint_generator: &'a dyn Fn(Entity, &EcsDom) -> Vec<Declaration>,
    pub active_slots: std::collections::HashSet<Entity>,
    pub effective_parent: Option<Display>,
    pub document_element: Option<Entity>,
    pub total_shadow_css: &'a mut usize,
}

#[cfg(test)]
mod source_tests;

/// Build an `AnimStyle` from cascade winners if any animation/transition properties are set.
///
/// Returns `Some(AnimStyle)` when at least one animation/transition property was found
/// in the winners map, `None` otherwise (to avoid inserting empty ECS components).
fn build_anim_style_from_winners(
    winners: &std::collections::HashMap<&str, &CssValue>,
) -> Option<AnimStyle> {
    let mut style = AnimStyle::default();
    let mut found = false;

    for &name in ANIM_LONGHAND_NAMES {
        if let Some(&value) = winners.get(name) {
            resolve_anim_property(name, value, &mut style);
            found = true;
        }
    }

    if found {
        Some(style)
    } else {
        None
    }
}

/// Returns whether the entity is a generated pseudo-element. The style walk
/// skips these already-styled entities, and shadow stylesheet collection
/// excludes their generated text from the authored CSS.
fn is_generated_pseudo(dom: &EcsDom, entity: Entity) -> bool {
    dom.world().get::<&PseudoElementMarker>(entity).is_ok()
}

/// CSS Display 3 §2.8 (The Root Element’s Principal Box) takes priority
/// over the unusual-element rules in the informative Appendix B.
fn element_subject(dom: &EcsDom, entity: Entity, document_element: Option<Entity>) -> StyleSubject {
    if Some(entity) == document_element {
        return StyleSubject::DocumentElement;
    }
    let suppress = match dom.namespace_of(entity) {
        Namespace::Html => dom.with_tag_name(entity, |tag| {
            matches!(
                tag,
                Some(
                    "br" | "wbr"
                        | "meter"
                        | "progress"
                        | "canvas"
                        | "embed"
                        | "object"
                        | "audio"
                        | "iframe"
                        | "img"
                        | "video"
                        | "frame"
                        | "frameset"
                        | "input"
                        | "textarea"
                        | "select"
                )
            )
        }),
        Namespace::MathMl => true,
        Namespace::Svg => !svg_keeps_contents(dom, entity),
    };
    if suppress {
        StyleSubject::SuppressedContents
    } else {
        StyleSubject::Element
    }
}

/// CSS Display 3 Appendix B (SVG Elements). SVG 2 §§5.2.1 and 3.2.1
/// intersect container and renderable elements. A symbol would require
/// a use-instance root, which this engine does not construct. SVG 2
/// §11.1.1 defines the two text content child elements.
fn svg_keeps_contents(dom: &EcsDom, entity: Entity) -> bool {
    dom.with_tag_name(entity, |tag| match tag {
        Some("a" | "g" | "switch" | "textPath" | "tspan" | "use") => true,
        // Recheck CSS box layout after reparenting on every style pass.
        Some("svg") => dom.get_parent(entity).is_some_and(|parent| {
            dom.namespace_of(parent) == Namespace::Svg
                && dom.with_tag_name(parent, |name| {
                    name.is_some_and(|tag| tag != "foreignObject")
                })
        }),
        _ => false,
    })
}

/// Resolve the style of one node without writing it: the style, the animation declarations
/// and the font context for descendants. A node that is no element passes on what it got.
fn resolve_style(
    dom: &EcsDom,
    entity: Entity,
    stylesheets: ElementSheets<'_>,
    parent_style: &ComputedStyle,
    state: &WalkState<'_>,
    shadow_cascade: &ShadowCascade<'_>,
) -> (ComputedStyle, Option<AnimStyle>, ResolveContext) {
    if !dom.is_element(entity) {
        return (parent_style.clone(), None, state.ctx);
    }
    let subject = element_subject(dom, entity, state.document_element);
    let (mut style, anim_style) = compute_element_style(
        dom,
        entity,
        stylesheets,
        parent_style,
        &state.ctx,
        &state.media_env,
        state.hint_generator,
        shadow_cascade,
        subject,
        state.effective_parent,
    );
    let element_ctx = subject.after_font_size(&state.ctx, style.font_size);
    // Apply implicit list-item counters for <ol>, <ul>, <li> (CSS Lists 3 §4.6).
    crate::counter::apply_implicit_list_counters_from_dom(dom, entity, &mut style);
    (style, anim_style, element_ctx)
}

/// Resolve style for a single entity and attach it as a `ComputedStyle` component.
///
/// For element nodes: runs cascade (with shadow cascade context), resolves values,
/// generates pseudo-elements, and attaches `ComputedStyle`.
/// For non-element nodes: inherits the parent style.
///
/// Return the parent style and the font context for descendants.
fn resolve_and_attach_style(
    dom: &mut EcsDom,
    entity: Entity,
    stylesheets: ElementSheets<'_>,
    parent_style: &ComputedStyle,
    state: &WalkState<'_>,
    shadow_cascade: &ShadowCascade<'_>,
) -> (ComputedStyle, ResolveContext) {
    if !dom.is_element(entity) {
        return (parent_style.clone(), state.ctx);
    }

    // Remove stale pseudo-element entities from previous resolution
    // BEFORE cascade, so :empty and other structural pseudo-classes
    // don't see generated content children.
    let pseudos_removed = remove_pseudo_entities(dom, entity);

    let (style, anim_style, element_ctx) = resolve_style(
        dom,
        entity,
        stylesheets,
        parent_style,
        state,
        shadow_cascade,
    );

    // Attach ComputedStyle to the entity.
    dom.put_style_output(entity, style.clone());

    // Attach AnimStyle if any animation/transition properties are set,
    // or remove stale AnimStyle so transition detection stops running.
    if let Some(anim_style) = anim_style {
        let _ = dom.world_mut().insert_one(entity, anim_style);
    } else {
        let _ = dom
            .world_mut()
            .remove_one::<elidex_css_anim::style::AnimStyle>(entity);
    }

    // Only generate pseudo-elements for visible elements.
    if pseudos_removed && style.display != Display::None {
        for pseudo in [PseudoElement::Before, PseudoElement::After] {
            generate_pseudo_entity(
                dom,
                entity,
                stylesheets,
                shadow_cascade,
                &style,
                &element_ctx,
                &state.media_env,
                child_display(style.display, state.effective_parent),
                pseudo,
            );
        }
    }

    (style, element_ctx)
}

#[allow(clippy::too_many_arguments)]
fn compute_element_style(
    dom: &EcsDom,
    entity: Entity,
    stylesheets: ElementSheets<'_>,
    parent_style: &ComputedStyle,
    ctx: &ResolveContext,
    media_env: &MediaEnvironment,
    hint_generator: &dyn Fn(Entity, &EcsDom) -> Vec<Declaration>,
    shadow_cascade: &ShadowCascade<'_>,
    subject: StyleSubject,
    effective_parent: Option<Display>,
) -> (ComputedStyle, Option<AnimStyle>) {
    // Collect inline style declarations.
    let inline_decls = get_inline_declarations(entity, dom);

    // Generate presentational hints for this entity.
    let extra_decls = hint_generator(entity, dom);

    // Cascade: collect matching declarations and determine winners.
    let mut winners = collect_and_cascade(
        entity,
        dom,
        stylesheets,
        &inline_decls,
        &extra_decls,
        shadow_cascade,
        media_env,
    );

    crate::cascade::collect_th_alignment(
        &mut winners,
        dom,
        entity,
        parent_style,
        stylesheets.depth,
    );

    // Build resolve context with parent's font-size.
    let element_ctx = ctx.with_em_base(parent_style.font_size);

    // Resolve values → ComputedStyle.
    let resolved =
        crate::resolve::resolve_in_context(&winners, parent_style, false, stylesheets.base);
    let winners = resolved.ordinary();
    let mut style = build_style_for_subject(
        &winners,
        parent_style,
        &element_ctx,
        subject,
        effective_parent,
    );

    let animation = build_anim_style_from_winners(&winners);
    style.custom_properties = if Arc::ptr_eq(&resolved.custom, &parent_style.custom_properties) {
        resolved.custom
    } else {
        same_or_new(dom, entity, resolved.custom)
    };

    (style, animation)
}

/// The map of custom properties that `entity` has, when it equals `new`. The descendants inherit
/// the pointer, so comparing their styles with the ones they have needs no look into the map.
fn same_or_new(
    dom: &EcsDom,
    entity: Entity,
    new: Arc<ComputedCustomProperties>,
) -> Arc<ComputedCustomProperties> {
    match dom.world().get::<&ComputedStyle>(entity) {
        Ok(style) if style.custom_properties == new => Arc::clone(&style.custom_properties),
        _ => new,
    }
}

pub(crate) fn preliminary_root(
    dom: &mut EcsDom,
    sheets: &[&Stylesheet],
    ctx: &ResolveContext,
    media: &MediaEnvironment,
    hints: &dyn Fn(Entity, &EcsDom) -> Vec<Declaration>,
) -> ComputedStyle {
    let parent = ctx.initial_style();
    let Some(root) = dom.document_root().and_then(|r| dom.first_element_child(r)) else {
        return parent;
    };
    remove_pseudo_entities(dom, root);
    let sheet = host_stylesheet(dom, root, &mut 0);
    let shadow = ShadowCascade {
        host: sheet.as_ref(),
        slots: &[],
    };
    compute_element_style(
        dom,
        root,
        ElementSheets::document(sheets),
        &parent,
        ctx,
        media,
        hints,
        &shadow,
        StyleSubject::DocumentElement,
        None,
    )
    .0
}

fn child_display(display: Display, incoming: Option<Display>) -> Option<Display> {
    if display == Display::Contents {
        incoming
    } else {
        Some(display)
    }
}

pub(super) fn host_stylesheet(
    dom: &EcsDom,
    host: Entity,
    total_css: &mut usize,
) -> Option<Stylesheet> {
    let root = dom.checked_shadow_root(host).ok()??;
    let css = collect_shadow_styles(dom, root, total_css);
    if css.trim_matches([' ', '\t', '\r', '\n', '\x0c']).is_empty() {
        // Some still marks a shadow boundary for the tree walk.
        return Some(Stylesheet {
            origin: Origin::Author,
            ..Stylesheet::default()
        });
    }
    Some(parse_stylesheet_with_registry(
        &css,
        Origin::Author,
        crate::default_css_property_registry(),
    ))
}

/// Maximum total CSS text size collected across all shadow roots (1 MB).
///
/// This limit is global (tracked via a cumulative counter passed through
/// the style walk), preventing deeply nested shadow trees from allocating
/// unbounded CSS text.
const MAX_SHADOW_CSS_SIZE: usize = 1_000_000;

fn collect_shadow_styles(dom: &EcsDom, shadow_root: Entity, total_css: &mut usize) -> String {
    let mut css = String::new();
    let mut remaining = dom.world().len();
    let mut stack = vec![dom.checked_physical_children(shadow_root).0.into_iter()];
    while let Some(children) = stack.last_mut() {
        let Some(child) = children.next() else {
            stack.pop();
            continue;
        };
        if remaining == 0 || *total_css + css.len() >= MAX_SHADOW_CSS_SIZE {
            break;
        }
        remaining -= 1;
        if dom.has_tag(child, "style") {
            css.push_str(&dom.child_text_content(child).to_scalar());
        } else {
            stack.push(dom.checked_physical_children(child).0.into_iter());
        }
    }
    *total_css += css.len();
    css
}

// ---------------------------------------------------------------------------
// Root overflow propagation (CSS Overflow L3 §3.1)
// ---------------------------------------------------------------------------

/// Find the `<html>` child of `document`.
fn find_html_child(dom: &EcsDom, document: Entity) -> Option<Entity> {
    dom.children(document)
        .into_iter()
        .find(|&child| dom.has_tag(child, "html"))
}

/// Find the first `<body>` child of `html`.
fn find_body_child(dom: &EcsDom, html: Entity) -> Option<Entity> {
    dom.children(html)
        .into_iter()
        .find(|&child| dom.has_tag(child, "body"))
}

/// The element whose overflow the viewport takes (CSS Overflow L3 §3.1), with that overflow:
///
/// 1. `<html>`, where it is not visible on both axes;
/// 2. otherwise its first `<body>` child, under the same condition.
///
/// Neither, where one that is asked has no style or `display: none`.
pub(crate) fn overflow_source(
    dom: &EcsDom,
    document: Entity,
    style: impl Fn(Entity) -> Option<(Display, Overflow, Overflow)>,
) -> Option<(Entity, Overflow, Overflow)> {
    let propagates = |x, y| x != Overflow::Visible || y != Overflow::Visible;
    let rendered = |entity| style(entity).filter(|(display, ..)| *display != Display::None);

    let html = find_html_child(dom, document)?;
    let (_, x, y) = rendered(html)?;
    if propagates(x, y) {
        return Some((html, x, y));
    }
    let body = find_body_child(dom, html)?;
    let (_, x, y) = rendered(body)?;
    propagates(x, y).then_some((body, x, y))
}

/// What [`overflow_source`] asks of a style.
pub(crate) fn overflow_of(style: &ComputedStyle) -> (Display, Overflow, Overflow) {
    (style.display, style.overflow_x, style.overflow_y)
}

/// The used overflow of the element that the viewport took it from.
pub(crate) fn reset_overflow(style: &mut ComputedStyle) {
    style.overflow_x = Overflow::Visible;
    style.overflow_y = Overflow::Visible;
}

/// Propagate root element overflow to the viewport (CSS Overflow L3 §3.1). The default is
/// auto/auto. Viewport normalization: `visible` → `auto`, `clip` → `hidden`.
pub(crate) fn propagate_root_overflow(dom: &mut EcsDom, document: Entity) -> ViewportOverflow {
    let source = overflow_source(dom, document, |entity| {
        dom.world()
            .get::<&ComputedStyle>(entity)
            .ok()
            .map(|style| overflow_of(&style))
    });
    let Some((entity, x, y)) = source else {
        return ViewportOverflow::default();
    };
    dom.edit_style_output(entity, reset_overflow);
    ViewportOverflow::from_propagated(x, y)
}
