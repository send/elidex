use super::*;
use elidex_ecs::Attributes;
use elidex_layout_block::{layout_block_only, LayoutInput, BLOCK_ONLY};
use elidex_plugin::Point;
use elidex_text::FontDatabase;

thread_local! { pub(super) static LINE_SIZES: std::cell::RefCell<Vec<f32>> = const { std::cell::RefCell::new(Vec::new()) }; }

mod alignment_gap;
mod auto_main_size;
mod baseline;
mod container_baseline;
mod direction;
mod fragmentation;
mod grow_shrink;
mod no_stored;
pub(super) mod probe;
pub(super) mod references;
mod spec_compliance;
mod writing_mode;

/// Helper to call `layout_flex` with the old positional-argument pattern used by tests.
#[allow(clippy::too_many_arguments)]
fn do_layout_flex(
    dom: &mut EcsDom,
    entity: Entity,
    containing_width: f32,
    containing_height: Option<f32>,
    offset: Point,
    font_db: &FontDatabase,
    depth: u32,
    dispatch: elidex_layout_block::FormattingDispatch,
) -> LayoutBox {
    let input = flex_input(containing_width, containing_height, offset, font_db, depth);
    layout_flex(dom, entity, &input, dispatch).layout_box
}

/// The input of a definitive layout in normal flow.
fn flex_input(
    containing_width: f32,
    containing_height: Option<f32>,
    offset: Point,
    font_db: &FontDatabase,
    depth: u32,
) -> LayoutInput<'_> {
    LayoutInput {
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
    }
}

fn flex_container() -> ComputedStyle {
    ComputedStyle {
        display: Display::Flex,
        ..Default::default()
    }
}

fn flex_item(width: f32, height: f32) -> ComputedStyle {
    ComputedStyle {
        display: Display::Block,
        width: Dimension::Length(f64::from(width)),
        height: Dimension::Length(f64::from(height)),
        ..Default::default()
    }
}

fn make_flex_dom(
    container_style: ComputedStyle,
    items: &[ComputedStyle],
) -> (EcsDom, Entity, Vec<Entity>) {
    let mut dom = EcsDom::new();
    let container = dom.create_element_ownerless_fixture("div", Attributes::default());
    dom.world_mut().insert_one(container, container_style);

    let mut entities = Vec::new();
    for item_style in items {
        let child = dom.create_element_ownerless_fixture("div", Attributes::default());
        dom.append_child(container, child);
        dom.world_mut().insert_one(child, item_style.clone());
        entities.push(child);
    }
    (dom, container, entities)
}

fn get_lb(dom: &EcsDom, entity: Entity) -> LayoutBox {
    dom.world()
        .get::<&LayoutBox>(entity)
        .map(|lb| (*lb).clone())
        .expect("LayoutBox not found")
}

#[test]
fn percentage_main_sizes_do_not_establish_the_automatic_minimum() {
    use elidex_plugin::WritingMode;
    for (direction, mode, padded) in [
        (FlexDirection::Row, WritingMode::HorizontalTb, false),
        (FlexDirection::Column, WritingMode::HorizontalTb, false),
        (FlexDirection::Row, WritingMode::HorizontalTb, true),
        (FlexDirection::Row, WritingMode::VerticalRl, false),
        (FlexDirection::Column, WritingMode::VerticalRl, false),
    ] {
        let horizontal = is_main_horizontal(direction, mode);
        let owner = ComputedStyle {
            width: Dimension::Length(200.),
            height: Dimension::Length(200.),
            flex_direction: direction,
            writing_mode: mode,
            ..flex_container()
        };
        let mut item = ComputedStyle {
            writing_mode: mode,
            min_width: Dimension::Auto,
            min_height: Dimension::Auto,
            flex_shrink: 1.,
            flex_basis: FlexBasis::Auto,
            ..flex_item(10., 10.)
        };
        if horizontal {
            item.width = Dimension::Percentage(100.);
        } else {
            item.height = Dimension::Percentage(100.);
        }
        if padded {
            item.padding.left = Dimension::Percentage(10.);
        }
        let (mut dom, root, children) = make_flex_dom(owner, &[item.clone(), item]);
        do_layout_flex(
            &mut dom,
            root,
            400.,
            Some(400.),
            Point::ZERO,
            &FontDatabase::new(),
            0,
            BLOCK_ONLY,
        );
        for child in children {
            let lb = get_lb(&dom, child);
            let outer = lb.border_box().size;
            assert_eq!(
                if horizontal {
                    outer.width
                } else {
                    outer.height
                },
                100.,
                "{direction:?} {mode:?} {padded}"
            );
            if padded {
                assert_eq!((lb.content.size.width, lb.padding.left), (80., 20.));
            }
        }
    }
}
