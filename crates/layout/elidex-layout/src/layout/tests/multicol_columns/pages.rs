//! The pages with columns, by what is in the box that is broken.
//!
//! What is in a broken box, but for the lines of a broken paragraph, is moved once for each
//! column that has a part of the box, so in early columns it is too far along the inline
//! axis, and a paragraph below the first level has no lines. PR B of the plan repairs both.
//1://! A part of a box is 0 high where the break is in a child: PR A1.
//! Other wrong values have a comment.

use super::*;

const TURNED: &str = "transform:rotate(180deg)";
const CLIPS: &str = "overflow:hidden";
const IN_FRONT: &str = "overflow:hidden;position:relative;z-index:0";

/// `C` with this content, in columns that are filled one after the other.
#[test]
fn blocks_in_a_broken_block() {
    let mut pages = Differences::default();
    let c = |css: &str, content: Tree| div("C", css, content);
    // The second part has its start padding again: `#11-continued-box-repeats-its-start-edge`.
    pages.page("1", &filled(2), c("padding-top:20px", blocks(9)), &["@1"]);
    pages.page("2", &filled(3), c("", blocks(15)), &["@2"]);
    pages.page("2, balanced", &balanced(3), c("", blocks(15)), &["@2b"]);
    // The first part stands out of the column: `#11-in-flow-child-fragmentainer-ignores-position`.
    let after = [div("A", "height:40px", Tree::new()), c("", blocks(10))].concat();
    pages.page("3", &filled(2), after, &["@3"]);
    for css in [
        "",
        "overflow:scroll",
        "opacity:0.5",
        "position:relative;z-index:1",
    ] {
        let float = div("F", "float:left;width:30px;height:20px", Tree::new());
        let content = [float, blocks(10)].concat();
        pages.page(&format!("5 {css}"), &filled(2), c(css, content), &["@5"]);
    }
    let vertical =
        |css: &str| format!("writing-mode:vertical-lr;columns:2;column-gap:0;height:400px;{css}");
    let content = || c("", repeated(10, "width:20px"));
    let css = vertical("column-fill:auto;width:100px");
    pages.page("10", &css, content(), &["@10"]);
    pages.page("10, nested", &css, div("N", "", content()), &["@10n"]);
    let css = vertical("column-fill:balance;width:auto");
    pages.page("10, balanced", &css, content(), &["@10b"]);
    let spanner = div("S", "column-span:all;height:20px", Tree::new());
    let content = [c("", blocks(10)), spanner, div("D", "", blocks(10))].concat();
    pages.page("11", &filled(2), content, &["@11"]);
    for (page, css) in [
        ("13", "background:red"),
        ("13", CLIPS),
        ("13", "overflow:scroll"),
        ("13", "opacity:0.5"),
        ("13", "position:relative;z-index:1"),
        ("15", TURNED),
        ("46", "display:list-item"),
        ("47", "perspective:200px"),
        ("48", "transform:rotateY(180deg);backface-visibility:hidden"),
    ] {
        pages.page(
            &format!("{page} {css}"),
            &filled(2),
            c(css, blocks(10)),
            &["@13"],
        );
    }
    //1:// A box fills its column and does not stand out of it: PR A1.
    // The last part counts the whole size: `#11-stated-block-size-counted-again-after-a-break`.
    pages.page("19", &filled(2), c("height:160px", blocks(10)), &["@19"]);
    pages.page(
        "19, minimum",
        &filled(2),
        c("min-height:160px", blocks(10)),
        &["@19m"],
    );
    pages.page(
        "19, less than a column",
        &filled(2),
        c("height:60px", blocks(10)),
        &["@19s"],
    );
    let wide = [div("B", "height:20px;width:250px", Tree::new()), blocks(9)].concat();
    pages.page(
        "25",
        &filled(2),
        c("transform:translateY(10px)", wide),
        &["@25"],
    );
    // The block in the second column is hit at x 100 from PR B on.
    let narrow = repeated(10, "height:20px;width:50px");
    pages.page_hit("51", &filled(2), c("", narrow), &[(100.0, 50.0)], &["@51"]);
    let content = c("", blocks(15));
    pages.page_hit(
        "51, page 2",
        &filled(3),
        content,
        &[(100.0, 50.0)],
        &["@51b"],
    );
    pages.done();
}

/// Boxes that break in each other.
#[test]
fn blocks_in_nested_broken_blocks() {
    let mut pages = Differences::default();
    let nested =
        |[c, v, w]: [&str; 3], content: Tree| div("C", c, div("V", v, div("W", w, content)));
    for (page, css) in [
        ("4", ["", "", ""]),
        ("14", [CLIPS, "", ""]),
        ("14", ["overflow:scroll", "", ""]),
        ("14", ["opacity:0.5", "", ""]),
        ("18", [CLIPS, CLIPS, CLIPS]),
        ("22", [TURNED, TURNED, TURNED]),
        ("23", [TURNED, "", ""]),
        ("23", ["", "", TURNED]),
        ("24", [CLIPS, "", TURNED]),
        ("24", [TURNED, "", CLIPS]),
    ] {
        pages.page(
            &format!("{page} {css:?}"),
            &filled(3),
            nested(css, blocks(15)),
            &["@4"],
        );
    }
    let inner = div(
        "I",
        &format!("{};width:auto", columns(2, "column-fill:auto;height:40px")),
        div("J", TURNED, blocks(4)),
    );
    let content = nested([TURNED; 3], [inner, blocks(13)].concat());
    pages.page("27", &filled(3), content, &["@27"]);
    // `A` belongs in the first column: `#11-absolute-box-ignores-columns-of-its-containing-block`.
    let absolute = div(
        "A",
        "position:absolute;top:0;left:0;width:20px;height:20px",
        Tree::new(),
    );
    let content = nested([TURNED; 3], [absolute, blocks(15)].concat());
    pages.page("29", &filled(3), content, &["@29"]);
    pages.page(
        "45",
        &filled(2),
        div("C", "", div("W", TURNED, blocks(8))),
        &["@45"],
    );
    // A float that ends below the content before the break.
    //1:// PR A1.
    let float = || div("F", "float:left;width:30px;height:90px", Tree::new());
    let two = || repeated(2, "height:60px");
    let content = div("C", CLIPS, [float(), two()].concat());
    pages.page("float, break beside it", &filled(2), content, &["@fb"]);
    let content = div("C", CLIPS, [float(), div("W", "", two())].concat());
    pages.page("float, break in a child", &filled(2), content, &["@fi"]);
    let edges = "border:1px solid;box-decoration-break";
    let w = |value: &str| div("C", "", div("W", &format!("{edges}:{value}"), blocks(8)));
    pages.page("49, clone", &filled(2), w("clone"), &["@49c"]);
    pages.page("49, slice", &filled(2), w("slice"), &["@49s"]);
    pages.done();
}

#[test]
fn positioned_boxes_in_a_broken_block() {
    let mut pages = Differences::default();
    let c = |css: &str, content: Tree| div("C", css, content);
    let moved = |name| div(name, "height:20px;position:relative;left:7px", Tree::new());
    let content = [blocks(1), moved("A"), blocks(4), moved("B"), blocks(3)].concat();
    pages.page("6", &filled(2), c("", content), &["@6"]);
    let fixed = || {
        div(
            "X",
            "position:fixed;left:5px;top:5px;width:20px;height:20px",
            Tree::new(),
        )
    };
    for (page, css, seventh) in [
        ("7", "", "position:relative"),
        ("30", IN_FRONT, "position:relative"),
    ] {
        let seventh = div("B", &format!("height:20px;{seventh}"), fixed());
        let content = [blocks(6), seventh, blocks(3)].concat();
        pages.page(page, &filled(2), c(css, content), &["@7"]);
    }
    // `X` is where it belongs, but the clip of the second part of `C` cuts it: PR Clips.
    let seventh = div("B", "height:20px;opacity:0.5", fixed());
    let content = [blocks(6), seventh, blocks(3)].concat();
    pages.page("56", &filled(2), c(CLIPS, content), &["@56"]);
    // The clip of `M` cuts `X`: PR Clips.
    let far = div(
        "X",
        "position:fixed;left:200px;top:5px;width:20px;height:20px",
        Tree::new(),
    );
    let css = "width:100px;height:100px;overflow:hidden;opacity:0.5";
    pages.page("55", css, far, &["@55"]);
    pages.done();
}

/// What lays out its children in another way, or takes them from another tree.
#[test]
fn other_boxes_in_a_broken_block() {
    let mut pages = Differences::default();
    let inner = |content: Tree| {
        let css = "columns:2;column-gap:0;column-fill:auto;height:40px";
        div("I", css, content)
    };
    let content = [inner(div("J", "", blocks(4))), blocks(8)].concat();
    pages.page("9", &filled(2), div("C", "", content), &["@9"]);
    let paragraph = [
        text("1\n1\n"),
        inline_block("A", "position:relative"),
        text("\n1"),
    ];
    let content = [inner(div("P", "", paragraph.concat())), blocks(8)].concat();
    pages.page("34", &filled(2), div("C", CLIPS, content), &["@34"]);
    // `#11-resumed-flex-grid-table-one-row-per-fragment`.
    for (page, c, f) in [("50", CLIPS, ""), ("54", "", TURNED)] {
        let css = format!("display:flex;flex-direction:column;{f}");
        let content = div("C", c, div("F", &css, blocks(10)));
        pages.page(page, &filled(2), content, &["@50"]);
    }

    let shadow = |content: Tree| node(Kind::Shadow, "", "", content);
    let slot = |css: &str, content: Tree| node(Kind::Element("slot"), "S", css, content);
    let slotted = || div("A", "position:relative;height:20px", Tree::new());
    let tree = shadow(div("W", "opacity:0.5", slot("", Tree::new())));
    let content = [tree, slotted(), blocks(9)].concat();
    pages.page("33", &filled(2), div("C", TURNED, content), &["@33"]);
    let tree = shadow(slot("display:block", [slotted(), blocks(9)].concat()));
    pages.page("43", &filled(2), div("C", TURNED, tree), &["@43"]);
    pages.done();
}

#[test]
fn lines_in_a_broken_paragraph() {
    let mut pages = Differences::default();
    let nested = |css: &str| div("C", css, div("P", "", lines(10)));
    pages.page("12", &filled(2), nested(""), &["@12"]);
    pages.page(
        "17",
        &filled(2),
        nested("position:relative;left:7px"),
        &["@17"],
    );
    // The parts count the margins that collapse through them, and again after the break:
    // `#11-margin-collapsing-double-counts-and-white-space`.
    let paragraph = div("P", "margin-top:10px", lines(8));
    let content = div("C", "", div("W", "margin-top:5px", paragraph));
    pages.page("16", &filled(2), content, &["@16"]);

    let p = |css: &str, content: Tree| div("P", css, content);
    pages.page("15", &filled(2), p(TURNED, lines(10)), &["@15"]);
    for (page, css) in [("46", "display:list-item"), ("51", "")] {
        // The point is beside the first line, in `P`: PR A3.
        let points = [(100.0, 10.0)];
        pages.page_hit(
            &format!("{page} {css}"),
            &filled(2),
            p(css, lines(8)),
            &points,
            &["@P"],
        );
    }
    let css = "transform:rotateY(180deg);backface-visibility:hidden";
    let points = [(100.0, 50.0), (300.0, 50.0)];
    pages.page_hit("48", &filled(2), p(css, lines(10)), &points, &["@48"]);
    for (page, css) in [("25", "transform:translateY(10px)"), ("26", CLIPS)] {
        let word = [text(&"1".repeat(25)), text("\n"), lines(9)].concat();
        pages.page(page, &filled(2), p(css, word), &["@26"]);
    }
    pages.done();
}

#[test]
fn inline_boxes_in_a_broken_paragraph() {
    let mut pages = Differences::default();
    let p = |css: &str, content: Tree| div("P", css, content);
    let first = "position:relative;left:200px;z-index:1";
    let content = [inline_block("A", first), lines(10)].concat();
    pages.page(
        "28",
        &filled(2),
        p("transform:translateX(0)", content),
        &["@28"],
    );
    // `A` is turned around the last part and not around its own: PR A3, for the span PR B.
    let points = [(190.0, 90.0), (390.0, 90.0), (590.0, 90.0)];
    let content = [inline_block("A", ""), lines(10)].concat();
    pages.page_hit("32", &filled(2), p(TURNED, content), &points, &["@32"]);
    let content = [span("A", "", text("11")), text("\n"), lines(9)].concat();
    pages.page_hit(
        "32, inline",
        &filled(2),
        p(TURNED, content),
        &points,
        &["@32i"],
    );
    let atomic = "display:inline-block;width:20px;height:20px";
    let inner = div("Q", "position:relative;height:20px", Tree::new());
    let content = [
        lines(6),
        text("\n"),
        span("A", atomic, inner),
        text("\n1\n1\n1"),
    ]
    .concat();
    pages.page(
        "35",
        &filled(2),
        p(TURNED, span("S", "", content)),
        &["@35"],
    );
    let content = [
        span("S", "position:relative;background:red", text("1")),
        text("\n"),
        lines(9),
    ];
    pages.page("38", &filled(2), p(CLIPS, content.concat()), &["@38"]);
    let css = "overflow:hidden;opacity:0.5";
    let word = || div("D", "position:relative;background:red", text("123"));
    let content = [span("S", "", word()), text("\n"), lines(7)].concat();
    pages.page("52", &filled(2), p(css, content), &["@52"]);
    let content = [lines(6), text("\n"), word(), text("\n1")].concat();
    pages.page("53", &filled(2), p(css, span("S", "", content)), &["@53"]);
    pages.done();
}

/// Runs of inline content beside blocks.
#[test]
fn lines_and_blocks_in_a_broken_block() {
    let mut pages = Differences::default();
    let c = |css: &str, content: Tree| div("C", css, content);
    let head = || div("B", "height:40px;background:red", Tree::new());
    let paragraph = div("P", "", inline_block("A", ""));
    let content = [block("height:60px"), paragraph, blocks(6)].concat();
    pages.page("8", &filled(2), c("", content), &["@8"]);
    // The first part of `C` is not hit, PR A3, nor is `B`, PR B.
    let content = [head(), lines(8)].concat();
    pages.page_hit(
        "37",
        &filled(2),
        c(CLIPS, content),
        &[(100.0, 10.0)],
        &["@37"],
    );
    let content = [head(), lines(13)].concat();
    pages.page("40", &filled(3), c(TURNED, content), &["@40"]);
    let inner = inline_block("A", "position:relative");
    let content = [span("S", "", inner), blocks(9)].concat();
    pages.page("41", &filled(2), c(IN_FRONT, content), &["@41"]);
    let image = node(Kind::Image, "I", "", Tree::new());
    let content = [node(Kind::Element("a"), "A", "", image), blocks(9)].concat();
    // The image is turned around the last part: PR B.
    let points = [(190.0, 90.0), (390.0, 90.0)];
    pages.page_hit("42", &filled(2), c(TURNED, content), &points, &["@42"]);
    let first = inline_block("A", "position:relative");
    let content = [first, blocks(1), lines(8)].concat();
    pages.page("44", &filled(2), c(IN_FRONT, content), &["@44"]);
    pages.done();
}
