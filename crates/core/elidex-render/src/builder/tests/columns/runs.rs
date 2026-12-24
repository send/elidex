//! Boxes with inline content that breaks. Each line, atomic box and inline box is painted once,
//! under the transform and the clip of the part of the box in its own column.

use super::*;
use elidex_ecs::FragmentContent;
use elidex_plugin::BoxModel;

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
    // Below the first level it is not painted in parts, and has no lines: PR B.
    let want = "no clip: C 200,0 200x100; P 200,0 200x100; joined 200: 0;";
    pages.page("12", &filled(2), below(""), &[want]);
    let want = "no clip: C 207,0 200x100; P 207,0 200x100; joined 207: 0;";
    pages.page(
        "17",
        &filled(2),
        below("position:relative;left:7px"),
        &[want],
    );
    let content = div("W", "margin-top:5px", p("margin-top:10px", lines(8)));
    let want = "no clip: C 200,0 200x75; W 200,5 200x70; P 200,15 200x60; joined 200: 15;";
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
    let want = format!("{parts} t 180: 80 (20 wide) 190: 60 40 20 0 390: 80 60 40 20 0;");
    let page = Page::laid_out(&filled(2), p(TURNED, content));
    pages.laid_out("32, inline", &page, &[&want]);
    // An inline box has no recorded column until PR B.
    assert_eq!(page.hit(390.0, 90.0), "A");

    // `Q` goes with `A`, not with the `span`, which has content in both columns.
    let inner = || div("Q", "position:relative;height:20px", Tree::new());
    let content = [
        lines(6),
        text("\n"),
        atomic("A", "", inner()),
        text("\n1\n1\n1"),
    ]
    .concat();
    let want =
        format!("{parts} t 190: 80 60 40 20 0 390: 80 40 20 0; A 380,60 20x20; Q 380,60 20x20;");
    pages.page(
        "35",
        &filled(2),
        p(TURNED, span("S", "", content)),
        &[&want],
    );
    let content = [text("1\n"), atomic("A", "", inner()), text("\n"), lines(8)].concat();
    let want =
        format!("{parts} t 190: 80 40 20 0 390: 80 60 40 20 0; A 180,60 20x20; Q 180,60 20x20;");
    pages.page(
        "derived: 35, in line 2",
        &filled(2),
        p(TURNED, span("S", "", content)),
        &[&want],
    );

    // The box of `S` has no recorded column until PR B, but its text has one.
    let content = [
        span("S", "position:relative", text("1")),
        text("\n"),
        lines(9),
    ]
    .concat();
    let want = [
        parts,
        &format!("{FIRST} t 0: 20 40 60 80;"),
        &format!("{SECOND} t 200: 0 20 40 60 80; S 200,0 10x20;"),
        &format!("{FIRST} t 0: 0;"),
    ];
    pages.page("38", &filled(2), p(CLIPS, content), &want);

    let parts = "no clip: P 0,0 200x100; P 200,0 200x60;";
    let css = "overflow:hidden;opacity:0.5";
    let word = |css: &str| div("D", &format!("position:relative;{css}"), text("123"));
    let first = format!("{FIRST} t 0: 20 40 60 80;");
    let short = "in 200,0 200x60:";
    for (page, moved, d, t) in [
        ("52", "", "200,0", "0"),
        // The transform of a box in a line is that of its text too, wherever the box is.
        (
            "derived: 52, moved",
            "transform:translateX(5px)",
            "205,0",
            "5",
        ),
    ] {
        let content = [span("S", "", word(moved)), text("\n"), lines(7)].concat();
        let want = [
            parts,
            &first,
            &format!("{short} t 200: 0 20 40; D {d} 30x20;"),
            &format!("{FIRST} t {t}: 0 (30 wide);"),
        ];
        pages.page(page, &filled(2), p(css, content), &want);
    }
    let content = [lines(6), text("\n"), word(""), text("\n1")].concat();
    let want = [
        parts,
        &format!("{FIRST} t 0: 0 20 40 60 80;"),
        &format!("{short} t 200: 0 40; D 200,20 30x20; t 200: 20 (30 wide);"),
    ];
    let page = Page::laid_out(&filled(2), p(css, span("S", "", content)));
    let painted = page.paint();
    pages.check("53", &report(&painted), &want);
    // `S` has no recorded column until PR B, so it is hit in its one `LayoutBox`, which goes
    // on below the last part of `P`.
    let below = [(206.7, 66.7), (206.7, 86.7)];
    let [whole, broken] = ["S", "P"].map(|name| page.named(name));
    let whole = page.dom.world().get::<&LayoutBox>(whole).unwrap();
    let whole = whole.border_box();
    let parts: Vec<_> = page.dom.fragment_tree().fragments_for(broken).collect();
    let parts = parts.into_iter().map(|part| {
        let FragmentContent::Box(part) = &part.content;
        part.border_box()
    });
    let parts: Vec<_> = parts.collect();
    for (x, y) in below {
        let point = Point::new(x, y);
        let in_parts = parts.iter().any(|part| part.contains(point));
        assert!(
            whole.contains(point) && !in_parts,
            "{x},{y}: S {whole:?}, P {parts:?}"
        );
    }
    let wrong = below.map(|(x, y)| format!("at {x},{y}: hit P, painted -"));
    let wrong = wrong.each_ref().map(String::as_str);
    pages.check("53, hits", &page.wrong_hits(&painted), &wrong);
    pages.done();
}

/// Blocks beside a run that breaks: they have no recorded column until PR B, and stay where
/// they were.
#[test]
fn lines_and_blocks_in_a_broken_block() {
    let mut pages = Differences::default();
    let c = |css: &str, content: Tree| div("C", css, content);
    let parts = "no clip: C 0,0 200x100; C 200,0 200x100;";
    let head = || div("B", "height:40px", Tree::new());
    let want = [
        parts,
        &format!("{SECOND} B 200,0 200x40;"),
        &format!("{FIRST} t 0: 40 60 80;"),
        &format!("{SECOND} t 200: 0 20 40 60 80;"),
    ];
    let page = Page::laid_out(&filled(2), c(CLIPS, [head(), lines(8)].concat()));
    pages.laid_out("37", &page, &want);
    assert_eq!(page.hit(100.0, 10.0), "C");
    // `B` is beside the three columns, and turned with the box that is there.
    let want = "no clip: C 0,0 200x100; C 200,0 200x100; C 400,0 200x100; B 600,60 200x40; \
                t 190: 40 20 0 390: 80 60 40 20 0 590: 80 60 40 20 0;";
    let content = c(TURNED, [head(), lines(13)].concat());
    pages.page("40", &filled(3), content, &[want]);
    let content = [a("position:relative"), blocks(1), lines(8)].concat();
    let want = [
        parts,
        &format!("{SECOND} b 200: 20;"),
        &format!("{FIRST} t 0: 40 60 80;"),
        &format!("{SECOND} t 200: 0 20 40 60 80; A 200,0 20x20;"),
    ];
    pages.page("44", &filled(2), c(IN_FRONT, content), &want);
    pages.done();
}

#[test]
fn absolute_and_fixed_boxes_in_a_broken_paragraph() {
    let mut pages = Differences::default();
    let small = |css: &str| div("X", &format!("width:20px;height:20px;{css}"), Tree::new());
    let content = |css: &str, count| [lines(count), small(css)].concat();
    // An absolute box is where the last layout of `P` put it.
    let want = "no clip: P 0,0 200x100; P 200,0 200x100; P 400,0 200x100; \
                t 190: 80 60 40 20 0 390: 80 60 40 20 0 590: 80 60 40 20 0; X 780,80 20x20;";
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
        "no clip: X 205,5 20x20;",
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
    pages.check("57, hit", &[page.hit(210.0, 10.0).into()], &["-"]);
    let page = laid_out("transform:translateX(10px)");
    let want = "no clip: C 10,0 200x100; C 210,0 200x100; t 10: 40 60 80 210: 0 20 40 60 80; \
                B 210,0 200x40; X 215,5 20x20;";
    pages.check("58", &report(&page.paint()), &[want]);
    // The second point is in `X`, but not in `X` without the translation.
    let hits = [212.0, 230.0].map(|x| page.hit(x, 10.0).to_owned());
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
/// §2), so they scroll with it, also if the matrix changes nothing.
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
        hit_test_with_scroll(&page.dom, &HitTestQuery { point, scroll }).map(|hit| hit.entity)
    };
    let [x, p] = ["X", "P"].map(|name| page.named(name));
    assert_eq!([3.0, 21.0, 23.0].map(hit), [Some(x), Some(x), Some(p)]);
    // A box that is whole paints it as if the viewport contained it.
    let want = "no clip: P 0,-3 200x60; t 0: -3 17 37; X 5,5 20x20;";
    assert_eq!(painted(&laid_out(3)), [want]);
}
