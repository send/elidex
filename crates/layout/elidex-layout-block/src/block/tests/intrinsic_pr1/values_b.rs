//! §7.7 cases 18 to 40 that measure values in the block crate: runs and blocks in one walk,
//! forced breaks, white space, percentage references and form controls. Cases 24, 31 and the
//! count of case 17 are in `counts`; cases 33, 34, 39 and 41 are in the orchestrator's tests.

use super::*;

/// Case 18 ≡: an inline `<iframe>` is an atomic of its default 300×150 size.
#[test]
fn case18_inline_iframe() {
    let mut fx = Fx::new();
    let d = fx.d();
    fx.iframe(d, |_| {});
    let mut case = Case::new("case 18");
    let m = fx.measure(d);
    case.eq("D > inline iframe", m, (300.0, 300.0));
    case.lines_match(&mut fx, d, m);
    case.done();
}

/// Case 19: under `white-space: nowrap` and `pre` a run has no soft wrap opportunity (CSS 2
/// §16.6), so min-content is the sum of the run. Written only if layout does not wrap there
/// (§7.8 row 6, `check_layout_does_not_wrap_under_nowrap_or_pre`). On 2a0f8a8fe layout still
/// wraps there, so the case is slot `#11-white-space-nowrap-ignored-by-line-breaking`'s (plan
/// §7.3), not PR 1's.
#[test]
#[ignore = "#11-white-space-nowrap-ignored-by-line-breaking: layout wraps under nowrap and pre"]
fn case19_no_wrap_runs_are_one_piece() {
    let mut case = Case::new("case 19");
    {
        let mut fx = Fx::new();
        let (_, s) = fx.font();
        let d = fx.d_with(|st| st.white_space = WhiteSpace::NoWrap);
        fx.ib(d, 30.0);
        fx.text(d, " ");
        fx.ib(d, 30.0);
        case.eq(
            "nowrap: ib(30) ' ' ib(30)",
            fx.measure(d),
            (60.0 + s, 60.0 + s),
        );
    }
    {
        let mut fx = Fx::new();
        let d = fx.d_with(|st| st.white_space = WhiteSpace::Pre);
        fx.ib(d, 40.0);
        fx.ib(d, 60.0);
        case.eq("pre: ib(40) ib(60)", fx.measure(d), (100.0, 100.0));
    }
    case.done();
}

/// Case 20 ≡ (guard): sizes add inside a run; between runs and blocks the largest wins
/// (CSS 2 §9.2.1.1: a block-level child ends the run).
#[test]
fn case20_runs_split_by_a_block() {
    let mut fx = Fx::new();
    let d = fx.d();
    fx.ib(d, 40.0);
    fx.block(d, |_| {});
    fx.ib(d, 60.0);
    let mut case = Case::new("case 20");
    let m = fx.measure(d);
    case.eq("D > ib(40), empty block, ib(60)", m, (60.0, 60.0));
    case.lines_match(&mut fx, d, m);
    case.done();
}

/// Case 21 (guard): nothing inside a sized block reaches its parent's run.
#[test]
fn case21_sized_block_holds_its_content() {
    let mut fx = Fx::new();
    fx.font();
    let d = fx.d();
    let b = fx.block(d, |s| s.width = px(50.0));
    fx.ib(b, 200.0);
    fx.text(d, "x");
    let mut case = Case::new("case 21");
    case.eq(
        "D > block 50 holding ib(200), then x",
        fx.measure(d),
        (50.0, 50.0),
    );
    case.done();
}

/// Case 22: text in two runs split by a block is not added across the block.
#[test]
fn case22_text_runs_split_by_a_block() {
    let mut fx = Fx::new();
    let (x, _) = fx.font();
    let d = fx.d();
    fx.text(d, "x");
    fx.block(d, |_| {});
    fx.text(d, "x");
    let mut case = Case::new("case 22");
    case.eq("D > x, empty block, x", fx.measure(d), (x, x));
    case.done();
}

/// Case 23: under `nowrap` the min-content of a run is the sum of the min sides, never a
/// max-content copied into it (a compressible image with a cyclic width counts 0 / 60).
#[test]
fn case23_nowrap_sums_min_sides() {
    let mut fx = Fx::new();
    let d = fx.d_with(|s| s.white_space = WhiteSpace::NoWrap);
    fx.img(d, |s| s.width = pct(50.0));
    fx.ib(d, 40.0);
    let mut case = Case::new("case 23");
    case.eq("nowrap D > img 50%, ib(40)", fx.measure(d), (40.0, 100.0));
    case.done();
}

/// Case 25: a percentage height on a replaced box is on the axis not asked, so it is not
/// cyclic (CSS Sizing 3 §5.2.1); it resolves against a containing block whose height is
/// specified (CSS 2 §10.5, §10.7), and the width follows through the ratio (CSS 2 §10.3.2).
#[test]
fn case25_percentage_height_of_a_replaced_box() {
    let mut case = Case::new("case 25");
    {
        let mut fx = Fx::new();
        let d = fx.d_with(|s| s.height = px(40.0));
        let img = fx.img(d, |s| {
            s.display = Display::Block;
            s.height = pct(50.0);
        });
        case.eq(
            "D height 40 > block img height 50%",
            fx.measure(d),
            (40.0, 40.0),
        );
        fx.layout(d, 400.0);
        case.eq1("img placed width", fx.width_of(img), 40.0);
    }
    {
        let mut fx = Fx::new();
        let d = fx.d();
        let p = fx.auto_ib(d, |s| s.height = px(30.0));
        fx.img(p, |s| {
            s.height = px(100.0);
            s.max_height = pct(100.0);
        });
        case.eq(
            "P height 30 > img height 100 max-height 100%",
            fx.measure(p),
            (60.0, 60.0),
        );
        fx.layout(d, 400.0);
        case.eq1("P placed width", fx.width_of(p), 60.0);
    }
    case.done();
}

/// Case 26 ≡: a `<br>` and a preserved line feed are forced breaks; max-content is the widest
/// forced line.
#[test]
fn case26_forced_breaks_between_atomics() {
    let mut case = Case::new("case 26");
    for pre in [false, true] {
        let mut fx = Fx::new();
        let d = fx.d_with(|s| {
            if pre {
                s.white_space = WhiteSpace::Pre;
            }
        });
        fx.ib(d, 40.0);
        if pre {
            fx.text(d, "\n");
        } else {
            fx.el(Some(d), "br", st(Display::Inline));
        }
        fx.ib(d, 60.0);
        let m = fx.measure(d);
        case.eq(if pre { "pre: line feed" } else { "<br>" }, m, (60.0, 60.0));
        case.lines_match(&mut fx, d, m);
    }
    case.done();
}

/// Case 27: a negative margin makes an atomic's outer size negative and it takes from its
/// line's sum; the floor at zero is applied to the result, not per item.
#[test]
fn case27_negative_margin_takes_from_the_line() {
    let mut fx = Fx::new();
    let d = fx.d();
    fx.ib_with(d, 10.0, |s| s.margin_right = px(-30.0));
    fx.ib(d, 60.0);
    fx.ib(d, 40.0);
    let mut case = Case::new("case 27");
    case.eq(
        "D > ib(10) margin-right -30, ib(60), ib(40)",
        fx.measure(d),
        (60.0, 80.0),
    );
    case.done();
}

/// Case 27, trailing: the negative term comes last. A line's sum is final only where the line
/// ends, so the third atomic takes 20px back from the 120px the first two reached, as layout's
/// advance does (`place_item` adds each item's full width to `current_inline`).
#[test]
fn case27_negative_margin_at_the_end_of_the_line() {
    let mut fx = Fx::new();
    let d = fx.d();
    fx.ib(d, 60.0);
    fx.ib(d, 60.0);
    fx.ib_with(d, 10.0, |s| s.margin_left = px(-30.0));
    let mut case = Case::new("case 27, trailing");
    case.eq(
        "D > ib(60), ib(60), ib(10) margin-left -30",
        fx.measure(d),
        (60.0, 100.0),
    );
    case.done();
}

/// Case 28: a collapsible space at the end of a run, after an atomic, is added to max-content
/// (the min-content prerequisite PR's instance 5).
#[test]
fn case28_trailing_space_after_an_atomic() {
    let mut fx = Fx::new();
    let (_, s) = fx.font();
    let d = fx.d();
    fx.ib(d, 40.0);
    fx.text(d, " ");
    fx.block(d, |_| {});
    fx.text(d, " ");
    fx.ib(d, 30.0);
    let mut case = Case::new("case 28");
    case.eq(
        "D > ib(40) ' ' block ' ' ib(30)",
        fx.measure(d),
        (40.0, 40.0 + s),
    );
    case.done();
}

/// Case 29: an element with `display: contents` is replaced by its children (CSS Display 3
/// §2.5), and out-of-flow or `display: none` children end no run: one run, one space each side.
#[test]
fn case29_contents_and_out_of_flow_in_a_run() {
    let mut case = Case::new("case 29");
    for position in [Position::Absolute, Position::Fixed] {
        let mut fx = Fx::new();
        let (_, s) = fx.font();
        let d = fx.d();
        fx.ib(d, 40.0);
        fx.text(d, " ");
        let span = fx.el(Some(d), "span", st(Display::Contents));
        fx.block(span, |st| {
            st.position = position;
            st.width = px(200.0);
            st.height = px(10.0);
        });
        fx.block(span, |st| {
            st.display = Display::None;
            st.width = px(100.0);
        });
        fx.text(d, " ");
        fx.ib(d, 30.0);
        case.eq(
            &format!("contents span, {position:?}"),
            fx.measure(d),
            (40.0, 70.0 + s),
        );
    }
    {
        let mut fx = Fx::new();
        let (_, s) = fx.font();
        let d = fx.d();
        fx.ib(d, 40.0);
        fx.text(d, " ");
        fx.ib_with(d, 200.0, |st| st.position = Position::Relative);
        fx.text(d, " ");
        fx.ib(d, 30.0);
        case.eq(
            "relative ib(200) in the span's place",
            fx.measure(d),
            (200.0, 270.0 + 2.0 * s),
        );
    }
    case.done();
}

/// Case 30: the max-content of floats side by side is their sum (CSS 2 §9.5.1).
#[test]
fn case30_floats_side_by_side_add_up() {
    let mut fx = Fx::new();
    let d = fx.d();
    let p = fx.auto_ib(d, |_| {});
    make_float_child(&mut fx.dom, p, Float::Left, 40.0, 10.0);
    make_float_child(&mut fx.dom, p, Float::Right, 60.0, 10.0);
    let mut case = Case::new("case 30");
    case.eq("P > float 40, float 60", fx.measure(p), (60.0, 100.0));
    case.done();
}

/// A block-level replaced box does not overlap a float (CSS 2 §9.5), so it is beside it.
#[test]
fn a_replaced_block_is_beside_a_float() {
    let mut fx = Fx::new();
    let d = fx.d();
    let p = fx.auto_ib(d, |_| {});
    make_float_child(&mut fx.dom, p, Float::Left, 40.0, 10.0);
    fx.img(p, |s| s.display = Display::Block);
    let mut case = Case::new("replaced block");
    case.eq("P > float 40, img 60", fx.measure(p), (60.0, 100.0));
    case.done();
}

/// Case 32: in a box with a block-level child, main's loop measured each direct inline-level
/// child on its own; PR 1 keeps that as a floor for a `span` (its edges, until the line-box
/// memo's PR-1b) and keeps the full measure, with its probe, of a direct atomic (§7.1(d)).
#[test]
fn case32_kept_floor_and_kept_measure() {
    let mut case = Case::new("case 32");
    for holds_ib in [true, false] {
        let mut fx = Fx::new();
        let d = fx.d();
        fx.block(d, |_| {});
        let mut s = st(Display::Inline);
        s.padding.left = px(5.0);
        s.padding.right = px(5.0);
        for side in [
            &mut s.border_left,
            &mut s.border_right,
            &mut s.border_top,
            &mut s.border_bottom,
        ] {
            *side = solid(2.0);
        }
        s.margin_left = px(3.0);
        s.margin_right = px(3.0);
        let span = fx.el(Some(d), "span", s);
        let (what, want) = if holds_ib {
            fx.ib(span, 40.0);
            ("edged span holding ib(40)", (40.0, 40.0))
        } else {
            ("empty edged span", (20.0, 20.0))
        };
        case.eq(what, fx.measure(d), want);
    }
    {
        let mut fx = Fx::new();
        let d = fx.d();
        fx.block(d, |_| {});
        let a = fx.auto_ib(d, |_| {});
        let v = fx.block(a, |s| s.writing_mode = WritingMode::VerticalRl);
        fx.block(v, |s| {
            s.writing_mode = WritingMode::VerticalRl;
            s.width = px(10.0);
            s.height = px(10.0);
        });
        reset_counts(&[v]);
        let m = fx.measure(d);
        let probes = TRACKED_PROBES.get();
        case.eq(
            "auto inline-block holding a vertical-rl block",
            m,
            (10.0, 10.0),
        );
        case.count("probes of the vertical-rl block", probes, 1);
    }
    case.done();
}

/// Case 35 (guard): each fixture of §6.5's table without a percentage, as a block child of D:
/// D's measure equals the placed box's border-box width, at the expected width (CSS 2 §10.4).
#[test]
fn case35_replaced_fixtures_measure_as_placed() {
    let mut case = Case::new("case 35");
    let images: [(&str, Edit, f32); 8] = [
        ("img max-height 15", |s| s.max_height = px(15.0), 30.0),
        ("img min-height 50", |s| s.min_height = px(50.0), 100.0),
        (
            "img border-box padding 0 5, max-width 30",
            |s| {
                border_box_sides(s);
                s.max_width = px(30.0);
            },
            30.0,
        ),
        (
            "img border-box padding 0 5, min-width 90",
            |s| {
                border_box_sides(s);
                s.min_width = px(90.0);
            },
            90.0,
        ),
        (
            "img border-box padding 0 5, both",
            |s| {
                border_box_sides(s);
                s.max_width = px(30.0);
                s.min_width = px(90.0);
            },
            90.0,
        ),
        (
            "img border-box padding 0 5, max-width 6",
            |s| {
                border_box_sides(s);
                s.max_width = px(6.0);
            },
            10.0,
        ),
        (
            "img height 40 border-box padding 5 0 max-height 30",
            |s| {
                s.height = px(40.0);
                s.box_sizing = BoxSizing::BorderBox;
                s.padding.top = px(5.0);
                s.padding.bottom = px(5.0);
                s.max_height = px(30.0);
            },
            40.0,
        ),
        (
            "img width 100 height 70",
            |s| {
                s.width = px(100.0);
                s.height = px(70.0);
            },
            100.0,
        ),
    ];
    for (what, edit, want) in images {
        let mut fx = Fx::new();
        let d = fx.d();
        let e = fx.img(d, |s| {
            s.display = Display::Block;
            edit(s);
        });
        compare_placed(&mut case, &mut fx, d, e, what, want);
    }
    {
        let mut fx = Fx::new();
        let d = fx.d();
        let mut s = st(Display::Block);
        border_box_sides(&mut s);
        s.min_width = px(90.0);
        let e = fx.control(d, "button", None, s);
        fx.text(e, "x");
        compare_placed(
            &mut case,
            &mut fx,
            d,
            e,
            "button border-box padding 0 5 min-width 90",
            90.0,
        );
    }
    {
        let mut fx = Fx::new();
        let d = fx.d();
        let e = fx.iframe(d, |s| {
            s.display = Display::Block;
            s.max_height = px(75.0);
        });
        compare_placed(&mut case, &mut fx, d, e, "iframe max-height 75", 300.0);
    }
    case.done();
}

fn border_box_sides(s: &mut ComputedStyle) {
    s.box_sizing = BoxSizing::BorderBox;
    s.padding.left = px(5.0);
    s.padding.right = px(5.0);
}

fn compare_placed(case: &mut Case, fx: &mut Fx, d: Entity, e: Entity, what: &str, want: f32) {
    let m = fx.measure(d);
    fx.layout(d, 400.0);
    let placed = fx.width_of(e);
    case.eq(&format!("{what}: measure"), m, (want, want));
    case.eq1(&format!("{what}: placed border box"), placed, want);
}

/// Case 36 (guard): an image that is a direct child beside a block-level child is atomic by
/// `inline_child`, so it gets no `span` floor beside its atomic term.
#[test]
fn case36_direct_inline_image_beside_a_block() {
    let mut fx = Fx::new();
    let d = fx.d();
    fx.block(d, |_| {});
    fx.img(d, |s| s.display = Display::Inline);
    let mut case = Case::new("case 36");
    case.eq("D > block, inline img", fx.measure(d), (60.0, 60.0));
    case.done();
}

/// Case 37 ≡: a `<meter>` at UA style (`display: inline`) is an atomic (HTML §15.5.14) that is
/// neither replaced nor `inline-*`; it contributes its children (its fallback text).
#[test]
fn case37_meter_lays_out_its_children() {
    let mut fx = Fx::new();
    let (x, _) = fx.font();
    let d = fx.d();
    let meter = fx.control(d, "meter", None, st(Display::Inline));
    fx.text(meter, "x");
    let mut case = Case::new("case 37");
    let m = fx.measure(d);
    case.eq("D > meter holding x", m, (x, x));
    case.lines_match(&mut fx, d, m);
    case.done();
}

/// Case 38 ≡: a `<button>` is sized as a replaced box from its natural size and lets a wider
/// child overflow (`ControlBox::Button`; engine-defined until `#11-button-layout`).
#[test]
fn case38_button_box_not_its_child() {
    let mut fx = Fx::new();
    let d = fx.d();
    let button = fx.control(d, "button", None, st(Display::InlineBlock));
    let mut s = st(Display::InlineBlock);
    s.width = px(200.0);
    fx.el(Some(button), "span", s);
    let mut case = Case::new("case 38");
    let m = fx.measure(d);
    case.eq("D > button holding a 200px inline-block", m, (54.0, 54.0));
    case.lines_match(&mut fx, d, m);
    case.done();
}

/// Case 40: a percentage padding is cyclic in the measure and resolves to zero (CSS Sizing 3
/// §5.2.1 rule 4), while layout resolves it; so B gives the image a reference of 40 in the
/// measure and 36 in layout. A difference by rule, not a ≡ case.
#[test]
fn case40_percentage_padding_differs_by_rule() {
    let mut fx = Fx::new();
    let d = fx.d();
    let p = fx.auto_ib(d, |_| {});
    let b = fx.block(p, |s| {
        s.box_sizing = BoxSizing::BorderBox;
        s.height = px(40.0);
        s.padding.top = pct(10.0);
    });
    let img = fx.img(b, |s| {
        s.display = Display::Block;
        s.height = pct(50.0);
    });
    let mut case = Case::new("case 40");
    case.eq("P", fx.measure(p), (40.0, 40.0));
    fx.layout(d, 400.0);
    case.eq1("P placed width", fx.width_of(p), 40.0);
    let size = fx
        .dom
        .world()
        .get::<&LayoutBox>(img)
        .map(|lb| (lb.content.size.width, lb.content.size.height))
        .expect("a LayoutBox");
    case.eq("image placed", size, (36.0, 18.0));
    case.done();
}
