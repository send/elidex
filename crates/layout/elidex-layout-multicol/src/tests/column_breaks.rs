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

/// A container with `column-fill: auto` and columns of this height.
fn filled(dom: &mut EcsDom, height: f32) -> Entity {
    let owner = container(dom, HORIZONTAL);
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

#[test]
fn forced_break_before_the_second_block_is_taken_once() {
    let mut dom = EcsDom::new();
    let owner = container(&mut dom, HORIZONTAL);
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
