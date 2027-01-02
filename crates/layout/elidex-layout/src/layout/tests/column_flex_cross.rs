//! The cross size of a column flex container through `layout_tree` (CSS Flexbox 1 §9.4
//! step 2 and §9.6 step 3): in a horizontal writing mode it is the width of the container's
//! content box, whether `width` is `auto` or not.

use super::*;
use std::fmt::Write as _;

pub(super) const VIEWPORT: Size = Size {
    width: 1200.0,
    height: 768.0,
};

/// A 100px wide, 20px high item.
const W100: &str = "width:100px;height:20px";
const W200: &str = "width:200px;height:20px";

/// A body with elements that carry their own CSS declarations.
pub(super) struct Page {
    pub(super) dom: EcsDom,
    pub(super) body: Entity,
    pub(super) rules: String,
    count: usize,
}

impl Page {
    pub(super) fn new() -> Self {
        let mut dom = EcsDom::new();
        let root = dom.create_document_root();
        let body = dom.create_element_ownerless_fixture("body", Attributes::default());
        assert!(dom.append_child(root, body));
        Self {
            dom,
            body,
            rules: "body,div{display:block;margin:0}".into(),
            count: 0,
        }
    }

    pub(super) fn add(&mut self, parent: Entity, css: &str) -> Entity {
        self.add_tag("div", parent, css)
    }

    /// A `<button>`, with the state that sizes it.
    pub(super) fn add_button(&mut self, parent: Entity, css: &str) -> Entity {
        let button = self.add_tag("button", parent, css);
        let state = elidex_form::FormControlState::from_element("button", &Attributes::default());
        let world = self.dom.world_mut();
        world.insert_one(button, state.unwrap()).unwrap();
        button
    }

    pub(super) fn add_tag(&mut self, tag: &str, parent: Entity, css: &str) -> Entity {
        self.count += 1;
        let mut attributes = Attributes::default();
        attributes.set("class", format!("e{}", self.count));
        let node = self.dom.create_element_ownerless_fixture(tag, attributes);
        assert!(self.dom.append_child(parent, node));
        write!(self.rules, ".e{}{{{css}}}", self.count).unwrap();
        node
    }

    /// A column flex container; `css` can override the direction.
    pub(super) fn column(&mut self, parent: Entity, css: &str) -> Entity {
        self.add(parent, &format!("display:flex;flex-direction:column;{css}"))
    }

    pub(super) fn resolve_styles(&mut self) {
        let sheet = elidex_css::parse_stylesheet_with_registry(
            &self.rules,
            elidex_css::Origin::Author,
            elidex_style::default_css_property_registry(),
        );
        elidex_style::resolve_styles(&mut self.dom, &[&sheet], VIEWPORT);
    }

    pub(super) fn layout(&mut self) {
        self.resolve_styles();
        layout_tree(&mut self.dom, VIEWPORT, &FontDatabase::new());
    }

    /// `[x, y, width]` of the border box of `node`, from the content box of `container`.
    fn at(&self, node: Entity, container: Entity) -> [f32; 3] {
        let origin = get_layout(&self.dom, container).content.origin;
        let rect = get_layout(&self.dom, node).border_box();
        [
            rect.origin.x - origin.x,
            rect.origin.y - origin.y,
            rect.size.width,
        ]
    }
}

/// Every difference, so that one run shows all the values.
#[derive(Default)]
struct Differences(String);

impl Differences {
    fn check(&mut self, what: &str, got: &[[f32; 3]], want: &[[f32; 3]]) {
        let same = got.len() == want.len()
            && got
                .iter()
                .flatten()
                .zip(want.iter().flatten())
                .all(|(a, b)| (a - b).abs() < 0.05);
        if !same {
            write!(self.0, "\n  {what}: got {got:?}, want {want:?}").unwrap();
        }
    }

    #[track_caller]
    fn done(self) {
        assert!(self.0.is_empty(), "[x, y, width]:{}", self.0);
    }
}

/// `(container, items, expected)`; the expected values are those of [`Page::at`].
type Case<'a> = (&'a str, &'a [&'a str], &'a [[f32; 3]]);

/// Lay out one container in the 1200px body per case.
/// `item>child` is an item with one child.
#[track_caller]
fn check(cases: &[Case<'_>]) {
    let mut differences = Differences::default();
    for &(css, items, want) in cases {
        let mut page = Page::new();
        let container = page.column(page.body, css);
        let items: Vec<_> = items
            .iter()
            .map(|css| {
                let (own, child) = css.split_once('>').unwrap_or((css, ""));
                let item = page.add(container, own);
                if !child.is_empty() {
                    page.add(item, child);
                }
                item
            })
            .collect();
        page.layout();
        let got: Vec<_> = items.iter().map(|&item| page.at(item, container)).collect();
        differences.check(css, &got, want);
    }
    differences.done();
}

#[test]
fn an_auto_width_column_aligns_its_items_in_its_own_width() {
    check(&[
        ("align-items:center", &[W100], &[[550., 0., 100.]]),
        ("align-items:flex-end", &[W100], &[[1100., 0., 100.]]),
        ("align-items:flex-start", &[W100], &[[0., 0., 100.]]),
        ("align-items:baseline", &[W100], &[[0., 0., 100.]]),
        ("align-items:stretch", &["height:20px"], &[[0., 0., 1200.]]),
        (
            "align-items:stretch;padding:0 50px",
            &["height:20px;max-width:300px", "height:20px"],
            &[[0., 0., 300.], [0., 20., 1100.]],
        ),
        // The items of a line do not set its size.
        (
            "align-items:center;",
            &[W100, W200],
            &[[550., 0., 100.], [500., 20., 200.]],
        ),
        (
            "align-items:center;padding:0 50px",
            &[W100],
            &[[500., 0., 100.]],
        ),
        (
            "align-items:center; ",
            &["width:50%;height:20px"],
            &[[300., 0., 600.]],
        ),
        // The outer width is 40 + 10 + 100 + 10.
        (
            "align-items:center;  ",
            &["width:100px;height:20px;margin-left:40px;padding:0 10px"],
            &[[560., 0., 120.]],
        ),
        // An item wider than the line overflows it on both sides, or at its start.
        (
            "align-items:center;   ",
            &["width:1300px;height:20px"],
            &[[-50., 0., 1300.]],
        ),
        (
            "align-items:flex-end;",
            &["width:1300px;height:20px"],
            &[[-100., 0., 1300.]],
        ),
        (
            "align-items:center;flex-direction:column-reverse;height:100px",
            &[W100, W200],
            &[[550., 80., 100.], [500., 60., 200.]],
        ),
        (
            "align-items:center;direction:rtl",
            &[W100],
            &[[550., 0., 100.]],
        ),
    ]);
}

#[test]
fn align_self_and_auto_margins_use_the_width_of_an_auto_width_column() {
    check(&[
        (
            "align-items:stretch",
            &[
                "width:100px;height:20px;align-self:center",
                "width:100px;height:20px;align-self:flex-end",
            ],
            &[[550., 0., 100.], [1100., 20., 100.]],
        ),
        (
            "",
            &[
                "width:100px;height:20px;margin:0 auto",
                "width:100px;height:20px;margin-left:auto",
                "width:100px;height:20px;margin-right:auto",
            ],
            &[[550., 0., 100.], [1100., 20., 100.], [0., 40., 100.]],
        ),
        (
            "direction:rtl",
            &[
                "width:100px;height:20px;margin:0 auto",
                "width:100px;height:20px;margin-left:auto",
            ],
            &[[550., 0., 100.], [1100., 20., 100.]],
        ),
    ]);
}

/// Two items fit in the first line of 50px, the third is the second line. The lines are
/// 100px and 200px wide, so 900px are free.
#[test]
fn align_content_distributes_the_width_of_an_auto_width_column() {
    let two_lines: &[&str] = &[W100, W100, W200];
    check(&[
        // Lines of 550px and 650px.
        (
            "flex-wrap:wrap;height:50px;align-items:center",
            two_lines,
            &[[225., 0., 100.], [225., 20., 100.], [775., 0., 200.]],
        ),
        (
            "flex-wrap:wrap;height:50px;align-items:flex-start;align-content:stretch",
            two_lines,
            &[[0., 0., 100.], [0., 20., 100.], [550., 0., 200.]],
        ),
        // Lines of 500px and 600px, 100px apart.
        (
            "flex-wrap:wrap;height:50px;align-items:flex-end;column-gap:100px",
            two_lines,
            &[[400., 0., 100.], [400., 20., 100.], [1000., 0., 200.]],
        ),
        (
            "flex-wrap:wrap;height:50px;align-items:center;align-content:center",
            two_lines,
            &[[450., 0., 100.], [450., 20., 100.], [550., 0., 200.]],
        ),
        (
            "flex-wrap:wrap;height:50px;align-items:center;align-content:flex-start",
            two_lines,
            &[[0., 0., 100.], [0., 20., 100.], [100., 0., 200.]],
        ),
        (
            "flex-wrap:wrap;height:50px;align-items:center;align-content:space-between",
            two_lines,
            &[[0., 0., 100.], [0., 20., 100.], [1000., 0., 200.]],
        ),
        // One line in a multi-line container.
        (
            "flex-wrap:wrap;align-items:center",
            &[W100],
            &[[550., 0., 100.]],
        ),
        (
            "flex-wrap:wrap;align-items:center;align-content:flex-start",
            &[W100],
            &[[0., 0., 100.]],
        ),
        (
            "flex-wrap:wrap;align-items:center;align-content:flex-end",
            &[W100],
            &[[1100., 0., 100.]],
        ),
        ("flex-wrap:wrap", &["height:20px"], &[[0., 0., 1200.]]),
        // The first line is at the right.
        (
            "flex-wrap:wrap-reverse;height:50px;align-items:center",
            two_lines,
            &[[875., 0., 100.], [875., 20., 100.], [225., 0., 200.]],
        ),
        (
            "flex-wrap:wrap-reverse;height:50px;align-items:center;align-content:flex-start",
            two_lines,
            &[[1100., 0., 100.], [1100., 20., 100.], [900., 0., 200.]],
        ),
        (
            "flex-wrap:wrap-reverse;height:50px;align-items:center;align-content:center",
            two_lines,
            &[[650., 0., 100.], [650., 20., 100.], [450., 0., 200.]],
        ),
    ]);
}

#[test]
fn nested_flex_containers_are_centred_in_an_auto_width_column() {
    let mut differences = Differences::default();
    for (what, outer, inner, want) in [
        (
            "a column in a column",
            "align-items:center",
            "width:400px;align-items:center",
            [[400., 0., 400.], [550., 0., 100.]],
        ),
        (
            "a stretched column in a column",
            "",
            "align-items:center",
            [[0., 0., 1200.], [550., 0., 100.]],
        ),
        (
            "a column in a row",
            "flex-direction:row;justify-content:center",
            "width:400px;align-items:center",
            [[400., 0., 400.], [550., 0., 100.]],
        ),
        (
            "a row in a column",
            "align-items:center",
            "width:400px;flex-direction:row;justify-content:center",
            [[400., 0., 400.], [550., 0., 100.]],
        ),
        (
            "a percentage in a stretched item",
            "",
            "display:block",
            [[0., 0., 1200.], [0., 0., 600.]],
        ),
    ] {
        let mut page = Page::new();
        let outer = page.column(page.body, outer);
        let inner = page.column(outer, inner);
        let leaf = page.add(
            inner,
            if want[1][2] == 600. {
                "width:50%;height:20px"
            } else {
                W100
            },
        );
        page.layout();
        let got = [page.at(inner, outer), page.at(leaf, outer)];
        differences.check(what, &got, &want);
    }
    differences.done();
}

/// The width that a `max-width` gives the container is not asserted: the container does not
/// apply its own limits. The item is centred in the content box, whatever its width is.
#[test]
fn an_item_is_centred_in_the_content_box_of_a_container_with_a_limit() {
    let mut page = Page::new();
    let container = page.column(page.body, "align-items:center;max-width:800px");
    let item = page.add(container, W100);
    page.layout();
    let width = get_layout(&page.dom, container).content.size.width;
    assert!(width >= 800., "{width}");
    assert_eq!(
        page.at(item, container),
        [(width - 100.) / 2., 0., 100.],
        "content width {width}"
    );
}

/// The width of a shrink-to-fit container is assigned to it.
#[test]
fn a_shrink_to_fit_column_keeps_the_width_of_its_items() {
    let mut differences = Differences::default();
    for css in [
        "display:inline-flex",
        "float:left",
        "position:absolute",
        "display:inline-flex;flex-wrap:wrap",
    ] {
        let mut page = Page::new();
        let container = page.column(page.body, &format!("align-items:center;{css}"));
        let wide = page.add(container, W100);
        let narrow = page.add(container, "width:40px;height:20px");
        page.layout();
        let got = [
            page.at(container, container),
            page.at(wide, container),
            page.at(narrow, container),
        ];
        differences.check(
            css,
            &got,
            &[[0., 0., 100.], [0., 0., 100.], [30., 20., 40.]],
        );
    }
    differences.done();
}

/// In a vertical writing mode the cross size is not the inline size (row) or is a height
/// (column); an auto cross size is still the sum of the lines there.
#[test]
fn an_auto_cross_size_in_a_vertical_writing_mode_is_the_sum_of_the_lines() {
    let items: &[&str] = &[W100, "width:40px;height:10px"];
    check(&[
        (
            "writing-mode:vertical-lr;flex-direction:row;align-items:center",
            items,
            &[[0., 0., 100.], [30., 20., 40.]],
        ),
        (
            "writing-mode:vertical-rl;flex-direction:row;align-items:center",
            items,
            &[[0., 0., 100.], [30., 20., 40.]],
        ),
        (
            "writing-mode:vertical-lr;align-items:center",
            items,
            &[[0., 0., 100.], [100., 5., 40.]],
        ),
    ]);
}

/// The outer size of an item with an `auto` width that is not stretched is its fit-content
/// size (CSS Flexbox 1 §9.4 step 1).
#[test]
fn an_auto_width_item_that_is_not_stretched_has_its_fit_content_width() {
    check(&[
        (
            "align-items:center",
            &[">width:100px;height:20px"],
            &[[550., 0., 100.]],
        ),
        (
            "align-items:flex-end",
            &[">width:100px;height:20px"],
            &[[1100., 0., 100.]],
        ),
        (
            "align-items:flex-start",
            &[">width:100px;height:20px"],
            &[[0., 0., 100.]],
        ),
        // Auto margins and `align-self` also keep an item from being stretched.
        (
            "",
            &[
                "margin:0 auto>width:100px;height:20px",
                "align-self:center>width:100px;height:20px",
                ">width:100px;height:20px",
            ],
            &[[550., 0., 100.], [550., 20., 100.], [0., 40., 1200.]],
        ),
        (
            "align-items:center;width:600px",
            &[">width:100px;height:20px", ">width:700px;height:20px"],
            &[[250., 0., 100.], [-50., 20., 700.]],
        ),
        (
            "align-items:center;",
            &[
                "margin-left:40px;padding:0 10px>width:100px;height:20px",
                "max-width:60px>width:100px;height:20px",
                "min-width:300px>width:100px;height:20px",
                "overflow:hidden>width:100px;height:20px",
                "overflow:scroll>width:100px;height:20px",
            ],
            &[
                [560., 0., 120.],
                [570., 20., 60.],
                [450., 40., 300.],
                [550., 60., 100.],
                [550., 80., 100.],
            ],
        ),
        (
            "align-items:center; ",
            &[
                "display:flex>width:100px;height:20px",
                "display:flex;flex-direction:column;align-items:center>width:100px;height:20px",
                "display:grid;grid-template-columns:100px 50px>height:20px",
            ],
            &[[550., 0., 100.], [550., 20., 100.], [525., 40., 150.]],
        ),
        // The lines are as wide as the items.
        (
            "flex-wrap:wrap;height:20px;align-items:flex-start;align-content:flex-start",
            &[">width:100px;height:20px", ">width:200px;height:20px"],
            &[[0., 0., 100.], [100., 0., 200.]],
        ),
    ]);
}

#[test]
fn a_text_item_has_its_fit_content_width() {
    const FONTS: &str = "font-family:Arial,Helvetica,Liberation Sans,DejaVu Sans,Noto Sans";
    let short = "Hello world".to_owned();
    let long = "A paragraph that is wider than the container. ".repeat(20);
    let text = |page: &mut Page, parent: Entity, text: &str| {
        let node = page.dom.create_text_ownerless_fixture(text);
        assert!(page.dom.append_child(parent, node));
    };
    let mut page = Page::new();
    let float = page.add(page.body, &format!("float:left;{FONTS}"));
    text(&mut page, float, &short);
    page.layout();
    let float = get_layout(&page.dom, float).content.size;
    assert!(float.width > 0. && float.width < 600., "{float:?}");

    let mut differences = Differences::default();
    for (css, start) in [
        ("align-items:center", 0.5),
        ("align-items:flex-end", 1.),
        ("align-items:flex-start", 0.),
    ] {
        let mut page = Page::new();
        let container = page.column(page.body, &format!("{css};{FONTS}"));
        let item = page.add(container, "");
        text(&mut page, item, &short);
        let paragraph = page.add(container, "");
        text(&mut page, paragraph, &long);
        page.layout();
        let height = get_layout(&page.dom, item).content.size.height;
        differences.check(
            css,
            &[page.at(item, container), page.at(paragraph, container)],
            &[
                [(1200. - float.width) * start, 0., float.width],
                [0., height, 1200.],
            ],
        );
        assert!(get_layout(&page.dom, paragraph).content.size.height > height);
    }
    differences.done();
}

/// The content measure of an item is not a layout of it.
#[test]
fn only_the_fit_content_item_needs_a_cross_size_probe() {
    let counts = ["align-items:center", "align-items:stretch"].map(|css| {
        let mut page = Page::new();
        let container = page.column(page.body, css);
        let item = page.add(container, "");
        page.add(item, W100);
        layouts_of(&mut page, item)
    });
    // Both need the flex base size and final placement.
    assert_eq!(counts, [3, 2]);
}

/// In a column, cross-start is the inline-start edge of the container, and `wrap-reverse`
/// swaps it with cross-end (CSS Flexbox 1 §5.2).
#[test]
fn a_column_aligns_to_the_edges_of_its_direction_and_wrap() {
    let two_lines: &[&str] = &[W100, W100, W200];
    check(&[
        (
            "direction:rtl;align-items:flex-start",
            &[W100],
            &[[1100., 0., 100.]],
        ),
        (
            "direction:rtl;align-items:flex-end",
            &[W100],
            &[[0., 0., 100.]],
        ),
        (
            "direction:rtl;align-items:start",
            &[W100],
            &[[1100., 0., 100.]],
        ),
        ("direction:rtl;align-items:end", &[W100], &[[0., 0., 100.]]),
        (
            "direction:rtl;align-items:baseline",
            &[W100],
            &[[1100., 0., 100.]],
        ),
        (
            "direction:rtl",
            &[W100, "height:20px;max-width:300px", "height:20px"],
            &[[1100., 0., 100.], [900., 20., 300.], [0., 40., 1200.]],
        ),
        (
            "direction:rtl;align-items:flex-start;",
            &["width:1300px;height:20px"],
            &[[-100., 0., 1300.]],
        ),
        (
            "direction:rtl;flex-wrap:wrap;align-content:flex-end",
            &[W100],
            &[[0., 0., 100.]],
        ),
        (
            "direction:rtl;flex-wrap:wrap;height:50px;align-content:flex-start",
            two_lines,
            &[[1100., 0., 100.], [1100., 20., 100.], [900., 0., 200.]],
        ),
        // The two swaps cancel.
        (
            "direction:rtl;flex-wrap:wrap-reverse;height:50px;align-content:flex-start",
            two_lines,
            &[[0., 0., 100.], [0., 20., 100.], [100., 0., 200.]],
        ),
        (
            "flex-wrap:wrap-reverse;align-items:flex-start",
            &[W100],
            &[[1100., 0., 100.]],
        ),
        (
            "flex-wrap:wrap-reverse;align-items:flex-end",
            &[W100],
            &[[0., 0., 100.]],
        ),
        (
            "flex-wrap:wrap-reverse;align-items:end",
            &[W100],
            &[[1100., 0., 100.]],
        ),
        (
            "flex-wrap:wrap-reverse;align-items:flex-start;align-content:flex-start",
            &[W100, "width:40px;height:20px"],
            &[[1100., 0., 100.], [1160., 20., 40.]],
        ),
    ]);
}

fn layouts_of(page: &mut Page, item: Entity) -> usize {
    TRACK_CHILD.set(Some(item));
    TRACK_TOTAL.set(0);
    page.layout();
    TRACK_CHILD.set(None);
    TRACK_TOTAL.get()
}

#[test]
fn nested_column_layout_counts() {
    let twice = [2, 4, 8, 16];
    for (container, item, leaf, want) in [
        ("", "flex:1", "", twice),
        ("", "flex:1;min-height:0", "", [1; 4]),
        ("", "flex:auto", "", twice),
        ("", "flex:1;min-height:auto", "", twice),
        ("align-items:flex-start", "flex:1", "", [3, 9, 27, 81]),
        ("flex-wrap:wrap", "flex:1", "", [3, 9, 27, 81]),
        (
            "",
            "flex:1",
            "writing-mode:vertical-rl;flex-direction:row",
            [1; 4],
        ),
    ] {
        let counts = [1, 2, 3, 4].map(|depth| {
            let mut page = Page::new();
            let mut parent =
                page.column(page.body, &format!("width:300px;height:300px;{container}"));
            for _ in 1..depth {
                parent = page.column(parent, &format!("{item};{container};{leaf}"));
            }
            let child = page.add(parent, &format!("{item};{leaf}"));
            page.add(child, W100);
            layouts_of(&mut page, child)
        });
        assert_eq!(counts, want, "{container} {item} {leaf}");
    }
}

#[test]
fn columns_sized_by_their_items() {
    let mut differences = Differences::default();
    for (css, count) in [
        ("float:left", 2),
        ("position:absolute", 3),
        ("display:inline-flex", 2),
    ] {
        let mut page = Page::new();
        let column = page.column(page.body, css);
        let wide = page.add(column, "");
        page.add(wide, W100);
        let narrow = page.add(column, "");
        page.add(narrow, "width:40px;height:20px");
        assert_eq!(layouts_of(&mut page, narrow), count, "{css}");
        differences.check(
            css,
            &[
                page.at(column, page.body),
                page.at(wide, column),
                page.at(narrow, column),
            ],
            &[[0., 0., 100.], [0., 0., 100.], [0., 20., 100.]],
        );
    }
    differences.done();
}
