//! Grid layout tests.

use elidex_ecs::{Attributes, EcsDom};
use elidex_layout_block::{layout_block_only, LayoutInput};
use elidex_plugin::{
    AlignItems, ComputedStyle, CssSize, Dimension, Display, GridAutoFlow, GridLine, GridTrackList,
    LayoutBox, Point, TrackBreadth, TrackSection, TrackSize,
};
use elidex_text::FontDatabase;

use crate::layout_grid;

/// Helper to call `layout_grid` with the old positional-argument pattern used by tests.
#[allow(clippy::too_many_arguments)]
fn do_layout_grid(
    dom: &mut EcsDom,
    entity: elidex_ecs::Entity,
    containing_width: f32,
    containing_height: Option<f32>,
    offset: Point,
    font_db: &FontDatabase,
    depth: u32,
    layout_child: elidex_layout_block::ChildLayoutFn,
) -> LayoutBox {
    let input = LayoutInput {
        available_height_if_indefinite: None,
        basis: elidex_layout_block::PercentageBasis::horizontal(CssSize {
            width: containing_width,
            height: containing_height,
        }),
        containing_width_definite: true,
        item_context: elidex_layout_block::ItemContext::NormalFlow,
        assigned: elidex_layout_block::UsedAssignment::default(),
        containing: CssSize {
            width: containing_width,
            height: containing_height,
        },
        containing_inline_size: containing_width,
        offset,
        font_db,
        depth,
        float_ctx: None,
        scroll_limits: elidex_layout_block::ScrollLimits::default(),
        viewport: None,
        fragmentainer: None,
        break_token: None,
        subgrid: None,
        layout_generation: 0,
        is_probe: false,
    };
    layout_grid(dom, entity, &input, layout_child).layout_box
}

mod alignment_box;
mod baseline;
mod blockification;
mod fragmentation;
mod placement;
mod subgrid;
mod track_sizing;
mod writing_mode;

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn get_layout(dom: &EcsDom, entity: elidex_ecs::Entity) -> LayoutBox {
    dom.world()
        .get::<&LayoutBox>(entity)
        .map(|lb| (*lb).clone())
        .expect("LayoutBox not found")
}

fn make_grid_child(
    dom: &mut EcsDom,
    parent: elidex_ecs::Entity,
    height: f32,
) -> elidex_ecs::Entity {
    let child = dom.create_element_ownerless_fixture("div", Attributes::default());
    let _ = dom.append_child(parent, child);
    dom.world_mut()
        .insert_one(
            child,
            ComputedStyle {
                display: Display::Block,
                height: Dimension::Length(height),
                ..Default::default()
            },
        )
        .unwrap();
    child
}

fn approx_eq(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.5
}

// (description, tracks, container_width, expected (x, width) per child)
type TrackSizingCase = (
    &'static str,
    &'static [TrackSize],
    f32,
    &'static [(f32, f32)],
);
