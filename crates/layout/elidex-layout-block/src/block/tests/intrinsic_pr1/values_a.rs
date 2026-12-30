//! §7.7 cases 1 to 16 (case 2 is in the orchestrator's tests): measured values of PR 1's box
//! rule and of atomic inlines in the inline measure (CSS Sizing 3 §5.1, §5.2; CSS Text 3 §5.5).

use super::*;

/// Case 1 ≡: an `inline-block` contributes its outer size to its run (CSS Sizing 3 §5.2).
#[test]
fn case01_inline_block_counts_in_its_run() {
    let mut fx = Fx::new();
    let d = fx.d();
    fx.ib(d, 40.0);
    let mut case = Case::new("case 1");
    let m = fx.measure(d);
    case.eq("D > ib(40)", m, (40.0, 40.0));
    case.lines_match(&mut fx, d, m);
    case.done();
}

/// Case 3 ≡: text and atomics in one run with no spaces. Each atomic is a piece of its own
/// (CSS Text 3 §5.5: a soft wrap opportunity before and after each atomic inline); its margins
/// count in its outer size.
#[test]
fn case03_text_and_atomics_without_spaces() {
    let mut fx = Fx::new();
    fx.font();
    let d = fx.d();
    fx.text(d, "ab");
    fx.ib(d, 40.0);
    fx.text(d, "cd");
    fx.ib_with(d, 60.0, |s| {
        s.margin_left = px(5.0);
        s.margin_right = px(5.0);
    });
    let (ab, cd) = (fx.w("ab"), fx.w("cd"));
    let mut case = Case::new("case 3");
    let m = fx.measure(d);
    case.eq(
        "D > ab ib(40) cd ib(60)+margins",
        m,
        (70f32.max(ab).max(cd), ab + cd + 110.0),
    );
    case.lines_match(&mut fx, d, m);
    case.done();
}

/// Case 4 ≡: an image contributes its natural width.
#[test]
fn case04_image_counts_at_its_natural_width() {
    let mut fx = Fx::new();
    let d = fx.d();
    fx.img(d, |_| {});
    let mut case = Case::new("case 4");
    let m = fx.measure(d);
    case.eq("D > img", m, (60.0, 60.0));
    case.lines_match(&mut fx, d, m);
    case.done();
}

/// Case 5: an image's own sizes, and the other axis through the ratio (CSS 2 §10.3.2).
#[test]
fn case05_image_sizes_through_the_box_rule() {
    let mut case = Case::new("case 5");
    let fixtures: [(&str, Edit, (f32, f32)); 3] = [
        ("img width 20", |s| s.width = px(20.0), (20.0, 20.0)),
        ("img height 15 only", |s| s.height = px(15.0), (30.0, 30.0)),
        (
            "img block width 20",
            |s| {
                s.display = Display::Block;
                s.width = px(20.0);
            },
            (20.0, 20.0),
        ),
    ];
    for (what, edit, want) in fixtures {
        let mut fx = Fx::new();
        let d = fx.d();
        fx.img(d, edit);
        case.eq(what, fx.measure(d), want);
    }
    case.done();
}

/// Case 6: a box's own `min-width` and `max-width` clamp its contribution (CSS Sizing 3 §5.2,
/// CSS 2 §10.4), for an atomic and for a block child.
#[test]
fn case06_own_limits_clamp_the_contribution() {
    let mut case = Case::new("case 6");
    let fixtures: [(&str, Display, Edit, f32); 4] = [
        (
            "inline-block min-width 100",
            Display::InlineBlock,
            |s| s.min_width = px(100.0),
            100.0,
        ),
        (
            "inline-block max-width 5",
            Display::InlineBlock,
            |s| s.max_width = px(5.0),
            5.0,
        ),
        (
            "block min-width 100",
            Display::Block,
            |s| s.min_width = px(100.0),
            100.0,
        ),
        (
            "block max-width 5",
            Display::Block,
            |s| s.max_width = px(5.0),
            5.0,
        ),
    ];
    for (what, display, edit, want) in fixtures {
        let mut fx = Fx::new();
        fx.font();
        let d = fx.d();
        let mut s = st(display);
        edit(&mut s);
        let e = fx.el(Some(d), "span", s);
        fx.text(e, "x");
        case.eq(what, fx.measure(d), (want, want));
    }
    case.done();
}

/// Case 7: percentages on the asked axis are cyclic (CSS Sizing 3 §5.2.1). An image is
/// compressible (rule 3): a cyclic `width` or `max-width` makes its min-content zero; a cyclic
/// `min-width`, margin or padding resolves against zero (rule 4). An `inline-block` holding text
/// is not compressible (rule 1). A percentage `min-height` is on the other axis and reaches the
/// width through the ratio.
#[test]
fn case07_cyclic_percentages_by_placement() {
    let mut case = Case::new("case 7");
    let placements: [(&str, Edit, (f32, f32)); 5] = [
        ("width 50%", |s| s.width = pct(50.0), (0.0, 60.0)),
        ("max-width 50%", |s| s.max_width = pct(50.0), (0.0, 60.0)),
        ("min-width 50%", |s| s.min_width = pct(50.0), (60.0, 60.0)),
        (
            "margin 50%",
            |s| {
                s.margin_left = pct(50.0);
                s.margin_right = pct(50.0);
            },
            (60.0, 60.0),
        ),
        (
            "padding 50%",
            |s| {
                s.padding.left = pct(50.0);
                s.padding.right = pct(50.0);
            },
            (60.0, 60.0),
        ),
    ];
    for (what, edit, want) in placements {
        let mut fx = Fx::new();
        let d = fx.d();
        fx.img(d, edit);
        case.eq(&format!("img {what}"), fx.measure(d), want);

        let mut fx = Fx::new();
        let (x, _) = fx.font();
        let d = fx.d();
        let e = fx.auto_ib(d, edit);
        fx.text(e, "x");
        case.eq(
            &format!("inline-block holding x, {what}"),
            fx.measure(d),
            (x, x),
        );
    }
    for (min_height, want) in [(20.0, (40.0, 60.0)), (40.0, (80.0, 80.0))] {
        let mut fx = Fx::new();
        let d = fx.d();
        fx.img(d, |s| {
            s.width = pct(50.0);
            s.min_height = px(min_height);
        });
        case.eq(
            &format!("img width 50%, min-height {min_height}"),
            fx.measure(d),
            want,
        );
    }
    case.done();
}

fn mixed_size(percent: f32, length: f32) -> Dimension {
    use elidex_plugin::{
        css_resolve::resolve_non_negative_dimension, CalcExpr, CssValue, LengthUnit,
    };
    resolve_non_negative_dimension(
        &CssValue::Calc(Box::new(CalcExpr::Add(
            Box::new(CalcExpr::Percentage(percent)),
            Box::new(CalcExpr::Length(length, LengthUnit::Px)),
        ))),
        &elidex_plugin::ResolveContext::default(),
    )
}

#[test]
fn cyclic_preferred_and_maximum_keep_the_fixed_term() {
    let mut fx = Fx::new();
    let preferred = |s: &mut ComputedStyle| {
        use elidex_plugin::{CalcExpr, Comparison, CssValue, LengthUnit};
        let expr = CalcExpr::Compare(
            Comparison::Max,
            vec![
                CalcExpr::Percentage(50.),
                CalcExpr::Length(30., LengthUnit::Px),
            ],
        );
        s.width = elidex_plugin::css_resolve::resolve_non_negative_dimension(
            &CssValue::Calc(Box::new(expr)),
            &elidex_plugin::ResolveContext::default(),
        );
    };
    let image = fx.d();
    fx.img(image, preferred);
    assert_eq!(fx.measure(image), (30., 60.));
    let (x, _) = fx.font();
    let ordinary = fx.d();
    let item = fx.auto_ib(ordinary, preferred);
    fx.text(item, "x");
    assert_eq!(fx.measure(ordinary), (x, x));
    let d = fx.d();
    fx.control(
        d,
        "input",
        Some("text"),
        control_style(|s| s.width = mixed_size(50., 50.)),
    );
    assert_eq!(fx.measure(d), (50., 173.));
    for (preferred, cap, expected) in [(80., 50., 50.), (30., 50., 30.)] {
        let d = fx.d();
        fx.img(d, |s| {
            s.width = mixed_size(50., preferred);
            s.max_width = mixed_size(50., cap);
        });
        assert_eq!(fx.measure(d), (expected, 60.));
    }
}

fn control_style(edit: impl FnOnce(&mut ComputedStyle)) -> ComputedStyle {
    let mut s = st(Display::InlineBlock);
    edit(&mut s);
    s
}

/// Case 8: form controls as atomics. A text input and a `<button>` are sized from their
/// natural size (`form_intrinsic_size`). A text input is compressible (CSS Sizing 3 §5.2.2), so
/// a cyclic `width` makes its min-content zero; a `<button>` is not (rule 1). An `<output>` is
/// an ordinary box (`ControlBox::Ordinary`): its cyclic `width` behaves as auto (rule 1) and it
/// contributes its children.
#[test]
fn case08_form_controls() {
    let mut case = Case::new("case 8");
    let (x, _) = Fx::new().font();
    {
        let mut fx = Fx::new();
        let d = fx.d();
        fx.control(d, "input", Some("text"), control_style(|_| {}));
        let m = fx.measure(d);
        case.eq("text input", m, (173.0, 173.0));
        case.lines_match(&mut fx, d, m);
    }
    {
        let mut fx = Fx::new();
        let d = fx.d();
        fx.control(d, "button", None, control_style(|_| {}));
        let m = fx.measure(d);
        case.eq("button", m, (54.0, 54.0));
        case.lines_match(&mut fx, d, m);
    }
    let half = |s: &mut ComputedStyle| s.width = pct(50.0);
    let fixtures: [ControlFixture; 4] = [
        (
            "text input width 50%",
            "input",
            Some("text"),
            None,
            (0.0, 173.0),
        ),
        ("button width 50%", "button", None, None, (54.0, 54.0)),
        ("empty output width 50%", "output", None, None, (0.0, 0.0)),
        (
            "output width 50% holding x",
            "output",
            None,
            Some("x"),
            (x, x),
        ),
    ];
    for (what, tag, ty, text, want) in fixtures {
        let mut fx = Fx::new();
        let d = fx.d();
        let c = fx.control(d, tag, ty, control_style(half));
        if let Some(t) = text {
            fx.text(c, t);
        }
        case.eq(what, fx.measure(d), want);
    }
    {
        let mut fx = Fx::new();
        let d = fx.d();
        let style = control_style(|s| {
            s.width = pct(50.0);
            s.padding.left = px(3.0);
            s.padding.right = px(3.0);
            s.border_left = solid(1.0);
            s.border_right = solid(1.0);
            s.border_top = solid(1.0);
            s.border_bottom = solid(1.0);
        });
        fx.control(d, "input", Some("text"), style);
        case.eq(
            "text input width 50%, padding 0 3px, border 1px",
            fx.measure(d),
            (8.0, 181.0),
        );
    }
    case.done();
}

/// Case 9 ≡: in a vertical inline formatting context an atomic contributes its physical height
/// plus its top and bottom margins (CSS Writing Modes 4: the inline axis is vertical).
#[test]
fn case09_vertical_context_reads_the_height() {
    let mut fx = Fx::new();
    let d = fx.d_with(|s| s.writing_mode = WritingMode::VerticalRl);
    fx.ib_with(d, 40.0, |s| {
        s.writing_mode = WritingMode::VerticalRl;
        s.margin_top = px(3.0);
        s.margin_bottom = px(3.0);
    });
    let mut case = Case::new("case 9");
    let m = fx.measure(d);
    case.eq("vertical-rl D > ib(40) margin 3px 0", m, (16.0, 16.0));
    case.lines_match(&mut fx, d, m);
    case.done();
}

/// Case 10 ≡: an atomic inside an inline box (a `span` without edges) inside an auto-width
/// `inline-block` reaches both measured boxes.
#[test]
fn case10_atomic_through_an_inline_box() {
    let mut fx = Fx::new();
    let d = fx.d();
    let p = fx.auto_ib(d, |_| {});
    let span = fx.el(Some(p), "span", st(Display::Inline));
    fx.ib(span, 40.0);
    let mut case = Case::new("case 10");
    let m = fx.measure(d);
    case.eq("D", m, (40.0, 40.0));
    case.eq("P", fx.measure(p), (40.0, 40.0));
    case.lines_match(&mut fx, d, m);
    case.done();
}

/// Case 11: a box layout does not place contributes nothing (invariant A); a relatively
/// positioned one is in flow.
#[test]
fn case11_boxes_not_placed_count_nothing() {
    let mut case = Case::new("case 11");
    let fixtures: [(&str, Edit, (f32, f32)); 4] = [
        ("absolute", |s| s.position = Position::Absolute, (0.0, 0.0)),
        ("fixed", |s| s.position = Position::Fixed, (0.0, 0.0)),
        ("display none", |s| s.display = Display::None, (0.0, 0.0)),
        (
            "relative",
            |s| s.position = Position::Relative,
            (40.0, 40.0),
        ),
    ];
    for (what, edit, want) in fixtures {
        let mut fx = Fx::new();
        let d = fx.d();
        fx.ib_with(d, 40.0, edit);
        case.eq(what, fx.measure(d), want);
    }
    case.done();
}

/// Case 12 (guard): text is never joined across an atomic, so min-content is the larger text
/// piece and not the sum of the two.
#[test]
fn case12_text_not_joined_across_an_atomic() {
    let mut fx = Fx::new();
    fx.font();
    let d = fx.d();
    fx.text(d, "a");
    fx.ib(d, 0.0);
    fx.text(d, "b");
    let want = fx.w("a").max(fx.w("b"));
    let mut case = Case::new("case 12");
    case.eq1("min of D > a ib(0) b", fx.measure(d).0, want);
    case.done();
}

/// Case 13: atomics separated by a space: min-content is the larger atomic, max-content the
/// sum with the space.
#[test]
fn case13_atomics_around_a_space() {
    let mut fx = Fx::new();
    let (_, s) = fx.font();
    let d = fx.d();
    fx.ib(d, 30.0);
    fx.text(d, " ");
    fx.ib(d, 30.0);
    let mut case = Case::new("case 13");
    case.eq("D > ib(30) ' ' ib(30)", fx.measure(d), (30.0, 60.0 + s));
    case.done();
}

/// Case 14: the content sizes of a table cell, a flex item and a grid item that each hold one
/// `display: inline` image (an atomic by `is_atomic_inline_element`).
#[test]
fn case14_containers_holding_an_inline_image() {
    let mut case = Case::new("case 14");
    let fixtures: [(&str, Option<Display>, Display); 3] = [
        ("table-cell box", None, Display::TableCell),
        ("flex item", Some(Display::Flex), Display::Block),
        ("grid item", Some(Display::Grid), Display::Block),
    ];
    for (what, container, display) in fixtures {
        let mut fx = Fx::new();
        let parent = container.map(|c| fx.el(None, "div", st(c)));
        let b = fx.el(parent, "div", st(display));
        fx.img(b, |s| s.display = Display::Inline);
        case.eq(what, fx.measure(b), (60.0, 60.0));
    }
    case.done();
}

/// Case 15 ≡: a `display: inline` image is an atomic in the measure as on the line.
#[test]
fn case15_inline_image() {
    let mut case = Case::new("case 15");
    let fixtures: [(&str, Edit, (f32, f32)); 2] = [
        ("inline img", |s| s.display = Display::Inline, (60.0, 60.0)),
        (
            "inline img width 20",
            |s| {
                s.display = Display::Inline;
                s.width = px(20.0);
            },
            (20.0, 20.0),
        ),
    ];
    for (what, edit, want) in fixtures {
        let mut fx = Fx::new();
        let d = fx.d();
        fx.img(d, edit);
        let m = fx.measure(d);
        case.eq(what, m, want);
        case.lines_match(&mut fx, d, m);
    }
    case.done();
}

/// CSS 2 §10.3.5: the edges of a float are taken from the available width, and not from its
/// content too. A text with edges is as wide as without them where there is room, and fills
/// what they leave where there is not.
#[test]
fn text_of_a_float_with_edges() {
    let mut case = Case::new("float edges");
    let mut fx = Fx::new();
    let text = "aaaa bbbb cccc dddd";
    let whole = fx.w(text);
    for edges in [0.0, 10.0] {
        for room in [whole + 100.0, whole - 5.0] {
            let d = fx.d();
            let float = fx.block(d, |s| {
                s.float = Float::Left;
                s.padding.left = px(edges);
                s.margin_right = px(edges);
            });
            fx.text(float, text);
            fx.layout(d, room);
            // The border box: the content and the padding.
            let want = whole.min(room - 2.0 * edges) + edges;
            case.eq1(
                &format!("edges {edges} in {room}"),
                fx.width_of(float),
                want,
            );
        }
    }
    case.done();
}

/// Case 16: a float is as wide as the atomic in it. An absolutely positioned box is still
/// measured by `max_content_width`, which counts atomics as zero (guard).
#[test]
fn case16_float_and_positioned_box() {
    let mut case = Case::new("case 16");
    for float in [true, false] {
        for image in [false, true] {
            let mut fx = Fx::new();
            let d = fx.d_with(|s| s.position = Position::Relative);
            let b = fx.block(d, |s| {
                if float {
                    s.float = Float::Left;
                } else {
                    s.position = Position::Absolute;
                }
            });
            if image {
                fx.img(b, |_| {});
            } else {
                fx.ib(b, 40.0);
            }
            fx.layout(d, 400.0);
            let width = fx
                .dom
                .world()
                .get::<&LayoutBox>(b)
                .map_or(f32::NAN, |lb| lb.content.size.width);
            let what = format!(
                "{} holding {}",
                if float { "float" } else { "absolute" },
                if image { "img" } else { "ib(40)" }
            );
            let want = match (float, image) {
                (false, _) => 0.0,
                (true, false) => 40.0,
                (true, true) => 60.0,
            };
            case.eq1(&what, width, want);
        }
    }
    case.done();
}
