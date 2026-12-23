//! A block container whose `writing-mode` is not that of its parent box establishes an
//! independent block formatting context (CSS Writing Modes 4 §3.2).

use super::position_independence::{append, bfc_style};
use super::*;
use elidex_plugin::WritingMode::{self, HorizontalTb, VerticalLr, VerticalRl};

fn block_in(writing_mode: WritingMode) -> ComputedStyle {
    ComputedStyle {
        writing_mode,
        ..block_style()
    }
}

/// A 30px square with margins of 5px and this `float`.
fn square(writing_mode: WritingMode, float: Float) -> ComputedStyle {
    let margin = Dimension::Length(5.0);
    ComputedStyle {
        float,
        width: Dimension::Length(30.0),
        height: Dimension::Length(30.0),
        margin_top: margin.clone(),
        margin_right: margin.clone(),
        margin_bottom: margin.clone(),
        margin_left: margin,
        ..block_in(writing_mode)
    }
}

/// Lay out a square in a box of writing mode `child`, in a box of writing mode `parent`, in
/// a horizontal root. With `contents`, an element of that writing mode and `display:
/// contents` is between the last two. Returns the box of writing mode `child`.
fn layout_square_in(
    parent: WritingMode,
    contents: Option<WritingMode>,
    child: WritingMode,
    float: Float,
) -> LayoutBox {
    let fonts = FontDatabase::new();
    let (mut dom, root) = make_dom_with_block_div(block_style());
    let mut ancestor = append(&mut dom, root, block_in(parent));
    if let Some(mode) = contents {
        ancestor = append(
            &mut dom,
            ancestor,
            ComputedStyle {
                display: Display::Contents,
                ..block_in(mode)
            },
        );
    }
    let measured = append(&mut dom, ancestor, block_in(child));
    append(&mut dom, measured, square(child, float));
    crate::layout_block_only(&mut dom, root, &base_input(&fonts));
    let layout_box = dom.world().get::<&LayoutBox>(measured).unwrap();
    LayoutBox::clone(&layout_box)
}

/// The block size of `layout_box`, and its margins at the block start and end.
fn block_axis(layout_box: &LayoutBox, mode: WritingMode) -> (f32, [f32; 2]) {
    let LayoutBox {
        content, margin, ..
    } = layout_box;
    match mode {
        HorizontalTb => (content.size.height, [margin.top, margin.bottom]),
        VerticalRl => (content.size.width, [margin.right, margin.left]),
        _ => (content.size.width, [margin.left, margin.right]),
    }
}

/// (parent box, element with `display: contents` below it, child), and whether the child has
/// another writing mode than the parent box.
const CASES: [(WritingMode, Option<WritingMode>, WritingMode, bool); 10] = [
    (HorizontalTb, None, HorizontalTb, false),
    (VerticalLr, None, VerticalLr, false),
    (VerticalRl, None, VerticalRl, false),
    (HorizontalTb, None, VerticalLr, true),
    (VerticalRl, None, HorizontalTb, true),
    (VerticalLr, None, VerticalRl, true),
    (VerticalRl, None, VerticalLr, true),
    (HorizontalTb, Some(VerticalLr), HorizontalTb, false),
    (HorizontalTb, Some(VerticalLr), VerticalLr, true),
    (VerticalLr, Some(VerticalRl), VerticalLr, false),
];

/// CSS 2 §10.6.7: a formatting context root grows to include its floats.
#[test]
fn includes_its_floats() {
    for (parent, contents, child, independent) in CASES {
        let layout_box = layout_square_in(parent, contents, child, Float::Left);
        assert_eq!(
            block_axis(&layout_box, child).0,
            if independent { 40.0 } else { 0.0 },
            "{child:?} in {contents:?} in {parent:?}"
        );
    }
}

/// CSS 2 §8.3.1: the margins of a formatting context root do not collapse with those of its
/// in-flow children.
#[test]
fn keeps_the_margins_of_its_children_inside() {
    for (parent, contents, child, independent) in CASES {
        let layout_box = layout_square_in(parent, contents, child, Float::None);
        let (size, margins) = block_axis(&layout_box, child);
        let case = format!("{child:?} in {contents:?} in {parent:?}");
        if independent {
            assert_eq!((size, margins), (40.0, [0.0, 0.0]), "{case}");
        } else {
            assert_eq!(margins, [5.0, 5.0], "{case}");
        }
    }
}

/// After a float, the box goes where any other formatting context root goes.
#[test]
fn is_placed_after_a_float_like_another_formatting_context() {
    let fonts = FontDatabase::new();
    let place = |style: ComputedStyle| {
        let (mut dom, root) = make_dom_with_block_div(bfc_style());
        make_float_child(&mut dom, root, Float::Left, 50.0, 60.0);
        let child = append(
            &mut dom,
            root,
            ComputedStyle {
                width: Dimension::Length(100.0),
                height: Dimension::Length(20.0),
                ..style
            },
        );
        append(&mut dom, child, block_style());
        crate::layout_block_only(&mut dom, root, &base_input(&fonts));
        let content = dom.world().get::<&LayoutBox>(child).unwrap().content;
        content
    };
    assert_eq!(place(block_in(VerticalLr)), place(bfc_style()));
}
