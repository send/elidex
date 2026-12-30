//! Tables from markup to paint, hit test, geometry and print: rows and row groups have
//! boxes (CSS Tables 3 §3.11), and their backgrounds are drawn by the cells (§5.3.2).

use super::pipeline::build_paged_pipeline;
use super::{build_pipeline_interactive, re_render, PipelineResult};
use elidex_ecs::Entity;
use elidex_layout::HitTestQuery;
use elidex_plugin::{
    EdgeSizes, InlineClientRects, LayoutBox, PageGeometry, Point, Rect, Size, Vector,
};
use elidex_render::{DisplayItem, DisplayList};

/// Two 40px columns and 10px spacing: cells start at x 10 and 60, rows at y 10 and 50.
/// The default family `serif` has no font on the Linux CI, and text without a font is not painted.
/// The text of a cell fits in its 40px, so no column grows to hold it.
const BASE: &str = "* { font-family: Arial, Liberation Sans, DejaVu Sans, Noto Sans } \
    body { margin: 0 } \
    table, .table { display: table; width: 110px; border-spacing: 10px } \
    td, .cell { display: table-cell; width: 40px; height: 30px; padding: 0; font-size: 10px } \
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
    list.ungrouped_items()
        .filter_map(|item| match item {
            DisplayItem::Text { glyphs, .. } => Some((glyphs.len(), glyphs[0].position)),
            _ => None,
        })
        .collect()
}

/// The filled rectangles in one of the test colours, in paint order.
fn fills(list: &DisplayList) -> Vec<([u8; 3], Rect)> {
    list.ungrouped_items()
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
fn cell_positioned_descendants_use_the_filled_slot() {
    let mut p = build_pipeline_interactive(
        "<table><tr><td id=c><div id=top></div><div id=bottom></div><div id=auto></div></td><td style='height:80px'></td></tr></table>",
        "td{padding:0;vertical-align:middle}#c{position:relative;height:50px;width:50px}div{position:absolute;width:10px;height:10px}#top{top:0;left:0}#bottom{bottom:0;right:0;height:25%}");
    for _ in 0..2 {
        re_render(&mut p);
        let c = rect(&p, "c").unwrap();
        assert_eq!(rect(&p, "top").unwrap().origin, c.origin);
        let bottom = rect(&p, "bottom").unwrap();
        assert_eq!(bottom.size.height, 20.);
        assert_eq!(bottom.origin.y - c.origin.y, 60.);
        assert_eq!(bottom.origin.x - c.origin.x, c.size.width - 10.);
        assert_eq!(rect(&p, "auto").unwrap().origin.y - c.origin.y, 40.);
    }
}

#[test]
fn cell_alignment_keeps_the_containing_block_owner() {
    for owner in ["table", "tr", "section"] {
        let mut p = build_pipeline_interactive(
            "<section><table><tr><td id=c><div id=a></div><div id=b></div></td></tr></table></section>",
            &format!("{owner}{{position:relative}}td{{height:50px;vertical-align:middle;padding:0}}#a{{position:absolute}}div{{width:10px;height:10px}}"));
        re_render(&mut p);
        let c = rect(&p, "c").unwrap();
        assert_eq!(rect(&p, "a").unwrap().origin.y - c.origin.y, 20., "{owner}");
    }
}

#[test]
fn outer_alignment_moves_a_nested_cells_positioned_child_once() {
    let mut p = build_pipeline_interactive(
        "<table><tr><td id=o><table><tr><td id=i><div id=a></div></td></tr></table></td></tr></table>",
        "table{border-spacing:0}td{vertical-align:middle;padding:0}#o{height:80px}#i{position:relative;width:50px;height:20px}#a{position:absolute;top:0;left:0;width:10px;height:10px}");
    re_render(&mut p);
    let inner = rect(&p, "i").unwrap();
    assert_eq!(inner.origin.y - rect(&p, "o").unwrap().origin.y, 30.);
    assert_eq!(rect(&p, "a").unwrap().origin, inner.origin);
}

#[test]
fn cell_padding_edge_anchors_positioned_boxes_with_inline_or_column_content() {
    for (content, css) in [
        ("", ""),
        ("text", ""),
        ("<div style='height:10px'></div>", "column-count:2"),
    ] {
        let mut p = build_pipeline_interactive(
            &format!("<table><tr><td id=c><div id=a></div>{content}</td></tr></table>"),
            &format!("td{{position:relative;height:50px;width:50px;padding:0;vertical-align:middle;{css}}}#a{{position:absolute;top:0;left:0;width:10px;height:10px}}"));
        re_render(&mut p);
        assert_eq!(
            rect(&p, "a").unwrap().origin,
            rect(&p, "c").unwrap().origin,
            "{content}"
        );
    }
}

#[test]
fn cell_alignment_in_vertical_writing_modes() {
    for (mode, align, offset) in [
        ("vertical-rl", "bottom", 0.),
        ("vertical-rl", "top", 40.),
        ("vertical-lr", "bottom", 40.),
        ("vertical-lr", "top", 0.),
        ("vertical-rl", "middle", 20.),
    ] {
        let mut p = build_pipeline_interactive("<table><tr><td id=c><div id=a></div></td></tr></table>",
            &format!("table{{writing-mode:{mode}}}td{{width:50px;padding:0;vertical-align:{align}}}div{{width:10px;height:10px}}"));
        re_render(&mut p);
        assert_eq!(
            rect(&p, "a").unwrap().origin.x - rect(&p, "c").unwrap().origin.x,
            offset,
            "{mode} {align}"
        );
    }
}

#[test]
fn spanning_cell_contributes_its_first_baseline() {
    let mut p = build_pipeline_interactive(
        "<section><table id=x><tr><td rowspan=2 style='vertical-align:baseline'><table><tr><td><div></div></table><div></div><td><div></div><tr><td><div></div></table><table id=y><tr><td><div></div></table></section>",
        "section{display:flex;align-items:baseline}table{border-spacing:0}td{padding:0;vertical-align:top}div{height:20px;width:20px}");
    re_render(&mut p);
    assert_eq!(
        rect(&p, "x").unwrap().origin.y,
        rect(&p, "y").unwrap().origin.y
    );
}

#[test]
fn cell_height_is_a_minimum() {
    let mut p = build_pipeline_interactive(
        "<table><tr><td id=c><div></div></td></tr></table>",
        "td{height:10px;padding:0}div{height:50px}",
    );
    re_render(&mut p);
    assert_eq!(rect(&p, "c").unwrap().size.height, 50.);
}

#[test]
fn table_border_colors_follow_groups_rules_and_frame() {
    use elidex_plugin::{ComputedStyle, CssColor};
    for (attrs, table_color, cell_color) in [
        ("", CssColor::RED, CssColor::GREEN),
        ("rules=RoWs", CssColor::BLACK, CssColor::BLACK),
        ("frame=HsIdEs", CssColor::BLACK, CssColor::GREEN),
        (
            "rules=unknown frame=unknown",
            CssColor::RED,
            CssColor::GREEN,
        ),
    ] {
        let p = page(
            &format!(
                "<table id=t {attrs}><tbody id=g><tr id=r><td id=a></td></tr></tbody></table>"
            ),
            "table{color:red}tbody,tr{color:blue}td{color:green}",
        );
        for (name, expected) in [
            ("t", table_color),
            ("g", table_color),
            ("r", table_color),
            ("a", cell_color),
        ] {
            let style = p.dom.world().get::<&ComputedStyle>(id(&p, name)).unwrap();
            for border in [
                style.border_top,
                style.border_right,
                style.border_bottom,
                style.border_left,
            ] {
                assert_eq!(border.color, expected, "{attrs} #{name}");
            }
        }
    }
}

/// Until #11-table-visibility-collapse-tracks, the ordinary `[hidden]` rule
/// must keep winning over each track's default display.
#[test]
fn hidden_tracks_do_not_reappear() {
    use elidex_plugin::{ComputedStyle, Display};
    let p = page("<table><colgroup hidden></colgroup><colgroup><col hidden></colgroup><thead hidden></thead><tbody hidden></tbody><tbody><tr hidden><td></td></tr></tbody><tfoot hidden></tfoot></table>", "");
    for tag in ["colgroup", "col", "thead", "tbody", "tr", "tfoot"] {
        let node = p
            .dom
            .query_by_tag(tag)
            .into_iter()
            .find(|&e| p.dom.get_attribute(e, "hidden").is_some())
            .unwrap();
        assert_eq!(
            p.dom.world().get::<&ComputedStyle>(node).unwrap().display,
            Display::None,
            "{tag}"
        );
    }
}

#[test]
fn direct_table_form_cannot_generate_a_box() {
    let mut p = page(
        "<table id=t></table><form id=f></form>",
        "form{display:block!important;height:20px}",
    );
    assert!(rect(&p, "f").is_some());
    eval(
        &mut p,
        "document.getElementById('t').appendChild(document.getElementById('f'))",
    );
    re_render(&mut p);
    assert!(rect(&p, "f").is_none());
    let style = p
        .dom
        .world()
        .get::<&elidex_plugin::ComputedStyle>(id(&p, "f"))
        .unwrap();
    assert_eq!(style.display, elidex_plugin::Display::None);
}

#[test]
fn table_cells_inherit_the_rows_vertical_alignment() {
    const HTML: &str = "<table id=t><thead><tr id=r><td id=a><div id=short></div></td><th id=b><div id=tall></div></th></tr></thead></table>";
    let layout = |extra: &str, direct: bool| {
        let mut p = page(
            HTML,
            &format!(
                "th,td{{height:auto;padding:0}}#short{{height:10px}}#tall{{height:50px}}{extra}"
            ),
        );
        if direct {
            eval(
                &mut p,
                "document.getElementById('t').appendChild(document.getElementById('r'))",
            );
            assert_eq!(p.dom.get_parent(id(&p, "r")), Some(id(&p, "t")));
            re_render(&mut p);
        }
        let cell = rect(&p, "a").unwrap();
        let offset = rect(&p, "short").unwrap().origin.y - cell.origin.y;
        (offset, cell.size, rect(&p, "t").unwrap().size)
    };
    for direct in [false, true] {
        assert_eq!(layout("", direct).0, 20.0);
        assert_eq!(layout("tr{vertical-align:bottom}", direct).0, 40.0);
        assert_eq!(
            layout("tr{vertical-align:bottom}td{vertical-align:top}", direct).0,
            0.0
        );
        assert_eq!(
            layout("#short{height:50px}", direct),
            layout("#short{height:50px}tr{vertical-align:top}", direct)
        );
    }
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
fn table_cell_height_hint_aligns_its_content() {
    let mut p = build_pipeline_interactive(
        "<table><tr><td id=cell height=50><div id=child></div></td></tr></table>",
        "td{vertical-align:middle;padding:0}div{height:10px}",
    );
    re_render(&mut p);
    let cell = rect(&p, "cell").unwrap();
    assert_eq!(cell.size.height, 50.0);
    assert_eq!(rect(&p, "child").unwrap().origin.y - cell.origin.y, 20.0);
}

#[test]
fn white_space_between_parts_paints_nothing() {
    let indented = GROUPED.replace("><", ">\n  <");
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

/// Also below and beside what a cell would take up by itself.
#[test]
fn a_point_in_a_cell_hits_the_cell() {
    let mut p = page(GROUPED, "#a, #d { width: 20px; height: 10px }");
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

/// CSS 2 §10.6.1: the last line advances by line-height, but the inline
/// content box ends at the font descent. Measure the fixture's actual face.
fn trailing_space(p: &PipelineResult, name: &str) -> f32 {
    let style = p
        .dom
        .world()
        .get::<&elidex_plugin::ComputedStyle>(id(p, name))
        .unwrap();
    let families: Vec<_> = style.font_family.iter().map(String::as_str).collect();
    let params = elidex_text::TextMeasureParams {
        families: &families,
        font_size: style.font_size,
        weight: style.font_weight,
        style: elidex_text::to_fontdb_style(style.font_style),
        letter_spacing: 0.,
        word_spacing: 0.,
    };
    let metrics = elidex_text::measure_text(&p.font_db, &params, "A").expect("fixture font");
    style.line_height.resolve_px(style.font_size) - (metrics.ascent - metrics.descent)
}

/// `vertical-align` moves the box of an inline element with its text, once per layout.
#[test]
fn inline_box_stays_at_its_text_at_every_layout() {
    let inner = "<table><tr><td id='a'><span id='s'>AAAA BBBB</span></td>\
                 <td id='b'></td></tr></table>";
    let outer = format!("<table><tr><td>{inner}</td></tr></table>");
    let near = |a: f32, b: f32| (a - b).abs() < 0.01;
    for html in [inner, &outer] {
        // Over two lines, and on one.
        for width in ["40px", "120px"] {
            let mut p = page(
                html,
                &format!(
                    "table {{ table-layout: fixed; width: 200px }} td {{ width: auto }} \
                     #a {{ width: {width}; height: auto; vertical-align: bottom }} #b {{ height: 150px }}"
                ),
            );
            let first = rect(&p, "s").expect("a box");
            assert!(near(
                first.bottom() + trailing_space(&p, "s"),
                rect(&p, "a").unwrap().bottom()
            ));
            for _ in 0..3 {
                assert_eq!(rect(&p, "s"), Some(first));
                let runs = runs(&p.display_list);
                assert!(!runs.is_empty());
                for (_, start) in runs {
                    assert!(first.contains(start), "{start:?} in {first:?}");
                }
                let lines = p
                    .dom
                    .world()
                    .get::<&InlineClientRects>(id(&p, "s"))
                    .map(|lines| lines.0.clone());
                assert_eq!(lines.is_ok(), width == "40px");
                if let Ok(lines) = lines {
                    let all = lines.iter().copied().reduce(|a, b| a.union(&b)).unwrap();
                    assert!(near(all.origin.y, first.origin.y), "{all:?} {first:?}");
                    assert!(near(all.bottom(), first.bottom()), "{all:?} {first:?}");
                }
                re_render(&mut p);
            }
        }
    }
}

/// The other shifts after a layout: a relative offset, and the place of a column.
#[test]
fn inline_box_stays_at_its_text_when_its_block_is_shifted() {
    let relative = "<div style='position: relative; left: 7px; top: 3px'>\
                    <span id='s'>AAAA</span></div>";
    let columns = "<div style='column-count: 2; column-gap: 20px; width: 220px; height: 50px'>\
                   <div style='height: 50px'></div><div><span id='s'>AAAA</span></div></div>";
    for (html, x) in [(relative, 7.), (columns, 120.)] {
        let mut p = page(html, "");
        let first = rect(&p, "s").expect("a box");
        assert_eq!(first.origin.x, x, "{html} {:?}", runs(&p.display_list));
        for _ in 0..3 {
            assert_eq!(rect(&p, "s"), Some(first), "{html}");
            let runs = runs(&p.display_list);
            assert_eq!(runs.len(), 1);
            assert!(first.contains(runs[0].1), "{runs:?} in {first:?}");
            re_render(&mut p);
        }
    }
}

/// The line rectangles of `s`, or its box where it has one line.
fn line_rects(p: &PipelineResult) -> Vec<Rect> {
    let entity = id(p, "s");
    if let Ok(lines) = p.dom.world().get::<&InlineClientRects>(entity) {
        return lines.0.clone();
    }
    vec![p
        .dom
        .world()
        .get::<&LayoutBox>(entity)
        .unwrap()
        .border_box()]
}

/// The lines of an inline element are in the column they were placed in, at every layout,
/// also where the last column of its block is another one.
#[test]
fn line_rects_stay_in_their_column_when_the_block_is_split() {
    let spans = [
        (
            "<span id='s'>AAAAAAAA BBBBBBBB</span> CCCCCCCC DDDDDDDD",
            0.,
        ),
        (
            "AAAAAAAA BBBBBBBB <span id='s'>CCCCCCCC DDDDDDDD</span>",
            120.,
        ),
    ];
    for fill in ["auto", "balance"] {
        for (text, x) in spans {
            let html = format!("<div id='c'><div id='b'>{text}</div></div>");
            let css = format!(
                "#c {{ column-count: 2; column-fill: {fill}; column-gap: 20px; width: 220px; \
                 height: 40px; line-height: 20px }}"
            );
            let mut p = page(&html, &css);
            for layout in 0..3 {
                let rects = line_rects(&p);
                let starts: Vec<Point> = rects.iter().map(|rect| rect.origin).collect();
                assert_eq!(
                    starts,
                    [Point::new(x, 0.), Point::new(x, 20.)],
                    "{fill} {text} layout {layout}"
                );
                let runs = runs(&p.display_list);
                for rect in rects {
                    assert!(
                        runs.iter().any(|(_, start)| rect.contains(*start)),
                        "{rect:?} has no text of {runs:?}"
                    );
                }
                re_render(&mut p);
            }
        }
    }
}

/// An element that begins on the second page has the box of that page, not the one it had
/// before the pages were made.
#[test]
fn an_element_that_begins_on_a_later_page_has_its_box_there() {
    let mut p = page(
        "<div id='b'>AAAAAAAA BBBBBBBB <span id='s'>CCCCCCCC DDDDDDDD</span></div>",
        "#b { width: 100px; line-height: 20px }",
    );
    let place = |p: &PipelineResult| {
        let layout = p.dom.world().get::<&LayoutBox>(id(p, "s")).unwrap();
        (layout.content.origin.y, layout.content.size.height)
    };
    let height = 40. - trailing_space(&p, "s");
    assert_eq!(place(&p), (40., height));
    let device = PageGeometry {
        sheet: Size::new(400., 40.),
        margins: EdgeSizes::uniform(0.),
    };
    let sheets = p.print_sheets();
    let (printed, _) = build_paged_pipeline(&mut p.dom, &sheets, &p.font_db, device, p.engine_mode);
    assert_eq!(printed.pages.len(), 2);
    assert_eq!(place(&p), (0., height));
}

/// A block that is split deeper, or text directly in the columns: no rectangle moves to
/// the last column from the first, and none moves again at the next layout.
#[test]
fn line_rects_of_other_split_content_do_not_drift() {
    let text = "<span id='s'>A\nBB</span>\nC\nD";
    for html in [
        format!("<div id='c'><div><div>{text}</div></div></div>"),
        format!("<div id='c'>{text}</div>"),
    ] {
        let mut p = page(
            &html,
            "#c { column-count: 2; column-fill: auto; column-gap: 20px; width: 220px; \
             height: 40px; white-space: pre; line-height: 20px }",
        );
        for _ in 0..3 {
            let starts: Vec<Point> = line_rects(&p).iter().map(|r| r.origin).collect();
            assert_eq!(starts, [Point::new(0., 0.), Point::new(0., 20.)], "{html}");
            re_render(&mut p);
        }
    }
}

#[test]
fn rows_and_row_groups_without_cells_lose_their_boxes() {
    // The last cell of the table goes.
    let mut p = page(
        "<table id='t'><tbody id='g'><tr id='r1'><td id='a'>A</td></tr></tbody></table>",
        "",
    );
    assert!(rect(&p, "r1").is_some() && rect(&p, "g").is_some());
    eval(&mut p, "document.getElementById('a').remove()");
    re_render(&mut p);
    assert_eq!((rect(&p, "r1"), rect(&p, "g")), (None, None));

    // The rows of one group go, and another group stays.
    let mut p = page(
        "<table id='t'><tbody id='g'><tr id='r1'><td>A</td></tr></tbody>\
         <tbody id='h'><tr><td>BB</td></tr></tbody></table>",
        "",
    );
    eval(&mut p, "document.getElementById('r1').remove()");
    re_render(&mut p);
    assert_eq!(rect(&p, "g"), None);
    assert_eq!(rect(&p, "h"), Some(Rect::new(10., 10., 90., 30.)));
}

#[test]
fn a_cell_fills_its_columns_with_collapsed_borders() {
    let p = page(
        GROUPED,
        "table { border-collapse: collapse; table-layout: fixed; width: 100px } \
         td { width: auto; border: 4px solid blue }",
    );
    let [a, b, row] = ["a", "b", "r1"].map(|name| rect(&p, name).expect("a box"));
    assert_eq!((a.origin.x, a.size.width), (0., 50.));
    assert_eq!((b.origin.x, b.size.width), (50., 50.));
    assert_eq!(row, a.union(&b));
}

#[test]
fn a_cell_over_two_columns_fills_them_from_right_to_left() {
    let p = page(
        "<table id='t'><tr><td id='a' colspan='2'>A</td></tr>\
         <tr><td id='c'>CCC</td><td id='d'>DDDD</td></tr></table>",
        "table { direction: rtl } #a { width: auto }",
    );
    assert_eq!(rect(&p, "a"), Some(Rect::new(10., 10., 90., 30.)));
    assert_eq!(rect(&p, "c"), Some(Rect::new(60., 50., 40., 30.)));
}

/// CSS 2 §17.5.3. The 20px line exceeds the specified 10px height. Each side adds
/// 10% of the 200px table width, giving a 60px row.
#[test]
fn rows_have_room_for_percentage_padding() {
    let p = page(
        GROUPED,
        "table { table-layout: fixed; width: 200px; border-spacing: 0 } \
         td { width: auto; height: 10px; line-height: 20px; padding: 10% }",
    );
    for (name, x, y) in [
        ("a", 0., 0.),
        ("b", 100., 0.),
        ("c", 0., 60.),
        ("d", 100., 60.),
    ] {
        assert_eq!(rect(&p, name), Some(Rect::new(x, y, 100., 60.)), "#{name}");
    }
}

/// CSS Backgrounds 3 §2.1 and CSS Tables 3 §5.3.2. The first image is
/// closest to the viewer in both cells of the row.
#[test]
fn row_background_layers_paint_back_to_front_in_each_cell() {
    let p = page(GROUPED, "#r1 { color:red; background-image: linear-gradient(currentcolor, red), linear-gradient(blue, blue); background-repeat: no-repeat } td { color:green }");
    let colors: Vec<_> = p
        .display_list
        .ungrouped_items()
        .filter_map(|item| match item {
            DisplayItem::LinearGradient { stops, .. } => {
                let color = stops.first().expect("gradient stop").1;
                Some([color.r, color.g, color.b])
            }
            _ => None,
        })
        .collect();
    assert_eq!(colors, [BLUE, RED, BLUE, RED]);
}

/// CSS Tables 3 §5.3.2: an image is positioned and sized on the row, and drawn in all of
/// the cell, which repeats it below the row.
#[test]
fn a_spanning_cell_is_filled_by_the_image_of_its_row() {
    let image = "#r1 { background-image: linear-gradient(red, blue) } \
                 table { border-spacing: 0; width: 80px }";
    for (css, step) in [
        ("", Size::new(0., 30.)),
        ("#r1 { background-repeat: no-repeat }", Size::ZERO),
    ] {
        let p = page(SPANNING, &format!("{image} {css}"));
        assert_eq!(rect(&p, "a"), Some(Rect::new(0., 0., 40., 60.)));
        let layers: Vec<_> = p
            .display_list
            .ungrouped_items()
            .filter_map(|item| match item {
                DisplayItem::LinearGradient {
                    painting_area,
                    pattern,
                    ..
                } => Some((*painting_area, pattern.tile, pattern.step)),
                _ => None,
            })
            .collect();
        let tile = Rect::new(0., 0., 80., 30.);
        assert_eq!(
            layers,
            [
                (Rect::new(0., 0., 40., 60.), tile, step),
                (Rect::new(40., 0., 40., 30.), tile, Size::ZERO)
            ],
            "{css}"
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
    let sheets = p.print_sheets();
    let (printed, _) = build_paged_pipeline(&mut p.dom, &sheets, &p.font_db, device, p.engine_mode);
    assert!(printed.pages.len() > 1);
    let mut count = 0;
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
        count += runs.len();
    }
    assert!(count > 0);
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
    let sheets = p.print_sheets();
    let (printed, _) = build_paged_pipeline(&mut p.dom, &sheets, &p.font_db, device, p.engine_mode);
    assert_eq!(printed.pages.len(), 1);
    assert_text_in(&printed.pages[0], &four_cells());
    let cells = four_cells().map(|cell| cell.1);
    let mut expected = cells.map(|cell| (GREEN, cell)).to_vec();
    expected.push((RED, cells[3]));
    assert_eq!(fills(&printed.pages[0]), expected);
}

#[test]
fn translucent_row_groups_both_cell_backgrounds_and_their_text() {
    let p = page(GROUPED, "#r1 { opacity:.5; background:red }");
    let mut cells = 0;
    let mut runs = Vec::new();
    for (item, groups) in p.display_list.grouped_items() {
        match item {
            DisplayItem::SolidRect { color, .. } if [color.r, color.g, color.b] == RED => {
                assert_eq!(groups, [0.5]);
                assert_eq!(color.a, 255);
                cells += 1;
            }
            DisplayItem::Text { .. } => runs.push(groups),
            _ => {}
        }
    }
    assert_eq!(cells, 2);
    assert_eq!(runs, [vec![0.5], vec![0.5], vec![], vec![]]);
}
