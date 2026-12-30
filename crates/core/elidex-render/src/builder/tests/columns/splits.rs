//! Where a run of inline content ends, for layout and for the painter: every run that layout
//! has laid out is painted at its lines, and once. The values are worked out from the rules of
//! layout: a digit is 10px wide, a line and the block `X` are 20px high.

use super::*;
use crate::builder::inline::LEGACY_CALLS;

const BLOCK: &str = "width:200px";
/// The white space of the harness is `pre`, where a space alone makes a line.
const NORMAL: &str = "width:200px;white-space:normal";
/// Two lines in 200px: the second word alone is 110px wide.
const LONG: &str = "\n 1111111111 22222222222";

fn x(css: &str) -> Tree {
    div("X", &format!("height:20px;{css}"), Tree::new())
}

/// `X`, in the flow but painted in its own layer.
fn relative() -> Tree {
    x("position:relative")
}

fn hidden() -> Tree {
    span("H", "display:none", text("9"))
}

/// The display list, and how many times a run was painted without a flow.
fn painted(page: &Page) -> (DisplayList, usize) {
    LEGACY_CALLS.set(0);
    let list = build_display_list(&page.dom, &page.fonts);
    (list, LEGACY_CALLS.get())
}

/// Of each text item, the number of digits, and the x and the top of the first of them.
fn digits(page: &Page, list: &DisplayList) -> Vec<(usize, f64, f64)> {
    let items = list.iter().filter_map(|item| {
        let DisplayItem::Text { glyphs, .. } = item else {
            return None;
        };
        let mut digits = glyphs.iter().filter(|glyph| glyph.glyph_id != 0);
        let first = digits.next()?.position;
        let top = number(first.y - page.ascent());
        Some((1 + digits.count(), number(first.x), top))
    });
    items.collect()
}

type Shape = (&'static str, Tree, &'static str);

fn beside(block: Tree) -> Tree {
    [text("1"), block, text("22")].concat()
}

/// The three boxes in another box, or the block in another one.
fn nested_shapes() -> Vec<Shape> {
    let slot = node("slot", "S", "", Tree::new());
    let shadow = node("#shadow", "", "", beside(slot));
    let cell = "display:table-cell;width:200px";
    let in_z = "no clip: Z 0,0 200x60; t 0: 0 40 (20 wide); X 0,20 200x20;";
    let z = |css: &str| div("Z", css, beside(relative()));
    vec![
        (
            "display: contents around the block",
            beside(span("C", "display:contents", relative())),
            "no clip: t 0: 0 40 (20 wide); X 0,20 200x20;",
        ),
        ("a slot", div("Z", "", [shadow, relative()].concat()), in_z),
        (
            "a list item",
            z("display:list-item"),
            "no clip: marker -15: 0; Z 0,0 200x60; t 0: 0 40 (20 wide); X 0,20 200x20;",
        ),
        (
            "a table cell",
            div("Z", "display:table", div("K", cell, beside(relative()))),
            "no clip: Z 0,0 200x60; K 0,0 200x60; t 0: 0 40 (20 wide); X 0,20 200x20;",
        ),
        ("a stacking context", z("position:relative;z-index:0"), in_z),
        ("a group", z("opacity:.5"), in_z),
    ]
}

/// Hit testing after the block is part of `laid_out`.
#[test]
fn text_beside_a_block_is_on_its_lines() {
    let mut pages = Differences::default();
    let one = "no clip: t 0: 0 40 (20 wide); X 0,20 200x20;";
    let mut shapes: Vec<Shape> = vec![
        (
            "static",
            beside(x("")),
            "no clip: t 0: 0; X 0,20 200x20; t 0: 40 (20 wide);",
        ),
        ("relative", beside(relative()), one),
        ("sticky", beside(x("position:sticky;top:0")), one),
        ("z-index: 1", beside(x("position:relative;z-index:1")), one),
        (
            "relative float",
            beside(x("position:relative;float:left;width:20px")),
            "no clip: t 0: 0 20: 20 (20 wide); X 0,20 20x20;",
        ),
        (
            "relative first",
            [relative(), text("22")].concat(),
            "no clip: t 0: 20 (20 wide); X 0,0 200x20;",
        ),
        (
            "a run between two blocks",
            [beside(relative()), relative(), text("333")].concat(),
            "no clip: t 0: 0 40 (20 wide) 80 (30 wide); X 0,20 200x20; X 0,60 200x20;",
        ),
        (
            "hidden first",
            [hidden(), text("1\n22")].concat(),
            "no clip: t 0: 0 20 (20 wide);",
        ),
        (
            "hidden first, relative",
            [hidden(), beside(relative())].concat(),
            one,
        ),
        // The run goes on after it. It is where the run begins.
        (
            "absolute",
            beside(x("position:absolute;width:20px")),
            "no clip: t 0: 0 10: 0 (20 wide); X 0,0 20x20;",
        ),
    ];
    shapes.extend(nested_shapes());
    for (name, content, want) in shapes {
        let page = Page::laid_out(BLOCK, content);
        pages.laid_out(name, &page, &[want]);
        let calls = painted(&page).1.to_string();
        pages.check(&format!("{name}, legacy"), &[calls], &["0"]);
    }
    let page = Page::laid_out(NORMAL, [text(" "), relative(), text("22")].concat());
    let want = "no clip: t 0: 20 (20 wide); X 0,0 200x20;";
    pages.laid_out("white space, relative", &page, &[want]);
    // Under the canvas, so not hit.
    let page = Page::laid_out(BLOCK, beside(x("position:relative;z-index:-1")));
    let want = "no clip: X 0,20 200x20; t 0: 0 40 (20 wide);";
    pages.check("z-index: -1", &report(&page.paint()), &[want]);
    pages.done();
}

/// What is before the run has no line. The run is on the lines that layout made.
#[test]
fn a_long_run_after_nothing_wraps() {
    let space = || text("\n ");
    for (name, before, top) in [
        ("white space, block", [space(), relative()].concat(), 20.),
        (
            "hidden, white space, block",
            [hidden(), space(), relative()].concat(),
            20.,
        ),
        ("hidden", hidden(), 0.),
        ("static block, hidden", [x(""), hidden()].concat(), 20.),
    ] {
        let page = Page::laid_out(NORMAL, [before, text(LONG)].concat());
        let (list, calls) = painted(&page);
        let want = [(10, 0., top), (11, 0., top + 20.)];
        assert_eq!(digits(&page, &list), want, "{name}");
        assert_eq!(calls, 0, "{name}");
    }
}

fn inline(content: Tree) -> Tree {
    span("S", "position:relative", content)
}

/// A name, a page, the number of runs painted without a flow, and of each text item the number of
/// digits and the top.
type Calls<'a> = (&'a str, &'a str, Tree, usize, &'a [(usize, f64)]);

#[track_caller]
fn check_calls(shapes: Vec<Calls>) {
    let mut wrong = String::new();
    for (name, css, content, want_calls, want) in shapes {
        let page = Page::laid_out(css, content);
        let (list, calls) = painted(&page);
        let got = digits(&page, &list).into_iter();
        let got: Vec<_> = got.map(|(count, _, top)| (count, top)).collect();
        if calls != want_calls || got != want {
            let _ = writeln!(wrong, "{name}: {calls} {got:?}, want {want_calls} {want:?}");
        }
    }
    assert!(wrong.is_empty(), "{wrong}");
}

/// Every way to a run with text and without a flow.
#[test]
fn runs_without_a_flow() {
    let small = x("position:absolute;width:20px");
    // The flow of "22" is in the inner span, which its own layer paints.
    let outer = |css: &str| span("O", css, inline(text("22")));
    let columns = filled(2);
    check_calls(vec![
        // A block-level child of a positioned inline.
        (
            "absolute in a relative inline",
            BLOCK,
            inline([text("1"), small].concat()),
            1,
            &[(1, 0.)],
        ),
        (
            "block in a relative inline",
            BLOCK,
            inline([text("1"), div("Q", "", text("22"))].concat()),
            2,
            &[(1, 0.), (2, 0.)],
        ),
        // A run directly in a multicol container that breaks between its columns. "22" is
        // whole in a column and has a flow, but goes with the run that has none.
        ("broken run", &columns, lines(8), 1, &[(8, 0.)]),
        (
            "broken run, block, whole run",
            &columns,
            [lines(8), relative(), text("22")].concat(),
            1,
            &[(8, 0.), (2, 0.)],
        ),
        // One call for "1" and the outer span, then the layer of the inner one.
        (
            "hidden, text, block, span around a layer",
            BLOCK,
            [hidden(), text("1"), relative(), outer("")].concat(),
            1,
            &[(1, 0.), (2, 0.), (2, 40.)],
        ),
    ]);
    // Vertical text has its own places.
    let css = "position:relative;writing-mode:vertical-rl";
    let page = Page::laid_out(BLOCK, span("S", css, text("1")));
    assert_eq!(painted(&page).1, 1, "another writing mode");
}

/// Shapes near those of `runs_without_a_flow`.
#[test]
fn runs_with_a_flow() {
    let outer = |css: &str| span("O", css, inline(text("22")));
    let columns = filled(2);
    check_calls(vec![
        ("a paragraph", BLOCK, text("1"), 0, &[(1, 0.)]),
        ("a relative inline", BLOCK, inline(text("1")), 0, &[(1, 0.)]),
        (
            "hidden first in a relative inline",
            BLOCK,
            inline([hidden(), text("1")].concat()),
            0,
            &[(1, 0.)],
        ),
        (
            "only positioned members, block",
            BLOCK,
            [inline(text("1")), relative()].concat(),
            0,
            &[(1, 0.)],
        ),
        ("whole run in a column", &columns, lines(1), 0, &[(1, 0.)]),
        ("a flex item", "display:flex", text("1"), 0, &[(1, 0.)]),
        (
            "display: contents first",
            BLOCK,
            [span("C", "display:contents", text("1")), x("")].concat(),
            0,
            &[(1, 0.)],
        ),
        // Once, in the layer of the inner span.
        (
            "text, block, span around a layer",
            BLOCK,
            [text("1"), relative(), outer("")].concat(),
            0,
            &[(1, 0.), (2, 40.)],
        ),
        // Wrong: "22" has no layer, and a run without a flow is not painted after one that has
        // a flow (#11-block-in-inline-anonymous-block-split).
        (
            "text, block, group around a relative inline",
            BLOCK,
            [text("1"), relative(), outer("opacity:.5")].concat(),
            0,
            &[(1, 0.)],
        ),
    ]);
}

/// The runs on both sides of a block with its own layer go to one call: two would draw "22"
/// over "1".
#[test]
fn runs_without_a_flow_follow_each_other() {
    let page = Page::laid_out(
        BLOCK,
        inline(beside(span(
            "X",
            "display:block;position:relative",
            Tree::new(),
        ))),
    );
    let (list, calls) = painted(&page);
    assert_eq!(digits(&page, &list), [(1, 0., 0.), (2, 10., 0.)]);
    assert_eq!(calls, 1);
}

/// The one line is on the first page. The block goes on to the second.
#[test]
fn a_run_of_another_page_is_not_painted() {
    let content = [text("1"), repeated(4, "height:40px")].concat();
    let mut page = Page::new(&div("M", "", content));
    LEGACY_CALLS.set(0);
    let printed = page.printed(100.0);
    let calls = LEGACY_CALLS.get();
    let second = printed.iter().position(|line| line == "page 2").unwrap();
    let has_text = |lines: &[String]| lines.iter().any(|line| line.contains(" t "));
    assert!(has_text(&printed[..second]), "{printed:#?}");
    assert!(!has_text(&printed[second..]), "{printed:#?}");
    assert_eq!(calls, 0);
}

/// A box `Z` whose `::after` has this style and the text "1", with `content` before it.
fn with_after(css: &str, after: &str, content: Tree) -> Tree {
    let rule = text(&format!("section::after{{content:'1';{after}}}"));
    let sheet = node("style", "", "display:none", rule);
    let shadow = [sheet, node("section", "Z", css, content)].concat();
    div("G", "", node("#shadow", "", "", shadow))
}

/// Generated text is in the flow of the run that it is in, positioned or not.
#[test]
fn positioned_generated_text_is_painted_once() {
    let columns = filled(2);
    for position in ["static", "relative", "sticky"] {
        let after = &format!("position:{position}");
        let one: &[(usize, f64)] = &[(1, 0.)];
        let page = |css, content| with_after(css, after, content);
        check_calls(vec![
            ("alone", BLOCK, page("", Tree::new()), 0, one),
            (
                "in an atomic box",
                BLOCK,
                page("display:inline-block", Tree::new()),
                0,
                one,
            ),
            ("after a hidden child", BLOCK, page("", hidden()), 0, one),
            (
                "in a relative box",
                BLOCK,
                page("position:relative", Tree::new()),
                0,
                one,
            ),
            (
                "in a stacking context",
                BLOCK,
                page("opacity:.5", Tree::new()),
                0,
                one,
            ),
            ("in a column", &columns, page("", Tree::new()), 0, one),
            (
                "after text",
                BLOCK,
                page("", text("22\n")),
                0,
                &[(2, 0.), (1, 20.)],
            ),
            (
                "after a block",
                BLOCK,
                page("", [text("22"), relative()].concat()),
                0,
                &[(2, 0.), (1, 40.)],
            ),
        ]);
    }
    // A run that breaks between the columns has no flow.
    let broken = with_after(&columns, "position:relative", lines(8));
    let mut page = Page::new(&div(
        "M",
        "",
        with_after("", "position:relative", Tree::new()),
    ));
    let printed = page.printed(100.0);
    let want = "no clip: G 0,0 400x20; Z 0,0 400x20; t 0: 0;";
    assert_eq!(printed, ["page 1", want]);
    check_calls(vec![(
        "a broken run",
        BLOCK,
        broken,
        1,
        &[(8, 0.), (1, 0.)],
    )]);
}

/// Wrong: layout gives the text of a generated box no size, and it is not painted
/// (`#11-generated-content-text-missing-in-own-box`).
#[test]
fn the_text_of_a_generated_box_is_lost() {
    for after in [
        "display:block",
        "display:inline-block",
        "display:inline-block;position:relative",
        "float:left",
        "position:absolute",
        "position:fixed",
    ] {
        let page = with_after("", after, Tree::new());
        check_calls(vec![(after, BLOCK, page, 0, &[])]);
    }
}

/// Wrong: "22" is in the flow of the inner span, and no layer goes into the outer one to paint it
/// (`#11-static-stacking-context-paint-level`).
#[test]
fn a_relative_inline_in_a_group_is_lost_beside_text() {
    let group = || span("O", "opacity:.5", inline(text("22")));
    let after_block = [text(" "), relative(), text("1"), group()].concat();
    check_calls(vec![
        (
            "beside text",
            NORMAL,
            [text("1"), group()].concat(),
            0,
            &[(1, 0.)],
        ),
        ("after a block", NORMAL, after_block, 0, &[(1, 20.)]),
    ]);
}

/// Wrong: the first member of the runs is the generated text, which has a flow, so the lines that
/// break between the columns are not painted (`#11-generated-content-text-missing-in-own-box`).
#[test]
fn a_broken_run_after_positioned_generated_text_is_lost() {
    let rule = "section::before{content:'2';position:relative}";
    let sheet = node("style", "", "display:none", text(rule));
    let content = [relative(), lines(8)].concat();
    let shadow = [sheet, node("section", "Z", &filled(2), content)].concat();
    let page = div("G", "", node("#shadow", "", "", shadow));
    check_calls(vec![("two columns", BLOCK, page, 0, &[(1, 0.)])]);
}
