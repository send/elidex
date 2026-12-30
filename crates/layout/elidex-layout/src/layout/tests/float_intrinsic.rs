//! The content sizes of a block container with floats, read through the box that holds it (CSS
//! Sizing 3 §2.1; CSS 2 §9.5, §9.5.1 and §9.5.2), and where layout puts the floats at that size.

use super::column_flex_cross::Page;
use super::*;
use std::fmt::Write as _;

/// A box with its declarations and its children, or a text node.
enum Node {
    Box(String, Vec<Node>),
    Text(&'static str),
}

/// A 20px high box with `css` and no children.
fn leaf(css: &str) -> Node {
    Node::Box(format!("height:20px;{css}"), Vec::new())
}

/// A box with `css` around `children`.
fn wrap<const N: usize>(css: &str, children: [Node; N]) -> Node {
    Node::Box(css.into(), children.into())
}

fn left(width: u32) -> Node {
    leaf(&format!("float:left;width:{width}px"))
}

fn right(width: u32) -> Node {
    leaf(&format!("float:right;width:{width}px"))
}

/// An `inline-block`, so an inline run of a known width.
fn inline(width: u32) -> Node {
    leaf(&format!("display:inline-block;width:{width}px"))
}

/// A block that establishes a formatting context.
fn context(width: u32) -> Node {
    wrap("overflow:hidden", [leaf(&format!("width:{width}px"))])
}

/// The box whose width is read.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Holder {
    InlineBlock,
    /// A grid with one `max-content` column.
    Grid,
    /// An item of a 1px wide row flex container, at its automatic minimum size: its
    /// min-content size.
    FlexItem,
    Float,
}

struct LaidOut {
    page: Page,
    holder: Entity,
    /// The floats in the holder, in tree order.
    floats: Vec<Entity>,
}

impl Holder {
    /// `children` in this holder, in a box with `css`.
    fn lay_out(self, css: &str, children: &[Node]) -> LaidOut {
        let mut page = Page::new();
        let mut parent = page.add(page.body, css);
        if self == Self::FlexItem {
            parent = page.add(parent, "display:flex;width:1px");
        }
        let holder = page.add(
            parent,
            match self {
                Self::InlineBlock => "display:inline-block",
                Self::Grid => "display:inline-grid;grid-template-columns:max-content",
                Self::FlexItem => "",
                Self::Float => "float:left",
            },
        );
        // The item of the grid is the block container that is measured.
        let container = match self {
            Self::Grid => page.add(holder, ""),
            _ => holder,
        };
        let mut floats = Vec::new();
        add(&mut page, container, children, &mut floats);
        page.layout();
        LaidOut {
            page,
            holder,
            floats,
        }
    }
}

fn add(page: &mut Page, parent: Entity, children: &[Node], floats: &mut Vec<Entity>) {
    for child in children {
        match child {
            Node::Box(css, children) => {
                let node = page.add(parent, css);
                if css.contains("float:") {
                    floats.push(node);
                }
                add(page, node, children, floats);
            }
            Node::Text(text) => {
                let node = page.dom.create_text_ownerless_fixture(*text);
                assert!(page.dom.append_child(parent, node));
            }
        }
    }
}

impl LaidOut {
    fn size(&self) -> Size {
        get_layout(&self.page.dom, self.holder).border_box().size
    }

    /// `[x, y]` of the margin box of each float, from the content box of the holder.
    fn positions(&self) -> Vec<[f32; 2]> {
        let origin = get_layout(&self.page.dom, self.holder).content.origin;
        self.floats
            .iter()
            .map(|&float| {
                let at = get_layout(&self.page.dom, float).margin_box().origin;
                [at.x - origin.x, at.y - origin.y]
            })
            .collect()
    }
}

/// Every difference, so that one run shows all the values.
#[derive(Default)]
struct Differences(String);

impl Differences {
    fn check(&mut self, what: &str, got: f32, want: f32) {
        if (got - want).abs() >= 0.05 {
            write!(self.0, "\n  {what}: got {got}, want {want}").unwrap();
        }
    }

    #[track_caller]
    fn done(self) {
        assert!(self.0.is_empty(), "differences:{}", self.0);
    }
}

/// What the children are, the children, their max-content size and their min-content size.
type Case = (&'static str, Vec<Node>, f32, f32);

#[track_caller]
fn check(cases: &[Case]) {
    check_in("", cases);
}

/// [`check`] with `css` on the box around the holder.
#[track_caller]
fn check_in(css: &str, cases: &[Case]) {
    let mut differences = Differences::default();
    for (what, children, max, min) in cases {
        for (holder, want) in [
            (Holder::InlineBlock, max),
            (Holder::Grid, max),
            (Holder::FlexItem, min),
        ] {
            let got = holder.lay_out(css, children).size().width;
            differences.check(&format!("{what}, {holder:?}"), got, *want);
        }
    }
    differences.done();
}

/// The floats that no `clear` parts.
fn side_by_side() -> Vec<Case> {
    vec![
        ("left, right", vec![left(40), right(60)], 100., 60.),
        ("left, left", vec![left(40), left(60)], 100., 60.),
        (
            "a navigation bar",
            vec![left(50), left(60), left(70)],
            180.,
            70.,
        ),
        // 20 + 40 + 60.
        (
            "padding, left",
            vec![wrap("padding-left:20px", [left(40)]), left(60)],
            120.,
            60.,
        ),
        (
            "padding, right",
            vec![wrap("padding-right:20px", [right(40)]), right(60)],
            120.,
            60.,
        ),
        (
            "margin, border and padding, left",
            vec![
                wrap(
                    "margin-left:5px;border-left:3px solid;padding-left:20px",
                    [left(40)],
                ),
                left(60),
            ],
            128.,
            68.,
        ),
        (
            "margin, border and padding, right",
            vec![
                wrap(
                    "margin-right:5px;border-right:3px solid;padding-right:20px",
                    [right(40)],
                ),
                right(60),
            ],
            128.,
            68.,
        ),
        // 20 + 10 + 40 + 60.
        (
            "two levels",
            vec![
                wrap("padding-left:20px", [wrap("padding-left:10px", [left(40)])]),
                left(60),
            ],
            130.,
            70.,
        ),
        // The float before the wrapper reaches 30 into its content, past the padding of 20.
        (
            "a float before the wrapper and one in it",
            vec![left(50), wrap("padding-left:20px", [left(40)]), left(60)],
            150.,
            60.,
        ),
        // It ends in the padding.
        (
            "a float narrower than the padding",
            vec![left(10), wrap("padding-left:20px", [left(40)]), left(60)],
            120.,
            60.,
        ),
        (
            "floats of both sides around a wrapper",
            vec![
                left(10),
                right(30),
                wrap("padding:0 20px", [left(40), right(50)]),
            ],
            140.,
            90.,
        ),
    ]
}

#[test]
fn floats_side_by_side_add_up() {
    check(&side_by_side());
}

/// Layout puts the floats that the size counts side by side at one block position, each after
/// the other and inside the holder, when the holder is as wide as that size.
#[test]
fn layout_puts_the_counted_floats_side_by_side() {
    let mut differences = Differences::default();
    for (what, children, max, _) in side_by_side() {
        for holder in [Holder::InlineBlock, Holder::Grid] {
            let laid_out = holder.lay_out("", &children);
            differences.check(&format!("{what}, {holder:?}"), laid_out.size().width, max);
            assert!(laid_out.floats.len() > 1);
            for (index, [_, y]) in laid_out.positions().into_iter().enumerate() {
                differences.check(&format!("{what}, {holder:?}, y of float {index}"), y, 0.);
            }
            let mut spans: Vec<[f32; 2]> = (laid_out.floats.iter().zip(laid_out.positions()))
                .map(|(&float, [x, _])| {
                    let width = get_layout(&laid_out.page.dom, float)
                        .margin_box()
                        .size
                        .width;
                    [x, x + width]
                })
                .collect();
            spans.sort_by(|a, b| a[0].total_cmp(&b[0]));
            let apart = spans.windows(2).all(|pair| pair[0][1] <= pair[1][0] + 0.05);
            assert!(
                apart && spans[spans.len() - 1][1] <= max + 0.05,
                "{what}, {holder:?}: {spans:?}"
            );
        }
    }
    differences.done();
}

/// The rounded sum of the widths, less those of the first floats, can be a little less than the
/// last one. It fits all the same.
#[test]
fn floats_with_fractional_widths_fit_in_their_sum() {
    let mut differences = Differences::default();
    let widths = ["33.3px", "44.7px", "50.1px", "61.4px", "28.35px"];
    for side in ["left", "right"] {
        for first in 0..widths.len() {
            for second in (0..widths.len()).filter(|&second| second != first) {
                for third in (0..widths.len()).filter(|&third| third != first && third != second) {
                    let children = [first, second, third]
                        .map(|index| leaf(&format!("float:{side};width:{}", widths[index])));
                    let laid_out = Holder::InlineBlock.lay_out("", &children);
                    for (index, [_, y]) in laid_out.positions().into_iter().enumerate() {
                        let what = format!("{side}, {first} {second} {third}, y of float {index}");
                        differences.check(&what, y, 0.);
                    }
                }
            }
        }
    }
    differences.done();
}

#[test]
fn clear_ends_the_floats_of_its_sides() {
    let cleared = |side: &str, float: &str| {
        vec![
            left(40),
            right(30),
            leaf(&format!("float:{float};clear:{side};width:60px")),
        ]
    };
    let before = |side: &str, css: &str, child: Node| {
        vec![
            left(40),
            right(30),
            wrap(&format!("clear:{side};{css}"), [child]),
        ]
    };
    check(&[
        // On a float: with the float of the other side, or alone.
        ("left on a left float", cleared("left", "left"), 90., 60.),
        ("right on a left float", cleared("right", "left"), 100., 60.),
        ("both on a left float", cleared("both", "left"), 70., 60.),
        ("left on a right float", cleared("left", "right"), 90., 60.),
        // On a block: its run is beside the floats that are left.
        ("left on a block", before("left", "", inline(60)), 90., 60.),
        (
            "right on a block",
            before("right", "", inline(60)),
            100.,
            60.,
        ),
        ("both on a block", before("both", "", inline(80)), 80., 80.),
        // On a block that establishes a formatting context.
        (
            "left on a context",
            before("left", "overflow:hidden", leaf("width:60px")),
            90.,
            60.,
        ),
        (
            "right on a context",
            before("right", "overflow:hidden", leaf("width:60px")),
            100.,
            60.,
        ),
        (
            "both on a context",
            before("both", "overflow:hidden", leaf("width:80px")),
            80.,
            80.,
        ),
        // On a block of a definite inline size.
        (
            "both on a definite block",
            vec![left(40), leaf("clear:both;width:10px"), left(60)],
            60.,
            60.,
        ),
        // In a box that shares the floats: what follows the box is below them too.
        (
            "both in a wrapper",
            vec![left(40), wrap("", [leaf("clear:both")]), left(60)],
            60.,
            60.,
        ),
        (
            "both in a definite wrapper",
            vec![
                left(40),
                right(30),
                wrap("width:10px", [leaf("clear:both"), right(25)]),
                left(60),
            ],
            70.,
            60.,
        ),
    ]);
}

#[test]
fn runs_and_formatting_contexts_are_beside_the_floats() {
    check(&[
        ("float, inline", vec![left(40), inline(60)], 100., 60.),
        ("inline, float", vec![inline(60), left(40)], 60., 60.),
        (
            "a run between floats",
            vec![left(40), inline(60), right(30)],
            100.,
            60.,
        ),
        (
            "both sides, inline",
            vec![left(40), right(30), inline(60)],
            130.,
            60.,
        ),
        ("a media object", vec![left(40), context(100)], 140., 100.),
        (
            "float, context, float",
            vec![left(40), context(100), left(120)],
            160.,
            120.,
        ),
        // The run in the block is beside the float; the edges of the block are under it.
        (
            "float, block with a run",
            vec![left(40), wrap("", [inline(60)])],
            100.,
            60.,
        ),
        (
            "float, padded block with a run",
            vec![left(40), wrap("padding-left:30px", [inline(60)])],
            100.,
            90.,
        ),
        (
            "float, context in a padded block",
            vec![left(40), wrap("padding-left:30px", [context(60)])],
            100.,
            90.,
        ),
        (
            "float in a block, run after it",
            vec![wrap("padding-left:20px", [left(40)]), inline(60)],
            120.,
            60.,
        ),
        // A maximum size limits the block, not the float outside it.
        (
            "float, block with a maximum",
            vec![left(40), wrap("max-width:50px", [inline(60)])],
            50.,
            50.,
        ),
        (
            "floats and a clearfix",
            vec![
                wrap("", [left(40), left(60), leaf("clear:both")]),
                wrap("", [inline(30)]),
            ],
            100.,
            60.,
        ),
    ]);
}

#[test]
fn a_definite_block_lies_under_the_floats() {
    check(&[
        ("narrower", vec![left(40), leaf("width:30px")], 40., 40.),
        ("wider", vec![left(40), leaf("width:60px")], 60., 60.),
        // Its run does not set its size.
        (
            "with a run",
            vec![left(40), wrap("width:60px", [inline(80)])],
            60.,
            60.,
        ),
        (
            "beside both sides",
            vec![left(40), right(30), leaf("width:50px")],
            70.,
            50.,
        ),
    ]);
}

/// A float at the start side of a definite box is beside those outside it; one at the end side
/// hangs on the edge of the box.
///
/// Layout does the same in the first two pages. In a holder as wide as the box, 100px, both
/// margin boxes of the later float are at `[0, 20]`, with the float in the box at `[0, 0]` and at
/// `[60, 0]`; 120px put the later float of the first page at `[40, 0]`.
#[test]
fn the_floats_of_a_definite_block() {
    check(&[
        (
            "a left float in it",
            vec![wrap("width:100px", [left(40)]), left(80)],
            120.,
            100.,
        ),
        (
            "a right float in it",
            vec![wrap("width:100px", [right(40)]), left(80)],
            100.,
            100.,
        ),
        (
            "a right float in it, a right float after it",
            vec![wrap("width:50px", [right(40)]), right(80)],
            80.,
            80.,
        ),
        (
            "a padded box",
            vec![wrap("width:100px;padding-left:20px", [left(40)]), left(80)],
            140.,
            120.,
        ),
        // The auto box takes the float out of the definite one, not to the end side.
        (
            "an auto box in it",
            vec![
                wrap("width:100px", [wrap("", [left(40), right(50)])]),
                left(80),
            ],
            120.,
            100.,
        ),
        (
            "with a right float before it",
            vec![right(70), wrap("width:50px", [left(40)])],
            110.,
            70.,
        ),
    ]);
}

/// What the floats took before a `clear` counts, also where the box that holds them is narrower.
#[test]
fn a_clear_in_a_block_does_not_lower_what_the_floats_took() {
    check(&[
        (
            "in a definite box",
            vec![
                right(70),
                wrap("width:50px", [left(40), leaf("clear:both")]),
            ],
            110.,
            70.,
        ),
        (
            "in a box with a maximum",
            vec![
                right(70),
                wrap("max-width:50px", [left(40), leaf("clear:both")]),
            ],
            110.,
            70.,
        ),
    ]);
}

/// CSS Sizing 3 §5.2.1: a percentage is cyclic only where the container's size depends on the
/// contents.
#[test]
fn percentages_in_a_definite_block_resolve() {
    check(&[
        (
            "a width",
            vec![
                wrap("width:100px", [leaf("float:left;width:50%")]),
                left(80),
            ],
            130.,
            100.,
        ),
        (
            "a margin",
            vec![
                wrap(
                    "width:100px",
                    [leaf("float:left;width:40px;margin-right:10%")],
                ),
                left(80),
            ],
            130.,
            100.,
        ),
        // The box in it is 90 wide.
        (
            "in an auto box",
            vec![
                wrap(
                    "width:100px",
                    [wrap("padding-left:10%", [leaf("float:left;width:50%")])],
                ),
                left(80),
            ],
            135.,
            100.,
        ),
        (
            "in a box without a definite size",
            vec![wrap("", [leaf("float:left;width:50%")]), left(80)],
            80.,
            80.,
        ),
    ]);
}

/// CSS 2 §10.3.3: an `auto` start margin alone puts the box at the end edge.
#[test]
fn a_block_with_auto_margins() {
    check(&[
        (
            "at the end, a right float in it",
            vec![wrap("width:100px;margin-left:auto", [right(40)]), right(80)],
            120.,
            100.,
        ),
        (
            "at the end, a left float in it",
            vec![wrap("width:100px;margin-left:auto", [left(40)]), left(80)],
            100.,
            100.,
        ),
        // In the middle. The later float needs 140 to be beside the one in the box, so this is
        // a known limit of the estimate.
        (
            "in the middle",
            vec![wrap("width:100px;margin:0 auto", [left(40)]), left(80)],
            120.,
            100.,
        ),
    ]);
}

/// The floats that have no room in a narrow block go below the others, also in a wide holder.
#[test]
fn floats_wrap_in_a_block_of_a_limited_size() {
    let gallery = |css: &str| {
        let row = [left(100), left(100), left(100), left(100), left(100)];
        vec![wrap(css, row)]
    };
    let shrunk = |css: &str| {
        let float = wrap("float:left", [inline(60), inline(60)]);
        vec![wrap(css, [float]), left(80)]
    };
    check(&[
        ("a definite size", gallery("width:300px"), 300., 300.),
        ("a maximum size", gallery("max-width:300px"), 300., 100.),
        (
            "in the middle",
            gallery("width:300px;margin:0 auto"),
            300.,
            300.,
        ),
        (
            "a float too wide",
            vec![wrap("width:50px", [left(70)])],
            70.,
            50.,
        ),
        // The float has an automatic size, so it is as wide as the block and not 120.
        (
            "a shrunk float, definite",
            shrunk("width:100px"),
            180.,
            100.,
        ),
        (
            "a shrunk float, maximum",
            shrunk("max-width:100px"),
            180.,
            80.,
        ),
    ]);
}

/// Blocks with a stated size and orthogonal floats nested by turns: a question of the measure
/// lays none of them out, so each is laid out as often as without the question.
#[test]
fn orthogonal_floats_in_definite_blocks_are_laid_out_once() {
    for size in ["width:100px;height:100px", ""] {
        for depth in 1..=4 {
            let mut page = Page::new();
            let mut parent = page.body;
            let mut mode = "vertical-rl";
            for _ in 0..depth {
                let holder = page.add(parent, "display:inline-block");
                let block = page.add(holder, "width:100px;height:100px");
                parent = page.add(block, &format!("float:left;writing-mode:{mode};{size}"));
                mode = if mode == "vertical-rl" {
                    "horizontal-tb"
                } else {
                    "vertical-rl"
                };
            }
            TRACK_CHILD.set(Some(parent));
            TRACK_TOTAL.set(0);
            page.layout();
            assert_eq!(TRACK_TOTAL.get(), 1, "{size:?}, depth {depth}");
        }
    }
    // With a table cell around each block: the two layouts of a cell, and no more. In each of the
    // two, a float of an automatic size asks for its own width too, which lays out the box across
    // its writing mode; in a layout for that question the floats ask nothing. So of the layouts at
    // a depth `2^depth` are for no question, and `2^depth` for that of the float at each level.
    for size in ["width:100px;height:100px", ""] {
        for depth in 1..=4 {
            let mut page = Page::new();
            let mut parent = page.body;
            for _ in 0..depth {
                let holder = page.add(parent, "display:inline-block");
                let table = page.add(holder, "display:table");
                let row = page.add(table, "display:table-row");
                let cell = page.add(row, "display:table-cell");
                let block = page.add(cell, "width:100px;height:100px");
                let float = page.add(
                    block,
                    &format!("float:left;writing-mode:vertical-rl;{size}"),
                );
                parent = page.add(float, "writing-mode:horizontal-tb");
            }
            TRACK_CHILD.set(Some(parent));
            TRACK_TOTAL.set(0);
            page.layout();
            let layouts = TRACK_TOTAL.get();
            let questions = if size.is_empty() { depth } else { 0 };
            assert_eq!(layouts, (1 + questions) << depth, "cells, depth {depth}");
        }
    }
    // A table neither: it counts by its stated size.
    let table = "float:left;writing-mode:vertical-rl;display:table;width:40px;height:20px";
    let laid_out =
        Holder::InlineBlock.lay_out("", &[wrap("width:50px", [wrap(table, [])]), left(60)]);
    assert_eq!(laid_out.size().width, 100.);
    let mut page = Page::new();
    let holder = page.add(page.body, "display:inline-block");
    let block = page.add(holder, "width:50px");
    TRACK_CHILD.set(Some(page.add(block, table)));
    TRACK_TOTAL.set(0);
    page.layout();
    assert_eq!(TRACK_TOTAL.get(), 1, "a table");
}

/// An orthogonal float gives its stated block size, and a table at least its rows.
#[test]
fn an_orthogonal_float_with_a_stated_size() {
    const VERTICAL: &str = "float:left;writing-mode:vertical-rl;height:20px";
    check(&[
        (
            "a block",
            vec![
                leaf(&format!("{VERTICAL};width:40px;padding-left:5px")),
                left(60),
            ],
            105.,
            60.,
        ),
        (
            "with a maximum",
            vec![
                leaf(&format!("{VERTICAL};width:40px;max-width:30px")),
                left(60),
            ],
            90.,
            60.,
        ),
        (
            "a table with a larger row",
            vec![
                wrap(
                    &format!("{VERTICAL};display:table;width:10px;border-spacing:0"),
                    [wrap(
                        "display:table-row",
                        [wrap("display:table-cell;padding:0", [leaf("width:50px")])],
                    )],
                ),
                left(60),
            ],
            110.,
            60.,
        ),
    ]);
}

#[test]
fn a_float_of_no_outer_size_takes_no_room() {
    const NEGATIVE: &str = "float:left;width:20px;margin-left:-50px";
    check(&[
        (
            "between two",
            vec![left(40), leaf(NEGATIVE), left(60)],
            100.,
            60.,
        ),
        (
            "of the outer size zero",
            vec![left(40), leaf("float:left;width:20px;margin-left:-20px")],
            40.,
            40.,
        ),
        // The float in the box ends 30 before the content edge of the holder.
        (
            "in a box with a negative margin",
            vec![wrap("margin-left:-50px", [left(20)]), left(60)],
            60.,
            60.,
        ),
        // Without floats a negative margin makes room for no float.
        (
            "no float before a negative margin",
            vec![wrap("margin-left:-50px", [inline(80)])],
            30.,
            30.,
        ),
        // The box starts 50 before the float ends at 40, so its run is after the float.
        (
            "a float before a negative margin",
            vec![left(40), wrap("margin-left:-50px", [inline(80)])],
            120.,
            40.,
        ),
    ]);
}

/// `float` names a line side, so only the start edge changes with `direction`.
#[test]
fn the_start_edge_follows_the_direction() {
    check_in(
        "direction:rtl",
        &[
            ("left, right", vec![left(40), right(60)], 100., 60.),
            (
                "a left float in a definite box",
                vec![wrap("width:50px", [left(40)]), left(80)],
                80.,
                80.,
            ),
            (
                "a right float in a definite box",
                vec![wrap("width:50px", [right(40)]), right(80)],
                120.,
                80.,
            ),
        ],
    );
}

/// The inline axis of a vertical container is the vertical one, and line-left is its top.
#[test]
fn a_vertical_container_counts_its_floats_down_the_page() {
    let float = |side: &str, css: &str| {
        Node::Box(format!("float:{side};width:20px;height:{css}"), Vec::new())
    };
    let mut differences = Differences::default();
    for (what, children, want) in [
        (
            "left, right",
            vec![float("left", "40px"), float("right", "60px")],
            100.,
        ),
        (
            "padding at the top",
            vec![
                wrap("padding-top:20px", [float("left", "40px")]),
                float("left", "60px"),
            ],
            120.,
        ),
        (
            "a definite box",
            vec![
                wrap(
                    "height:50px",
                    [float("left", "40px"), float("right", "30px")],
                ),
                float("left", "60px"),
            ],
            100.,
        ),
    ] {
        for holder in [Holder::InlineBlock, Holder::Grid] {
            let css = "writing-mode:vertical-rl;width:300px;height:600px";
            let got = holder.lay_out(css, &children).size().height;
            differences.check(&format!("{what}, {holder:?}"), got, want);
        }
    }
    differences.done();
}

#[test]
fn a_float_counts_the_floats_in_it() {
    let mut differences = Differences::default();
    for (what, children, want) in [
        ("left, right", vec![left(40), right(60)], 100.),
        ("float, context", vec![left(40), context(100)], 140.),
    ] {
        let got = Holder::Float.lay_out("", &children).size().width;
        differences.check(what, got, want);
    }
    differences.done();
}

/// The estimate is from above: no block clears the floats before it, and the measure does not
/// know that each float is lower than the one before.
#[test]
fn floats_that_no_clear_ends_all_count() {
    const TEXT: &str = "aaaa aaaa aaaa";
    let paragraph = || [left(40), wrap("", [Node::Text(TEXT)])];
    let children: Vec<Node> = (0..3).flat_map(|_| paragraph()).collect();
    let mut differences = Differences::default();
    for holder in [Holder::InlineBlock, Holder::Grid, Holder::FlexItem] {
        let text = holder.lay_out("", &[Node::Text(TEXT)]).size().width;
        assert!(text > 0.);
        let got = holder.lay_out("", &children).size().width;
        let want = if holder == Holder::FlexItem {
            text.max(40.)
        } else {
            120. + text
        };
        differences.check(&format!("{holder:?}, text {text}"), got, want);
    }
    differences.done();
}
