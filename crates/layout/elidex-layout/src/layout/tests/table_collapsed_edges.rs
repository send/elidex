//! A table with collapsed borders has no padding (CSS 2 §17.6.2), and layout gives it no border
//! of its own. Every parent reads the same: the border box of the table is its content box.

use super::column_flex_cross::{Page, VIEWPORT};
use super::table_measure::{cell, near, table, Row};
use super::*;
use std::fmt::Write as _;

const COLLAPSED: &str = "border-collapse:collapse;";
const SEPARATE: &str = "border-collapse:separate;border-spacing:0;";
const PADDING: &str = "padding:0 10px;";
const BORDER: &str = "border:3px solid;";
const BOTH: &str = "border:3px solid;padding:0 10px;";

/// Parents that take their width from their content.
const SHRINK_TO_FIT: [&str; 9] = [
    "display:inline-block",
    "display:inline-flex",
    "display:inline-grid;justify-items:start",
    "display:inline-grid",
    "float:left",
    "position:absolute",
    "display:inline-flex;flex-direction:column",
    "display:inline-flex;flex-direction:column;align-items:flex-start",
    "display:flex;flex-direction:column;float:left",
];

/// Lay out without the fonts of the machine.
fn lay_out(page: &mut Page) {
    let fonts = FontDatabase::from_fixture(include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../core/elidex-render/tests/fixtures/digits.ttf"
    )));
    page.resolve_styles();
    layout_tree(&mut page.dom, VIEWPORT, &fonts);
}

fn border_box(page: &Page, node: Entity) -> Size {
    get_layout(&page.dom, node).border_box().size
}

/// The border boxes of the parent and of the table in it, whose one cell holds a block of 80 by
/// 10. A float and an absolutely positioned box measure the cells of a row below each other
/// (`#11-intrinsic-contribution-producer`), so a second cell would not count in them.
fn sizes(parent: &str, css: &str) -> [Size; 2] {
    let mut page = Page::new();
    let wide = page.add(page.body, "width:1000px;height:1000px");
    let holder = page.add(wide, parent);
    let (table, _) = table(&mut page, holder, css, &[Row(&[cell(80)])]);
    lay_out(&mut page);
    [holder, table].map(|node| border_box(&page, node))
}

/// Every difference, so that one run shows all the values.
#[derive(Default)]
struct Wrong(String);

impl Wrong {
    fn check(&mut self, what: &str, got: [f32; 2], want: [f32; 2]) {
        if !near(got[0], want[0]) || !near(got[1], want[1]) {
            write!(self.0, "\n  {what}: got {got:?}, want {want:?}").unwrap();
        }
    }

    #[track_caller]
    fn done(self) {
        assert!(self.0.is_empty(), "[parent, table]:{}", self.0);
    }
}

/// The cell needs 80 and the table adds nothing: 80 for the parent and the table.
#[test]
fn a_parent_that_shrinks_to_fit_is_as_wide_as_the_collapsed_table() {
    let mut wrong = Wrong::default();
    for parent in SHRINK_TO_FIT {
        for edges in [PADDING, BORDER, BOTH] {
            let got = sizes(parent, &format!("{COLLAPSED}{edges}")).map(|size| size.width);
            wrong.check(&format!("{parent} / {edges}"), got, [80., 80.]);
        }
    }
    wrong.done();
}

/// `box-sizing: border-box` takes the edges of the table out of its width, and it has none.
#[test]
fn a_border_box_width_is_that_of_the_collapsed_table_in_each_parent() {
    let mut wrong = Wrong::default();
    for parent in SHRINK_TO_FIT {
        let css = format!("{COLLAPSED}{BOTH}box-sizing:border-box;width:100px");
        let got = sizes(parent, &css).map(|size| size.width);
        wrong.check(parent, got, [100., 100.]);
    }
    wrong.done();
}

/// CSS Grid 2 §6.2: a stretched item fills its area, here the only column, 300 wide.
#[test]
fn a_stretched_collapsed_table_fills_its_grid_area() {
    let mut wrong = Wrong::default();
    for edges in [PADDING, BORDER, BOTH] {
        let css = format!("{COLLAPSED}{edges}");
        let got = sizes("display:grid;width:300px", &css).map(|size| size.width);
        wrong.check(edges, got, [300., 300.]);
    }
    wrong.done();
}

/// The one row is as high as the blocks in its cells, 10, and the table adds nothing to it.
#[test]
fn a_flex_line_and_a_grid_row_are_as_high_as_the_collapsed_table() {
    let mut wrong = Wrong::default();
    for parent in [
        "display:flex",
        "display:flex;align-items:flex-start",
        "display:grid",
        "display:grid;align-items:start",
    ] {
        for edges in ["padding:10px;", BORDER, "border:3px solid;padding:10px;"] {
            let got = sizes(parent, &format!("{COLLAPSED}{edges}")).map(|size| size.height);
            wrong.check(&format!("{parent} / {edges}"), got, [10., 10.]);
        }
    }
    wrong.done();
}

/// The inline axis of a vertical table is the vertical one: the cell is 10 high.
#[test]
fn a_vertical_parent_is_as_high_as_the_vertical_collapsed_table() {
    let mut wrong = Wrong::default();
    for parent in ["display:inline-block", "display:inline-flex"] {
        let parent = format!("writing-mode:vertical-rl;{parent}");
        let css = format!("{COLLAPSED}border:3px solid;padding:10px 0;");
        let got = sizes(&parent, &css).map(|size| size.height);
        wrong.check(&parent, got, [10., 10.]);
    }
    wrong.done();
}

/// Control: with separated borders the edges count, up to 2 * (3 + 10) beside the 80 of the
/// cell (CSS 2 §17.6.1).
#[test]
fn a_table_with_separated_borders_keeps_its_edges_in_each_parent() {
    let mut wrong = Wrong::default();
    for parent in SHRINK_TO_FIT {
        for (edges, want) in [(PADDING, 100.), (BORDER, 86.), (BOTH, 106.)] {
            let got = sizes(parent, &format!("{SEPARATE}{edges}")).map(|size| size.width);
            wrong.check(&format!("{parent} / {edges}"), got, [want, want]);
        }
    }
    wrong.done();
}

/// `border-collapse` is inherited, but only a table loses its edges: a cell, and a flex box and
/// a block in a cell, keep 3 of border and 10 of padding on each side.
#[test]
fn the_boxes_in_a_collapsed_table_keep_their_edges() {
    let mut page = Page::new();
    let holder = page.add(page.body, "display:inline-block");
    let table = page.add(holder, &format!("display:table;{COLLAPSED}"));
    let row = page.add(table, "display:table-row");
    let cell = page.add(row, &format!("display:table-cell;{BOTH}"));
    let boxes = ["display:block", "display:flex"]
        .map(|display| page.add(cell, &format!("{display};width:40px;height:10px;{BOTH}")));
    lay_out(&mut page);
    for node in [cell, boxes[0], boxes[1]] {
        let own = get_layout(&page.dom, node);
        assert!(
            near(own.padding.left, 10.) && near(own.padding.right, 10.),
            "{own:?}"
        );
        assert!(
            near(own.border.left, 3.) && near(own.border.right, 3.),
            "{own:?}"
        );
    }
    // 40 + 26 for the boxes, and 26 more for the cell, the table and the parent.
    let got = [holder, table, cell, boxes[0], boxes[1]].map(|node| border_box(&page, node).width);
    assert_eq!(got, [92., 92., 92., 66., 66.]);
}

/// Layout chooses the table formatter by `display` alone, so an image with `display: table` and
/// collapsed borders has no edges, and its parent counts none: 60, its natural width. The box
/// itself waits for `#11-replaced-element-with-table-display`: it should be no table. A grid lays
/// it out as a table without columns, which is 0 wide.
#[test]
fn a_parent_is_as_wide_as_an_image_laid_out_as_a_collapsed_table() {
    let mut wrong = Wrong::default();
    for (parent, own) in [
        ("display:inline-block", 60.),
        ("display:inline-flex", 60.),
        ("display:inline-grid", 0.),
    ] {
        let mut page = Page::new();
        let holder = page.add(page.body, parent);
        let image = page
            .dom
            .create_element_ownerless_fixture("img", Attributes::default());
        assert!(page.dom.append_child(holder, image));
        write!(page.rules, "img{{display:table;{COLLAPSED}{BOTH}}}").unwrap();
        let pixels = elidex_ecs::ImageData {
            width: 60,
            height: 30,
            pixels: vec![0; 60 * 30 * 4].into(),
        };
        page.dom.set_image_fixture(image, Some(pixels));
        lay_out(&mut page);
        let got = [holder, image].map(|node| border_box(&page, node).width);
        wrong.check(parent, got, [60., own]);
    }
    wrong.done();
}
