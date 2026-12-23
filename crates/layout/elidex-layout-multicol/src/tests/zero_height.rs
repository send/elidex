//! A balanced container whose content is 0 high still ends with a definitive layout.

use super::support::{add, block, columns, container, lay_out, lines, origin, text};
use super::*;

/// The lines of one word in a 0-high block, alone or before a 10px sibling.
fn word_lines(writing_mode: WritingMode, sibling: bool) -> Vec<(String, f32, f32)> {
    let mut dom = EcsDom::new();
    let owner = container(&mut dom, writing_mode);
    let child = add(&mut dom, Some(owner), block(writing_mode, Some(0.0)));
    let node = text(&mut dom, child, "A");
    if sibling {
        add(&mut dom, Some(owner), block(writing_mode, Some(10.0)));
    }
    lay_out(&mut dom, owner);
    lines(&dom, node)
}

#[test]
fn text_of_a_zero_height_block_has_its_lines() {
    let expected = word_lines(WritingMode::HorizontalTb, true);
    assert_eq!(expected.len(), 1, "the comparison case has its line");
    assert_eq!(word_lines(WritingMode::HorizontalTb, false), expected);
}

#[test]
fn text_of_a_zero_width_block_has_its_lines_in_vertical_modes() {
    for writing_mode in [WritingMode::VerticalRl, WritingMode::VerticalLr] {
        let expected = word_lines(writing_mode, true);
        assert_eq!(expected.len(), 1, "the comparison case has its line");
        assert_eq!(word_lines(writing_mode, false), expected);
    }
}

#[test]
fn every_line_that_overflows_a_zero_height_block_is_kept() {
    let mut dom = EcsDom::new();
    let owner = container(&mut dom, WritingMode::HorizontalTb);
    let child = add(
        &mut dom,
        Some(owner),
        block(WritingMode::HorizontalTb, Some(0.0)),
    );
    let node = text(&mut dom, child, "A B C D E F G H");
    lay_out(&mut dom, owner);
    let words: Vec<String> = lines(&dom, node).into_iter().map(|line| line.0).collect();
    assert_eq!(words, ["A", "B", "C", "D", "E", "F", "G", "H"]);
}

#[test]
fn box_that_overflows_a_zero_height_block_is_at_the_start_of_the_first_column() {
    let mut dom = EcsDom::new();
    let horizontal = WritingMode::HorizontalTb;
    let owner = container(&mut dom, horizontal);
    let child = add(&mut dom, Some(owner), block(horizontal, Some(0.0)));
    let inner = add(&mut dom, Some(child), block(horizontal, Some(50.0)));
    lay_out(&mut dom, owner);
    assert_eq!(origin(&dom, inner), Some(Point::ZERO));
}

#[test]
fn positioned_descendant_of_a_zero_height_block_is_laid_out() {
    let mut dom = EcsDom::new();
    let horizontal = WritingMode::HorizontalTb;
    let owner = container(&mut dom, horizontal);
    let child = add(
        &mut dom,
        Some(owner),
        ComputedStyle {
            position: Position::Relative,
            ..block(horizontal, Some(0.0))
        },
    );
    let inner = add(
        &mut dom,
        Some(child),
        ComputedStyle {
            position: Position::Absolute,
            top: Dimension::Length(5.0),
            left: Dimension::Length(1.0),
            ..block(horizontal, Some(20.0))
        },
    );
    lay_out(&mut dom, owner);
    assert_eq!(origin(&dom, inner), Some(Point::new(1.0, 5.0)));
}

#[test]
fn empty_children_keep_a_zero_height_and_one_column_at_most() {
    let mut dom = EcsDom::new();
    let horizontal = WritingMode::HorizontalTb;
    let owner = container(&mut dom, horizontal);
    for block_size in [Some(0.0), None, Some(0.0)] {
        add(&mut dom, Some(owner), block(horizontal, block_size));
    }
    lay_out(&mut dom, owner);
    let layout = dom.world().get::<&LayoutBox>(owner).unwrap().clone();
    assert_eq!(layout.content.size.height, 0.0);
    let segments = columns(&dom, owner);
    assert!(segments.iter().map(|segment| segment.0).sum::<u32>() <= 1);
    assert!(segments.iter().all(|segment| segment.2 == 0.0));
}
