//! Which column breaks a multi-column container makes between its blocks, and how many.

use super::support::{add, block, columns, container, lay_out, lines, origin, text, LINE};
use super::*;
use elidex_plugin::{BreakValue, WhiteSpace};

const HORIZONTAL: WritingMode = WritingMode::HorizontalTb;

fn sized(height: f32) -> ComputedStyle {
    block(HORIZONTAL, Some(height))
}

/// A block with a forced column break before it.
fn breaking(height: f32) -> ComputedStyle {
    ComputedStyle {
        break_before: BreakValue::Column,
        ..sized(height)
    }
}

/// Keep two 2px columns in the 4px test container for break and line wrapping checks.
fn gapless(dom: &mut EcsDom) -> Entity {
    let owner = container(dom, HORIZONTAL);
    dom.world_mut()
        .get::<&mut ComputedStyle>(owner)
        .unwrap()
        .column_gap = elidex_plugin::Gap::Value(Dimension::ZERO);
    owner
}

/// A container with `column-fill: auto` and columns of this height.
fn filled(dom: &mut EcsDom, height: f32) -> Entity {
    let owner = gapless(dom);
    let mut style = dom.world_mut().get::<&mut ComputedStyle>(owner).unwrap();
    style.column_fill = ColumnFill::Auto;
    style.height = Dimension::Length(f64::from(height));
    drop(style);
    owner
}

fn column_count(dom: &EcsDom, owner: Entity) -> u32 {
    columns(dom, owner).iter().map(|segment| segment.0).sum()
}

/// The start of column `index`.
fn column(index: u8) -> Point {
    Point::new(2.0 * f32::from(index), 0.0)
}

// --- Forced break before a block ---

// CSS Multicol 1 §3.4 (11): the width floors at zero, but the normal gap
// still advances the second column by 1em, beyond the 4px container.
#[test]
fn forced_break_with_a_normal_gap_wider_than_the_container() {
    let mut dom = EcsDom::new();
    let owner = container(&mut dom, HORIZONTAL);
    let first = add(&mut dom, Some(owner), sized(10.0));
    let second = add(&mut dom, Some(owner), breaking(10.0));
    lay_out(&mut dom, owner);
    assert_eq!(column_count(&dom, owner), 2);
    let info = dom.world().get::<&MulticolInfo>(owner).unwrap();
    assert_eq!(info.column_width, 0.0);
    assert_eq!(info.column_gap, 16.0);
    assert_eq!(origin(&dom, first), Some(Point::new(0.0, 0.0)));
    assert_eq!(origin(&dom, second), Some(Point::new(16.0, 0.0)));
}

#[test]
fn forced_break_before_the_second_block_is_taken_once() {
    let mut dom = EcsDom::new();
    let owner = gapless(&mut dom);
    let first = add(&mut dom, Some(owner), sized(10.0));
    let second = add(&mut dom, Some(owner), breaking(10.0));
    lay_out(&mut dom, owner);
    assert_eq!(column_count(&dom, owner), 2);
    assert_eq!(origin(&dom, first), Some(column(0)));
    assert_eq!(origin(&dom, second), Some(column(1)));
}

#[test]
fn each_of_three_blocks_with_forced_breaks_has_its_own_column() {
    for fill in [ColumnFill::Balance, ColumnFill::Auto] {
        let mut dom = EcsDom::new();
        let owner = filled(&mut dom, 40.0);
        dom.world()
            .get::<&mut ComputedStyle>(owner)
            .unwrap()
            .column_fill = fill;
        let first = add(&mut dom, Some(owner), sized(10.0));
        let second = add(&mut dom, Some(owner), breaking(10.0));
        let third = add(&mut dom, Some(owner), breaking(10.0));
        lay_out(&mut dom, owner);
        assert_eq!(column_count(&dom, owner), 3, "{fill:?}");
        assert_eq!(origin(&dom, first), Some(column(0)), "{fill:?}");
        assert_eq!(origin(&dom, second), Some(column(1)), "{fill:?}");
        assert_eq!(origin(&dom, third), Some(column(2)), "{fill:?}");
    }
}

/// The overflow of the first block ends the column at the point of the forced break.
/// White space between the blocks has no line, so it is no content between the two breaks.
#[test]
fn forced_break_where_an_overflow_already_broke_adds_no_column() {
    for white_space in [false, true] {
        let mut dom = EcsDom::new();
        let owner = filled(&mut dom, 10.0);
        let first = add(&mut dom, Some(owner), sized(50.0));
        if white_space {
            text(&mut dom, owner, "\n  ");
        }
        let second = add(&mut dom, Some(owner), breaking(5.0));
        lay_out(&mut dom, owner);
        assert_eq!(column_count(&dom, owner), 2, "white space: {white_space}");
        assert_eq!(origin(&dom, first), Some(column(0)));
        assert_eq!(origin(&dom, second), Some(column(1)));
    }
}

#[test]
fn forced_breaks_after_and_before_the_same_point_make_one_break() {
    let mut dom = EcsDom::new();
    let owner = filled(&mut dom, 40.0);
    let style = ComputedStyle {
        break_after: BreakValue::Column,
        ..sized(10.0)
    };
    add(&mut dom, Some(owner), style);
    let second = add(&mut dom, Some(owner), breaking(10.0));
    lay_out(&mut dom, owner);
    assert_eq!(column_count(&dom, owner), 2);
    assert_eq!(origin(&dom, second), Some(column(1)));
}

#[test]
fn forced_break_inside_a_nested_block_is_taken_once() {
    let mut dom = EcsDom::new();
    let owner = filled(&mut dom, 40.0);
    let nested = add(&mut dom, Some(owner), block(HORIZONTAL, None));
    add(&mut dom, Some(nested), sized(10.0));
    let second = add(&mut dom, Some(nested), breaking(10.0));
    lay_out(&mut dom, owner);
    assert_eq!(column_count(&dom, owner), 2);
    assert_eq!(origin(&dom, second), Some(column(1)));
}

/// The break is made inside the nested block, which leaves an empty fragment of it in the
/// first column. CSS Fragmentation L3 §3.1.1 propagates the value to the nested block instead.
#[test]
fn forced_break_before_the_first_child_of_a_second_block_is_taken_once() {
    let mut dom = EcsDom::new();
    let owner = filled(&mut dom, 40.0);
    let first = add(&mut dom, Some(owner), sized(10.0));
    let nested = add(&mut dom, Some(owner), block(HORIZONTAL, None));
    let inner = add(&mut dom, Some(nested), breaking(10.0));
    lay_out(&mut dom, owner);
    assert_eq!(column_count(&dom, owner), 2);
    assert_eq!(origin(&dom, first), Some(column(0)));
    assert_eq!(origin(&dom, inner), Some(column(1)));
}

#[test]
fn forced_break_after_an_inline_run_is_taken_once() {
    let mut dom = EcsDom::new();
    let owner = filled(&mut dom, 40.0);
    let run = text(&mut dom, owner, "A");
    let after = add(&mut dom, Some(owner), breaking(10.0));
    lay_out(&mut dom, owner);
    assert_eq!(column_count(&dom, owner), 2);
    assert_eq!(lines(&dom, run), [("A".to_string(), 0.0, 0.0)]);
    assert_eq!(origin(&dom, after), Some(column(1)));
}

/// The break that ended the first column is inside the run, not before the block.
#[test]
fn forced_break_after_a_run_that_was_itself_broken_is_still_taken() {
    let mut dom = EcsDom::new();
    let owner = filled(&mut dom, LINE);
    {
        let mut style = dom.world_mut().get::<&mut ComputedStyle>(owner).unwrap();
        style.orphans = 1;
        style.widows = 1;
    }
    text(&mut dom, owner, "A B");
    let after = add(&mut dom, Some(owner), breaking(10.0));
    lay_out(&mut dom, owner);
    assert_eq!(column_count(&dom, owner), 3);
    assert_eq!(origin(&dom, after), Some(column(2)));
}

// --- Overflow of the last block ---

#[test]
fn last_block_that_overflows_makes_no_column_after_it() {
    let mut dom = EcsDom::new();
    let owner = filled(&mut dom, 10.0);
    let child = add(&mut dom, Some(owner), sized(50.0));
    lay_out(&mut dom, owner);
    assert_eq!(column_count(&dom, owner), 1);
    assert_eq!(origin(&dom, child), Some(column(0)));
}

#[test]
fn box_that_overflows_nested_blocks_stays_in_its_column() {
    let mut dom = EcsDom::new();
    let owner = container(&mut dom, HORIZONTAL);
    let outer = add(&mut dom, Some(owner), sized(10.0));
    let middle = add(&mut dom, Some(outer), block(HORIZONTAL, None));
    let inner = add(&mut dom, Some(middle), sized(50.0));
    lay_out(&mut dom, owner);
    assert_eq!(column_count(&dom, owner), 1);
    for entity in [outer, middle, inner] {
        assert_eq!(origin(&dom, entity), Some(column(0)));
    }
}

#[test]
fn overflow_before_only_hidden_and_positioned_siblings_makes_no_column() {
    let mut dom = EcsDom::new();
    let owner = container(&mut dom, HORIZONTAL);
    let outer = ComputedStyle {
        position: Position::Relative,
        ..sized(10.0)
    };
    let outer = add(&mut dom, Some(owner), outer);
    let inner = add(&mut dom, Some(outer), sized(50.0));
    let hidden = ComputedStyle {
        display: Display::None,
        ..sized(5.0)
    };
    add(&mut dom, Some(outer), hidden);
    let positioned = ComputedStyle {
        position: Position::Absolute,
        ..sized(5.0)
    };
    let positioned = add(&mut dom, Some(outer), positioned);
    lay_out(&mut dom, owner);
    assert_eq!(column_count(&dom, owner), 1);
    assert_eq!(origin(&dom, inner), Some(column(0)));
    // The static position is after the box that overflows.
    assert_eq!(origin(&dom, positioned), Some(Point::new(0.0, 50.0)));
}

/// White space that collapses away makes no box, so there is nothing to break before.
#[test]
fn overflow_before_only_collapsed_white_space_makes_no_column() {
    for (white_space, expected) in [
        (WhiteSpace::Normal, 1),
        (WhiteSpace::NoWrap, 1),
        (WhiteSpace::PreLine, 2),
        (WhiteSpace::Pre, 2),
        (WhiteSpace::PreWrap, 2),
    ] {
        let mut dom = EcsDom::new();
        let owner = filled(&mut dom, 10.0);
        dom.world_mut()
            .get::<&mut ComputedStyle>(owner)
            .unwrap()
            .white_space = white_space;
        text(&mut dom, owner, "\n  ");
        let child = add(&mut dom, Some(owner), sized(50.0));
        text(&mut dom, owner, "\n  ");
        lay_out(&mut dom, owner);
        if expected == 1 {
            assert_eq!(origin(&dom, child), Some(column(0)));
        }
        assert_eq!(
            column_count(&dom, owner) == 1,
            expected == 1,
            "{white_space:?}"
        );
    }
}

/// An inline box after the overflow is content where it makes a line box (CSS 2 §9.4.2).
/// Mistake this catches: reading the text in the box with the container's `white-space`.
#[test]
fn overflow_before_an_inline_box_breaks_only_if_the_box_makes_a_line() {
    type Edit = fn(&mut ComputedStyle);
    let padded: Edit = |s| s.padding.top = Dimension::Length(1.0);
    let percentage: Edit = |s| s.padding.top = Dimension::Percentage(10.0);
    let pre: Edit = |s| s.white_space = WhiteSpace::Pre;
    let normal: Edit = |_| {};
    for (container_space, edit, content, expected) in [
        (WhiteSpace::Normal, padded, "", 2),
        (WhiteSpace::Normal, padded, " ", 2),
        (WhiteSpace::Normal, percentage, "", 2),
        (WhiteSpace::Normal, normal, "", 1),
        (WhiteSpace::Normal, normal, " ", 1),
        (WhiteSpace::Normal, normal, "1", 2),
        (WhiteSpace::Normal, pre, " ", 2),
        (WhiteSpace::Pre, normal, " ", 1),
    ] {
        let mut dom = EcsDom::new();
        let owner = filled(&mut dom, 10.0);
        dom.world_mut()
            .get::<&mut ComputedStyle>(owner)
            .unwrap()
            .white_space = container_space;
        add(&mut dom, Some(owner), sized(50.0));
        let mut style = ComputedStyle {
            display: Display::Inline,
            ..block(HORIZONTAL, None)
        };
        edit(&mut style);
        let inline = add(&mut dom, Some(owner), style);
        text(&mut dom, inline, content);
        lay_out(&mut dom, owner);
        assert_eq!(
            column_count(&dom, owner),
            expected,
            "{container_space:?} {content:?}"
        );
    }
}

/// A run whose last line has only an inline box with an edge, then a block of 5px.
fn text_then_empty_box(edge: f64) -> (EcsDom, Entity, Entity) {
    let mut dom = EcsDom::new();
    let owner = filled(&mut dom, LINE);
    {
        let mut style = dom.world_mut().get::<&mut ComputedStyle>(owner).unwrap();
        style.white_space = WhiteSpace::Pre;
        style.orphans = 1;
        style.widows = 1;
    }
    text(&mut dom, owner, "1\n");
    let mut style = ComputedStyle {
        display: Display::Inline,
        ..block(HORIZONTAL, None)
    };
    style.padding.left = Dimension::Length(edge);
    add(&mut dom, Some(owner), style);
    let after = add(&mut dom, Some(owner), sized(5.0));
    (dom, owner, after)
}

#[test]
fn column_break_before_the_line_of_an_empty_inline_box() {
    let (mut dom, owner, after) = text_then_empty_box(1.0);
    lay_out(&mut dom, owner);
    assert_eq!(column_count(&dom, owner), 2);
    // The line is made once, at the start of the second column.
    assert_eq!(origin(&dom, after), Some(Point::new(2.0, LINE)));
    let (mut dom, owner, after) = text_then_empty_box(0.0);
    lay_out(&mut dom, owner);
    assert_eq!(column_count(&dom, owner), 1);
    assert_eq!(origin(&dom, after), Some(Point::new(0.0, LINE)));
}

/// The text of a generated box and its edge come from one element, and the line that only the
/// edge makes is still laid out once, in the column after the break.
#[test]
fn column_break_before_the_line_of_a_generated_box() {
    for preserved in [true, false] {
        for content in ["", " "] {
            let mut dom = EcsDom::new();
            let owner = filled(&mut dom, LINE);
            {
                let mut style = dom.world_mut().get::<&mut ComputedStyle>(owner).unwrap();
                style.orphans = 1;
                style.widows = 1;
            }
            let inline = ComputedStyle {
                display: Display::Inline,
                ..block(HORIZONTAL, None)
            };
            if preserved {
                let mut pre = inline.clone();
                pre.white_space = WhiteSpace::Pre;
                let pre = add(&mut dom, Some(owner), pre);
                text(&mut dom, pre, "1\n");
            } else {
                text(&mut dom, owner, "1");
                let br = elem(&mut dom, "br");
                dom.append_child(owner, br);
                dom.world_mut().insert_one(br, inline.clone()).unwrap();
            }
            let mut style = inline;
            style.padding.left = Dimension::Length(1.0);
            let pseudo = add(&mut dom, Some(owner), style);
            dom.mark_pseudo_element(pseudo, owner, elidex_ecs::PseudoElementMarker::After);
            dom.world_mut()
                .insert_one(pseudo, elidex_ecs::TextContent(content.into()))
                .unwrap();
            let after = add(&mut dom, Some(owner), sized(5.0));
            lay_out(&mut dom, owner);
            let case = format!("preserved {preserved}, {content:?}");
            assert_eq!(column_count(&dom, owner), 2, "{case}");
            assert_eq!(origin(&dom, after), Some(Point::new(2.0, LINE)), "{case}");
        }
    }
}

/// An overflowing block, then an inline box around a block 5px high: the number of columns,
/// and whether the inner block has a box.
fn overflow_then_block_in_inline(edge: f64) -> (u32, bool) {
    let mut dom = EcsDom::new();
    let owner = filled(&mut dom, 10.0);
    add(&mut dom, Some(owner), sized(50.0));
    let mut style = ComputedStyle {
        display: Display::Inline,
        ..block(HORIZONTAL, None)
    };
    style.padding.left = Dimension::Length(edge);
    let inline = add(&mut dom, Some(owner), style);
    let inner = add(&mut dom, Some(inline), sized(5.0));
    lay_out(&mut dom, owner);
    (column_count(&dom, owner), origin(&dom, inner).is_some())
}

/// Layout makes nothing of such a block yet (CSS 2 §9.2.1.1), so a column for it is empty.
#[test]
fn block_in_an_inline_box_after_an_overflow_has_no_box_yet() {
    assert!(!overflow_then_block_in_inline(0.0).1);
    assert!(!overflow_then_block_in_inline(1.0).1);
}

/// The inline box makes its line only with an edge. The work on blocks in inline boxes
/// changes the first value.
#[test]
fn overflow_before_an_inline_box_around_a_block_breaks_only_with_an_edge_yet() {
    assert_eq!(overflow_then_block_in_inline(0.0).0, 1);
    assert_eq!(overflow_then_block_in_inline(1.0).0, 2);
}

#[test]
fn column_break_after_the_line_of_an_empty_inline_box() {
    for (edge, expected) in [(1.0, column(1)), (0.0, Point::new(0.0, 5.0))] {
        let mut dom = EcsDom::new();
        let owner = filled(&mut dom, 5.0 + LINE);
        add(&mut dom, Some(owner), sized(5.0));
        let mut style = ComputedStyle {
            display: Display::Inline,
            ..block(HORIZONTAL, None)
        };
        style.padding.left = Dimension::Length(edge);
        add(&mut dom, Some(owner), style);
        let after = add(&mut dom, Some(owner), sized(5.0));
        lay_out(&mut dom, owner);
        assert_eq!(origin(&dom, after), Some(expected));
    }
}

#[test]
fn overflow_before_a_block_still_breaks() {
    let mut dom = EcsDom::new();
    let owner = filled(&mut dom, 10.0);
    add(&mut dom, Some(owner), sized(50.0));
    let second = add(&mut dom, Some(owner), sized(5.0));
    lay_out(&mut dom, owner);
    assert_eq!(column_count(&dom, owner), 2);
    assert_eq!(origin(&dom, second), Some(column(1)));
}
