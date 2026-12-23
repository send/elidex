//! The block size, the baseline and the breaks of a box do not depend on where the box is.
//!
//! The values are exact on purpose: a sum that passes through the box's position is rounded
//! at the size of that position, so any trace of it shows in the last bits.

use super::*;
use crate::{
    BlockContinuation, BreakToken, BreakTokenData, FragmentainerContext, FragmentationType,
};
use elidex_plugin::{Overflow, WritingMode};

/// Block starts at which `f32` has five different step sizes.
const STARTS: [f32; 5] = [0.0, 8.0, 1000.3, 8192.0, 8192.3];

pub(super) fn bfc_style() -> ComputedStyle {
    ComputedStyle {
        overflow_x: Overflow::Hidden,
        overflow_y: Overflow::Hidden,
        ..block_style()
    }
}

pub(super) fn append(dom: &mut EcsDom, parent: Entity, style: ComputedStyle) -> Entity {
    let child = dom.create_element_ownerless_fixture("div", Attributes::default());
    dom.append_child(parent, child);
    dom.world_mut().insert_one(child, style);
    child
}

pub(super) fn cleared_block(height: f32) -> ComputedStyle {
    ComputedStyle {
        clear: Clear::Both,
        height: Dimension::Length(f64::from(height)),
        ..block_style()
    }
}

fn content_height(dom: &EcsDom, entity: Entity) -> f32 {
    dom.world()
        .get::<&LayoutBox>(entity)
        .unwrap()
        .content
        .size
        .height
}

/// Lay out the tree `build` makes with its root at each of `starts`, and require the content
/// height of the box `build` returns second to be exactly `expected` at all of them.
#[track_caller]
fn assert_height_at(
    starts: &[f32],
    expected: f32,
    build: impl Fn(&mut EcsDom) -> (Entity, Entity),
) {
    let fonts = FontDatabase::new();
    let heights: Vec<(f32, f32)> = starts
        .iter()
        .map(|&start| {
            let mut dom = EcsDom::new();
            let (root, measured) = build(&mut dom);
            let input = LayoutInput {
                offset: Point::new(0.0, start),
                ..base_input(&fonts)
            };
            crate::layout_block_only(&mut dom, root, &input);
            (start, content_height(&dom, measured))
        })
        .collect();
    assert!(
        heights
            .iter()
            .all(|(_, height)| height.to_bits() == expected.to_bits()),
        "expected {expected:.8} at every start, got (start, height) {heights:.8?}"
    );
}

/// A parentless element with `style`.
pub(super) fn root(dom: &mut EcsDom, style: ComputedStyle) -> Entity {
    let root = dom.create_element_ownerless_fixture("div", Attributes::default());
    dom.world_mut().insert_one(root, style);
    root
}

#[test]
fn stacked_blocks() {
    assert_height_at(&STARTS, 120.7, |dom| {
        let root = root(dom, block_style());
        make_block_child(dom, root, 60.35);
        make_block_child(dom, root, 60.35);
        (root, root)
    });
}

#[test]
fn block_after_a_long_sibling() {
    assert_height_at(&STARTS, 1.9999, |dom| {
        let root = root(dom, block_style());
        make_block_child(dom, root, 8192.0);
        let inner = append(dom, root, block_style());
        make_block_child(dom, inner, 1.9999);
        (root, inner)
    });
}

#[test]
fn nested_blocks() {
    assert_height_at(&STARTS, 241.4, |dom| {
        let root = root(dom, block_style());
        for _ in 0..2 {
            let inner = append(dom, root, block_style());
            make_block_child(dom, inner, 60.35);
            make_block_child(dom, inner, 60.35);
        }
        (root, root)
    });
}

#[test]
fn collapsed_margins_between_blocks() {
    assert_height_at(&STARTS, 101.500_01, |dom| {
        let root = root(dom, bfc_style());
        for _ in 0..3 {
            append(
                dom,
                root,
                ComputedStyle {
                    height: Dimension::Length(20.1),
                    margin_top: Dimension::Length(10.3),
                    margin_bottom: Dimension::Length(10.3),
                    ..block_style()
                },
            );
        }
        (root, root)
    });
}

#[test]
fn float_in_its_formatting_context() {
    assert_height_at(&STARTS, 60.35, |dom| {
        let root = root(dom, bfc_style());
        make_float_child(dom, root, Float::Left, 50.0, 60.35);
        (root, root)
    });
}

#[test]
fn clearance() {
    assert_height_at(&STARTS, 80.45, |dom| {
        let root = root(dom, bfc_style());
        make_float_child(dom, root, Float::Left, 50.0, 60.35);
        append(dom, root, cleared_block(20.1));
        (root, root)
    });
}

/// The float belongs to the root's formatting context, and the box that holds it is 100.1px
/// below the root's start.
#[test]
fn clearance_below_the_start_of_the_formatting_context() {
    assert_height_at(&STARTS, 80.45, |dom| {
        let root = root(dom, bfc_style());
        make_block_child(dom, root, 100.1);
        let inner = append(dom, root, block_style());
        make_float_child(dom, inner, Float::Left, 50.0, 60.35);
        append(dom, inner, cleared_block(20.1));
        (root, inner)
    });
}

/// The outer formatting context starts at x 200. Its float ends 100px below its start, and
/// the box with a vertical writing mode has nothing to clear: it has its own formatting
/// context (CSS Writing Modes 4 §3.2), and x is not compared with y.
#[test]
fn clearance_does_not_compare_x_with_y() {
    let fonts = FontDatabase::new();
    let (mut dom, root) = make_dom_with_block_div(bfc_style());
    make_float_child(&mut dom, root, Float::Left, 10.0, 100.0);
    let vertical = ComputedStyle {
        writing_mode: WritingMode::VerticalLr,
        height: Dimension::Length(20.0),
        ..block_style()
    };
    let child = append(&mut dom, root, vertical.clone());
    let cleared = append(
        &mut dom,
        child,
        ComputedStyle {
            clear: Clear::Both,
            width: Dimension::Length(10.0),
            ..vertical
        },
    );
    let input = LayoutInput {
        offset: Point::new(200.0, 0.0),
        basis: crate::PercentageBasis::horizontal(elidex_plugin::CssSize::width_only(300.0)),
        containing: elidex_plugin::CssSize::width_only(300.0),
        ..base_input(&fonts)
    };
    crate::layout_block_only(&mut dom, root, &input);
    let content = |entity| dom.world().get::<&LayoutBox>(entity).unwrap().content;
    assert_eq!(
        (content(cleared).origin.x, content(child).size.width),
        (200.0, 10.0)
    );
}

/// 10.3 + 19.2 is rounded down in `f32`. A float beside a block of 19.2px must still end
/// where the block does, so what follows is past it.
fn float_beside_a_block(dom: &mut EcsDom, wrapped: bool) -> Entity {
    let root = root(dom, bfc_style());
    make_block_child(dom, root, 10.3);
    let parent = if wrapped {
        append(dom, root, block_style())
    } else {
        root
    };
    make_float_child(dom, parent, Float::Left, 50.0, 19.2);
    make_block_child(dom, parent, 19.2);
    root
}

#[test]
fn float_after_a_float_that_ends_with_the_block_beside_it() {
    let fonts = FontDatabase::new();
    for wrapped in [false, true] {
        let mut dom = EcsDom::new();
        let root = float_beside_a_block(&mut dom, wrapped);
        let float = make_float_child(&mut dom, root, Float::Left, 50.0, 1.0);
        crate::layout_block_only(&mut dom, root, &base_input(&fonts));
        let x = dom
            .world()
            .get::<&LayoutBox>(float)
            .unwrap()
            .content
            .origin
            .x;
        assert_eq!(x, 0.0, "wrapped: {wrapped}");
    }
}

/// The first child's margin collapses with its parent's unless the child has clearance.
#[test]
fn no_clearance_past_a_float_that_ends_with_the_block_beside_it() {
    let fonts = FontDatabase::new();
    for wrapped in [false, true] {
        let mut dom = EcsDom::new();
        let root = float_beside_a_block(&mut dom, wrapped);
        let outer = append(&mut dom, root, block_style());
        append(
            &mut dom,
            outer,
            ComputedStyle {
                margin_top: Dimension::Length(5.0),
                ..cleared_block(1.0)
            },
        );
        crate::layout_block_only(&mut dom, root, &base_input(&fonts));
        let margin = dom.world().get::<&LayoutBox>(outer).unwrap().margin.top;
        assert_eq!(margin, 5.0, "wrapped: {wrapped}");
    }
}

/// CSS 2 §10.6.7: the height grows to include a float that ends below the content edge, also
/// where that end is above the document's start.
#[test]
fn float_that_ends_above_the_document_start() {
    let build = |dom: &mut EcsDom| {
        let root = root(dom, bfc_style());
        make_float_child(dom, root, Float::Left, 50.0, 100.0);
        (root, root)
    };
    assert_height_at(&[-500.0, 0.0], 100.0, build);
}

#[test]
fn whole_pixels() {
    assert_height_at(&[-512.0, 0.0, 8.0, 1000.0, 8192.0], 175.0, |dom| {
        let root = root(dom, bfc_style());
        make_block_child(dom, root, 50.0);
        append(
            dom,
            root,
            ComputedStyle {
                height: Dimension::Length(30.0),
                margin_top: Dimension::Length(10.0),
                margin_bottom: Dimension::Length(20.0),
                ..block_style()
            },
        );
        make_float_child(dom, root, Float::Right, 50.0, 40.0);
        append(dom, root, cleared_block(25.0));
        (root, root)
    });
}

#[test]
fn baseline_of_the_first_child() {
    let fonts = FontDatabase::from_fixture(include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../core/elidex-render/tests/fixtures/digits.ttf"
    )));
    let baselines: Vec<(f32, f32, f32)> = STARTS
        .iter()
        .map(|&start| {
            let mut dom = EcsDom::new();
            let root = root(&mut dom, bfc_style());
            let child = append(
                &mut dom,
                root,
                ComputedStyle {
                    margin_top: Dimension::Length(10.3),
                    font_family: vec!["Elidex Test Digits".into()],
                    ..block_style()
                },
            );
            let text = dom.create_text_ownerless_fixture("1");
            dom.append_child(child, text);
            let input = LayoutInput {
                offset: Point::new(0.0, start),
                ..base_input(&fonts)
            };
            let baseline = crate::layout_block_only(&mut dom, root, &input)
                .layout_box
                .first_baseline
                .unwrap();
            let own = dom.world().get::<&LayoutBox>(child).unwrap().first_baseline;
            (start, baseline, 10.3 + own.unwrap())
        })
        .collect();
    assert!(
        baselines
            .iter()
            .all(|(_, actual, expected)| actual.to_bits() == expected.to_bits()),
        "expected the margin plus the child's baseline, got (start, actual, expected) \
         {baselines:.8?}"
    );
}

#[test]
fn stacked_blocks_in_vertical_writing_modes() {
    let fonts = FontDatabase::new();
    for writing_mode in [WritingMode::VerticalLr, WritingMode::VerticalRl] {
        let widths: Vec<(f32, f32)> = STARTS
            .iter()
            .map(|&start| {
                let style = ComputedStyle {
                    writing_mode,
                    ..block_style()
                };
                let (mut dom, root) = make_dom_with_block_div(style.clone());
                for _ in 0..2 {
                    append(
                        &mut dom,
                        root,
                        ComputedStyle {
                            width: Dimension::Length(60.35),
                            ..style.clone()
                        },
                    );
                }
                let input = LayoutInput {
                    offset: Point::new(start, 0.0),
                    ..base_input(&fonts)
                };
                let layout_box = crate::layout_block_only(&mut dom, root, &input).layout_box;
                (start, layout_box.content.size.width)
            })
            .collect();
        assert!(
            widths
                .iter()
                .all(|(_, width)| width.to_bits() == 120.7_f32.to_bits()),
            "{writing_mode:?}: expected 120.7 at every start, got (start, width) {widths:.8?}"
        );
    }
}

/// Break `count` blocks of 60.35px between fragmentainers of 120.7px, and return where each
/// fragment ends: the consumed block size and the child the next fragment starts with.
fn breaks_at(start: f32, count: usize) -> Vec<(f32, usize)> {
    let fonts = FontDatabase::new();
    let (mut dom, root) = make_dom_with_block_div(block_style());
    for _ in 0..count {
        make_block_child(&mut dom, root, 60.35);
    }
    let fragmentainer = FragmentainerContext {
        available_block_size: 120.7,
        fragmentation_type: FragmentationType::Page,
    };
    let mut token: Option<BreakToken> = None;
    let mut breaks = Vec::new();
    // One more fragment than children, so a wrong break cannot loop.
    for _ in 0..=count {
        let input = LayoutInput {
            offset: Point::new(0.0, start),
            fragmentainer: Some(&fragmentainer),
            break_token: token.as_ref(),
            ..base_input(&fonts)
        };
        token = crate::layout_block_only(&mut dom, root, &input).break_token;
        let Some(token) = &token else { return breaks };
        let Some(BreakTokenData::Block {
            child_index,
            continuation: BlockContinuation::ChildBoundary,
        }) = &token.mode_data
        else {
            panic!("expected a break between children, got {token:?}");
        };
        breaks.push((token.consumed_block_size, *child_index));
    }
    panic!("the content never ends: {breaks:?}");
}

#[test]
fn blocks_that_exactly_fill_the_fragmentainer_do_not_break() {
    for start in STARTS {
        assert_eq!(breaks_at(start, 2), [], "start {start}");
    }
}

#[test]
fn resumed_fragments_break_at_the_same_children() {
    for start in STARTS {
        assert_eq!(breaks_at(start, 4), [(120.7, 2)], "start {start}");
    }
}
