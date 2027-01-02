//! Tests for the layout orchestrator.

use super::*;
use elidex_ecs::Attributes;
use elidex_plugin::{CssSize, Dimension, LayoutBox, Point, Size, TrackSection};

mod auto_repeat;
mod basic;
mod block_level_inline;
mod break_progress;
mod button_formatter;
mod column_flex_cross;
mod column_flex_main;
mod containing_flow;
mod dialog;
mod document_root;
mod entry;
mod fixup_walk;
mod fixup_walk_sets;
mod flex_assignment;
mod flex_automatic_minimum;
mod flex_baseline;
mod flex_baseline_groups;
mod flex_collapsed;
mod flex_placement;
mod flexible_lengths;
mod float_edges;
mod float_fit;
mod float_inline_position;
mod float_intrinsic;
mod formatting_contexts;
mod fragmentation;
mod grid_alignment;
mod grid_block_size;
mod intrinsic_pr1;
mod known_height;
mod max_content;
mod min_content_breaks;
mod multicol_columns;
mod multicol_fit;
mod multicol_intrinsic;
mod multicol_zero_height;
mod nowrap_min_content;
mod output_census;
mod positioned_root;
mod provenance;
mod references;
mod replaced_display;
mod row_flex_height;
mod scroll;
mod shadow_positioned;
mod styles_unchanged;
mod table_cell_sizes;
mod table_collapsed_edges;
mod table_columns;
mod table_fixup;
mod table_fixup_once;
mod table_measure;
mod table_row_heights;
mod table_used_width;
mod wide_children;

pub(super) use containing_flow::record as record_given_flow;
pub(super) use max_content::check as check_max_content;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct DispatchObservation {
    pub(super) entity: Entity,
    pub(super) formatter: &'static str,
    pub(super) incoming_width: f32,
    pub(super) containing_width: f32,
    pub(super) assigned_width: Option<f32>,
    pub(super) shrink_to_fit: bool,
}

thread_local! {
    pub(super) static TRACK_CHILD: std::cell::Cell<Option<Entity>> = const { std::cell::Cell::new(None) };
    pub(super) static TRACK_TOTAL: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    pub(super) static TRACK_DISPATCHES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    pub(super) static TRACK_WIDTH: std::cell::Cell<Option<f32>> = const { std::cell::Cell::new(None) };
    pub(super) static FIRST_FORMATTER: std::cell::Cell<Option<DispatchObservation>> = const { std::cell::Cell::new(None) };
}

pub(super) fn record_flex_dispatch(
    entity: Entity,
    input: &LayoutInput<'_>,
    effective: &LayoutInput<'_>,
    formatter: &'static str,
) {
    if input.depth == 0 {
        FIRST_FORMATTER.set(Some(DispatchObservation {
            entity,
            formatter,
            incoming_width: input.containing.width,
            containing_width: effective.containing.width,
            assigned_width: effective.assigned.axis(true).used,
            shrink_to_fit: !std::ptr::eq(input, effective),
        }));
    }
}

fn get_layout(dom: &EcsDom, entity: Entity) -> LayoutBox {
    dom.world()
        .get::<&LayoutBox>(entity)
        .map(|lb| (*lb).clone())
        .expect("LayoutBox not found")
}

fn build_styled_dom() -> (EcsDom, Entity, Entity, Entity) {
    let mut dom = EcsDom::new();
    let root = dom.create_document_root();
    let html = dom.create_element_ownerless_fixture("html", Attributes::default());
    let body = dom.create_element_ownerless_fixture("body", Attributes::default());
    dom.append_child(root, html);
    dom.append_child(html, body);

    dom.world_mut().insert_one(
        html,
        ComputedStyle {
            display: Display::Block,
            ..Default::default()
        },
    );
    dom.world_mut().insert_one(
        body,
        ComputedStyle {
            display: Display::Block,
            margin_top: Dimension::Length(8.0),
            margin_right: Dimension::Length(8.0),
            margin_bottom: Dimension::Length(8.0),
            margin_left: Dimension::Length(8.0),
            ..Default::default()
        },
    );

    (dom, root, html, body)
}

fn approx_eq(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.5
}

#[test]
fn percentage_padding_uses_the_containing_inline_axis() {
    use elidex_plugin::{BoxSizing, WritingMode};
    let fonts = FontDatabase::new();
    let viewport = Size::new(400., 300.);
    for (wm, width, height, expected) in [
        (WritingMode::HorizontalTb, 100., Dimension::Auto, 10.),
        (WritingMode::HorizontalTb, 200., Dimension::Auto, 20.),
        (WritingMode::VerticalLr, 90., Dimension::Length(0.), 0.),
        (WritingMode::VerticalLr, 90., Dimension::Length(200.), 20.),
    ] {
        let (mut dom, _, html, body) = build_styled_dom();
        let mut style = ComputedStyle {
            display: Display::Block,
            box_sizing: BoxSizing::BorderBox,
            height: Dimension::Length(40.),
            ..Default::default()
        };
        style.padding.top = Dimension::Percentage(10.);
        dom.world_mut()
            .insert_one(
                html,
                ComputedStyle {
                    display: Display::Block,
                    width: Dimension::Length(width),
                    height,
                    writing_mode: wm,
                    ..Default::default()
                },
            )
            .unwrap();
        dom.world_mut().insert_one(body, style).unwrap();
        layout_tree(&mut dom, viewport, &fonts);
        let b = get_layout(&dom, body);
        assert_eq!(
            (b.padding.top, b.content.size.height),
            (expected, 40. - expected)
        );
        assert_eq!(
            dom.world().get::<&ComputedStyle>(body).unwrap().padding.top,
            Dimension::Percentage(10.)
        );
    }
}
#[test]
fn replaced_height_and_ratio_follow_the_selected_containing_block() {
    let fonts = FontDatabase::new();
    let viewport = Size::new(400., 300.);
    for (position, height, w, h) in [
        (Position::Static, Dimension::Auto, 60., 30.),
        (Position::Static, Dimension::Length(0.), 0., 0.),
        (Position::Static, Dimension::Length(100.), 100., 50.),
        (Position::Absolute, Dimension::Length(100.), 120., 60.),
        (Position::Fixed, Dimension::Length(100.), 300., 150.),
    ] {
        let (mut dom, _, html, body) = build_styled_dom();
        let mut parent = ComputedStyle {
            display: Display::Block,
            position: Position::Relative,
            height: height.clone(),
            ..Default::default()
        };
        parent.padding.top = Dimension::Length(10.);
        parent.padding.bottom = Dimension::Length(10.);
        dom.world_mut().insert_one(html, parent).unwrap();
        let image = dom.create_element_ownerless_fixture("img", Attributes::default());
        dom.remove_child(html, body);
        dom.append_child(html, image);
        dom.world_mut()
            .insert_one(
                image,
                ComputedStyle {
                    position,
                    display: Display::Block,
                    height: Dimension::Percentage(50.),
                    top: Dimension::Length(0.),
                    left: Dimension::Length(0.),
                    ..Default::default()
                },
            )
            .unwrap();
        dom.set_image_fixture(
            image,
            Some(elidex_ecs::ImageData {
                width: 60,
                height: 30,
                pixels: vec![0; 7200].into(),
            }),
        );
        layout_tree(&mut dom, viewport, &fonts);
        assert_eq!(
            get_layout(&dom, image).content.size,
            Size::new(w, h),
            "{position:?} {height:?}"
        );
    }
}
