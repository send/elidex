//! Where floats go on the inline axis when boxes between them and the root of their block
//! formatting context have edges (CSS 2 §9.5.1: rules 1 and 7 name the edges of the float's own
//! containing block, rules 2 and 3 the other floats of the context).

use super::column_flex_cross::Page;
use super::*;
use std::fmt::Write as _;

/// A box with its declarations and its children.
struct Node(String, Vec<Node>);

fn wrap<const N: usize>(css: &str, children: [Node; N]) -> Node {
    Node(css.into(), children.into())
}

/// A 20px high float.
fn float(side: &str, width: u32) -> Node {
    wrap(&format!("float:{side};width:{width}px;height:20px"), [])
}

fn left(width: u32) -> Node {
    float("left", width)
}

fn right(width: u32) -> Node {
    float("right", width)
}

/// A float in a vertical container: `extent` is its size on the inline axis.
fn vertical(side: &str, extent: u32) -> Node {
    wrap(&format!("float:{side};width:20px;height:{extent}px"), [])
}

fn add(page: &mut Page, parent: Entity, nodes: &[Node], floats: &mut Vec<Entity>) {
    for Node(css, children) in nodes {
        let node = page.add(parent, css);
        if css.contains("float:") {
            floats.push(node);
        }
        add(page, node, children, floats);
    }
}

/// The position of the margin box of each float, in tree order, from the content box of a
/// formatting context root with `css`.
fn positions(css: &str, children: &[Node]) -> Vec<[f32; 2]> {
    let mut page = Page::new();
    let root = page.add(page.body, &format!("overflow:hidden;{css}"));
    let mut floats = Vec::new();
    add(&mut page, root, children, &mut floats);
    page.layout();
    let origin = get_layout(&page.dom, root).content.origin;
    floats
        .iter()
        .map(|&float| {
            let at = get_layout(&page.dom, float).margin_box().origin;
            [at.x - origin.x, at.y - origin.y]
        })
        .collect()
}

/// What the children are, the children, and the positions of their floats.
type Case<'a> = (&'a str, Vec<Node>, &'a [[f32; 2]]);

#[track_caller]
fn check(css: &str, cases: &[Case<'_>]) {
    let mut differences = String::new();
    for (what, children, want) in cases {
        let got = positions(css, children);
        let same = got.len() == want.len()
            && got
                .iter()
                .flatten()
                .zip(want.iter().flatten())
                .all(|(a, b)| (a - b).abs() < 0.05);
        if !same {
            write!(differences, "\n  {what}: got {got:?}, want {want:?}").unwrap();
        }
    }
    assert!(differences.is_empty(), "differences:{differences}");
}

const WIDE: &str = "width:960px";

#[test]
fn a_float_is_beside_the_one_in_a_box_with_edges() {
    check(
        WIDE,
        &[
            (
                "padding, left",
                vec![wrap("padding-left:20px", [left(40)]), left(60)],
                &[[20., 0.], [60., 0.]],
            ),
            (
                "padding, right",
                vec![wrap("padding-right:20px", [right(40)]), right(60)],
                &[[900., 0.], [840., 0.]],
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
                &[[28., 0.], [68., 0.]],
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
                &[[892., 0.], [832., 0.]],
            ),
            (
                "two levels, left",
                vec![
                    wrap("padding-left:20px", [wrap("margin-left:10px", [left(40)])]),
                    left(60),
                ],
                &[[30., 0.], [70., 0.]],
            ),
            (
                "two levels, right",
                vec![
                    wrap(
                        "padding-right:20px",
                        [wrap("margin-right:10px", [right(40)])],
                    ),
                    right(60),
                ],
                &[[890., 0.], [830., 0.]],
            ),
        ],
    );
}

#[test]
fn a_float_in_a_box_with_edges_is_beside_the_one_before_the_box() {
    check(
        WIDE,
        &[
            (
                "past the edge of the box, left",
                vec![left(60), wrap("margin-left:50px", [left(40)])],
                &[[0., 0.], [60., 0.]],
            ),
            (
                "past the edge of the box, right",
                vec![right(60), wrap("margin-right:50px", [right(40)])],
                &[[900., 0.], [860., 0.]],
            ),
            (
                "short of the edge of the box, left",
                vec![left(30), wrap("margin-left:50px", [left(40)])],
                &[[0., 0.], [50., 0.]],
            ),
            (
                "short of the edge of the box, right",
                vec![right(30), wrap("margin-right:50px", [right(40)])],
                &[[930., 0.], [870., 0.]],
            ),
            // The box starts 50 before the content edge, so the float ends 10 before it.
            (
                "a negative margin",
                vec![wrap("margin-left:-50px", [left(40)]), left(60)],
                &[[-50., 0.], [0., 0.]],
            ),
        ],
    );
}

#[test]
fn a_right_float_is_at_the_end_edge_of_its_own_container() {
    check(
        WIDE,
        &[
            (
                "a centred box",
                vec![wrap("width:600px;margin:0 auto", [right(100)])],
                &[[680., 0.]],
            ),
            // Rule 3: the left float may not pass the left edge of the right one, so it is below.
            (
                "a narrow box, then a left float",
                vec![wrap("width:100px", [right(40)]), left(80)],
                &[[60., 0.], [0., 20.]],
            ),
            (
                "two levels",
                vec![wrap(
                    "width:300px;padding-left:20px",
                    [wrap("width:200px;margin-left:10px", [right(40), left(50)])],
                )],
                &[[190., 0.], [30., 0.]],
            ),
            // 40 of the box are taken, so 70 do not fit (rule 7).
            (
                "a float too wide for the rest of its box",
                vec![left(40), wrap("width:100px", [left(70)])],
                &[[0., 0.], [0., 20.]],
            ),
        ],
    );
}

/// A float wider than its container goes down only for a float that is in its way: rule 3 for
/// one on the other side, rule 7 for one on its own side that keeps it from the edge of its
/// container. Otherwise it is as high as possible (rule 8) and passes the far edge.
#[test]
fn a_float_wider_than_its_container_goes_down_for_the_floats_in_its_way() {
    let narrow = |margin: u32, side: &str| {
        wrap(
            &format!("width:100px;margin-left:{margin}px"),
            [float(side, 150)],
        )
    };
    check(
        WIDE,
        &[
            (
                "clear of a right float, left",
                vec![right(30), narrow(0, "left")],
                &[[930., 0.], [0., 0.]],
            ),
            (
                "clear of a left float, right",
                vec![left(30), narrow(860, "right")],
                &[[0., 0.], [810., 0.]],
            ),
            (
                "over a right float past the edge, left",
                vec![wrap("width:150px", [right(30)]), narrow(0, "left")],
                &[[120., 0.], [0., 20.]],
            ),
            (
                "over a left float past the edge, right",
                vec![
                    wrap("width:150px;margin-left:810px", [left(30)]),
                    narrow(860, "right"),
                ],
                &[[810., 0.], [810., 20.]],
            ),
            (
                "a left float past the near edge, left",
                vec![left(60), narrow(50, "left")],
                &[[0., 0.], [50., 20.]],
            ),
            (
                "a right float past the near edge, right",
                vec![right(60), narrow(810, "right")],
                &[[900., 0.], [760., 20.]],
            ),
            (
                "a left float short of the near edge, left",
                vec![left(30), narrow(50, "left")],
                &[[0., 0.], [50., 0.]],
            ),
            (
                "a right float short of the near edge, right",
                vec![right(30), narrow(810, "right")],
                &[[930., 0.], [760., 0.]],
            ),
            (
                "a left float up to the near edge, left",
                vec![left(50), narrow(50, "left")],
                &[[0., 0.], [50., 0.]],
            ),
            (
                "a right float up to the near edge, right",
                vec![right(50), narrow(810, "right")],
                &[[910., 0.], [760., 0.]],
            ),
            (
                "two levels",
                vec![
                    right(30),
                    wrap("width:300px;padding-left:20px", [narrow(10, "left")]),
                ],
                &[[930., 0.], [30., 0.]],
            ),
        ],
    );
}

/// `left` and `right` are line sides, so `direction` moves the boxes and not the sides.
#[test]
fn the_sides_stay_in_a_right_to_left_container() {
    check(
        "width:960px;direction:rtl",
        &[
            (
                "padding, left",
                vec![wrap("padding-left:20px", [left(40)]), left(60)],
                &[[20., 0.], [60., 0.]],
            ),
            (
                "padding, right",
                vec![wrap("padding-right:20px", [right(40)]), right(60)],
                &[[900., 0.], [840., 0.]],
            ),
            (
                "a definite box, at the right",
                vec![wrap("width:100px", [left(40), right(30)]), right(80)],
                &[[860., 0.], [930., 0.], [880., 20.]],
            ),
        ],
    );
}

/// The inline axis of a vertical container is the vertical one, and line-left is its top.
#[test]
fn a_vertical_container_places_its_floats_down_the_page() {
    for mode in ["vertical-lr", "vertical-rl"] {
        let css = format!("writing-mode:{mode};width:300px;height:600px");
        for (children, want) in [
            (
                [
                    wrap("padding-top:20px", [vertical("left", 40)]),
                    vertical("left", 60),
                ],
                [20., 60.],
            ),
            (
                [
                    wrap("padding-bottom:20px", [vertical("right", 40)]),
                    vertical("right", 60),
                ],
                [540., 480.],
            ),
            (
                [
                    wrap("height:100px;margin-top:30px", [vertical("right", 40)]),
                    vertical("left", 80),
                ],
                [90., 0.],
            ),
        ] {
            let got: Vec<f32> = positions(&css, &children).iter().map(|at| at[1]).collect();
            assert_eq!(got, want, "{mode}");
        }
    }
}

/// CSS 2 §9.5.1, rule 5: a float is not placed above the top of an earlier float, also where
/// there is room beside the floats above that one.
#[test]
fn a_float_is_not_placed_above_an_earlier_float() {
    let sized = |css: &str, width: u32, height: u32| {
        wrap(
            &format!("float:{css};width:{width}px;height:{height}px"),
            [],
        )
    };
    let two = || [sized("left", 600, 100), sized("left", 300, 50)];
    let beside = |third: Node| {
        let [first, second] = two();
        vec![first, second, third]
    };
    check(
        "width:800px",
        &[
            (
                "a left float after one that went down",
                beside(sized("left", 100, 10)),
                &[[0., 0.], [0., 100.], [300., 100.]],
            ),
            (
                "a right float after one that went down",
                beside(sized("right", 100, 10)),
                &[[0., 0.], [0., 100.], [700., 100.]],
            ),
            (
                "the earlier floats in another block",
                vec![wrap("", two()), wrap("", [sized("left", 100, 10)])],
                &[[0., 0.], [0., 100.], [300., 100.]],
            ),
            (
                "a formatting context of its own",
                beside(wrap(
                    "float:left;width:150px;height:30px",
                    [sized("left", 100, 10)],
                )),
                &[[0., 0.], [0., 100.], [300., 100.], [300., 100.]],
            ),
            (
                "after a float with clear",
                vec![
                    sized("left", 100, 100),
                    sized("left;clear:left", 100, 100),
                    sized("right", 10, 10),
                ],
                &[[0., 0.], [0., 100.], [790., 100.]],
            ),
        ],
    );
    check(
        "writing-mode:vertical-lr;width:300px;height:800px",
        &[(
            "in a vertical container",
            vec![
                sized("left", 100, 600),
                sized("left", 50, 300),
                sized("left", 10, 100),
            ],
            &[[0., 0.], [100., 0.], [100., 300.]],
        )],
    );
}
