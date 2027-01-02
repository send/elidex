//! Persisted inline-layout geometry components ([`InlineFlow`] and friends).
//!
//! The layout->render handoff for inline text: one `InlineFlow` per render-run
//! group within an inline formatting context, its per-fragmentainer
//! [`InlineFragment`]s, the [`InlineFlowLine`]s inside them, the
//! [`InlineFlowRun`] payload, and the multicol [`ColumnFlowSlice`]. Split out of
//! `components.rs` for the same reason as the sibling `inline_style` module — to
//! keep the shared component-definition bucket under the 1000-line limit — and on
//! the same seam the file already grouped them by.

// Named at their origins rather than re-reached through `super`: this module's own
// docs argue about the `hecs` / `elidex-plugin` / `elidex-ecs` dependency direction, so
// the import list should show it. (`inline_style` imports from origin for the same
// reason; only `use super::*` is ruled out here, by clippy's `wildcard_imports`.)
use hecs::Entity;

/// Layout placed this element as a non-atomic inline box (CSS Display 3 §A).
/// This pass output includes single-line boxes without per-line rectangles.
#[derive(Clone, Copy, Debug)]
pub struct NonAtomicInlineBox;

/// Persisted collapsed + positioned inline runs for one render-run GROUP within an
/// inline formatting context (CSS 2 §9.4.2) — not one per IFC. `LinePacker` buckets
/// `flow_lines` per group, and a relatively-positioned or sticky subtree gets its own
/// group via `positioned_subflow_key`, so a single IFC persists several of these.
///
/// Produced once by layout (`elidex-layout-block`'s `LinePacker`), consumed by
/// render's display-list builder — the single source of inline-text geometry
/// (One-issue-one-way: render no longer re-collects / re-collapses / re-measures
/// / re-positions the DOM text). Stored on each GROUP's own run-start entity: the
/// top-level group keys on the run's first member that is not positioned (`InlineRun::key`
/// in `elidex-layout-block`), while a relpos/sticky sub-flow keys on that of its own run — a
/// descendant, not a top-level one.
///
/// Lives in `elidex-ecs` (not `elidex-plugin`, where `LayoutBox` lives) because
/// `InlineFlowRun` references the style-owning `Entity` and `elidex-plugin` does
/// not depend on `elidex-ecs`. The referenced entities are same-`EcsDom` DOM
/// entities (not per-VM identity handles), so intra-world references are sound.
///
/// Coordinates are stored along the **inline** and **block** axes, but layout
/// applies the writing-mode projection (the same `is_vertical` rule as
/// `static_positions` / inline `LayoutBox`es) at persist, so each scalar already
/// holds the **absolute physical coordinate for its axis**: for horizontal,
/// `inline_start` = physical x and `block_start` = physical y; for vertical,
/// `inline_start` = physical y and `block_start` = physical x. Render therefore
/// reads them without a coordinate transform, selecting the right field per writing
/// mode (no vertical-rl block-axis reversal — matching the box convention).
///
/// **Fragmentation (slice 4 / I).** A run that spans fragmentainers (paged-media
/// pages; columns, once I-multicol lands) carries one [`InlineFragment`] per
/// fragmentainer it spans — the inline portion of the project's fragment tree.
/// A 1-entity → N-fragment relation fits a component, unlike the N:M
/// entity↔layer relation that forces the layer tree into a standalone structure
/// (`docs/design/en/15-rendering-pipeline.md` §15.4.1 "Layer Tree as Independent
/// Structure"). A non-fragmented run has a single fragment at generation `0`. The
/// entity→fragments relation is 1:N (still one component on the run-start entity).
#[derive(Debug, Clone, PartialEq)]
pub struct InlineFlow {
    /// Writing axis of a finalized column group, absent for ordinary runs.
    pub column_vertical: Option<bool>,
    /// One entry per fragmentainer this IFC-run spans (a single entry for the
    /// non-fragmented common case). Render paints the fragment(s) whose
    /// [`generation`](InlineFragment::generation) matches the page being walked
    /// (`expected_generation`), all of them off the paged path.
    pub fragments: Vec<InlineFragment>,
}

impl InlineFlow {
    /// A flow with a single [`InlineFragment`] — the common case: one
    /// fragmentainer, or one paged page's per-page slice (paged writes the Vec at
    /// length-1-per-page, replacing it each page's full re-layout). `generation`
    /// is the fragmentainer discriminator (paged page number; `0` otherwise).
    #[must_use]
    pub fn single(generation: u32, lines: Vec<InlineFlowLine>) -> Self {
        Self {
            column_vertical: None,
            fragments: vec![InlineFragment {
                heads: std::collections::HashMap::new(),
                generation,
                column: None,
                lines,
            }],
        }
    }
}

/// One fragmentainer's worth of an [`InlineFlow`] — the per-(IFC-run,
/// fragmentainer) collapsed + positioned line set. The inline node of the
/// project's fragment tree (the 1:N entity→fragment relation that, unlike the
/// N:M layer tree of `docs/design/en/15-rendering-pipeline.md` §15.4.1, fits an
/// ECS component).
#[derive(Debug, Clone, PartialEq)]
pub struct InlineFragment {
    /// First (line, box) per owner, only for finalized column groups.
    pub heads: std::collections::HashMap<Entity, (usize, usize)>,
    /// Fragmentainer discriminator, consumed exactly like render's per-page
    /// `expected_generation` gate: the paged-media page number, or `0` for
    /// non-paged content (a non-fragmented run, or — once I-multicol lands —
    /// multicol columns, which coexist on one surface at absolute coords). Off the
    /// paged path staleness is reconciled by layout explicitly removing the
    /// [`InlineFlow`] component, not by generation comparison.
    pub generation: u32,
    /// The column of the multicol container in which these lines are, if the run breaks
    /// between columns: then it has one fragment for each of its columns. Also for a whole run
    /// that begins with a text directly in a broken box: a text has no box, so it has no
    /// [`InColumn`](super::InColumn). `None` for every other run.
    pub column: Option<u32>,
    /// This fragment's line boxes in block order, continuation-rebased so the
    /// first kept line sits at the fragmentainer's block-start (absolute,
    /// already-projected coords — render reads them without a transform).
    pub lines: Vec<InlineFlowLine>,
}

/// An inline box starts painting just before its first member on this line
/// (CSS 2 Appendix E.2, step 7.2.1). The rectangle travels with its fragment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InlineBoxStart {
    /// Element that owns the box, independent of the text style owner.
    pub element: Entity,
    /// Logical rectangle. The inline offset is relative to the addressed member (or
    /// the line origin without one), and the block offset to this line's block start.
    pub rect: elidex_plugin::Rect,
    /// Index among the element's lines in this fragment.
    pub fragment: usize,
    /// Index in logical run order, or the run count for a trailing box.
    pub before_run: usize,
    /// The next address for this element within the same fragment.
    pub next: Option<(usize, usize)>,
    /// A forced blank line has geometry but no background event.
    pub geometry_only: bool,
}

impl InlineBoxStart {
    /// Resolve the logical rectangle against the current positioned line.
    #[must_use]
    pub fn physical_rect(&self, line: &InlineFlowLine, vertical: bool) -> elidex_plugin::Rect {
        let anchor = line
            .runs
            .get(self.before_run)
            .map_or(line.inline_origin, InlineFlowRun::inline_start);
        let inline = anchor + self.rect.origin.x;
        let block = line.block_start + self.rect.origin.y;
        let size = self.rect.size;
        if vertical {
            elidex_plugin::Rect::new(block, inline, size.height, size.width)
        } else {
            elidex_plugin::Rect::new(inline, block, size.width, size.height)
        }
    }
}

/// One positioned line box within an [`InlineFragment`].
#[derive(Debug, Clone, PartialEq)]
pub struct InlineFlowLine {
    /// Aligned end of the line on the physical inline axis, for scrollable overflow.
    pub inline_end: f32,
    /// Positioned inline origin for ranges without a paint member.
    pub inline_origin: f32,
    /// Absolute block-axis offset of this line box's block-start edge — physical y
    /// (line top) for horizontal, physical x (column block-start edge) for vertical.
    pub block_start: f32,
    /// Line box block size (CSS 2 §10.8 line height calculations). Horizontal layout
    /// places each run's baseline at `block_start + ascent` (the leading-naive
    /// legacy behaviour) and does not yet read this (a later slice distributes
    /// half-leading, CSS 2 §10.8.1). Vertical layout **does** consume it: the glyph
    /// column center is `block_start + block_size / 2`.
    pub block_size: f32,
    /// Logical-order paintable members on this line ([`InlineFlowRun::Text`] runs
    /// and [`InlineFlowRun::AtomicBox`] inline-level boxes, interleaved in order).
    pub runs: Vec<InlineFlowRun>,
    /// Box starts in logical order, including boxes without a glyph run.
    pub boxes: InlineBoxStarts,
    /// `text-align: justify` within-run extra advance: render's `place_glyphs` adds
    /// this once per within-run `is_word_separator` cluster (CSS Text 3 §6.4). `0.0`
    /// for every non-justified line (the common case). Layout bakes the *between-run*
    /// expansion into each run's `inline_start` separately, so the two are disjoint;
    /// the layout/render split rationale lives on the producer (`pack::bake_justify`).
    pub justify_word_spacing: f32,
}

/// One paintable member of an [`InlineFlowLine`], stored in logical order.
///
/// A [`Text`](InlineFlowRun::Text) run is shaped and emitted at its `inline_start`;
/// an [`AtomicBox`](InlineFlowRun::AtomicBox) is painted by `walk()`-ing the entity
/// at its own (absolute) `LayoutBox`. The members are *stored* in logical order, but
/// render's current consumer (`emit_inline_flow`) does not yet paint them in a single
/// interleaved pass: it emits all `Text` runs first, then `walk()`s the collected
/// `AtomicBox` entities after the `InlineFlow` read borrow drops (`walk()` needs
/// `&mut` access). In the common case the members occupy disjoint positions, so the
/// order is not visually observable; where they DO overlap (e.g. negative margins
/// pulling an atomic box over adjacent text), the text-before-atomic order changes
/// which paints on top. A future bidi pass (slice 4) that needs strict visual order
/// would replace this with a single interleaved walk.
#[derive(Debug, Clone, PartialEq)]
pub enum InlineFlowRun {
    /// A contiguous same-style collapsed text run.
    Text {
        /// Element/pseudo entity whose `ComputedStyle` paints this run (render
        /// re-reads colour / font / decoration / transform / opacity / spacing
        /// from it — layout owns geometry, render owns paint-time style).
        entity: Entity,
        /// Collapsed text (CSS Text 3 §4.1.1 Phase I), this line, this style-run.
        text: String,
        /// Absolute inline-axis start, `text-align` already applied — physical x
        /// for horizontal, physical y (pen top) for vertical.
        inline_start: f32,
        /// From the line's `block_start` to the baseline; in a vertical line, to the column center.
        baseline: f32,
    },
    /// A static (non-positioned) atomic inline-level box (CSS Display 3 §A
    /// `#atomic-inline`: `inline-block`/`-flex`/`-grid`/`-table` — an inline-level
    /// box that establishes its own formatting context and cannot split across
    /// lines). Render paints it by `walk()`-ing the entity at its **own** absolute
    /// `LayoutBox`, which layout repositions to `inline_start` (this line's
    /// `block_start`) at persist — so render reads the box, not this field. The
    /// box is the single source of the rendered rect (size + padding/border/margin
    /// live only there); `inline_start` records the text-align-baked inline
    /// position layout used to place the box (parallel to [`Text`](Self::Text)).
    AtomicBox {
        /// The atomic inline-level element whose `LayoutBox` holds its geometry.
        entity: Entity,
        /// Absolute inline-axis start, `text-align` already applied — the position
        /// layout repositioned the atomic's `LayoutBox` to (render paints via the
        /// box, so it does not re-read this).
        inline_start: f32,
    },
}

impl InlineFlowRun {
    /// The member's style/paint entity, common to both variants.
    #[must_use]
    pub fn entity(&self) -> Entity {
        match self {
            Self::Text { entity, .. } | Self::AtomicBox { entity, .. } => *entity,
        }
    }

    /// The member's absolute inline-axis start, common to both variants.
    #[must_use]
    pub fn inline_start(&self) -> f32 {
        match self {
            Self::Text { inline_start, .. } | Self::AtomicBox { inline_start, .. } => *inline_start,
        }
    }

    /// Mutable access to the run's inline-axis start, common to both variants
    /// (used by layout to fold IFC-local → absolute and bake the `text-align`
    /// offset uniformly across text and atomic members).
    pub fn inline_start_mut(&mut self) -> &mut f32 {
        match self {
            Self::Text { inline_start, .. } | Self::AtomicBox { inline_start, .. } => inline_start,
        }
    }

    /// The collapsed text of a [`Text`](Self::Text) member, or `None` for an
    /// [`AtomicBox`](Self::AtomicBox) (which carries no text — its content is
    /// painted by walking the box).
    #[must_use]
    pub fn text(&self) -> Option<&str> {
        match self {
            Self::Text { text, .. } => Some(text),
            Self::AtomicBox { .. } => None,
        }
    }
}

/// What one column has of the runs of a block container that break between columns.
///
/// `layout_inline_context_fragmented` writes it on the block container, with the lines at their
/// place in this column. It waits there until the column ends, and a parent that moves the box
/// moves the lines too (`shift_descendants`). Then the multicol fill takes it (get + remove), and
/// `commit_columns` writes one [`InlineFlow`] for each run after the last column, with an
/// [`InlineFragment`] for each column: the next column lays the block container out again, which
/// clears its flows, so the flow is complete only then.
///
/// **Never read by render**: transport within one layout pass, not state. It is a component (per
/// entity, `Send + Sync`, not a per-VM identity handle — the side-store→component rule). The
/// inline layout reconciles it insert-or-remove each pass, mirroring `clear_inline_flows`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ColumnFlowSlice {
    /// The lines of this column, by the first node of the run that they are of.
    pub flow_groups: Vec<(Entity, Vec<InlineFlowLine>)>,
    /// The atomic inlines and the inline boxes that got their box in this column, for
    /// [`InColumn`](super::InColumn). A column lays out all atomics that are left of the run, so
    /// the next one names some of them again; the last to name one wrote its box.
    pub laid_out: Vec<Entity>,
}

/// Logical starts on one line. One wrapped span needs no allocation here.
pub type InlineBoxStarts = smallvec::SmallVec<[InlineBoxStart; 1]>;
