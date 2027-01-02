//! A `<button>` whose `display` or columns give its contents a formatter of their own. HTML
//! §15.5.3: with `flex`, `grid` and their inline forms it behaves "as the computed value", and
//! "If the computed value of 'inline-size' is 'auto', then the used value is the fit-content
//! inline size." Its height is that of its content.

use super::column_flex_cross::Page;
use super::*;
use elidex_plugin::Rect;
use std::fmt::Write as _;

/// The one item of most buttons here.
const ITEM: &str = "width:120px;height:30px";
const SMALL: &str = "width:40px;height:20px";
const FLOW: &str = "display:block";

/// A control with a `<div>` for each of `items`, in the innermost of the boxes `around`
/// (outside in, divided by `>`), which are in a box 600px wide.
struct Fixture {
    page: Page,
    holder: Entity,
    control: Entity,
    items: Vec<Entity>,
}

impl Fixture {
    fn new(tag: &str, around: &str, css: &str, items: &[&str]) -> Self {
        let mut page = Page::new();
        let outer = page.add(page.body, "width:600px;position:relative");
        let holder = around
            .split('>')
            .fold(outer, |parent, css| page.add(parent, css));
        let mut attributes = Attributes::default();
        attributes.set("id", "control");
        let state = elidex_form::FormControlState::from_element(tag, &attributes).unwrap();
        let control = page.dom.create_element_ownerless_fixture(tag, attributes);
        page.dom.world_mut().insert_one(control, state).unwrap();
        assert!(page.dom.append_child(holder, control));
        write!(
            page.rules,
            "#control{{padding:0;border:0 solid;margin:0;{css}}}"
        )
        .unwrap();
        let items = items.iter().map(|css| page.add(control, css)).collect();
        Self {
            page,
            holder,
            control,
            items,
        }
    }

    fn text(&mut self, parent: Entity, content: &str) {
        let text = self.page.dom.create_text_ownerless_fixture(content);
        assert!(self.page.dom.append_child(parent, text));
    }

    fn border_box(&self, node: Entity) -> Rect {
        get_layout(&self.page.dom, node).border_box()
    }

    fn size(&self, node: Entity) -> [f32; 2] {
        let size = self.border_box(node).size;
        [size.width, size.height]
    }
}

/// `(around, css, items, border box)` of a control.
type Case<'a> = (&'a str, &'a str, &'a [&'a str], [f32; 2]);

#[track_caller]
fn check(tag: &str, cases: &[Case<'_>]) {
    let mut wrong = String::new();
    for &(around, css, items, want) in cases {
        let mut fixture = Fixture::new(tag, around, css, items);
        fixture.page.layout();
        let got = fixture.size(fixture.control);
        if got
            .iter()
            .zip(want)
            .any(|(got, want)| (got - want).abs() > 0.05)
        {
            write!(wrong, "\n  {css} in {around}: got {got:?}, want {want:?}").unwrap();
        }
    }
    assert!(wrong.is_empty(), "border boxes of <{tag}>:{wrong}");
}

/// The places a control can be in where it has its fit-content width.
const PLACES: [&str; 3] = [
    FLOW,
    // The line of the container is as high as its one item (CSS Flexbox 1 §9.4 step 8).
    "display:flex",
    "display:table;border-spacing:0>display:table-cell",
];
const GRIDS: [&str; 2] = ["display:grid", "display:grid;grid-template-rows:100px"];

/// The one item is 120 by 30, and there is room for it everywhere.
#[test]
fn a_flex_button_is_as_large_as_its_item_in_every_place() {
    for place in PLACES {
        check("button", &[(place, "display:flex", &[ITEM], [120., 30.])]);
    }
    check(
        "button",
        &[(FLOW, "display:flex;float:left", &[ITEM], [120., 30.])],
    );
}

/// In a grid area of 600 by 100. `normal` stretches the width (CSS Align 3 §6.1), and not the
/// height, since HTML §15.5.3 makes a button as a replaced element for `align-self` only. A plain
/// button has a natural size, which `normal` keeps on both axes.
#[test]
fn a_flex_button_in_a_grid_area() {
    for grid in GRIDS {
        let mut cases = Vec::new();
        for (css, want) in [
            ("", [600., 30.]),
            ("justify-self:stretch", [600., 30.]),
            ("justify-self:start", [120., 30.]),
            ("margin:0 auto", [120., 30.]),
            ("min-width:200px;justify-self:start", [200., 30.]),
            ("padding:5px 10px;border-width:3px", [600., 46.]),
        ] {
            cases.push((format!("display:flex;{css}"), want));
        }
        let cases: Vec<Case<'_>> = cases
            .iter()
            .map(|(css, want)| (grid, css.as_str(), &[ITEM] as &[&str], *want))
            .collect();
        check("button", &cases);
    }
}

/// The box around it is as wide as the button, so the measure has the size of the layout.
#[test]
fn a_box_around_a_flex_button_is_as_wide_as_the_button() {
    for around in [
        "display:table;border-spacing:0",
        "display:inline-block",
        "float:left",
    ] {
        let mut fixture = Fixture::new("button", around, "display:flex", &[ITEM, SMALL]);
        fixture.page.layout();
        assert_eq!(fixture.size(fixture.holder), [160., 30.], "{around}");
    }
}

/// The formatters: a grid of one area, a column as high as its items, a row as wide as its
/// items, and a row that wraps in the 150px it has.
#[test]
fn the_size_of_a_button_is_that_of_its_formatter() {
    let half = "width:100px;height:10px";
    check(
        "button",
        &[
            (FLOW, "display:grid", &[ITEM], [120., 30.]),
            (FLOW, "display:inline-grid", &[ITEM], [120., 30.]),
            (FLOW, "display:grid", &[ITEM, SMALL], [120., 50.]),
            (
                FLOW,
                "display:flex;flex-direction:column",
                &[ITEM, SMALL],
                [120., 50.],
            ),
            (FLOW, "display:flex", &[ITEM, SMALL], [160., 30.]),
            ("display:flex", "display:flex", &[ITEM, SMALL], [160., 30.]),
            (
                "display:grid;justify-items:start",
                "display:flex",
                &[ITEM, SMALL],
                [160., 30.],
            ),
            // Fit-content: at most the room, at least the widest item.
            (
                "width:150px",
                "display:flex;flex-wrap:wrap",
                &[half, half],
                [150., 20.],
            ),
            (
                "width:150px",
                "display:flex;flex-wrap:wrap;float:left",
                &[half, half],
                [150., 20.],
            ),
            (
                "width:50px",
                "display:flex;flex-wrap:wrap",
                &[half, half],
                [100., 20.],
            ),
        ],
    );
}

/// Sizes, limits and edges of the button's own. `min-width` wins over the content (CSS 2
/// §10.4); 120 + 2 * 10 + 2 * 3 by 30 + 2 * 5 + 2 * 3 with edges.
#[test]
fn a_button_with_a_formatter_keeps_its_own_sizes() {
    let edges = "display:flex;padding:5px 10px;border-width:3px";
    let mut cases: Vec<Case<'_>> = vec![
        (FLOW, "display:flex;width:300px", &[ITEM], [300., 30.]),
        (FLOW, "display:flex;width:50%", &[ITEM], [300., 30.]),
        (FLOW, "display:flex;height:80px", &[ITEM], [120., 80.]),
        (FLOW, "display:flex;max-width:100px", &[ITEM], [100., 30.]),
        ("display:flex", "display:flex;flex:1", &[ITEM], [600., 30.]),
        // A column stretches its items (CSS Flexbox 1 §9.4 step 11).
        (
            "display:flex;flex-direction:column",
            "display:flex",
            &[ITEM],
            [600., 30.],
        ),
        (
            "display:flex;flex-direction:column;align-items:center",
            "display:flex",
            &[ITEM],
            [120., 30.],
        ),
        (
            "display:grid;grid-template-rows:100px;align-items:stretch",
            "display:flex",
            &[ITEM],
            [600., 100.],
        ),
    ];
    for place in PLACES {
        cases.push((place, "display:flex;min-width:200px", &[ITEM], [200., 30.]));
        cases.push((place, edges, &[ITEM], [146., 46.]));
    }
    check("button", &cases);
}

/// Half of the 100px of the button (CSS 2 §10.5).
#[test]
fn a_percentage_height_resolves_against_a_flex_button() {
    let item = "width:120px;height:50%";
    let mut fixture = Fixture::new("button", FLOW, "display:flex;height:100px", &[item]);
    fixture.page.layout();
    assert_eq!(fixture.size(fixture.control), [120., 100.]);
    assert_eq!(fixture.size(fixture.items[0]), [120., 50.]);
}

/// The button is narrower than its container, so `auto` margins share the rest (CSS 2
/// §10.3.3): (600 - 120) / 2.
#[test]
fn auto_margins_center_a_flex_button() {
    let mut fixture = Fixture::new("button", FLOW, "display:flex;margin:0 auto", &[ITEM]);
    fixture.page.layout();
    let left = |node| fixture.border_box(node).origin.x;
    assert_eq!(left(fixture.control) - left(fixture.holder), 240.);
}

/// An atomic inline with its own size: what follows it on the line starts after its 120px.
#[test]
fn an_inline_flex_button_in_a_line_of_text() {
    for css in ["display:inline-flex", "display:inline-grid"] {
        let mut fixture = Fixture::new("button", FLOW, css, &[ITEM]);
        let holder = fixture.holder;
        fixture.text(holder, "text");
        let after = fixture.page.add(
            holder,
            "display:inline-block;width:10px;height:10px;margin:0",
        );
        fixture.page.layout();
        assert_eq!(fixture.size(fixture.control), [120., 30.], "{css}");
        let end = fixture.border_box(fixture.control).right();
        assert!(fixture.border_box(after).origin.x >= end, "{css}");
    }
}

/// HTML §15.5.3: an absolutely positioned button is placed as a replaced element, so two
/// insets do not stretch it.
#[test]
fn an_absolutely_positioned_flex_button_is_as_large_as_its_item() {
    let place = |insets: &str| format!("display:flex;position:absolute;{insets}");
    let [start, both, end] = ["left:0;top:0", "inset:0", "right:0;bottom:0"].map(place);
    let limited = place("left:0;right:0;min-width:200px");
    let stated = place("left:0;width:300px;height:80px");
    check(
        "button",
        &[
            (FLOW, &start, &[ITEM], [120., 30.]),
            ("height:200px", &both, &[ITEM], [120., 30.]),
            ("height:200px", &end, &[ITEM], [120., 30.]),
            (FLOW, &limited, &[ITEM], [200., 30.]),
            (FLOW, &stated, &[ITEM], [300., 80.]),
        ],
    );
}

/// The size of an absolutely positioned button is that of its formatter: the sum of a row, the
/// columns of a grid, and at most the room that the insets leave.
#[test]
fn an_absolutely_positioned_button_is_measured_by_its_formatter() {
    let half = "width:60px;height:10px";
    check(
        "button",
        &[
            (
                FLOW,
                "display:flex;position:absolute;left:0",
                &[ITEM, SMALL],
                [160., 30.],
            ),
            (
                FLOW,
                "display:grid;grid-template-columns:54px;position:absolute;left:0",
                &[],
                [54., 0.],
            ),
            (
                FLOW,
                "display:flex;flex-wrap:wrap;position:absolute;left:500px",
                &[half, half],
                [100., 20.],
            ),
            (
                FLOW,
                "display:grid;writing-mode:vertical-rl;position:absolute;top:0",
                &[ITEM],
                [120., 30.],
            ),
        ],
    );
}

/// The limits change the size before the insets and margins place the box (CSS 2 §10.4, §10.7),
/// in a containing block of 600 by 200.
#[test]
fn the_limits_of_an_absolutely_positioned_button_come_before_its_place() {
    let mut wrong = String::new();
    for (css, want) in [
        ("right:0;width:300px;max-width:200px", [400., 0.]),
        ("right:0;max-width:100px", [500., 0.]),
        // The table formatter makes the box 120 wide in the trial layout. HTML §15.5.3 asks for a
        // `flow-root`, which the stated width holds.
        (
            "right:0;display:table;border-spacing:60px;width:100px;max-width:100px",
            [500., 0.],
        ),
        (
            "right:0;display:table;border-spacing:60px;width:100px;height:40px",
            [500., 0.],
        ),
        (
            "left:0;right:0;margin:0 auto;width:300px;max-width:200px",
            [200., 0.],
        ),
        ("bottom:0;height:100px;max-height:50px", [0., 150.]),
        ("bottom:0;min-height:80px", [0., 120.]),
        (
            "top:0;bottom:0;margin:auto 0;height:100px;max-height:50px",
            [0., 75.],
        ),
    ] {
        let css = format!("display:flex;position:absolute;{css}");
        let mut fixture = Fixture::new("button", "height:200px", &css, &[ITEM]);
        fixture.page.layout();
        let place = |node| fixture.border_box(node).origin;
        let got = place(fixture.control) - place(fixture.holder);
        if (got.x - want[0]).abs() > 0.05 || (got.y - want[1]).abs() > 0.05 {
            write!(wrong, "\n  {css}: got {got:?}, want {want:?}").unwrap();
        }
    }
    assert!(wrong.is_empty(), "places:{wrong}");
}

/// A text of one line of 20px.
#[test]
fn the_height_of_text_in_a_flex_button_with_padding() {
    for position in ["static", "absolute"] {
        let css = format!("display:flex;padding:0 10px;position:{position}");
        let text = "font-family:'Elidex Test Digits';font-size:20px;line-height:20px";
        let mut fixture = Fixture::new("button", FLOW, &css, &[text]);
        let item = fixture.items[0];
        fixture.text(item, "1 1");
        fixture.page.layout();
        let [width, got] = fixture.size(fixture.control);
        assert!(width > 20., "{position}: the text has a width");
        assert_eq!(got, 20., "{position}");
    }
}

/// `display: table` and columns: the size is that of the formatter that lays the button out. For
/// `table` HTML §15.5.3 asks for `flow-root` (`#11-button-layout`). Two columns, each as
/// wide as the item, are 240px wide.
#[test]
fn a_button_with_a_table_or_columns() {
    check(
        "button",
        &[
            (FLOW, "display:table;border-spacing:0", &[ITEM], [120., 30.]),
            (
                FLOW,
                "display:block;column-count:2;column-gap:0",
                &[ITEM],
                [240., 30.],
            ),
        ],
    );
}

/// The natural size of a button whose contents are in block flow, 54 by 21, is a value of this
/// engine (`#11-button-layout`).
#[test]
fn a_plain_button_keeps_its_natural_size() {
    let mut cases: Vec<Case<'_>> = vec![
        (FLOW, "display:block;width:300px", &[ITEM], [300., 21.]),
        (FLOW, "display:block;min-width:200px", &[ITEM], [200., 21.]),
        (
            FLOW,
            "display:block;padding:5px 10px;border-width:3px",
            &[ITEM],
            [80., 37.],
        ),
        (FLOW, "display:block;float:left", &[ITEM], [54., 21.]),
        (FLOW, "display:flow-root", &[ITEM], [54., 21.]),
        (
            "height:200px",
            "display:block;position:absolute;inset:0",
            &[ITEM],
            [54., 21.],
        ),
    ];
    for place in PLACES.into_iter().chain(GRIDS) {
        for css in ["display:block", "display:inline", "display:inline-block"] {
            cases.push((place, css, &[ITEM], [54., 21.]));
        }
    }
    check("button", &cases);
}

/// The engine draws an `<input>` in a box of its natural size, 173 by 21, whatever its
/// `display`.
#[test]
fn an_input_with_display_flex_keeps_its_natural_size() {
    let absolute = "display:flex;position:absolute;inset:0";
    check(
        "input",
        &[
            (FLOW, "display:flex", &[], [173., 21.]),
            ("height:200px", absolute, &[], [173., 21.]),
        ],
    );
}
