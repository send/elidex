//! The orchestrator's tests of the intrinsic-contribution producer's PR 1 (plan
//! `docs/plans/2026-12-intrinsic-contribution-producer.md`, §7.7 and §7.8): the cases that need
//! the orchestrator's fit (`shrink_to_fit_input`), a grid, a flex container or `layout_tree`.
//! Counts are of what this crate's own code does: dispatches of a tracked entity
//! (`TRACK_CHILD`). An auto-width atomic with no assigned size is fitted at each of its
//! dispatches, so the dispatches of such a box are its fits.

use super::*;
use elidex_ecs::{ImageData, InlineFlow};
use elidex_layout_block::intrinsic::compute_intrinsic_sizes;
use elidex_plugin::{BoxSizing, FlexDirection, FlexWrap, Float, JustifyItems, WritingMode};
use elidex_text::FontDatabase;

const FAMILIES: &[&str] = &[
    "Arial",
    "Helvetica",
    "Liberation Sans",
    "DejaVu Sans",
    "Noto Sans",
    "Hiragino Sans",
];

/// A fixture's edit of an element's style.
type Edit = fn(&mut ComputedStyle);

fn st(display: Display) -> ComputedStyle {
    ComputedStyle {
        display,
        font_family: FAMILIES.iter().map(|&s| s.to_string()).collect(),
        ..Default::default()
    }
}

fn px(v: f32) -> Dimension {
    Dimension::Length(f64::from(v))
}

fn pct(v: f32) -> Dimension {
    Dimension::Percentage(f64::from(v))
}

/// An element under `parent`, or the only child of a new document root.
fn el(dom: &mut EcsDom, parent: Option<Entity>, tag: &str, style: ComputedStyle) -> Entity {
    let e = dom.create_element_ownerless_fixture(tag, Attributes::default());
    dom.world_mut().insert_one(e, style);
    let parent = parent.unwrap_or_else(|| dom.create_document_root());
    dom.append_child(parent, e);
    e
}

fn with(display: Display, edit: impl FnOnce(&mut ComputedStyle)) -> ComputedStyle {
    let mut s = st(display);
    edit(&mut s);
    s
}

fn ib(dom: &mut EcsDom, parent: Entity, w: f32) -> Entity {
    el(
        dom,
        Some(parent),
        "i",
        with(Display::InlineBlock, |s| {
            s.width = px(w);
            s.height = px(10.0);
        }),
    )
}

pub(super) fn env(fonts: &FontDatabase) -> elidex_layout_block::LayoutEnv<'_> {
    elidex_layout_block::LayoutEnv {
        font_db: fonts,
        dispatch: DISPATCH,
        depth: 0,
        scroll_limits: elidex_layout_block::ScrollLimits::default(),
        viewport: None,
        layout_generation: 0,
        probe: elidex_layout_block::Probe::No,
        no_probe: elidex_layout_block::NoProbe::Off,
        in_cell_question: false,
        measures_cell: false,
    }
}

fn border_width(dom: &EcsDom, e: Entity) -> f32 {
    dom.world()
        .get::<&LayoutBox>(e)
        .map_or(f32::NAN, |lb| lb.border_box().size.width)
}

fn content_size(dom: &EcsDom, e: Entity) -> (f32, f32) {
    dom.world()
        .get::<&LayoutBox>(e)
        .map_or((f32::NAN, f32::NAN), |lb| {
            (lb.content.size.width, lb.content.size.height)
        })
}

/// Lays the tree out in a `width` × 768 viewport; returns how often `tracked` was dispatched.
fn layout_counting(dom: &mut EcsDom, tracked: Option<Entity>, width: f32) -> usize {
    TRACK_CHILD.set(tracked);
    TRACK_TOTAL.set(0);
    TRACK_DISPATCHES.set(0);
    layout_tree(dom, Size::new(width, 768.), &FontDatabase::new());
    TRACK_CHILD.set(None);
    TRACK_TOTAL.get()
}

/// Soft assertions, as in the block crate's PR 1 tests: every fixture is printed before the
/// case fails.
struct Case(&'static str, Vec<String>, bool);

impl Case {
    fn new(name: &'static str) -> Self {
        Self(name, Vec::new(), false)
    }
    fn eq(&mut self, what: &str, got: f32, want: f32) {
        self.rec(
            what,
            &format!("{got}"),
            &format!("{want}"),
            (got - want).abs() < 0.05,
        );
    }
    fn count(&mut self, what: &str, got: usize, want: usize) {
        self.rec(what, &got.to_string(), &want.to_string(), got == want);
    }
    fn holds(&mut self, what: &str, ok: bool) {
        self.rec(what, &ok.to_string(), "true", ok);
    }
    fn rec(&mut self, what: &str, got: &str, want: &str, ok: bool) {
        let line = format!(
            "[{}] {what}: got {got}, expected {want} -> {}",
            self.0,
            if ok { "green" } else { "RED" }
        );
        eprintln!("{line}");
        self.2 |= !ok;
        self.1.push(line);
    }
    fn done(self) {
        assert!(!self.2, "{}", self.1.join("\n"));
    }
}

/// Case 2: row 10's fixture. A grid item (`display: block`, `justify-self: start` through the
/// container's `justify-items`) whose only child is D holding `ib(40)` is fitted to 40 (CSS
/// Sizing 3 §2.2: a contribution is based on the outer size of the box).
#[test]
fn case02_grid_item_holding_an_inline_block() {
    let mut dom = EcsDom::new();
    let grid = el(
        &mut dom,
        None,
        "div",
        with(Display::Grid, |s| s.justify_items = JustifyItems::Start),
    );
    let item = el(&mut dom, Some(grid), "div", st(Display::Block));
    let d = el(&mut dom, Some(item), "div", st(Display::Block));
    ib(&mut dom, d, 40.0);
    layout_counting(&mut dom, None, 1024.0);
    let mut case = Case::new("case 2");
    case.eq("item's used width", border_width(&dom, item), 40.0);
    case.done();
}

/// Case 17 (orchestrator half): 12 auto-width `inline-block`s nested, the innermost holding
/// `ib(10)`. One layout fits each level once.
#[test]
fn case17_one_fit_per_level() {
    let mut case = Case::new("case 17(b)");
    for k in [1usize, 6, 12] {
        let mut dom = EcsDom::new();
        let root = el(&mut dom, None, "div", st(Display::Block));
        let mut levels = Vec::new();
        let mut parent = root;
        for _ in 0..12 {
            parent = el(&mut dom, Some(parent), "span", st(Display::InlineBlock));
            levels.push(parent);
        }
        ib(&mut dom, parent, 10.0);
        let fits = layout_counting(&mut dom, Some(levels[k - 1]), 1024.0);
        case.count(&format!("fits of level {k}"), fits, 1);
    }
    case.done();
}

/// The alternating chain of §7.2 (n levels, A₁ inside a block root); returns (root, A, B,
/// innermost).
fn alternating_chain(dom: &mut EcsDom, n: usize) -> (Entity, Vec<Entity>, Vec<Entity>, Entity) {
    let root = el(dom, None, "div", st(Display::Block));
    let (mut a_list, mut b_list) = (Vec::new(), Vec::new());
    let mut parent = root;
    let mut mode = WritingMode::HorizontalTb;
    for _ in 0..n {
        let a = el(
            dom,
            Some(parent),
            "span",
            with(Display::InlineBlock, |s| s.writing_mode = mode),
        );
        mode = if mode == WritingMode::HorizontalTb {
            WritingMode::VerticalRl
        } else {
            WritingMode::HorizontalTb
        };
        let b = el(
            dom,
            Some(a),
            "div",
            with(Display::Block, |s| s.writing_mode = mode),
        );
        a_list.push(a);
        b_list.push(b);
        parent = b;
    }
    let inner = el(
        dom,
        Some(parent),
        "div",
        with(Display::Block, |s| {
            s.writing_mode = mode;
            s.width = px(10.0);
            s.height = px(10.0);
        }),
    );
    (root, a_list, b_list, inner)
}

/// Case 31(b): one layout of the alternating chain (n = 12) dispatches the innermost box 2¹²
/// times and fits A₁₂ 2¹¹ times (derived in §7.2; §10.2 D31). PR 1 must not change them.
#[test]
fn case31b_alternating_chain_counts() {
    let mut case = Case::new("case 31(b)");
    let mut dom = EcsDom::new();
    let (_, _, _, inner) = alternating_chain(&mut dom, 12);
    let n = layout_counting(&mut dom, Some(inner), 1024.0);
    case.count("dispatches of the innermost box", n, 4096);
    let mut dom = EcsDom::new();
    let (_, a_list, _, _) = alternating_chain(&mut dom, 12);
    let n = layout_counting(&mut dom, Some(a_list[11]), 1024.0);
    case.count("fits of A12", n, 2048);
    case.done();
}

/// What one entity holds after a pass: its children, `ComputedStyle`, `LayoutBox` and
/// `InlineFlow`.
#[derive(Debug, PartialEq)]
struct Held {
    entity: Entity,
    children: Vec<Entity>,
    style: Option<ComputedStyle>,
    layout: Option<LayoutBox>,
    flow: Option<InlineFlow>,
}

fn snapshot(dom: &EcsDom, root: Entity) -> Vec<Held> {
    let mut out = Vec::new();
    let mut stack = vec![root];
    while let Some(e) = stack.pop() {
        let children = dom.composed_children(e);
        let world = dom.world();
        out.push(Held {
            entity: e,
            children: children.clone(),
            style: world.get::<&ComputedStyle>(e).ok().map(|s| (*s).clone()),
            layout: world.get::<&LayoutBox>(e).ok().map(|b| (*b).clone()),
            flow: world.get::<&InlineFlow>(e).ok().map(|f| (*f).clone()),
        });
        stack.extend(children);
    }
    out
}

/// Case 31(c): a measure of A₁ before a layout leaves nothing the layout would not have
/// written: the children, `ComputedStyle`, `LayoutBox` and `InlineFlow` of every entity equal
/// those of a layout alone.
#[test]
fn case31c_measure_then_layout_equals_layout() {
    let fonts = FontDatabase::new();
    let mut alone = EcsDom::new();
    let (root_a, ..) = alternating_chain(&mut alone, 12);
    layout_counting(&mut alone, None, 1024.0);
    let mut measured = EcsDom::new();
    let (root_m, a_list, ..) = alternating_chain(&mut measured, 12);
    compute_intrinsic_sizes(&mut measured, a_list[0], &env(&fonts));
    layout_counting(&mut measured, None, 1024.0);
    let mut case = Case::new("case 31(c)");
    case.holds(
        "same tree and components",
        snapshot(&alone, root_a) == snapshot(&measured, root_m),
    );
    case.done();
}

/// Case 33 (orchestrator half): a grid item with `width: 50px` holding a `vertical-rl` block
/// 200 wide is 50 wide; the dispatches of the vertical block are main's (§7.8 records them).
#[test]
fn case33_sized_grid_item_with_an_orthogonal_child() {
    let mut dom = EcsDom::new();
    let grid = el(&mut dom, None, "div", st(Display::Grid));
    let item = el(
        &mut dom,
        Some(grid),
        "div",
        with(Display::Block, |s| s.width = px(50.0)),
    );
    let v = el(
        &mut dom,
        Some(item),
        "div",
        with(Display::Block, |s| {
            s.writing_mode = WritingMode::VerticalRl;
            s.width = px(200.0);
        }),
    );
    let n = layout_counting(&mut dom, Some(v), 1024.0);
    eprintln!("[case 33] dispatches of the vertical block on this main: {n}");
    let mut case = Case::new("case 33");
    case.eq("item's used width", border_width(&dom, item), 50.0);
    case.count("dispatches of the vertical block (main's, §7.8)", n, n);
    case.done();
}

/// Case 34: an `inline-grid` atomic in a run is measured by the grid measure, which writes no
/// style: the item's `display` stays as set (`collect_grid_items` classifies on a local copy).
#[test]
fn case34_inline_grid_measure_writes_no_style() {
    let fonts = FontDatabase::new();
    let mut dom = EcsDom::new();
    let d = el(&mut dom, None, "div", st(Display::Block));
    let g = el(&mut dom, Some(d), "span", st(Display::InlineGrid));
    let i = el(
        &mut dom,
        Some(g),
        "i",
        with(Display::Inline, |s| s.width = px(20.0)),
    );
    let before = snapshot(&dom, d);
    let m = compute_intrinsic_sizes(&mut dom, d, &env(&fonts));
    let mut case = Case::new("case 34");
    case.eq("min of D", m.min_content, 20.0);
    case.eq("max of D", m.max_content, 20.0);
    let display = dom.world().get::<&ComputedStyle>(i).map(|s| s.display).ok();
    case.holds(
        "the <i>'s display is still inline",
        display == Some(Display::Inline),
    );
    case.holds("tree equal", before == snapshot(&dom, d));
    case.done();
}

/// Case 39 (guard), flex half: a flex container's and a float's specified size clamped by the
/// box's own limits (CSS 2 §10.4, §10.7), at the two sites D36 moves into
/// `definite_content_size`.
#[test]
fn case39_own_limits_clamp_flex_height() {
    let mut case = Case::new("case 39");
    let flexes: [(&str, Edit, (f32, f32)); 2] = [
        (
            "flex border-box padding-top 10, height 50%, max-height 60",
            |s| {
                s.box_sizing = BoxSizing::BorderBox;
                s.padding.top = px(10.0);
                s.height = pct(50.0);
                s.max_height = px(60.0);
            },
            (50.0, 25.0),
        ),
        (
            "flex height 20, min-height 40",
            |s| {
                s.height = px(20.0);
                s.min_height = px(40.0);
            },
            (40.0, 20.0),
        ),
    ];
    for (what, edit, (container, item)) in flexes {
        let mut dom = EcsDom::new();
        let outer = el(
            &mut dom,
            None,
            "div",
            with(Display::Block, |s| {
                s.width = px(200.0);
                s.height = px(200.0);
            }),
        );
        let flex = el(
            &mut dom,
            Some(outer),
            "div",
            with(Display::Flex, |s| {
                s.flex_direction = FlexDirection::Column;
                edit(s);
            }),
        );
        let it = el(
            &mut dom,
            Some(flex),
            "div",
            with(Display::Block, |s| s.height = pct(50.0)),
        );
        layout_counting(&mut dom, None, 1024.0);
        case.eq(
            &format!("{what}: container height"),
            content_size(&dom, flex).1,
            container,
        );
        case.eq(
            &format!("{what}: item height"),
            content_size(&dom, it).1,
            item,
        );
    }
    case.done();
}

/// Case 39 (guard), float half: a float's specified width clamped by its own limits.
#[test]
fn case39_own_limits_clamp_float_width() {
    let mut case = Case::new("case 39");
    let floats: [(&str, Edit, f32); 2] = [
        (
            "float border-box padding-left 10, width 50%, max-width 60",
            |s| {
                s.box_sizing = BoxSizing::BorderBox;
                s.padding.left = px(10.0);
                s.width = pct(50.0);
                s.max_width = px(60.0);
            },
            50.0,
        ),
        (
            "float width 20, min-width 40",
            |s| {
                s.width = px(20.0);
                s.min_width = px(40.0);
            },
            40.0,
        ),
    ];
    for (what, edit, want) in floats {
        let mut dom = EcsDom::new();
        let outer = el(
            &mut dom,
            None,
            "div",
            with(Display::Block, |s| {
                s.width = px(200.0);
                s.height = px(200.0);
            }),
        );
        let f = el(
            &mut dom,
            Some(outer),
            "div",
            with(Display::Block, |s| {
                s.float = Float::Left;
                s.height = px(10.0);
                edit(s);
            }),
        );
        layout_counting(&mut dom, None, 1024.0);
        case.eq(
            &format!("{what}: content width"),
            content_size(&dom, f).0,
            want,
        );
    }
    case.done();
}

/// Case 41 ≡: each flex item contributes its outer size by the box rule, margins once (CSS
/// Flexbox 1 §9.9.1; CSS Sizing 3 §5.2): `min-width: 100px` plus 10 of margins each.
#[test]
fn case41_flex_item_margins_counted_once() {
    let fonts = FontDatabase::new();
    let build = |dom: &mut EcsDom| {
        let d = el(dom, None, "div", st(Display::Block));
        let f = el(
            dom,
            Some(d),
            "span",
            with(Display::InlineFlex, |s| {
                s.flex_direction = FlexDirection::Row;
                s.flex_wrap = FlexWrap::Nowrap;
            }),
        );
        for _ in 0..2 {
            let item = el(
                dom,
                Some(f),
                "div",
                with(Display::Block, |s| {
                    s.margin_left = px(5.0);
                    s.margin_right = px(5.0);
                    s.min_width = px(100.0);
                }),
            );
            let t = dom.create_text_ownerless_fixture("x");
            dom.append_child(item, t);
        }
        (d, f)
    };
    let mut case = Case::new("case 41");
    let mut dom = EcsDom::new();
    let (d, f) = build(&mut dom);
    let mf = compute_intrinsic_sizes(&mut dom, f, &env(&fonts));
    let md = compute_intrinsic_sizes(&mut dom, d, &env(&fonts));
    case.eq("F min", mf.min_content, 220.0);
    case.eq("F max", mf.max_content, 220.0);
    case.eq("D min", md.min_content, 220.0);
    case.eq("D max", md.max_content, 220.0);
    for (width, want) in [(0.0, md.min_content), (100_000.0, md.max_content)] {
        let mut dom = EcsDom::new();
        let (_, f) = build(&mut dom);
        layout_counting(&mut dom, None, width);
        let mb = dom
            .world()
            .get::<&LayoutBox>(f)
            .map_or(f32::NAN, |lb| lb.margin_box().size.width);
        case.eq(&format!("≡ F's line at width {width}"), mb, want);
    }
    case.done();
}

/// Case 25 (layout half, second fixture): where the orchestrator places P, an auto-width
/// `inline-block` of height 30 holding an image with `height: 100px; max-height: 100%`. The
/// image is 60 wide (30 high through the ratio, CSS 2 §10.3.2, §10.7), and P fits it.
#[test]
fn case25_inline_block_placed_round_a_limited_image() {
    let mut dom = EcsDom::new();
    let d = el(&mut dom, None, "div", st(Display::Block));
    let p = el(
        &mut dom,
        Some(d),
        "span",
        with(Display::InlineBlock, |s| s.height = px(30.0)),
    );
    let img = el(
        &mut dom,
        Some(p),
        "img",
        with(Display::InlineBlock, |s| {
            s.height = px(100.0);
            s.max_height = pct(100.0);
        }),
    );
    dom.set_image_fixture(
        img,
        Some(ImageData {
            pixels: vec![0u8; 60 * 30 * 4].into(),
            width: 60,
            height: 30,
        }),
    );
    layout_counting(&mut dom, None, 1024.0);
    let mut case = Case::new("case 25 (layout)");
    case.eq("P placed width", border_width(&dom, p), 60.0);
    case.done();
}

/// The percentage reference reaches the block measure: in a block 200 high, an auto-width
/// `inline-block` of `height: 50%` holds a 60×30 picture of `height: 100%`. The picture is 100
/// high, so 200 wide through its ratio, and the inline-block is fitted to it.
/// Without the reference the measure would give the picture's natural width, 60.
#[test]
fn block_measure_gets_the_percentage_reference() {
    let mut dom = EcsDom::new();
    let d = el(
        &mut dom,
        None,
        "div",
        with(Display::Block, |s| s.height = px(200.0)),
    );
    let p = el(
        &mut dom,
        Some(d),
        "span",
        with(Display::InlineBlock, |s| s.height = pct(50.0)),
    );
    let img = el(
        &mut dom,
        Some(p),
        "img",
        with(Display::InlineBlock, |s| s.height = pct(100.0)),
    );
    dom.set_image_fixture(
        img,
        Some(ImageData {
            pixels: vec![0u8; 60 * 30 * 4].into(),
            width: 60,
            height: 30,
        }),
    );
    layout_counting(&mut dom, None, 1024.0);
    assert_eq!(content_size(&dom, img), (200.0, 100.0));
    assert_eq!(content_size(&dom, p), (200.0, 100.0));
}

/// The fixed term of a mixed `column-gap` counts in the flex measure; its percentage is cyclic
/// (CSS Sizing 3 §5.2.1).
#[test]
fn intrinsic_flex_gap_keeps_the_fixed_term() {
    use elidex_plugin::{
        css_resolve::resolve_non_negative_dimension, CalcExpr, CssValue, LengthUnit,
    };
    let gap = resolve_non_negative_dimension(
        &CssValue::Calc(Box::new(CalcExpr::Add(
            Box::new(CalcExpr::Percentage(10.)),
            Box::new(CalcExpr::Length(10., LengthUnit::Px)),
        ))),
        &elidex_plugin::ResolveContext::default(),
    );
    let fonts = FontDatabase::new();
    let mut dom = EcsDom::new();
    let d = el(
        &mut dom,
        None,
        "div",
        with(Display::Flex, |s| {
            s.column_gap = elidex_plugin::Gap::Value(gap);
        }),
    );
    ib(&mut dom, d, 20.);
    ib(&mut dom, d, 20.);
    let sizes = compute_intrinsic_sizes(&mut dom, d, &env(&fonts));
    assert_eq!((sizes.min_content, sizes.max_content), (50., 50.));
}

#[test]
fn adjacent_text_contributes_one_flex_item_gap_on_each_side() {
    let fonts = FontDatabase::new();
    let mut dom = EcsDom::new();
    let flex = el(
        &mut dom,
        None,
        "div",
        with(Display::Flex, |s| {
            s.column_gap = elidex_plugin::Gap::Value(px(10.));
        }),
    );
    ib(&mut dom, flex, 20.);
    let a = dom.create_text_ownerless_fixture("A");
    let comment = dom.create_comment_ownerless_fixture("ignored");
    let b = dom.create_text_ownerless_fixture("B");
    for node in [a, comment, b] {
        assert!(dom.append_child(flex, node));
    }
    ib(&mut dom, flex, 20.);
    let with_gap = compute_intrinsic_sizes(&mut dom, flex, &env(&fonts));
    dom.world_mut()
        .get::<&mut ComputedStyle>(flex)
        .unwrap()
        .column_gap = elidex_plugin::Gap::Value(px(0.));
    let without_gap = compute_intrinsic_sizes(&mut dom, flex, &env(&fonts));
    assert_eq!(with_gap.min_content, without_gap.min_content + 20.);
    assert_eq!(with_gap.max_content, without_gap.max_content + 20.);
}

#[test]
fn form_feed_counts_as_an_item_but_document_white_space_does_not() {
    let fonts = FontDatabase::new();
    for (text, gaps) in [("\x0c", 2.), (" \r\n\t", 1.)] {
        let measure = |gap| {
            let mut dom = EcsDom::new();
            let flex = el(
                &mut dom,
                None,
                "div",
                with(Display::Flex, |s| {
                    s.column_gap = elidex_plugin::Gap::Value(px(gap));
                }),
            );
            ib(&mut dom, flex, 20.);
            let key = dom.create_text_ownerless_fixture(text);
            assert!(dom.append_child(flex, key));
            ib(&mut dom, flex, 20.);
            compute_intrinsic_sizes(&mut dom, flex, &env(&fonts))
        };
        let before = measure(0.);
        let after = measure(10.);
        assert_eq!(after.min_content, before.min_content + gaps * 10.);
        assert_eq!(after.max_content, before.max_content + gaps * 10.);
    }
}

#[test]
fn direct_text_probe_preserves_old_keys_until_definitive_rejoin() {
    use elidex_ecs::{ColumnFlowSlice, Placement};
    use elidex_layout_block::{LayoutInput, PercentageBasis, Probe};
    use elidex_plugin::CssSize;
    let fonts = FontDatabase::new();
    let empty = FontDatabase::from_fixtures(&[], "");
    for display in [Display::Flex, Display::Grid] {
        let mut dom = EcsDom::new();
        let parent = el(&mut dom, None, "div", st(display));
        let first = dom.create_text_ownerless_fixture("A");
        assert!(dom.append_child(parent, first));
        let separator = el(&mut dom, Some(parent), "i", st(Display::None));
        let second = dom.create_text_ownerless_fixture("B");
        assert!(dom.append_child(parent, second));
        let run = |dom: &mut EcsDom, db: &FontDatabase, probe| {
            let basis = PercentageBasis::horizontal(CssSize::width_only(300.));
            let input = LayoutInput {
                probe,
                ..LayoutInput::probe(&env(db), basis, 300.)
            };
            DISPATCH.layout(dom, parent, &input);
        };
        run(&mut dom, &fonts, Probe::No);
        let flow = |dom: &EcsDom, key| {
            dom.world()
                .get::<&InlineFlow>(key)
                .ok()
                .map(|f| (*f).clone())
        };
        let a = flow(&dom, first).unwrap();
        let b = flow(&dom, second).unwrap();
        assert!(dom.remove_child(parent, separator));
        dom.put_output(
            parent,
            ColumnFlowSlice {
                flow_groups: Vec::new(),
                laid_out: vec![first],
            },
            Placement::Definitive,
        );
        for db in [&empty, &fonts] {
            run(&mut dom, db, Probe::Layout);
            assert_eq!(
                dom.output::<ColumnFlowSlice>(parent).unwrap().laid_out,
                [first]
            );
            assert_eq!(flow(&dom, first).as_ref(), Some(&a));
            assert_eq!(flow(&dom, second).as_ref(), Some(&b));
        }
        run(&mut dom, &fonts, Probe::No);
        assert!(flow(&dom, first).is_some());
        assert!(flow(&dom, second).is_none());
        assert!(dom.output::<ColumnFlowSlice>(parent).is_none());
        let joined = flow(&dom, first).unwrap();
        assert!(dom.insert_before(parent, separator, second));
        run(&mut dom, &fonts, Probe::No);
        assert_eq!(flow(&dom, second).unwrap(), b);
        assert!(dom.remove_child(parent, separator));
        for kind in [Display::Block, display, Display::Block, display] {
            dom.world()
                .get::<&mut ComputedStyle>(parent)
                .unwrap()
                .display = kind;
            run(&mut dom, &fonts, Probe::No);
            let once = flow(&dom, first).unwrap();
            run(&mut dom, &fonts, Probe::No);
            assert_eq!(flow(&dom, first).unwrap(), once);
            assert!(flow(&dom, second).is_none());
            if kind == display {
                assert_eq!(once, joined);
            }
        }
        dom.set_text_data(first, " ");
        dom.set_text_data(second, "\t");
        run(&mut dom, &fonts, Probe::Layout);
        assert_eq!(flow(&dom, first).as_ref(), Some(&joined));
        run(&mut dom, &fonts, Probe::No);
        assert!(flow(&dom, first).is_none());
        dom.set_text_data(second, "B");
        run(&mut dom, &fonts, Probe::No);
        assert!(flow(&dom, first).is_some());
        assert!(flow(&dom, second).is_none());
        assert!(dom.remove_child(parent, first));
        run(&mut dom, &fonts, Probe::No);
        assert!(flow(&dom, second).is_some());
        for key in [first, second] {
            assert!(!dom.world().satisfies::<&LayoutBox>(key));
            assert!(!dom.world().satisfies::<&ComputedStyle>(key));
        }
    }
}

#[test]
fn direct_text_intrinsic_gaps_preserve_element_boundaries() {
    use elidex_plugin::{GridAutoFlow, Position};
    let fonts = FontDatabase::new();
    for display in [Display::Flex, Display::Grid] {
        for (separator, gaps) in [
            (None, 0.),
            (Some(Position::Static), 1.),
            (Some(Position::Absolute), 1.),
            (Some(Position::Relative), 2.),
        ] {
            let mut dom = EcsDom::new();
            let parent = el(
                &mut dom,
                None,
                "div",
                with(display, |s| {
                    s.grid_auto_flow = GridAutoFlow::Column;
                    s.column_gap = elidex_plugin::Gap::Value(px(10.));
                }),
            );
            let first = dom.create_text_ownerless_fixture("");
            let a = dom.create_text_ownerless_fixture("A");
            assert!(dom.append_child(parent, first));
            assert!(dom.append_child(parent, a));
            if let Some(position) = separator {
                let kind = if position == Position::Static {
                    Display::None
                } else {
                    Display::Block
                };
                el(
                    &mut dom,
                    Some(parent),
                    "i",
                    with(kind, |s| s.position = position),
                );
            } else {
                let comment = dom.create_comment_ownerless_fixture("nothing");
                assert!(dom.append_child(parent, comment));
            }
            let b = dom.create_text_ownerless_fixture("B");
            assert!(dom.append_child(parent, b));
            let after = compute_intrinsic_sizes(&mut dom, parent, &env(&fonts));
            dom.world()
                .get::<&mut ComputedStyle>(parent)
                .unwrap()
                .column_gap = elidex_plugin::Gap::Value(px(0.));
            let before = compute_intrinsic_sizes(&mut dom, parent, &env(&fonts));
            assert!(before.min_content > 0.);
            for (small, large) in [
                (before.min_content, after.min_content),
                (before.max_content, after.max_content),
            ] {
                assert!(
                    (large - small - gaps * 10.).abs() < 0.01,
                    "{display:?} {separator:?} {small} {large}"
                );
            }
        }
    }
}

#[test]
fn direct_text_split_and_single_nodes_have_the_same_intrinsic_sizes() {
    let fonts = FontDatabase::new();
    for display in [Display::Flex, Display::Grid] {
        let measure = |parts: &[&str]| {
            let mut dom = EcsDom::new();
            let parent = el(&mut dom, None, "div", st(display));
            for &part in parts {
                let node = dom.create_text_ownerless_fixture(part);
                assert!(dom.append_child(parent, node));
            }
            let sizes = compute_intrinsic_sizes(&mut dom, parent, &env(&fonts));
            (sizes.min_content, sizes.max_content)
        };
        assert_eq!(measure(&["", "word ", "word"]), measure(&["word word"]));
    }
}

#[test]
fn direct_text_projected_slot_pair_separates_items_before_filtering() {
    use elidex_ecs::{PseudoElementMarker, ShadowRootMode};
    use elidex_plugin::{GridAutoFlow, Position};
    let fonts = FontDatabase::new();
    for display in [Display::Flex, Display::Grid] {
        for (position, gaps) in [(Position::Absolute, 1.), (Position::Relative, 2.)] {
            let mut dom = EcsDom::new();
            let host = el(
                &mut dom,
                None,
                "div",
                with(display, |s| s.grid_auto_flow = GridAutoFlow::Column),
            );
            let root = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
            let a = dom.create_text_ownerless_fixture("A");
            assert!(dom.append_child(root, a));
            let slot = el(&mut dom, Some(root), "slot", st(Display::Contents));
            let before = dom.create_text_ownerless_fixture("");
            dom.mark_pseudo_element(before, slot, PseudoElementMarker::Before);
            dom.world_mut()
                .insert_one(before, with(Display::Block, |s| s.position = position))
                .unwrap();
            assert!(dom.append_child(slot, before));
            let b = dom.create_text_ownerless_fixture("B");
            assert!(dom.append_child(host, b));
            dom.prepare_slot_projections();
            assert_eq!(
                elidex_layout_block::items::item_children(&dom, host),
                [a, before, b]
            );
            let small = compute_intrinsic_sizes(&mut dom, host, &env(&fonts));
            dom.world()
                .get::<&mut ComputedStyle>(host)
                .unwrap()
                .column_gap = elidex_plugin::Gap::Value(px(10.));
            let large = compute_intrinsic_sizes(&mut dom, host, &env(&fonts));
            assert!((large.max_content - small.max_content - 10. * gaps).abs() < 0.01);
        }
    }
}

/// CSS Grid 2 §9: only the 40px descendant contributes on the inherited axis.
/// Query both ancestors by entity, including after the subgrid has been placed.
#[test]
fn inherited_column_ignores_the_items_width_and_limits_on_each_measurement() {
    use elidex_plugin::{GridTrackList, JustifyContent};
    let fonts = FontDatabase::new();
    for (width, min, max) in [(90., 70., 110.), (15., 10., 20.)] {
        let mut dom = EcsDom::new();
        let container = || {
            with(Display::Grid, |s| {
                s.justify_content = JustifyContent::FlexStart;
            })
        };
        let outer = el(&mut dom, None, "div", container());
        let parent = el(&mut dom, Some(outer), "div", container());
        let mut stated = container();
        stated.grid_template_columns = GridTrackList::Subgrid { line_names: vec![] };
        stated.width = px(width);
        stated.min_width = px(min);
        stated.max_width = px(max);
        let item = el(&mut dom, Some(parent), "div", stated.clone());
        el(
            &mut dom,
            Some(item),
            "div",
            with(Display::Block, |s| {
                s.width = px(40.);
                s.height = px(10.);
            }),
        );
        let measure = |dom: &mut EcsDom| {
            for ancestor in [parent, outer] {
                let sizes = compute_intrinsic_sizes(dom, ancestor, &env(&fonts));
                assert_eq!((sizes.min_content, sizes.max_content), (40., 40.));
            }
        };
        measure(&mut dom);
        layout_tree(&mut dom, Size::new(300., 200.), &fonts);
        assert_eq!(
            (border_width(&dom, parent), border_width(&dom, item)),
            (40., 40.)
        );
        measure(&mut dom);
        assert_eq!(*dom.world().get::<&ComputedStyle>(item).unwrap(), stated);
    }
}
