//! Block formatting context layout and shared layout helpers.
//!
//! Provides the block layout algorithm, inline formatting context,
//! and shared utilities (sanitize, box model helpers, etc.) used by
//! all layout algorithm crates.

pub mod block;
pub mod column_effects;
pub mod content_alignment;
mod dispatch;
pub mod helpers;
pub mod inline;
pub mod intrinsic;
pub mod paint_order;
pub mod positioned;
pub mod source_progress;
pub mod table_parts;

// First used by the P-A0 selector after this standalone prerequisite lands.
#[cfg_attr(not(test), allow(dead_code))]
#[path = "source_progress/ordered_map.rs"]
mod ordered_map;

use elidex_ecs::{EcsDom, Entity, Placement};
use elidex_plugin::{CssSize, EdgeSizes, LayoutBox, Point, Size, WritingModeContext};
use elidex_text::FontDatabase;

use crate::block::float::FloatFrame;

// Re-export all helpers for backward compatibility.
pub use dispatch::{layout_block_only, FormattingDispatch, LayoutFn, BLOCK_ONLY};
pub use helpers::{
    adjust_min_max_for_border_box, baseline_compatible, block_pb, clamp_min_max,
    composed_children_flat, effective_align, flatten_contents, get_intrinsic_size, get_style,
    horizontal_pb, inline_pb, resolve_box_model, resolve_dimension_value, resolve_explicit_height,
    resolve_gap, resolve_margins, resolve_min_max, resolve_padding, restore_descendant_styles,
    sanitize, sanitize_border, sanitize_edge_values, sanitize_non_negative, sanitize_padding,
    save_descendant_styles, total_gap, try_get_style, vertical_pb,
};

// ---------------------------------------------------------------------------
// Fragmentation types (CSS Fragmentation Level 3)
// ---------------------------------------------------------------------------

/// Type of fragmentation context.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FragmentationType {
    /// Page-based fragmentation (CSS Paged Media).
    Page,
    /// Column-based fragmentation (CSS Multi-column).
    Column,
}

/// Context passed into layout when inside a fragmentation container.
#[derive(Clone, Copy, Debug)]
pub struct FragmentainerContext {
    /// Available block-axis size before the next break opportunity.
    pub available_block_size: f32,
    /// Type of fragmentation.
    pub fragmentation_type: FragmentationType,
}

/// Result of a layout pass, including an optional break token for fragmentation.
#[derive(Clone, Debug)]
pub struct LayoutOutcome {
    /// The layout box produced by this fragment.
    pub layout_box: LayoutBox,
    /// In-flow content extent before applying the block's specified size.
    /// Table cells use this to align contents within the final row slot.
    pub natural_block_size: Option<f32>,
    /// Hypothetical positions in layout coordinates that still need an ancestor containing block.
    pub static_positions: std::collections::HashMap<Entity, Point>,
    /// If layout was interrupted by a fragmentainer break, the token to resume.
    pub break_token: Option<BreakToken>,
    /// Whether the content before `break_token` is larger than the space it had. Without a
    /// token the caller compares the size of `layout_box`. Only block layout reports it.
    pub overflows: bool,
    /// With a `break_token`: where the content before the break ends, from the block start of
    /// the margin box. `None` without a token, and where the formatter does not know it.
    pub extent: Option<f32>,
    /// CSS Fragmentation L3 §3.1.1: propagated forced break-before from first child.
    pub propagated_break_before: Option<elidex_plugin::BreakValue>,
    /// CSS Fragmentation L3 §3.1.1: propagated forced break-after from last child.
    pub propagated_break_after: Option<elidex_plugin::BreakValue>,
}

impl From<LayoutBox> for LayoutOutcome {
    fn from(lb: LayoutBox) -> Self {
        Self {
            layout_box: lb,
            natural_block_size: None,
            static_positions: std::collections::HashMap::new(),
            break_token: None,
            overflows: false,
            extent: None,
            propagated_break_before: None,
            propagated_break_after: None,
        }
    }
}

/// Token that records where layout was interrupted, allowing resumption.
#[derive(Clone, Debug)]
pub struct BreakToken {
    /// The entity whose layout was interrupted.
    pub entity: Entity,
    /// How much block-axis size was consumed before the break.
    pub consumed_block_size: f32,
    /// Layout-mode-specific data for resumption.
    pub mode_data: Option<BreakTokenData>,
}

impl BreakToken {
    /// This token, then that of the child in which the break is, and so on inwards. The token of
    /// a flex, grid or table container is the last.
    pub fn chain(&self) -> impl Iterator<Item = &Self> {
        std::iter::successors(Some(self), |token| match &token.mode_data {
            Some(BreakTokenData::Block {
                continuation: BlockContinuation::InterruptedChild(child),
                ..
            }) => Some(&**child),
            _ => None,
        })
    }
}

/// How block layout resumes at its recorded child index.
#[derive(Clone, Debug)]
pub enum BlockContinuation {
    ChildBoundary,
    InterruptedChild(Box<BreakToken>),
    LocalRun {
        first: Entity,
        progress: source_progress::SourceProgress,
    },
}

/// Layout-mode-specific data stored in a [`BreakToken`].
#[derive(Clone, Debug)]
pub enum BreakTokenData {
    /// Block layout: index of the next child to lay out.
    Block {
        child_index: usize,
        continuation: BlockContinuation,
    },
    /// Flex layout: line and item indices, with optional child break token
    /// for flex items that contain fragmentable content.
    Flex {
        line_index: usize,
        item_index: usize,
        /// If the item at `item_index` was itself fragmented (e.g., contains
        /// block children), this token resumes its child layout.
        child_break_token: Option<Box<BreakToken>>,
    },
    /// Grid layout: row index and spanning item break tokens.
    Grid {
        row_index: usize,
        /// Spanning items that were fragmented at this break row.
        /// Each entry is `(item_entity, child_break_token)` for resumption.
        child_break_tokens: Vec<(Entity, Box<BreakToken>)>,
    },
    /// Table layout: row index and optional header/footer entities for
    /// repetition in continuation fragments.
    Table {
        row_index: usize,
        /// Entity of the thead row group to re-layout at the top of each fragment.
        thead_entity: Option<Entity>,
        /// Entity of the tfoot row group to re-layout at the bottom of each fragment.
        tfoot_entity: Option<Entity>,
    },
}

// ---------------------------------------------------------------------------
// Intrinsic sizing (CSS Sizing Level 3)
// ---------------------------------------------------------------------------

/// Min-content and max-content intrinsic sizes for an element.
///
/// Used by flex (4.5 automatic minimum), grid (12.3-12.6 track sizing),
/// and shrink-to-fit width calculations (CSS 2.1 10.3.5).
#[derive(Clone, Copy, Debug, Default)]
pub struct IntrinsicSizes {
    /// The narrowest an element can be without overflow (longest unbreakable segment).
    pub min_content: f32,
    /// The widest an element would be given infinite available space (no line breaks).
    pub max_content: f32,
}

// ---------------------------------------------------------------------------
// Subgrid context (CSS Grid Level 2 2)
// ---------------------------------------------------------------------------

/// Parent grid track context for subgrid children (CSS Grid Level 2 2).
///
/// When a grid item uses `subgrid` on one or both axes, the parent grid's
/// resolved track sizes and line names are passed down via this context.
#[derive(Clone, Debug)]
pub struct SubgridContext {
    /// Resolved parent column track sizes (subgrid span only). `None` if not subgridded on columns.
    pub col_sizes: Option<Vec<f32>>,
    /// Resolved parent row track sizes (subgrid span only). `None` if not subgridded on rows.
    pub row_sizes: Option<Vec<f32>>,
    /// Parent column line names (for merging with subgrid's own names).
    pub col_line_names: Vec<Vec<String>>,
    /// Parent row line names (for merging with subgrid's own names).
    pub row_line_names: Vec<Vec<String>>,
    /// Parent column gap (CSS Grid L2 2.4: subgridded axis inherits parent gap).
    pub col_gap: Option<f32>,
    /// Parent row gap (CSS Grid L2 2.4: subgridded axis inherits parent gap).
    pub row_gap: Option<f32>,
}

// ---------------------------------------------------------------------------
// Layout input and dispatch
// ---------------------------------------------------------------------------

/// Content-box sizing input which the receiving formatter reconciles with its own metrics.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub enum FitTarget {
    #[default]
    None,
    /// The parent asks for the fit-content size on the box's own inline axis, where that size
    /// is `auto` and not assigned. The dispatcher measures the content and passes the result
    /// on as [`Self::ShrinkToFit`]; without a dispatcher the box keeps its own sizing.
    FitContent,
    /// Intrinsic fit on the inline axis. Replaced boxes resolve that axis from their ratio.
    ShrinkToFit(Size<Option<f32>>),
    /// Preferred dimensions resolved against the occupied grid area.
    GridArea(Size<Option<f32>>),
}

/// Where an assigned size comes from.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub enum SizeOrigin {
    /// Percentages of the children resolve against it.
    #[default]
    Definite,
    /// The algorithm of the parent set it, not the content: a minimum or maximum that changed the
    /// size of an absolutely positioned box, or flexing on a vertical main axis (CSS Flexbox 1
    /// §9.8 names the cases where that size is definite). The content is laid out in it, but it
    /// is no reference for percentages.
    Set,
    /// The size of the content, handed back: a flex item that is not stretched, an absolutely
    /// positioned box. It was found without a size on this axis, so it is no space for the
    /// content: laid out in it, the content could change and no longer fit.
    Content,
}

/// Used content dimensions and margins established by the parent formatter.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UsedAssignment {
    /// Independently established physical content axes.
    pub content: Size<Option<f32>>,
    pub fit: FitTarget,
    /// Where the size on each physical content axis comes from, if it is assigned.
    pub origin: Size<SizeOrigin>,
    /// Used physical margins, measured from the margin-box origin.
    pub margin: EdgeSizes<Option<f32>>,
    /// The physical axes on which the parent applies the box's minimum and maximum itself, so
    /// that the box is sized without them: the main axis of a flex item while its base size is
    /// measured (CSS Flexbox 1 §9.2 step 3).
    pub limits_by_parent: Size<bool>,
    /// The physical axes on which the box is a subgrid of its parent grid: its preferred size
    /// and its limits are ignored there (CSS Grid 2 §9).
    pub subgridded: Size<bool>,
}

impl Default for UsedAssignment {
    fn default() -> Self {
        Self {
            content: Size {
                width: None,
                height: None,
            },
            fit: FitTarget::None,
            origin: Size {
                width: SizeOrigin::Definite,
                height: SizeOrigin::Definite,
            },
            margin: EdgeSizes::default(),
            limits_by_parent: Size {
                width: false,
                height: false,
            },
            subgridded: Size {
                width: false,
                height: false,
            },
        }
    }
}

/// An assigned dimension can position a box without resolving percentages
/// inside it (CSS Sizing 3 §2, definite and indefinite sizes).
#[derive(Clone, Copy, Debug)]
pub struct AssignedAxis {
    pub used: Option<f32>,
    /// The used size, unless it is that of the content ([`SizeOrigin::Content`]).
    known: Option<f32>,
    reference: Option<f32>,
}

impl AssignedAxis {
    /// Only consult the box's own sizing rules when no size was assigned.
    pub fn reference_or_else(self, fallback: impl FnOnce() -> Option<f32>) -> Option<f32> {
        if self.used.is_some() {
            self.reference
        } else {
            fallback()
        }
    }

    /// The size that the content is laid out in: the assigned one if it is known, or what the
    /// box's own sizing rules give when no size was assigned.
    pub fn known_or_else(self, fallback: impl FnOnce() -> Option<f32>) -> Option<f32> {
        if self.used.is_some() {
            self.known
        } else {
            fallback()
        }
    }
}

impl UsedAssignment {
    /// Prefer established axes; otherwise use the formatter's fit target.
    #[must_use]
    pub fn axis(self, width: bool) -> AssignedAxis {
        let select = |size: Size<Option<f32>>| if width { size.width } else { size.height };
        let used = select(self.content).or_else(|| match self.fit {
            FitTarget::None | FitTarget::FitContent => None,
            FitTarget::ShrinkToFit(fit) | FitTarget::GridArea(fit) => select(fit),
        });
        let origin = if width {
            self.origin.width
        } else {
            self.origin.height
        };
        AssignedAxis {
            used,
            known: used.filter(|_| origin != SizeOrigin::Content),
            reference: used.filter(|_| origin == SizeOrigin::Definite),
        }
    }

    /// Resolve only edges not already assigned by the parent.
    pub fn resolved_margins(self, style: &elidex_plugin::ComputedStyle, inline: f32) -> EdgeSizes {
        let edge =
            |value: Option<f32>, dim| value.unwrap_or_else(|| block::resolve_margin(dim, inline));
        EdgeSizes::new(
            edge(self.margin.top, &style.margin_top),
            edge(self.margin.right, &style.margin_right),
            edge(self.margin.bottom, &style.margin_bottom),
            edge(self.margin.left, &style.margin_left),
        )
    }

    /// Apply the established margins to the formatter's resolved edges.
    #[must_use]
    pub fn margins(self, resolved: EdgeSizes) -> EdgeSizes {
        EdgeSizes::new(
            self.margin.top.unwrap_or(resolved.top),
            self.margin.right.unwrap_or(resolved.right),
            self.margin.bottom.unwrap_or(resolved.bottom),
            self.margin.left.unwrap_or(resolved.left),
        )
    }
}

/// Unreachable side of a scrollport in physical, unscrolled layout coordinates.
#[derive(Clone, Copy, Debug)]
pub enum ScrollEdge {
    Low(f32),
    High(f32),
}

#[derive(Clone, Copy, Debug, Default)]
pub struct ScrollLimits {
    pub x: Option<ScrollEdge>,
    pub y: Option<ScrollEdge>,
    /// Principal writing mode and direction (CSS Writing Modes 4 §8), those of the initial
    /// containing block. Like viewport_edges, this survives nested scrollports; it is used by
    /// viewport-fixed children and by [`Self::flow_for_children`].
    pub viewport_flow: WritingModeContext,
    /// Root scroll edges before any descendant scroll container replaced them.
    viewport_edges: (Option<ScrollEdge>, Option<ScrollEdge>),
    /// Sizing pass used to establish a scrollport's own padding-box frame.
    pub measuring: bool,
}

impl ScrollLimits {
    /// Capture the viewport context once at the root of a screen or page layout.
    #[must_use]
    pub fn root(
        flow: WritingModeContext,
        style: &elidex_plugin::ComputedStyle,
        rect: elidex_plugin::Rect,
    ) -> Self {
        Self {
            viewport_flow: flow,
            ..Self::default()
        }
        .for_scrollport(style, rect, true)
    }

    /// The writing mode and direction that `entity`, with `style` its style, has as the
    /// containing block of its children: its own, except that the direction of the Document
    /// and of its root element is the principal one (CSS Writing Modes 4 §§8, 8.1).
    ///
    /// The mode of the root element stays its own computed one, although its used value is
    /// the principal one too (`#11-root-used-writing-mode`).
    #[must_use]
    pub fn flow_for_children(
        &self,
        dom: &EcsDom,
        entity: Entity,
        style: &elidex_plugin::ComputedStyle,
    ) -> WritingModeContext {
        let principal = self.viewport_flow.direction;
        // This runs for every box in every layout. Where the two directions agree, which box
        // it is does not matter, so the tree is read only where they differ.
        let direction = if style.direction != principal
            && dom.document_root().is_some_and(|document| {
                document == entity || dom.first_element_child(document) == Some(entity)
            }) {
            principal
        } else {
            style.direction
        };
        WritingModeContext::new(style.writing_mode, direction)
    }

    #[must_use]
    pub fn for_viewport(self) -> Self {
        Self {
            x: self.viewport_edges.0,
            y: self.viewport_edges.1,
            ..self
        }
    }

    #[must_use]
    pub fn for_scrollport(
        self,
        style: &elidex_plugin::ComputedStyle,
        rect: elidex_plugin::Rect,
        root: bool,
    ) -> Self {
        let horizontal = style.writing_mode.is_horizontal();
        let rtl = style.direction == elidex_plugin::Direction::Rtl;
        let edge = |low, extent, reversed| {
            Some(if reversed {
                ScrollEdge::High(low + extent)
            } else {
                ScrollEdge::Low(low)
            })
        };
        let mut limits = Self {
            x: if root || style.overflow_x.allows_programmatic_scroll() {
                edge(
                    rect.origin.x,
                    rect.size.width,
                    if horizontal {
                        rtl
                    } else {
                        style.writing_mode == elidex_plugin::WritingMode::VerticalRl
                    },
                )
            } else {
                self.x
            },
            y: if root || style.overflow_y.allows_programmatic_scroll() {
                edge(rect.origin.y, rect.size.height, !horizontal && rtl)
            } else {
                self.y
            },
            ..self
        };
        if root {
            limits.viewport_edges = (limits.x, limits.y);
        }
        limits
    }
}

/// Outer formatting context of the box being laid out.
#[derive(Debug, Clone, Copy, Default)]
pub enum ItemContext {
    #[default]
    NormalFlow,
    /// The table finishes positioned descendants after aligning the cell contents.
    TableCell,
    /// A table cell with a percentage height, measured before its row has a height (CSS Tables 3
    /// §3.10.2, [`block::size_child_of_measured_cell`]). Else as [`Self::NormalFlow`].
    TableCellMeasure,
    /// Flex items and intrinsic Grid probes establish an independent context.
    Independent,
    /// CSS Grid 2 §§6.1–6.2: fit the item in its definite grid area.
    GridArea(block::GridItemSizing),
}

/// Physical percentage bases selected by the containing block, before the
/// formatting algorithm chooses its available space. An indefinite axis has
/// no reference, even when the algorithm needs a finite working dimension.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PercentageBasis {
    /// Physical width and height, including definite zeroes.
    pub size: elidex_plugin::Size<Option<f32>>,
    /// The containing block's writing mode and direction. The mode establishes the axis for
    /// percentage edges.
    pub flow: WritingModeContext,
}

impl PercentageBasis {
    /// Select an independently definite reference on each physical axis.
    #[must_use]
    pub fn new(width: Option<f32>, height: Option<f32>, flow: WritingModeContext) -> Self {
        Self {
            size: elidex_plugin::Size { width, height },
            flow,
        }
    }

    /// A definite width and optional height from the owning formatting context.
    #[must_use]
    pub fn from_size(size: CssSize, flow: WritingModeContext) -> Self {
        Self::new(Some(size.width), size.height, flow)
    }

    /// Horizontal, left-to-right initial containing block, for a layout with no document
    /// around it.
    #[must_use]
    pub fn horizontal(size: CssSize) -> Self {
        Self::from_size(size, WritingModeContext::default())
    }

    /// CSS Box 4 §4.1: percentage padding uses the containing inline size.
    #[must_use]
    pub fn inline(self) -> Option<f32> {
        if self.flow.is_horizontal() {
            self.size.width
        } else {
            self.size.height
        }
    }
}

/// Contextual parameters for a single child layout invocation.
#[derive(Debug, Clone, Copy)]
pub struct LayoutInput<'a> {
    /// Containing block references, independent of the available space.
    pub basis: PercentageBasis,
    /// Available physical height when the percentage reference in `containing.height` is
    /// indefinite, and where it comes from: [`SizeOrigin::Set`] or [`SizeOrigin::Content`].
    pub available_height_if_indefinite: Option<(f32, SizeOrigin)>,
    /// The context of this box. In the input that [`block::stack_block_children`] gets, that of
    /// the box whose children it stacks.
    pub item_context: ItemContext,
    /// Assignments for this box only.
    pub assigned: UsedAssignment,
    /// Algorithmic available space. Percentages use `basis`.
    pub containing: CssSize,
    /// Offset from the containing block origin.
    pub offset: Point,
    /// Font database for text measurement.
    pub font_db: &'a FontDatabase,
    /// Recursion depth guard.
    pub depth: u32,
    /// Floats of the nearest ancestor BFC, seen from `offset`.
    ///
    /// Non-BFC blocks forward this to children for float propagation
    /// (CSS 2.1 9.5), moved to each child's own start. BFC-establishing
    /// elements create their own `FloatContext` and ignore this field.
    pub float_ctx: Option<FloatFrame<'a>>,
    /// Viewport dimensions for fixed positioning.
    ///
    /// Set at the root layout and propagated downward. Fixed-positioned
    /// elements use this as their containing block (CSS 2.1 10.1).
    pub viewport: Option<Size>,
    pub scroll_limits: ScrollLimits,
    /// Fragmentation context (if inside a fragmentainer).
    pub fragmentainer: Option<&'a FragmentainerContext>,
    /// Continuation within the same immutable DOM and style input. A new run,
    /// including a run after input changes, starts with `None`. Fragmentainer
    /// geometry may change between fragments (CSS Break 3 §5.1).
    pub break_token: Option<&'a BreakToken>,
    /// Parent grid context for subgrid items (CSS Grid Level 2 2).
    pub subgrid: Option<&'a SubgridContext>,
    /// Layout generation counter for paged media (0 = non-paged, always visible).
    pub layout_generation: u32,
    /// `true` when this layout is a **throwaway probe** whose outputs are
    /// discarded — intrinsic sizing (min/max-content, [`probe`](Self::probe)) or a
    /// multicol balanced-fill search probe. Inherited by every child input
    /// (threaded like `layout_generation`), so a multicol nested inside an
    /// ancestor's probe sees `is_probe == true` and **suppresses its standalone
    /// fragment-tree store write** (`commit_columns` is the only store
    /// writer; the F1 own-probe invariant covers a multicol's OWN search probe,
    /// this flag covers an ANCESTOR's). `false` on the real (definitive) layout.
    pub is_probe: bool,
}

impl<'a> LayoutInput<'a> {
    /// What the layout output written for this input is.
    #[must_use]
    pub fn placement(&self) -> Placement {
        Placement::from_probe(self.is_probe)
    }

    /// Whether this box is a cell measured under [`ItemContext::TableCellMeasure`].
    #[must_use]
    pub fn measures_cell(&self) -> bool {
        matches!(self.item_context, ItemContext::TableCellMeasure)
    }

    /// Resolve the outer grid-item box before the inner formatter lays out its contents.
    #[must_use]
    pub fn resolve_item(self, style: &elidex_plugin::ComputedStyle) -> Self {
        match self.item_context {
            ItemContext::GridArea(target) => Self {
                assigned: target.resolve(style, &self),
                item_context: ItemContext::Independent,
                ..self
            },
            _ => self,
        }
    }

    /// The flow of the basis that this box, `entity` with `style` its style, gives its
    /// children: [`ScrollLimits::flow_for_children`].
    #[must_use]
    pub fn flow_for_children(
        &self,
        dom: &EcsDom,
        entity: Entity,
        style: &elidex_plugin::ComputedStyle,
    ) -> WritingModeContext {
        self.scroll_limits.flow_for_children(dom, entity, style)
    }

    /// Physical space for auto layout, including a measured but percentage-indefinite height.
    #[must_use]
    pub fn available_height(&self) -> Option<f32> {
        self.containing.height.or(self
            .available_height_if_indefinite
            .map(|(height, _)| height))
    }

    /// Create a probe `LayoutInput` for intrinsic sizing (min/max-content).
    ///
    /// Sets `offset` to zero, all optional context fields to `None`, and
    /// `is_probe` to `true` (intrinsic sizing is a throwaway pass — its multicol
    /// descendants must not write the fragment-tree store). `basis` is the containing
    /// block's, which the available width does not tell.
    /// Use struct update syntax to override individual fields if needed:
    /// ```ignore
    /// let input = LayoutInput { containing_height: Some(h), ..LayoutInput::probe(&env, basis, w) };
    /// ```
    #[must_use]
    pub fn probe(env: &LayoutEnv<'a>, basis: PercentageBasis, containing_width: f32) -> Self {
        Self {
            available_height_if_indefinite: None,
            basis,
            item_context: crate::ItemContext::NormalFlow,
            assigned: UsedAssignment::default(),
            containing: CssSize::width_only(containing_width),
            offset: Point::ZERO,
            font_db: env.font_db,
            depth: env.depth + 1,
            float_ctx: None,
            scroll_limits: env.scroll_limits,
            viewport: env.viewport,
            fragmentainer: None,
            break_token: None,
            subgrid: None,
            layout_generation: 0,
            is_probe: true,
        }
    }
}

/// The "no probe" mark of the intrinsic measure ([`LayoutEnv::no_probe`]). Under it the
/// orthogonal branch of the measure, its one way into layout, gives zero instead of a probe
/// layout.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NoProbe {
    /// Not set. The block measure sets it on the atomic inlines of a run.
    #[default]
    Off,
    /// Not set, and no run below sets it: a table column must hold what its cells hold. A block
    /// of a definite size does: it does not need the size of what it holds.
    Never,
    On,
}

/// Shared layout environment: immutable resources passed through layout call chains.
///
/// Groups `font_db`, `dispatch`, `depth`, and `viewport` to reduce
/// parameter count in layout functions.
#[derive(Clone, Copy)]
pub struct LayoutEnv<'a> {
    /// Font database for text measurement.
    pub font_db: &'a FontDatabase,
    /// How to reach the formatter of a child.
    pub dispatch: FormattingDispatch,
    /// Recursion depth guard.
    pub depth: u32,
    /// Viewport dimensions for fixed positioning.
    pub viewport: Option<Size>,
    pub scroll_limits: ScrollLimits,
    /// Layout generation counter for paged media (propagated to child inputs).
    pub layout_generation: u32,
    /// Throwaway-probe flag (see [`LayoutInput::is_probe`]) carried through the
    /// `LayoutEnv` path so a multicol reached via the env (e.g. an atomic inline
    /// laid by `layout_atomic_items` during an ancestor's intrinsic-sizing /
    /// balanced-fill probe) suppresses its fragment-tree store write.
    pub is_probe: bool,
    /// The "no probe" mark of the intrinsic measure, carried by [`Self::deeper`]. Layout
    /// entries start with it off ([`Self::from_input`]).
    pub no_probe: NoProbe,
    /// Whether the boxes laid out in this environment are children of a cell being measured
    /// ([`LayoutInput::measures_cell`]).
    pub measures_cell: bool,
}

impl<'a> LayoutEnv<'a> {
    /// Create from a [`LayoutInput`].
    #[must_use]
    pub fn from_input(input: &LayoutInput<'a>, dispatch: FormattingDispatch) -> Self {
        Self {
            font_db: input.font_db,
            dispatch,
            depth: input.depth,
            scroll_limits: input.scroll_limits,
            viewport: input.viewport,
            layout_generation: input.layout_generation,
            is_probe: input.is_probe,
            no_probe: NoProbe::Off,
            measures_cell: input.measures_cell(),
        }
    }

    /// What the layout output written in this environment is.
    #[must_use]
    pub fn placement(&self) -> Placement {
        Placement::from_probe(self.is_probe)
    }

    /// Return a copy with `depth` incremented by 1 and the "no probe" mark set, in a table cell
    /// too ([`Self::no_probe`]).
    #[must_use]
    pub fn deeper_without_probes(&self) -> Self {
        Self {
            no_probe: NoProbe::On,
            ..self.deeper()
        }
    }

    /// Return a copy with `depth` incremented by 1 for an atomic inline of a run: with the "no
    /// probe" mark, but not in a table cell ([`NoProbe::Never`]).
    #[must_use]
    pub fn deeper_for_atomics(&self) -> Self {
        match self.no_probe {
            NoProbe::Never => self.deeper(),
            NoProbe::Off | NoProbe::On => self.deeper_without_probes(),
        }
    }

    /// Return a copy with `depth` incremented by 1 for the question of a table cell: no atomic
    /// in it gets the "no probe" mark ([`NoProbe::Never`]).
    #[must_use]
    pub fn deeper_for_cells(&self) -> Self {
        Self {
            no_probe: NoProbe::Never,
            ..self.deeper()
        }
    }

    /// Return a copy with `depth` incremented by 1.
    #[must_use]
    pub fn deeper(&self) -> Self {
        Self {
            depth: self.depth + 1,
            // layout_generation propagated via struct update
            ..*self
        }
    }
}

/// Maximum recursion depth for layout tree walking.
///
/// Prevents stack overflow on deeply nested DOMs. Shared between
/// block, inline, and flex layout modules.
pub const MAX_LAYOUT_DEPTH: u32 = 1000;

/// By how much content may be larger than the room for it and still fit: a float beside others,
/// or content in a column. The specifications have no such rule; it is elidex's choice. The room
/// can come from the size of the same content after additions and subtractions in `f32`, and the
/// rounding must not send content to the next place.
pub const FIT_SLACK: f32 = 1.0 / 64.0;

/// Parameters for [`empty_container_box`].
pub struct EmptyContainerParams {
    /// Content area origin.
    pub content_origin: Point,
    /// Content area width.
    pub content_width: f32,
    /// Definite content height (if known).
    pub resolved_height: Option<f32>,
    /// Resolved padding.
    pub padding: EdgeSizes,
    /// Resolved border.
    pub border: EdgeSizes,
    /// Resolved margin.
    pub margin: EdgeSizes,
    /// Layout generation for paged media (0 = non-paged).
    pub layout_generation: u32,
}

/// Build a layout box for an empty or depth-limited container.
///
/// Used when a container has no children or maximum layout depth is reached.
#[must_use]
pub fn empty_container_box(
    dom: &mut EcsDom,
    entity: Entity,
    params: &EmptyContainerParams,
    placement: Placement,
) -> LayoutBox {
    let lb = LayoutBox {
        content: elidex_plugin::Rect::new(
            params.content_origin.x,
            params.content_origin.y,
            params.content_width,
            params.resolved_height.unwrap_or(0.0),
        ),
        padding: params.padding,
        border: params.border,
        margin: params.margin,
        first_baseline: None,
        layout_generation: params.layout_generation,
    };
    dom.put_output(entity, lb.clone(), placement);
    lb
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use elidex_plugin::{Direction, WritingMode};

    #[test]
    fn percentage_edges_follow_the_owner_axis_even_when_indefinite() {
        for height in [None, Some(0.), Some(600.)] {
            let horizontal = PercentageBasis::horizontal(CssSize {
                width: 800.,
                height,
            });
            assert_eq!(horizontal.inline(), Some(800.));
            for mode in [
                WritingMode::VerticalRl,
                WritingMode::VerticalLr,
                WritingMode::SidewaysRl,
            ] {
                assert_eq!(
                    PercentageBasis::new(
                        Some(800.),
                        height,
                        WritingModeContext::new(mode, Direction::Ltr)
                    )
                    .inline(),
                    height
                );
            }
        }
    }

    #[test]
    fn inline_pb_horizontal() {
        let wm = WritingModeContext::new(WritingMode::HorizontalTb, Direction::Ltr);
        let padding = EdgeSizes::new(10.0, 20.0, 30.0, 40.0);
        let border = EdgeSizes::new(1.0, 2.0, 3.0, 4.0);
        // Horizontal: inline = left + right = (40+20) + (4+2) = 66
        assert_eq!(inline_pb(&wm, &padding, &border), 66.0);
        // Horizontal: block = top + bottom = (10+30) + (1+3) = 44
        assert_eq!(block_pb(&wm, &padding, &border), 44.0);
    }

    #[test]
    fn inline_pb_vertical() {
        let wm = WritingModeContext::new(WritingMode::VerticalRl, Direction::Ltr);
        let padding = EdgeSizes::new(10.0, 20.0, 30.0, 40.0);
        let border = EdgeSizes::new(1.0, 2.0, 3.0, 4.0);
        // Vertical: inline = top + bottom = (10+30) + (1+3) = 44
        assert_eq!(inline_pb(&wm, &padding, &border), 44.0);
        // Vertical: block = left + right = (40+20) + (4+2) = 66
        assert_eq!(block_pb(&wm, &padding, &border), 66.0);
    }

    #[test]
    fn intrinsic_sizes_default() {
        let sizes = IntrinsicSizes::default();
        assert_eq!(sizes.min_content, 0.0);
        assert_eq!(sizes.max_content, 0.0);
    }

    #[test]
    fn intrinsic_sizes_with_values() {
        let sizes = IntrinsicSizes {
            min_content: 50.0,
            max_content: 200.0,
        };
        assert_eq!(sizes.min_content, 50.0);
        assert_eq!(sizes.max_content, 200.0);
        // Verify Clone + Copy
        let copy = sizes;
        assert_eq!(copy.min_content, 50.0);
    }

    #[test]
    fn layout_outcome_from_layout_box() {
        let lb = LayoutBox::default();
        let outcome: LayoutOutcome = lb.clone().into();
        assert!(outcome.break_token.is_none());
        assert_eq!(outcome.layout_box.content.size.width, lb.content.size.width);
    }

    #[test]
    fn layout_outcome_no_break_default() {
        let outcome = LayoutOutcome::from(LayoutBox::default());
        assert!(outcome.break_token.is_none());
    }

    #[test]
    fn break_token_nested() {
        let inner = BreakToken {
            entity: Entity::DANGLING,
            consumed_block_size: 50.0,
            mode_data: Some(BreakTokenData::Block {
                child_index: 2,
                continuation: BlockContinuation::ChildBoundary,
            }),
        };
        let outer = BreakToken {
            entity: Entity::DANGLING,
            consumed_block_size: 100.0,
            mode_data: Some(BreakTokenData::Flex {
                line_index: 0,
                item_index: 3,
                child_break_token: Some(Box::new(inner)),
            }),
        };
        let Some(BreakTokenData::Flex {
            child_break_token: Some(child),
            ..
        }) = outer.mode_data
        else {
            panic!("expected nested flex child")
        };
        assert_eq!(child.consumed_block_size, 50.0);
        assert!(matches!(
            child.mode_data,
            Some(BreakTokenData::Block { child_index: 2, .. })
        ));
    }

    #[test]
    fn break_token_data_variants() {
        let block = BreakTokenData::Block {
            child_index: 5,
            continuation: BlockContinuation::ChildBoundary,
        };
        let flex = BreakTokenData::Flex {
            line_index: 1,
            item_index: 2,
            child_break_token: None,
        };
        let grid = BreakTokenData::Grid {
            row_index: 3,
            child_break_tokens: Vec::new(),
        };
        let table = BreakTokenData::Table {
            row_index: 0,
            thead_entity: None,
            tfoot_entity: None,
        };
        // Ensure all variants are constructible and cloneable.
        let _ = block.clone();
        let _ = flex.clone();
        let _ = grid.clone();
        let _ = table.clone();
    }
}
