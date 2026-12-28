//! The content sizes of a multi-column container, read through the box that holds it, and the
//! columns that layout makes at that width (CSS Sizing 3 §2.1, CSS Multi-column 1 §3.4).

use super::column_flex_cross::Page;
use super::*;
use elidex_plugin::MulticolInfo;
use std::fmt::Write as _;

/// A box as wide as the max-content size of its child, around which the sizes are read.
#[derive(Clone, Copy, Debug)]
enum Holder {
    InlineBlock,
    InlineGrid,
}

const HOLDERS: [Holder; 2] = [Holder::InlineBlock, Holder::InlineGrid];

/// A 50px wide block.
const B50: &str = "width:50px;height:20px";

impl Holder {
    /// A multi-column box with `css` and `children` in this holder, laid out: the width of the
    /// holder, and the used column width.
    fn lay_out(self, css: &str, children: &[&str]) -> [f32; 2] {
        let mut page = Page::new();
        let body = page.body;
        let (holder, multicol) = self.add(&mut page, body, css);
        for child in children {
            page.add(multicol, child);
        }
        page.layout();
        [width(&page, holder), column_width(&page, multicol)]
    }

    /// This holder, and the multi-column box in it.
    fn add(self, page: &mut Page, parent: Entity, css: &str) -> (Entity, Entity) {
        let holder = page.add(
            parent,
            match self {
                Self::InlineBlock => "display:inline-block",
                Self::InlineGrid => "display:inline-grid;grid-template-columns:max-content",
            },
        );
        let multicol = page.add(holder, css);
        (holder, multicol)
    }
}

fn width(page: &Page, node: Entity) -> f32 {
    get_layout(&page.dom, node).border_box().size.width
}

fn column_width(page: &Page, multicol: Entity) -> f32 {
    page.dom
        .world()
        .get::<&MulticolInfo>(multicol)
        .expect("MulticolInfo")
        .column_width
}

/// Every difference, so that one run shows all the values.
#[derive(Default)]
struct Differences(String);

impl Differences {
    fn check(&mut self, what: &str, got: &[f32], want: &[f32]) {
        let same =
            got.len() == want.len() && got.iter().zip(want).all(|(a, b)| (a - b).abs() < 0.05);
        if !same {
            write!(self.0, "\n  {what}: got {got:?}, want {want:?}").unwrap();
        }
    }

    #[track_caller]
    fn done(self) {
        assert!(self.0.is_empty(), "differences:{}", self.0);
    }
}

/// `(multi-column box, its children, [width, column width])` in each holder.
#[track_caller]
fn check(cases: &[(&str, &[&str], [f32; 2])]) {
    let mut differences = Differences::default();
    for &(css, children, want) in cases {
        for holder in HOLDERS {
            let got = holder.lay_out(css, children);
            differences.check(&format!("{holder:?} {css} {children:?}"), &got, &want);
        }
    }
    differences.done();
}

#[test]
fn a_column_count_adds_the_columns_and_their_gaps() {
    check(&[
        ("column-count:2;font-size:23px", &[B50, B50], [123., 50.]),
        (
            "column-count:2;font-size:23px;column-gap:normal",
            &[B50, B50],
            [123., 50.],
        ),
        ("column-count:2;column-gap:0", &[B50, B50], [100., 50.]),
        ("column-count:3;column-gap:10px", &[B50, B50], [170., 50.]),
        ("column-count:1;column-gap:10px", &[B50], [50., 50.]),
    ]);
}

#[test]
fn a_column_width_that_leaves_one_column_takes_the_content_size() {
    const B80: &str = "width:80px;height:20px";
    check(&[
        ("column-width:100px;column-gap:10px", &[B80], [80., 80.]),
        (
            "column-count:3;column-width:100px;column-gap:10px",
            &[B80],
            [80., 80.],
        ),
    ]);
}

#[test]
fn a_column_count_and_a_narrow_column_width_make_the_counted_columns() {
    check(&[(
        "column-count:3;column-width:10px;column-gap:10px",
        &[B50, B50],
        [170., 50.],
    )]);
}

/// The definition of the max-content size does not decide this row: more width gives more
/// columns, never columns as wide as the content. The size stays that of the content, and the
/// columns are narrower than it.
#[test]
fn a_narrow_column_width_alone_keeps_the_content_size() {
    check(&[("column-width:10px;column-gap:10px", &[B50], [50., 10.])]);
}

#[test]
fn a_column_as_wide_as_two_columns_and_their_gap_is_counted() {
    const B49: &str = "width:49px;height:20px";
    const CSS: &str = "column-count:3;column-width:20px;column-gap:10px";
    check(&[(CSS, &[B50], [170., 50.]), (CSS, &[B49], [49., 49.])]);
}

#[test]
fn a_zero_column_width_counts_as_one_pixel() {
    const CSS: &str = "column-count:2;column-width:0;column-gap:10px";
    check(&[
        (CSS, &["width:11px;height:20px"], [11., 11.]),
        (CSS, &[B50], [110., 50.]),
    ]);
}

#[test]
fn no_children_leave_the_gaps() {
    check(&[("column-count:3;column-gap:10px", &[], [20., 0.])]);
}

#[test]
fn a_spanner_stands_outside_the_columns() {
    const CSS: &str = "column-count:2;column-gap:10px";
    const WIDE: &str = "column-span:all;width:200px;height:20px";
    const NARROW: &str = "column-span:all;width:80px;height:20px";
    check(&[
        (CSS, &[B50, WIDE, B50], [200., 95.]),
        (CSS, &[B50, NARROW, B50], [110., 50.]),
        (CSS, &[NARROW], [80., 35.]),
    ]);
}

/// A percentage gap counts as zero in the sizes and resolves against the width in layout, so the
/// columns are narrower than the content. CSS Gaps 1 §2.3 defines the zero for grid and flex
/// only; for columns it is elidex's choice.
#[test]
fn a_percentage_gap_counts_as_zero_in_the_sizes() {
    check(&[("column-count:2;column-gap:10%", &[B50, B50], [100., 45.])]);
}

#[test]
fn a_multi_column_box_in_a_multi_column_box() {
    let mut differences = Differences::default();
    for holder in HOLDERS {
        let mut page = Page::new();
        let body = page.body;
        let (read, outer) = holder.add(&mut page, body, "column-count:2;column-gap:10px");
        let inner = page.add(outer, "column-count:2;column-gap:6px");
        page.add(inner, B50);
        page.add(inner, B50);
        page.layout();
        let got = [
            width(&page, read),
            column_width(&page, outer),
            column_width(&page, inner),
        ];
        differences.check(&format!("{holder:?}"), &got, &[222., 106., 50.]);
    }
    differences.done();
}

/// The two sizes of text that can wrap, each with its own columns. The sizes of the same text
/// without columns are read from the same page.
#[test]
fn the_min_content_and_max_content_sizes_are_counted_apart() {
    const TEXT: &str = "aaaa aaaa aaaa";
    let mut differences = Differences::default();
    let mut sizes = Vec::new();
    for css in ["", "column-count:2;column-gap:10px"] {
        for containing in ["width:1px", "width:1000px"] {
            let mut page = Page::new();
            let body = page.body;
            let wrapper = page.add(body, containing);
            let (holder, multicol) = Holder::InlineBlock.add(&mut page, wrapper, css);
            let text = page.dom.create_text_ownerless_fixture(TEXT);
            assert!(page.dom.append_child(multicol, text));
            page.layout();
            sizes.push(width(&page, holder));
        }
    }
    let (min, max) = (sizes[0], sizes[1]);
    assert!(min > 0. && min < max, "the text wraps: {sizes:?}");
    differences.check(
        "inline-block",
        &sizes[2..],
        &[2. * min + 10., 2. * max + 10.],
    );
    differences.done();
}

/// The inline axis of a vertical container is the vertical one.
#[test]
fn a_vertical_container_counts_its_columns_down_the_page() {
    let mut differences = Differences::default();
    for holder in HOLDERS {
        let mut page = Page::new();
        let wrapper = page.add(
            page.body,
            "writing-mode:vertical-rl;width:300px;height:600px",
        );
        let (read, multicol) = holder.add(&mut page, wrapper, "column-count:2;column-gap:10px");
        page.add(multicol, "width:20px;height:50px");
        page.add(multicol, "width:20px;height:50px");
        page.layout();
        let got = [
            get_layout(&page.dom, read).border_box().size.height,
            column_width(&page, multicol),
        ];
        differences.check(&format!("{holder:?}"), &got, &[110., 50.]);
    }
    differences.done();
}

/// The text and atomics of a segment are measured as in a block container that has the
/// spanner among its children: an orthogonal atomic by its block extent, an inline box with its
/// edges.
#[test]
fn the_runs_beside_a_spanner_are_measured_as_beside_a_block() {
    const ORTHOGONAL: &str = "display:inline-block;writing-mode:vertical-rl;width:70px;height:20px";
    const PADDED: &str = "display:inline;padding:0 20px";
    let mut differences = Differences::default();
    for child in [ORTHOGONAL, PADDED] {
        for spanner_first in [false, true] {
            let [block, multicol] = ["", "column-width:500px;column-gap:10px"].map(|css| {
                let mut page = Page::new();
                let body = page.body;
                let (holder, multicol) = Holder::InlineBlock.add(&mut page, body, css);
                let spanner = "column-span:all;width:1px;height:20px";
                if spanner_first {
                    page.add(multicol, spanner);
                }
                let inline = page.add(multicol, child);
                let text = page.dom.create_text_ownerless_fixture("ab");
                assert!(page.dom.append_child(inline, text));
                if !spanner_first {
                    page.add(multicol, spanner);
                }
                page.layout();
                width(&page, holder)
            });
            assert!(block > 40., "{child}: {block}");
            let what = format!("{child}, spanner first: {spanner_first}");
            differences.check(&what, &[multicol], &[block]);
        }
    }
    differences.done();
}
