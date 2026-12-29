//! Boxes that hold blocks. Each has its background, its clip and its transform once for each
//! column, and each block is painted once, under those of its column.

use super::*;

/// The two parts of `C`, and its blocks.
const PARTS: &str = "no clip: C 0,0 200x100; C 200,0 200x100;";
const BLOCKS: &str = "b 0: 0 20 40 60 80 200: 0 20 40 60 80;";
const FIRST: &str = "in 0,0 200x100:";
const SECOND: &str = "in 200,0 200x100:";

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
    let want = "no clip: C 0,0 200x100; C 200,0 200x120; b 0: 20 40 60 80 200: 20 40 60 80 100;";
    pages.page("1", &filled(2), content, &[want]);
    let fifteen = "b 0: 0 20 40 60 80 200: 0 20 40 60 80 400: 0 20 40 60 80;";
    let three = "C 0,0 200x100; C 200,0 200x100; C 400,0 200x100;";
    let want = format!("no clip: {three} {fifteen}");
    pages.page("2", &filled(3), c("", blocks(15)), &[&want]);
    let balanced = columns(3, "column-fill:balance;height:auto");
    pages.page("2, balanced", &balanced, c("", blocks(15)), &[&want]);
    let content = [div("A", "height:40px", Tree::new()), c("", blocks(10))].concat();
    let want = "no clip: A 0,0 200x40; C 0,40 200x100; C 200,0 200x100; \
                b 0: 40 60 80 100 120 200: 0 20 40 60 80;";
    pages.page("3", &filled(2), content, &[want]);

    let float = div("F", "float:left;width:30px;height:20px", Tree::new());
    let content = [float, blocks(10)].concat();
    let float_first = format!("F 0,0 30x20; {BLOCKS}");
    let want = format!("{PARTS} {float_first}");
    pages.page("5", &filled(2), c("", content.clone()), &[&want]);
    let clipped = [
        PARTS.to_owned(),
        format!("{FIRST} b 0: 0 20 40 60 80;"),
        format!("{SECOND} b 200: 0 20 40 60 80;"),
    ];
    // A box that clips is painted as a stacking context: blocks before floats (CSS 2 Appendix E).
    let float_last = format!("{FIRST} F 0,0 30x20;");
    let want = [&clipped[0], &clipped[1], &clipped[2], &float_last].map(String::as_str);
    pages.page(
        "5, scroll",
        &filled(2),
        c("overflow:scroll", content.clone()),
        &want,
    );
    let want = format!("{PARTS} {BLOCKS} F 0,0 30x20;");
    pages.page(
        "derived: 5, a stacking context",
        &filled(2),
        c("position:relative;z-index:1", content.clone()),
        &[&want],
    );
    // CSS Break 3 §5.5: composite the float with the rest of the
    // first fragment before the background of the second.
    let first_group = "no clip: C 0,0 200x100; b 0: 0 20 40 60 80;";
    let second_group = "C 200,0 200x100; b 200: 0 20 40 60 80;";
    let want = format!("{first_group} F 0,0 30x20; {second_group}");
    pages.page(
        "derived: 5, opacity",
        &filled(2),
        c("opacity:0.5", content.clone()),
        &[&want],
    );

    let moved = |name| div(name, "height:20px;position:relative;left:7px", Tree::new());
    let content = [blocks(1), moved("A"), blocks(4), moved("B"), blocks(3)].concat();
    let want = format!("{PARTS} b 0: 0 40 60 80 200: 0 40 60 80; A 7,20 200x20; B 207,20 200x20;");
    pages.page("6", &filled(2), c("", content), &[&want]);
    let paragraph = div("P", "", atomic("A", "", Tree::new()));
    let content = [repeated(1, "height:60px"), paragraph, blocks(6)].concat();
    let want = format!("{PARTS} b 0: 0; P 0,60 200x20; A 0,60 20x20; b 0: 80 200: 0 20 40 60 80;");
    pages.page("8", &filled(2), c("", content), &[&want]);

    let vertical = "writing-mode:vertical-lr;columns:2;column-gap:0;column-fill:auto;width:100px;\
                    height:400px";
    let five = |y: u8| format!("0: {y} 20: {y} 40: {y} 60: {y} 80: {y}");
    let want = format!(
        "no clip: C 0,0 100x200; C 0,200 100x200; b {} {};",
        five(0),
        five(200)
    );
    pages.page("10", vertical, c("", repeated(10, "width:20px")), &[&want]);
    let spanner = div("S", "column-span:all;height:20px", Tree::new());
    let content = [c("", blocks(10)), spanner, div("D", "", blocks(10))].concat();
    let want = format!(
        "{PARTS} {BLOCKS} S 0,100 400x20; D 0,120 200x100; D 200,120 200x100; \
         b 0: 120 140 160 180 200 200: 120 140 160 180 200;"
    );
    pages.page("11", &filled(2), content, &[&want]);

    let whole = format!("{PARTS} {BLOCKS}");
    let grouped = format!("{first_group} {second_group}");
    pages.page(
        "13, opacity",
        &filled(2),
        c("opacity:0.5", blocks(10)),
        &[&grouped],
    );
    for css in ["", "position:relative;z-index:1"] {
        pages.page("13", &filled(2), c(css, blocks(10)), &[&whole]);
    }
    let want = clipped.each_ref().map(String::as_str);
    for css in [CLIPS, "overflow:scroll"] {
        pages.page("13", &filled(2), c(css, blocks(10)), &want);
    }
    let want = format!("{PARTS} b 0: 80 60 40 20 0 200: 80 60 40 20 0;");
    pages.page("15", &filled(2), c(TURNED, blocks(10)), &[&want]);
    let want = format!("no clip: C 0,0 200x100.02; C 200,0 200x160; {BLOCKS}");
    pages.page("19", &filled(2), c("height:160px", blocks(10)), &[&want]);
    let wide = [div("B", "height:20px;width:250px", Tree::new()), blocks(9)].concat();
    let want = "no clip: C 0,10 200x100; C 200,10 200x100; B 0,10 250x20; \
                b 0: 30 50 70 90 200: 10 30 50 70 90;";
    pages.page(
        "25",
        &filled(2),
        c("transform:translateY(10px)", wide),
        &[want],
    );
    let want = format!("no clip: marker -15: 0; C 0,0 200x100; C 200,0 200x100; {BLOCKS}");
    pages.page(
        "46",
        &filled(2),
        c("display:list-item", blocks(10)),
        &[&want],
    );
    let css = "transform:rotateY(180deg);backface-visibility:hidden";
    pages.page("48", &filled(2), c(css, blocks(10)), &[]);

    let page = Page::laid_out(&filled(2), c("", repeated(10, "height:20px;width:50px")));
    assert_eq!(page.hit(100.0, 50.0), "C", "51");
    let page = Page::laid_out(&filled(3), c("", blocks(15)));
    assert_eq!(page.hit(100.0, 50.0), "b", "51, page 2");
    pages.done();
}

#[test]
#[allow(clippy::too_many_lines)] // a flat table of pages
fn boxes_that_break_in_each_other() {
    let mut pages = Differences::default();
    let nested =
        |[c, v, w]: [&str; 3], content: Tree| div("C", c, div("V", v, div("W", w, content)));
    let c = "no clip: C 0,0 200x100; C 200,0 200x100; C 400,0 200x100;";
    let boxes = "V 0,0 200x100; V 200,0 200x100; V 400,0 200x100; \
                 W 0,0 200x100; W 200,0 200x100; W 400,0 200x100;";
    let upright = "0 20 40 60 80";
    let turned = "80 60 40 20 0";
    let in_columns =
        |rows: &str| [0, 200, 400].map(|x| format!("in {x},0 200x100: b {x}: {rows};"));
    let one = |rows: &str| vec![format!("{c} {boxes} b 0: {rows} 200: {rows} 400: {rows};")];
    // The background of `V` and of `W` is under the clip of `C` in each column.
    let clipped = |rows: &str| {
        let mut want = vec![c.to_owned()];
        want.extend(["V", "W"].iter().flat_map(|name| {
            [0, 200, 400].map(|x| format!("in {x},0 200x100: {name} {x},0 200x100;"))
        }));
        want.extend(in_columns(rows));
        want
    };
    let inner_clips = [vec![format!("{c} {boxes}")], in_columns(turned).to_vec()].concat();
    for (page, css, want) in [
        ("4", ["", "", ""], one(upright)),
        ("14", [CLIPS, "", ""], clipped(upright)),
        ("14", ["overflow:scroll", "", ""], clipped(upright)),
        (
            "14",
            ["opacity:0.5", "", ""],
            vec![format!(
                "no clip: {}",
                [0, 200, 400]
                    .map(|x| format!(
                        "C {x},0 200x100; V {x},0 200x100; W {x},0 200x100; b {x}: {upright};"
                    ))
                    .join(" ")
            )],
        ),
        ("18", [CLIPS, CLIPS, CLIPS], clipped(upright)),
        ("22", [TURNED, TURNED, TURNED], one(turned)),
        ("23", [TURNED, "", ""], one(turned)),
        ("23", ["", "", TURNED], one(turned)),
        ("24", [CLIPS, "", TURNED], clipped(turned)),
        ("24", [TURNED, "", CLIPS], inner_clips),
    ] {
        let want: Vec<_> = want.iter().map(String::as_str).collect();
        let page = format!("{page} {css:?}");
        pages.page(&page, &filled(3), nested(css, blocks(15)), &want);
    }
    let columns = "columns:2;column-gap:0;column-fill:auto;height:40px";
    let inner = div("I", columns, div("J", TURNED, blocks(4)));
    let content = nested([TURNED; 3], [inner, blocks(13)].concat());
    let want = format!(
        "{c} {boxes} I 0,60 200x40; J 100,60 100x40; J 0,60 100x40; b 100: 60 80 0: 60 80 \
         40 20 0 200: 80 60 40 20 0 400: 80 60 40 20 0;"
    );
    pages.page("27", &filled(3), content, &[&want]);
    let css = "position:absolute;top:0;left:0;width:20px;height:20px";
    let absolute = div("A", css, Tree::new());
    let content = nested([TURNED; 3], [absolute, blocks(15)].concat());
    let want = format!("{} A 580,80 20x20;", one(turned)[0]);
    pages.page("29", &filled(3), content, &[&want]);
    let content = div("C", "", div("W", TURNED, blocks(8)));
    let want = "no clip: C 0,0 200x100; C 200,0 200x60; W 0,0 200x100; W 200,0 200x60; \
                b 0: 80 60 40 20 0 200: 40 20 0;";
    pages.page("45", &filled(2), content, &[want]);
    let w = |value: &str| {
        let css = format!("border:1px solid;box-decoration-break:{value}");
        div("C", "", div("W", &css, blocks(8)))
    };
    let eight = "b 1: 1 21 41 61 201: 1 21 41 61;";
    let want = format!(
        "no clip: C 0,0 200x82; C 200,0 200x82; W 0,0 200x82; 4 borders; W 200,0 200x82; \
         4 borders; {eight}"
    );
    pages.page("49, clone", &filled(2), w("clone"), &[&want]);
    let bordered = format!("W 0,0 200x82; 3 borders; W 200,0 200x82; 3 borders; {eight}");
    let want = format!("no clip: C 0,0 200x81; C 200,0 200x82; {bordered}");
    pages.page("49, slice", &filled(2), w("slice"), &[&want]);
    let inner = div("W", "border:1px solid", blocks(8));
    let inner = div("E", "columns:2;writing-mode:vertical-lr", inner);
    let mut page = Page::laid_out(&filled(2), div("C", "", inner));
    page.restyle("E", "");
    page.lay_out();
    let want =
        format!("no clip: C 0,0 200x81; C 200,0 200x82; E 0,0 200x81; E 200,0 200x82; {bordered}");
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
    let after = "b 0: 0 20 40 60 80 200: 0 40 60 80; B 200,20 200x20; X 5,5 20x20;";
    let content = c("", seventh("position:relative"));
    let want = format!("{PARTS} {after}");
    pages.page("7", &filled(2), content, &[&want]);
    let content = c(IN_FRONT, seventh("position:relative"));
    // No clip of `C` cuts `X`, here and in the page after it, and in the last page not that of `M`.
    let want = [
        PARTS,
        "in 0,0 200x100: b 0: 0 20 40 60 80;",
        "in 200,0 200x100: b 200: 0 40 60 80; B 200,20 200x20;",
        "no clip: X 5,5 20x20;",
    ];
    pages.page("30", &filled(2), content, &want);
    let want = [
        PARTS,
        "in 0,0 200x100: b 0: 0 20 40 60 80;",
        "in 200,0 200x100: b 200: 0; B 200,20 200x20;",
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
    let want = format!(
        "{PARTS} I 0,0 200x40; J 0,0 100x40; J 100,0 100x40; \
         b 0: 0 20 100: 0 20 0: 40 60 80 200: 0 20 40 60 80;"
    );
    pages.page("9", &filled(2), c("", content), &[&want]);
    let relative = atomic("A", "position:relative", Tree::new());
    let paragraph = [text("1\n1\n"), relative, text("\n1")].concat();
    let content = [inner(div("P", "", paragraph)), blocks(8)].concat();
    let want = [
        PARTS,
        "in 0,0 200x100: I 0,0 200x40; P 0,0 100x40; P 100,0 100x40; \
         t 0: 0 20 100: 20; b 0: 40 60 80;",
        "in 200,0 200x100: b 200: 0 20 40 60 80;",
        "in 0,0 200x100: A 100,0 20x20;",
    ];
    pages.page("34", &filled(2), c(CLIPS, content), &want);

    let flex = "display:flex;flex-direction:column";
    let six = "no clip: C 0,0 200x100; C 200,0 200x120; C 400,0 200x140; C 600,0 200x160; \
               C 800,0 200x180; C 1000,0 200x200;";
    let items = "b 1000: 0 20 40 60 80 100 120 140 160 180;";
    let turned = "b 1000: 180 160 140 120 100 80 60 40 20 0;";
    let want = [
        six,
        &format!("in 1000,0 200x200: F 1000,0 200x200; {items}"),
    ];
    let content = c(CLIPS, div("F", flex, blocks(10)));
    pages.page("50", &filled(2), content, &want);
    let want = format!("{six} F 1000,0 200x200; {turned}");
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
    let nine = "b 0: 60 40 20 0 200: 80 60 40 20 0;";
    let want = format!("{PARTS} W 0,0 200x100; b 0: 60 40 20 0; A 0,80 200x20; W 200,0 200x100; b 200: 80 60 40 20 0;");
    pages.page("33", &filled(2), c(TURNED, content), &[&want]);
    let inner = slot("display:block", [slotted(), blocks(9)].concat());
    let want = format!("{PARTS} S 0,0 200x100; S 200,0 200x100; {nine} A 0,80 200x20;");
    let content = c(TURNED, node("#shadow", "", "", inner));
    pages.page("43", &filled(2), content, &[&want]);

    let relative = atomic("A", "position:relative", Tree::new());
    let content = [span("S", "", relative), blocks(9)].concat();
    let want = [
        PARTS,
        "in 0,0 200x100: b 0: 20 40 60 80;",
        "in 200,0 200x100: b 200: 0 20 40 60 80;",
        "in 0,0 200x100: A 0,0 20x20;",
    ];
    pages.page("41", &filled(2), c(IN_FRONT, content), &want);
    let image = node("img", "I", "", Tree::new());
    let content = [node("a", "L", "", image), blocks(9)].concat();
    let want = format!("{PARTS} {nine} I 180,80 20x20; image 180,80 20x20;");
    pages.page("42", &filled(2), c(TURNED, content), &[&want]);
    pages.done();
}

/// Page 47. Each part shows its blocks as a whole box at its place does.
#[test]
fn perspective_of_a_block_with_blocks() {
    let leaning = |name| div(name, "height:20px;transform:rotateX(45deg)", Tree::new());
    let content = [leaning("A"), blocks(4), leaning("B"), blocks(4)].concat();
    let broken = Page::laid_out(&filled(2), c("perspective:200px", content));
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
        assert_ne!(at(&broken, name), format!("{x},0 200x20"), "{name}");
    }
}

/// A rule is in the middle of the gap, "with the endpoints at opposing content edges of the
/// multicol container" (css-multicol-1 §4). The content box begins at (35, 20) in a horizontal
/// container and at (30, 25) in a vertical one, and the gap is 200 to 220 past it.
#[test]
fn rules_of_a_container_with_padding() {
    let rules = |css: &str, content: Tree| -> Vec<String> {
        let rule = "column-gap:20px;column-rule:4px solid rgb(1,2,3)";
        let page = Page::laid_out(&format!("columns:2;{rule};{css}"), content);
        let list = build_display_list(&page.dom, &page.fonts);
        let rects = list.0.iter().filter_map(|item| match item {
            DisplayItem::SolidRect { rect: of, color } if (color.r, color.b) == (1, 3) => {
                Some(rect(*of))
            }
            _ => None,
        });
        rects.collect()
    };
    let horizontal = "width:420px;padding:20px 30px;border-left:5px solid";
    let filled = format!("{horizontal};column-fill:auto;height:100px");
    assert_eq!(rules(&filled, blocks(10)), ["243,20 4x100"]);
    let spanner = div("S", "column-span:all;height:10px", Tree::new());
    let content = [blocks(2), spanner, blocks(2)].concat();
    assert_eq!(rules(horizontal, content), ["243,20 4x20", "243,50 4x20"]);

    for mode in ["vertical-lr", "vertical-rl"] {
        let vertical = "height:420px;width:100px;padding:20px 30px;border-top:5px solid";
        let css = format!("writing-mode:{mode};column-fill:auto;{vertical}");
        assert_eq!(
            rules(&css, repeated(10, "width:20px")),
            ["30,233 100x4"],
            "{mode}"
        );
    }
}

/// CSS Transforms 2 §4.1.4 step 4.3. The stacking context paints X directly,
/// but only a box-tree parent can supply its perspective.
#[test]
fn perspective_of_a_positioned_grandchild() {
    let target = || {
        div(
            "X",
            "position:absolute;left:0;top:0;width:20px;height:20px;transform:translateZ(50px)",
            Tree::new(),
        )
    };
    let check = |tree, width| {
        let page = Page::laid_out(
            "position:relative;perspective:100px;perspective-origin:0 0;width:100px;height:100px",
            tree,
        );
        let painted = page.paint();
        let x = painted.iter().find(|item| item.what == "X").unwrap();
        assert_eq!(rect(x.rect), format!("0,0 {width}x{width}"));
        let scale = f64::from(width) / 20.;
        assert_eq!(page.matrices("X"), [[scale, 0., 0., scale, 0., 0.]]);
        assert_eq!(page.hit(10., 10.), "X");
        assert_eq!(page.hit(30., 10.) == "X", width == 40);
    };
    check(div("P", "", target()), 20);
    check(div("P", "display:contents", target()), 40);
    for (css, width) in [("", 40), ("display:block", 20)] {
        for fallback in [false, true] {
            let slot = node(
                "slot",
                "S",
                css,
                if fallback { target() } else { Tree::new() },
            );
            let mut tree = node("#shadow", "", "", slot);
            if !fallback {
                tree.extend(target());
            }
            check(tree, width);
        }
    }
}

/// The absolute/fixed containing block skips P. The perspective still
/// comes from P's last fragment, whose origin is at x=200.
#[test]
fn perspective_of_a_broken_parent_outside_the_containing_chain() {
    for position in ["absolute", "fixed"] {
        let css = format!(
            "position:{position};left:0;top:0;width:20px;height:20px;transform:translateZ(50px)"
        );
        let content = [div("X", &css, Tree::new()), blocks(10)].concat();
        let page = Page::laid_out(
            &format!("position:relative;{}", filled(2)),
            div("P", "perspective:100px;perspective-origin:0 0", content),
        );
        let painted = page.paint();
        let x = painted.iter().find(|item| item.what == "X").unwrap();
        assert_eq!(rect(x.rect), "-200,0 40x40", "{position}");
        assert_eq!(page.matrices("X"), [[2., 0., 0., 2., -200., 0.]]);
        assert_eq!(page.hit(-170., 10.), "X", "{position}");
        assert_ne!(page.hit(10., 10.), "X", "{position}");
    }
}
