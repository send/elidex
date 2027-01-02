//! CSS cascade algorithm.
//!
//! Implements the CSS cascade for Phase 1: collects matching declarations
//! from stylesheets and inline styles, then determines the winning value
//! for each property based on origin, importance, specificity, and
//! source order.

use std::sync::Arc;

use elidex_css::media::MediaEnvironment;
use elidex_css::{CssRule, Declaration, Origin, PseudoElement, Specificity, Stylesheet};
use elidex_css::{ImageBlock, SheetLocation};
use elidex_ecs::{Attributes, EcsDom, Entity};
use elidex_plugin::CssValue;

/// A single declaration entry in the cascade, annotated with priority metadata.
#[derive(Clone, Copy)]
pub(crate) struct CascadeEntry<'a> {
    pub(crate) declaration: &'a Declaration,
    pub(crate) registry: Option<&'a elidex_plugin::CssPropertyRegistry>,
    pub(crate) location: Option<(&'a SheetLocation, ImageBlock)>,
    block: usize,
    pub(crate) position: usize,
    priority: CascadePriority,
}

/// Supported origins in increasing precedence (CSS Cascade 5 §§6.1, 6.5).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum CascadeBand {
    Ua,
    Hint,
    Author,
    AuthorImportant,
    UaImportant,
}

#[derive(Clone, Copy)]
enum CascadeOrigin {
    Sheet(Origin),
    Hint,
}

impl CascadeOrigin {
    fn band(self, important: bool) -> CascadeBand {
        match (self, important) {
            (Self::Sheet(Origin::UserAgent), false) => CascadeBand::Ua,
            (Self::Sheet(Origin::UserAgent), true) => CascadeBand::UaImportant,
            (Self::Hint, false) => CascadeBand::Hint,
            (Self::Sheet(_), false) => CascadeBand::Author,
            // Preserve the public callback's non-HTML important declarations.
            (_, true) => CascadeBand::AuthorImportant,
        }
    }
}

/// CSS Cascade 5 §6.4.3. All current sources belong to the implicit final layer.
const UNLAYERED: u32 = u32::MAX;

/// CSS Cascade 5 §6.1. Store ranks in winning order so derived comparison
/// works across property names. Neither rule identity nor root identity is a rank.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct CascadePriority {
    band: CascadeBand,
    context_rank: usize,
    is_inline: bool,
    layer_rank: u32,
    specificity: Specificity,
    occurrence: u64,
}

/// Source location metadata for cascade ordering.
///
/// Groups the cascade source fields that are invariant per-declaration within
/// a rule, reducing the argument count of [`push_block`].
struct CascadeSource {
    origin: CascadeOrigin,
    context: usize,
    is_inline: bool,
    specificity: Specificity,
    stylesheet_index: u32,
    source_order: u32,
}

impl CascadeSource {
    fn priority(&self, important: bool, layer: u32) -> CascadePriority {
        // Normal declarations favor outer contexts and later layers.
        // Important declarations reverse both ranks (CSS Cascade 5 §6.1).
        CascadePriority {
            band: self.origin.band(important),
            context_rank: if important {
                self.context
            } else {
                !self.context
            },
            is_inline: self.is_inline,
            layer_rank: if important { !layer } else { layer },
            specificity: self.specificity,
            // Keep the original local sheet and rule order, including gaps.
            occurrence: (u64::from(self.stylesheet_index) << 32) | u64::from(self.source_order),
        }
    }
}

/// Push a cascade entry for a declaration with the given source metadata.
fn push_block<'a>(
    entries: &mut Vec<CascadeEntry<'a>>,
    declarations: &'a [Declaration],
    registry: Option<&'a elidex_plugin::CssPropertyRegistry>,
    location: Option<(&'a SheetLocation, ImageBlock)>,
    source: &CascadeSource,
) {
    let block = entries.len();
    for (position, decl) in declarations.iter().enumerate() {
        entries.push(CascadeEntry {
            block,
            position,
            registry,
            location,
            declaration: decl,
            priority: source.priority(decl.important, UNLAYERED),
        });
    }
}

/// HTML §15.3.8. The UA rule for th depends on the parent's computed
/// text-align. Its declaration competes normally with hints and author rules.
pub(crate) fn collect_th_alignment(
    entries: &mut Vec<CascadeEntry<'_>>,
    dom: &EcsDom,
    entity: Entity,
    parent: &elidex_plugin::ComputedStyle,
    depth: usize,
) {
    static CENTER: std::sync::LazyLock<[Declaration; 1]> = std::sync::LazyLock::new(|| {
        [Declaration::new(
            "text-align",
            CssValue::Keyword("center".into()),
        )]
    });
    if parent.text_align != elidex_plugin::TextAlign::Start
        || !dom.matches_element_name(entity, elidex_ecs::ElementNameQuery::Html("th"))
    {
        return;
    }
    push_block(
        entries,
        &*CENTER,
        None,
        None,
        &CascadeSource {
            origin: CascadeOrigin::Sheet(Origin::UserAgent),
            context: depth,
            is_inline: false,
            specificity: Specificity {
                tag: 1,
                ..Specificity::default()
            },
            stylesheet_index: 0,
            source_order: 0,
        },
    );
}

pub(crate) fn push_page_block<'a>(
    entries: &mut Vec<CascadeEntry<'a>>,
    declarations: &'a [Declaration],
    sheet: &'a Stylesheet,
    sheet_index: u32,
    rule_order: usize,
    margin: Option<usize>,
    specificity: Specificity,
) {
    push_block(
        entries,
        declarations,
        sheet.grammar_registry.as_deref(),
        sheet
            .location
            .as_deref()
            .map(|link| (link, ImageBlock::Page(rule_order, margin))),
        &CascadeSource {
            origin: CascadeOrigin::Sheet(sheet.origin),
            context: 0,
            is_inline: false,
            specificity,
            stylesheet_index: sheet_index,
            source_order: u32::try_from(rule_order).unwrap_or(u32::MAX),
        },
    );
}

impl CascadeEntry<'_> {
    pub(crate) fn wins(self, other: Self) -> bool {
        if self.block == other.block {
            elidex_plugin::declaration_wins(
                self.declaration.important,
                self.position,
                other.declaration.important,
                other.position,
            )
        } else {
            // Distinct blocks can tie (e.g. margin boxes or separate roots).
            // Their offsets preserve collection order, regardless of block size.
            (self.priority, self.block) >= (other.priority, other.block)
        }
    }
}

/// Ordinary sheets applicable to an element and the tree owning its author rules.
#[derive(Clone, Copy)]
pub(crate) struct ElementSheets<'a> {
    pub(crate) base: Option<(&'a url::Url, &'a std::cell::Cell<bool>)>,
    pub(crate) list: &'a [&'a Stylesheet],
    pub(crate) shadow: &'a [Arc<Stylesheet>],
    pub(crate) author_host: Option<Entity>,
    pub(crate) depth: usize,
}

impl<'a> ElementSheets<'a> {
    pub(crate) fn document(list: &'a [&'a Stylesheet]) -> Self {
        Self {
            list,
            base: None,
            shadow: &[],
            author_host: None,
            depth: 0,
        }
    }
}

/// Origins are ordered along the active forwarding path. Consecutive slots
/// from one shadow tree share a sheet sequence, depth and source order.
pub(crate) struct SlotRuleScope<'a> {
    pub slot: Entity,
    pub host: Entity,
    pub depth: usize,
    pub sheets: &'a [Arc<Stylesheet>],
}

/// Shadow cascade context for `:host` and `::slotted()` rule participation.
///
/// Determines how shadow-internal stylesheets participate in the cascade
/// for a given element (CSS Scoping Module §3).
#[derive(Default)]
pub(crate) struct ShadowCascade<'a> {
    pub(crate) slots: &'a [SlotRuleScope<'a>],
    pub(crate) host: Option<&'a [Arc<Stylesheet>]>,
}

/// Collect matching declarations with their cascade priority and block position.
///
/// Keep every candidate until pending shorthands expand in the producer’s grammar.
///
/// `extra_declarations` are presentational hints (e.g. HTML attributes mapped to CSS).
/// Normal hints precede all author contexts (CSS Cascade 5 §§6.1, 6.5).
///
/// `shadow_cascade` controls how shadow-internal rules participate for the entity
/// being styled (CSS Scoping Module §3).
pub(crate) fn collect_and_cascade<'a>(
    entity: Entity,
    dom: &EcsDom,
    stylesheets: ElementSheets<'a>,
    inline_declarations: &'a [Declaration],
    extra_declarations: &'a [Declaration],
    shadow_cascade: &ShadowCascade<'a>,
    env: &MediaEnvironment,
) -> Vec<CascadeEntry<'a>> {
    let mut entries: Vec<CascadeEntry<'a>> = Vec::new();

    let hint_source = CascadeSource {
        origin: CascadeOrigin::Hint,
        context: stylesheets.depth,
        is_inline: false,
        specificity: Specificity::default(),
        stylesheet_index: 0,
        source_order: 0,
    };
    push_block(&mut entries, extra_declarations, None, None, &hint_source);

    // Collect from stylesheets (only selectors without pseudo-elements).
    collect_matching_rules(
        &mut entries,
        entity,
        dom,
        stylesheets,
        None,
        stylesheets.depth,
        env,
    );

    collect_shadow_contexts(
        &mut entries,
        entity,
        dom,
        stylesheets.depth,
        shadow_cascade,
        None,
        env,
    );

    // Collect inline styles (highest specificity, treated as author origin).
    // Inline styles use a synthetic source_order of u32::MAX to ensure they
    // come after any stylesheet declarations at the same priority.
    let inline_source = CascadeSource {
        origin: CascadeOrigin::Sheet(Origin::Author),
        context: stylesheets.depth,
        is_inline: true,
        specificity: Specificity::default(),
        stylesheet_index: u32::MAX,
        source_order: u32::MAX,
    };
    push_block(
        &mut entries,
        inline_declarations,
        Some(crate::default_css_property_registry()),
        None,
        &inline_source,
    );

    entries
}

/// Collect matching rules from stylesheets, filtered by pseudo-element.
///
/// When `pseudo` is `None`, only selectors without pseudo-elements are matched.
/// When `pseudo` is `Some(pe)`, only selectors with that specific pseudo-element
/// are matched (against the originating element).
fn collect_matching_rules<'a>(
    entries: &mut Vec<CascadeEntry<'a>>,
    entity: Entity,
    dom: &EcsDom,
    stylesheets: ElementSheets<'a>,
    pseudo: Option<&PseudoElement>,
    context: usize,
    env: &MediaEnvironment,
) {
    if elidex_plugin::tally::index_sample() {
        // The first question builds the index: not a part of the times.
        for sheet in stylesheets.list {
            let rules = sheet.rules().len();
            if rules > FEW_RULES && sheet.origin == Origin::Author {
                let mut found = 0;
                sheet.visit_candidates(entity, dom, |_| found += 1);
                elidex_plugin::tally::index_share(found, rules);
            }
        }
        let time = |few: usize| {
            let mut scratch = Vec::new();
            let begun = std::time::Instant::now();
            collect_by(
                few,
                &mut scratch,
                entity,
                dom,
                stylesheets,
                pseudo,
                context,
                env,
            );
            let took = begun.elapsed();
            std::hint::black_box(&scratch);
            took
        };
        elidex_plugin::tally::index_times(|index| time(if index { FEW_RULES } else { usize::MAX }));
    }
    collect_by(
        FEW_RULES,
        entries,
        entity,
        dom,
        stylesheets,
        pseudo,
        context,
        env,
    );
}

/// The same with the number of rules up to which each is tried.
#[allow(clippy::too_many_arguments)]
fn collect_by<'a>(
    few: usize,
    entries: &mut Vec<CascadeEntry<'a>>,
    entity: Entity,
    dom: &EcsDom,
    stylesheets: ElementSheets<'a>,
    pseudo: Option<&PseudoElement>,
    context: usize,
    env: &MediaEnvironment,
) {
    let ordinary = stylesheets
        .list
        .iter()
        .enumerate()
        .map(|(idx, sheet)| (u32::try_from(idx).unwrap_or(u32::MAX), 0, *sheet));
    for (sheet_index, offset, stylesheet) in ordinary.chain(shadow_order(stylesheets.shadow)) {
        let host = if stylesheet.origin == Origin::Author {
            stylesheets.author_host
        } else {
            None
        };
        let rules = stylesheet.rules();
        let collect = |entries: &mut Vec<CascadeEntry<'a>>, rule: &'a CssRule| {
            if !stylesheet.tree.active(rule.parent, env) {
                return;
            }
            // Single-pass: find max specificity among matching selectors
            // filtered by pseudo-element.
            // B2: Skip :host/:host()/ ::slotted() selectors in outer context —
            // they must only participate via ShadowCascade.
            let max_specificity = rule
                .selectors
                .iter()
                .filter(|sel| {
                    sel.pseudo_element.as_ref() == pseudo
                        // Nested filter branches do not change the outer subject's scope.
                        && !sel.has_host()
                        && !sel.has_slotted()
                        && sel.matches_in_context(entity, dom, host)
                })
                .map(|sel| sel.specificity)
                .max();
            let Some(max_specificity) = max_specificity else {
                return;
            };

            let source = CascadeSource {
                origin: CascadeOrigin::Sheet(stylesheet.origin),
                context,
                is_inline: false,
                specificity: max_specificity,
                stylesheet_index: sheet_index,
                source_order: offset.saturating_add(rule.source_order),
            };
            push_block(
                entries,
                &rule.declarations,
                stylesheet.grammar_registry.as_deref(),
                stylesheet
                    .location
                    .as_deref()
                    .map(|link| (link, ImageBlock::Rule(rule.rule_id))),
                &source,
            );
        };
        // Both ways visit the rules in the order of the sheet, so that they give the same
        // entries in the same order.
        let every_rule = |entries: &mut Vec<CascadeEntry<'a>>| {
            for rule in rules {
                collect(entries, rule);
            }
        };
        let candidates = |entries: &mut Vec<CascadeEntry<'a>>| {
            stylesheet.visit_candidates(entity, dom, |at| collect(entries, &rules[at]));
        };
        #[cfg(test)]
        {
            let (mut tried, mut found) = (entries.clone(), entries.clone());
            every_rule(&mut tried);
            candidates(&mut found);
            assert_same_entries(&found, &tried);
        }
        if rules.len() <= few {
            every_rule(entries);
        } else {
            candidates(entries);
        }
    }
}

/// Up to so many rules, trying each costs less than asking the index of the sheet, which
/// reads every word of `class`.
const FEW_RULES: usize = 16;

/// The index only spares work.
#[cfg(test)]
fn assert_same_entries(found: &[CascadeEntry<'_>], every_rule: &[CascadeEntry<'_>]) {
    let row = |entry: &CascadeEntry<'_>| {
        (
            std::ptr::from_ref(entry.declaration),
            entry.block,
            entry.position,
            entry.priority,
        )
    };
    assert!(
        found.iter().map(row).eq(every_rule.iter().map(row)),
        "the candidates leave out a rule that matches, or change the order"
    );
}

/// Collect and cascade declarations for a pseudo-element.
///
/// Similar to [`collect_and_cascade`] but only matches selectors that target
/// the given pseudo-element. Inline styles are not included (pseudo-elements
/// cannot have inline styles).
pub(crate) fn collect_and_cascade_pseudo<'a>(
    entity: Entity,
    dom: &EcsDom,
    stylesheets: ElementSheets<'a>,
    pseudo: PseudoElement,
    shadow: &ShadowCascade<'a>,
    env: &MediaEnvironment,
) -> Vec<CascadeEntry<'a>> {
    let mut entries: Vec<CascadeEntry<'a>> = Vec::new();

    collect_matching_rules(
        &mut entries,
        entity,
        dom,
        stylesheets,
        Some(&pseudo),
        stylesheets.depth,
        env,
    );

    collect_shadow_contexts(
        &mut entries,
        entity,
        dom,
        stylesheets.depth,
        shadow,
        Some(&pseudo),
        env,
    );
    entries
}

/// Collect each sheet once, using the maximum matching specificity across
/// its originating slots as well as the selectors within each rule.
fn collect_shadow_contexts<'a>(
    entries: &mut Vec<CascadeEntry<'a>>,
    entity: Entity,
    dom: &EcsDom,
    depth: usize,
    shadow: &ShadowCascade<'a>,
    pseudo: Option<&PseudoElement>,
    env: &MediaEnvironment,
) {
    for group in shadow.slots.chunk_by(|a, b| a.host == b.host) {
        let first = &group[0];
        collect_shadow_rules(entries, first.sheets, first.depth, pseudo, env, |sel| {
            sel.has_slotted()
                && group
                    .iter()
                    .any(|scope| sel.matches_slot_leaf(entity, dom, scope.host, scope.slot))
        });
    }
    if let Some(sheet) = shadow.host {
        // In shadow-including tree order the subject's own root follows the
        // exposing hosts' roots, even when their physical depths coincide.
        let host_rank = shadow
            .slots
            .iter()
            .fold(depth, |rank, scope| rank.max(scope.depth))
            + 1;
        collect_shadow_rules(entries, sheet, host_rank, pseudo, env, |sel| {
            sel.allows_shadow_host()
                && !sel.has_slotted()
                && sel.matches_in_context(entity, dom, Some(entity))
        });
    }
}

/// Each shadow tree still has one author sequence after its UA sheet.
/// Count inactive style rules too, but never page or keyframe rules.
fn shadow_order(sheets: &[Arc<Stylesheet>]) -> impl Iterator<Item = (u32, u32, &Stylesheet)> {
    sheets.iter().scan(0_u32, |offset, sheet| {
        let start = *offset;
        *offset = start.saturating_add(u32::try_from(sheet.rules().len()).unwrap_or(u32::MAX));
        Some((1, start, sheet.as_ref()))
    })
}

fn collect_shadow_rules<'a>(
    entries: &mut Vec<CascadeEntry<'a>>,
    sheets: &'a [Arc<Stylesheet>],
    context: usize,
    pseudo: Option<&PseudoElement>,
    env: &MediaEnvironment,
    matches: impl Fn(&elidex_css::Selector) -> bool,
) {
    for (sheet_index, offset, shadow_sheet) in shadow_order(sheets) {
        for rule in shadow_sheet.rules() {
            if !shadow_sheet.tree.active(rule.parent, env) {
                continue;
            }
            let max_specificity = rule
                .selectors
                .iter()
                .filter(|sel| sel.pseudo_element.as_ref() == pseudo && matches(sel))
                .map(|sel| sel.specificity)
                .max();
            let Some(max_specificity) = max_specificity else {
                continue;
            };

            let source = CascadeSource {
                origin: CascadeOrigin::Sheet(shadow_sheet.origin),
                context,
                is_inline: false,
                specificity: max_specificity,
                stylesheet_index: sheet_index,
                source_order: offset.saturating_add(rule.source_order),
            };
            push_block(
                entries,
                &rule.declarations,
                shadow_sheet.grammar_registry.as_deref(),
                shadow_sheet
                    .location
                    .as_deref()
                    .map(|link| (link, ImageBlock::Rule(rule.rule_id))),
                &source,
            );
        }
    }
}

/// Retrieve inline style declarations from an element's `style` attribute.
///
/// Registry-aware: registry-backed properties (`transform`, `transition`,
/// …) parse through the default registry so an inline
/// `style="transform: rotate(45deg)"` reaches the cascade — matching the
/// CSSOM `InlineStyle` materialization (`elidex_dom_api`), which uses the
/// same default registry. Without this the cascade and `InlineStyle`
/// would diverge on registry-backed inline declarations.
pub(crate) fn get_inline_declarations(entity: Entity, dom: &EcsDom) -> Vec<Declaration> {
    let Ok(attrs) = dom.world().get::<&Attributes>(entity) else {
        return Vec::new();
    };
    let Some(style_str) = attrs.get("style") else {
        return Vec::new();
    };
    elidex_css::parse_declaration_block_with_registry(
        &style_str.to_scalar(),
        Some(crate::default_css_property_registry()),
    )
}

#[cfg(test)]
mod tests;
