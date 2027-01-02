//! The `auto` size of a float on the inline axis of its container: shrink-to-fit (CSS 2 §10.3.5)
//! from the content sizes that every other box is measured with (CSS Sizing 3 §5.1).

use super::column_flex_cross::Page;
use super::*;
use std::fmt::Write as _;

/// A box with these declarations and children.
struct Node(&'static str, &'static [Node]);

const IB_40: Node = Node("display:inline-block;width:40px;height:20px", &[]);
const IB_50: Node = Node("display:inline-block;width:50px;height:20px", &[]);
const ITEM_40: Node = Node("width:40px;height:20px", &[]);
const UPRIGHT: Node = Node("width:30px;height:40px", &[]);

/// A column is as wide as the widest piece in it, also where only the max-content is asked for.
const TABLE: Node = Node(
    "display:table;border-spacing:0",
    &[Node(
        "display:table-row",
        &[Node("display:table-cell;width:10px;padding:0", &[IB_40])],
    )],
);

fn add(page: &mut Page, parent: Entity, children: &[Node]) {
    for Node(css, children) in children {
        let node = page.add(parent, css);
        add(page, node, children);
    }
}

/// The border box of `float`, laid out alone in a container.
fn fit(container: &str, Node(css, children): &Node) -> Size {
    let mut page = Page::new();
    let container = page.add(page.body, container);
    let float = page.add(container, &format!("float:left;{css}"));
    add(&mut page, float, children);
    page.layout();
    get_layout(&page.dom, float).border_box().size
}

/// Each case: what, the container, the float, its border box.
#[track_caller]
fn check(cases: &[(&str, &str, Node, [f32; 2])]) {
    let mut wrong = String::new();
    for (what, container, float, want) in cases {
        let got = fit(container, float);
        if (got.width - want[0]).abs() > 0.05 || (got.height - want[1]).abs() > 0.05 {
            write!(wrong, "\n  {what}: got {got:?}, want {want:?}").unwrap();
        }
    }
    assert!(wrong.is_empty(), "{wrong}");
}

#[test]
fn a_float_holds_what_is_in_it() {
    const ATOMICS: &[Node] = &[IB_40, IB_50];
    const FLOATS: &[Node] = &[
        Node("float:left;width:40px;height:20px", &[]),
        Node("float:left;width:60px;height:20px", &[]),
    ];
    check(&[
        ("inline-block", "", Node("", &[IB_40]), [40., 20.]),
        ("two inline-blocks", "", Node("", ATOMICS), [90., 20.]),
        (
            "flex items",
            "",
            Node("display:flex", &[ITEM_40, ITEM_40]),
            [80., 20.],
        ),
        (
            "grid without items",
            "",
            Node("display:grid;grid-template:20px / 40px 50px", &[]),
            [90., 20.],
        ),
        ("two floats", "", Node("", FLOATS), [100., 20.]),
        ("a narrow table cell", "", Node("", &[TABLE]), [40., 20.]),
        ("minimum", "", Node("min-width:60px", &[IB_40]), [60., 20.]),
        ("maximum", "", Node("max-width:30px", &[IB_40]), [30., 20.]),
    ]);
}

/// CSS 2 §10.3.5: the available width, up to the preferred width.
#[test]
fn a_float_is_as_wide_as_its_room() {
    const ATOMICS: &[Node] = &[IB_40, IB_50];
    check(&[
        ("in between", "width:70px", Node("", ATOMICS), [70., 40.]),
        (
            "the edges take from the room once",
            "width:70px",
            Node(
                "padding:0 4px;border-left:1px solid;border-right:1px solid",
                ATOMICS,
            ),
            [70., 40.],
        ),
    ]);
}

/// Not the value of the specification, which is 40: a float is no narrower than its preferred
/// minimum width. `#11-float-width-without-min-content-floor` adds that limit, once the measure
/// finds the breaks inside words.
#[test]
fn a_float_does_not_hold_its_widest_piece_yet() {
    check(&[(
        "a negative margin and a wide block",
        "width:20px",
        Node("margin-right:-10px", &[ITEM_40]),
        [30., 20.],
    )]);
}

#[test]
fn a_float_across_the_writing_mode_of_its_container() {
    const VERTICAL: &str = "writing-mode:vertical-rl;width:300px;height:600px";
    check(&[
        (
            "a vertical float in a horizontal box",
            "",
            Node("writing-mode:vertical-rl", &[UPRIGHT]),
            [30., 40.],
        ),
        (
            "a horizontal float in a vertical box",
            VERTICAL,
            Node("writing-mode:horizontal-tb", &[UPRIGHT]),
            [30., 40.],
        ),
        (
            "a vertical float in a vertical box",
            VERTICAL,
            Node(
                "",
                &[Node("display:inline-block;width:30px;height:40px", &[])],
            ),
            [30., 40.],
        ),
        (
            "a vertical float with padding",
            "",
            Node("writing-mode:vertical-rl;padding:5px 2px", &[UPRIGHT]),
            [34., 50.],
        ),
    ]);
}

/// What a float holds, or that it is an image.
#[derive(Clone, Copy, Debug)]
enum Holds {
    Nothing,
    Block,
    Image,
}

fn image_40_30() -> elidex_ecs::ImageData {
    elidex_ecs::ImageData {
        width: 40,
        height: 30,
        pixels: vec![0; 4800].into(),
    }
}

/// CSS 2 §9.5: a float shortens the line boxes next to it, and none is next to one of no height.
/// The box is then as wide as the wider of the two, and as both together if the float has a height
/// or if the measure cannot tell.
#[test]
fn a_float_of_no_height_is_beside_nothing() {
    const IB_60: Node = Node("display:inline-block;width:60px;height:20px", &[]);
    let cases = [
        (Holds::Nothing, "height:0", 60.),
        (Holds::Nothing, "", 60.),
        (Holds::Nothing, "display:flow-root", 60.),
        (Holds::Nothing, "height:10px", 100.),
        (Holds::Nothing, "height:10px;margin-bottom:-10px", 60.),
        (Holds::Nothing, "height:10px;margin-bottom:-5px", 100.),
        (Holds::Nothing, "height:10px;max-height:0", 60.),
        (Holds::Nothing, "height:0;min-height:5px", 100.),
        (Holds::Nothing, "height:0;border-top:1px solid", 100.),
        (Holds::Nothing, "height:0;padding-top:5%", 100.),
        (Holds::Nothing, "height:0;display:table", 100.),
        (Holds::Nothing, "height:0;width:90px", 90.),
        (Holds::Block, "", 100.),
        (Holds::Block, "max-height:0", 60.),
        (Holds::Block, "max-height:5px;margin-bottom:-5px", 60.),
        (Holds::Block, "max-height:0;min-height:5px", 100.),
        (Holds::Block, "max-height:0;display:table", 100.),
        (Holds::Image, "", 100.),
        (Holds::Image, "max-height:0", 60.),
        (Holds::Image, "max-height:0;min-height:5px", 100.),
    ];
    let mut wrong = String::new();
    for (holds, css, want) in cases {
        let mut page = Page::new();
        let float = page.add(page.body, "float:left");
        let inner = page.add(float, &format!("float:left;width:40px;{css}"));
        match holds {
            Holds::Nothing => {}
            Holds::Block => {
                page.add(inner, "width:10px;height:10px");
            }
            Holds::Image => page.dom.set_image_fixture(inner, Some(image_40_30())),
        }
        add(&mut page, float, &[IB_60]);
        page.layout();
        let got = get_layout(&page.dom, float).content.size.width;
        if (got - want).abs() > 0.05 {
            write!(wrong, "\n  {holds:?}, {css}: got {got}, want {want}").unwrap();
        }
    }
    assert!(wrong.is_empty(), "{wrong}");
}

/// CSS 2 §9.5.1, rules 2 and 3: a float of no height is itself beside the floats before it, and
/// takes no room from the floats after it.
#[test]
fn a_float_of_no_height_has_the_floats_before_it_beside_it() {
    const FLOAT_40: &str = "float:left;width:40px;height:20px";
    const FLAT_60: &str = "float:left;width:60px;height:0";
    const BLOCK_10: &str = "width:0;height:10px";
    let cases: [(&[&str], f32); 6] = [
        (&[FLOAT_40, BLOCK_10, FLAT_60], 100.),
        (&[FLOAT_40, FLAT_60], 100.),
        (&[FLOAT_40, "float:right;width:60px;height:0"], 100.),
        (
            &[FLOAT_40, "float:left;clear:left;width:60px;height:0"],
            60.,
        ),
        (&[FLAT_60, FLOAT_40], 60.),
        (&[FLOAT_40, FLAT_60, FLOAT_40], 100.),
    ];
    let mut wrong = String::new();
    for (children, want) in cases {
        let mut page = Page::new();
        let float = page.add(page.body, "float:left");
        let last = children.iter().map(|css| page.add(float, css)).last();
        page.layout();
        let got = get_layout(&page.dom, float).content;
        if (got.size.width - want).abs() > 0.05 {
            write!(
                wrong,
                "\n  {children:?}: got {}, want {want}",
                got.size.width
            )
            .unwrap();
        }
        if children == [FLOAT_40, BLOCK_10, FLAT_60] {
            let place = get_layout(&page.dom, last.unwrap()).content.origin - got.origin;
            assert_eq!(
                [place.x, place.y],
                [40., 10.],
                "beside the float, not below it"
            );
        }
    }
    assert!(wrong.is_empty(), "{wrong}");
}

/// Not the value of the specification, which is 40 for the first: the `auto` block size of a
/// vertical flex container is the width it is given (`#11-vertical-flex-auto-block-size`).
#[test]
fn a_vertical_flex_float_takes_the_width_of_its_container() {
    check(&[
        (
            "flex",
            "width:300px",
            Node("display:flex;writing-mode:vertical-rl", &[ITEM_40]),
            [300., 20.],
        ),
        (
            "grid",
            "width:300px",
            Node("display:grid;writing-mode:vertical-rl", &[ITEM_40]),
            [40., 20.],
        ),
    ]);
}

/// Two floats, each 40 wide and 20 high, in a box of 60: the second is below the first (CSS 2
/// §9.5.1, rule 7), so the box is 40 high. The first is as wide as the vertical box in it, which
/// only a layout can tell. The box around takes its height from a throwaway layout.
#[test]
fn a_float_is_as_wide_in_a_throwaway_layout_as_in_the_end() {
    let cases: [(&str, &str, &[&str]); 4] = [
        (
            "a flex item",
            "display:flex",
            &["flex:none;width:60px;min-width:0"],
        ),
        (
            "a table cell",
            "display:table;border-spacing:0;width:60px",
            &["display:table-row", "display:table-cell;padding:0"],
        ),
        (
            "a grid item",
            "display:grid;grid-template-columns:60px",
            &[""],
        ),
        ("a scroll container", "", &["overflow:auto;width:60px"]),
    ];
    for (what, outer, inner) in cases {
        let mut page = Page::new();
        let outer = page.add(page.body, outer);
        let holder = inner
            .iter()
            .fold(outer, |parent, css| page.add(parent, css));
        let auto = page.add(holder, "float:left");
        let vertical = page.add(auto, "writing-mode:vertical-rl;height:20px");
        page.add(vertical, "width:40px;height:20px");
        let fixed = page.add(holder, "float:left;width:40px;height:20px");
        page.layout();
        let content = |entity| get_layout(&page.dom, entity).content;
        assert_eq!(content(auto).size, Size::new(40., 20.), "{what}");
        let below = content(fixed).origin.y - content(auto).origin.y;
        assert_eq!([below, content(outer).size.height], [20., 40.], "{what}");
    }
}

/// An image that is alone in a float, and one that is the float.
#[test]
fn a_float_with_only_an_image_is_as_wide_as_the_image() {
    for alone in [false, true] {
        let mut page = Page::new();
        let float = page.add(page.body, "float:left");
        let image = if alone {
            float
        } else {
            page.add(float, "display:inline")
        };
        page.dom.set_image_fixture(image, Some(image_40_30()));
        page.layout();
        let size = get_layout(&page.dom, float).content.size.width;
        assert!(
            (size - 40.).abs() < 0.05,
            "the image is the float: {alone}, {size}"
        );
    }
}
