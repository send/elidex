//! The height a balanced multicol container gives its columns holds what is in each of
//! them, so the content after the columns does not start on top of it.

use super::*;
use elidex_plugin::{
    AlignItems, BorderStyle, BreakValue, Clear, ColumnFill, ColumnSpan, Float, LineHeight,
    WhiteSpace, WritingMode,
};

/// The search for the height stops when it is this near.
const SEARCH_STEP: f32 = 1.0;

fn block(height: Option<f32>) -> ComputedStyle {
    ComputedStyle {
        display: Display::Block,
        height: height.map_or(Dimension::Auto, |v| Dimension::Length(f64::from(v))),
        font_family: vec!["Elidex Test Digits".into()],
        orphans: 1,
        widows: 1,
        ..Default::default()
    }
}

fn columns_of(count: u32) -> ComputedStyle {
    ComputedStyle {
        column_count: Some(count),
        ..block(None)
    }
}

fn padded(mut style: ComputedStyle, top: f64, bottom: f64) -> ComputedStyle {
    style.padding.top = Dimension::Length(top);
    style.padding.bottom = Dimension::Length(bottom);
    style
}

/// A block with lines of this height; its line breaks are kept.
fn lines_of(height: f32) -> ComputedStyle {
    ComputedStyle {
        line_height: LineHeight::Px(height),
        white_space: WhiteSpace::Pre,
        ..block(None)
    }
}

fn floated(height: f32) -> ComputedStyle {
    ComputedStyle {
        float: Float::Left,
        width: Dimension::Length(50.0),
        ..block(Some(height))
    }
}

fn inline_block(height: f32) -> ComputedStyle {
    ComputedStyle {
        display: Display::InlineBlock,
        width: Dimension::Length(20.0),
        ..block(Some(height))
    }
}

fn add(dom: &mut EcsDom, parent: Entity, style: ComputedStyle) -> Entity {
    let entity = dom.create_element_ownerless_fixture("div", Attributes::default());
    assert!(dom.append_child(parent, entity));
    dom.world_mut().insert_one(entity, style).unwrap();
    entity
}

fn add_text(dom: &mut EcsDom, parent: Entity, content: &str) {
    let text = dom.create_text_ownerless_fixture(content);
    assert!(dom.append_child(parent, text));
}

fn add_spanner(dom: &mut EcsDom, parent: Entity) -> Entity {
    let style = ComputedStyle {
        column_span: ColumnSpan::All,
        ..block(Some(20.0))
    };
    add(dom, parent, style)
}

/// Ten blocks, 20px high each: 200px of content.
fn add_ten_blocks(dom: &mut EcsDom, parent: Entity) -> Vec<Entity> {
    (0..10)
        .map(|_| add(dom, parent, block(Some(20.0))))
        .collect()
}

/// The height of these blocks in each column. A block that is not below the one before it
/// starts a column.
fn heights_by_column(dom: &EcsDom, blocks: &[Entity]) -> Vec<f32> {
    let mut columns: Vec<f32> = Vec::new();
    let mut before = f32::INFINITY;
    for &entity in blocks {
        let content = get_layout(dom, entity).content;
        if content.origin.y <= before {
            columns.push(0.0);
        }
        *columns.last_mut().unwrap() += content.size.height;
        before = content.origin.y;
    }
    columns
}

/// A document with one 400px wide container of this style in it.
fn page(style: ComputedStyle) -> (EcsDom, Entity) {
    let (mut dom, _root, _html, body) = build_styled_dom();
    let style = ComputedStyle {
        width: Dimension::Length(400.0),
        ..style
    };
    let owner = add(&mut dom, body, style);
    (dom, owner)
}

fn lay_out(dom: &mut EcsDom) {
    let fonts = FontDatabase::from_fixture(include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../core/elidex-render/tests/fixtures/digits.ttf"
    )));
    layout_tree(dom, Size::new(800.0, 600.0), &fonts);
}

/// The number of columns and their height in the first segment.
fn first_segment(dom: &EcsDom, owner: Entity) -> (u32, f32) {
    let info = dom
        .world()
        .get::<&elidex_plugin::MulticolInfo>(owner)
        .unwrap();
    let (count, _, height) = info.segments[0];
    (count, height)
}

/// The block extent of `entity` from the content start of `owner`.
fn extent(dom: &EcsDom, owner: Entity, entity: Entity) -> (f32, f32) {
    let start = get_layout(dom, owner).content.origin.y;
    let content = get_layout(dom, entity).content;
    (content.origin.y - start, content.bottom() - start)
}

/// `actual` is the height `least` that the search looks for, or less than a step above it:
/// for columns whose content does not decide their height.
#[track_caller]
fn assert_found(actual: f32, least: f32) {
    assert!(
        (least..least + SEARCH_STEP).contains(&actual),
        "column height {actual}, expected {least}"
    );
}

#[test]
fn spanner_starts_after_a_last_block_taller_than_half_the_content() {
    let (mut dom, owner) = page(columns_of(2));
    let small = add(&mut dom, owner, block(Some(10.0)));
    let tall = add(&mut dom, owner, block(Some(90.0)));
    let spanner = add_spanner(&mut dom, owner);
    lay_out(&mut dom);
    assert_eq!(first_segment(&dom, owner), (2, 90.0));
    assert_eq!(extent(&dom, owner, small), (0.0, 10.0));
    assert_eq!(extent(&dom, owner, tall), (0.0, 90.0));
    assert_eq!(extent(&dom, owner, spanner), (90.0, 110.0));
}

#[test]
fn spanner_starts_after_a_first_block_taller_than_half_the_content() {
    let (mut dom, owner) = page(columns_of(2));
    let tall = add(&mut dom, owner, block(Some(90.0)));
    let small = add(&mut dom, owner, block(Some(10.0)));
    let spanner = add_spanner(&mut dom, owner);
    lay_out(&mut dom);
    assert_eq!(first_segment(&dom, owner), (2, 90.0));
    assert_eq!(extent(&dom, owner, tall), (0.0, 90.0));
    assert_eq!(extent(&dom, owner, small), (0.0, 10.0));
    assert_eq!(extent(&dom, owner, spanner), (90.0, 110.0));
}

#[test]
fn container_holds_a_last_block_taller_than_half_the_content() {
    let (mut dom, owner) = page(columns_of(2));
    add(&mut dom, owner, block(Some(10.0)));
    let tall = add(&mut dom, owner, block(Some(90.0)));
    lay_out(&mut dom);
    assert_eq!(first_segment(&dom, owner), (2, 90.0));
    assert_eq!(extent(&dom, owner, tall), (0.0, 90.0));
    assert_eq!(get_layout(&dom, owner).content.size.height, 90.0);
}

#[test]
fn nested_container_holds_its_content_before_an_outer_spanner() {
    let (mut dom, outer) = page(columns_of(2));
    let inner = add(&mut dom, outer, columns_of(2));
    add(&mut dom, inner, block(Some(10.0)));
    let tall = add(&mut dom, inner, block(Some(90.0)));
    let spanner = add_spanner(&mut dom, outer);
    lay_out(&mut dom);
    assert_eq!(first_segment(&dom, inner), (2, 90.0));
    assert_eq!(first_segment(&dom, outer).0, 1);
    assert_eq!(extent(&dom, outer, tall), (0.0, 90.0));
    assert_eq!(extent(&dom, outer, spanner).0, 90.0);
}

/// The break is inside the wrapper, after the block that is too tall.
#[test]
fn block_inside_a_broken_wrapper_fits_its_column() {
    let (mut dom, owner) = page(columns_of(2));
    let wrapper = add(&mut dom, owner, block(None));
    let tall = add(&mut dom, wrapper, block(Some(90.0)));
    let small = add(&mut dom, wrapper, block(Some(10.0)));
    let spanner = add_spanner(&mut dom, owner);
    lay_out(&mut dom);
    assert_eq!(first_segment(&dom, owner), (2, 90.0));
    assert_eq!(extent(&dom, owner, tall), (0.0, 90.0));
    assert_eq!(extent(&dom, owner, small), (0.0, 10.0));
    assert_eq!(extent(&dom, owner, spanner).0, 90.0);
}

/// The break is after the first line, which an inline-block makes much taller than the rest.
#[test]
fn line_inside_a_broken_block_fits_its_column() {
    let (mut dom, owner) = page(columns_of(2));
    let lines = add(&mut dom, owner, lines_of(16.0));
    let tall = add(&mut dom, lines, inline_block(90.0));
    add_text(&mut dom, lines, "\n1\n2");
    let spanner = add_spanner(&mut dom, owner);
    lay_out(&mut dom);
    assert_eq!(first_segment(&dom, owner).0, 2);
    assert_eq!(extent(&dom, owner, tall), (0.0, 90.0));
    let start = extent(&dom, owner, spanner).0;
    // The line has a few pixels below the inline-block; the second line is not in it.
    assert!((90.0..106.0).contains(&start), "spanner at {start}");
}

#[test]
fn tall_line_directly_in_the_container_fits_its_column() {
    for text_first in [true, false] {
        let (mut dom, owner) = page(ComputedStyle {
            column_count: Some(2),
            ..lines_of(90.0)
        });
        if text_first {
            add_text(&mut dom, owner, "1");
        }
        let small = add(&mut dom, owner, block(Some(10.0)));
        if !text_first {
            add_text(&mut dom, owner, "1");
        }
        let spanner = add_spanner(&mut dom, owner);
        lay_out(&mut dom);
        let height = first_segment(&dom, owner).1;
        assert!(height >= 90.0, "text first {text_first}: {height}");
        assert!(extent(&dom, owner, small).1 <= height);
        assert_eq!(extent(&dom, owner, spanner).0, height);
    }
}

#[test]
fn inline_block_directly_in_the_container_fits_its_column() {
    let (mut dom, owner) = page(columns_of(2));
    add(&mut dom, owner, block(Some(10.0)));
    let inline_block = add(&mut dom, owner, inline_block(90.0));
    let spanner = add_spanner(&mut dom, owner);
    lay_out(&mut dom);
    let bottom = extent(&dom, owner, inline_block).1;
    let start = extent(&dom, owner, spanner).0;
    assert!(bottom >= 90.0);
    assert!(start >= bottom, "inline-block to {bottom}, spanner {start}");
}

/// A float is not moved to the next column, so the first one holds it below the block.
#[test]
fn float_as_the_last_child_fits_its_column() {
    let (mut dom, owner) = page(columns_of(2));
    add(&mut dom, owner, block(Some(10.0)));
    let float = add(&mut dom, owner, floated(90.0));
    let spanner = add_spanner(&mut dom, owner);
    lay_out(&mut dom);
    assert_eq!(first_segment(&dom, owner).0, 1);
    assert_eq!(extent(&dom, owner, float), (10.0, 100.0));
    assert_eq!(extent(&dom, owner, spanner).0, 100.0);
}

/// The content breaks beside the float, which is taller than the block it is beside.
#[test]
fn float_in_a_column_that_ends_in_a_break_fits_it() {
    let (mut dom, owner) = page(columns_of(2));
    let float = add(&mut dom, owner, floated(90.0));
    add(&mut dom, owner, block(Some(40.0)));
    add(&mut dom, owner, block(Some(60.0)));
    let spanner = add_spanner(&mut dom, owner);
    lay_out(&mut dom);
    assert_eq!(first_segment(&dom, owner).0, 2);
    assert_eq!(extent(&dom, owner, float), (0.0, 90.0));
    assert_eq!(extent(&dom, owner, spanner).0, 90.0);
}

/// At 50px the first column is tried up to the block that clears the float, and then ends
/// before the second block. The float is in the second column only, where it fits.
#[test]
fn float_after_the_break_is_not_in_the_column() {
    for wrapped in [false, true] {
        let (mut dom, owner) = page(columns_of(3));
        let parent = if wrapped {
            add(&mut dom, owner, block(None))
        } else {
            owner
        };
        add(&mut dom, parent, block(Some(20.0)));
        add(&mut dom, parent, block(Some(20.0)));
        add(&mut dom, parent, floated(30.0));
        let clears = ComputedStyle {
            clear: Clear::Both,
            ..block(Some(5.0))
        };
        add(&mut dom, parent, clears);
        lay_out(&mut dom);
        let (count, height) = first_segment(&dom, owner);
        assert_eq!(count, 3, "wrapped {wrapped}: height {height}");
        assert_eq!(height, 50.0);
    }
}

#[test]
fn definite_height_smaller_than_the_content_is_kept() {
    let (mut dom, owner) = page(ComputedStyle {
        height: Dimension::Length(60.0),
        ..columns_of(2)
    });
    let small = add(&mut dom, owner, block(Some(10.0)));
    let tall = add(&mut dom, owner, block(Some(90.0)));
    let after = ComputedStyle {
        break_before: BreakValue::Column,
        ..block(Some(5.0))
    };
    let after = add(&mut dom, owner, after);
    lay_out(&mut dom);
    assert_eq!(first_segment(&dom, owner), (3, 60.0));
    assert_eq!(get_layout(&dom, owner).content.size.height, 60.0);
    assert_eq!(extent(&dom, owner, small), (0.0, 10.0));
    assert_eq!(extent(&dom, owner, tall), (0.0, 90.0));
    assert_eq!(extent(&dom, owner, after), (0.0, 5.0));
}

/// A block of lines after a short one still goes over the break: its lines fit, so the
/// columns are about half the content high. The lines get the whole height of the column and
/// not what is left below the short block, so they stand out of it
/// (`#11-in-flow-child-fragmentainer-ignores-position`), and the height of the search stays.
#[test]
fn lines_after_a_short_block_are_still_balanced() {
    let (mut dom, owner) = page(columns_of(2));
    add(&mut dom, owner, block(Some(16.0)));
    let lines = add(&mut dom, owner, lines_of(16.0));
    add_text(&mut dom, lines, &["1"; 20].join("\n"));
    lay_out(&mut dom);
    let (count, height) = first_segment(&dom, owner);
    assert_eq!(count, 2);
    assert_found(height, 168.0);
}

#[test]
fn spanner_starts_at_the_end_of_the_content() {
    let (mut dom, row) = page(ComputedStyle {
        display: Display::Flex,
        align_items: AlignItems::Center,
        ..block(None)
    });
    let owner = ComputedStyle {
        width: Dimension::Length(100.0),
        column_fill: ColumnFill::Auto,
        ..columns_of(2)
    };
    let owner = add(&mut dom, row, owner);
    let above = add_ten_blocks(&mut dom, owner);
    let spanner = add_spanner(&mut dom, owner);
    let below = add_ten_blocks(&mut dom, owner);
    lay_out(&mut dom);
    assert_eq!(heights_by_column(&dom, &above), [100.0, 100.0]);
    assert_eq!(heights_by_column(&dom, &below), [100.0, 100.0]);
    assert_eq!(extent(&dom, owner, spanner), (100.0, 120.0));
    assert_eq!(get_layout(&dom, owner).content.size.height, 220.0);
}

/// The rules between the columns get their length from the segment.
#[test]
fn balanced_container_is_as_high_as_its_content() {
    let (mut dom, owner) = page(ComputedStyle {
        column_rule_style: BorderStyle::Solid,
        column_rule_width: 1.0,
        ..columns_of(2)
    });
    let blocks = add_ten_blocks(&mut dom, owner);
    lay_out(&mut dom);
    assert_eq!(heights_by_column(&dom, &blocks), [100.0, 100.0]);
    assert_eq!(first_segment(&dom, owner), (2, 100.0));
    assert_eq!(get_layout(&dom, owner).content.size.height, 100.0);
}

/// The first column holds the padding of the block that is broken, and five of its blocks.
#[test]
fn broken_child_counts_with_its_padding() {
    let (mut dom, owner) = page(columns_of(2));
    let padded = padded(block(None), 10.0, 0.0);
    let padded = add(&mut dom, owner, padded);
    let blocks = add_ten_blocks(&mut dom, padded);
    let spanner = add_spanner(&mut dom, owner);
    lay_out(&mut dom);
    assert_eq!(heights_by_column(&dom, &blocks), [100.0, 100.0]);
    assert_eq!(extent(&dom, owner, blocks[4]).1, 110.0);
    assert_eq!(extent(&dom, owner, spanner).0, 110.0);
}

/// The grid adds the padding to the measured height and takes it away again, which rounds.
/// The columns are then filled up to the height that comes back.
#[test]
fn stretched_item_keeps_its_columns() {
    let (mut dom, grid) = page(ComputedStyle {
        display: Display::Grid,
        ..block(None)
    });
    let item = padded(columns_of(2), 14.2, 14.2);
    let item = add(&mut dom, grid, item);
    let blocks = add_ten_blocks(&mut dom, item);
    lay_out(&mut dom);
    assert_eq!(heights_by_column(&dom, &blocks), [100.0, 100.0]);
    let height = get_layout(&dom, item).content.size.height;
    assert!((height - 100.0).abs() < 0.001, "height {height}");
}

/// The flex container does not say where its first line ends, so the columns keep the height
/// at which the search ended (`#11-resumed-flex-grid-table-one-row-per-fragment`). It must
/// not be the 60 of what is known.
#[test]
fn column_with_a_broken_flex_container_keeps_the_height_of_the_search() {
    for wrapped in [false, true] {
        let (mut dom, owner) = page(columns_of(2));
        let parent = if wrapped {
            add(&mut dom, owner, block(None))
        } else {
            owner
        };
        add(&mut dom, parent, block(Some(40.0)));
        let flex = ComputedStyle {
            display: Display::Flex,
            flex_wrap: elidex_plugin::FlexWrap::Wrap,
            ..block(None)
        };
        let flex = add(&mut dom, parent, flex);
        for break_after in [BreakValue::Column, BreakValue::Auto] {
            let item = ComputedStyle {
                width: Dimension::Length(200.0),
                break_after,
                ..block(Some(30.0))
            };
            add(&mut dom, flex, item);
        }
        lay_out(&mut dom);
        assert_eq!(first_segment(&dom, owner), (2, 60.15625), "{wrapped}");
    }
}

/// The search ends at 75, where the first block fits because of the slack.
#[test]
fn columns_hold_content_that_the_search_fitted_with_the_slack() {
    let (mut dom, owner) = page(columns_of(2));
    add(&mut dom, owner, block(Some(75.01)));
    add(&mut dom, owner, block(Some(24.99)));
    lay_out(&mut dom);
    assert_eq!(first_segment(&dom, owner), (2, 75.01));
    assert_eq!(get_layout(&dom, owner).content.size.height, 75.01);
}

#[test]
fn content_that_fits_with_the_slack_does_not_go_beyond_the_maximum_height() {
    let (mut dom, owner) = page(ComputedStyle {
        max_height: Dimension::Length(100.0),
        ..columns_of(1)
    });
    add(&mut dom, owner, block(Some(50.0)));
    add(&mut dom, owner, block(Some(50.01)));
    lay_out(&mut dom);
    assert_eq!(first_segment(&dom, owner), (1, 100.0));
    assert_eq!(get_layout(&dom, owner).content.size.height, 100.0);
}

/// A page with ten blocks (`true`) or a spanner (`false`) for each part, in two columns. What it
/// has: the columns, the start and the height of each segment, the height of the blocks in each
/// column of the last segment, and the height of the container.
fn parts(style: ComputedStyle, parts: &[bool]) -> (Vec<(u32, f32, f32)>, Vec<f32>, f32) {
    let (mut dom, owner) = page(ComputedStyle {
        column_count: Some(2),
        ..style
    });
    let mut blocks = Vec::new();
    for &content in parts {
        if content {
            blocks = add_ten_blocks(&mut dom, owner);
        } else {
            add_spanner(&mut dom, owner);
        }
    }
    lay_out(&mut dom);
    let segments = dom
        .world()
        .get::<&elidex_plugin::MulticolInfo>(owner)
        .unwrap()
        .segments
        .clone();
    let height = get_layout(&dom, owner).content.size.height;
    (segments, heights_by_column(&dom, &blocks), height)
}

fn filled(height: f32) -> ComputedStyle {
    ComputedStyle {
        column_fill: ColumnFill::Auto,
        ..block(Some(height))
    }
}

/// CSS Multicol 1 §7.1: `column-fill` does not apply to the columns before a spanner.
#[test]
fn columns_before_a_spanner_are_balanced() {
    assert_eq!(
        parts(filled(300.0), &[true, false, true]),
        (
            vec![(2, 0.0, 100.0), (2, 120.0, 180.0)],
            vec![180.0, 20.0],
            300.0
        )
    );
    assert_eq!(
        parts(filled(400.0), &[true, false, true, false, true]),
        (
            vec![(2, 0.0, 100.0), (2, 120.0, 100.0), (2, 240.0, 160.0)],
            vec![160.0, 40.0],
            400.0
        )
    );
    // The spanner is the last child.
    assert_eq!(
        parts(filled(300.0), &[true, false]),
        (vec![(2, 0.0, 100.0)], vec![100.0, 100.0], 300.0)
    );
    // They are not higher than the container.
    assert_eq!(
        parts(filled(60.0), &[true, false]),
        (vec![(4, 0.0, 60.0)], vec![60.0, 60.0, 60.0, 20.0], 60.0)
    );
}

/// What does not fit there goes to more columns beside them (§8.2).
#[test]
fn columns_below_a_spanner_get_what_is_left() {
    let want = (
        vec![(2, 0.0, 100.0), (3, 120.0, 80.0)],
        vec![80.0, 80.0, 40.0],
        200.0,
    );
    let limited = ComputedStyle {
        max_height: Dimension::Length(200.0),
        ..block(None)
    };
    for style in [filled(200.0), block(Some(200.0)), limited] {
        assert_eq!(parts(style, &[true, false, true]), want);
    }
    assert_eq!(
        parts(filled(300.0), &[false, true]),
        (vec![(1, 20.0, 280.0)], vec![200.0], 300.0)
    );
}

/// The specification does not say what a line of columns without room does. elidex chose it: no
/// content in columns of no height.
#[test]
fn segment_without_room_is_balanced() {
    for height in [110.0, 120.0] {
        assert_eq!(
            parts(filled(height), &[true, false, true]),
            (
                vec![(2, 0.0, 100.0), (2, 120.0, 100.0)],
                vec![100.0, 100.0],
                height
            )
        );
    }
}

#[test]
fn columns_without_a_spanner_get_the_whole_height() {
    assert_eq!(
        parts(filled(150.0), &[true]),
        (vec![(2, 0.0, 150.0)], vec![140.0, 60.0], 150.0)
    );
}

/// CSS 2 §10.7: a minimum height larger than the maximum wins.
#[test]
fn columns_have_the_minimum_height_of_the_container() {
    let limits = |style| ComputedStyle {
        min_height: Dimension::Length(200.0),
        max_height: Dimension::Length(100.0),
        ..style
    };
    assert_eq!(
        parts(limits(filled(100.0)), &[true]),
        (vec![(1, 0.0, 200.0)], vec![200.0], 200.0)
    );
    assert_eq!(
        parts(limits(block(None)), &[true, false, true]),
        (
            vec![(2, 0.0, 100.0), (3, 120.0, 80.0)],
            vec![80.0, 80.0, 40.0],
            200.0
        )
    );
}

/// The column of a vertical table gives a horizontal cell its height, whatever its maximum is.
#[test]
fn columns_have_the_height_the_table_gives_the_cell() {
    let (mut dom, table) = page(ComputedStyle {
        display: Display::Table,
        writing_mode: WritingMode::VerticalRl,
        ..block(Some(200.0))
    });
    let row = ComputedStyle {
        display: Display::TableRow,
        writing_mode: WritingMode::VerticalRl,
        ..block(None)
    };
    let row = add(&mut dom, table, row);
    let cell = ComputedStyle {
        display: Display::TableCell,
        column_fill: ColumnFill::Auto,
        max_height: Dimension::Length(100.0),
        ..columns_of(2)
    };
    let cell = add(&mut dom, row, cell);
    let blocks = add_ten_blocks(&mut dom, cell);
    lay_out(&mut dom);
    assert_eq!(get_layout(&dom, cell).content.size.height, 200.0);
    assert_eq!(first_segment(&dom, cell), (1, 200.0));
    assert_eq!(heights_by_column(&dom, &blocks), [200.0]);
}
