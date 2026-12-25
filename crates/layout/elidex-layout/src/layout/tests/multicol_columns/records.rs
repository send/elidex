//! What layout records about columns: whose they are and what lies in which, and what
//! `column_of` makes of it.

use super::atomics::run;
use super::*;
use elidex_ecs::InColumn;
use elidex_layout_block::positioned::{column_of, containing_box_of, ColumnPart};
use ColumnPart::Node as At;

fn laid_out(css: &str, content: Tree) -> Page {
    let mut page = Page::new(&div("M", css, content));
    page.lay_out();
    page
}

/// `A` in line 2 and `B` in line 7 of ten.
fn two(css: &str) -> Tree {
    run(
        10,
        vec![(2, inline_block("A", css)), (7, inline_block("B", css))],
    )
}

impl Page {
    fn records<const N: usize>(&self, names: [&str; N]) -> [Option<u32>; N] {
        let world = self.dom.world();
        names.map(|name| {
            world
                .get::<&InColumn>(self.named(name))
                .ok()
                .map(|column| column.0)
        })
    }

    fn record(&mut self, name: &str, column: Option<u32>) {
        let entity = self.named(name);
        let world = self.dom.world_mut();
        let _ = world.remove_one::<InColumn>(entity);
        if let Some(column) = column {
            world.insert_one(entity, InColumn(column)).unwrap();
        }
    }

    fn label(&self, entity: Entity) -> &str {
        let entry = self.entries.iter().find(|entry| entry.entity == entity);
        &entry.unwrap().label
    }

    /// The box that `column_of` names for this part, and the column.
    fn place(&self, part: ColumnPart, container: &str) -> String {
        column_of(&self.dom, part, self.named(container)).map_or("none".into(), |place| {
            format!("{} {}", self.label(place.block), place.column)
        })
    }

    fn places<const N: usize>(&self, names: [&str; N]) -> [String; N] {
        names.map(|name| self.place(At(self.named(name)), "M"))
    }

    fn containing_block(&self, name: &str) -> &str {
        let block = containing_box_of(&self.dom, self.named(name));
        block.map_or("viewport", |block| self.label(block))
    }

    /// The columns of the box, and the container that made its fragments.
    fn fragments(&self, name: &str) -> Vec<(u32, &str)> {
        let nodes = self.dom.fragment_tree().fragments_for(self.named(name));
        nodes
            .map(|node| (node.fragmentainer, self.label(node.container)))
            .collect()
    }
}

#[test]
fn an_atomic_has_the_column_of_its_line() {
    let paragraph = |css: &str, content| div("P", css, content);
    let in_columns = [Some(0), Some(1)];
    let relative = "position:relative;left:7px";
    let vertical = "columns:2;column-gap:0;column-fill:auto;width:100px;height:400px;\
                    writing-mode:vertical-lr";
    let inner = "columns:2;column-gap:0;column-fill:auto;height:60px;break-inside:avoid";
    let six = run(
        6,
        vec![(2, inline_block("A", "")), (5, inline_block("B", ""))],
    );
    let widows = run(
        6,
        vec![(1, inline_block("A", "")), (5, inline_block("B", ""))],
    );
    let cases = [
        ("static", filled(2), paragraph("", two("")), in_columns),
        (
            "relative",
            filled(2),
            paragraph("", two(relative)),
            in_columns,
        ),
        ("balanced", balanced(2), paragraph("", two("")), in_columns),
        (
            "vertical",
            vertical.into(),
            paragraph("", two("")),
            in_columns,
        ),
        (
            "in a span",
            filled(2),
            paragraph("", span("S", "", two(""))),
            in_columns,
        ),
        (
            "moved by widows",
            filled(2),
            paragraph("orphans:2;widows:2", widows),
            in_columns,
        ),
        (
            "blocks after the text",
            filled(3),
            paragraph("", [two(""), blocks(3)].concat()),
            in_columns,
        ),
        (
            // Its lines are in no flow, so no flow names the atomics.
            "in a relative span with a block",
            filled(2),
            paragraph(
                "",
                span("S", relative, [two(""), block("height:0")].concat()),
            ),
            in_columns,
        ),
        (
            "in a multicol that was put off",
            filled(2),
            [block("height:60px"), div("I", inner, paragraph("", six))].concat(),
            in_columns,
        ),
        (
            "whole",
            columns(2, "column-fill:auto;height:400px"),
            paragraph("", two("")),
            [None; 2],
        ),
        (
            "below a child",
            filled(2),
            div("C", "", paragraph("", two(""))),
            in_columns,
        ),
        ("in the container", filled(2), two(""), [None; 2]),
    ];
    for (name, css, content, want) in cases {
        assert_eq!(laid_out(&css, content).records(["A", "B"]), want, "{name}");
    }
}

#[test]
fn an_old_record_goes() {
    let mut page = laid_out(&filled(2), div("P", "", two("")));
    assert_eq!(page.records(["A", "B"]), [Some(0), Some(1)]);
    // The text of a run that broke is read without a layout.
    let paragraph = page.named("P");
    let children = page.dom.composed_children(paragraph);
    let read = elidex_layout_block::inline::rendered_text::rendered_inline_items(
        &page.dom,
        paragraph,
        &children,
        |_| true,
    );
    assert_eq!(read.len(), 5);
    assert_eq!(page.records(["A", "B"]), [Some(0), Some(1)]);

    page.restyle("M", &columns(2, "column-fill:auto;height:400px"));
    page.lay_out();
    assert_eq!(page.records(["A", "B"]), [None, None], "the run is whole");

    page.restyle("M", &filled(2));
    page.lay_out();
    assert_eq!(page.records(["A", "B"]), [Some(0), Some(1)]);
    page.record("A", Some(9));
    page.restyle("A", "display:block;height:20px");
    page.lay_out();
    assert_eq!(page.fragments("P").len(), 3);
    assert_eq!(page.records(["A", "B"]), [Some(0), Some(1)], "A is a block");
}

/// Every box that a run takes as an atomic or an inline box, wherever it is in the run, and a
/// block beside the run. Of a whole run only the child of `C` has a record.
#[test]
fn an_old_record_goes_from_each_kind_of_box() {
    let names = ["S", "E", "T", "U", "X", "K", "L", "A", "D", "Y"];
    let deep = [
        div("X", "", [text("1"), span("K", "", text("1"))].concat()),
        div("L", "float:left", text("1")),
        inline_block("A", ""),
        span("D", "display:contents", text("1")),
    ];
    let inline = [
        text("1"),
        span("E", "", Tree::new()),
        // White space that collapses.
        span("T", "white-space:normal", text(" ")),
        span("U", "position:relative", deep.concat()),
    ];
    let content = [
        span("S", "", inline.concat()),
        div("Y", "height:20px", Tree::new()),
        blocks(9),
    ];
    let mut page = laid_out(&filled(2), div("C", "", content.concat()));
    assert_eq!(page.fragments("C").len(), 3);
    for name in names {
        page.record(name, Some(9));
    }
    page.lay_out();
    let mut want = [None; 10];
    (want[0], want[9]) = (Some(0), Some(0));
    assert_eq!(page.records(names), want);
}

#[test]
fn a_run_has_a_fragment_for_each_of_its_columns() {
    // The relative `span` has a flow of its own.
    let own_flow = span("S", "position:relative", text("1\n1\n1"));
    let content = [text("1\n1\n1\n1\n1\n1\n"), own_flow].concat();
    let parts = |page: &Page| -> Vec<Vec<(Option<u32>, usize)>> {
        let mut out = Vec::new();
        for entry in &page.entries {
            if let Ok(flow) = page.dom.world().get::<&InlineFlow>(entry.entity) {
                let parts = flow.fragments.iter();
                out.push(parts.map(|part| (part.column, part.lines.len())).collect());
            }
        }
        out
    };
    let mut page = laid_out(&filled(2), div("P", "", content));
    assert_eq!(
        parts(&page),
        [vec![(Some(0), 5), (Some(1), 1)], vec![(Some(1), 3)]]
    );
    page.restyle("M", "");
    page.lay_out();
    assert_eq!(parts(&page), [[(None, 6)], [(None, 3)]]);
}

#[test]
fn a_fragment_names_the_container_that_made_it() {
    let inner = "columns:2;column-gap:0;column-fill:auto;height:60px;break-inside:avoid";
    let inner = div("I", inner, div("P", "", lines(6)));
    // The inner container is laid out in both columns of the outer one.
    let content = [div("C", "", blocks(8)), inner].concat();
    let mut page = laid_out(&filled(2), content);
    assert_eq!(page.fragments("C"), [(0, "M"), (1, "M")]);
    assert_eq!(page.fragments("P"), [(0, "I"), (1, "I")]);
    page.restyle("C", "display:none");
    page.lay_out();
    assert_eq!(page.fragments("C"), []);
    assert_eq!(page.fragments("P"), [(0, "I"), (1, "I")]);
}

#[test]
fn the_box_that_contains_an_absolute_or_fixed_box() {
    let absolute = |name| div(name, "position:absolute;width:10px", Tree::new());
    let fixed = |name| div(name, "position:fixed;width:10px", Tree::new());
    let relative = div(
        "Q",
        "position:relative",
        [fixed("Z"), absolute("C")].concat(),
    );
    let slot = node(Kind::Element("slot"), "", "", Tree::new());
    let shadow = node(Kind::Shadow, "", "", div("S", "position:relative", slot));
    let content = [
        // A relative inline box contains nothing here.
        span("I", "position:relative", absolute("A")),
        fixed("F"),
        div(
            "T",
            "transform:translateX(0)",
            [fixed("G"), absolute("B"), relative].concat(),
        ),
        // Layout does not place this one: the input of a float has no viewport.
        div("L", "float:left;position:relative", fixed("N")),
        div("D", "display:grid;position:relative", absolute("E")),
        div("H", "", [shadow, absolute("Y")].concat()),
    ];
    let tree = [
        div("R", "position:relative", content.concat()),
        absolute("X"),
    ]
    .concat();
    let mut page = Page::new(&tree);
    page.lay_out();
    for (name, want) in [
        ("A", "R"),
        ("F", "viewport"),
        ("G", "T"),
        ("B", "T"),
        // `Q` is not transformed. Layout places `Z` against the viewport:
        // #11-fixed-box-in-positioned-box-ignores-outer-transform.
        ("Z", "T"),
        ("C", "Q"),
        ("N", "viewport"),
        ("E", "D"),
        // Not `S`, which is around it in the flat tree.
        ("Y", "R"),
        ("X", "viewport"),
    ] {
        assert_eq!(page.containing_block(name), want, "{name}");
    }
    page.restyle("R", "");
    page.lay_out();
    assert_eq!(page.containing_block("A"), "viewport");
}

#[test]
fn the_column_of_a_part_in_a_run() {
    let mut page = laid_out(
        &filled(2),
        div("P", "", span("S", "", two("position:relative"))),
    );
    let text = page
        .entries
        .iter()
        .find(|entry| matches!(entry.part, Part::Text));
    let text = text.unwrap().entity;
    // The flow is on the first child of `P`.
    let flow = page
        .dom
        .world()
        .get::<&InlineFlow>(page.named("S"))
        .unwrap()
        .fragments
        .clone();
    let lines = flow.iter().map(|part| ColumnPart::Line(text, part.column));
    let lines: Vec<_> = lines.map(|line| page.place(line, "M")).collect();
    assert_eq!(lines, ["P 0", "P 1"]);
    // The box of the `span` begins in the first column.
    assert_eq!(page.records(["A", "B", "S"]), [Some(0), Some(1), Some(0)]);
    assert_eq!(page.places(["A", "B", "S"]), ["P 0", "P 1", "P 0"]);
    assert_eq!(page.place(At(text), "M"), "P 0");
    assert_eq!(page.places(["P", "M"]), ["none", "none"]);

    // Without a record it is in the last fragment, and so is the text in it.
    page.record("S", None);
    assert_eq!(page.places(["A", "B", "S"]), ["P 0", "P 1", "P 1"]);
    assert_eq!(page.place(At(text), "M"), "P 1");
    page.record("S", Some(0));
    // What has no record of its own is in the column of the `span`, the child of `P`.
    page.record("B", None);
    assert_eq!(page.places(["B"]), ["P 0"]);
    assert_eq!(page.place(ColumnPart::Line(text, None), "M"), "P 0");
    // `P` has no such fragment.
    page.record("B", Some(9));
    assert_eq!(page.places(["B"]), ["P 1"]);
    // What is in `S` can be in other columns than `S`.
    page.record("A", Some(1));
    let answers = ["A", "B", "S"].map(|name| {
        let place = column_of(&page.dom, At(page.named(name)), page.named("M")).unwrap();
        (place.column, place.is_open)
    });
    assert_eq!(answers, [(1, false), (1, false), (0, true)]);

    // What is in an atomic is in its column, also an absolute box that it contains.
    let mut atomic = inline_block("A", "position:relative");
    let absolute = div("X", "position:absolute", div("K", "", Tree::new()));
    atomic[0].children = [div("Y", "height:5px", Tree::new()), absolute].concat();
    let page = laid_out(&filled(2), div("P", "", run(10, vec![(2, atomic)])));
    assert_eq!(page.places(["A", "Y", "X", "K"]), ["P 0"; 4]);
}

/// A text has no box, so the column of a whole run that begins with one is on its lines.
#[test]
fn a_whole_run_that_begins_with_a_text_has_its_column() {
    let content = [
        text("1"),
        blocks(4),
        span("D", "display:contents", text("1")),
        blocks(4),
        text("1"),
        span("S", "", text("1")),
    ];
    let mut page = laid_out(&filled(2), div("C", "", content.concat()));
    let of_runs = |page: &Page| -> Vec<Option<u32>> {
        let world = page.dom.world();
        let texts = page.entries.iter().filter_map(|entry| {
            assert!(
                !matches!(entry.part, Part::Text) || world.get::<&InColumn>(entry.entity).is_err()
            );
            world.get::<&InlineFlow>(entry.entity).ok()
        });
        texts.map(|flow| flow.fragments[0].column).collect()
    };
    assert_eq!(page.fragments("C").len(), 3);
    assert_eq!(of_runs(&page), [Some(0), Some(1), Some(2)]);
    // Not the first node of its run, so it has a record.
    assert_eq!(page.records(["S", "D"]), [Some(2), None]);
    page.restyle("M", "");
    page.lay_out();
    assert_eq!(of_runs(&page), [None; 3]);
}

/// The lines of a run that begins with an atomic are not all in the column of that one.
#[test]
fn the_column_of_a_line_after_an_atomic() {
    let content = [inline_block("A", ""), lines(10)].concat();
    let page = laid_out(&filled(2), div("P", "", content));
    let line = |column| page.place(ColumnPart::Line(page.named("A"), column), "M");
    assert_eq!([Some(0), Some(1)].map(line), ["P 0", "P 1"]);
    assert_eq!(page.places(["A"]), ["P 0"]);
}

#[test]
fn the_column_of_a_part_in_a_block() {
    let inner = "columns:2;column-gap:0;column-fill:auto;height:40px";
    let contents = div(
        "D",
        "display:contents",
        div("X", "", div("Y", "height:20px", vec![])),
    );
    let atomic = run(4, vec![(3, inline_block("J", ""))]);
    let inner = div("I", inner, div("Q", "", atomic));
    let content = [contents, inner, blocks(7)].concat();
    let mut page = laid_out(&filled(2), div("C", "", content));
    assert_eq!(page.places(["X", "Y", "I", "J"]), ["C 0"; 4]);
    assert_eq!(page.records(["X", "Y", "I"]), [Some(0), None, Some(0)]);
    page.record("X", None);
    page.record("I", None);
    assert_eq!(page.places(["X", "Y", "I", "J"]), ["C 1"; 4]);
    // The child of `C` answers, whatever is further in; `D` is no box.
    page.record("X", Some(0));
    page.record("Y", Some(1));
    page.record("D", Some(1));
    assert_eq!(page.places(["X", "Y"]), ["C 0"; 2]);
    // The record of the atomic is a column of the inner container.
    page.record("I", Some(0));
    assert_eq!(page.records(["J"]), [Some(1)]);
    assert_eq!(page.places(["J"]), ["C 0"]);
    assert_eq!(page.place(At(page.named("J")), "I"), "Q 1");
    page.record("X", Some(9));
    assert_eq!(page.places(["X"]), ["C 1"]);

    // The items of a flex container go by the block container around it.
    let flex = "display:flex;flex-direction:column";
    let item = [div("X", "height:20px", Tree::new()), blocks(9)].concat();
    let mut page = laid_out(&filled(2), div("C", "", div("F", flex, item.clone())));
    assert_eq!(page.places(["X"]), ["C 5"]);
    page.record("F", Some(2));
    assert_eq!(page.places(["X"]), ["C 2"]);
    let page = laid_out(&filled(2), div("F", flex, item));
    assert!(!page.fragments("F").is_empty());
    assert_eq!(page.places(["X"]), ["none"]);
}

#[test]
fn the_column_of_an_absolute_or_fixed_box() {
    let absolute = div(
        "X",
        "position:absolute",
        div("Y", "height:5px", Tree::new()),
    );
    let fixed = div("F", "position:fixed;left:0", Tree::new());
    let content = [absolute, fixed, blocks(10)].concat();
    let mut page = laid_out(&filled(2), div("C", "position:relative", content));
    // Not the column of its place among the children.
    page.record("X", Some(0));
    page.record("F", Some(0));
    assert_eq!(page.places(["X", "Y", "F"]), ["C 1", "C 1", "none"]);
}

/// The children of a broken box, by the index at which each column begins.
#[test]
fn a_child_of_a_broken_block_has_its_column() {
    let named = |name| div(name, "height:20px", Tree::new());
    let inner = [named("A"), blocks(4), named("B")].concat();
    let content = [named("X"), div("W", "", inner), named("Y")].concat();
    let page = laid_out(&filled(2), div("C", "", content));
    assert_eq!(
        page.records(["X", "A", "B", "Y"]),
        [Some(0), Some(0), Some(1), Some(1)]
    );
    assert_eq!(page.fragments("W"), [(0, "M"), (1, "M")]);
    assert_eq!(page.fragments("C"), [(0, "M"), (1, "M")]);
}

/// More columns than there can be: the last ten blocks were laid out in columns 500 to 504 first.
#[test]
fn a_child_past_the_last_column_has_the_last_column() {
    let columns = |height: u32| columns(2, &format!("column-fill:auto;height:{height}px"));
    let content = [
        blocks(1000),
        div("X", "height:20px", Tree::new()),
        blocks(9),
    ]
    .concat();
    let mut page = laid_out(&columns(40), div("C", "", content));
    assert_eq!(page.records(["X"]), [Some(500)]);
    page.restyle("M", &columns(20));
    page.lay_out();
    assert_eq!(page.records(["X"]), [Some(999)]);
}

/// A box that is broken in one layout and whole in the next has no fragment of the first.
#[test]
fn old_fragments_below_the_first_level_go() {
    let content = div("C", "", div("W", "", blocks(10)));
    let mut page = laid_out(&filled(2), content);
    assert_eq!(page.fragments("W"), [(0, "M"), (1, "M")]);
    page.restyle("M", &columns(2, "column-fill:auto;height:400px"));
    page.lay_out();
    assert_eq!(page.fragments("W"), []);
}
