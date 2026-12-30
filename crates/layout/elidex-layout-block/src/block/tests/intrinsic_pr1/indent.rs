//! CSS Text 3 §8.1. The fixture's digit advance is half an em.
use super::*;
use elidex_plugin::css_resolve::LengthRange;

/// A font whose every advance, also that of a character it lacks, is half an em.
pub(super) fn fixture() -> Fx {
    Fx {
        dom: EcsDom::new(),
        fonts: FontDatabase::from_fixture(include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../core/elidex-render/tests/fixtures/digits.ttf"
        ))),
    }
}

fn digits(s: &mut ComputedStyle) {
    s.font_family = vec!["Elidex Test Digits".into()];
    s.font_size = 20.;
    s.text_indent.amount = px(10.);
}

#[test]
fn indent_auto_float_and_absolute_width() {
    let mut fx = fixture();
    for absolute in [false, true] {
        for amount in [0., 10.] {
            let parent = fx.d_with(|s| s.position = Position::Relative);
            let child = fx.block(parent, |s| {
                digits(s);
                s.text_indent.amount = px(amount);
                if absolute {
                    s.position = Position::Absolute;
                } else {
                    s.float = Float::Left;
                }
            });
            fx.text(child, "1234");
            fx.layout(parent, 100.);
            assert_eq!(fx.width_of(child), 40. + amount, "absolute={absolute}");
        }
    }
}

#[test]
fn indent_applies_to_the_selected_piece_before_taking_the_maximum() {
    let mut fx = fixture();
    for (text, each, hanging, min, max) in [
        ("1234 1", false, false, 50., 70.),
        ("1 1234", false, false, 40., 70.),
        ("1 1234", false, true, 50., 60.),
        ("1\n1234", false, false, 40., 40.),
        ("1\n1234", true, false, 50., 50.),
        ("1\n1234", true, true, 40., 40.),
        ("", false, false, 0., 0.),
    ] {
        let d = fx.d_with(|s| {
            digits(s);
            s.white_space = WhiteSpace::PreWrap;
            s.text_indent.each_line = each;
            s.text_indent.hanging = hanging;
        });
        fx.text(d, text);
        assert_eq!(fx.measure(d), (min, max), "{text:?} {each} {hanging}");
    }
}

#[test]
fn indent_fraction_is_zero_only_for_intrinsic_measurement() {
    let mut fx = fixture();
    let d = fx.d_with(|s| {
        digits(s);
        s.text_indent.amount = px(6.)
            .interpolate(&pct(20.), 0.5, LengthRange::All)
            .unwrap();
    });
    let key = fx.text(d, "1234");
    for width in [100., 200.] {
        assert_eq!(fx.measure(d), (43., 43.));
        fx.layout(d, width);
        let flow = fx.dom.output::<InlineFlow>(key).unwrap();
        assert_eq!(
            flow.fragments[0].lines[0].runs[0].inline_start(),
            3. + width / 10.
        );
    }
}

#[test]
fn indent_negative_ignores_inline_style_and_is_clamped_after_summing() {
    let mut fx = fixture();
    for (amount, width) in [(-10., 30.), (-60., 0.)] {
        let d = fx.d_with(|s| s.text_indent.amount = px(amount));
        let mut style = st(Display::Inline);
        digits(&mut style);
        let span = fx.el(Some(d), "span", style);
        fx.text(span, "1234");
        assert_eq!(fx.measure(d), (width, width));
    }
}

#[test]
fn indent_run_after_block_or_float() {
    let mut fx = fixture();
    for (float, each, expected) in [
        (Float::Left, false, 50.),
        (Float::None, false, 40.),
        (Float::None, true, 50.),
    ] {
        let d = fx.d_with(|s| {
            digits(s);
            s.text_indent.each_line = each;
        });
        fx.block(d, |s| {
            s.float = float;
            s.width = px(0.);
        });
        fx.text(d, "1234");
        assert_eq!(fx.measure(d), (expected, expected));
    }
}

#[test]
fn indent_anonymous_item_starts_once_even_with_empty_text_and_comments() {
    for display in [Display::Flex, Display::Grid] {
        let mut fx = fixture();
        let mut style = st(display);
        digits(&mut style);
        let d = fx.el(None, "div", style.clone());
        fx.text(d, "");
        fx.text(d, "12");
        let comment = fx.dom.create_comment_ownerless_fixture("ignored");
        assert!(fx.dom.append_child(d, comment));
        fx.text(d, "34");
        fx.block(d, |s| s.position = Position::Absolute);
        fx.text(d, "1234");
        let nodes = fx.dom.composed_children(d);
        let mut rest = nodes.as_slice();
        for _ in 0..2 {
            let (_, _, text) =
                crate::items::next_in_flow(&mut fx.dom, d, &style, &mut rest, &env(&fx.fonts))
                    .unwrap();
            let sizes = text.unwrap().sizes;
            assert_eq!(sizes.max_content, 50.);
        }
        assert!(rest.is_empty());
    }
}

#[test]
fn indent_atomic_has_its_own_first_line() {
    let mut fx = fixture();
    let d = fx.d_with(|s| s.text_indent.amount = px(5.));
    let child = fx.auto_ib(d, digits);
    fx.text(child, "1234");
    assert_eq!(fx.measure(d), (55., 55.));
}

#[test]
fn indent_inline_floor_does_not_restart_the_paragraph() {
    let mut fx = fixture();
    let d = fx.d_with(digits);
    fx.text(d, "1 ");
    let mut style = st(Display::Inline);
    digits(&mut style);
    let span = fx.el(Some(d), "span", style);
    fx.text(span, "1234");
    fx.block(d, |_| {});
    assert_eq!(fx.measure(d), (40., 70.));
}

#[test]
fn indent_auto_width_preserves_history_across_a_float() {
    for (before, expected) in [("", 50.), ("1", 40.), ("1\n", 50.)] {
        let mut fx = fixture();
        let parent = fx.d();
        let d = fx.block(parent, |s| {
            digits(s);
            s.white_space = WhiteSpace::PreWrap;
            s.float = Float::Left;
            s.text_indent.each_line = true;
        });
        fx.text(d, before);
        fx.block(d, |s| {
            s.float = Float::Left;
            s.width = px(0.);
        });
        fx.text(d, "1234");
        fx.block(d, |_| {});
        assert_eq!(fx.measure(d), (expected, expected), "{before:?}");
        fx.layout(parent, 100.);
        assert_eq!(fx.width_of(d), expected, "{before:?}");
    }
}

#[test]
fn indent_empty_box_consumes_only_a_completed_line() {
    for (decorated, split, expected) in [(false, true, 40.), (true, false, 40.), (true, true, 50.)]
    {
        let mut fx = fixture();
        let parent = fx.d();
        let d = fx.block(parent, |s| {
            digits(s);
            s.float = Float::Left;
            s.text_indent.hanging = true;
        });
        let mut style = st(Display::Inline);
        if decorated {
            style.padding.top = px(1.);
        }
        fx.el(Some(d), "span", style);
        if split {
            fx.block(d, |s| {
                s.float = Float::Left;
                s.width = px(0.);
            });
        }
        fx.text(d, "1234");
        assert_eq!(fx.measure(d), (expected, expected));
        fx.layout(parent, 100.);
        assert_eq!(fx.width_of(d), expected);
    }
}

#[test]
fn indent_auto_width_respects_a_wider_min_content_piece() {
    for absolute in [false, true] {
        for (amount, hanging, expected) in [(0., true, 60.), (40., true, 80.), (-40., false, 40.)] {
            let mut fx = fixture();
            let parent = fx.d_with(|s| s.position = Position::Relative);
            let d = fx.block(parent, |s| {
                digits(s);
                s.text_indent.amount = px(amount);
                s.text_indent.hanging = hanging;
                if absolute {
                    s.position = Position::Absolute;
                } else {
                    s.float = Float::Left;
                }
            });
            fx.text(d, "1 1234");
            assert_eq!(fx.measure(d).1, expected);
            fx.layout(parent, 100.);
            assert_eq!(
                fx.width_of(d),
                expected,
                "absolute={absolute}, indent={amount}"
            );
        }
    }
}

#[test]
fn indent_current_inline_edge_floor_beside_blocks() {
    // Line-box PR-1b will count the edge in its own line before indentation
    // and remove the floor. Then these widths should become 40 and 0.
    for (amount, second) in [(-10., true), (-60., false)] {
        let mut fx = fixture();
        let parent = fx.d();
        let d = fx.auto_ib(parent, |s| {
            digits(s);
            s.text_indent.amount = px(amount);
        });
        let mut style = st(Display::Inline);
        digits(&mut style);
        style.padding.left = px(10.);
        let span = fx.el(Some(d), "span", style);
        fx.text(span, "1234");
        if second {
            fx.el(Some(d), "br", st(Display::Inline));
            fx.text(d, "1234");
        }
        fx.block(d, |_| {});
        assert_eq!(fx.measure(d), (50., 50.), "indent={amount}");
    }
}

#[test]
fn indent_empty_box_alone_counts_for_both_widths() {
    for forced in [false, true] {
        let mut fx = fixture();
        let d = fx.d_with(digits);
        let mut style = st(Display::Inline);
        style.padding.top = px(1.);
        fx.el(Some(d), "span", style);
        if forced {
            fx.el(Some(d), "br", st(Display::Inline));
        }
        assert_eq!(fx.measure(d), (10., 10.));
    }
}

#[test]
fn indent_empty_box_before_out_of_flow_current_auto_width() {
    // The walk that measures an absolutely positioned box ends a run before the out-of-flow
    // child (`#11-intrinsic-contribution-producer`, PR 3b). Then both widths should be 50.
    for absolute in [false, true] {
        let mut fx = fixture();
        let parent = fx.d_with(|s| s.position = Position::Relative);
        let d = fx.block(parent, |s| {
            digits(s);
            if absolute {
                s.position = Position::Absolute;
            } else {
                s.float = Float::Left;
            }
        });
        let mut style = st(Display::Inline);
        style.padding.top = px(1.);
        fx.el(Some(d), "span", style);
        fx.block(d, |s| {
            s.position = Position::Absolute;
            s.width = px(0.);
        });
        fx.text(d, "1234");
        assert_eq!(fx.measure(d), (50., 50.));
        fx.layout(parent, 100.);
        assert_eq!(fx.width_of(d), if absolute { 40. } else { 50. });
    }
}

#[test]
fn indent_cyclic_percentage_padding_does_not_make_an_intrinsic_line() {
    // CSS Sizing 3 §5.2.1 rule 4: the cyclic percentage is zero for
    // contributions. Layout resolves it against the final width instead.
    let mut fx = fixture();
    let parent = fx.d();
    let d = fx.block(parent, |s| {
        digits(s);
        s.float = Float::Left;
        s.text_indent.hanging = true;
    });
    let mut style = st(Display::Inline);
    style.padding.top = pct(10.);
    fx.el(Some(d), "span", style);
    fx.block(d, |s| {
        s.float = Float::Left;
        s.width = px(0.);
    });
    let key = fx.text(d, "1234");
    assert_eq!(fx.measure(d), (40., 40.));
    fx.layout(parent, 100.);
    assert_eq!(fx.width_of(d), 40.);
    assert_eq!(
        fx.dom.output::<InlineFlow>(key).unwrap().fragments[0].lines[0].runs[0].inline_start(),
        10.
    );
}
