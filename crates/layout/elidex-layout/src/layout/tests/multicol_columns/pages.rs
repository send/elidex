//! The pages with columns, by what is in the box that is broken.
//!
//! Wrong values have a comment.

use super::*;

const TURNED: &str = "transform:rotate(180deg)";
const CLIPS: &str = "overflow:hidden";
const IN_FRONT: &str = "overflow:hidden;position:relative;z-index:0";

/// `C` with this content, in columns that are filled one after the other.
#[test]
#[allow(clippy::too_many_lines)] // a flat table of pages
fn blocks_in_a_broken_block() {
    let mut pages = Differences::default();
    let c = |css: &str, content: Tree| div("C", css, content);
    // The second part has its start padding again: `#11-continued-box-repeats-its-start-edge`.
    pages.page(
        "1",
        &filled(2),
        c("padding-top:20px", blocks(9)),
        &[
            "M 0,0 400x100",
            "C 200,20 200x100 | 0,20 200x80 | 200,20 200x100",
            "blocks x 0 y 20 40 60 80; x 200 y 20 40 60 80 100",
        ],
    );
    pages.page(
        "2",
        &filled(3),
        c("", blocks(15)),
        &[
            "M 0,0 600x100",
            "C 400,0 200x100 | 0,0 200x100 | 200,0 200x100 | 400,0 200x100",
            "blocks x 0 y 0 20 40 60 80; x 200 y 0 20 40 60 80; x 400 y 0 20 40 60 80",
        ],
    );
    pages.page(
        "2, balanced",
        &balanced(3),
        c("", blocks(15)),
        &[
            "M 0,0 600x100",
            "C 400,0 200x100 | 0,0 200x100 | 200,0 200x100 | 400,0 200x100",
            "blocks x 0 y 0 20 40 60 80; x 200 y 0 20 40 60 80; x 400 y 0 20 40 60 80",
        ],
    );
    // The first part stands out of the column: `#11-in-flow-child-fragmentainer-ignores-position`.
    let after = [div("A", "height:40px", Tree::new()), c("", blocks(10))].concat();
    pages.page(
        "3",
        &filled(2),
        after,
        &[
            "M 0,0 400x100",
            "A 0,0 200x40",
            "C 200,0 200x100 | 0,40 200x100 | 200,0 200x100",
            "blocks x 0 y 40 60 80 100 120; x 200 y 0 20 40 60 80",
        ],
    );
    for css in [
        "",
        "overflow:scroll",
        "opacity:0.5",
        "position:relative;z-index:1",
    ] {
        let float = div("F", "float:left;width:30px;height:20px", Tree::new());
        let content = [float, blocks(10)].concat();
        pages.page(
            &format!("5 {css}"),
            &filled(2),
            c(css, content),
            &[
                "M 0,0 400x100",
                "C 200,0 200x100 | 0,0 200x100 | 200,0 200x100",
                "F 0,0 30x20",
                "blocks x 0 y 0 20 40 60 80; x 200 y 0 20 40 60 80",
            ],
        );
    }
    let vertical =
        |css: &str| format!("writing-mode:vertical-lr;columns:2;column-gap:0;height:400px;{css}");
    let content = || c("", repeated(10, "width:20px"));
    let css = vertical("column-fill:auto;width:100px");
    pages.page("10", &css, content(), &["M 0,0 100x400", "C 0,200 100x200 | 0,0 100x200 | 0,200 100x200", "blocks x 0 y 0; x 20 y 0; x 40 y 0; x 60 y 0; x 80 y 0; x 0 y 200; x 20 y 200; x 40 y 200; x 60 y 200; x 80 y 200"]);
    pages.page("10, nested", &css, div("N", "", content()), &["M 0,0 100x400", "N 0,200 100x200 | 0,0 100x200 | 0,200 100x200", "C 0,200 100x200 | 0,0 100x200 | 0,200 100x200", "blocks x 0 y 0; x 20 y 0; x 40 y 0; x 60 y 0; x 80 y 0; x 0 y 200; x 20 y 200; x 40 y 200; x 60 y 200; x 80 y 200"]);
    let css = vertical("column-fill:balance;width:auto");
    pages.page("10, balanced", &css, content(), &["M 0,0 100x400", "C 0,200 100x200 | 0,0 100x200 | 0,200 100x200", "blocks x 0 y 0; x 20 y 0; x 40 y 0; x 60 y 0; x 80 y 0; x 0 y 200; x 20 y 200; x 40 y 200; x 60 y 200; x 80 y 200"]);
    let spanner = div("S", "column-span:all;height:20px", Tree::new());
    let content = [c("", blocks(10)), spanner, div("D", "", blocks(10))].concat();
    pages.page(
        "11",
        &filled(2),
        content,
        &[
            "M 0,0 400x100",
            "C 200,0 200x100 | 0,0 200x100 | 200,0 200x100",
            "blocks x 0 y 0 20 40 60 80; x 200 y 0 20 40 60 80",
            "S 0,100 400x20",
            "D 200,120 200x100 | 0,120 200x100 | 200,120 200x100",
            "blocks x 0 y 120 140 160 180 200; x 200 y 120 140 160 180 200",
        ],
    );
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
            &[
                "M 0,0 400x100",
                "C 200,0 200x100 | 0,0 200x100 | 200,0 200x100",
                "blocks x 0 y 0 20 40 60 80; x 200 y 0 20 40 60 80",
            ],
        );
    }
    // The last part counts the whole size: `#11-stated-block-size-counted-again-after-a-break`.
    pages.page(
        "19",
        &filled(2),
        c("height:160px", blocks(10)),
        &[
            "M 0,0 400x100",
            "C 200,0 200x160 | 0,0 200x100.02 | 200,0 200x160",
            "blocks x 0 y 0 20 40 60 80; x 200 y 0 20 40 60 80",
        ],
    );
    pages.page(
        "19, minimum",
        &filled(2),
        c("min-height:160px", blocks(10)),
        &[
            "M 0,0 400x100",
            "C 200,0 200x160 | 0,0 200x100.02 | 200,0 200x160",
            "blocks x 0 y 0 20 40 60 80; x 200 y 0 20 40 60 80",
        ],
    );
    pages.page(
        "19, less than a column",
        &filled(2),
        c("height:60px", blocks(10)),
        &[
            "M 0,0 400x100",
            "C 200,0 200x60 | 0,0 200x60 | 200,0 200x60",
            "blocks x 0 y 0 20 40 60 80; x 200 y 0 20 40 60 80",
        ],
    );
    let wide = [div("B", "height:20px;width:250px", Tree::new()), blocks(9)].concat();
    pages.page(
        "25",
        &filled(2),
        c("transform:translateY(10px)", wide),
        &[
            "M 0,0 400x100",
            "C 200,0 200x100 | 0,0 200x100 | 200,0 200x100",
            "B 0,0 250x20",
            "blocks x 0 y 20 40 60 80; x 200 y 0 20 40 60 80",
        ],
    );
    // Beside the third block, in `C`.
    let narrow = repeated(10, "height:20px;width:50px");
    pages.page_hit(
        "51",
        &filled(2),
        c("", narrow),
        &[(100.0, 50.0)],
        &[
            "M 0,0 400x100",
            "C 200,0 200x100 | 0,0 200x100 | 200,0 200x100",
            "blocks x 0 y 0 20 40 60 80; x 200 y 0 20 40 60 80",
            "hit 100,50: C",
        ],
    );
    let content = c("", blocks(15));
    pages.page_hit(
        "51, page 2",
        &filled(3),
        content,
        &[(100.0, 50.0)],
        &[
            "M 0,0 600x100",
            "C 400,0 200x100 | 0,0 200x100 | 200,0 200x100 | 400,0 200x100",
            "blocks x 0 y 0 20 40 60 80; x 200 y 0 20 40 60 80; x 400 y 0 20 40 60 80",
            "hit 100,50: child 3",
        ],
    );
    pages.done();
}

/// Boxes that break in each other.
#[test]
#[allow(clippy::too_many_lines)] // a flat table of pages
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
            &[
                "M 0,0 600x100",
                "C 400,0 200x100 | 0,0 200x100 | 200,0 200x100 | 400,0 200x100",
                "V 400,0 200x100 | 0,0 200x100 | 200,0 200x100 | 400,0 200x100",
                "W 400,0 200x100 | 0,0 200x100 | 200,0 200x100 | 400,0 200x100",
                "blocks x 0 y 0 20 40 60 80; x 200 y 0 20 40 60 80; x 400 y 0 20 40 60 80",
            ],
        );
    }
    let inner = div(
        "I",
        &format!("{};width:auto", columns(2, "column-fill:auto;height:40px")),
        div("J", TURNED, blocks(4)),
    );
    let content = nested([TURNED; 3], [inner, blocks(13)].concat());
    pages.page(
        "27",
        &filled(3),
        content,
        &[
            "M 0,0 600x100",
            "C 400,0 200x100 | 0,0 200x100 | 200,0 200x100 | 400,0 200x100",
            "V 400,0 200x100 | 0,0 200x100 | 200,0 200x100 | 400,0 200x100",
            "W 400,0 200x100 | 0,0 200x100 | 200,0 200x100 | 400,0 200x100",
            "I 0,0 200x40",
            "J 100,0 100x40 | 0,0 100x40 | 100,0 100x40",
            "blocks x 0 y 0 20; x 100 y 0 20",
            "blocks x 0 y 40 60 80; x 200 y 0 20 40 60 80; x 400 y 0 20 40 60 80",
        ],
    );
    // `A` belongs in the first column: `#11-absolute-box-ignores-columns-of-its-containing-block`.
    let absolute = div(
        "A",
        "position:absolute;top:0;left:0;width:20px;height:20px",
        Tree::new(),
    );
    let content = nested([TURNED; 3], [absolute, blocks(15)].concat());
    pages.page(
        "29",
        &filled(3),
        content,
        &[
            "M 0,0 600x100",
            "C 400,0 200x100 | 0,0 200x100 | 200,0 200x100 | 400,0 200x100",
            "V 400,0 200x100 | 0,0 200x100 | 200,0 200x100 | 400,0 200x100",
            "W 400,0 200x100 | 0,0 200x100 | 200,0 200x100 | 400,0 200x100",
            "A 400,0 20x20",
            "blocks x 0 y 0 20 40 60 80; x 200 y 0 20 40 60 80; x 400 y 0 20 40 60 80",
        ],
    );
    pages.page(
        "45",
        &filled(2),
        div("C", "", div("W", TURNED, blocks(8))),
        &[
            "M 0,0 400x100",
            "C 200,0 200x60 | 0,0 200x100 | 200,0 200x60",
            "W 200,0 200x60 | 0,0 200x100 | 200,0 200x60",
            "blocks x 0 y 0 20 40 60 80; x 200 y 0 20 40",
        ],
    );
    // A float that ends below the content before the break.
    let float = || div("F", "float:left;width:30px;height:90px", Tree::new());
    let two = || repeated(2, "height:60px");
    let content = div("C", CLIPS, [float(), two()].concat());
    pages.page(
        "float, break beside it",
        &filled(2),
        content,
        &[
            "M 0,0 400x100",
            "C 200,0 200x60 | 0,0 200x90 | 200,0 200x60",
            "F 0,0 30x90",
            "blocks x 0 y 0; x 200 y 0",
        ],
    );
    let content = div("C", CLIPS, [float(), div("W", "", two())].concat());
    pages.page(
        "float, break in a child",
        &filled(2),
        content,
        &[
            "M 0,0 400x100",
            "C 200,0 200x60 | 0,0 200x90 | 200,0 200x60",
            "F 0,0 30x90",
            "W 200,0 200x60 | 0,0 200x60 | 200,0 200x60",
            "blocks x 0 y 0; x 200 y 0",
        ],
    );
    let edges = "border:1px solid;box-decoration-break";
    let w = |value: &str| div("C", "", div("W", &format!("{edges}:{value}"), blocks(8)));
    pages.page(
        "49, clone",
        &filled(2),
        w("clone"),
        &[
            "M 0,0 400x100",
            "C 200,0 200x82 | 0,0 200x82 | 200,0 200x82",
            "W 201,1 198x80 | 1,1 198x80 | 201,1 198x80",
            "blocks x 1 y 1 21 41 61; x 201 y 1 21 41 61",
        ],
    );
    pages.page(
        "49, slice",
        &filled(2),
        w("slice"),
        &[
            "M 0,0 400x100",
            "C 200,0 200x82 | 0,0 200x81 | 200,0 200x82",
            "W 201,1 198x80 | 1,1 198x80 | 201,1 198x80",
            "blocks x 1 y 1 21 41 61; x 201 y 1 21 41 61",
        ],
    );
    pages.done();
}

#[test]
fn positioned_boxes_in_a_broken_block() {
    let mut pages = Differences::default();
    let c = |css: &str, content: Tree| div("C", css, content);
    let moved = |name| div(name, "height:20px;position:relative;left:7px", Tree::new());
    let content = [blocks(1), moved("A"), blocks(4), moved("B"), blocks(3)].concat();
    pages.page(
        "6",
        &filled(2),
        c("", content),
        &[
            "M 0,0 400x100",
            "C 200,0 200x100 | 0,0 200x100 | 200,0 200x100",
            "blocks x 0 y 0 40 60 80; x 200 y 0 40 60 80",
            "A 7,20 200x20",
            "B 207,20 200x20",
        ],
    );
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
        pages.page(
            page,
            &filled(2),
            c(css, content),
            &[
                "M 0,0 400x100",
                "C 200,0 200x100 | 0,0 200x100 | 200,0 200x100",
                "blocks x 0 y 0 20 40 60 80; x 200 y 0 40 60 80",
                "B 200,20 200x20",
                "X 5,5 20x20",
            ],
        );
    }
    let seventh = div("B", "height:20px;opacity:0.5", fixed());
    let content = [blocks(6), seventh, blocks(3)].concat();
    pages.page(
        "56",
        &filled(2),
        c(CLIPS, content),
        &[
            "M 0,0 400x100",
            "C 200,0 200x100 | 0,0 200x100 | 200,0 200x100",
            "blocks x 0 y 0 20 40 60 80; x 200 y 0 40 60 80",
            "B 200,20 200x20",
            "X 5,5 20x20",
        ],
    );
    let far = div(
        "X",
        "position:fixed;left:200px;top:5px;width:20px;height:20px",
        Tree::new(),
    );
    let css = "width:100px;height:100px;overflow:hidden;opacity:0.5";
    pages.page("55", css, far, &["M 0,0 100x100", "X 200,5 20x20"]);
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
    pages.page(
        "9",
        &filled(2),
        div("C", "", content),
        &[
            "M 0,0 400x100",
            "C 200,0 200x100 | 0,0 200x100 | 200,0 200x100",
            "I 0,0 200x40",
            "J 100,0 100x40 | 0,0 100x40 | 100,0 100x40",
            "blocks x 0 y 0 20; x 100 y 0 20",
            "blocks x 0 y 40 60 80; x 200 y 0 20 40 60 80",
        ],
    );
    let paragraph = [
        text("1\n1\n"),
        inline_block("A", "position:relative"),
        text("\n1"),
    ];
    let content = [inner(div("P", "", paragraph.concat())), blocks(8)].concat();
    pages.page(
        "34",
        &filled(2),
        div("C", CLIPS, content),
        &[
            "M 0,0 400x100",
            "C 200,0 200x100 | 0,0 200x100 | 200,0 200x100",
            "I 0,0 200x40",
            "P 100,0 100x40 | 0,0 100x40 | 100,0 100x40",
            "lines x 0 y 0 20; x 100 y 20",
            "A 100,0 20x20",
            "blocks x 0 y 40 60 80; x 200 y 0 20 40 60 80",
        ],
    );
    // `#11-resumed-flex-grid-table-one-row-per-fragment`.
    for (page, c, f) in [("50", CLIPS, ""), ("54", "", TURNED)] {
        let css = format!("display:flex;flex-direction:column;{f}");
        let content = div("C", c, div("F", &css, blocks(10)));
        pages.page(page, &filled(2), content, &["M 0,0 400x100", "C 1000,0 200x200 | 0,0 200x100 | 200,0 200x120 | 400,0 200x140 | 600,0 200x160 | 800,0 200x180 | 1000,0 200x200", "F 1000,0 200x200", "blocks x 1000 y 0 20 40 60 80 100 120 140 160 180"]);
    }

    let shadow = |content: Tree| node(Kind::Shadow, "", "", content);
    let slot = |css: &str, content: Tree| node(Kind::Element("slot"), "S", css, content);
    let slotted = || div("A", "position:relative;height:20px", Tree::new());
    let tree = shadow(div("W", "opacity:0.5", slot("", Tree::new())));
    let content = [tree, slotted(), blocks(9)].concat();
    pages.page(
        "33",
        &filled(2),
        div("C", TURNED, content),
        &[
            "M 0,0 400x100",
            "C 200,0 200x100 | 0,0 200x100 | 200,0 200x100",
            "W 200,0 200x100 | 0,0 200x100 | 200,0 200x100",
            "S no box",
            "A 0,0 200x20",
            "blocks x 0 y 20 40 60 80; x 200 y 0 20 40 60 80",
        ],
    );
    let tree = shadow(slot("display:block", [slotted(), blocks(9)].concat()));
    pages.page(
        "43",
        &filled(2),
        div("C", TURNED, tree),
        &[
            "M 0,0 400x100",
            "C 200,0 200x100 | 0,0 200x100 | 200,0 200x100",
            "S 200,0 200x100 | 0,0 200x100 | 200,0 200x100",
            "A 0,0 200x20",
            "blocks x 0 y 20 40 60 80; x 200 y 0 20 40 60 80",
        ],
    );
    pages.done();
}

#[test]
fn lines_in_a_broken_paragraph() {
    let mut pages = Differences::default();
    let nested = |css: &str| div("C", css, div("P", "", lines(10)));
    pages.page(
        "12",
        &filled(2),
        nested(""),
        &[
            "M 0,0 400x100",
            "C 200,0 200x100 | 0,0 200x100 | 200,0 200x100",
            "P 200,0 200x100 | 0,0 200x100 | 200,0 200x100",
            "lines x 0 y 0 20 40 60 80; x 200 y 0 20 40 60 80",
        ],
    );
    pages.page(
        "17",
        &filled(2),
        nested("position:relative;left:7px"),
        &[
            "M 0,0 400x100",
            "C 207,0 200x100 | 7,0 200x100 | 207,0 200x100",
            "P 207,0 200x100 | 7,0 200x100 | 207,0 200x100",
            "lines x 7 y 0 20 40 60 80; x 207 y 0 20 40 60 80",
        ],
    );
    // The parts count the margins that collapse through them, and again after the break:
    // `#11-margin-collapsing-double-counts-and-white-space`.
    let paragraph = div("P", "margin-top:10px", lines(8));
    let content = div("C", "", div("W", "margin-top:5px", paragraph));
    pages.page(
        "16",
        &filled(2),
        content,
        &[
            "M 0,0 400x100",
            "C 200,0 200x75 | 0,5 200x110 | 200,0 200x75",
            "W 200,5 200x70 | 0,10 200x110 | 200,5 200x70",
            "P 200,15 200x60 | 0,10 200x100 | 200,15 200x60",
            "lines x 0 y 10 30 50 70 90; x 200 y 15 35 55",
        ],
    );

    let p = |css: &str, content: Tree| div("P", css, content);
    pages.page(
        "15",
        &filled(2),
        p(TURNED, lines(10)),
        &[
            "M 0,0 400x100",
            "P 200,0 200x100 | 0,0 200x100 | 200,0 200x100",
            "lines x 0 y 0 20 40 60 80; x 200 y 0 20 40 60 80",
        ],
    );
    for (page, css) in [("46", "display:list-item"), ("51", "")] {
        // The point is beside the first line, in `P`.
        let points = [(100.0, 10.0)];
        pages.page_hit(
            &format!("{page} {css}"),
            &filled(2),
            p(css, lines(8)),
            &points,
            &[
                "M 0,0 400x100",
                "P 200,0 200x60 | 0,0 200x100 | 200,0 200x60",
                "lines x 0 y 0 20 40 60 80; x 200 y 0 20 40",
                "hit 100,10: P",
            ],
        );
    }
    let css = "transform:rotateY(180deg);backface-visibility:hidden";
    let points = [(100.0, 50.0), (300.0, 50.0)];
    pages.page_hit(
        "48",
        &filled(2),
        p(css, lines(10)),
        &points,
        &[
            "M 0,0 400x100",
            "P 200,0 200x100 | 0,0 200x100 | 200,0 200x100",
            "lines x 0 y 0 20 40 60 80; x 200 y 0 20 40 60 80",
            "hit 100,50: M",
            "hit 300,50: M",
        ],
    );
    for (page, css) in [("25", "transform:translateY(10px)"), ("26", CLIPS)] {
        let word = [text(&"1".repeat(25)), text("\n"), lines(9)].concat();
        pages.page(
            page,
            &filled(2),
            p(css, word),
            &[
                "M 0,0 400x100",
                "P 200,0 200x100 | 0,0 200x100 | 200,0 200x100",
                "lines x 0 y 0 20 40 60 80; x 200 y 0 20 40 60 80",
            ],
        );
    }
    pages.done();
}

#[test]
#[allow(clippy::too_many_lines)] // a flat table of pages
fn inline_boxes_in_a_broken_paragraph() {
    let mut pages = Differences::default();
    let p = |css: &str, content: Tree| div("P", css, content);
    let first = "position:relative;left:200px;z-index:1";
    let content = [inline_block("A", first), lines(10)].concat();
    pages.page(
        "28",
        &filled(2),
        p("transform:translateX(0)", content),
        &[
            "M 0,0 400x100",
            "P 200,0 200x100 | 0,0 200x100 | 200,0 200x100",
            "A 200,0 20x20",
            "lines x 20 y 0; x 0 y 20 40 60 80; x 200 y 0 20 40 60 80",
        ],
    );
    let points = [(190.0, 90.0), (390.0, 90.0), (590.0, 90.0)];
    let content = [inline_block("A", ""), lines(10)].concat();
    pages.page_hit(
        "32",
        &filled(2),
        p(TURNED, content),
        &points,
        &[
            "M 0,0 400x100",
            "P 200,0 200x100 | 0,0 200x100 | 200,0 200x100",
            "A 0,0 20x20, lines x 0 y 0 20 40 60 80; x 200 y 0 20 40 60 80",
            "hit 190,90: A",
            "hit 390,90: P",
            "hit 590,90: outside",
        ],
    );
    let content = [span("A", "", text("11")), text("\n"), lines(9)].concat();
    pages.page_hit(
        "32, inline",
        &filled(2),
        p(TURNED, content),
        &points,
        &[
            "M 0,0 400x100",
            "P 200,0 200x100 | 0,0 200x100 | 200,0 200x100",
            "A 0,0 20x20, lines x 0 y 0 20 40 60 80; x 200 y 0 20 40 60 80",
            "hit 190,90: A",
            "hit 390,90: P",
            "hit 590,90: outside",
        ],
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
        &[
            "M 0,0 400x100",
            "P 200,0 200x100 | 0,0 200x100 | 200,0 200x100",
            "S 0,0 10x100, lines x 0 y 0 20 40 60 80; x 200 y 0 20 40 60 80",
            "A 200,20 20x20",
            "Q 200,20 20x20",
        ],
    );
    let content = [
        span("S", "position:relative;background:red", text("1")),
        text("\n"),
        lines(9),
    ];
    pages.page(
        "38",
        &filled(2),
        p(CLIPS, content.concat()),
        &[
            "M 0,0 400x100",
            "P 200,0 200x100 | 0,0 200x100 | 200,0 200x100",
            "S 0,0 10x20",
            "lines x 0 y 0",
            "lines x 0 y 20 40 60 80; x 200 y 0 20 40 60 80",
        ],
    );
    let css = "overflow:hidden;opacity:0.5";
    let word = || div("D", "position:relative;background:red", text("123"));
    let content = [span("S", "", word()), text("\n"), lines(7)].concat();
    pages.page(
        "52",
        &filled(2),
        p(css, content),
        &[
            "M 0,0 400x100",
            "P 200,0 200x60 | 0,0 200x100 | 200,0 200x60",
            "S no box, lines x 0 y 20 40 60 80; x 200 y 0 20 40",
            "D 0,0 30x20",
            "lines x 0 y 0",
        ],
    );
    let content = [lines(6), text("\n"), word(), text("\n1")].concat();
    pages.page(
        "53",
        &filled(2),
        p(css, span("S", "", content)),
        &[
            "M 0,0 400x100",
            "P 200,0 200x60 | 0,0 200x100 | 200,0 200x60",
            "S 0,0 10x100, lines x 0 y 0 20 40 60 80; x 200 y 0 40",
            "D 200,20 30x20",
            "lines x 200 y 20",
        ],
    );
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
    pages.page(
        "8",
        &filled(2),
        c("", content),
        &[
            "M 0,0 400x100",
            "C 200,0 200x100 | 0,0 200x100 | 200,0 200x100",
            "blocks x 0 y 0 80; x 200 y 0 20 40 60 80",
            "P 0,60 200x20",
            "A 0,60 20x20, lines x 0 y 60",
        ],
    );
    let content = [head(), lines(8)].concat();
    pages.page_hit(
        "37",
        &filled(2),
        c(CLIPS, content),
        &[(100.0, 10.0)],
        &[
            "M 0,0 400x100",
            "C 200,0 200x100 | 0,0 200x100 | 200,0 200x100",
            "B 0,0 200x40",
            "lines x 0 y 40 60 80; x 200 y 0 20 40 60 80",
            "hit 100,10: B",
        ],
    );
    let content = [head(), lines(13)].concat();
    pages.page(
        "40",
        &filled(3),
        c(TURNED, content),
        &[
            "M 0,0 600x100",
            "C 400,0 200x100 | 0,0 200x100 | 200,0 200x100 | 400,0 200x100",
            "B 0,0 200x40",
            "lines x 0 y 40 60 80; x 200 y 0 20 40 60 80; x 400 y 0 20 40 60 80",
        ],
    );
    let inner = inline_block("A", "position:relative");
    let content = [span("S", "", inner), blocks(9)].concat();
    pages.page(
        "41",
        &filled(2),
        c(IN_FRONT, content),
        &[
            "M 0,0 400x100",
            "C 200,0 200x100 | 0,0 200x100 | 200,0 200x100",
            "S no box",
            "A 0,0 20x20",
            "blocks x 0 y 20 40 60 80; x 200 y 0 20 40 60 80",
        ],
    );
    let image = node(Kind::Image, "I", "", Tree::new());
    let content = [node(Kind::Element("a"), "A", "", image), blocks(9)].concat();
    let points = [(190.0, 90.0), (390.0, 90.0)];
    pages.page_hit(
        "42",
        &filled(2),
        c(TURNED, content),
        &points,
        &[
            "M 0,0 400x100",
            "C 200,0 200x100 | 0,0 200x100 | 200,0 200x100",
            "A no box, lines x 0 y 0",
            "I 0,0 20x20",
            "blocks x 0 y 20 40 60 80; x 200 y 0 20 40 60 80",
            "hit 190,90: I",
            "hit 390,90: child 6",
        ],
    );
    let first = inline_block("A", "position:relative");
    let content = [first, blocks(1), lines(8)].concat();
    pages.page(
        "44",
        &filled(2),
        c(IN_FRONT, content),
        &[
            "M 0,0 400x100",
            "C 200,0 200x100 | 0,0 200x100 | 200,0 200x100",
            "A 0,0 20x20",
            "blocks x 0 y 20",
            "lines x 0 y 40 60 80; x 200 y 0 20 40 60 80",
        ],
    );
    pages.done();
}
