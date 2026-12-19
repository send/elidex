//! Tables from markup to paint, hit test, geometry and print: rows and row groups have
//! boxes (CSS Tables 3 §3.11), and their backgrounds are drawn by the cells (§5.3.2).

use super::pipeline::build_paged_pipeline;
use super::{build_pipeline_interactive, re_render, PipelineResult};
use elidex_ecs::Entity;
use elidex_layout::HitTestQuery;
use elidex_plugin::{EdgeSizes, PageGeometry, Point, Rect, Size, Vector};
use elidex_render::{DisplayItem, DisplayList};

/// Two 40px columns and 10px spacing: cells start at x 10 and 60, rows at y 10 and 50.
const BASE: &str = "body { margin: 0 } \
    table, .table { display: table; width: 110px; border-spacing: 10px } \
    td, .cell { display: table-cell; width: 40px; height: 30px; padding: 0 } \
    .row { display: table-row }";

const GROUPED: &str = "<table id='t'><tbody id='g'>\
    <tr id='r1'><td id='a'>A</td><td id='b'>BB</td></tr>\
    <tr id='r2'><td id='c'>CCC</td><td id='d'>DDDD</td></tr></tbody></table>";

const SPANNING: &str = "<table id='t'><tbody id='g'>\
    <tr id='r1'><td id='a' rowspan='2'>A</td><td id='b'>BB</td></tr>\
    <tr id='r2'><td id='d'>DDDD</td></tr></tbody></table>";

const RED: [u8; 3] = [255, 0, 0];
const GREEN: [u8; 3] = [0, 255, 0];
const BLUE: [u8; 3] = [0, 0, 255];

fn page(html: &str, css: &str) -> PipelineResult {
    let mut p = build_pipeline_interactive(html, &format!("{BASE} {css}"));
    re_render(&mut p);
    p
}

fn id(p: &PipelineResult, name: &str) -> Entity {
    p.dom
        .find_by_id(p.document, name)
        .unwrap_or_else(|| panic!("missing #{name}"))
}

fn rect(p: &PipelineResult, name: &str) -> Option<Rect> {
    p.dom
        .screen_geometry()
        .expect("a completed layout")
        .union_border_boxes(id(p, name))
}

/// The start of each text run and its number of glyphs, in paint order.
fn runs(list: &DisplayList) -> Vec<(usize, Point)> {
    list.iter()
        .filter_map(|item| match item {
            DisplayItem::Text { glyphs, .. } => Some((glyphs.len(), glyphs[0].position)),
            _ => None,
        })
        .collect()
}

/// The filled rectangles in one of the test colours, in paint order.
fn fills(list: &DisplayList) -> Vec<([u8; 3], Rect)> {
    list.iter()
        .filter_map(|item| match item {
            DisplayItem::SolidRect { rect, color } => Some(([color.r, color.g, color.b], *rect)),
            _ => None,
        })
        .filter(|(color, _)| [RED, GREEN, BLUE].contains(color))
        .collect()
}

/// `expected` gives, per run in paint order, its glyph count and the cell it belongs to.
#[track_caller]
fn assert_text_in(list: &DisplayList, expected: &[(usize, Rect)]) {
    let runs = runs(list);
    assert_eq!(
        runs.iter().map(|run| run.0).collect::<Vec<_>>(),
        expected.iter().map(|cell| cell.0).collect::<Vec<_>>(),
        "{runs:?}"
    );
    for ((_, start), (_, cell)) in runs.iter().zip(expected) {
        assert!(
            (start.x - cell.origin.x).abs() < 0.01
                && start.y > cell.origin.y
                && start.y < cell.bottom(),
            "{start:?} in {cell:?}; all runs {runs:?}"
        );
    }
}

fn four_cells() -> [(usize, Rect); 4] {
    [
        (1, Rect::new(10., 10., 40., 30.)),
        (2, Rect::new(60., 10., 40., 30.)),
        (3, Rect::new(10., 50., 40., 30.)),
        (4, Rect::new(60., 50., 40., 30.)),
    ]
}

fn eval(p: &mut PipelineResult, js: &str) {
    let result = p.eval_script(js);
    assert!(result.error.is_none(), "{js}: {:?}", result.error);
}

/// The value of a script expression, as a string.
fn read(p: &mut PipelineResult, expression: &str) -> String {
    eval(
        p,
        &format!("document.documentElement.setAttribute('data-answer', String({expression}))"),
    );
    let root = p.dom.query_by_tag("html")[0];
    p.dom
        .get_attribute(root, "data-answer")
        .expect("an answer")
        .to_scalar()
        .into_owned()
}

#[test]
fn text_is_painted_in_its_cell() {
    let div = "<div class='table'>\
        <div class='row'><div class='cell'>A</div><div class='cell'>BB</div></div>\
        <div class='row'><div class='cell'>CCC</div><div class='cell'>DDDD</div></div></div>";
    // Rows in no group, and cells in no row.
    let loose = "<div class='table'><div class='cell'>A</div><div class='cell'>BB</div>\
        <div class='row'><div class='cell'>CCC</div><div class='cell'>DDDD</div></div></div>";
    for html in [GROUPED, div, loose] {
        let mut p = page(html, "");
        for _ in 0..2 {
            assert_text_in(&p.display_list, &four_cells());
            re_render(&mut p);
        }
    }
}

#[test]
fn white_space_between_parts_paints_nothing() {
    let indented = GROUPED.replace('>', ">\n  ");
    let p = page(&indented, "");
    let plain = page(GROUPED, "");
    let starts = |p: &PipelineResult| {
        runs(&p.display_list)
            .iter()
            .map(|r| r.1)
            .collect::<Vec<_>>()
    };
    assert_eq!(starts(&p), starts(&plain));
}

#[test]
fn text_is_painted_in_its_cell_with_collapsed_borders() {
    let p = page(GROUPED, "table { border-collapse: collapse; width: 80px }");
    let cells = [(1, "a"), (2, "b"), (3, "c"), (4, "d")]
        .map(|(glyphs, name)| (glyphs, rect(&p, name).expect("a cell box")));
    assert!(cells[1].1.origin.x > cells[0].1.origin.x);
    assert!(cells[2].1.origin.y > cells[0].1.origin.y);
    assert_text_in(&p.display_list, &cells);
}

#[test]
fn cell_background_and_border_are_painted_at_the_cell() {
    let p = page(
        GROUPED,
        "td { box-sizing: border-box; background-color: red; border: 2px solid blue }",
    );
    let fills = fills(&p.display_list);
    for (_, cell) in four_cells() {
        assert!(
            fills
                .iter()
                .any(|f| f.0 == RED && cell.contains(f.1.center())),
            "{fills:?}"
        );
        let top = Rect::new(cell.origin.x, cell.origin.y, 40., 2.);
        assert!(fills.contains(&(BLUE, top)), "{top:?} in {fills:?}");
    }
}

/// CSS Tables 3 §5.3.2: each cell draws the background of its row group, then that of its
/// row, then its own. The spacing between cells shows the table.
#[test]
fn cells_draw_the_backgrounds_of_their_group_and_row() {
    let p = page(
        GROUPED,
        "tbody { background-color: blue } tr { background-color: rgb(0, 255, 0) } \
         #d { background-color: red }",
    );
    let mut expected = Vec::new();
    for (glyphs, cell) in four_cells() {
        expected.extend([(BLUE, cell), (GREEN, cell)]);
        if glyphs == 4 {
            expected.push((RED, cell));
        }
    }
    assert_eq!(fills(&p.display_list), expected);
}

/// A cell that spans into the next row belongs to the row it starts in, over its whole
/// height; the next row paints nothing over it and does not take its hits.
#[test]
fn next_row_does_not_cover_a_spanning_cell() {
    let mut p = page(
        SPANNING,
        "#r1 { background-color: rgb(0, 255, 0) } #r2 { background-color: blue }",
    );
    let tall = Rect::new(10., 10., 40., 70.);
    let [_, (_, b), _, (_, d)] = four_cells();
    assert_eq!(rect(&p, "a"), Some(tall));
    assert_eq!(
        fills(&p.display_list),
        [(GREEN, tall), (GREEN, b), (BLUE, d)]
    );
    for y in [12., 45., 78.] {
        let hit = p.hit_test(&HitTestQuery {
            point: Point::new(48., y),
            scroll: Vector::<f32>::ZERO,
        });
        assert_eq!(hit.map(|h| h.entity), Some(id(&p, "a")), "at y {y}");
    }
}

#[test]
fn a_cell_over_two_columns_draws_its_row_once() {
    let p = page(
        "<table id='t'><tr id='r1'><td id='a' colspan='2'>A</td></tr>\
         <tr id='r2'><td id='c'>CCC</td><td id='d'>DDDD</td></tr></table>",
        "tr { background-color: rgb(0, 255, 0) } #a { width: auto }",
    );
    let wide = Rect::new(10., 10., 90., 30.);
    let [_, _, (_, c), (_, d)] = four_cells();
    assert_eq!(rect(&p, "a"), Some(wide));
    assert_text_in(&p.display_list, &[(1, wide), (3, c), (4, d)]);
    assert_eq!(
        fills(&p.display_list),
        [(GREEN, wide), (GREEN, c), (GREEN, d)]
    );
}

#[test]
fn a_point_in_a_cell_hits_the_cell() {
    let mut p = page(GROUPED, "");
    for (name, (_, cell)) in ["a", "b", "c", "d"].into_iter().zip(four_cells()) {
        let hit = p.hit_test(&HitTestQuery {
            point: Point::new(cell.right() - 1., cell.bottom() - 1.),
            scroll: Vector::<f32>::ZERO,
        });
        assert_eq!(hit.map(|h| h.entity), Some(id(&p, name)), "#{name}");
    }
}

/// CSS Tables 3 §3.11: a cell is as wide as its columns and as high as its rows, whatever
/// its own size and margins are; `vertical-align` moves what is in it.
#[test]
fn a_cell_fills_its_columns_and_rows() {
    let html = GROUPED.replace(">A<", "><p id='p'></p><");
    for (align, top) in [("top", 10.), ("middle", 20.), ("bottom", 30.)] {
        let p = page(
            &html,
            &format!(
                "#a {{ width: 20px; height: 10px; margin: 5px; vertical-align: {align} }} \
                 p {{ margin: 0; height: 10px }}"
            ),
        );
        assert_eq!(
            rect(&p, "a"),
            Some(Rect::new(10., 10., 40., 30.)),
            "{align}"
        );
        assert_eq!(
            rect(&p, "p"),
            Some(Rect::new(10., top, 40., 10.)),
            "{align}"
        );
    }
}

/// CSS Tables 3 §3.11: a row spans all columns and the spacing between them, not the
/// spacing outside; a row group also spans the spacing between its rows.
#[test]
fn rows_and_row_groups_have_boxes() {
    for (wrapper, dx, dy) in [
        ("", 0., 0.),
        // The boxes move with an ancestor that is shifted after its layout.
        ("position: relative; left: 7px; top: 3px", 7., 3.),
    ] {
        let mut p = page(&format!("<div style='{wrapper}'>{GROUPED}</div>"), "");
        for _ in 0..2 {
            for (name, y, height) in [("r1", 10., 30.), ("r2", 50., 30.), ("g", 10., 70.)] {
                let expected = Rect::new(10. + dx, y + dy, 90., height);
                assert_eq!(rect(&p, name), Some(expected), "#{name}");
            }
            re_render(&mut p);
        }
    }
}

/// In every direction the row encloses exactly its cells, and the group its rows.
#[test]
fn track_boxes_enclose_their_cells_in_every_direction() {
    for css in [
        "",
        "table { direction: rtl }",
        "table { writing-mode: vertical-rl }",
        "table { writing-mode: vertical-lr; direction: rtl }",
    ] {
        let p = page(GROUPED, css);
        let union = |names: [&str; 2]| {
            let [a, b] = names.map(|n| rect(&p, n).unwrap_or_else(|| panic!("{css}: #{n}")));
            a.union(&b)
        };
        assert_eq!(rect(&p, "r1"), Some(union(["a", "b"])), "{css}");
        assert_eq!(rect(&p, "r2"), Some(union(["c", "d"])), "{css}");
        assert_eq!(rect(&p, "g"), Some(union(["r1", "r2"])), "{css}");
    }
}

#[test]
fn resize_observer_reports_the_size_of_a_row() {
    let mut p = page(GROUPED, "");
    eval(
        &mut p,
        "globalThis.sizes = []; new ResizeObserver(entries => entries.forEach(e => \
         sizes.push([e.target.id, e.contentRect.width, e.contentRect.height].join(' ')))) \
         .observe(document.getElementById('r1'))",
    );
    re_render(&mut p);
    p.deliver_layout_observations();
    assert_eq!(read(&mut p, "sizes"), "r1 90 30");
    eval(&mut p, "document.getElementById('a').style.height = '60px'");
    re_render(&mut p);
    p.deliver_layout_observations();
    assert_eq!(read(&mut p, "sizes"), "r1 90 30,r1 90 60");
}

#[test]
fn intersection_observer_reports_the_box_of_a_row() {
    let mut p = page(GROUPED, "");
    eval(
        &mut p,
        "globalThis.seen = []; new IntersectionObserver(entries => entries.forEach(e => { \
         const r = e.boundingClientRect; \
         seen.push([e.target.id, e.isIntersecting, r.left, r.top, r.width, r.height].join(' ')) })) \
         .observe(document.getElementById('r2'))",
    );
    re_render(&mut p);
    p.deliver_layout_observations();
    assert_eq!(read(&mut p, "seen"), "r2 true 10 50 90 30");
}

/// Where the rows of a table go over several pages is `#11-table-fragment-source-cursor`.
/// On each page, the text and the row background of a cell that is there go together.
#[test]
fn split_table_keeps_text_and_background_of_a_cell_together() {
    let rows: String = (0..8)
        .map(|_| "<tr><td>A</td><td>BB</td></tr>".to_owned())
        .collect();
    let mut p = page(
        &format!("<table>{rows}</table>"),
        "tr { background-color: rgb(0, 255, 0) }",
    );
    let device = PageGeometry {
        sheet: Size::new(400., 130.),
        margins: EdgeSizes::uniform(0.),
    };
    let (printed, _) = build_paged_pipeline(
        &mut p.dom,
        &p.stylesheets,
        &p.font_db,
        device,
        p.engine_mode,
    );
    assert!(printed.pages.len() > 1);
    let mut painted = 0;
    for page in &printed.pages {
        let (runs, fills) = (runs(page), fills(page));
        assert_eq!(runs.len(), fills.len());
        for ((_, start), (color, cell)) in runs.iter().zip(&fills) {
            assert_eq!(*color, GREEN);
            assert!(
                (start.x - cell.origin.x).abs() < 0.01
                    && start.y > cell.origin.y
                    && start.y < cell.bottom(),
                "{start:?} in {cell:?}"
            );
        }
        painted += runs.len();
    }
    assert!(painted > 0);
}

#[test]
fn print_paints_text_and_backgrounds_in_the_cells() {
    let mut p = page(
        GROUPED,
        "tr { background-color: rgb(0, 255, 0) } #d { background-color: red }",
    );
    let device = PageGeometry {
        sheet: Size::new(400., 300.),
        margins: EdgeSizes::uniform(0.),
    };
    let (printed, _) = build_paged_pipeline(
        &mut p.dom,
        &p.stylesheets,
        &p.font_db,
        device,
        p.engine_mode,
    );
    assert_eq!(printed.pages.len(), 1);
    assert_text_in(&printed.pages[0], &four_cells());
    let [a, b, c, d] = four_cells().map(|cell| cell.1);
    assert_eq!(
        fills(&printed.pages[0]),
        [(GREEN, a), (GREEN, b), (GREEN, c), (GREEN, d), (RED, d)]
    );
}
