//! `inline_geometry` asked directly: which boxes solve the equation of CSS 2 §10.3.3, and what
//! space they solve it in. The layouts of each formatter are in `elidex-layout`.

use elidex_plugin::{CssSize, WritingMode};

use super::*;
use crate::{ItemContext, LayoutInput, PercentageBasis};
use Dimension::{Auto, Length};

const LTR: WritingModeContext = WritingModeContext {
    writing_mode: WritingMode::HorizontalTb,
    direction: Direction::Ltr,
};
const VERTICAL: WritingModeContext = WritingModeContext {
    writing_mode: WritingMode::VerticalLr,
    direction: Direction::Ltr,
};

/// A containing block 1200px wide and `height` high.
fn in_block(
    fonts: &FontDatabase,
    height: Option<f32>,
    flow: WritingModeContext,
) -> LayoutInput<'_> {
    let containing = CssSize {
        width: 1200.0,
        height,
    };
    LayoutInput {
        basis: PercentageBasis::from_size(containing, flow),
        containing,
        ..base_input(fonts)
    }
}

/// 800px wide with `auto` margins at both sides.
fn centred() -> ComputedStyle {
    ComputedStyle {
        width: Length(800.0),
        margin_left: Auto,
        margin_right: Auto,
        ..block_style()
    }
}

/// `[size, left, right]`.
fn horizontal(style: &ComputedStyle, input: &LayoutInput<'_>, solved: Option<f32>) -> [f32; 3] {
    let InlineGeometry { size, margin, .. } = inline_geometry(style, input, 0.0, solved);
    [size, margin.left, margin.right]
}

/// `[size, top, bottom]`.
fn vertical(style: &ComputedStyle, input: &LayoutInput<'_>) -> [f32; 3] {
    let InlineGeometry { size, margin, .. } = inline_geometry(style, input, 0.0, None);
    [size, margin.top, margin.bottom]
}

#[test]
fn only_a_block_level_box_in_normal_flow_takes_the_free_space() {
    let fonts = FontDatabase::new();
    let input = in_block(&fonts, None, LTR);
    assert_eq!(horizontal(&centred(), &input, None), [800.0, 200.0, 200.0]);

    let inline_level = ComputedStyle {
        display: Display::InlineFlex,
        ..centred()
    };
    assert_eq!(horizontal(&inline_level, &input, None), [800.0, 0.0, 0.0]);
    for item_context in [ItemContext::Independent, ItemContext::TableCell] {
        let input = LayoutInput {
            item_context,
            ..input
        };
        assert_eq!(horizontal(&centred(), &input, None), [800.0, 0.0, 0.0]);
    }
}

/// The one kind of box whose `auto` size fills the space: block-level, in normal flow, along the
/// inline axis of its containing block, with a margin of its own.
#[test]
fn the_answer_says_whether_the_box_is_in_block_flow() {
    let fonts = FontDatabase::new();
    let in_block_flow = |style: &ComputedStyle, input: &LayoutInput<'_>| {
        inline_geometry(style, input, 0.0, None).in_block_flow
    };
    let block = block_style();
    let vertical_block = ComputedStyle {
        writing_mode: WritingMode::VerticalRl,
        ..block_style()
    };
    let inline_level = ComputedStyle {
        display: Display::InlineFlex,
        ..block_style()
    };
    let horizontal = in_block(&fonts, Some(900.0), LTR);
    let vertical = in_block(&fonts, Some(900.0), VERTICAL);
    assert!(in_block_flow(&block, &horizontal));
    assert!(in_block_flow(&centred(), &horizontal));
    assert!(in_block_flow(&vertical_block, &vertical));
    assert!(!in_block_flow(&block, &vertical));
    assert!(!in_block_flow(&vertical_block, &horizontal));
    assert!(!in_block_flow(&inline_level, &horizontal));
    for item_context in [ItemContext::Independent, ItemContext::TableCell] {
        let input = LayoutInput {
            item_context,
            ..horizontal
        };
        assert!(!in_block_flow(&block, &input));
    }
    let mut assigned = horizontal;
    assigned.assigned.content.width = Some(600.0);
    assigned.assigned.margin.left = Some(0.0);
    assert!(in_block_flow(&block, &assigned));
    assigned.assigned.margin.right = Some(0.0);
    assert!(!in_block_flow(&block, &assigned));
}

/// Assigned margins are values, `auto` or not. An assigned size alone does not end the rule.
#[test]
fn an_assigned_margin_is_final_and_an_assigned_size_is_centred() {
    let fonts = FontDatabase::new();
    let mut input = in_block(&fonts, None, LTR);
    input.assigned.content.width = Some(600.0);
    assert_eq!(horizontal(&centred(), &input, None), [600.0, 300.0, 300.0]);
    input.assigned.margin.left = Some(7.0);
    input.assigned.margin.right = Some(9.0);
    assert_eq!(horizontal(&centred(), &input, None), [600.0, 7.0, 9.0]);
}

/// CSS 2 §10.3.4: a size solved by another rule has its limits in it already.
#[test]
fn a_solved_size_is_taken_as_it_is() {
    let fonts = FontDatabase::new();
    let input = in_block(&fonts, None, LTR);
    let style = ComputedStyle {
        width: Auto,
        max_width: Length(100.0),
        ..centred()
    };
    assert_eq!(
        horizontal(&style, &input, Some(800.0)),
        [800.0, 200.0, 200.0]
    );
}

/// The equation holds already for an `auto` size that nothing changed, so its margins keep
/// their bits.
#[test]
fn an_unclamped_auto_size_leaves_the_margins_as_they_are() {
    let fonts = FontDatabase::new();
    let mut input = in_block(&fonts, None, LTR);
    input.containing.width = 1000.1;
    for flow in [
        LTR,
        WritingModeContext::new(WritingMode::HorizontalTb, Direction::Rtl),
    ] {
        input.basis.flow = flow;
        let style = ComputedStyle {
            margin_left: Length(33.3),
            margin_right: Length(12.7),
            ..block_style()
        };
        let [_, left, right] = horizontal(&style, &input, None);
        assert_eq!([left, right], [33.3_f32, 12.7]);
    }
}

/// CSS 2 §10.4 step 3: a width below 0 is below `min-width: 0`, so §10.3.3 is applied again
/// with 0, which is over-constrained.
#[test]
fn margins_wider_than_the_containing_block_leave_a_size_of_zero() {
    let fonts = FontDatabase::new();
    let input = in_block(&fonts, None, LTR);
    let style = ComputedStyle {
        margin_left: Length(700.0),
        margin_right: Length(700.0),
        ..block_style()
    };
    assert_eq!(horizontal(&style, &input, None), [0.0, 700.0, 500.0]);
}

/// CSS Writing Modes 4 §7.3: the size is on the box's own inline axis, and the margins follow
/// the containing block, which is not solved there where the two are perpendicular.
#[test]
fn a_vertical_box_is_sized_on_its_own_axis() {
    let fonts = FontDatabase::new();
    let style = ComputedStyle {
        writing_mode: WritingMode::VerticalRl,
        margin_top: Auto,
        margin_bottom: Auto,
        ..block_style()
    };
    let limited = ComputedStyle {
        max_height: Length(300.0),
        ..style.clone()
    };
    let parallel = in_block(&fonts, Some(900.0), VERTICAL);
    assert_eq!(vertical(&style, &parallel), [900.0, 0.0, 0.0]);
    assert_eq!(vertical(&limited, &parallel), [300.0, 300.0, 300.0]);
    let orthogonal = in_block(&fonts, Some(900.0), LTR);
    assert_eq!(vertical(&style, &orthogonal), [900.0, 0.0, 0.0]);
    assert_eq!(vertical(&limited, &orthogonal), [300.0, 0.0, 0.0]);

    let mut indefinite = in_block(&fonts, None, LTR);
    assert_eq!(vertical(&style, &indefinite)[0], 1200.0);
    indefinite.available_height_if_indefinite = Some((500.0, crate::SizeOrigin::Set));
    assert_eq!(vertical(&style, &indefinite)[0], 500.0);
}

/// A `<button>` is sized as a replaced box, and its margins are those of a block-level box
/// (HTML §15.5.3, CSS 2 §10.3.4).
#[test]
fn a_block_button_is_centred() {
    let fonts = FontDatabase::new();
    for (width, max_width) in [(800.0, Auto), (1000.0, Length(800.0))] {
        let (mut dom, _) = make_dom_with_block_div(block_style());
        let attributes = Attributes::default();
        let state = elidex_form::FormControlState::from_element("button", &attributes).unwrap();
        let button = dom.create_element_ownerless_fixture("button", attributes);
        let style = ComputedStyle {
            width: Length(width),
            max_width,
            ..centred()
        };
        dom.world_mut().insert(button, (style, state)).unwrap();
        let input = in_block(&fonts, None, LTR);
        let lb = crate::layout_block_only(&mut dom, button, &input).layout_box;
        let border = lb.border_box();
        assert_eq!((border.origin.x, border.size.width), (200.0, 800.0));
    }
}
