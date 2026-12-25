//! Boxes that hold blocks. Until the columns are laid out at their own place, such a box is
//! painted and hit as one, in its `LayoutBox`, and its blocks are beside the early columns.

use super::*;

const BLOCKS: &str = "b 200: 0 20 40 60 80 0 20 40 60 80;";

/// `C` with this content.
fn c(css: &str, content: Tree) -> Tree {
    div("C", css, content)
}

fn fixed() -> Tree {
    let css = "position:fixed;left:5px;top:5px;width:20px;height:20px";
    div("X", css, Tree::new())
}

#[test]
#[allow(clippy::too_many_lines)] // a flat table of pages
fn blocks_in_a_broken_block() {
    let mut pages = Differences::default();
    let content = c("padding-top:20px", blocks(9));
    let want = "no clip: C 200,0 200x120; b 200: 20 40 60 80 20 40 60 80 100;";
    pages.page("1", &filled(2), content, &[want]);
    let fifteen = "b 600: 0 20 40 60 80 0 20 40 60 80 0 20 40 60 80;";
    let want = format!("no clip: C 600,0 200x100; {fifteen}");
    pages.page("2", &filled(3), c("", blocks(15)), &[&want]);
    let balanced = columns(3, "column-fill:balance;height:auto");
    pages.page("2, balanced", &balanced, c("", blocks(15)), &[&want]);
    let content = [div("A", "height:40px", Tree::new()), c("", blocks(10))].concat();
    let want = "no clip: A 0,0 200x40; C 200,0 200x100; b 200: 40 60 80 100 120 0 20 40 60 80;";
    pages.page("3", &filled(2), content, &[want]);

    let float = div("F", "float:left;width:30px;height:20px", Tree::new());
    let content = [float, blocks(10)].concat();
    let float_first = format!("F 200,0 30x20; {BLOCKS}");
    let want = format!("no clip: C 200,0 200x100; {float_first}");
    pages.page("5", &filled(2), c("", content.clone()), &[&want]);
    let want = [
        "no clip: C 200,0 200x100;",
        // A box that clips is painted as a stacking context: blocks before floats (CSS 2 Appendix E).
        &format!("in 200,0 200x100: {BLOCKS} F 200,0 30x20;"),
    ];
    pages.page(
        "5, scroll",
        &filled(2),
        c("overflow:scroll", content.clone()),
        &want,
    );
    let want = format!("no clip: C 200,0 200x100; {BLOCKS} F 200,0 30x20;");
    for css in ["opacity:0.5", "position:relative;z-index:1"] {
        pages.page(
            "derived: 5, a stacking context",
            &filled(2),
            c(css, content.clone()),
            &[&want],
        );
    }

    let moved = |name| div(name, "height:20px;position:relative;left:7px", Tree::new());
    let content = [blocks(1), moved("A"), blocks(4), moved("B"), blocks(3)].concat();
    let want = "no clip: C 200,0 200x100; b 200: 0 40 60 80 0 40 60 80; A 207,20 200x20; \
                B 207,20 200x20;";
    pages.page("6", &filled(2), c("", content), &[want]);
    let paragraph = div("P", "", atomic("A", "", Tree::new()));
    let content = [repeated(1, "height:60px"), paragraph, blocks(6)].concat();
    let want = "no clip: C 200,0 200x100; b 200: 0; P 200,60 200x20; A 200,60 20x20; \
                b 200: 80 0 20 40 60 80;";
    pages.page("8", &filled(2), c("", content), &[want]);

    let vertical = "writing-mode:vertical-lr;columns:2;column-gap:0;column-fill:auto;width:100px;\
                    height:400px";
    let five = "0: 200 20: 200 40: 200 60: 200 80: 200";
    let want = format!("no clip: C 0,200 100x200; b {five} {five};");
    pages.page("10", vertical, c("", repeated(10, "width:20px")), &[&want]);
    let spanner = div("S", "column-span:all;height:20px", Tree::new());
    let content = [c("", blocks(10)), spanner, div("D", "", blocks(10))].concat();
    let want = format!(
        "no clip: C 200,0 200x100; {BLOCKS} S 0,100 400x20; D 200,120 200x100; \
         b 200: 120 140 160 180 200 120 140 160 180 200;"
    );
    pages.page("11", &filled(2), content, &[&want]);

    let whole = format!("no clip: C 200,0 200x100; {BLOCKS}");
    for css in ["", "opacity:0.5", "position:relative;z-index:1"] {
        pages.page("13", &filled(2), c(css, blocks(10)), &[&whole]);
    }
    let want = [
        "no clip: C 200,0 200x100;",
        &format!("in 200,0 200x100: {BLOCKS}"),
    ];
    for css in [CLIPS, "overflow:scroll"] {
        pages.page("13", &filled(2), c(css, blocks(10)), &want);
    }
    let want = "no clip: C 200,0 200x100; b 200: 80 60 40 20 0 80 60 40 20 0;";
    pages.page("15", &filled(2), c(TURNED, blocks(10)), &[want]);
    let want = format!("no clip: C 200,0 200x160; {BLOCKS}");
    pages.page("19", &filled(2), c("height:160px", blocks(10)), &[&want]);
    let wide = [div("B", "height:20px;width:250px", Tree::new()), blocks(9)].concat();
    let want = "no clip: C 200,10 200x100; B 200,10 250x20; b 200: 30 50 70 90 10 30 50 70 90;";
    pages.page(
        "25",
        &filled(2),
        c("transform:translateY(10px)", wide),
        &[want],
    );
    let want = format!("no clip: marker 185: 0; C 200,0 200x100; {BLOCKS}");
    pages.page(
        "46",
        &filled(2),
        c("display:list-item", blocks(10)),
        &[&want],
    );
    let css = "transform:rotateY(180deg);backface-visibility:hidden";
    pages.page("48", &filled(2), c(css, blocks(10)), &[]);

    let page = Page::laid_out(&filled(2), c("", repeated(10, "height:20px;width:50px")));
    assert_eq!(page.hit(100.0, 50.0), "-", "51");
    let page = Page::laid_out(&filled(3), c("", blocks(15)));
    assert_eq!(page.hit(100.0, 50.0), "-", "51, page 2");
    pages.done();
}

#[test]
fn boxes_that_break_in_each_other() {
    let mut pages = Differences::default();
    let nested =
        |[c, v, w]: [&str; 3], content: Tree| div("C", c, div("V", v, div("W", w, content)));
    let boxes = "V 600,0 200x100; W 600,0 200x100;";
    let upright = "b 600: 0 20 40 60 80 0 20 40 60 80 0 20 40 60 80;";
    let turned = "b 600: 80 60 40 20 0 80 60 40 20 0 80 60 40 20 0;";
    let c = "no clip: C 600,0 200x100;";
    let clip = "in 600,0 200x100:";
    let one = |blocks: &str| vec![format!("{c} {boxes} {blocks}")];
    let clipped = |blocks: &str| vec![c.into(), format!("{clip} {boxes} {blocks}")];
    for (page, css, want) in [
        ("4", ["", "", ""], one(upright)),
        ("14", [CLIPS, "", ""], clipped(upright)),
        ("14", ["overflow:scroll", "", ""], clipped(upright)),
        ("14", ["opacity:0.5", "", ""], one(upright)),
        ("18", [CLIPS, CLIPS, CLIPS], clipped(upright)),
        ("22", [TURNED, TURNED, TURNED], one(turned)),
        ("23", [TURNED, "", ""], one(turned)),
        ("23", ["", "", TURNED], one(turned)),
        ("24", [CLIPS, "", TURNED], clipped(turned)),
        (
            "24",
            [TURNED, "", CLIPS],
            vec![format!("{c} {boxes}"), format!("{clip} {turned}")],
        ),
    ] {
        let want: Vec<_> = want.iter().map(String::as_str).collect();
        let page = format!("{page} {css:?}");
        pages.page(&page, &filled(3), nested(css, blocks(15)), &want);
    }
    let columns = "columns:2;column-gap:0;column-fill:auto;height:40px";
    let inner = div("I", columns, div("J", TURNED, blocks(4)));
    let content = nested([TURNED; 3], [inner, blocks(13)].concat());
    let want = format!(
        "{c} {boxes} I 600,60 200x40; J 600,60 100x40; b 600: 60 80 60 80 \
         40 20 0 80 60 40 20 0 80 60 40 20 0;"
    );
    pages.page("27", &filled(3), content, &[&want]);
    let css = "position:absolute;top:0;left:0;width:20px;height:20px";
    let absolute = div("A", css, Tree::new());
    let content = nested([TURNED; 3], [absolute, blocks(15)].concat());
    let want = format!("{c} {boxes} {turned} A 780,80 20x20;");
    pages.page("29", &filled(3), content, &[&want]);
    let content = div("C", "", div("W", TURNED, blocks(8)));
    let want = "no clip: C 200,0 200x60; W 200,0 200x60; b 200: 40 20 0 -20 -40 40 20 0;";
    pages.page("45", &filled(2), content, &[want]);
    let bordered = "C 200,0 200x82; W 200,0 200x82; 4 borders; b 201: 1 21 41 61 1 21 41 61;";
    for value in ["clone", "slice"] {
        let css = format!("border:1px solid;box-decoration-break:{value}");
        let content = div("C", "", div("W", &css, blocks(8)));
        let want = format!("no clip: {bordered}");
        pages.page(&format!("49, {value}"), &filled(2), content, &[&want]);
    }
    let inner = div("W", "border:1px solid", blocks(8));
    let inner = div("E", "columns:2;writing-mode:vertical-lr", inner);
    let mut page = Page::laid_out(&filled(2), div("C", "", inner));
    page.restyle("E", "");
    page.lay_out();
    let want = format!("no clip: {}", bordered.replace('W', "E 200,0 200x82; W"));
    pages.laid_out("31", &page, &[&want]);
    pages.done();
}

/// Boxes that are placed by another box than `C`, and what an inner formatter lays out.
#[test]
fn other_boxes_in_a_broken_block() {
    let mut pages = Differences::default();
    let seventh = |css: &str| {
        let seventh = div("B", &format!("height:20px;{css}"), fixed());
        [blocks(6), seventh, blocks(3)].concat()
    };
    let after = "b 200: 0 20 40 60 80 0 40 60 80; B 200,20 200x20; X 205,5 20x20;";
    let content = c("", seventh("position:relative"));
    let want = format!("no clip: C 200,0 200x100; {after}");
    pages.page("7", &filled(2), content, &[&want]);
    let content = c(IN_FRONT, seventh("position:relative"));
    // No clip of `C` cuts `X`, here and in the page after it, and in the last page not that of `M`.
    let want = [
        "no clip: C 200,0 200x100;",
        "in 200,0 200x100: b 200: 0 20 40 60 80 0 40 60 80; B 200,20 200x20;",
        "no clip: X 205,5 20x20;",
    ];
    pages.page("30", &filled(2), content, &want);
    let want = [
        "no clip: C 200,0 200x100;",
        "in 200,0 200x100: b 200: 0 20 40 60 80 0; B 200,20 200x20;",
        "no clip: X 5,5 20x20;",
        "in 200,0 200x100: b 200: 40 60 80;",
    ];
    pages.page("56", &filled(2), c(CLIPS, seventh("opacity:0.5")), &want);
    let css = "position:fixed;left:200px;top:5px;width:20px;height:20px";
    let content = div("X", css, Tree::new());
    let css = "width:100px;height:100px;overflow:hidden;opacity:0.5";
    pages.page("55", css, content, &["no clip: X 200,5 20x20;"]);

    let inner = |content| {
        let css = "columns:2;column-gap:0;column-fill:auto;height:40px";
        div("I", css, content)
    };
    let content = [inner(div("J", "", blocks(4))), blocks(8)].concat();
    let rest = "b 200: 40 60 80 0 20 40 60 80;";
    let want = "no clip: C 200,0 200x100; I 200,0 200x40; J 300,0 100x40; \
                b 300: 0 20 0 20 200: 40 60 80 0 20 40 60 80;";
    pages.page("9", &filled(2), c("", content), &[want]);
    let relative = atomic("A", "position:relative", Tree::new());
    let paragraph = [text("1\n1\n"), relative, text("\n1")].concat();
    let content = [inner(div("P", "", paragraph)), blocks(8)].concat();
    let want = [
        "no clip: C 200,0 200x100;",
        &format!(
            "in 200,0 200x100: I 200,0 200x40; P 200,0 100x40; P 300,0 100x40; \
             t 200: 0 20 300: 20; {rest} A 300,0 20x20;"
        ),
    ];
    pages.page("34", &filled(2), c(CLIPS, content), &want);

    let flex = "display:flex;flex-direction:column";
    let items = "b 3000: 0 20 40 60 80 100 120 140 160 180;";
    let turned = "b 3000: 180 160 140 120 100 80 60 40 20 0;";
    let want = [
        "no clip: C 3000,0 200x200;",
        &format!("in 3000,0 200x200: F 3000,0 200x200; {items}"),
    ];
    let content = c(CLIPS, div("F", flex, blocks(10)));
    pages.page("50", &filled(2), content, &want);
    let want = format!("no clip: C 3000,0 200x200; F 3000,0 200x200; {turned}");
    let content = c("", div("F", &format!("{flex};{TURNED}"), blocks(10)));
    pages.page("54", &filled(2), content, &[&want]);
    let mut page = Page::laid_out(&filled(2), c(TURNED, div("F", "", blocks(10))));
    page.restyle("F", flex);
    page.lay_out();
    pages.laid_out("36", &page, &[&want]);

    let slotted = || div("A", "position:relative;height:20px", Tree::new());
    let slot = |css, content| node("slot", "S", css, content);
    let inner = div("W", "opacity:0.5", slot("", Tree::new()));
    let content = [node("#shadow", "", "", inner), slotted(), blocks(9)].concat();
    let nine = "b 200: 60 40 20 0 80 60 40 20 0;";
    let want = format!("no clip: C 200,0 200x100; W 200,0 200x100; {nine} A 200,80 200x20;");
    pages.page("33", &filled(2), c(TURNED, content), &[&want]);
    let inner = slot("display:block", [slotted(), blocks(9)].concat());
    let want = want.replace('W', "S");
    let content = c(TURNED, node("#shadow", "", "", inner));
    pages.page("43", &filled(2), content, &[&want]);

    let relative = atomic("A", "position:relative", Tree::new());
    let content = [span("S", "", relative), blocks(9)].concat();
    let want = [
        "no clip: C 200,0 200x100;",
        "in 200,0 200x100: b 200: 20 40 60 80 0 20 40 60 80; A 200,0 20x20;",
    ];
    pages.page("41", &filled(2), c(IN_FRONT, content), &want);
    let image = node("img", "I", "", Tree::new());
    let content = [node("a", "L", "", image), blocks(9)].concat();
    let want = format!("no clip: C 200,0 200x100; {nine} I 380,80 20x20; image 380,80 20x20;");
    pages.page("42", &filled(2), c(TURNED, content), &[&want]);
    pages.done();
}

/// Page 47. Both blocks are seen from the centre of the last part, the place where both are.
#[test]
fn perspective_of_a_block_with_blocks() {
    let leaning = |name| div(name, "height:20px;transform:rotateX(45deg)", Tree::new());
    let content = [leaning("A"), blocks(4), leaning("B"), blocks(4)].concat();
    let painted = Page::laid_out(&filled(2), c("perspective:200px", content)).paint();
    let at = |name: &str| {
        let items: Vec<_> = painted.iter().filter(|item| item.what == name).collect();
        assert_eq!(items.len(), 1);
        rect(items[0].rect)
    };
    assert_eq!(at("A"), at("B"));
    assert_ne!(at("A"), "200,0 200x20");
}
