use super::*;
use elidex_ecs::{Attributes, ImageData};
use elidex_plugin::{
    BorderSide, BorderStyle, BoxSizing, BreakValue, Clear, ComputedStyle, Dimension, Direction,
    EdgeSizes, Float,
};
use elidex_text::FontDatabase;

mod empty_inline_box;
mod float_layout;
mod fragmentation_advanced;
mod fragmentation_breaks;
mod height_replaced;
mod inline_geometry;
mod intrinsic_pr1;
mod line_end_space;
mod margin_collapse;
mod mixed_writing_modes;
mod pieces;
mod position_independence;
mod shift_probe_guard;
mod whitespace;
mod width;
mod writing_mode;

fn block_style() -> ComputedStyle {
    ComputedStyle {
        display: Display::Block,
        ..Default::default()
    }
}

fn make_dom_with_block_div(style: ComputedStyle) -> (EcsDom, Entity) {
    let mut dom = EcsDom::new();
    let div = dom.create_element_ownerless_fixture("div", Attributes::default());
    dom.world_mut().insert_one(div, style);
    (dom, div)
}

/// Create a floated child element and append it to the parent.
fn make_float_child(dom: &mut EcsDom, parent: Entity, float: Float, w: f32, h: f32) -> Entity {
    let child = dom.create_element_ownerless_fixture("div", Attributes::default());
    dom.append_child(parent, child);
    dom.world_mut().insert_one(
        child,
        ComputedStyle {
            display: Display::Block,
            float,
            width: Dimension::Length(f64::from(w)),
            height: Dimension::Length(f64::from(h)),
            ..Default::default()
        },
    );
    child
}

fn make_block_child(dom: &mut EcsDom, parent: Entity, height: f32) -> Entity {
    let child = dom.create_element_ownerless_fixture("div", elidex_ecs::Attributes::default());
    dom.append_child(parent, child);
    dom.world_mut().insert_one(
        child,
        ComputedStyle {
            display: Display::Block,
            height: Dimension::Length(f64::from(height)),
            ..Default::default()
        },
    );
    child
}

fn make_block_child_with_break(
    dom: &mut EcsDom,
    parent: Entity,
    height: f32,
    break_before: elidex_plugin::BreakValue,
    break_after: elidex_plugin::BreakValue,
) -> Entity {
    let child = dom.create_element_ownerless_fixture("div", elidex_ecs::Attributes::default());
    dom.append_child(parent, child);
    dom.world_mut().insert_one(
        child,
        ComputedStyle {
            display: Display::Block,
            height: Dimension::Length(f64::from(height)),
            break_before,
            break_after,
            ..Default::default()
        },
    );
    child
}

/// Build a base `LayoutInput` (without fragmentainer / break token; caller sets those).
fn base_input(font_db: &FontDatabase) -> crate::LayoutInput<'_> {
    crate::LayoutInput {
        available_height_if_indefinite: None,
        basis: crate::PercentageBasis::horizontal(elidex_plugin::CssSize::definite(400.0, 1000.0)),
        item_context: crate::ItemContext::NormalFlow,
        assigned: crate::UsedAssignment::default(),
        containing: elidex_plugin::CssSize::definite(400.0, 1000.0),
        offset: elidex_plugin::Point::ZERO,
        font_db,
        depth: 0,
        float_ctx: None,
        scroll_limits: crate::ScrollLimits::default(),
        viewport: None,
        fragmentainer: None,
        break_token: None,
        subgrid: None,
        layout_generation: 0,
        probe: crate::Probe::No,
    }
}

/// Lay out `entity` in an 800px wide containing block whose direction is `rtl`.
fn layout_in_rtl_block(dom: &mut EcsDom, entity: Entity) -> LayoutBox {
    let fonts = FontDatabase::new();
    let mut input = base_input(&fonts);
    input.containing = CssSize::width_only(800.0);
    input.basis = crate::PercentageBasis::from_size(
        input.containing,
        WritingModeContext::new(elidex_plugin::WritingMode::HorizontalTb, Direction::Rtl),
    );
    crate::layout_block_only(dom, entity, &input).layout_box
}

fn make_dom_with_image(style: ComputedStyle, img_w: u32, img_h: u32) -> (EcsDom, Entity) {
    let mut dom = EcsDom::new();
    let img = dom.create_element_ownerless_fixture("img", Attributes::default());
    dom.world_mut().insert_one(img, style);
    dom.set_image_fixture(
        img,
        Some(ImageData {
            pixels: vec![0u8; (img_w * img_h * 4) as usize].into(),
            width: img_w,
            height: img_h,
        }),
    );
    (dom, img)
}

#[test]
fn absolute_content_height_is_indefinite_for_descendant_percentages() {
    use elidex_plugin::Position;
    let (mut dom, root) = make_dom_with_block_div(ComputedStyle {
        position: Position::Relative,
        height: Dimension::Length(300.),
        ..block_style()
    });
    let abs = make_block_child(&mut dom, root, 0.);
    dom.world_mut()
        .insert_one(
            abs,
            ComputedStyle {
                position: Position::Absolute,
                top: Dimension::ZERO,
                width: Dimension::Length(200.),
                height: Dimension::Auto,
                bottom: Dimension::Auto,
                ..block_style()
            },
        )
        .unwrap();
    make_block_child(&mut dom, abs, 100.);
    let half = make_block_child(&mut dom, abs, 0.);
    dom.world().get::<&mut ComputedStyle>(half).unwrap().height = Dimension::Percentage(50.);
    make_block_child(&mut dom, half, 20.);
    crate::layout_block_only(&mut dom, root, &base_input(&FontDatabase::new()));
    let height = |e| {
        dom.world()
            .get::<&elidex_plugin::LayoutBox>(e)
            .unwrap()
            .content
            .size
            .height
    };
    assert_eq!((height(abs), height(half)), (120., 20.));
}

#[test]
fn vertical_bfc_places_float_against_used_inline_extent() {
    use elidex_plugin::{Overflow, WritingMode};
    let (mut dom, root) = make_dom_with_block_div(ComputedStyle {
        writing_mode: WritingMode::VerticalLr,
        overflow_x: Overflow::Hidden,
        overflow_y: Overflow::Hidden,
        ..block_style()
    });
    let f = make_float_child(&mut dom, root, Float::Right, 20., 80.);
    dom.world()
        .get::<&mut ComputedStyle>(f)
        .unwrap()
        .writing_mode = WritingMode::VerticalLr;
    let fonts = FontDatabase::new();
    let mut input = base_input(&fonts);
    input.containing = elidex_plugin::CssSize::width_only(800.);
    input.basis = crate::PercentageBasis::horizontal(input.containing);
    let lb = crate::layout_block_only(&mut dom, root, &input).layout_box;
    let y = dom
        .world()
        .get::<&elidex_plugin::LayoutBox>(f)
        .unwrap()
        .content
        .origin
        .y;
    assert_eq!((lb.content.size.height, y), (800., 720.));

    // Auto floats also use the available extent to cap shrink-to-fit.
    dom.world().get::<&mut ComputedStyle>(f).unwrap().height = Dimension::Auto;
    let child = make_block_child(&mut dom, f, 80.);
    dom.world().get::<&mut ComputedStyle>(child).unwrap().width = Dimension::Length(80.);
    crate::layout_block_only(&mut dom, root, &input);
    let content = dom
        .world()
        .get::<&elidex_plugin::LayoutBox>(f)
        .unwrap()
        .content;
    assert_eq!((content.size.height, content.origin.y), (80., 720.));
}

#[test]
fn orthogonal_intrinsic_padding_uses_indefinite_parent_inline_axis() {
    let mut style = ComputedStyle {
        writing_mode: elidex_plugin::WritingMode::VerticalLr,
        min_width: Dimension::Length(20.),
        height: Dimension::Length(100.),
        ..block_style()
    };
    style.padding.left = Dimension::Percentage(10.);
    let (mut dom, child) = make_dom_with_block_div(style);
    let fonts = FontDatabase::new();
    let env = crate::LayoutEnv::from_input(&base_input(&fonts), crate::BLOCK_ONLY);
    let size = crate::intrinsic::intrinsic_contribution(
        &mut dom,
        child,
        elidex_plugin::WritingModeContext::default(),
        elidex_plugin::Size {
            width: None,
            height: None,
        },
        &env,
    );
    assert_eq!((size.min_content, size.max_content), (20., 20.));
}

#[test]
fn a_single_axis_scroll_container_clips_both_axes_but_only_sets_one_scroll_edge() {
    use crate::column_effects::{is_clipped_away, overflow_clip};
    use elidex_plugin::{Display, Overflow, Point, Rect};
    let rect = Rect::new(10., 20., 100., 100.);
    for other in [Overflow::Hidden, Overflow::Auto, Overflow::Scroll] {
        for (x, y) in [(Overflow::Clip, other), (other, Overflow::Clip)] {
            let style = ComputedStyle {
                display: Display::Block,
                overflow_x: x,
                overflow_y: y,
                ..Default::default()
            };
            assert!(establishes_bfc(&style, style.writing_mode));
            let clip = overflow_clip(&style, rect);
            assert_eq!(clip, Some(rect));
            for point in [Point::new(115., 50.), Point::new(50., 125.)] {
                assert!(is_clipped_away(clip, [1., 0., 0., 1., 0., 0.], point));
            }
            let limits = crate::ScrollLimits::default().for_scrollport(&style, rect, false);
            assert_eq!(limits.x.is_none(), x == Overflow::Clip);
            assert_eq!(limits.y.is_none(), y == Overflow::Clip);
        }
    }
}
