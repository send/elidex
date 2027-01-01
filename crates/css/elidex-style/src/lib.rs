//! Style resolution engine (cascade, inheritance, computed values) for elidex.
//!
//! Combines parsed stylesheets with the ECS-based DOM tree to produce
//! computed style values for each element.
//!
//! # Usage
//!
//! ```ignore
//! use elidex_style::resolve_styles;
//!
//! use elidex_plugin::Size;
//! resolve_styles(&mut dom, &[&author_stylesheet], Size::new(1920.0, 1080.0));
//! ```

pub mod cascade;
pub mod counter;
pub mod generated_content;
pub mod inherit;
pub mod page;
mod pseudo;
pub mod resolve;
pub mod sheets;
#[cfg(test)]
mod slot;
pub mod ua;
mod walk;

#[cfg(test)]
mod tests;

use std::sync::{Arc, OnceLock};

use elidex_css::media::{MediaEnvironment, Medium};
use elidex_css::{Declaration, Stylesheet};
use elidex_ecs::{EcsDom, Entity};
use elidex_plugin::{ComputedStyle, CssPropertyRegistry, CssValue, Size};

pub use elidex_plugin::ViewportOverflow;
pub use generated_content::resolve_generated_content;
pub use resolve::{dimension_to_css_value, get_computed_initial, get_computed_with_registry};

/// Build the CSS property registry with all standard property handlers.
#[must_use]
pub fn create_css_property_registry() -> CssPropertyRegistry {
    let mut registry = CssPropertyRegistry::new();
    elidex_css_box::BoxHandler::register(&mut registry);
    elidex_css_text::TextHandler::register(&mut registry);
    elidex_css_flex::FlexHandler::register(&mut registry);
    elidex_css_grid::GridHandler::register(&mut registry);
    elidex_css_table::TableHandler::register(&mut registry);
    elidex_css_float::FloatHandler::register(&mut registry);
    elidex_css_anim::AnimHandler::register(&mut registry);
    elidex_css_background::BackgroundHandler::register(&mut registry);
    elidex_css_transform::TransformHandler::register(&mut registry);
    elidex_css_multicol::MulticolHandler::register(&mut registry);
    registry
}

/// Default CSS property registry, lazily initialized.
fn shared_default_registry() -> &'static Arc<CssPropertyRegistry> {
    static DEFAULT_REGISTRY: OnceLock<Arc<CssPropertyRegistry>> = OnceLock::new();
    DEFAULT_REGISTRY.get_or_init(|| Arc::new(create_css_property_registry()))
}

/// Returns the default CSS property registry.
#[must_use]
pub fn default_css_property_registry() -> &'static CssPropertyRegistry {
    shared_default_registry()
}

/// Extract a property's computed value into a [`CssValue`].
///
/// Convenience wrapper over [`get_computed_with_registry`] using the default registry.
#[must_use]
pub fn get_computed(property: &str, style: &ComputedStyle) -> CssValue {
    resolve::get_computed_with_registry(property, style, default_css_property_registry())
}

/// The **value-kind** of a shorthand component longhand, classified on its
/// *serialized string* for the CSSOM §6.7.2 step 1.2 gate below.
///
/// The gate serves BOTH the inline `el.style` path and the rule path, and
/// `InlineStyle` is a string-backed CSSOM store (`InlineDeclaration { value:
/// String }`) — the inline path can only surface serialized strings, never a
/// `CssValue`. So the single property-agnostic gate must classify the common
/// denominator (strings). Tokenization preserves function identity inside nested values.
enum Kind {
    /// A concrete component value (`5px`, `hidden`, `red`).
    Physical,
    /// A CSS-wide keyword (CSS Cascade 5 §7.3).
    CssWide,
    /// An unsubstituted `var()` — css-variables-1 §3 *the var() notation* / §2.2
    /// *Guaranteed-Invalid Values*: a var-carrying value is not substituted
    /// until computed-value time, so its specified-value serialization is not a
    /// concrete component.
    Var,
}

/// Classify a serialized component value string into its [`Kind`].
///
/// Recognizes decoded var functions in component values, then
/// exact-matches the CSS-wide keyword set with `eq_ignore_ascii_case` without retaining the tokens.
fn value_kind(v: &str) -> Kind {
    if elidex_plugin::component_values::ComponentValues::inspect_variables(v) == Some(true) {
        Kind::Var
    } else if elidex_plugin::is_css_wide_keyword(v) {
        Kind::CssWide
    } else {
        Kind::Physical
    }
}

/// CSSOM §6.7.2 step 1.2 ("if the shorthand cannot exactly represent the values
/// of all the properties in list, return the empty string") applied by
/// component value-kind:
/// - any unresolved var()        → Some("")   (not a concrete component pre-substitution)
/// - all the same CSS-wide kw     → Some(kw)   (the shorthand IS that keyword)
/// - mixed different CSS-wide kw   → Some("")   (cannot exactly represent)
/// - a CSS-wide kw mixed with a physical value → Some("")   (cannot exactly represent)
/// - all physical                 → None       (defer to the family collapse)
fn value_kind_gate(pairs: &[(&str, &str)]) -> Option<String> {
    let mut csswide = 0usize;
    for (_, v) in pairs {
        match value_kind(v) {
            Kind::Var => return Some(String::new()), // any var ⇒ "" regardless of siblings
            Kind::CssWide => csswide += 1,
            Kind::Physical => {}
        }
    }
    if csswide == 0 {
        return None; // all physical → the family collapse runs below
    }
    // ≥1 CSS-wide, no var: the shorthand IS the keyword only when every component
    // is that same keyword; a physical sibling or a differing keyword ⇒ "".
    let first = pairs[0].1;
    if csswide == pairs.len() && pairs.iter().all(|(_, v)| v.eq_ignore_ascii_case(first)) {
        return Some(first.to_ascii_lowercase()); // §6.7.2 keyword serialization
    }
    Some(String::new()) // mixed CSS-wide, or CSS-wide + physical → cannot represent
}

/// Reconstruct a CSS **shorthand** value from its longhand declarations —
/// CSSOM §6.6.1 `getPropertyValue`, the single canonical entry used by BOTH the
/// inline `el.style` path and the rule `cssRule.style` path.
///
/// The declaration block stores **longhands** (the parser expands shorthands,
/// defaulting omitted components to their initial value), so a shorthand getter
/// must rebuild the shorthand string. `get` maps a longhand name to its
/// `(serialized value, important flag)`.
///
/// This coordinator owns only the **property-agnostic** CSSOM §6.6.1 checks:
///
/// 1. `property` is a shorthand (else `None` — the caller reads it directly);
/// 2. **every** mapped longhand is present (a missing one makes the shorthand
///    non-serializable);
/// 3. the longhands' `!important` flags are **uniform** (a mixed block yields
///    `""`). Note this is *uniformity*, not "all important" —
///    `getPropertyPriority` checks all-important; the value getter checks
///    all-equal.
///
/// The per-family **collapse** (CSSOM §6.7.2 "serialize a CSS value") is then
/// dispatched to the property's own [`CssPropertyHandler::serialize_shorthand`],
/// which owns that family's grammar and — for omit-initial families — its own
/// `initial_value` (single source of truth; initials are never duplicated).
///
/// Returns `None` when the shorthand is not serializable or the owning handler
/// does not cover it; the caller maps `None` to the empty string (CSSOM-valid).
///
/// [`CssPropertyHandler::serialize_shorthand`]: elidex_plugin::CssPropertyHandler::serialize_shorthand
#[must_use]
pub fn serialize_shorthand_value(
    registry: &CssPropertyRegistry,
    property: &str,
    get: impl Fn(&str) -> Option<(String, bool)>,
) -> Option<String> {
    let family = elidex_css::shorthand_family(property, Some(registry))?;
    let longhands = family.members;
    // §6.6.1: every mapped longhand must be present.
    let decls: Vec<(String, bool)> = longhands
        .iter()
        .map(|lh| get(lh))
        .collect::<Option<Vec<_>>>()?;

    // §6.6.1: the important flags must be uniform (all-important OR all-normal).
    let first_important = decls[0].1;
    if !decls
        .iter()
        .all(|(_, important)| *important == first_important)
    {
        return None;
    }

    // Build the (longhand, value) component pairs read by BOTH the value-KIND
    // gate and the family collapse.
    let pairs: Vec<(&str, &str)> = longhands
        .iter()
        .map(String::as_str)
        .zip(decls.iter().map(|(value, _)| value.as_str()))
        .collect();

    // CSS Values 5 #pending-substitution-value requires all members to
    // originate in the same pending shorthand. Until the block tracks
    // provenance (#11-shorthand-direct-decl-cascade-order), preserve the
    // caller's direct read of a whole pending shorthand.
    if family.registered_handler.is_some() && get(property).is_some() {
        return None;
    }
    // Builtin families dispatch via their first longhand.
    let collapsed = family
        .registered_handler
        .or_else(|| registry.resolve(&longhands[0]))?
        .serialize_shorthand(property, &pairs);
    let Some(collapsed) = collapsed else {
        // Registered families expand CSS-wide values even when their physical
        // shorthand serializer is unavailable. Preserve a pending direct entry.
        return if family.registered_handler.is_some() {
            value_kind_gate(&pairs)
        } else {
            None
        };
    };

    // Covered. CSSOM §6.7.2 step 1.2 — value-KIND gate (property-agnostic).
    // Override the pure string-equality collapse when a component's KIND (an
    // unresolved `var()`, or a CSS-wide keyword — uniform, mixed, or with a
    // physical sibling) cannot be represented; `None` = all-physical → keep the
    // collapse. This stops the collapse helpers from emitting an invalid,
    // non-round-tripping shorthand (`"initial 5px"`, `"var(--x) 0px 0px"`).
    Some(value_kind_gate(&pairs).unwrap_or(collapsed))
}

/// Serialize a property's CSSOM **resolved value** (CSSOM-1 §9 +
/// §6.7.2 "serialize a CSS value") — the string `getComputedStyle`
/// returns.
///
/// This differs from `get_computed(..).to_css_string()` (the *declared*
/// value serialization) for colors and the background shorthand.
///
/// - CSSOM §6.7.2 reconstructs `background` from its eight resolved
///   longhands. A direct computed lookup has no stored shorthand.
///
/// - A concrete [`CssValue::Color`] serializes in the CSSOM resolved/used
///   form `rgb()` / `rgba()` (CSS Color 4 §16.2.2) via
///   [`CssColor::to_resolved_value_string`][elidex_plugin::CssColor::to_resolved_value_string],
///   not the declared `#rrggbb` form.
/// - A residual `currentcolor` keyword (CSSOM-1 §9: a color longhand's
///   resolved value is its *used* value) resolves to the element's own
///   `color`. This is reachable today only via `text-decoration-color`
///   whose `None` field surfaces `currentcolor` — every other color
///   longhand is already concretized to a `CssColor` during the cascade.
///   Any future color longhand whose used value is the element color
///   inherits this resolution for free.
///
/// Every other longhand delegates to the unchanged declared-value
/// serializer [`CssValue::to_css_string`].
///
/// KNOWN GAP — list separators (slot `#11-cssvalue-list-separator-fidelity`):
/// list-valued resolved values are delegated to `to_css_string`, whose
/// `List` arm comma-joins regardless of property. That is wrong for
/// space-separated list properties (grid track
/// lists, …) — the correct separator is property-specific. Two ways to
/// close it:
/// - **(D)** give `CssValue::List` separator semantics (type-level
///   redesign, ~30 sites / 6 crates — the slot's primary scope; also fixes
///   the *declared*-value path / `cssText`).
/// - **(G)** since this fn already receives `property`, a property→separator
///   classification could be applied to the `List` case *here*, fixing the
///   resolved-value (getComputedStyle) path without a type change — lighter,
///   but resolved-value-only (declared-value path stays wrong) and needs a
///   CSS-wide property classification (edge-dense → its own plan-review).
///
/// Either way the fix lands in the engine, NOT in consumers: the WPT harness
/// (`elidex-wpt`) mirrors this serializer verbatim, so fixing it here fixes
/// the harness in lockstep (a harness-local list serializer was tried and
/// removed as an incomplete-by-construction generator layer — PR #385).
#[must_use]
pub fn serialize_resolved_value(property: &str, style: &ComputedStyle) -> String {
    if matches!(
        property,
        "background" | "border-width" | "border-style" | "border-color"
    ) || elidex_plugin::css_resolve::place_members(property).is_some()
    {
        return serialize_shorthand_value(default_css_property_registry(), property, |member| {
            // Computed styles have no direct pending shorthand entry.
            (member != property).then(|| (serialize_resolved_value(member, style), false))
        })
        .unwrap_or_default();
    }
    match get_computed(property, style) {
        CssValue::Color(c) => c.to_resolved_value_string(),
        CssValue::Keyword(ref k) if k.eq_ignore_ascii_case("currentcolor") => {
            style.color.to_resolved_value_string()
        }
        other => other.to_css_string(),
    }
}

/// CSS Sizing 3 §3.2 (#valdef-width-auto). An automatic minimum resolves
/// to zero on CSS2 boxes and on elements without a box. When elidex adds
/// the aspect-ratio property, boxes with a preferred ratio must also keep
/// auto. Flex and grid items keep the keyword on both axes, even
/// when blockification changed their display (Flexbox §4, Grid 2 §6).
fn keeps_auto_minimum(
    dom: &EcsDom,
    target: Entity,
    style: &ComputedStyle,
    ancestors: Ancestors<'_>,
) -> bool {
    use elidex_plugin::{Display, Position};
    if matches!(style.display, Display::None | Display::Contents) {
        return false;
    }
    let mut keeps = resolve::is_item_container(style.display) || style.display == Display::FlowRoot;
    let mut needs_parent =
        !keeps && !matches!(style.position, Position::Absolute | Position::Fixed);
    let mut node = target;
    let mut above = ancestors.above_target();
    // CSS Display 3 §2.5. Skip contents when finding the box parent, but
    // keep checking for an ancestor suppressing the entire subtree.
    for _ in 0..=elidex_ecs::MAX_ANCESTOR_DEPTH {
        let Some(parent) = dom.flat_tree_parent(node) else {
            return false;
        };
        if dom.is_document_root(parent) {
            return keeps;
        }
        let Some(display) = above(dom, parent) else {
            return false;
        };
        if display == Display::None {
            return false;
        }
        if needs_parent && display != Display::Contents {
            keeps = resolve::is_item_container(display);
            needs_parent = false;
        }
        if !keeps && !needs_parent {
            return false;
        }
        node = parent;
    }
    false
}

/// CSSOM §9 and CSS Transforms 1 §4. Only these properties require screen geometry.
#[must_use]
pub fn needs_screen_geometry(property: &str) -> bool {
    matches!(property, "width" | "transform-origin")
}

/// Where a resolved value that depends on the ancestors finds their styles.
#[derive(Clone, Copy)]
pub enum Ancestors<'a> {
    /// The published ones, for a published style.
    Published,
    /// Those of the path that gave the style ([`resolve_style_path`]).
    Path(&'a [(Entity, ComputedStyle)]),
}

impl<'a> Ancestors<'a> {
    /// The `display` of each ancestor of the target, asked for from its parent upwards.
    fn above_target(self) -> impl FnMut(&EcsDom, Entity) -> Option<elidex_plugin::Display> + 'a {
        let mut path = match self {
            Self::Published => None,
            Self::Path(path) => Some(path.iter().rev().skip(1)),
        };
        move |dom, ancestor| match &mut path {
            None => dom
                .world()
                .get::<&ComputedStyle>(ancestor)
                .ok()
                .map(|style| style.display),
            Some(path) => path
                .next()
                .filter(|(entity, _)| *entity == ancestor)
                .map(|(_, style)| style.display),
        }
    }
}

/// Read the target's current screen box after a rendering owner has refreshed it.
/// `applies` says whether `property` applies to the target's box — `width`: CSS 2 §10.2 (not
/// to non-replaced inline boxes, table rows and row groups); `transform-origin`: CSS
/// Transforms 1 §4 (transformable elements, §1.2: not non-replaced inline boxes, table
/// columns and column groups). Layout answers it per property
/// (`elidex_layout::geometry_applies`); the resolved value is the used value only where the
/// property applies (CSSOM §9). `None` means there is no current layout pass.
#[must_use]
pub fn resolved_value_for_element(
    property: &str,
    style: &ComputedStyle,
    dom: &EcsDom,
    target: Entity,
    applies: Option<bool>,
    ancestors: Ancestors<'_>,
) -> String {
    use elidex_plugin::{BoxModel, BoxSizing, Display, LengthUnit};
    if (property == "min-width" && style.min_width.is_auto())
        || (property == "min-height" && style.min_height.is_auto())
    {
        return if keeps_auto_minimum(dom, target, style, ancestors) {
            "auto"
        } else {
            "0px"
        }
        .into();
    }
    let fallback = || serialize_resolved_value(property, style);
    if !needs_screen_geometry(property)
        || applies != Some(true)
        || matches!(style.display, Display::None | Display::Contents)
    {
        return fallback();
    }
    let Some(fragment) = dom
        .screen_geometry()
        .and_then(|view| view.principal_fragment(target))
    else {
        return fallback();
    };
    let border = fragment.border_box();
    let px = |n| CssValue::Length(n, LengthUnit::Px);
    match property {
        "width" => {
            let width = if style.box_sizing == BoxSizing::BorderBox {
                border.size.width
            } else {
                fragment.content.size.width
            };
            px(width).to_css_string()
        }
        "transform-origin" => {
            let (x, y, z) = &style.transform_origin;
            let local = elidex_plugin::transform_math::local_origin_pair((x, y), border.size);
            let mut axes = vec![px(local.x), px(local.y)];
            if z.abs() > f32::EPSILON {
                axes.push(px(*z));
            }
            CssValue::List(axes).to_css_string()
        }
        _ => fallback(),
    }
}

use resolve::ResolveContext;
use walk::{resolve_path, walk_tree, WalkState};

/// No-op hint generator: produces no extra declarations.
fn no_hints(_entity: Entity, _dom: &EcsDom) -> Vec<Declaration> {
    Vec::new()
}

/// Resolve styles for all elements in the DOM tree.
///
/// Walks the DOM in pre-order, applying the CSS cascade and value resolution
/// to produce a [`ComputedStyle`] ECS component on each element.
///
/// The UA stylesheet is automatically prepended to the stylesheet list.
pub fn resolve_styles(
    dom: &mut EcsDom,
    author_stylesheets: &[&Stylesheet],
    viewport: Size,
) -> ViewportOverflow {
    resolve_styles_with_compat(
        dom,
        &StyleInputs {
            author_stylesheets,
            extra_ua_sheets: &[],
            hint_generator: &no_hints,
            viewport,
            media: MediaEnvironment::for_viewport(viewport, Medium::Screen),
            base: None,
        },
    )
}

struct UsesDocumentBase;

/// Whether the last cascade resolved a relative image against the document.
#[must_use]
pub fn uses_document_base(dom: &EcsDom, document: Entity) -> bool {
    dom.world().get::<&UsesDocumentBase>(document).is_ok()
}

/// What a cascade takes from outside the tree.
#[derive(Clone, Copy)]
pub struct StyleInputs<'a> {
    pub author_stylesheets: &'a [&'a Stylesheet],
    /// Additional UA-origin stylesheets (e.g. legacy tag rules).
    pub extra_ua_sheets: &'a [&'a Stylesheet],
    /// Per-entity function producing presentational hint declarations
    /// (e.g. HTML `bgcolor`, `width` attributes → CSS declarations). Normal hints rank
    /// between normal UA and author declarations (CSS Cascade 5 §§6.1, 6.5).
    /// Custom important declarations retain author-important precedence with
    /// zero specificity, before stylesheet rules in source order.
    pub hint_generator: &'a dyn Fn(Entity, &EcsDom) -> Vec<Declaration>,
    pub viewport: Size,
    pub media: MediaEnvironment,
    /// Resolves winning image URLs without a sheet location (CSS Values 4 §4.5.4).
    pub base: Option<&'a url::Url>,
}

/// Extended style resolution accepting compat layer data.
pub fn resolve_styles_with_compat(dom: &mut EcsDom, inputs: &StyleInputs<'_>) -> ViewportOverflow {
    dom.prepare_slot_projections();
    let Some(document) = dom.document_root() else {
        return ViewportOverflow::default();
    };
    let sheets = inputs.sheets(dom);
    let mut total_shadow_css = 0;
    let mut state = inputs.walk_state(dom, document, &mut total_shadow_css);
    let default_parent = state.ctx.initial_style();
    let used = std::cell::Cell::new(false);
    walk_tree(
        dom,
        document,
        inputs.element_sheets(&sheets, &used),
        &default_parent,
        &mut state,
    );

    if used.get() != uses_document_base(dom, document) {
        if used.get() {
            let _ = dom.world_mut().insert_one(document, UsesDocumentBase);
        } else {
            let _ = dom.world_mut().remove_one::<UsesDocumentBase>(document);
        }
    }

    // Final phase: resolve CSS counters + generated content (pseudo `content`,
    // list-item markers) in document order now that the cascade has spawned
    // pseudo entities and attached every `ComputedStyle`. Writes resolved text
    // to ECS components layout + render read (single source — One-issue-one-way).
    generated_content::resolve_document(dom, document);

    // Propagate root overflow to viewport (CSS Overflow L3 §3.1).
    let overflow = walk::propagate_root_overflow(dom, document);
    #[cfg(test)]
    tests::style_path::compare_with_pass(dom, inputs);
    overflow
}

/// The styles that a pass with `inputs` would give now to the nodes from the document down to
/// `target`, `target` last, without writing one. Values that animations write over the
/// cascade are not in them.
///
/// Two exceptions: where the shadow trees of the page together reach the limit on their CSS,
/// a pass leaves out rules that the path may still have; and in a damaged tree the path can
/// give a style to a node that a pass does not enter.
///
/// `None` where `target` is no element of the document's flat tree.
pub fn resolve_style_path(
    dom: &mut EcsDom,
    inputs: &StyleInputs<'_>,
    target: Entity,
) -> Option<Vec<(Entity, ComputedStyle)>> {
    if !dom.is_element(target) || !dom.in_document_flat_tree(target) {
        return None;
    }
    dom.prepare_slot_projections();
    let document = dom.document_root()?;
    let mut path = vec![target];
    while path[path.len() - 1] != document {
        path.push(dom.flat_tree_parent(path[path.len() - 1])?);
    }

    let sheets = inputs.sheets(dom);
    let mut total_shadow_css = 0;
    let mut state = inputs.walk_state(dom, document, &mut total_shadow_css);
    let default_parent = state.ctx.initial_style();
    let mut styles = resolve_path(
        dom,
        path.into_iter().rev(),
        inputs.element_sheets(&sheets, &std::cell::Cell::new(false)),
        &default_parent,
        &mut state,
    )?;

    let source = walk::overflow_source(dom, document, |entity| {
        let (_, style) = styles.iter().find(|(node, _)| *node == entity)?;
        Some(walk::overflow_of(style))
    });
    if let Some((entity, ..)) = source {
        for (node, style) in &mut styles {
            if *node == entity {
                walk::reset_overflow(style);
            }
        }
    }
    Some(styles)
}

fn ua_sheets<'a>(
    dom: &EcsDom,
    extra: &'a [&'a Stylesheet],
) -> impl Iterator<Item = &'a Stylesheet> {
    std::iter::once(ua::for_document(dom)).chain(extra.iter().copied())
}

impl<'a> StyleInputs<'a> {
    fn sheets(&self, dom: &EcsDom) -> Vec<&'a Stylesheet> {
        ua_sheets(dom, self.extra_ua_sheets)
            .chain(self.author_stylesheets.iter().copied())
            .collect()
    }

    /// `used` is set where a relative image resolves against the document's base.
    fn element_sheets<'s>(
        &self,
        list: &'s [&'s Stylesheet],
        used: &'s std::cell::Cell<bool>,
    ) -> cascade::ElementSheets<'s>
    where
        'a: 's,
    {
        cascade::ElementSheets {
            base: self.base.map(|url| (url, used)),
            ..cascade::ElementSheets::document(list)
        }
    }

    fn walk_state<'s>(
        &self,
        dom: &EcsDom,
        document: Entity,
        total_shadow_css: &'s mut usize,
    ) -> WalkState<'s>
    where
        'a: 's,
    {
        WalkState {
            ctx: ResolveContext {
                viewport: self.viewport,
                resolution_dppx: self.media.resolution_dppx,
                ..ResolveContext::default()
            },
            media_env: self.media,
            hint_generator: self.hint_generator,
            active_slots: std::collections::HashSet::new(),
            effective_parent: None,
            document_element: dom.first_element_child(document),
            total_shadow_css,
        }
    }
}
