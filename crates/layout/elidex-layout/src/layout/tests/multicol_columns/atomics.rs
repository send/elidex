//! The atomic inlines of a run that breaks between columns: the box of each, the box of its
//! child, and where the line it is on puts it.

use super::*;

/// An inline-block, 20px wide and high, with a block in it, 5px from its start.
fn atomic(name: &'static str, css: &str) -> Tree {
    let mut tree = inline_block(name, css);
    tree[0].children = block("width:10px;height:10px;margin-left:5px");
    tree
}

/// Text of this many lines, with one digit in each. The listed lines, counted from 1, have
/// this content after the digit, and then one more digit.
pub(super) fn run(count: usize, inserts: Vec<(usize, Tree)>) -> Tree {
    let mut tree = Tree::new();
    let mut before = String::new();
    let mut inserts = inserts.into_iter().peekable();
    for line in 1..=count {
        before.push('1');
        if let Some((_, content)) = inserts.next_if(|insert| insert.0 == line) {
            tree.extend(text(&before));
            tree.extend(content);
            before = "1".into();
        }
        before.push('\n');
    }
    tree.extend(text(before.trim_end()));
    tree
}

impl Page {
    /// The boxes of an atomic and of its child, and where the parts of its line start along
    /// the inline axis of the text. A relative or sticky atomic is no part of the line: it leaves a gap.
    fn atomic(&self, name: &str) -> String {
        let entity = self.named(name);
        let parent = self.dom.get_parent(entity).unwrap();
        let vertical = elidex_layout_block::try_get_style(&self.dom, parent)
            .is_some_and(|style| !style.writing_mode.is_horizontal());
        let child = self.dom.composed_children(entity)[0];
        let origin = get_layout(&self.dom, entity).content.origin;
        let (inline, across) = if vertical {
            (origin.y, origin.x)
        } else {
            (origin.x, origin.y)
        };
        // No page here has a column that is not at a multiple of 100px.
        let column = |start: f32| (start / 100.0).floor();
        let mut starts = Vec::new();
        for entry in &self.entries {
            if let Ok(flow) = self.dom.world().get::<&InlineFlow>(entry.entity) {
                let lines = flow.fragments.iter().flat_map(|part| &part.lines);
                let runs = lines
                    .filter(|line| number(line.block_start) == number(across))
                    .flat_map(|line| &line.runs)
                    .map(elidex_ecs::InlineFlowRun::inline_start);
                starts.extend(runs.filter(|&start| column(start) == column(inline)));
            }
        }
        starts.sort_by(f32::total_cmp);
        let starts: Vec<_> = starts.into_iter().map(number).collect();
        format!(
            "{name} {}, child {}, line {starts:?}",
            self.boxes(entity),
            self.boxes(child)
        )
    }
}

impl Differences {
    /// The atomics that `want` begins with the names of.
    fn atomics(&mut self, page: &str, css: &str, content: Tree, want: &[&str]) {
        let mut laid_out = Page::new(&div("M", css, content));
        laid_out.lay_out();
        let got: Vec<_> = want
            .iter()
            .map(|want| laid_out.atomic(&want[..1]))
            .collect();
        self.check(page, &got, want);
    }
}

fn paragraph(css: &str, content: Tree) -> Tree {
    div("P", css, content)
}

const FIRST: &str = "A 10,20 20x20, child 15,20 10x10, line [0.0, 10.0, 30.0]";
const SECOND: &str = "B 210,20 20x20, child 215,20 10x10, line [200.0, 210.0, 230.0]";

/// `A` in line 2 and `B` in line 7, which is the second line of the second column.
fn two(css: &str) -> Vec<(usize, Tree)> {
    vec![(2, atomic("A", css)), (7, atomic("B", css))]
}

#[test]
fn atomics_in_each_column() {
    let mut pages = Differences::default();
    let mut three = two("");
    three.push((12, atomic("D", "")));
    pages.atomics(
        "three columns",
        &filled(3),
        paragraph("", run(15, three)),
        &[
            FIRST,
            SECOND,
            "D 410,20 20x20, child 415,20 10x10, line [400.0, 410.0, 430.0]",
        ],
    );
    pages.atomics(
        "balanced",
        &balanced(2),
        paragraph("", run(8, vec![(2, atomic("A", "")), (6, atomic("B", ""))])),
        &[FIRST, SECOND],
    );
    // The text ends in the second column, and the third has only blocks.
    pages.atomics(
        "blocks after the text",
        &filled(3),
        div("C", "", [run(7, two("")), blocks(6)].concat()),
        &[FIRST, SECOND],
    );
    pages.atomics(
        "vertical",
        "columns:2;column-gap:0;column-fill:auto;width:100px;height:400px;\
         writing-mode:vertical-lr",
        paragraph("", run(10, two(""))),
        &[
            "A 20,20 20x20, child 25,20 10x10, line [0.0, 20.0, 40.0]",
            "B 20,220 20x20, child 25,220 10x10, line [200.0, 220.0, 240.0]",
        ],
    );
    pages.done();
}

#[test]
fn atomics_beside_the_break() {
    let mut pages = Differences::default();
    // Two on each line and nothing else, so `D` is the last item before the break and `E`
    // the first after it.
    let names = ["A", "", "", "", "", "", "", "", "B", "D", "E", "F", "", ""];
    let content = names.map(|name| atomic(name, "width:90px"));
    pages.atomics(
        "only atomics",
        &filled(2),
        paragraph("white-space:normal", content.concat()),
        &[
            "A 0,0 90x20, child 5,0 10x10, line [0.0, 90.0]",
            "B 0,80 90x20, child 5,80 10x10, line [0.0, 90.0]",
            "D 90,80 90x20, child 95,80 10x10, line [0.0, 90.0]",
            "E 200,0 90x20, child 205,0 10x10, line [200.0, 290.0]",
            "F 290,0 90x20, child 295,0 10x10, line [200.0, 290.0]",
        ],
    );
    // Line 5 has room in the first column, but line 6 may not be alone in the second.
    pages.atomics(
        "moved by widows",
        &filled(2),
        paragraph("orphans:2;widows:2", run(6, vec![(5, atomic("A", ""))])),
        &["A 210,0 20x20, child 215,0 10x10, line [200.0, 210.0, 230.0]"],
    );
    pages.done();
}

#[test]
fn positioned_atomics_and_atomics_in_a_span() {
    let mut pages = Differences::default();
    pages.atomics(
        "relative",
        &filled(2),
        paragraph("", run(10, two("position:relative;left:7px"))),
        &[
            "A 17,20 20x20, child 22,20 10x10, line [0.0, 30.0]",
            "B 217,20 20x20, child 222,20 10x10, line [200.0, 230.0]",
        ],
    );
    pages.atomics(
        "sticky",
        &filled(2),
        paragraph("", run(10, two("position:sticky;left:0"))),
        &[
            "A 10,20 20x20, child 15,20 10x10, line [0.0, 30.0]",
            "B 210,20 20x20, child 215,20 10x10, line [200.0, 230.0]",
        ],
    );
    for (page, css) in [
        ("in a span", ""),
        ("in a relative span", "position:relative;left:7px"),
    ] {
        let mut inserts = two("");
        for (_, content) in &mut inserts {
            *content = span("S", css, std::mem::take(content));
        }
        let content = paragraph("", run(10, inserts));
        pages.atomics(page, &filled(2), content, &[FIRST, SECOND]);
    }
    pages.done();
}

/// The inner container does not fit below the block, so it is laid out in both columns of the
/// outer one, and the second layout counts.
#[test]
fn atomics_in_a_multicol_that_was_put_off() {
    let mut pages = Differences::default();
    let inner = "columns:2;column-gap:0;column-fill:auto;height:60px;break-inside:avoid";
    let inserts = vec![(2, atomic("A", "")), (5, atomic("B", ""))];
    let inner = div("I", inner, paragraph("", run(6, inserts)));
    pages.atomics(
        "put off",
        &filled(2),
        [block("height:60px"), inner].concat(),
        &[
            "A 210,20 20x20, child 215,20 10x10, line [200.0, 210.0, 230.0]",
            "B 310,20 20x20, child 315,20 10x10, line [300.0, 310.0, 330.0]",
        ],
    );
    pages.done();
}

/// Atomics of a run that is not that of a child of the container, or has another writing mode
/// than the columns.
#[test]
fn atomics_of_other_runs() {
    let mut pages = Differences::default();
    let below = |count| div("C", "", paragraph("", run(count, two(""))));
    pages.atomics("below a child", &filled(2), below(10), &[FIRST, SECOND]);
    pages.atomics(
        "below a child, three columns",
        &filled(3),
        below(15),
        &[FIRST, SECOND],
    );
    // Its lines are in no flow: `#11-multicol-direct-inline-flow`.
    pages.atomics(
        "in the container",
        &filled(2),
        run(10, two("")),
        &[
            "A 10,20 20x20, child 15,20 10x10, line []",
            "B 210,20 20x20, child 215,20 10x10, line []",
        ],
    );
    // All of the paragraph belongs in the first column, so `B` at 10,120:
    // `#11-multicol-breaks-orthogonal-block-along-its-own-lines`.
    pages.atomics(
        "a horizontal paragraph in vertical columns",
        "columns:2;column-gap:0;column-fill:auto;width:100px;height:400px;\
         writing-mode:vertical-lr",
        paragraph("writing-mode:horizontal-tb", run(10, two(""))),
        &[
            "A 10,20 20x20, child 15,20 10x10, line [0.0, 10.0, 30.0]",
            "B 10,220 20x20, child 15,220 10x10, line [0.0, 10.0, 30.0]",
        ],
    );
    pages.done();
}
