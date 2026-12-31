//! Intrinsic sizing computation (CSS Sizing Level 3).
//!
//! Two questions about a box, both on one axis: its content sizes ([`content_sizes`], CSS
//! Sizing 3 §5.1) and its outer contribution ([`intrinsic_contribution`], §5.2), the box rule
//! ([`OwnSizing::contribution`]) over the content sizes. [`compute_intrinsic_sizes`] is the
//! border-box form of the contribution on the box's own inline axis.

mod answer;
pub use answer::ContentSizes;
mod block;
pub(crate) use block::text_sizes;
mod floats;
mod own;

#[cfg(test)]
pub(crate) use block::DIRECT_ATOMIC_CHECKS;

use crate::{composed_children_flat, get_style, IntrinsicSizes, LayoutEnv};
use elidex_ecs::{EcsDom, Entity};

use elidex_plugin::{ComputedStyle, Display, Size, WritingModeContext};

use crate::inline::Wanted;

pub use block::{compute_block_intrinsic, compute_flex_intrinsic};
pub use own::{own_sizing, OwnSizing, Stated};

use floats::{Floats, Room};

#[cfg(test)]
thread_local! {
    /// The entity whose measures are counted, and the calls of a measure entry
    /// ([`compute_intrinsic_sizes`], [`content_sizes`], [`intrinsic_contribution`]) for it
    /// (plan §7.7 cases 24 and 31(a)).
    pub(crate) static MEASURES: std::cell::Cell<(Option<Entity>, usize)> =
        const { std::cell::Cell::new((None, 0)) };
}

/// Counts a call of a measure entry for `entity` ([`MEASURES`]).
#[cfg(test)]
fn count_measure(entity: Entity) {
    MEASURES.with(|cell| {
        let (tracked, count) = cell.get();
        if tracked == Some(entity) {
            cell.set((tracked, count + 1));
        }
    });
}

/// A box whose content sizes are asked on its own inline axis, after the depth check, the box
/// rule and the replaced branch. Only `content_sizes_of` builds one.
pub struct ContentQuestion<'a> {
    entity: Entity,
    style: &'a ComputedStyle,
    children: ChildList<'a>,
    beside_blocks: bool,
    subgrid: Option<&'a crate::SubgridContext>,
    subgridded: Size<bool>,
    reference: Size<Option<f32>>,
    wanted: Wanted,
}

/// What the asker of a contribution or of content sizes gives with the question. It holds for the
/// box asked about; what goes on to the boxes in it is given again.
#[derive(Clone, Copy)]
pub struct SizingInput<'a> {
    /// In horizontal grids, available_block controls wrapping. Only if absent, use available_height_if_indefinite from Set.
    pub available_block: Option<f32>,
    pub available_height_if_indefinite: Option<(f32, crate::SizeOrigin)>,
    pub subgridded: Size<bool>,
    pub subgrid: Option<&'a crate::SubgridContext>,
    /// The percentage reference of the box, as for [`content_sizes`].
    reference: Size<Option<f32>>,
    /// The room in the container of the box.
    room: Room,
    /// Both sizes, unless the asker reads max-content only.
    wanted: Wanted,
}

impl SizingInput<'_> {
    /// A question for both sizes, in a container of which nothing else is known.
    #[must_use]
    pub fn new(reference: Size<Option<f32>>) -> Self {
        Self {
            reference,
            available_block: None,
            available_height_if_indefinite: None,
            subgridded: Size {
                width: false,
                height: false,
            },
            subgrid: None,
            room: Room::default(),
            wanted: Wanted::Both,
        }
    }
}

#[derive(Clone, Copy)]
enum ChildList<'a> {
    Participating(&'a [Entity]),
    Items(&'a [Entity]),
}

impl<'a> ContentQuestion<'a> {
    #[must_use]
    pub fn entity(&self) -> Entity {
        self.entity
    }

    #[must_use]
    pub fn style(&self) -> &'a ComputedStyle {
        self.style
    }

    /// The box's children that can contribute in-flow boxes or inline text
    /// (`participating_children`).
    #[must_use]
    pub fn children(&self, dom: &EcsDom) -> std::borrow::Cow<'a, [Entity]> {
        match self.children {
            ChildList::Participating(list) => std::borrow::Cow::Borrowed(list),
            ChildList::Items(list) => std::borrow::Cow::Owned(
                list.iter()
                    .copied()
                    .filter(|&child| participates(dom, child))
                    .collect(),
            ),
        }
    }

    /// Flex and grid must see element boundaries before box filtering.
    #[must_use]
    pub fn item_children(&self) -> &'a [Entity] {
        match self.children {
            ChildList::Items(list) | ChildList::Participating(list) => list,
        }
    }

    /// The question for both sizes of some of the box's children. `beside_blocks`: the box has a
    /// block-level child, which may be outside `children`.
    #[must_use]
    pub fn for_children<'b>(
        &self,
        children: &'b [Entity],
        beside_blocks: bool,
    ) -> ContentQuestion<'b>
    where
        'a: 'b,
    {
        ContentQuestion {
            children: ChildList::Participating(children),
            beside_blocks,
            subgrid: None,
            subgridded: Size {
                width: false,
                height: false,
            },
            wanted: Wanted::Both,
            ..*self
        }
    }

    /// Physical sizing of the box being measured, including inherited axes.
    pub fn axis(&self, width: bool) -> crate::block::AxisSizing<'a> {
        crate::block::AxisSizing::for_grid(self.style, self.subgridded, width)
    }

    /// The parent tracks sliced to this box, in its own axes (CSS Grid 2 §9).
    #[must_use]
    pub fn subgrid(&self) -> Option<&'a crate::SubgridContext> {
        self.subgrid
    }

    /// The box's percentage reference, the asked axis already `None`.
    #[must_use]
    pub fn reference(&self) -> Size<Option<f32>> {
        self.reference
    }
}

/// Min-content and max-content sizes of `entity` (border box) on its own inline axis: the box
/// rule over the content sizes, without margins.
///
/// Writing-mode-aware: uses the element's `writing-mode` to determine the inline axis, so
/// vertical writing modes compute intrinsic sizes along the vertical direction. No percentage
/// reference is known here: every percentage on the other axis is indefinite.
pub fn compute_intrinsic_sizes(
    dom: &mut EcsDom,
    entity: Entity,
    env: &LayoutEnv<'_>,
) -> IntrinsicSizes {
    if crate::limit::reached(env.depth) {
        return IntrinsicSizes::default();
    }
    #[cfg(test)]
    count_measure(entity);
    let style = get_style(dom, entity);
    let horizontal = style.writing_mode.is_horizontal();
    let indefinite = Size {
        width: None,
        height: None,
    };
    own::own_sizing_of(dom, entity, &style, horizontal, None)
        .border_box(|| {
            content_sizes_of(dom, entity, &style, SizingInput::new(indefinite), env, None)
        })
        .both()
}

/// Min-content and max-content sizes of `entity`'s content box on its own inline axis (CSS
/// Sizing 3 §5.1): preferred size taken as auto, no minimum or maximum, no edges.
/// `reference` is the box's percentage reference (its containing block's physical size,
/// `None` where indefinite); the asked axis is dropped, since a percentage on it is cyclic
/// (§5.2.1).
pub fn content_sizes(
    dom: &mut EcsDom,
    entity: Entity,
    reference: Size<Option<f32>>,
    env: &LayoutEnv<'_>,
) -> IntrinsicSizes {
    sizes_for(dom, entity, SizingInput::new(reference), env).both()
}

/// The max-content size of [`content_sizes`], for an asker that does not read the min-content
/// size: the words of the text in block containers are not measured one by one.
pub fn max_content_size(
    dom: &mut EcsDom,
    entity: Entity,
    reference: Size<Option<f32>>,
    env: &LayoutEnv<'_>,
) -> f32 {
    let input = SizingInput {
        wanted: Wanted::Max,
        ..SizingInput::new(reference)
    };
    sizes_for(dom, entity, input, env).max
}

fn sizes_for(
    dom: &mut EcsDom,
    entity: Entity,
    input: SizingInput<'_>,
    env: &LayoutEnv<'_>,
) -> ContentSizes {
    if crate::limit::reached(env.depth) {
        return ContentSizes::ZERO;
    }
    #[cfg(test)]
    count_measure(entity);
    let style = get_style(dom, entity);
    content_sizes_of(dom, entity, &style, input, env, None)
}

/// Outer contribution of `child` on its container's inline axis: the box rule over the content
/// sizes, with padding, border and the margins on that axis (CSS Sizing 3 §2.2, §5.2.1).
/// `reference` as for [`content_sizes`]: the container's content box, where definite.
pub fn intrinsic_contribution(
    dom: &mut EcsDom,
    child: Entity,
    container_flow: WritingModeContext,
    reference: Size<Option<f32>>,
    env: &LayoutEnv<'_>,
) -> IntrinsicSizes {
    let input = SizingInput::new(reference);
    contribution(dom, child, container_flow, input, env, None).both()
}

/// Both outer sizes and the box rule for the grid minimum (CSS Grid 2 §6.6).
/// The caller supplies the parent's environment. Either the content question
/// or the orthogonal layout enters the child, never both.
pub fn grid_contribution(
    dom: &mut EcsDom,
    child: Entity,
    style: &ComputedStyle,
    flow: WritingModeContext,
    input: SizingInput<'_>,
    env: &LayoutEnv<'_>,
) -> (IntrinsicSizes, OwnSizing, Option<f32>) {
    let (sizes, own, ratio) =
        outer_contribution(dom, child, style, flow, input, env, Context::Grid);
    (sizes.both(), own, ratio)
}

enum Context<'a> {
    // The caller already entered the child. It may share its floats.
    Flow(Option<&'a mut Floats>),
    // Enter once, using the row estimate for an orthogonal probe (§12.1).
    Grid,
}

fn contribution(
    dom: &mut EcsDom,
    child: Entity,
    flow: WritingModeContext,
    input: SizingInput<'_>,
    env: &LayoutEnv<'_>,
    floats: Option<&mut Floats>,
) -> ContentSizes {
    if crate::limit::reached(env.depth) {
        return ContentSizes::ZERO;
    }
    let style = get_style(dom, child);
    outer_contribution(dom, child, &style, flow, input, env, Context::Flow(floats)).0
}

fn outer_contribution(
    dom: &mut EcsDom,
    child: Entity,
    style: &ComputedStyle,
    container_flow: WritingModeContext,
    input: SizingInput<'_>,
    env: &LayoutEnv<'_>,
    caller: Context<'_>,
) -> (ContentSizes, OwnSizing, Option<f32>) {
    let room = input.room;
    let horizontal = container_flow.is_horizontal();
    let (mut own, ratio) =
        own::sizing_and_ratio(dom, child, style, horizontal, room.size, input.subgridded);
    let deeper;
    let (content_env, probe, floats) = match caller {
        Context::Flow(floats) => (env, None, floats),
        Context::Grid => {
            deeper = env.deeper();
            if crate::limit::reached(deeper.depth) {
                return (ContentSizes::ZERO, own, None);
            }
            (&deeper, Some(input), None)
        }
    };
    #[cfg(test)]
    count_measure(child);
    if env.in_cell_question && matches!(own.preferred, Stated::Cyclic(_)) {
        own.preferred = Stated::Auto;
    }
    let sizes = if style.writing_mode.is_horizontal() != horizontal {
        // The child's block size: a length, or else that of a probe layout at its max-content
        // inline size. The rows of a table can make it larger than its length (CSS Tables 3
        // §3.10.1), so a table is probed too; without probes its length can be too little.
        if matches!(own.preferred, own::Stated::Length(_)) && (!own.table || env.no_probe.is_set())
        {
            own.contribution(|| ContentSizes::ZERO)
        } else {
            let [border, content] = orthogonal_extents(dom, child, container_flow, env, probe);
            // The grid probe gives a single used size. For a compressible
            // image the cyclic percentage can give a different minimum
            // (CSS Sizing 3 §5.2.1 rules 2–3). Use the same box rule as
            // for a parallel child, with the probe's content before edges.
            if probe.is_some()
                && !env.no_probe.is_set()
                && own.compressible
                && matches!(
                    (own.preferred, own.max),
                    (Stated::Cyclic(_), _) | (_, Stated::Cyclic(_))
                )
            {
                own.contribution(|| ContentSizes {
                    min: Some(content),
                    max: content,
                })
            } else {
                let extent = border + own.margins;
                ContentSizes {
                    min: Some(extent),
                    max: extent,
                }
            }
        }
    } else if let Some(floats) = floats {
        // Asked also where the child's size is a length: its floats can count outside it.
        let mut inside = floats.inside(style, &own, container_flow);
        let content = content_sizes_of(dom, child, style, input, content_env, Some(&mut inside));
        floats.leave(&inside);
        own.contribution(|| content)
    } else {
        own.contribution(|| {
            let mut input = input;
            if room.limit.is_some() || own.table {
                // The limit below and the box rule of a table read both.
                input.wanted = Wanted::Both;
            }
            let mut content = content_sizes_of(dom, child, style, input, content_env, None);
            // An automatic size is at most what the container leaves (CSS 2 §10.3.5).
            if let Some(limit) = room.limit {
                let available = limit - own.margins - own.edges;
                content.max = content.max.min(available.max(content.both().min_content));
            }
            content
        })
    };
    (sizes, own, ratio)
}

/// The content measure of `entity`, with `style` its style, on its own inline axis: a replaced
/// box answers with its natural size, any other through the environment's dispatch, or beside
/// `floats` if it is a block that shares them with its container.
fn content_sizes_of(
    dom: &mut EcsDom,
    entity: Entity,
    style: &ComputedStyle,
    input: SizingInput<'_>,
    env: &LayoutEnv<'_>,
    floats: Option<&mut Floats>,
) -> ContentSizes {
    let mut reference = input.reference;
    let horizontal = style.writing_mode.is_horizontal();
    if horizontal {
        reference.width = None;
    } else {
        reference.height = None;
    }
    // A replaced box: the solver's answer on the asked axis, with the other axis's stated size
    // and limits resolved against `reference` as layout resolves them (CSS 2 §10.4).
    // For an `<input>`, `<select>` or `<textarea>` with a flex, grid, table or multicol
    // formatter, layout differs from this (`sizing_natural_size`).
    if let Some(natural) = crate::helpers::sizing_natural_size(dom, entity, style, None) {
        let axis = if horizontal {
            crate::block::ContentAxis::Width
        } else {
            crate::block::ContentAxis::Height
        };
        let size = crate::block::used_replaced_size(
            style,
            natural,
            crate::UsedAssignment {
                subgridded: input.subgridded,
                ..Default::default()
            },
            reference,
            &crate::sanitize_padding(style),
            &crate::sanitize_border(style),
            Some(axis),
        );
        let inline = if horizontal { size.width } else { size.height };
        return ContentSizes {
            min: Some(inline),
            max: inline,
        };
    }

    let items = crate::items::is_item_container(style.display);
    let children = if items {
        crate::items::item_children(dom, entity)
    } else {
        participating_children(dom, entity)
    };
    let question = ContentQuestion {
        entity,
        style,
        children: if items {
            ChildList::Items(&children)
        } else {
            ChildList::Participating(&children)
        },
        beside_blocks: false,
        subgrid: input.subgrid,
        subgridded: input.subgridded,
        reference,
        wanted: input.wanted,
    };
    match floats {
        Some(floats) => block::block_sizes(dom, &question, env, floats),
        None => env.dispatch.content_sizes(dom, &question, env),
    }
}

/// Composed children that can contribute in-flow boxes or inline text.
fn participating_children(dom: &EcsDom, entity: Entity) -> Vec<Entity> {
    let mut children = composed_children_flat(dom, entity);
    children.retain(|&child| participates(dom, child));
    children
}

fn participates(dom: &EcsDom, child: Entity) -> bool {
    dom.world().get::<&ComputedStyle>(child).map_or_else(
        |_| dom.world().get::<&elidex_ecs::TextContent>(child).is_ok(),
        |style| {
            style.display != Display::None && !crate::positioned::is_absolutely_positioned(&style)
        },
    )
}

/// The content sizes of a table cell on the inline axis of its table (for an orthogonal cell the
/// block size of its contents), and the cell's own sizing there, which is not in them.
pub fn cell_content_sizes(
    dom: &mut EcsDom,
    entity: Entity,
    parent_flow: WritingModeContext,
    env: &LayoutEnv<'_>,
) -> (IntrinsicSizes, OwnSizing) {
    let style = get_style(dom, entity);
    let horizontal = parent_flow.is_horizontal();
    let own = own::own_sizing_of(dom, entity, &style, horizontal, None);
    if crate::limit::reached(env.depth) {
        return (IntrinsicSizes::default(), own);
    }
    if style.writing_mode.is_horizontal() == horizontal {
        let indefinite = Size {
            width: None,
            height: None,
        };
        let content =
            content_sizes_of(dom, entity, &style, SizingInput::new(indefinite), env, None);
        return (content.both(), own);
    }
    let [_, extent] = orthogonal_extents(dom, entity, parent_flow, env, None);
    let content = IntrinsicSizes {
        min_content: extent,
        max_content: extent,
    };
    (content, own)
}

/// The block extents of the border box and of the contents of a box in the flow orthogonal to
/// `parent_flow`: a probe layout at its max-content inline size. The one place the measure calls
/// layout; zero under the "no probe" mark ([`LayoutEnv::no_probe`]).
fn orthogonal_extents(
    dom: &mut EcsDom,
    entity: Entity,
    parent_flow: WritingModeContext,
    env: &LayoutEnv<'_>,
    grid: Option<SizingInput<'_>>,
) -> [f32; 2] {
    // Under the "no probe" mark the atomic term of a run reached this box: it counts zero,
    // as main's measure counted the whole atomic (plan §7.2; lifted by the block-extent
    // question).
    if env.no_probe.is_set() {
        return [0.0; 2];
    }
    let horizontal = parent_flow.is_horizontal();
    let mut input = if let Some(grid) = grid {
        // CSS Grid 2 §12.1 step 1. Only a definite row span is a percentage
        // basis. A fallback for wrapping (Writing Modes 4 §7.3.1) is not.
        let basis =
            crate::PercentageBasis::new(grid.reference.width, grid.reference.height, parent_flow);
        let width = if horizontal {
            0.
        } else {
            grid.available_block
                .or_else(|| env.viewport.map(|v| v.width))
                .unwrap_or(0.)
        };
        let mut probe = crate::LayoutInput::probe(env, basis, width);
        if horizontal {
            probe.containing.height = grid.available_block;
            probe.available_height_if_indefinite = grid.available_height_if_indefinite;
        }
        probe.assigned.subgridded = grid.subgridded;
        probe.subgrid = grid.subgrid;
        probe
    } else {
        let inline = compute_intrinsic_sizes(dom, entity, env).max_content;
        let basis = crate::PercentageBasis::new(
            (!horizontal).then_some(inline),
            horizontal.then_some(inline),
            parent_flow,
        );
        let mut probe = crate::LayoutInput::probe(env, basis, inline);
        if horizontal {
            probe.containing = elidex_plugin::CssSize::definite(0., inline);
        }
        probe
    };
    input.item_context = crate::ItemContext::Independent;
    input.probe = crate::Probe::ForMeasure;
    let outcome = env.dispatch.layout(dom, entity, &input);
    let extent = |size: Size| if horizontal { size.width } else { size.height };
    let boxed = outcome.layout_box;
    let content = outcome
        .natural_block_size
        .unwrap_or(extent(boxed.content.size));
    [extent(boxed.border_box().size), content]
}

/// Compute shrink-to-fit width for inline-level containers.
///
/// CSS 2.1 §10.3.5: shrink-to-fit width = min(max-content, max(min-content, `available_width`)).
#[must_use]
pub fn shrink_to_fit_width(intrinsic: &IntrinsicSizes, available_width: f32) -> f32 {
    intrinsic
        .max_content
        .min(intrinsic.min_content.max(available_width))
}
