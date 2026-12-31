//! Where layout puts what is in a box that is broken over columns, and how high each part of
//! that box is. The pages are those of docs/plans/2026-12-multicol-columns-at-their-place.md
//! §6; their numbers are the rows there.

use super::*;
use elidex_ecs::{FragmentContent, ImageData, InlineFlow, ShadowRootMode};
use elidex_plugin::Rect;
use std::fmt::Write as _;

mod atomics;
mod hits;
mod lists;
mod pages;
mod records;

const VIEWPORT: Size = Size {
    width: 800.0,
    height: 600.0,
};

/// A digit is 10px wide and a line 20px high; line breaks in the text are kept.
const BODY: &str = "margin:0;font-family:'Elidex Test Digits';font-size:20px;line-height:20px;\
                    white-space:pre";

#[derive(Clone)]
enum Kind {
    Element(&'static str),
    /// An element that a report names only by its place among its siblings.
    Block,
    Image,
    Text(String),
    /// Its children are the shadow tree of the parent.
    Shadow,
}

#[derive(Clone)]
struct Node {
    kind: Kind,
    name: &'static str,
    css: String,
    children: Tree,
}

type Tree = Vec<Node>;

fn node(kind: Kind, name: &'static str, css: &str, children: Tree) -> Tree {
    vec![Node {
        kind,
        name,
        css: css.into(),
        children,
    }]
}

/// A `div` with a name.
fn div(name: &'static str, css: &str, children: Tree) -> Tree {
    node(Kind::Element("div"), name, css, children)
}

fn span(name: &'static str, css: &str, children: Tree) -> Tree {
    node(Kind::Element("span"), name, css, children)
}

/// An inline-block, 20px wide and high.
fn inline_block(name: &'static str, css: &str) -> Tree {
    let css = format!("display:inline-block;width:20px;height:20px;{css}");
    span(name, &css, Tree::new())
}

/// A block with this style.
fn block(css: &str) -> Tree {
    node(Kind::Block, "", css, Tree::new())
}

fn repeated(count: usize, css: &str) -> Tree {
    vec![block(css); count].concat()
}

/// 20px high blocks.
fn blocks(count: usize) -> Tree {
    repeated(count, "height:20px")
}

fn text(content: &str) -> Tree {
    node(Kind::Text(content.into()), "", "", Tree::new())
}

/// Text of this many lines, with one digit in each.
fn lines(count: usize) -> Tree {
    text(&vec!["1"; count].join("\n"))
}

/// Columns 200px wide without a gap.
fn columns(count: usize, rest: &str) -> String {
    let width = 200 * count;
    format!("columns:{count};column-gap:0;width:{width}px;{rest}")
}

/// Columns 100px high that are filled one after the other.
fn filled(count: usize) -> String {
    columns(count, "column-fill:auto;height:100px")
}

fn balanced(count: usize) -> String {
    columns(count, "column-fill:balance;height:auto")
}

enum Part {
    Named,
    /// In this list of siblings.
    Block(usize),
    Text,
}

struct Entry {
    part: Part,
    label: String,
    entity: Entity,
}

struct Page {
    dom: EcsDom,
    entries: Vec<Entry>,
    lists: usize,
    fonts: FontDatabase,
}

impl Page {
    fn new(tree: &[Node]) -> Self {
        let mut dom = EcsDom::new();
        let document = dom.create_document_root();
        let body = dom.create_element_ownerless_fixture("body", Attributes::default());
        assert!(dom.append_child(document, body));
        dom.set_attribute(body, "style", BODY);
        let mut page = Self {
            dom,
            entries: Vec::new(),
            lists: 0,
            fonts: FontDatabase::from_fixture(include_bytes!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../core/elidex-render/tests/fixtures/digits.ttf"
            ))),
        };
        page.insert(body, tree);
        page
    }

    fn insert(&mut self, parent: Entity, tree: &[Node]) {
        self.lists += 1;
        let list = self.lists;
        for (index, node) in tree.iter().enumerate() {
            let (tag, part, label) = match &node.kind {
                Kind::Shadow => {
                    let root = self.dom.attach_shadow(parent, ShadowRootMode::Open);
                    self.insert(root.unwrap(), &node.children);
                    continue;
                }
                Kind::Text(content) => {
                    let entity = self.dom.create_text_ownerless_fixture(content.as_str());
                    assert!(self.dom.append_child(parent, entity));
                    self.entries.push(Entry {
                        part: Part::Text,
                        label: "text".into(),
                        entity,
                    });
                    continue;
                }
                Kind::Element(tag) => (*tag, Part::Named, node.name.to_owned()),
                Kind::Image => ("img", Part::Named, node.name.to_owned()),
                Kind::Block => ("div", Part::Block(list), format!("child {}", index + 1)),
            };
            let entity = self
                .dom
                .create_element_ownerless_fixture(tag, Attributes::default());
            assert!(self.dom.append_child(parent, entity));
            self.dom.set_attribute(entity, "style", node.css.as_str());
            if matches!(node.kind, Kind::Image) {
                let image = ImageData {
                    pixels: vec![0; 20 * 20 * 4].into(),
                    width: 20,
                    height: 20,
                };
                self.dom.set_image_fixture(entity, Some(image));
            }
            self.entries.push(Entry {
                part,
                label,
                entity,
            });
            self.insert(entity, &node.children);
        }
    }

    fn named(&self, name: &str) -> Entity {
        let entry = self.entries.iter().find(|entry| entry.label == name);
        entry.expect("a box with this name").entity
    }

    fn restyle(&mut self, name: &str, css: &str) {
        let entity = self.named(name);
        self.dom.set_attribute(entity, "style", css);
    }

    fn lay_out(&mut self) {
        elidex_style::resolve_styles(&mut self.dom, &[], VIEWPORT);
        layout_tree(&mut self.dom, VIEWPORT, &self.fonts);
    }

    /// The content box, then the boxes of the element that the fragment store has.
    fn boxes(&self, entity: Entity) -> String {
        let mut out = match self.dom.world().get::<&LayoutBox>(entity) {
            Ok(layout_box) => rect(layout_box.content),
            Err(_) => "no box".into(),
        };
        for node in self.dom.fragment_tree().fragments_for(entity) {
            let FragmentContent::Box(part) = &node.content;
            write!(out, " | {}", rect(part.content)).unwrap();
        }
        out
    }

    /// The start of each line that the inline content beginning with this node has.
    fn line_starts(&self, entity: Entity) -> Option<String> {
        let flow = self.dom.world().get::<&InlineFlow>(entity).ok()?;
        let starts: Vec<_> = flow
            .fragments
            .iter()
            .flat_map(|fragment| &fragment.lines)
            .filter_map(|line| {
                // A positioned child has its own paint runs (page 53).
                // Its parent's retained box alone has no run start.
                assert!(!line.runs.is_empty() || !line.boxes.is_empty());
                Some((line.runs.first()?.inline_start(), line.block_start))
            })
            .collect();
        Some(format!("lines {}", places(&starts)))
    }

    fn report(&self) -> Vec<String> {
        let mut out = Vec::new();
        let mut reported = Vec::new();
        for entry in &self.entries {
            let lines = self.line_starts(entry.entity);
            match entry.part {
                Part::Named => {
                    let lines = lines.map_or(String::new(), |lines| format!(", {lines}"));
                    out.push(format!(
                        "{} {}{lines}",
                        entry.label,
                        self.boxes(entry.entity)
                    ));
                }
                Part::Text => out.extend(lines),
                Part::Block(list) if !reported.contains(&list) => {
                    reported.push(list);
                    let origins: Vec<_> = self
                        .entries
                        .iter()
                        .filter(|other| matches!(other.part, Part::Block(of) if of == list))
                        .map(|other| get_layout(&self.dom, other.entity).content.origin)
                        .map(|origin| (origin.x, origin.y))
                        .collect();
                    out.push(format!("blocks {}", places(&origins)));
                }
                Part::Block(_) => {}
            }
        }
        out
    }

    fn hit(&self, x: f32, y: f32) -> String {
        let hit = crate::hit_test(&self.dom, Point::new(x, y)).map(|hit| hit.target.entity());
        let entry = self.entries.iter().find(|entry| Some(entry.entity) == hit);
        let label = entry.map_or("outside", |entry| &entry.label);
        format!("hit {x},{y}: {label}")
    }

    /// Lay out pages 400px wide without a margin, and give the named boxes on each. As in
    /// print, the pages are counted first and then laid out one by one.
    fn paged(&mut self, height: f32) -> Vec<String> {
        elidex_style::resolve_styles(&mut self.dom, &[], VIEWPORT);
        let document = self.dom.document_root().unwrap();
        let flow = principal_flow(&self.dom);
        let area = Rect::new(0.0, 0.0, 400.0, height);
        let pages = elidex_style::page::fixture(400.0, height, 0.0, "");
        layout_pages_with_tokens(&mut self.dom, document, &pages, &self.fonts, flow);
        let mut out = Vec::new();
        let mut token = None;
        for number in 1..10 {
            let outcome = layout_page_entry(
                &mut self.dom,
                document,
                area,
                &self.fonts,
                token.as_ref(),
                number,
                flow,
            )
            .unwrap();
            let mut line = format!("page {number}:");
            for entry in &self.entries {
                if matches!(entry.part, Part::Named)
                    && get_layout(&self.dom, entry.entity).layout_generation == number
                {
                    write!(line, " {} {}", entry.label, self.boxes(entry.entity)).unwrap();
                }
            }
            out.push(line);
            token = outcome.break_token;
            if token.is_none() {
                return out;
            }
        }
        panic!("the pages do not end: {out:?}");
    }
}

/// Rounded to 0.01.
fn number(value: f32) -> f64 {
    (f64::from(value) * 100.0).round() / 100.0 + 0.0
}

fn rect(rect: Rect) -> String {
    format!(
        "{},{} {}x{}",
        number(rect.origin.x),
        number(rect.origin.y),
        number(rect.size.width),
        number(rect.size.height)
    )
}

/// Points, with an x that does not change written once.
fn places(points: &[(f32, f32)]) -> String {
    let mut out = String::new();
    let mut x = None;
    for point in points {
        let next = number(point.0);
        if x != Some(next) {
            let separator = if x.is_some() { "; " } else { "" };
            write!(out, "{separator}x {next} y").unwrap();
            x = Some(next);
        }
        write!(out, " {}", number(point.1)).unwrap();
    }
    out
}

/// Every page that differs, so that one run shows all the values.
#[derive(Default)]
struct Differences(String);

impl Differences {
    fn check(&mut self, page: &str, got: &[String], want: &[&str]) {
        if got != want {
            write!(self.0, "\npage {page}\n   got {got:#?}\n  want {want:#?}").unwrap();
        }
    }

    /// The container `M` with this style and content.
    fn page(&mut self, page: &str, css: &str, content: Tree, want: &[&str]) {
        self.page_hit(page, css, content, &[], want);
    }

    /// As `page`; then what is hit at these points.
    fn page_hit(
        &mut self,
        page: &str,
        css: &str,
        content: Tree,
        points: &[(f32, f32)],
        want: &[&str],
    ) {
        let mut laid_out = Page::new(&div("M", css, content));
        laid_out.lay_out();
        let mut got = laid_out.report();
        got.extend(points.iter().map(|&(x, y)| laid_out.hit(x, y)));
        self.check(page, &got, want);
    }

    #[track_caller]
    fn done(self) {
        assert!(self.0.is_empty(), "{}", self.0);
    }
}

/// How often each entity is laid out in one layout of the document: all layouts, and those
/// that are not a probe.
fn layout_counts(page: &mut Page, entities: &[Entity]) -> Vec<String> {
    let mut out = vec!["all".to_owned(), "not a probe".to_owned()];
    for &entity in entities {
        TRACK_TOTAL.set(0);
        TRACK_DISPATCHES.set(0);
        TRACK_CHILD.set(Some(entity));
        page.lay_out();
        TRACK_CHILD.set(None);
        write!(out[0], " {}", TRACK_TOTAL.get()).unwrap();
        write!(out[1], " {}", TRACK_DISPATCHES.get()).unwrap();
    }
    out
}

/// The page, its style and content, the box to count (each block without one), the counts.
type Case<'a> = (&'a str, String, Tree, Option<&'a str>, &'a [&'a str]);

#[test]
fn number_of_layouts() {
    let mut differences = Differences::default();
    let nested = || div("C", "", div("V", "", div("W", "", blocks(15))));
    let paragraph = || div("C", "", div("P", "", lines(10)));
    let cases: [Case<'_>; 6] = [
        (
            "2 auto",
            filled(3),
            div("C", "", blocks(15)),
            None,
            &[
                "all 1 1 1 1 1 2 1 1 1 1 2 1 1 1 1",
                "not a probe 1 1 1 1 1 2 1 1 1 1 2 1 1 1 1",
            ],
        ),
        (
            "2 balance",
            balanced(3),
            div("C", "", blocks(15)),
            None,
            &[
                "all 10 10 10 10 10 16 11 11 10 10 17 10 11 10 11",
                "not a probe 1 1 1 1 1 2 1 1 1 1 2 1 1 1 1",
            ],
        ),
        (
            "4 auto",
            filled(3),
            nested(),
            Some("W"),
            &["all 3", "not a probe 3"],
        ),
        (
            "4 balance",
            balanced(3),
            nested(),
            Some("W"),
            &["all 27", "not a probe 3"],
        ),
        (
            "12 auto",
            filled(2),
            paragraph(),
            Some("P"),
            &["all 2", "not a probe 2"],
        ),
        (
            "12 balance",
            balanced(2),
            paragraph(),
            Some("P"),
            &["all 17", "not a probe 2"],
        ),
    ];
    for (page, css, content, tracked, want) in cases {
        let mut laid_out = Page::new(&div("M", &css, content));
        let entities: Vec<_> = laid_out
            .entries
            .iter()
            .filter(|entry| match tracked {
                Some(name) => entry.label == name,
                None => matches!(entry.part, Part::Block(_)),
            })
            .map(|entry| entry.entity)
            .collect();
        let got = layout_counts(&mut laid_out, &entities);
        differences.check(page, &got, want);
    }
    differences.done();
}

#[test]
fn boxes_on_paper() {
    let mut differences = Differences::default();
    let section = div("S", "", repeated(5, "height:40px"));
    let got = Page::new(&div("D", "background:red", section)).paged(100.0);
    differences.check(
        "20",
        &got,
        &[
            "page 1: D 0,0 400x80 S 0,0 400x80",
            "page 2: D 0,0 400x80 S 0,0 400x80",
            "page 3: D 0,0 400x40 S 0,0 400x40",
        ],
    );

    // The last part counts the whole size: `#11-stated-block-size-counted-again-after-a-break`.
    let stated = |css: &str| {
        let css = format!("background:red;{css}");
        div("D", &css, repeated(7, "height:50px"))
    };
    let got = Page::new(&stated("height:600px")).paged(320.0);
    differences.check(
        "39",
        &got,
        &["page 1: D 0,0 400x320", "page 2: D 0,0 400x600"],
    );
    let got = Page::new(&stated("min-height:600px")).paged(320.0);
    differences.check(
        "39, minimum",
        &got,
        &["page 1: D 0,0 400x320", "page 2: D 0,0 400x600"],
    );
    // The first part begins at 100 and still has the height of the whole page, and `V`, which
    // is around it, ends where the blocks end:
    // `#11-in-flow-child-fragmentainer-ignores-position`.
    let got = Page::new(&div("V", "", stated("height:600px"))).paged(320.0);
    differences.check(
        "39, in a block",
        &got,
        &[
            "page 1: V 0,0 400x300 D 0,0 400x320",
            "page 2: V 0,0 400x600 D 0,0 400x600",
        ],
    );
    let tree = [block("height:100px"), stated("height:600px")].concat();
    let got = Page::new(&tree).paged(320.0);
    differences.check(
        "39, after a block",
        &got,
        &["page 1: D 0,100 400x320", "page 2: D 0,0 400x600"],
    );

    // The multicol of the screen is a block on paper, and the fragments of the screen go.
    let content = div("C", "overflow:hidden", lines(10));
    let mut page = Page::new(&div("M", &filled(2), content));
    page.lay_out();
    page.restyle("M", "");
    differences.check(
        "21",
        &page.paged(320.0),
        &["page 1: M 0,0 400x200 C 0,0 400x200"],
    );
    differences.done();
}

/// Layouts one after the other, with another style in between.
#[test]
fn boxes_that_were_something_else() {
    let mut differences = Differences::default();
    let inner = div("W", "border:1px solid", blocks(8));
    let content = div(
        "C",
        "",
        div("E", "columns:2;writing-mode:vertical-lr", inner),
    );
    let mut page = Page::new(&div("M", &filled(2), content));
    page.lay_out();
    page.restyle("E", "");
    page.lay_out();
    differences.check(
        "31",
        &page.report(),
        &[
            "M 0,0 400x100",
            "C 200,0 200x82 | 0,0 200x81 | 200,0 200x82",
            "E 200,0 200x82 | 0,0 200x81 | 200,0 200x82",
            "W 201,1 198x80 | 1,1 198x80 | 201,1 198x80",
            "blocks x 1 y 1 21 41 61; x 201 y 1 21 41 61",
        ],
    );
    let info = page
        .dom
        .world()
        .get::<&elidex_plugin::MulticolInfo>(page.named("E"))
        .is_ok();
    assert!(!info, "E is no multicol, and has no record of one");

    // `#11-resumed-flex-grid-table-one-row-per-fragment`.
    let content = div("C", "transform:rotate(180deg)", div("F", "", blocks(10)));
    let mut page = Page::new(&div("M", &filled(2), content));
    page.lay_out();
    page.restyle("F", "display:flex;flex-direction:column");
    page.lay_out();
    differences.check("36", &page.report(), &["M 0,0 400x100", "C 1000,0 200x200 | 0,0 200x100 | 200,0 200x120 | 400,0 200x140 | 600,0 200x160 | 800,0 200x180 | 1000,0 200x200", "F 1000,0 200x200", "blocks x 1000 y 0 20 40 60 80 100 120 140 160 180"]);
    differences.done();
}
