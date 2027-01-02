//! Boxes with inline content that breaks. Each line, atomic box and inline box is painted once,
//! under the transform and the clip of the part of the box in its own column.

use super::*;

const FIRST: &str = "in 0,0 200x100:";
const SECOND: &str = "in 200,0 200x100:";

fn p(css: &str, content: Tree) -> Tree {
    div("P", css, content)
}

fn a(css: &str) -> Tree {
    atomic("A", css, Tree::new())
}

#[test]
#[allow(clippy::too_many_lines)] // a flat table of pages
fn lines_in_a_broken_paragraph() {
    let mut pages = Differences::default();
    let parts = "P 0,0 200x100; P 200,0 200x100;";
    let below = |css: &str| div("C", css, p("", lines(10)));
    let want = format!(
        "no clip: C 0,0 200x100; C 200,0 200x100; {parts} t 0: 0 20 40 60 80 200: 0 20 40 60 80;"
    );
    pages.page("12", &filled(2), below(""), &[&want]);
    let want = "no clip: C 7,0 200x100; C 207,0 200x100; P 7,0 200x100; P 207,0 200x100; \
                t 7: 0 20 40 60 80 207: 0 20 40 60 80;";
    pages.page(
        "17",
        &filled(2),
        below("position:relative;left:7px"),
        &[want],
    );
    let content = div("W", "margin-top:5px", p("margin-top:10px", lines(8)));
    let want = "no clip: C 0,5 200x110; C 200,0 200x75; W 0,10 200x110; W 200,5 200x70; \
                P 0,10 200x100; P 200,15 200x60; t 0: 10 30 50 70 90 200: 15 35 55;";
    pages.page("16", &filled(2), div("C", "", content), &[want]);

    let want = format!("no clip: {parts} t 0: 0 20 40 60 80 200: 0 20 40 60 80;");
    pages.page("derived: no effect", &filled(2), p("", lines(10)), &[&want]);
    let want = format!("no clip: {parts} t 190: 80 60 40 20 0 390: 80 60 40 20 0;");
    pages.page("15", &filled(2), p(TURNED, lines(10)), &[&want]);
    let word = || [text(&"1".repeat(25)), text("\n"), lines(9)].concat();
    let want = "no clip: P 0,10 200x100; P 200,10 200x100; \
                t 0: 10 (250 wide) 30 50 70 90 200: 10 30 50 70 90;";
    let css = "transform:translateY(10px)";
    pages.page("25", &filled(2), p(css, word()), &[want]);
    let first = format!("{FIRST} t 0: 0 (250 wide) 20 40 60 80;");
    let second = format!("{SECOND} t 200: 0 20 40 60 80;");
    let want = [&format!("no clip: {parts}"), first.as_str(), &second];
    for css in [CLIPS, "overflow:scroll"] {
        pages.page("26", &filled(2), p(css, word()), &want);
    }
    let want = "no clip: marker -15: 0; P 0,0 200x100; P 200,0 200x60; \
                t 0: 0 20 40 60 80 200: 0 20 40;";
    pages.page("46", &filled(2), p("display:list-item", lines(8)), &[want]);
    let css = "transform:rotateY(180deg);backface-visibility:hidden";
    pages.page("48", &filled(2), p(css, lines(10)), &[]);

    let page = Page::laid_out(&filled(2), p("", lines(8)));
    let points = [(100.0, 10.0), (100.0, 90.0), (300.0, 10.0), (300.0, 90.0)];
    assert_eq!(
        points.map(|(x, y)| page.hit(x, y)),
        ["P", "P", "P", "-"],
        "51"
    );
    pages.done();
}

// Each text line has one 10x20 background immediately before its glyphs.
fn span_lines(x: u16, rows: &[u16]) -> String {
    use std::fmt::Write;
    let mut lines = String::new();
    for y in rows {
        write!(lines, " S {x},{y} 10x20; t {x}: {y};").unwrap();
    }
    lines
}

// Both columns must hit the painted span.
// Include the grid and paragraph probes, then the four corners of each S background.
fn check_split_span(
    pages: &mut Differences,
    name: &str,
    page: &Page,
    want: &[&str],
    x: f32,
    rows: &[f32],
    probes: &[(f32, f32)],
) {
    let painted = page.paint();
    pages.check(name, &report(&painted), want);
    let mut points = probes.to_vec();
    for &y in rows {
        for dy in [0.6, 19.4] {
            points.extend([(x + 0.6, y + dy), (x + 9.4, y + dy)]);
        }
    }
    for (x, y) in points {
        assert_eq!(page.hit(x, y), "S", "{name} at {x},{y}");
    }
    pages.check(name, &page.wrong_hits(&painted), &[]);
}

/// What is in a line, and what is on another layer than the lines.
#[test]
#[allow(clippy::too_many_lines)] // a flat table of pages
fn inline_boxes_in_a_broken_paragraph() {
    let mut pages = Differences::default();
    let parts = "no clip: P 0,0 200x100; P 200,0 200x100;";
    let content = [a("position:relative;left:200px;z-index:1"), lines(10)].concat();
    let want = format!("{parts} t 20: 0 0: 20 40 60 80 200: 0 20 40 60 80; A 200,0 20x20;");
    let css = "transform:translateX(0)";
    pages.page("28", &filled(2), p(css, content), &[&want]);

    // The run begins with the atomic: its lines are not all in the column of that.
    let content = [a(""), lines(10)].concat();
    let want = format!("{parts} t 170: 80 190: 60 40 20 0 390: 80 60 40 20 0; A 180,80 20x20;");
    let page = Page::laid_out(&filled(2), p(TURNED, content));
    pages.laid_out("32", &page, &[&want]);
    assert_eq!(page.hit(190.0, 90.0), "A");
    assert_eq!(page.hit(590.0, 90.0), "-");
    let content = [span("A", "", text("11")), text("\n"), lines(9)].concat();
    let want =
        format!("{parts} A 180,80 20x20; t 180: 80 (20 wide) 190: 60 40 20 0 390: 80 60 40 20 0;");
    let page = Page::laid_out(&filled(2), p(TURNED, content));
    pages.laid_out("32, inline", &page, &[&want]);
    assert_eq!(page.hit(190.0, 90.0), "A");
    assert_eq!(page.hit(390.0, 90.0), "P");

    // `Q` goes with `A`, not with the `span`, which has content in both columns.
    let inner = || div("Q", "position:relative;height:20px", Tree::new());
    let content = [
        lines(6),
        text("\n"),
        atomic("A", "", inner()),
        text("\n1\n1\n1"),
    ]
    .concat();
    let all = &[80, 60, 40, 20, 0];
    let beside_atomic = &[80, 40, 20, 0];
    let probes = &[(399.4, 0.6), (399.4, 99.4)];
    let want = format!(
        "{parts}{}{} A 380,60 20x20; Q 380,60 20x20;",
        span_lines(190, all),
        span_lines(390, beside_atomic)
    );
    let split = |content| Page::laid_out(&filled(2), p(TURNED, span("S", "", content)));
    check_split_span(
        &mut pages,
        "35",
        &split(content),
        &[&want],
        390.,
        &[80., 40., 20., 0.],
        probes,
    );
    let content = [text("1\n"), atomic("A", "", inner()), text("\n"), lines(8)].concat();
    let want = format!(
        "{parts}{}{} A 180,60 20x20; Q 180,60 20x20;",
        span_lines(190, beside_atomic),
        span_lines(390, all)
    );
    check_split_span(
        &mut pages,
        "derived: 35, in line 2",
        &split(content),
        &[&want],
        390.,
        &[80., 60., 40., 20., 0.],
        probes,
    );

    let content = [
        span("S", "position:relative", text("1")),
        text("\n"),
        lines(9),
    ]
    .concat();
    let want = [
        parts,
        &format!("{FIRST} t 0: 20 40 60 80;"),
        &format!("{SECOND} t 200: 0 20 40 60 80;"),
        &format!("{FIRST} S 0,0 10x20; t 0: 0;"),
    ];
    pages.page("38", &filled(2), p(CLIPS, content), &want);

    let parts = "no clip: P 0,0 200x100;";
    let next_part = "no clip: P 200,0 200x60;";
    let css = "overflow:hidden;opacity:0.5";
    let word = |css: &str| div("D", &format!("position:relative;{css}"), text("123"));
    let short = "in 200,0 200x60:";
    for (page, moved, x) in [
        ("52", "", "0"),
        // The transform of a box in a line is that of its text too, wherever the box is.
        ("derived: 52, moved", "transform:translateX(5px)", "5"),
    ] {
        let content = [span("S", "", word(moved)), text("\n"), lines(7)].concat();
        let want = [
            parts,
            &format!("{FIRST} t 0: 20 40 60 80; D {x},0 30x20; t {x}: 0 (30 wide);"),
            next_part,
            &format!("{short} t 200: 0 20 40;"),
        ];
        pages.page(page, &filled(2), p(css, content), &want);
    }
    let content = [lines(6), text("\n"), word(""), text("\n1")].concat();
    let want = [
        parts,
        &format!("{FIRST}{}", span_lines(0, &[0, 20, 40, 60, 80])),
        next_part,
        &format!(
            "{short}{} D 200,20 30x20; t 200: 20 (30 wide);",
            span_lines(200, &[0, 40])
        ),
    ];
    let page = Page::laid_out(&filled(2), p(css, span("S", "", content)));
    check_split_span(
        &mut pages,
        "53",
        &page,
        &want,
        200.,
        &[0., 40.],
        &[(206.7, 6.7), (206.7, 46.7), (200.6, 0.6), (200.6, 59.4)],
    );
    pages.done();
}

/// Blocks beside a run that breaks.
#[test]
fn lines_and_blocks_in_a_broken_block() {
    let mut pages = Differences::default();
    let c = |css: &str, content: Tree| div("C", css, content);
    let parts = "no clip: C 0,0 200x100; C 200,0 200x100;";
    let head = || div("B", "height:40px", Tree::new());
    let want = [
        parts,
        &format!("{FIRST} B 0,0 200x40; t 0: 40 60 80;"),
        &format!("{SECOND} t 200: 0 20 40 60 80;"),
    ];
    let page = Page::laid_out(&filled(2), c(CLIPS, [head(), lines(8)].concat()));
    pages.laid_out("37", &page, &want);
    assert_eq!(page.hit(100.0, 10.0), "B");
    let want = "no clip: C 0,0 200x100; C 200,0 200x100; C 400,0 200x100; B 0,60 200x40; \
                t 190: 40 20 0 390: 80 60 40 20 0 590: 80 60 40 20 0;";
    let content = c(TURNED, [head(), lines(13)].concat());
    pages.page("40", &filled(3), content, &[want]);
    let content = [a("position:relative"), blocks(1), lines(8)].concat();
    let want = [
        parts,
        &format!("{FIRST} b 0: 20; t 0: 40 60 80;"),
        &format!("{SECOND} t 200: 0 20 40 60 80;"),
        &format!("{FIRST} A 0,0 20x20;"),
    ];
    pages.page("44", &filled(2), c(IN_FRONT, content), &want);
    // Derived. Whole runs that begin with a text, one of them in a box that is no box.
    let run = || text("1");
    let no_box = span("D", "display:contents", run());
    let content = [run(), blocks(3), no_box, blocks(4), run()].concat();
    let want = [
        parts,
        &format!("{FIRST} b 0: 20 40 60;"),
        &format!("{SECOND} b 200: 0 20 40 60;"),
        &format!("{FIRST} t 0: 0 80;"),
        &format!("{SECOND} t 200: 80;"),
    ];
    pages.page("whole runs", &filled(2), c(CLIPS, content), &want);
    pages.done();
}

#[test]
fn absolute_and_fixed_boxes_in_a_broken_paragraph() {
    let mut pages = Differences::default();
    let small = |css: &str| div("X", &format!("width:20px;height:20px;{css}"), Tree::new());
    let content = |css: &str, count| [lines(count), small(css)].concat();
    // An absolute box is where the last layout of `P` put it.
    let want = "no clip: P 0,0 200x100; P 200,0 200x100; P 400,0 200x100; \
                t 190: 80 60 40 20 0 390: 80 60 40 20 0 590: 80 60 40 20 0; X 580,80 20x20;";
    let absolute = "position:absolute;left:0;top:0";
    pages.page(
        "derived: turned",
        &filled(3),
        p(TURNED, content(absolute, 15)),
        &[want],
    );
    let parts = "no clip: P 0,0 200x100; P 200,0 200x100;";
    let first = format!("{FIRST} t 0: 0 20 40 60 80;");
    let want = [
        parts,
        &first,
        &format!("{SECOND} t 200: 0 20 40 60 80; X 200,0 20x20;"),
    ];
    pages.page(
        "derived: clipped",
        &filled(2),
        p(IN_FRONT, content(absolute, 10)),
        &want,
    );
    // `P` does not contain a fixed box.
    let want = [
        parts,
        &first,
        &format!("{SECOND} t 200: 0 20 40 60 80;"),
        "no clip: X 5,5 20x20;",
    ];
    let fixed = "position:fixed;left:5px;top:5px";
    pages.page(
        "derived: fixed",
        &filled(2),
        p(IN_FRONT, content(fixed, 10)),
        &want,
    );
    pages.done();
}

/// Derived. One line in each of many columns: the first, a middle and the last are turned each
/// around its own part.
#[test]
fn lines_and_atomics_in_many_columns() {
    let mut pages = Differences::default();
    let line = |name| atomic(name, "", Tree::new());
    let content = [
        line("A"),
        text("\n"),
        lines(13),
        text("\n"),
        line("B"),
        text("\n"),
        lines(13),
        text("\n"),
        line("D"),
    ];
    let css = format!("{TURNED};orphans:1;widows:1");
    let columns = columns(2, "column-fill:auto;height:20px");
    let page = Page::laid_out(&columns, p(&css, content.concat()));
    let painted = page.paint();
    let of = |name: &str| {
        let items = painted.iter().filter(|item| item.what == name);
        items.map(|item| rect(item.rect)).collect::<Vec<_>>()
    };
    assert_eq!(of("P").len(), 29);
    for (name, column) in [("A", 0), ("B", 14), ("D", 28)] {
        let x = column * 200 + 180;
        pages.check(name, &of(name), &[&format!("{x},0 20x20")]);
    }
    let digits = (0..29).filter(|column| ![0, 14, 28].contains(column));
    let digits: Vec<_> = digits
        .map(|column| format!("{},0 10x20", column * 200 + 190))
        .collect();
    let digits: Vec<_> = digits.iter().map(String::as_str).collect();
    pages.check("lines", &of("t"), &digits);
    pages.check("hits", &page.wrong_hits(&painted), &[]);
    pages.done();
}

/// Pages 57 and 58. `C` contains `X`, also through `B`, which is positioned but not transformed.
/// Layout puts `X` at its place in the viewport
/// (`#11-fixed-box-in-positioned-box-ignores-outer-transform`).
#[test]
fn a_fixed_box_in_a_positioned_box_in_a_transformed_one() {
    let mut pages = Differences::default();
    let laid_out = |css: &str| {
        let fixed = "position:fixed;left:5px;top:5px;width:20px;height:20px";
        let fixed = div("X", fixed, Tree::new());
        let positioned = div("B", "height:40px;position:relative", fixed);
        let content = [positioned, lines(8)].concat();
        Page::laid_out(&filled(2), div("C", css, content))
    };
    let page = laid_out("transform:rotateY(180deg);backface-visibility:hidden");
    pages.check("57", &report(&page.paint()), &[]);
    pages.check("57, hit", &[page.hit(10.0, 10.0).into()], &["-"]);
    let page = laid_out("transform:translateX(10px)");
    let want = "no clip: C 10,0 200x100; C 210,0 200x100; t 10: 40 60 80 210: 0 20 40 60 80; \
                B 10,0 200x40; X 15,5 20x20;";
    pages.check("58", &report(&page.paint()), &[want]);
    // The second point is in `X`, but not in `X` without the translation.
    let hits = [12.0, 30.0].map(|x| page.hit(x, 10.0).to_owned());
    pages.check("58, hits", &hits, &["B", "X"]);
    pages.done();
}

/// Derived from page 47. Each part paints its content as a whole box at its place does. The two
/// parts do not give the same 200px apart: `project_to_2d` linearises the perspective at the
/// corner of the page.
#[test]
fn perspective_of_each_part() {
    let leaning = |name| atomic(name, "transform:rotateX(45deg)", Tree::new());
    let content = [leaning("A"), lines(5), text("\n"), leaning("B"), lines(5)].concat();
    let broken = Page::laid_out(&filled(2), p("perspective:200px", content));
    let at = |page: &Page, name: &str| {
        let painted = page.paint();
        let items: Vec<_> = painted.iter().filter(|item| item.what == name).collect();
        assert_eq!(items.len(), 1);
        rect(items[0].rect)
    };
    for (name, x) in [("A", 0), ("B", 200)] {
        let css = format!("margin-left:{x}px;width:200px;height:100px;perspective:200px");
        let whole = Page::laid_out(&css, leaning(name));
        assert_eq!(at(&broken, name), at(&whole, name), "{name}");
        assert_ne!(at(&broken, name), format!("{x},0 20x20"), "{name}");
    }
}

/// Derived. Any `transform` but `none` makes a box contain its fixed descendants (css-transforms-1
/// §2), so they scroll with it, also if the matrix changes nothing. `X` is in the last column of `P`:
/// `#11-absolute-box-ignores-columns-of-its-containing-block`.
#[test]
fn a_fixed_box_in_a_broken_box_with_an_identity_transform() {
    use elidex_layout::{hit_test_with_scroll, HitTestQuery};
    let scroll = elidex_plugin::Vector::new(0.0, 3.0);
    let css = "position:fixed;left:5px;top:5px;width:20px;height:20px";
    let laid_out = |count| {
        let content = [lines(count), div("X", css, Tree::new())].concat();
        Page::laid_out(&filled(2), p("transform:translateX(0)", content))
    };
    let painted = |page: &Page| {
        let list = build_display_list_with_scroll(&page.dom, &page.fonts, true, scroll);
        report(&page.painted(&list))
    };
    let page = laid_out(10);
    let want =
        "no clip: P 0,-3 200x100; P 200,-3 200x100; t 0: -3 17 37 57 77 200: -3 17 37 57 77; \
                X 205,2 20x20;";
    assert_eq!(painted(&page), [want]);
    let hit = |y| {
        let point = Point::new(210.0, y);
        hit_test_with_scroll(&page.dom, &HitTestQuery { point, scroll })
            .map(|hit| hit.target.entity())
    };
    let [x, p] = ["X", "P"].map(|name| page.named(name));
    assert_eq!([3.0, 21.0, 23.0].map(hit), [Some(x), Some(x), Some(p)]);
    // The same in a box that is whole.
    let want = "no clip: P 0,-3 200x60; t 0: -3 17 37; X 5,2 20x20;";
    assert_eq!(painted(&laid_out(3)), [want]);
}

fn half_groups(list: &DisplayList) -> usize {
    assert_nested(list);
    list.iter()
        .filter(|item| matches!(item, DisplayItem::PushOpacity { alpha } if *alpha == 0.5))
        .count()
}

fn background_name(page: &Page, color: elidex_plugin::CssColor) -> &str {
    assert_eq!(color.b, 9);
    page.nodes[usize::from(color.r) * 256 + usize::from(color.g)]
        .0
        .as_str()
}

#[test]
fn shared_inline_opacity_with_trailing_text() {
    let inner = span(
        "S",
        "opacity:.5",
        [text("1"), a("transform:translateX(-10px)")].concat(),
    );
    let page = Page::laid_out("width:200px", [inner, text("2")].concat());
    let list = build_display_list(&page.dom, &page.fonts);
    let painted = page.painted(&list);
    assert_eq!(half_groups(&list), 1, "{:?}", report(&painted));
    let layers: Vec<_> = list
        .grouped_items()
        .filter_map(|(item, groups)| match item {
            DisplayItem::Text { .. } => Some(("text", groups)),
            DisplayItem::SolidRect { color, .. } => Some((background_name(&page, *color), groups)),
            _ => None,
        })
        .collect();
    assert_eq!(
        layers,
        [
            ("S", vec![0.5]),
            ("text", vec![0.5]),
            ("A", vec![0.5]),
            ("text", vec![])
        ]
    );
}

#[test]
fn shared_inline_opacity_with_atomics_in_one_column() {
    let inner = span(
        "S",
        "opacity:.5",
        [
            a(""),
            atomic("B", "transform:translateX(-10px)", Tree::new()),
        ]
        .concat(),
    );
    let page = Page::laid_out(
        &filled(2),
        p(
            "overflow:hidden;background:transparent",
            [inner, text("\n"), lines(9)].concat(),
        ),
    );
    let list = build_display_list(&page.dom, &page.fonts);
    let painted = page.painted(&list);
    assert_eq!(half_groups(&list), 1, "{:?}", report(&painted));
    let grouped = list
        .grouped_items()
        .filter(|(item, groups)| matches!(item, DisplayItem::SolidRect { .. }) && groups == &[0.5])
        .count();
    assert_eq!(grouped, 2);
    if let Some(pixels) = crate::vello_backend::tests::readback(&list) {
        // A only, A under B, B only: the same red channel over white.
        for x in [5_usize, 15, 25] {
            let red = pixels[8 * 256 + x * 4];
            assert!((127..=128).contains(&red), "x={x}, red={red}");
        }
    }
}

#[test]
fn shared_inline_opacity_per_column() {
    let content = [
        a(""),
        text("\n"),
        lines(5),
        text("\n"),
        a("opacity:.25"),
        text("\n"),
        lines(3),
    ]
    .concat();
    let page = Page::laid_out(
        &filled(2),
        p(
            "overflow:hidden;transform:translateX(2px)",
            span("S", "opacity:.5", content),
        ),
    );
    let list = build_display_list(&page.dom, &page.fonts);
    assert_eq!(half_groups(&list), 2);
    let layers: Vec<_> = list
        .grouped_items()
        .filter_map(|(item, groups)| match item {
            DisplayItem::SolidRect { color, .. } if !groups.is_empty() => {
                Some((background_name(&page, *color), groups))
            }
            _ => None,
        })
        .collect();
    // Each 100px column has five 20px lines. A occupies the first line
    // in column one and the second in column two. S paints behind each digit.
    let painted = page.painted(&list);
    let positions = |name: &str| {
        painted
            .iter()
            .filter(|item| item.what == name)
            .map(|item| rect(item.rect))
            .collect::<Vec<_>>()
    };
    let lines = [
        "2,20 10x20",
        "2,40 10x20",
        "2,60 10x20",
        "2,80 10x20",
        "202,0 10x20",
        "202,40 10x20",
        "202,60 10x20",
        "202,80 10x20",
    ];
    assert_eq!(positions("A"), ["2,0 20x20", "202,20 20x20"]);
    assert_eq!(positions("t"), lines);
    assert_eq!(positions("S"), lines);
    let mut expected = vec![("S", vec![0.5]); 4];
    expected.push(("A", vec![0.5]));
    expected.extend(vec![("S", vec![0.5]); 4]);
    expected.push(("A", vec![0.5, 0.25]));
    assert_eq!(layers, expected);
}

#[test]
fn shared_inline_opacity_preserves_text_positions() {
    for css in ["direction:rtl", "writing-mode:vertical-rl;height:200px"] {
        let positions = |alpha| {
            let inner = span("I", alpha, [text("1"), a("")].concat());
            let outer = span("S", alpha, [inner, text("2")].concat());
            let page = Page::laid_out(
                css,
                [outer, span("T", alpha, [a(""), text("3")].concat())].concat(),
            );
            let list = build_display_list(&page.dom, &page.fonts);
            assert_nested(&list);
            assert_eq!(half_groups(&list), if alpha.is_empty() { 0 } else { 3 });
            list.iter()
                .filter_map(|item| match item {
                    DisplayItem::Text { glyphs, .. } => glyphs.first().map(|glyph| glyph.position),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        let opaque = positions("");
        assert_eq!(opaque.len(), 3);
        assert_eq!(positions("opacity:.5"), opaque);
    }
}

/// CSS Transforms 1 #transformable-element. A positioned span paints its
/// own background but only the transform of the containing block applies.
#[test]
fn transforms_on_inline_boxes() {
    let css = "position:relative;transform-origin:0 0;transform:scale(2)";
    let check = |page: Page, width| {
        let painted = page.paint();
        let item = painted.iter().find(|item| item.what == "X").unwrap();
        assert_eq!(rect(item.rect), format!("0,0 {width}x{width}"));
        assert_eq!(page.hit(10., 10.), "X");
        assert_eq!(page.hit(30., 10.) == "X", width == 40);
    };
    let plain = || span("X", css, text("11"));
    check(Page::laid_out("", plain()), 20);
    check(Page::laid_out(css, plain()), 40);
    check(Page::laid_out("", atomic("X", css, Tree::new())), 40);
    check(
        Page::laid_out(
            "",
            node(
                "img",
                "X",
                "display:inline;position:relative;transform-origin:0 0;transform:scale(2)",
                Tree::new(),
            ),
        ),
        40,
    );
    let content = [plain(), text("\n"), lines(9)].concat();
    check(Page::laid_out(&filled(2), p(CLIPS, content)), 20);
}

#[test]
fn ordinary_inline_transform_does_not_isolate_positioned_children() {
    let square = "position:absolute;left:0;top:0;width:20px;height:20px";
    for (effect, top) in [
        ("transform:scale(1)", "X"),
        ("perspective:100px", "X"),
        ("will-change:transform", "X"),
        ("will-change:perspective,opacity", "Y"),
        ("transform:scale(1);opacity:0.8", "Y"),
    ] {
        let x = div("X", &format!("{square};z-index:2"), Tree::new());
        let inline = span(
            "P",
            &format!("position:relative;{effect}"),
            [text("1"), x].concat(),
        );
        let y = div("Y", &format!("{square};z-index:1"), Tree::new());
        let page = Page::laid_out("position:relative", [inline, y].concat());
        let painted = page.paint();
        let last = painted
            .iter()
            .rev()
            .find(|item| item.what == "X" || item.what == "Y")
            .unwrap();
        assert_eq!(last.what, top, "{effect}");
        assert_eq!(page.hit(5., 5.), top, "{effect}");
    }
}

#[test]
fn transformed_inline_button_contains_positioned_children() {
    for position in ["absolute", "fixed"] {
        let css = format!("position:{position};left:0;top:0;width:20px;height:20px");
        let x = div("X", &css, Tree::new());
        let button = node(
            "button",
            "P",
            "display:inline;margin-left:80px;padding:0;border:0;transform:translateX(0)",
            [text("1"), x].concat(),
        );
        let mut page = Page::new(&div("M", "", button));
        let p = page.named("P");
        let control =
            elidex_form::FormControlState::from_element("button", &Attributes::default()).unwrap();
        page.dom.world_mut().insert_one(p, control).unwrap();
        page.lay_out();
        let painted = page.paint();
        let x = painted.iter().find(|item| item.what == "X").unwrap();
        assert_eq!(rect(x.rect), "80,0 20x20", "{position}");
        assert_eq!(page.hit(85., 5.), "X", "{position}");
    }
}

fn sliced_gradient(
    container: &str,
    parent: &str,
    child: &str,
    content: &str,
) -> Vec<(Rect, Rect, [bool; 4])> {
    let css = format!("direction:{child};border-radius:3px;background-image:linear-gradient(red,blue);background-repeat:no-repeat");
    let inner = span("S", &css, text(content));
    let page = Page::laid_out(container, span("P", &format!("direction:{parent}"), inner));
    let list = build_display_list(&page.dom, &page.fonts);
    list.iter()
        .filter_map(|item| match item {
            DisplayItem::LinearGradient {
                painting_area,
                pattern,
                ..
            } => Some((*painting_area, pattern.tile, pattern.radii.map(|r| r > 0.))),
            _ => None,
        })
        .collect()
}

const LEFT_CORNERS: [bool; 4] = [true, false, false, true];
const RIGHT_CORNERS: [bool; 4] = [false, true, true, false];

/// CSS Break 3 §5.4 and §5.4.1 use different directions for cuts and joining.
#[test]
fn wrapped_inline_slice_uses_parent_edges_and_own_image_order() {
    // The block stays LTR even when the immediate inline parent is RTL.
    for (parent, child, first, last) in [
        ("ltr", "rtl", LEFT_CORNERS, RIGHT_CORNERS),
        ("rtl", "ltr", RIGHT_CORNERS, LEFT_CORNERS),
    ] {
        let parts = sliced_gradient("width:30px;white-space:normal", parent, child, "11 22");
        assert_eq!(parts.len(), 2, "{parts:?}");
        let [(a, tile_a, corners_a), (b, tile_b, corners_b)] = [parts[0], parts[1]];
        assert!(a.origin.y < b.origin.y);
        let width = a.size.width + b.size.width;
        let (dx, dy) = if child == "rtl" {
            (b.size.width, 0.)
        } else {
            (0., a.size.width)
        };
        for (clip, tile, offset) in [(a, tile_a, dx), (b, tile_b, dy)] {
            assert_eq!(
                tile,
                Rect::new(
                    clip.origin.x - offset,
                    clip.origin.y,
                    width,
                    clip.size.height
                )
            );
        }
        assert_eq!([corners_a, corners_b], [first, last], "parent {parent}");
    }
}

/// A column boundary also cuts the box. Keep the intended result separate
/// from the working case of joining lines within one column.
#[test]
#[ignore = "#11-inline-fragments-stop-at-first-column: slice restarts at each column"]
fn inline_slice_continues_across_columns() {
    let parts = sliced_gradient(
        &columns(2, "column-fill:auto;height:20px"),
        "ltr",
        "ltr",
        "11\n22",
    );
    assert_eq!(parts.len(), 2);
    assert_eq!([parts[0].2, parts[1].2], [LEFT_CORNERS, RIGHT_CORNERS]);
}

#[test]
fn a_link_sized_inline_uses_each_retained_column_and_skips_the_gap() {
    let columns = "columns:2;column-gap:20px;width:220px;height:20px;column-fill:auto";
    let page = Page::laid_out(
        columns,
        p("orphans:1;widows:1", span("S", "", text("1111\n111111"))),
    );
    let owner = page.named("S");
    let rects = page.dom.inline_rects(owner, None).unwrap();
    assert_eq!(
        rects,
        vec![Rect::new(0., 0., 40., 20.), Rect::new(120., 0., 60., 20.)]
    );
    assert_eq!(rects[0].union(&rects[1]), Rect::new(0., 0., 180., 20.));
    for x in [20., 150.] {
        assert_eq!(page.hit(x, 10.), "S");
    }
    for x in [80., 110.] {
        assert_ne!(page.hit(x, 10.), "S");
    }
    assert!(page.wrong_hits(&page.paint()).is_empty());
}

#[test]
fn a_discarded_leading_blank_column_has_no_persisted_piece_yet() {
    // C-3 restores main's leading zero-width getClientRects entry and
    // offsetLeft = 0. C-1 has only the second column's retained line.
    let page = Page::laid_out(
        "columns:2;column-gap:20px;width:220px;height:20px;column-fill:auto",
        p("orphans:1;widows:1", span("S", "", text("\n1"))),
    );
    let rects = page.dom.inline_rects(page.named("S"), None).unwrap();
    assert_eq!(rects, vec![Rect::new(120., 0., 10., 20.)]);
}

#[test]
fn rebalancing_and_reflow_replace_three_columns_without_a_stale_hit() {
    let mut page = Page::laid_out(
        "columns:3;column-gap:20px;width:340px;height:20px;column-fill:auto",
        p("orphans:1;widows:1", span("S", "", text("11\n111\n1111"))),
    );
    let owner = page.named("S");
    for fill in ["balance", "auto"] {
        page.restyle(
            "M",
            &format!("columns:3;column-gap:20px;width:340px;height:20px;column-fill:{fill}"),
        );
        page.lay_out();
        let rects = page.dom.inline_rects(owner, None).unwrap();
        assert_eq!(
            rects,
            vec![
                Rect::new(0., 0., 20., 20.),
                Rect::new(120., 0., 30., 20.),
                Rect::new(240., 0., 40., 20.)
            ]
        );
        for x in [5., 125., 245.] {
            assert_eq!(page.hit(x, 10.), "S");
        }
        for x in [110., 230.] {
            assert_ne!(page.hit(x, 10.), "S");
        }
        page.restyle("M", "width:340px");
        page.lay_out();
        assert_ne!(page.hit(245., 10.), "S");
        assert_eq!(page.hit(5., 50.), "S");
        assert_eq!(
            page.dom.inline_rects(owner, None).unwrap()[2],
            Rect::new(0., 40., 40., 20.)
        );
    }
}

/// Regression guards that also hold before the retained-piece reader.
#[test]
fn an_inline_collected_block_keeps_its_own_transform() {
    for css in ["width:400px", &filled(2)] {
        let moved = div(
            "D",
            "position:relative;transform:translateX(5px)",
            text("123"),
        );
        let content = [span("S", "", moved), text("\n"), lines(7)].concat();
        let page = Page::laid_out(css, p("overflow:hidden;opacity:0.5", content));
        assert_ne!(page.hit(2., 10.), "D");
        assert_eq!(page.hit(7., 10.), "D");
        assert_eq!(page.hit(32., 10.), "D");
        assert_ne!(page.hit(37., 10.), "D");
    }
}

#[test]
fn a_short_second_line_scales_about_the_full_box_center() {
    let child = div(
        "D",
        "position:relative;transform:scaleX(.5);transform-origin:50% 50%",
        text("1111\n11"),
    );
    let page = Page::laid_out("width:400px", p("", span("S", "", child)));
    // The two lines share a center at x=20. The shorter line spans
    // 10..20 after projection, whereas a per-line pivot would give 5..15.
    assert_ne!(page.hit(7., 30.), "D");
    assert_eq!(page.hit(18., 30.), "D");
    assert_ne!(page.hit(23., 30.), "D");
    assert_eq!(page.hit(23., 10.), "D");

    assert!(page.dom.inline_pieces(page.named("D")).is_none());
}

#[test]
fn a_distant_first_line_does_not_round_the_following_link_position() {
    let content = [text("1\n1"), node("a", "A", "", text("1"))].concat();
    let page = Page::laid_out("width:400px", p("text-indent:-134217728px", content));
    let a = page.named("A");
    let area = page
        .dom
        .screen_geometry()
        .unwrap()
        .union_border_boxes(a)
        .unwrap();
    assert_eq!(area, Rect::new(10., 20., 10., 20.));
    let painted = page.paint();
    let background = painted
        .iter()
        .find(|item| item.background == Some(a))
        .unwrap();
    assert_eq!(background.rect, area);
    assert_eq!(page.hit(12., 30.), "A");
    assert_ne!(page.hit(23., 30.), "A");
}

#[test]
fn a_direct_multicol_child_keeps_its_first_column_lines() {
    // #11-multicol-direct-inline-flow owns publication of later columns.
    let page = Page::laid_out(
        "columns:2;width:220px;height:40px;column-gap:20px;column-fill:auto;orphans:1;widows:1",
        node("a", "A", "", text("1111\n1\n1111\n1")),
    );
    let a = page.named("A");
    let legacy = page
        .dom
        .output::<elidex_plugin::InlineClientRects>(a)
        .unwrap();
    assert_eq!(
        legacy.0,
        [Rect::new(0., 0., 40., 20.), Rect::new(0., 20., 10., 20.)]
    );
    assert_eq!(page.hit(5., 30.), "A");
    assert_ne!(page.hit(30., 30.), "A");
}

#[test]
fn scrolled_hits_in_transformed_columns_use_the_outer_matrix_once() {
    use elidex_layout::{hit_test_with_scroll, HitTestQuery};
    let columns="columns:2;width:220px;height:20px;column-gap:20px;column-fill:auto;transform:translate(40px,30px)";
    for wrapper in [
        "float:left;width:220px",
        "position:absolute;left:0;top:0;width:220px",
    ] {
        let content = p("orphans:1;widows:1", span("S", "", text("11\n11")));
        let mut page = Page::new(&div("W", wrapper, div("M", columns, content)));
        page.lay_out();
        let hit = |x| {
            hit_test_with_scroll(
                &page.dom,
                &HitTestQuery {
                    point: Point::new(x, 30.),
                    scroll: elidex_plugin::Vector::new(10., 10.),
                },
            )
            .map(|hit| hit.target.entity())
        };
        assert_eq!(hit(35.), Some(page.named("S")), "{wrapper}");
        assert_eq!(hit(155.), Some(page.named("S")), "{wrapper}");
        assert_ne!(hit(195.), Some(page.named("S")), "{wrapper}");
    }
}

#[test]
fn relative_paragraph_moves_pending_lines_once() {
    let page = Page::laid_out(
        "columns:2;column-gap:20px;width:220px;height:20px;column-fill:auto",
        p(
            "margin:0;position:relative;left:10px;orphans:1;widows:1",
            span("S", "", text("1111\n111111")),
        ),
    );
    let owner = page.named("S");
    let expected = [Rect::new(10., 0., 40., 20.), Rect::new(130., 0., 60., 20.)];
    assert_eq!(page.dom.inline_rects(owner, None).unwrap(), expected);
    let painted = page.paint();
    assert_eq!(
        painted
            .iter()
            .filter(|p| p.background == Some(owner))
            .map(|p| p.rect)
            .collect::<Vec<_>>(),
        expected
    );
    for x in [10., 130.] {
        assert!(painted
            .iter()
            .any(|p| p.what == "t" && p.rect.origin.x == x));
    }
    for x in [45., 185.] {
        assert_eq!(page.hit(x, 10.), "S");
    }
    for x in [5., 125.] {
        assert_ne!(page.hit(x, 10.), "S");
    }
}

#[test]
fn relative_link_with_a_block_child_keeps_its_unkeyed_lines() {
    let content = [
        text("1111\n1\n"),
        span("B", "display:block", text("1111\n1")),
    ]
    .concat();
    let page = Page::laid_out(
        "columns:2;width:220px;height:40px;column-gap:20px;column-fill:auto",
        p(
            "orphans:1;widows:1",
            node("a", "A", "position:relative", content),
        ),
    );
    let link = page.named("A");
    assert!(page.dom.inline_pieces(link).is_none());
    assert_eq!(
        page.dom.inline_rects(link, None).unwrap(),
        [Rect::new(0., 0., 40., 20.), Rect::new(0., 20., 10., 20.)]
    );
    assert_eq!(page.hit(5., 30.), "A");
    assert_ne!(page.hit(30., 30.), "A");
}
