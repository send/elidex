//! Styled run collection — walks the inline subtree gathering text runs and
//! atomic boxes into the ordered [`InlineItem`] list an IFC is packed from.

use elidex_ecs::{EcsDom, Entity, PseudoElementMarker, TextContent};
use elidex_plugin::{ComputedStyle, Display, EdgeSizes, Position, TextTransform, WhiteSpace};
use elidex_text::apply_text_transform;

use super::line_start::{settle_line_starts, store_ancestor, Level};
use super::whitespace::{collapse_inline_whitespace, collapses_away};
use super::{InlineItem, StyledRun};
use crate::MAX_LAYOUT_DEPTH;

/// CSS Display 3 §2.5. Flattening can leave Text directly under a box whose
/// style it does not inherit. Only a boxless parent supplies a missing
/// style here: an anonymous table wrapper keeps its own style.
pub fn with_text_style<T>(
    dom: &EcsDom,
    text: Entity,
    owner: Entity,
    style: &ComputedStyle,
    emit: impl FnOnce(Entity, &ComputedStyle) -> T,
) -> T {
    if let Some(parent) = dom.parent_of_reached_child(text).filter(|&p| p != owner) {
        if let Ok(flat) = dom.world().get::<&ComputedStyle>(parent) {
            if flat.display == Display::Contents {
                return emit(parent, &flat);
            }
        }
    }
    emit(owner, style)
}

/// Returns true if `display` is an atomic inline-level box that establishes
/// its own formatting context (e.g. `inline-block`, `inline-flex`).
fn is_atomic_inline(display: Display) -> bool {
    matches!(
        display,
        Display::InlineBlock | Display::InlineFlex | Display::InlineGrid | Display::InlineTable
    )
}

/// Render's `run[0]` for the inline run rooted at the element whose composed
/// children are `children` — it MUST match `paint_non_sc` / Layer-5 grouping
/// exactly (`crates/core/elidex-render/src/builder/walk.rs`), since layout persists
/// the group's `InlineFlow` on this entity and render reads it off `run.first()`.
/// Render's run builder: skip `is_positioned` children (`position != static` —
/// relpos/sticky/abspos/fixed, painted in another layer, NO flush); FLUSH (end the
/// run) at the first `is_block_child` (a block-level child SPLITS the run); push
/// **everything else** — so the first non-positioned, non-block child is `run[0]`,
/// **including a `display:none` element or a non-styled node (text/comment)** (both
/// generate no box but render still pushes them as run members). Returns `None` if
/// a block precedes any such child (the pre-block run is empty). Mirroring render's
/// predicate verbatim (NOT a stricter "skip display:none/non-text" filter) is what
/// keeps the persist key and `run[0]` in agreement.
fn first_eligible_child(dom: &EcsDom, children: &[Entity]) -> Option<Entity> {
    for &child in children {
        // Borrowed read (no `ComputedStyle` clone like `try_get_style`) — this scan
        // only reads `position`/`display`, in a per-child loop on the inline-collect path.
        match dom.world().get::<&ComputedStyle>(child).ok() {
            // Mirrors render: `is_positioned` (position != static) → skip without
            // flushing; `is_block_level` (render's `is_block_child`, which the box
            // it gets in-flow satisfies) → flush, ending the pre-block run; anything
            // else (incl. `display:none`) → render's `run[0]`.
            Some(style) => {
                if style.position != Position::Static {
                    continue;
                }
                if crate::block::is_block_level(style.display) {
                    return None;
                }
                return Some(child);
            }
            // A non-styled node (text or comment) — render pushes it into the inline
            // run unconditionally (not positioned, not a block child), so it is a
            // valid `run[0]`.
            None => return Some(child),
        }
    }
    None
}

/// Whether any DIRECT composed child of a positioned inline is block-level. Such a
/// subtree is anonymous-block-in-inline (CSS 2 §9.2.1.1): render `paint_non_sc`
/// SPLITS the run on the block (multiple runs + a separate `walk(block)`), so the
/// single-sub-flow-per-positioned-root model would over-collect and double-paint
/// the post-block content. A positioned subtree like this gets **no** sub-flow
/// (its content falls to render's legacy path, fail-safe — the anonymous-block-in-
/// inline feature owns it). Direct children only: a block nested in a *static*
/// inline within the subtree is flow-consumed (flattened) by render, not split, so
/// it stays safe in the sub-flow.
fn has_direct_block_child(dom: &EcsDom, children: &[Entity]) -> bool {
    children.iter().any(|&c| {
        // Borrowed read (no `ComputedStyle` clone) — only `display` is read here.
        dom.world()
            .get::<&ComputedStyle>(c)
            .is_ok_and(|s| crate::block::is_block_level(s.display))
    })
}

/// The render-run-group key a `position:relative`/`sticky` inline (`child`, the
/// sub-flow's run-parent) persists its members under: a per-subtree sub-flow keyed
/// on the subtree's first eligible child (= render's `run[0]` for `walk(child)`).
/// Returns `None` — no sub-flow, members fall to render's legacy path — when the
/// subtree is **not a single linear inline run render can consume** in the IFC
/// root's writing mode. The single boundary (One-issue-one-way: future cases —
/// float-in-positioned, etc. — land here):
/// - a writing mode differing from the IFC root's → layout projects every group
///   with the root's axis, but render reads a sub-flow's axis off the span (its
///   `emit_inline_run` run-parent), so the sub-flow would be transposed (CSS
///   Writing Modes 4 §3.2 would blockify it to inline-block, which gates anyway).
/// - a direct block child → render splits the run (anonymous-block-in-inline, CSS 2
///   §9.2.1.1); the single-sub-flow model would over-collect and double-paint.
///
/// Both the block-split check and the key use **`composed_children_flat`** — the
/// SAME `display:contents`-flattened child list render's `walk(child)` iterates
/// ([walk.rs]) — NOT the raw `composed_children`. Otherwise a `display:contents`
/// first child (or a block nested inside one) would key/gate differently than
/// render's `run[0]`: a key mismatch silently drops to legacy, and a missed
/// block-in-contents would over-collect into a sub-flow render then splits →
/// double-paint. (Members are still collected by the raw recursion under the
/// returned key — the key is what render reads off, so it must match render.)
fn positioned_subflow_key(
    dom: &EcsDom,
    children: &[Entity],

    style: &ComputedStyle,
    root_horizontal: bool,
) -> Option<Entity> {
    if style.writing_mode.is_horizontal() != root_horizontal {
        return None;
    }
    let flat = crate::helpers::flatten_contents_impl(dom, children, 0);
    if has_direct_block_child(dom, &flat) {
        return None;
    }
    first_eligible_child(dom, &flat)
}

/// What is around the children collected at one level.
#[derive(Clone, Copy)]
struct Around {
    /// The nearest element around that has a box: the block container or an inline box.
    box_element: Entity,
    /// Whether the IFC root's writing mode is horizontal (the projection axis the
    /// persist block uses for ALL groups). A positioned inline whose writing mode
    /// differs gets no sub-flow (render would read it with the wrong axis).
    root_horizontal: bool,
    /// What percentages of margins and padding refer to; `None` if it is indefinite.
    reference: Option<f32>,
    /// The largest line advance of the block container and the inline boxes around.
    strut: f32,
    /// The box of `box_element`.
    level: Level,
}

impl Around {
    /// The same root, with the box of `element` around too if its `style` gives it one. The
    /// advance is the one the packer gives text: the font size in a vertical writing mode.
    fn within(self, element: Entity, style: &ComputedStyle) -> Self {
        if style.display == Display::Contents {
            return self;
        }
        let advance = if self.root_horizontal {
            style.line_height.resolve_px(style.font_size)
        } else {
            style.font_size
        };
        Self {
            box_element: element,
            strut: self.strut.max(advance),
            level: Level(self.level.0 + 1, style.white_space),
            ..self
        }
    }

    /// The least block size of the line that the inline box of `element` makes when it is empty:
    /// `None` unless a margin, border or padding is non-zero on some side (CSS 2 §9.4.2).
    /// A box that is not `display: inline` is no inline box. That leaves out a block-level box
    /// in an inline element, which should break the element (CSS 2 §9.2.1.1) and does not yet.
    fn empty_box(self, element: Entity, style: &ComputedStyle) -> Option<f32> {
        if style.display != Display::Inline {
            return None;
        }
        let (padding, border, margin) =
            crate::resolve_box_model(style, self.reference.unwrap_or(0.0));
        [padding, border, margin]
            .iter()
            .any(|edges| *edges != EdgeSizes::default())
            .then(|| self.within(element, style).strut)
    }
}

/// The run without text that stands for `element` itself, `empty_box` as in [`StyledRun`].
fn empty_run(
    element: Entity,
    box_element: Entity,
    style: &ComputedStyle,
    group_key: Option<Entity>,
    empty_box: Option<f32>,
) -> InlineItem {
    let mut run = StyledRun::from_style(
        element,
        box_element,
        element,
        String::new(),
        style,
        group_key,
    );
    run.empty_box = empty_box;
    InlineItem::Text(run)
}

/// Whether `run`, consecutive inline-level children of `parent`, makes a line box (CSS 2
/// §9.4.2). `reference` is the inline size that percentages of margins and padding refer to in
/// this layout, `None` if it is indefinite. Inline layout makes its lines from the same items,
/// but none where no font is usable.
///
/// The answer is exactly what inline layout makes: an inline box without an edge around a
/// block-level box makes nothing today, and one with an edge makes the line of the part of it
/// that CSS 2 §9.2.1.1 leaves before the block.
pub(crate) fn makes_line_box(
    dom: &EcsDom,
    parent: Entity,
    run: &[Entity],
    reference: Option<f32>,
) -> bool {
    let style = crate::get_style(dom, parent);
    let (items, ..) = collect_inline_items(dom, run, &style, parent, reference, false);
    items.iter().any(InlineItem::makes_line)
}

/// Recursively collect inline items (text runs + atomic boxes) from inline children.
///
/// Text nodes produce a run inheriting the nearest ancestor element's style.
/// Inline elements use their own style for their children. `display: none`
/// elements are skipped. Atomic inline-level boxes (`inline-block`, `inline-flex`, etc.)
/// produce placeholder items — they are laid out separately and placed as
/// atomic units in the inline flow. Recursion stops at [`MAX_LAYOUT_DEPTH`].
///
/// Also reports the **candidate-key set** for staleness reconciliation: a superset
/// of every entity that could carry an `InlineFlow` for this IFC in any pass = the
/// raw (unfiltered) direct children of the IFC parent plus the raw direct children
/// of every inline element recursed into (each is some run-parent's direct child,
/// hence a potential `run[0]`). The caller clears `InlineFlow` on candidates it does
/// not persist. Completeness matters at the `clear_inline_flows` consumers —
/// the two early-return exits in [`super::layout_inline_context_fragmented`], which
/// pass an empty persisted set and so clear every candidate, and the call inside
/// [`super::reconcile::reconcile_flows`]. Which removals then fire is that
/// docstring's subject — it owns the per-component removal/gating inventory — and
/// is not restated here.
///
/// The top-level members are tagged with the **realigned** top-level run-start key
/// ([`first_eligible_child`] of `children` — render's Layer-5 `run[0]`, which is NOT
/// `children.first()` when a leading child is positioned), threaded into the walk as
/// the initial group key; the caller persists each group from the packer's buckets.
///
/// `reference` is the inline size that percentages of margins and padding refer to, `None` if
/// it is indefinite.
pub(crate) fn collect_inline_items(
    dom: &EcsDom,
    children: &[Entity],
    parent_style: &ComputedStyle,
    parent_entity: Entity,
    reference: Option<f32>,
    track_source: bool,
) -> (Vec<InlineItem>, Vec<Entity>, Option<Entity>) {
    let mut items = Vec::new();
    // Candidate keys: seed with the IFC parent's raw direct children, then collect
    // every recursed inline element's raw direct children during the walk.
    let mut candidate_keys: Vec<Entity> = children.to_vec();
    let top_level_key = first_eligible_child(dom, children);
    let around = Around {
        box_element: parent_entity,
        root_horizontal: parent_style.writing_mode.is_horizontal(),
        reference,
        strut: 0.0,
        level: Level(0, parent_style.white_space),
    };
    collect_inline_items_inner(
        dom,
        children,
        parent_style,
        parent_entity,
        0,
        &mut items,
        top_level_key,
        &mut candidate_keys,
        around.within(parent_entity, parent_style),
        &mut { Level::NONE },
        track_source,
    );
    collapse_inline_whitespace(&mut items, track_source);
    settle_line_starts(&mut items);
    apply_text_transforms(&mut items);
    // `top_level_key` (render's `run[0]`) is the justification target group:
    // `text-align: justify` distributes free space over the top-level run group only
    // (see `FlowAlign::top_level_key`), so it is returned for the caller's `FlowAlign`.
    (items, candidate_keys, top_level_key)
}

/// Apply CSS `text-transform` (CSS Text 3 §2.1) to each text run's collapsed
/// text, in place, *after* §4.1.1 white-space collapse and *before* the line
/// packer measures/breaks it (§2.1.2 Order of Operations). Because the packer
/// reads `run.text` for both break opportunities and width measurement, the
/// transformed text drives line breaking and the persisted glyph positions, and
/// render paints `run.text` verbatim (no re-transform). Each run is transformed
/// independently — §2.1.1's "inline box boundaries must not introduce a word
/// boundary" across runs is a pre-existing gap, matching render's prior
/// per-segment behavior.
fn apply_text_transforms(items: &mut [InlineItem]) {
    for item in items {
        if let InlineItem::Text(run) = item {
            if run.text_transform != TextTransform::None {
                let transformed = if let Some(positions) = run.source_positions.take() {
                    let mut input = positions.into_iter();
                    let mut mapped = Vec::new();
                    let output = elidex_text::transform_with_source(
                        &run.text,
                        run.text_transform,
                        |_, count| {
                            // Collapse records one boundary per output scalar. Transform reports
                            // each scalar once, including multi-scalar case expansions. Verify with
                            // cargo test -p elidex-layout-block fragment_cursor
                            let pos = input
                                .next()
                                .expect("one source position per collapsed scalar");
                            mapped.extend((0..count).map(|expansion| {
                                crate::source_progress::SourcePosition {
                                    byte: pos.byte,
                                    expansion,
                                }
                            }));
                        },
                    );
                    run.source_positions = Some(mapped);
                    output
                } else {
                    apply_text_transform(&run.text, run.text_transform)
                };
                if let std::borrow::Cow::Owned(transformed) = transformed {
                    run.text = transformed;
                }
            }
        }
    }
}

/// What an element child of an inline run is to the run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InlineChild {
    /// `display: none`: no box.
    Hidden,
    /// Absolutely positioned: a placeholder for its static position.
    OutOfFlow,
    /// An atomic inline-level box, laid out by the dispatcher: an `inline-*` display, or an
    /// element with `display: inline` that `is_atomic_inline_element` names.
    Atomic,
    /// A pseudo-element: its generated text, no children.
    Generated,
    /// A `br` element: a forced line break, no children.
    Break,
    /// An inline element: its composed children continue the run.
    Inline,
}

/// How the inline item collection treats the element `child` with `style`. An
/// [`InlineChild::Inline`] element's `composed_children` are collected in turn, down to
/// [`MAX_LAYOUT_DEPTH`] levels below the run.
#[must_use]
pub fn inline_child(dom: &EcsDom, child: Entity, style: &ComputedStyle) -> InlineChild {
    if style.display == Display::None {
        InlineChild::Hidden
    } else if style.display != Display::Contents
        && crate::positioned::is_absolutely_positioned(style)
    {
        InlineChild::OutOfFlow
    } else if is_atomic_inline(style.display)
        || (style.display == Display::Inline
            && crate::helpers::is_atomic_inline_element(dom, child))
    {
        // An atomic inline is an inline-level box that establishes a formatting context or
        // is replaced (CSS Display 3 §A, *atomic inline*): an `inline-*` display, or an
        // element with `display: inline` that is replaced or a widget HTML §15.5 renders as
        // `inline-block` (`is_atomic_inline_element`).
        InlineChild::Atomic
    } else if dom.world().get::<&PseudoElementMarker>(child).is_ok() {
        InlineChild::Generated
    } else if style.display == Display::Inline
        && dom.has_tag(child, "br")
        && dom.is_html_namespace(child)
    {
        InlineChild::Break
    } else {
        InlineChild::Inline
    }
}

/// The run of a `br`. `pre-line` gives the break the white-space rules of a preserved segment
/// break (CSS Text 3 §4.1.1) whatever the element's own `white-space` is. No group key: a
/// break has no glyph to paint.
fn forced_break(br: Entity, style: &ComputedStyle) -> InlineItem {
    let mut run = StyledRun::from_style(br, br, br, String::from("\n"), style, None);
    run.white_space = WhiteSpace::PreLine;
    InlineItem::Text(run)
}

#[allow(clippy::too_many_arguments)]
fn collect_inline_items_inner(
    dom: &EcsDom,
    children: &[Entity],
    parent_style: &ComputedStyle,
    parent_entity: Entity,
    depth: u32,
    items: &mut Vec<InlineItem>,
    // Render-run-group this level's members persist under (the run-start `run[0]`
    // render reads `InlineFlow` off). `None` = not recorded (positioned subtree
    // with a direct block child → legacy; see `has_direct_block_child`).
    group_key: Option<Entity>,
    // Superset of every entity that could carry an `InlineFlow` for this IFC
    // (every run-parent's raw direct children) — the caller's staleness clear set.
    candidate_keys: &mut Vec<Entity>,
    around: Around,
    // The shallowest box visited since the last item: the nearest common ancestor of that item
    // and the next one.
    since: &mut Level,
    track_source: bool,
) {
    if depth >= MAX_LAYOUT_DEPTH {
        return;
    }
    for &child in children {
        *since = since.shallower(around.level);
        if let Some(style) = crate::try_get_style(dom, child) {
            let kind = inline_child(dom, child, &style);
            if kind == InlineChild::Hidden {
                continue;
            }
            // CSS 2.1 §9.3.1/§9.6: absolutely positioned elements are removed from flow.
            // Insert a zero-width placeholder to record static position
            // (CSS 2.1 §10.3.7 / §10.6.4).
            if kind == InlineChild::OutOfFlow {
                items.push(InlineItem::Placeholder(child));
                continue;
            }
            // Atomic inline-level box (CSS Display 3 §A `#atomic-inline`):
            // placeholder with zero size (filled later by `layout_atomic_items`).
            // A *static* atomic converges into its group's `InlineFlow` as an
            // `AtomicBox` member — render paints it by `walk()`-ing the entity at
            // its own (repositioned) `LayoutBox`. A *relative/sticky* atomic
            // (`positioned`) is painted in render's Layer 6 from its own `LayoutBox`
            // (CSS 2 §9.4.3 in-flow advance, Layer-6 paint), so it is NOT a flow
            // member (that would double-paint with Layer 6) — `LinePacker` records
            // its on-line position separately and layout repositions its box
            // preserving the relative offset (slice 3p-b-2). The `position` check
            // lives here because this arm `continue`s before the inline-element
            // relpos sub-flow handling below. The static atomic carries the current
            // `group_key` so a static atomic inside a relpos sub-flow becomes that
            // sub-flow's `AtomicBox` member (repositioned per group at persist);
            // `group_key` is ignored for a positioned atomic (never a flow member).
            if kind == InlineChild::Atomic {
                items.push(InlineItem::Atomic {
                    entity: child,
                    inline_size: 0.0,
                    block_size: 0.0,
                    group_key,
                    positioned: matches!(style.position, Position::Relative | Position::Sticky),
                    before: std::mem::replace(since, around.level),
                });
                continue;
            }
            // Pseudo-element: use its resolved generated text directly with its
            // own style (skip child recursion). The pre-layout generated-content
            // pass has already resolved `content` (incl. counter()) into the
            // pseudo's `TextContent`, so layout measures the real text. bidi and
            // text-transform no longer gate: the run persists in logical order and
            // render reorders for paint (slice 4) / transform is applied in-place
            // after collapse (no gate).
            if kind == InlineChild::Generated {
                if let Ok(tc) = dom.world().get::<&TextContent>(child) {
                    let text = tc.0.to_scalar().into_owned();
                    let box_element = around.within(child, &style).box_element;
                    let empty_box = around
                        .empty_box(child, &style)
                        .filter(|_| collapses_away(&text, style.white_space));
                    // Both runs have one source: a break before the line of the first must
                    // not finish it with the second, so the empty run comes first.
                    if empty_box.is_some() {
                        items.push(empty_run(child, box_element, &style, group_key, empty_box));
                    }
                    if track_source || !text.is_empty() {
                        items.push(InlineItem::Text(StyledRun::from_style(
                            child,
                            box_element,
                            child,
                            text,
                            &style,
                            group_key,
                        )));
                        store_ancestor(items, since, around.level);
                    }
                }
                continue;
            }
            // `br { display-outside: newline }` (HTML §15.3.4): the element is a forced
            // line break and its children generate nothing (CSS Display 3, appendix B).
            if kind == InlineChild::Break {
                items.push(forced_break(child, &style));
                store_ancestor(items, since, around.level);
                continue;
            }
            // Inline element: use its own style for its children. Every inline
            // element's raw direct children are candidate `InlineFlow` keys (any
            // could become a run-start `run[0]` in some pass) — record before
            // recursing so the caller can clear stale flows on them.
            let grandchildren = dom.composed_children(child);
            candidate_keys.extend_from_slice(&grandchildren);
            // CSS 2 §9.4.3: a relative/sticky positioned inline stays in-flow in the
            // IFC, but render paints its whole subtree in Layer 6 via `walk(child)`.
            // Slice 3p-b converges it as a **sub-flow** keyed on the subtree's first
            // eligible child (the parent flow advances past it, leaving the in-flow
            // gap) — unless the subtree is not single-linear-representable, in which
            // case `positioned_subflow_key` returns `None` and it falls to render's
            // legacy path. A non-positioned inline stays in the enclosing group.
            // CSS Display 3 §2.5: a boxless ancestor cannot start a positioned flow.
            let child_group = if style.display != Display::Contents
                && matches!(style.position, Position::Relative | Position::Sticky)
            {
                positioned_subflow_key(dom, &grandchildren, &style, around.root_horizontal)
            } else {
                group_key
            };
            let first = items.len();
            let within = around.within(child, &style);
            collect_inline_items_inner(
                dom,
                &grandchildren,
                &style,
                child,
                depth + 1,
                items,
                child_group,
                candidate_keys,
                within,
                since,
                track_source,
            );
            let empty_box = around
                .empty_box(child, &style)
                .filter(|_| !items[first..].iter().any(InlineItem::makes_line));
            if empty_box.is_some() || (track_source && grandchildren.is_empty()) {
                // In front of white space in the element, which may go to a line of its own
                // after text that overflows.
                items.insert(
                    first,
                    empty_run(child, within.box_element, &style, child_group, empty_box),
                );
            }
        } else if let Ok(tc) = dom.world().get::<&TextContent>(child) {
            // Text node: produce a run with the parent element's style. Neither bidi
            // nor text-transform gates persistence any more: the run persists in
            // logical order (render reorders RTL runs visually — slice 4) and
            // text-transform is applied in-place after collapse
            // (`apply_text_transforms`, threaded via `StyledRun::text_transform`).
            if track_source || !tc.0.is_empty() {
                let run =
                    with_text_style(dom, child, parent_entity, parent_style, |owner, style| {
                        StyledRun::from_style(
                            owner,
                            around.box_element,
                            child,
                            tc.0.to_scalar().into_owned(),
                            style,
                            group_key,
                        )
                    });
                items.push(InlineItem::Text(run));
                store_ancestor(items, since, around.level);
            }
        }
    }
}
