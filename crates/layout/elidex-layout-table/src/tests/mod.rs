//! Tests for the CSS table layout algorithm.

use elidex_ecs::{Attributes, EcsDom};
use elidex_layout_block::{layout_block_only, FormattingDispatch, LayoutInput, BLOCK_ONLY};
use elidex_plugin::{
    BorderCollapse, BorderStyle, ComputedStyle, CssSize, Dimension, Display, LayoutBox, Point,
    TableLayout, TextAlign,
};
use elidex_text::FontDatabase;

use crate::{algo, layout_table, CellInfo};

mod anon_wrapping;
mod border_collapse;
mod box_model;
mod col_span;
mod column_group;
mod fragmentation;
mod height_sizing;
mod inline_table;
mod row_extent;
mod row_heights;
mod rowspan;
mod sizing;
mod structure;
mod vertical_align;
mod writing_mode;

fn approx_eq(a: f32, b: f32) -> bool {
    (a - b).abs() < 1.0
}

/// Get the [`LayoutBox`] for an entity, panicking if none exists.
fn get_layout(dom: &EcsDom, entity: elidex_ecs::Entity) -> LayoutBox {
    dom.world()
        .get::<&LayoutBox>(entity)
        .map(|lb| (*lb).clone())
        .expect("LayoutBox not found")
}

/// Helper to call `layout_table` with the old positional-argument pattern used by tests.
#[allow(clippy::too_many_arguments)]
fn do_layout_table(
    dom: &mut EcsDom,
    entity: elidex_ecs::Entity,
    containing_width: f32,
    containing_height: Option<f32>,
    offset: Point,
    font_db: &FontDatabase,
    depth: u32,
    dispatch: elidex_layout_block::FormattingDispatch,
) -> LayoutBox {
    let input = LayoutInput {
        available_height_if_indefinite: None,
        basis: elidex_layout_block::PercentageBasis::horizontal(CssSize {
            width: containing_width,
            height: containing_height,
        }),
        item_context: elidex_layout_block::ItemContext::NormalFlow,
        assigned: elidex_layout_block::UsedAssignment::default(),
        containing: CssSize {
            width: containing_width,
            height: containing_height,
        },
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
        probe: elidex_layout_block::Probe::No,
    };
    layout_table(dom, entity, &input, dispatch).layout_box
}

/// Helper: create a simple table with N rows and M cols.
/// Returns (dom, table, cells) where cells is a row-major vec of cell entities.
fn create_simple_table(
    rows: usize,
    cols: usize,
    table_style: ComputedStyle,
) -> (EcsDom, elidex_ecs::Entity, Vec<elidex_ecs::Entity>) {
    let mut dom = EcsDom::new();
    let table = dom.create_element_ownerless_fixture("table", Attributes::default());
    dom.world_mut().insert_one(table, table_style);

    let mut cells = Vec::new();
    for _ in 0..rows {
        let tr = dom.create_element_ownerless_fixture("tr", Attributes::default());
        dom.world_mut().insert_one(
            tr,
            ComputedStyle {
                display: Display::TableRow,
                ..Default::default()
            },
        );
        dom.append_child(table, tr);

        for _ in 0..cols {
            let td = dom.create_element_ownerless_fixture("td", Attributes::default());
            dom.world_mut().insert_one(
                td,
                ComputedStyle {
                    display: Display::TableCell,
                    height: Dimension::Length(20.0),
                    ..Default::default()
                },
            );
            dom.append_child(tr, td);
            cells.push(td);
        }
    }

    (dom, table, cells)
}

/// Put a block of this width in each cell: an `auto` table is as wide as its content.
fn fill_cells(dom: &mut EcsDom, cells: &[elidex_ecs::Entity], width: f64) {
    for &cell in cells {
        let block = dom.create_element_ownerless_fixture("div", Attributes::default());
        let style = ComputedStyle {
            display: Display::Block,
            width: Dimension::Length(width),
            ..Default::default()
        };
        dom.world_mut().insert_one(block, style).unwrap();
        assert!(dom.append_child(cell, block));
    }
}

fn default_table_style() -> ComputedStyle {
    ComputedStyle {
        display: Display::Table,
        ..Default::default()
    }
}

fn make_cell(col: usize, row: usize) -> CellInfo {
    CellInfo {
        entity: elidex_ecs::Entity::DANGLING,
        col,
        row,
        colspan: 1,
        rowspan: 1,
    }
}
