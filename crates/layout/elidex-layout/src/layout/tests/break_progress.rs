//! Every fragment that follows a break has content, in pages and in each formatter.

use super::*;
use elidex_plugin::{BreakValue, FlexDirection, FlexWrap};

fn block(height: Option<f64>, break_before: BreakValue) -> ComputedStyle {
    ComputedStyle {
        display: Display::Block,
        height: height.map_or(Dimension::Auto, Dimension::Length),
        break_before,
        ..Default::default()
    }
}

fn add(dom: &mut EcsDom, parent: Entity, style: ComputedStyle) -> Entity {
    let entity = dom.create_element_ownerless_fixture("div", Attributes::default());
    assert!(dom.append_child(parent, entity));
    dom.world_mut().insert_one(entity, style).unwrap();
    entity
}

/// The number of pages, each with a content area of 100px that starts at `PAGE_START`.
fn page_count(dom: &mut EcsDom) -> usize {
    let context = elidex_style::page::fixture(400.0, 200.0, 50.0, "");
    layout_paged(dom, &context, &FontDatabase::new()).len()
}

const PAGE_START: f32 = 50.0;

fn block_start(dom: &EcsDom, entity: Entity) -> f32 {
    get_layout(dom, entity).content.origin.y
}

fn page_root(dom: &mut EcsDom) -> Entity {
    let document = dom.create_document_root();
    add(dom, document, block(None, BreakValue::Auto))
}

#[test]
fn forced_page_break_before_a_block_is_taken_once() {
    for blocks in [2, 3] {
        let mut dom = EcsDom::new();
        let root = page_root(&mut dom);
        let mut entities = vec![add(&mut dom, root, block(Some(10.0), BreakValue::Auto))];
        for _ in 1..blocks {
            entities.push(add(&mut dom, root, block(Some(10.0), BreakValue::Page)));
        }
        assert_eq!(page_count(&mut dom), blocks);
        for entity in entities {
            assert_eq!(block_start(&dom, entity), PAGE_START);
        }
    }
}

#[test]
fn forced_page_break_where_an_overflow_already_broke_adds_no_page() {
    let mut dom = EcsDom::new();
    let root = page_root(&mut dom);
    add(&mut dom, root, block(Some(150.0), BreakValue::Auto));
    let second = add(&mut dom, root, block(Some(10.0), BreakValue::Page));
    assert_eq!(page_count(&mut dom), 2);
    assert_eq!(block_start(&dom, second), PAGE_START);
}

/// The break is made inside the nested block, whose first fragment is empty. CSS
/// Fragmentation L3 §3.1.1 propagates the value to the nested block instead.
#[test]
fn forced_page_break_before_the_first_child_of_a_second_block_is_taken_once() {
    let mut dom = EcsDom::new();
    let root = page_root(&mut dom);
    add(&mut dom, root, block(Some(10.0), BreakValue::Auto));
    let nested = add(&mut dom, root, block(None, BreakValue::Auto));
    let inner = add(&mut dom, nested, block(Some(10.0), BreakValue::Page));
    assert_eq!(page_count(&mut dom), 2);
    assert_eq!(block_start(&dom, inner), PAGE_START);
}

/// The fragments of `formatter` in columns of 500px, with a forced break before each of its
/// second and third children. A table has a cell in each.
fn fragments_of(formatter: ComputedStyle) -> usize {
    let mut dom = EcsDom::new();
    let root = dom.create_element_ownerless_fixture("div", Attributes::default());
    dom.world_mut()
        .insert_one(root, block(None, BreakValue::Auto))
        .unwrap();
    let is_table = formatter.display == Display::Table;
    let owner = add(&mut dom, root, formatter);
    for break_before in [BreakValue::Auto, BreakValue::Column, BreakValue::Column] {
        let mut style = block(Some(40.0), break_before);
        style.width = Dimension::Length(400.0);
        if is_table {
            style.display = Display::TableRow;
        }
        let child = add(&mut dom, owner, style);
        if is_table {
            let mut cell = block(Some(40.0), BreakValue::Auto);
            cell.display = Display::TableCell;
            add(&mut dom, child, cell);
        }
    }
    let fonts = FontDatabase::new();
    let input = LayoutInput {
        available_height_if_indefinite: None,
        basis: elidex_layout_block::PercentageBasis::horizontal(CssSize::definite(400.0, 1000.0)),
        item_context: elidex_layout_block::ItemContext::NormalFlow,
        assigned: elidex_layout_block::UsedAssignment::default(),
        containing: CssSize::definite(400.0, 1000.0),
        offset: Point::ZERO,
        font_db: &fonts,
        depth: 0,
        float_ctx: None,
        scroll_limits: elidex_layout_block::ScrollLimits::default(),
        viewport: None,
        fragmentainer: None,
        break_token: None,
        subgrid: None,
        layout_generation: 0,
        probe: elidex_layout_block::Probe::No,
    };
    let fragmentainer = elidex_layout_block::FragmentainerContext {
        available_block_size: 500.0,
        fragmentation_type: elidex_layout_block::FragmentationType::Column,
    };
    layout_fragmented(&mut dom, root, &input, fragmentainer).len()
}

#[test]
fn forced_break_before_a_line_or_row_is_taken_once_in_each_formatter() {
    let formatters = [
        ComputedStyle {
            display: Display::Flex,
            flex_wrap: FlexWrap::Wrap,
            ..Default::default()
        },
        ComputedStyle {
            display: Display::Flex,
            flex_direction: FlexDirection::Column,
            ..Default::default()
        },
        ComputedStyle {
            display: Display::Grid,
            ..Default::default()
        },
        ComputedStyle {
            display: Display::Table,
            ..Default::default()
        },
        block(None, BreakValue::Auto),
    ];
    for formatter in formatters {
        let name = (formatter.display, formatter.flex_direction);
        assert_eq!(fragments_of(formatter), 3, "{name:?}");
    }
}

#[test]
fn last_block_that_overflows_a_page_makes_no_page_after_it() {
    let mut dom = EcsDom::new();
    let root = page_root(&mut dom);
    let nested = add(&mut dom, root, block(None, BreakValue::Auto));
    let inner = add(&mut dom, nested, block(Some(150.0), BreakValue::Auto));
    // Indented markup: a line break after each end tag, and a comment.
    for parent in [nested, root] {
        let text = dom.create_text_ownerless_fixture("\n    ");
        assert!(dom.append_child(parent, text));
        let comment = dom.create_comment_ownerless_fixture("end");
        assert!(dom.append_child(parent, comment));
    }
    assert_eq!(page_count(&mut dom), 1);
    assert_eq!(block_start(&dom, inner), PAGE_START);
}

/// CSS 2 §9.4.2: the inline box makes a line, so there is content after the overflow, only
/// where one of its edges is not zero.
#[test]
fn overflow_before_an_empty_inline_box_makes_a_page_if_the_box_has_an_edge() {
    for (edge, pages) in [(1.0, 2), (0.0, 1)] {
        let mut dom = EcsDom::new();
        let root = page_root(&mut dom);
        add(&mut dom, root, block(Some(150.0), BreakValue::Auto));
        let mut style = ComputedStyle::default();
        style.border_top.width = edge;
        add(&mut dom, root, style);
        assert_eq!(page_count(&mut dom), pages);
    }
}
