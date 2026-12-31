//! Tree-level layout entry point.
//!
//! Walks the DOM tree and assigns [`LayoutBox`] components to each element.
//! The public API is [`layout_tree`], which takes a styled DOM and produces
//! layout boxes for the entire document.

use crate::formatting::DISPATCH;
use elidex_ecs::{EcsDom, Entity};
use elidex_layout_block::block::stack_block_children;
use elidex_layout_block::formatting::{formatting_context, FormattingContext};
use elidex_layout_block::LayoutInput;
use elidex_layout_block::{helpers::is_replaced_element, positioned};
use elidex_plugin::{
    ComputedStyle, CssSize, Display, LayoutBox, PageSelector, Position, PreparedPages, Size,
    WritingModeContext,
};
use elidex_text::FontDatabase;

mod fixup_walk;

#[cfg(test)]
thread_local! {static PRINCIPAL_SCANS:std::cell::Cell<usize>=const{std::cell::Cell::new(0)};}

/// The principal writing mode and direction (CSS Writing Modes 4 §§8, 8.1): the viewport and
/// the initial containing block share the root element's used values. Those of an `html` root
/// come from its first `body` child whose `display` is not `none`.
/// CSS Containment 1 §2 suppresses propagation across containment.
pub fn principal_flow(dom: &EcsDom) -> WritingModeContext {
    #[cfg(test)]
    PRINCIPAL_SCANS.set(PRINCIPAL_SCANS.get() + 1);
    let Some(root) = dom
        .document_root()
        .and_then(|doc| dom.first_element_child(doc))
    else {
        return WritingModeContext::default();
    };
    let style = elidex_layout_block::get_style(dom, root);
    if !style.contain_stacking && dom.is_html_namespace(root) && dom.has_tag(root, "html") {
        let body = std::iter::successors(dom.first_element_child(root), |&node| {
            dom.next_element_sibling(node)
        })
        .filter(|&node| dom.is_html_namespace(node) && dom.has_tag(node, "body"))
        .map(|node| elidex_layout_block::get_style(dom, node))
        .find(|body| body.display != Display::None);
        if let Some(body) = body.filter(|body| !body.contain_stacking) {
            return WritingModeContext::new(body.writing_mode, body.direction);
        }
    }
    WritingModeContext::new(style.writing_mode, style.direction)
}

/// Dispatch child layout based on the element's display type.
///
/// This is the layout half of the [`FormattingDispatch`](elidex_layout_block::FormattingDispatch)
/// provided to all layout algorithms, routing flex/grid containers to their respective
/// crates and everything else to block layout.
///
/// **Provenance (terminal-Z C-3a §2): this fn does NOT touch the phase.** An earlier
/// revision invalidated at this bracket to cover the `LayoutBox`-**component** half of
/// the seam's guard. That was the wrong site in *both* directions — **bypassable**,
/// because the algorithms below it (`layout_block_only`, `stack_block_children`,
/// `empty_container_box`, `layout_positioned_children`, the shifters, …) are `pub` and
/// are called directly cross-crate between the layout crates; and **over-eager**,
/// because it demoted on the `Display::Contents` arm, which writes neither geometry
/// source. Both are one root: the guard was not where the write is (Codex PR#488 R3+R4,
/// raising the two directions independently).
///
/// The guard now lives at [`EcsDom::put_output`](elidex_ecs::EcsDom::put_output),
/// [`output_mut`](elidex_ecs::EcsDom::output_mut) and
/// [`take_output`](elidex_ecs::EcsDom::take_output) — the write chokepoint every
/// producer goes through, enforced by the D4 trip-wire's wire #5. So the phase rule is
/// once again ONE sentence at ONE granularity: *any write to either geometry source
/// invalidates; only `layout_tree` publishes, at completion.*
///
/// A continuation in `input.break_token` belongs to the same immutable input.
/// Start a new run with empty progress after changing the DOM or computed style.
pub fn dispatch_layout_child(
    dom: &mut EcsDom,
    entity: Entity,
    input: &LayoutInput<'_>,
) -> elidex_layout_block::LayoutOutcome {
    let style = elidex_layout_block::get_style(dom, entity);

    let mut input = input.resolve_item(&style);
    if input.depth == 0 && input.scroll_limits.x.is_none() {
        if let Some(size) = input.viewport {
            input.scroll_limits = input.scroll_limits.for_scrollport(
                &style,
                elidex_plugin::Rect::from_origin_size(elidex_plugin::Point::ZERO, size),
                true,
            );
        }
    }
    if matches!(
        input.assigned.fit,
        elidex_layout_block::FitTarget::FitContent
    ) {
        // Measured once, before the scrollport pass lays the box out a first time.
        if let Some(fitted) = shrink_to_fit_input(dom, entity, &input, &style) {
            input = fitted;
        }
    }
    if !input.scroll_limits.measuring
        && (style.overflow_x.allows_programmatic_scroll()
            || style.overflow_y.allows_programmatic_scroll())
    {
        // Establish the scroll origin from this pass, before descendants are placed.
        let mut probe = input;
        probe.scroll_limits.measuring = true;
        probe.probe = input.probe.start();
        probe.layout_generation = 0;
        let _at = elidex_plugin::tally::at(("first pass of a scroll container", 0), true);
        let frame = dispatch_inner(dom, entity, &probe, &style)
            .layout_box
            .padding_box();
        input.scroll_limits = input.scroll_limits.for_scrollport(&style, frame, false);
    }
    let mut outcome = dispatch_inner(dom, entity, &input, &style);
    // Paged layout dispatches the document directly, including token replay.
    if !input.probe.is_probe()
        && input.depth == 0
        && input.viewport.is_some()
        && dom.is_document_root(entity)
    {
        finish_initial_positions(dom, entity, &input, &outcome.static_positions);
        outcome.static_positions = std::collections::HashMap::new();
    }
    outcome
}

fn shrink_to_fit_input<'a>(
    dom: &mut EcsDom,
    entity: Entity,
    input: &LayoutInput<'a>,
    style: &ComputedStyle,
) -> Option<LayoutInput<'a>> {
    // CSS 2.1 §10.3.5: Inline-level containers (inline-flex, inline-grid,
    // inline-table) shrink to fit on their own inline axis. An atomic element with
    // `display: inline` (`is_atomic_inline_element`) is laid out as `inline-block`
    // (HTML §15.5.3: button layout behaves as `inline-block` for an inline outer display).
    let horizontal = style.writing_mode.is_horizontal();
    let (inline_size, assigned_inline, available_inline) = if horizontal {
        (
            &style.width,
            input.assigned.content.width,
            input.containing.width,
        )
    } else {
        (
            &style.height,
            input.assigned.content.height,
            input
                .available_height()
                .unwrap_or(input.basis.inline().unwrap_or(0.0)),
        )
    };
    let inline_level = matches!(
        style.display,
        Display::InlineBlock | Display::InlineFlex | Display::InlineGrid | Display::InlineTable
    ) || (style.display == Display::Inline
        && elidex_layout_block::helpers::is_atomic_inline_element(dom, entity));
    let fits = match input.assigned.fit {
        // HTML §15.5.3: the `auto` inline size of a button is its fit-content size, also where
        // it is block-level.
        elidex_layout_block::FitTarget::None => {
            inline_level
                || elidex_layout_block::helpers::is_button_with_formatter(dom, entity, style)
        }
        elidex_layout_block::FitTarget::FitContent => true,
        _ => false,
    };
    if fits && assigned_inline.is_none() && inline_size.is_auto() {
        let env = elidex_layout_block::LayoutEnv::from_input(input, DISPATCH);
        let inner =
            elidex_layout_block::intrinsic::content_sizes(dom, entity, input.basis.size, &env);
        let mut fitted = *input;
        let extent =
            elidex_layout_block::block::fit_inline_content(style, input, available_inline, &inner);
        fitted.assigned.fit = elidex_layout_block::FitTarget::ShrinkToFit(Size {
            width: horizontal.then_some(extent),
            height: (!horizontal).then_some(extent),
        });
        Some(fitted)
    } else {
        None
    }
}

/// Whether a dispatched box with this `display` wraps its misparented table parts. Only
/// block-level containers that are not table parts do; an inline-block or a cell does not,
/// although CSS Tables 3 §2.2.1 asks it to (a defect kept until BX-4).
fn wraps_misparented_parts(display: Display) -> bool {
    matches!(
        display,
        Display::Block
            | Display::FlowRoot
            | Display::ListItem
            | Display::Flex
            | Display::InlineFlex
            | Display::Grid
            | Display::InlineGrid
    )
}

fn dispatch_inner(
    dom: &mut EcsDom,
    entity: Entity,
    input: &LayoutInput<'_>,
    style: &ComputedStyle,
) -> elidex_layout_block::LayoutOutcome {
    let _measuring = elidex_plugin::tally::measuring(input.probe.is_probe());
    elidex_plugin::tally::laid_out(entity.to_bits().get());
    let adjusted_input = shrink_to_fit_input(dom, entity, input, style);
    let effective_input = adjusted_input.as_ref().unwrap_or(input);

    // CSS 2.1 §17.2.1: wrap orphan table-internal children in anonymous table
    // wrappers. The fixup walk has done it before layout, so this finds nothing to do.
    if wraps_misparented_parts(style.display) {
        elidex_layout_table::wrap_misparented_table_parts(dom, entity);
    }

    #[cfg(test)]
    tests::record_given_flow(entity, input);
    #[cfg(test)]
    if tests::TRACK_CHILD.get() == Some(entity) {
        tests::TRACK_TOTAL.set(tests::TRACK_TOTAL.get() + 1);
        if !input.probe.is_probe() {
            tests::TRACK_DISPATCHES.set(tests::TRACK_DISPATCHES.get() + 1);
            tests::TRACK_WIDTH.set(Some(input.containing.width));
        }
    }
    let mut outcome = match formatting_context(style, is_replaced_element(dom, entity)) {
        // display: contents — element generates no box (CSS Display Level 3 §2.5).
        // Children are promoted to the parent's formatting context via
        // flatten_contents(). Return a zero-size box at the given position.
        FormattingContext::Contents => LayoutBox {
            content: elidex_plugin::Rect::from_origin_size(input.offset, elidex_plugin::Size::ZERO),
            padding: elidex_plugin::EdgeSizes::default(),
            border: elidex_plugin::EdgeSizes::default(),
            margin: elidex_plugin::EdgeSizes::default(),
            first_baseline: None,
            layout_generation: 0,
        }
        .into(),
        FormattingContext::Flex => {
            let formatter = elidex_layout_flex::layout_flex;
            #[cfg(test)]
            tests::record_flex_dispatch(
                entity,
                input,
                effective_input,
                std::any::type_name_of_val(&formatter),
            );
            formatter(dom, entity, effective_input, DISPATCH)
        }
        FormattingContext::Grid => {
            elidex_layout_grid::layout_grid(dom, entity, effective_input, DISPATCH)
        }
        FormattingContext::Table => {
            elidex_layout_table::layout_table(dom, entity, effective_input, DISPATCH)
        }
        FormattingContext::Multicol => {
            elidex_layout_multicol::layout_multicol(dom, entity, effective_input, DISPATCH)
        }
        FormattingContext::Block => {
            elidex_layout_block::block::layout_block_inner(dom, entity, effective_input, DISPATCH)
        }
    };

    // Stamp layout_generation on the entity's LayoutBox for per-fragment
    // paged media rendering. The walk skips entities whose generation
    // doesn't match the current page. Non-paged paths use generation=0.
    if input.layout_generation > 0 {
        outcome.layout_box.layout_generation = input.layout_generation;
        if let Some(mut lb) = dom.output_mut::<LayoutBox>(entity, input.placement()) {
            lb.layout_generation = input.layout_generation;
        }
    }

    if style.position == Position::Relative {
        publish_relative_offset(dom, entity, input, style, &outcome.layout_box);
    }
    outcome
}

/// CSS 2.1 §9.4.3. Publish the offset box while preserving the normal-flow result.
fn publish_relative_offset(
    dom: &mut EcsDom,
    entity: Entity,
    input: &LayoutInput<'_>,
    style: &ComputedStyle,
    lb: &LayoutBox,
) {
    let mut offset_lb = lb.clone();
    positioned::apply_relative_offset(
        &mut offset_lb,
        style,
        input.basis.size.width,
        input.basis.size.height,
    );
    let delta = offset_lb.content.origin - lb.content.origin;
    dom.put_output(entity, offset_lb, input.placement());
    if delta.x.abs() > f32::EPSILON || delta.y.abs() > f32::EPSILON {
        let children: Vec<_> = positioned::positioned_children(dom, entity).collect();
        elidex_layout_block::block::shift_descendants(
            dom,
            &children,
            delta,
            input.probe.is_probe(),
        );
    }
}

/// Result of laying out a single page fragment in paged media.
#[derive(Clone, Debug)]
pub struct PageFragment {
    /// The layout box for this page's content.
    pub layout_box: LayoutBox,
    /// 1-based page number.
    pub page_number: usize,
    /// Page selectors that matched this page (from `@page` rules).
    pub matched_selectors: Vec<PageSelector>,
    /// Whether this page is intentionally blank (from a forced break).
    pub is_blank: bool,
}

/// The Document that both print entries lay out: the document root, if it has a child.
/// An empty Document has no pages.
#[must_use]
pub fn document_to_print(dom: &EcsDom) -> Option<Entity> {
    dom.document_root()
        .filter(|&document| dom.get_first_child(document).is_some())
}

/// Layout content for paged media, producing one [`PageFragment`] per page.
///
/// CSS Paged Media Level 3: fragments content across pages using the
/// fragmentation engine. Each page's content area is determined by the
/// page size minus margins. Page selectors (`:first`, `:left`, `:right`,
/// `:blank`) are matched for each page to apply page-specific rules.
///
/// The design plan specifies a 2-pass approach, but 1-pass suffices:
/// content fragmentation determines the total page count, and
/// `counter(pages)` is resolved at render time in `build_paged_display_lists`
/// where the total is already known. A second layout pass would only be
/// needed if margin box content could affect page breaks, which the spec
/// does not allow (CSS Paged Media L3 §4.2).
#[must_use]
pub fn layout_paged(
    dom: &mut EcsDom,
    page_ctx: &PreparedPages,
    font_db: &FontDatabase,
) -> Vec<PageFragment> {
    let Some(document) = document_to_print(dom) else {
        return Vec::new();
    };

    let flow = principal_flow(dom);
    let (fragments, _) = layout_pages_with_tokens(dom, document, page_ctx, font_db, flow);

    let mut pages = Vec::with_capacity(fragments.len());
    for (i, frag) in fragments.into_iter().enumerate() {
        let page_number = i + 1;
        let is_blank = is_blank_fragment(&frag);
        let matched = page_ctx
            .select(page_number, is_blank)
            .matched_selectors
            .clone();
        pages.push(PageFragment {
            layout_box: frag.layout_box,
            page_number,
            matched_selectors: matched,
            is_blank,
        });
    }

    pages
}

/// Check whether a layout outcome represents a blank page.
///
/// A blank page has zero or near-zero content height, typically produced
/// by a forced page break with no content between breaks.
fn is_blank_fragment(outcome: &elidex_layout_block::LayoutOutcome) -> bool {
    outcome.layout_box.content.size.height < 0.5 && outcome.layout_box.content.size.width < 0.5
}

/// Maximum number of fragments to prevent infinite loops.
pub const MAX_FRAGMENTS: usize = 1000;

/// Lay out an element across multiple fragmentainers.
///
/// Returns a `Vec` of `LayoutOutcome`, one per fragment. Each fragment's
/// `layout_box` represents the portion of the element in that fragmentainer.
pub fn layout_fragmented(
    dom: &mut EcsDom,
    entity: Entity,
    input: &LayoutInput<'_>,
    fragmentainer: elidex_layout_block::FragmentainerContext,
) -> Vec<elidex_layout_block::LayoutOutcome> {
    layout_fragmented_with_tokens(dom, entity, input, fragmentainer).0
}

/// Like [`layout_fragmented`], but also returns the break token chain.
///
/// Each entry in `tokens[i]` is the break token that was used as INPUT to
/// produce fragment `i` (i.e., `tokens[0] = None` for the first page).
/// The chain is needed for Phase 2 of interleaved paged media rendering:
/// each token is replayed to re-layout the corresponding page fragment.
pub fn layout_fragmented_with_tokens(
    dom: &mut EcsDom,
    entity: Entity,
    input: &LayoutInput<'_>,
    fragmentainer: elidex_layout_block::FragmentainerContext,
) -> (
    Vec<elidex_layout_block::LayoutOutcome>,
    Vec<Option<elidex_layout_block::BreakToken>>,
) {
    fragment_chain(|_, token| {
        let frag_input = LayoutInput {
            fragmentainer: Some(&fragmentainer),
            break_token: token,
            ..*input
        };
        Some(dispatch_layout_child(dom, entity, &frag_input))
    })
}

type FragmentChain = (
    Vec<elidex_layout_block::LayoutOutcome>,
    Vec<Option<elidex_layout_block::BreakToken>>,
);

/// Count pages with the same page geometry that will be used for replay.
pub fn layout_pages_with_tokens(
    dom: &mut EcsDom,
    root: Entity,
    page_ctx: &PreparedPages,
    font_db: &FontDatabase,
    flow: WritingModeContext,
) -> FragmentChain {
    // Once per paged pass, if the first page lays out anything: the pages are one layout pass,
    // which starts without the output of the pass before, and fixup. Nothing is placed yet, so
    // the sweep removes all output. It does not run after the pages, which are laid out again
    // to be painted.
    let left_out = (!page_area_is_empty(page_ctx.select(1, false).geometry.area())).then(|| {
        dom.begin_layout_pass();
        dom.sweep_output();
        fixup_walk::fixup_before_layout(dom, root, fixup_walk::Entry::Paged)
    });
    // No mark without a walk: table layout then runs fixup itself.
    let _after_walk = left_out.map(elidex_layout_table::LayoutAfterWalk::begin);
    let chain = fragment_chain(|number, token| {
        layout_page_entry(
            dom,
            root,
            page_ctx.select(number, false).geometry.area(),
            font_db,
            token,
            0,
            flow,
        )
    });
    // Once for all pages: laying a page out again to paint it does not change the tree.
    positioned::prepare_parents_in_columns(dom);
    chain
}

/// Lay out a single page. Both counting and painting select the area before
/// dispatch so a continuation never inherits the previous page's dimensions.
pub fn layout_page_entry(
    dom: &mut EcsDom,
    root: Entity,
    area: elidex_plugin::Rect,
    font_db: &FontDatabase,
    token: Option<&elidex_layout_block::BreakToken>,
    generation: u32,
    flow: WritingModeContext,
) -> Option<elidex_layout_block::LayoutOutcome> {
    let content_width = area.size.width;
    let content_height = area.size.height;

    if page_area_is_empty(area) {
        return None;
    }

    let frag_ctx = elidex_layout_block::FragmentainerContext {
        available_block_size: content_height,
        fragmentation_type: elidex_layout_block::FragmentationType::Page,
    };

    let input = LayoutInput {
        available_height_if_indefinite: None,
        basis: elidex_layout_block::PercentageBasis::from_size(
            CssSize::definite(content_width, content_height),
            flow,
        ),
        item_context: elidex_layout_block::ItemContext::NormalFlow,
        assigned: elidex_layout_block::UsedAssignment::default(),
        containing: CssSize::definite(content_width, content_height),
        offset: area.origin,
        font_db,
        depth: 0,
        float_ctx: None,
        scroll_limits: elidex_layout_block::ScrollLimits::root(
            flow,
            &elidex_layout_block::get_style(dom, root),
            area,
        ),
        viewport: Some(area.size),
        fragmentainer: Some(&frag_ctx),
        break_token: token,
        subgrid: None,
        layout_generation: generation,
        probe: elidex_layout_block::Probe::No,
    };

    Some(dispatch_layout_child(dom, root, &input))
}

/// Whether a page with this area lays out nothing.
fn page_area_is_empty(area: elidex_plugin::Rect) -> bool {
    area.size.height <= 0.0 || area.size.width <= 0.0
}

fn fragment_chain(
    mut dispatch: impl FnMut(
        usize,
        Option<&elidex_layout_block::BreakToken>,
    ) -> Option<elidex_layout_block::LayoutOutcome>,
) -> FragmentChain {
    // Provenance (terminal-Z C-3a §2): NO explicit mark here, and none needed. Whatever
    // this pass writes invalidates itself — `LayoutBox` through
    // `EcsDom::put_output`/`output_mut`, store contents through a `FragmentTree`
    // mutator — and nothing on this path publishes. A paged attempt that writes NOTHING
    // (the early returns in `layout_paged`) correctly leaves a published screen pass
    // standing; an earlier revision marked this entry unconditionally and got that wrong,
    // which is what led a reviewer to ask for the mark to be pushed even earlier (see
    // `a_zero_write_paged_early_return_leaves_the_phase_alone`).
    let mut fragments = Vec::new();
    let mut tokens = Vec::new();
    let mut current_token: Option<elidex_layout_block::BreakToken> = None;

    for number in 1..=MAX_FRAGMENTS {
        let Some(mut outcome) = dispatch(number, current_token.as_ref()) else {
            break;
        };
        tokens.push(current_token.take());
        current_token = outcome.break_token.take();
        let has_more = current_token.is_some();
        fragments.push(outcome);

        if !has_more {
            break;
        }
    }
    (fragments, tokens)
}

/// The far edges of the page's content: the greatest right and bottom edge of the border boxes
/// in the flat tree of the document root (CSSOM View §2 "scrolling area" counts the boxes of
/// the viewport's descendants). A `display: none` element has no box and no descendant with
/// one, so the walk stops there, as paint does.
fn content_extent(dom: &EcsDom) -> Size {
    let mut extent = Size::new(0.0, 0.0);
    let mut pending: Vec<Entity> = dom.document_root().into_iter().collect();
    while let Some(entity) = pending.pop() {
        if let Ok(style) = dom.world().get::<&ComputedStyle>(entity) {
            if style.display == Display::None {
                continue;
            }
            if let Some(layout_box) = dom.output::<LayoutBox>(entity) {
                let border_box = layout_box.border_box();
                extent.width = extent.width.max(border_box.right());
                extent.height = extent.height.max(border_box.bottom());
            }
        }
        pending.extend(dom.composed_children(entity));
    }
    extent
}

struct ScreenContentExtent(Size);

/// Far edges measured by the last screen layout, before viewport clamping.
/// The shell and scrolling canvas layers use the same document bounds.
#[must_use]
pub fn screen_content_extent(dom: &EcsDom) -> Size {
    dom.document_root()
        .and_then(|doc| {
            dom.world()
                .get::<&ScreenContentExtent>(doc)
                .ok()
                .map(|extent| extent.0)
        })
        .unwrap_or(Size::ZERO)
}

/// Initial containing block for the most recent screen layout. The document
/// has no element box, and the root element may be smaller than the viewport.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScreenViewport(pub Size);

/// How many inline boxes hold a block-level box in flow with only inline boxes in between
/// (CSS 2 §9.2.1.1), and how many such blocks there are, both also by whether an inline is
/// positioned. An item of a flex or grid container
/// is no inline box, and what is not displayed does not count. For measurement.
fn blocks_in_inlines(dom: &EcsDom) -> String {
    let display = |node: Entity| {
        dom.world()
            .get::<&ComputedStyle>(node)
            .map_or(Display::Contents, |style| style.display)
    };
    let mut blocks = [0, 0];
    let mut inlines = [(); 2].map(|()| std::collections::HashSet::new());
    for (entity, style) in &mut dom.world().query::<(Entity, &ComputedStyle)>() {
        let block = matches!(
            style.display,
            Display::Block
                | Display::FlowRoot
                | Display::Flex
                | Display::Grid
                | Display::Table
                | Display::ListItem
        ) && style.float == elidex_plugin::Float::None
            && !matches!(style.position, Position::Absolute | Position::Fixed);
        if !block {
            continue;
        }
        let mut chain = Vec::new();
        let mut outside = Display::Block;
        let mut above = dom.get_parent(entity);
        while let Some(node) = above {
            outside = display(node);
            match outside {
                Display::Inline => chain.push(node),
                Display::Contents => {}
                _ => break,
            }
            above = dom.get_parent(node);
        }
        if matches!(
            outside,
            Display::Flex | Display::InlineFlex | Display::Grid | Display::InlineGrid
        ) {
            chain.pop();
        }
        while let Some(node) = above.filter(|_| !chain.is_empty()) {
            if display(node) == Display::None {
                chain.clear();
            }
            above = dom.get_parent(node);
        }
        if chain.is_empty() {
            continue;
        }
        let positioned = |node: &Entity| {
            dom.world()
                .get::<&ComputedStyle>(*node)
                .is_ok_and(|style| style.position != Position::Static)
        };
        blocks[usize::from(chain.iter().any(positioned))] += 1;
        for node in chain {
            inlines[usize::from(positioned(&node))].insert(node);
        }
    }
    let [static_inlines, positioned_inlines] = inlines.map(|set| set.len());
    let [static_blocks, positioned_blocks] = blocks;
    format!(
        "blocks in inlines: {static_inlines} static and {positioned_inlines} positioned inlines, \
         {static_blocks} blocks in static inlines only and {positioned_blocks} in a positioned one"
    )
}

/// The code units that are not white space.
fn visible_units(text: &elidex_plugin::DomString) -> usize {
    text.units()
        .filter(|&unit| !matches!(unit, 0x20 | 0x09 | 0x0A | 0x0C | 0x0D))
        .count()
}

/// The inline content that a child gives to the block that holds it: whether it has some, and
/// its text. `None` for a block-level box. What is out of flow or not displayed has none.
fn inline_content(dom: &EcsDom, node: Entity) -> Option<(bool, usize)> {
    let Ok(style) = dom.world().get::<&ComputedStyle>(node) else {
        let text = dom.world().get::<&elidex_ecs::TextContent>(node);
        let units = text.map_or(0, |text| visible_units(&text.0));
        return Some((units > 0, units));
    };
    if style.display == Display::None
        || style.float != elidex_plugin::Float::None
        || matches!(style.position, Position::Absolute | Position::Fixed)
    {
        return Some((false, 0));
    }
    match style.display {
        Display::Inline if !is_replaced_element(dom, node) => {
            // A `::before` holds its text itself.
            let own = dom.world().get::<&elidex_ecs::TextContent>(node);
            let units = own.map_or(0, |text| visible_units(&text.0));
            let mut all = (units > 0, units);
            for child in elidex_layout_block::helpers::composed_children_flat(dom, node) {
                let (some, units) = inline_content(dom, child).unwrap_or_default();
                all = (all.0 || some, all.1 + units);
            }
            Some(all)
        }
        Display::Inline
        | Display::InlineBlock
        | Display::InlineFlex
        | Display::InlineGrid
        | Display::InlineTable => Some((true, 0)),
        _ => None,
    }
}

/// Whether the node itself is `display: none`.
fn is_hidden(dom: &EcsDom, node: Entity) -> bool {
    dom.world()
        .get::<&ComputedStyle>(node)
        .is_ok_and(|style| style.display == Display::None)
}

/// Whether something above the node is `display: none`.
fn in_hidden(dom: &EcsDom, node: Entity) -> bool {
    std::iter::successors(dom.get_parent(node), |&node| dom.get_parent(node))
        .any(|node| is_hidden(dom, node))
}

/// How many `::before` and `::after` have text, by the box that they make, with the
/// characters. Out of flow comes first, then a float, then the computed `display`. For
/// measurement.
fn generated_text_by_box(dom: &EcsDom) -> String {
    let names = [
        "inline",
        "inline-block",
        "block",
        "float",
        "absolute or fixed",
    ];
    let mut counts = [(0_usize, 0_usize); 5];
    for (entity, _, style, text) in &mut dom.world().query::<(
        Entity,
        &elidex_ecs::PseudoElementMarker,
        &ComputedStyle,
        &elidex_ecs::TextContent,
    )>() {
        let units = visible_units(&text.0);
        if units == 0 || style.display == Display::None || in_hidden(dom, entity) {
            continue;
        }
        let at = if matches!(style.position, Position::Absolute | Position::Fixed) {
            4
        } else if style.float != elidex_plugin::Float::None {
            3
        } else {
            match style.display {
                Display::Inline | Display::Contents => 0,
                Display::InlineBlock
                | Display::InlineFlex
                | Display::InlineGrid
                | Display::InlineTable => 1,
                _ => 2,
            }
        };
        counts[at].0 += 1;
        counts[at].1 += units;
    }
    let parts = names.iter().zip(counts);
    let parts = parts.map(|(name, (boxes, units))| format!("{name} {boxes} ({units})"));
    format!(
        "generated text by box, boxes (characters): {}",
        parts.collect::<Vec<_>>().join(", ")
    )
}

/// How many `::before` and `::after` with text are in an element without a child of its own
/// that is displayed, by their position, with the characters. An element whose children are
/// only white space is counted apart. For measurement.
fn generated_text_in_empty(dom: &EcsDom) -> String {
    let names = ["relative", "absolute", "fixed", "sticky"];
    let mut counts = [[(0_usize, 0_usize); 4]; 2];
    for (entity, _, style, text) in &mut dom.world().query::<(
        Entity,
        &elidex_ecs::PseudoElementMarker,
        &ComputedStyle,
        &elidex_ecs::TextContent,
    )>() {
        let at = match style.position {
            Position::Relative => 0,
            Position::Absolute => 1,
            Position::Fixed => 2,
            Position::Sticky => 3,
            Position::Static => continue,
        };
        let units = visible_units(&text.0);
        let Some(parent) = dom.get_parent(entity) else {
            continue;
        };
        if units == 0 || style.display == Display::None || in_hidden(dom, entity) {
            continue;
        }
        let (mut empty, mut spaces) = (true, false);
        for child in dom.composed_children(parent) {
            let world = dom.world();
            if world.get::<&elidex_ecs::PseudoElementMarker>(child).is_ok() || is_hidden(dom, child)
            {
                continue;
            }
            if world.get::<&ComputedStyle>(child).is_ok() {
                empty = false;
            } else if let Ok(text) = world.get::<&elidex_ecs::TextContent>(child) {
                empty &= visible_units(&text.0) == 0;
                spaces = true;
            }
        }
        if empty {
            let count = &mut counts[usize::from(spaces)][at];
            count.0 += 1;
            count.1 += units;
        }
    }
    let say = |counts: &[(usize, usize); 4]| {
        let parts = names.iter().zip(counts);
        let parts = parts.map(|(name, (boxes, units))| format!("{name} {boxes} ({units})"));
        parts.collect::<Vec<_>>().join(", ")
    };
    format!(
        "generated text in empty elements, boxes (characters): {}; with white space only: {}",
        say(&counts[0]),
        say(&counts[1])
    )
}

/// How many blocks have inline content, then a relatively or stickily positioned block, then
/// inline content again, all as children, and the text after the first such positioned block.
/// For measurement.
fn inline_after_positioned(dom: &EcsDom) -> String {
    let (mut blocks, mut characters) = (0, 0);
    for (entity, style) in &mut dom.world().query::<(Entity, &ComputedStyle)>() {
        if !matches!(
            style.display,
            Display::Block
                | Display::FlowRoot
                | Display::InlineBlock
                | Display::ListItem
                | Display::TableCell
                | Display::TableCaption
        ) {
            continue;
        }
        let (mut before, mut positioned, mut after, mut units) = (false, false, false, 0);
        for child in elidex_layout_block::helpers::composed_children_flat(dom, entity) {
            match inline_content(dom, child) {
                Some((some, count)) if positioned => {
                    after |= some;
                    units += count;
                }
                Some((some, _)) => before |= some,
                None => {
                    positioned |= before
                        && dom.world().get::<&ComputedStyle>(child).is_ok_and(|style| {
                            matches!(style.position, Position::Relative | Position::Sticky)
                        });
                }
            }
        }
        if after && !in_hidden(dom, entity) {
            blocks += 1;
            characters += units;
        }
    }
    format!("inline after a positioned block: {blocks} blocks, {characters} characters after it")
}

/// How many multi-column boxes have text of their own, how many such text nodes there are,
/// and how many characters that are not white space they have. For measurement.
fn text_in_columns(dom: &EcsDom) -> String {
    let (mut texts, mut characters) = (0, 0);
    let mut boxes = std::collections::HashSet::new();
    for (entity, text) in &mut dom.world().query::<(Entity, &elidex_ecs::TextContent)>() {
        // A `::before` holds its text itself, but is a box of its own.
        if dom.world().get::<&ComputedStyle>(entity).is_ok() {
            continue;
        }
        let Some(parent) = dom.get_parent(entity) else {
            continue;
        };
        let columns = dom
            .world()
            .get::<&ComputedStyle>(parent)
            .is_ok_and(|style| elidex_plugin::is_multicol(&style));
        let count = visible_units(&text.0);
        if columns && count > 0 {
            boxes.insert(parent);
            texts += 1;
            characters += count;
        }
    }
    format!(
        "text in columns: {} boxes, {texts} texts, {characters} characters",
        boxes.len()
    )
}

/// How many boxes have another writing direction than their parent, and how many tables are
/// in tables, with and without such a turn between them. For measurement.
fn turned_tables(dom: &EcsDom) -> String {
    let is_table =
        |style: &ComputedStyle| matches!(style.display, Display::Table | Display::InlineTable);
    let (mut turns, mut turns_in_tables, mut nested, mut nested_over_turn) = (0, 0, 0, 0);
    for (entity, style) in &mut dom.world().query::<(Entity, &ComputedStyle)>() {
        let mut horizontal = style.writing_mode.is_horizontal();
        let mut turned = false;
        let mut first = true;
        let mut own_turn = false;
        let mut node = entity;
        while let Some(parent) = dom.get_parent(node) {
            node = parent;
            let Ok(above) = dom.world().get::<&ComputedStyle>(parent) else {
                break;
            };
            if above.writing_mode.is_horizontal() != horizontal {
                horizontal = !horizontal;
                turned = true;
                own_turn |= first;
            }
            if first && !own_turn && !is_table(style) {
                break;
            }
            first = false;
            if is_table(&above) {
                turns_in_tables += u32::from(own_turn);
                nested += u32::from(is_table(style));
                nested_over_turn += u32::from(is_table(style) && turned);
                break;
            }
        }
        turns += u32::from(own_turn);
    }
    format!(
        "turned: {turns} boxes, {turns_in_tables} in a table; tables in a table: {nested}, \
         {nested_over_turn} over a turn"
    )
}

/// A box of automatic width that makes a block formatting context, and overlaps floats
/// before it.
struct BesideFloats {
    entity: Entity,
    /// Between the floats, along the whole height of the box, without its own edges.
    room: f32,
}

/// The room from `start` to `end` that `floats`, each with whether it is at the left, leave
/// along the height of `place`. `None` if none of them overlaps it.
fn room_between(
    floats: &[(bool, elidex_plugin::Rect)],
    place: elidex_plugin::Rect,
    [mut start, mut end]: [f32; 2],
) -> Option<f32> {
    let mut beside = false;
    for (left, float) in floats {
        let meets = float.size.width > 0.0
            && float.origin.y < place.bottom().max(place.origin.y + 1.0)
            && float.bottom() > place.origin.y
            && float.origin.x < place.right()
            && float.right() > place.origin.x;
        if !meets {
            continue;
        }
        beside = true;
        if *left {
            start = start.max(float.right());
        } else {
            end = end.min(float.origin.x);
        }
    }
    beside.then_some(end - start)
}

/// The boxes in normal flow that make a block formatting context and overlap a float before
/// them: those of automatic width, and the number of the others. Tables, buttons, replaced
/// boxes and boxes with a width do not get narrower beside a float. Horizontal boxes only.
fn boxes_over_floats(dom: &EcsDom) -> (Vec<BesideFloats>, usize) {
    use elidex_plugin::{Dimension, Float, Overflow, Rect};
    let (mut narrower, mut others) = (Vec::new(), 0);
    let Some(document) = dom.document_root() else {
        return (narrower, others);
    };
    let mut floats: std::collections::HashMap<Entity, Vec<(bool, Rect)>> =
        std::collections::HashMap::new();
    // In tree order: the node, the box whose context it is in, its containing block, and
    // whether it is an item of a flex or grid container.
    let mut open = vec![(document, document, None::<Rect>, false)];
    while let Some((node, context, containing, item)) = open.pop() {
        let mut inside = (context, containing, false);
        if let Ok(style) = dom.world().get::<&ComputedStyle>(node) {
            if style.display == Display::None {
                continue;
            }
            let own = dom.world().get::<&LayoutBox>(node).ok();
            let out_of_flow = matches!(style.position, Position::Absolute | Position::Fixed);
            let float = style.float != Float::None && !out_of_flow && !item;
            let replaced = is_replaced_element(dom, node);
            let contents = matches!(style.display, Display::Contents);
            let block = matches!(
                style.display,
                Display::Block
                    | Display::ListItem
                    | Display::FlowRoot
                    | Display::Flex
                    | Display::Grid
                    | Display::Table
            );
            let new_context = !contents
                && (float
                    || out_of_flow
                    || item
                    || !matches!(
                        style.display,
                        Display::Block | Display::ListItem | Display::Inline
                    )
                    || (block
                        && (style.overflow_x != Overflow::Visible
                            || style.overflow_y != Overflow::Visible
                            || replaced
                            || elidex_plugin::is_multicol(&style)
                            || !style.writing_mode.is_horizontal())));
            if let (Some(own), Some(containing)) = (&own, containing) {
                if float {
                    let place = own.margin_box();
                    let left = place.origin.x + place.size.width / 2.0
                        < containing.origin.x + containing.size.width / 2.0;
                    floats.entry(context).or_default().push((left, place));
                } else if new_context && block && !out_of_flow && !item {
                    let place = own.border_box();
                    let start = containing.origin.x + own.margin.left;
                    let end = containing.right() - own.margin.right;
                    let before = floats.get(&context).map_or(&[][..], Vec::as_slice);
                    let room = room_between(before, place, [start, end]);
                    let button = dom
                        .get_tag_name(node)
                        .is_some_and(|tag| tag.eq_ignore_ascii_case("button"));
                    let fills = style.width == Dimension::Auto
                        && style.display != Display::Table
                        && !replaced
                        && !button;
                    let edges =
                        own.padding.left + own.padding.right + own.border.left + own.border.right;
                    match room {
                        Some(room) if fills => narrower.push(BesideFloats {
                            entity: node,
                            room: room - edges,
                        }),
                        Some(_) => others += 1,
                        None => {}
                    }
                }
            }
            if !contents {
                if new_context {
                    inside.0 = node;
                }
                if let (Some(own), false) = (&own, style.display == Display::Inline) {
                    inside.1 = Some(own.content);
                }
            }
            inside.2 = matches!(
                style.display,
                Display::Flex | Display::InlineFlex | Display::Grid | Display::InlineGrid
            ) || (contents && item);
        }
        let children = elidex_layout_block::helpers::composed_children_flat(dom, node);
        open.extend(
            children
                .into_iter()
                .rev()
                .map(|child| (child, inside.0, inside.1, inside.2)),
        );
    }
    (narrower, others)
}

/// How many boxes would have less room beside the floats before them than their contents need
/// at the least. Vertical boxes in the contents count as nothing: the question lays out no
/// box. For measurement.
fn little_room_beside_floats(dom: &mut EcsDom, input: &LayoutInput<'_>) -> Vec<String> {
    let begun = std::time::Instant::now();
    let (boxes, others) = boxes_over_floats(dom);
    let env = elidex_layout_block::LayoutEnv::from_input(input, DISPATCH).deeper_without_probes();
    let (mut none, mut little, mut lines) = (0, 0, Vec::new());
    for found in &boxes {
        if found.room <= 0.0 {
            none += 1;
            continue;
        }
        let unknown = Size {
            width: None,
            height: None,
        };
        let need = elidex_plugin::tally::apart(|| {
            elidex_layout_block::intrinsic::content_sizes(dom, found.entity, unknown, &env)
                .min_content
        });
        if need <= found.room + 0.5 {
            continue;
        }
        little += 1;
        if lines.len() < 8 {
            let style = elidex_layout_block::get_style(dom, found.entity);
            let tag = dom.get_tag_name(found.entity).unwrap_or_default();
            let tag = if tag.contains('-') { "custom" } else { &tag };
            lines.push(format!(
                "little room: {tag} {:?}, overflow {:?}, {:.0} of {need:.0} px",
                style.display, style.overflow_x, found.room
            ));
        }
    }
    let mut said = vec![format!(
        "beside floats: {} boxes get narrower, {little} of them to less than their contents need, \
         {none} have no room at all; {others} others; {:.3} seconds",
        boxes.len(),
        begun.elapsed().as_secs_f32()
    )];
    said.append(&mut lines);
    said
}

/// Layout the entire DOM tree.
///
/// Each element that participates in layout receives a [`LayoutBox`] ECS
/// component. Elements with `display: none` are skipped entirely.
///
/// # Prerequisites
///
/// `elidex_style::resolve_styles()` must have been called first so that
/// every element has a [`ComputedStyle`] component.
pub fn layout_tree(dom: &mut EcsDom, viewport: Size, font_db: &FontDatabase) {
    LayoutEntry::capture().layout(dom, viewport, font_db);
}

/// A single stack-space sample for all reuse decisions and publication in one update.
#[derive(Clone, Copy)]
pub struct LayoutEntry(usize);

impl LayoutEntry {
    /// Take the sample before deciding whether this update needs a pass.
    #[must_use]
    pub fn capture() -> Self {
        Self(elidex_layout_block::limit::available())
    }

    /// Lay out and mark any partial result with this update's original sample.
    pub fn layout(self, dom: &mut EcsDom, viewport: Size, font_db: &FontDatabase) {
        // The standalone fragment tree (§15.4.1) is layout output, rebuilt from
        // scratch each pass — clear it before the full-from-root relayout (the
        // rebuild is the reconcile; no incremental / staleness model). Z-1a's only
        // populator is multicol box fragments, and this screen pass is the only path
        // the Z-1b render fragment-walk consumer reads. A screen render may use the
        // tree of an earlier pass, but only where nothing that this pass reads has changed since.
        // `layout_pages_with_tokens` clears it for the pages. The output on nodes becomes old
        // with it, and what this pass does not place is removed at its end.
        // Provenance (terminal-Z C-3a §2): a stale `CompletedScreen` from a prior pass must
        // not be readable while this pass's store is empty/partial (the re-entrant-screen
        // soundness hole). `screen_layout_pass_with_limit` owns the whole window — it clears (which
        // invalidates by construction: an emptied store is definitionally not a completed
        // pass), runs the closure, and publishes at completion. There is deliberately no
        // entry mark here or on the paged entry: the phase is driven by the WRITERS, under
        // one rule — any write to either geometry source invalidates (`clear()` + the
        // `FragmentTree` mutators for the store, `EcsDom::put_output`/`output_mut`/
        // `take_output` for the output on nodes). Probes run inside this window, so they read
        // `Invalid`. The bracket is also the ONLY path that can publish, since
        // `FragmentTree::publish_completed_screen` is `pub(crate)` to `elidex-ecs`
        // (Codex PR#488 R6).
        let Some(document) = dom.document_root() else {
            dom.screen_layout_pass(|_| ());
            return;
        };
        let stops = elidex_layout_block::limit::Stops::now();
        dom.screen_layout_pass_with_limit(|dom| {
            let _ = dom
                .world_mut()
                .insert_one(document, ScreenViewport(viewport));
            // CSS Tables 3 §2.2.1: fixup is part of box generation, so it ends before any
            // size is measured.
            let left_out =
                fixup_walk::fixup_before_layout(dom, document, fixup_walk::Entry::Screen);
            let _after_walk = elidex_layout_table::LayoutAfterWalk::begin(left_out);
            let flow = principal_flow(dom);
            layout_document(dom, document, viewport, font_db, flow);
            positioned::prepare_parents_in_columns(dom);
            ((), stops.short_of_space().then_some(self.0))
        });
        elidex_plugin::tally::layout_pass(|bits| {
            let Some(entity) = elidex_ecs::Entity::from_bits(bits) else {
                return String::new();
            };
            let tag = dom.get_tag_name(entity).unwrap_or_default();
            let tag = if tag.contains('-') { "custom" } else { &tag };
            let mut depth = 0;
            let mut node = entity;
            while let Some(parent) = dom.get_parent(node) {
                depth += 1;
                node = parent;
            }
            let display = elidex_layout_block::get_style(dom, entity).display;
            format!("{tag} {display:?} at depth {depth}")
        });
        elidex_plugin::tally::stage(&turned_tables(dom));
        elidex_plugin::tally::stage(&blocks_in_inlines(dom));
        elidex_plugin::tally::stage(&text_in_columns(dom));
        elidex_plugin::tally::stage(&inline_after_positioned(dom));
        elidex_plugin::tally::stage(&generated_text_in_empty(dom));
        elidex_plugin::tally::stage(&generated_text_by_box(dom));
        let flow = principal_flow(dom);
        for line in
            little_room_beside_floats(dom, &root_input(dom, document, viewport, font_db, flow))
        {
            elidex_plugin::tally::stage(&line);
        }
        // After the pass, when only the boxes it placed are left.
        let extent = content_extent(dom);
        let _ = dom
            .world_mut()
            .insert_one(document, ScreenContentExtent(extent));
    }

    /// Whether an otherwise current screen needs another layout for this entry.
    #[must_use]
    pub fn can_extend(self, dom: &EcsDom) -> bool {
        partial_entry(dom).is_some_and(|last| self.0 > last)
    }
}

fn partial_entry(dom: &EcsDom) -> Option<usize> {
    dom.screen_geometry()
        .and_then(|screen| screen.partial_entry())
}

/// Whether the latest published screen layout was partial.
#[must_use]
pub fn partial_layout(dom: &EcsDom) -> bool {
    partial_entry(dom).is_some()
}

/// Lay out the children of the Document as block-level boxes in the initial BFC.
fn root_input<'a>(
    dom: &EcsDom,
    document: Entity,
    viewport: Size,
    font_db: &'a FontDatabase,
    flow: WritingModeContext,
) -> LayoutInput<'a> {
    LayoutInput {
        available_height_if_indefinite: None,
        basis: elidex_layout_block::PercentageBasis::from_size(
            CssSize::definite(viewport.width, viewport.height),
            flow,
        ),
        item_context: elidex_layout_block::ItemContext::NormalFlow,
        assigned: elidex_layout_block::UsedAssignment::default(),
        containing: CssSize::definite(viewport.width, viewport.height),
        offset: elidex_plugin::Point::ZERO,
        font_db,
        depth: 0,
        float_ctx: None,
        scroll_limits: elidex_layout_block::ScrollLimits::root(
            flow,
            &elidex_layout_block::get_style(dom, document),
            elidex_plugin::Rect::from_origin_size(elidex_plugin::Point::ZERO, viewport),
        ),
        viewport: Some(viewport),
        fragmentainer: None,
        break_token: None,
        subgrid: None,
        layout_generation: 0,
        probe: elidex_layout_block::Probe::No,
    }
}

fn layout_document(
    dom: &mut EcsDom,
    document: Entity,
    viewport: Size,
    font_db: &FontDatabase,
    flow: WritingModeContext,
) {
    let root_input = root_input(dom, document, viewport, font_db, flow);
    let children = elidex_layout_block::composed_children_flat(dom, document);
    let stack = stack_block_children(dom, &children, &root_input, None, DISPATCH, true, document);
    finish_initial_positions(dom, document, &root_input, &stack.static_positions);
    #[cfg(test)]
    tests::check_max_content(dom, document, &root_input);
}

// CSS Position 3 §2.1 and CSS Display 3 #initial-containing-block.
// When no ancestor establishes the containing block, use the canvas
// origin and viewport size on screen, or the page area in paged layout.
fn finish_initial_positions(
    dom: &mut EcsDom,
    root: Entity,
    input: &LayoutInput<'_>,
    positions: &std::collections::HashMap<Entity, elidex_plugin::Point>,
) {
    let Some(size) = input.viewport else { return };
    let area = elidex_plugin::Rect::from_origin_size(input.offset, size);
    let env = elidex_layout_block::LayoutEnv::from_input(input, DISPATCH);
    positioned::layout_positioned_children(dom, root, &area, positions, &env);
}

#[cfg(test)]
#[allow(unused_must_use)]
mod tests;
