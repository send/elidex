//! How a box that is broken over columns is painted and hit: real pages through layout, the
//! display list builder and hit testing. The pages, their numbers and their values are those
//! of docs/plans/2026-12-multicol-columns-at-their-place.md §6. The places are those of the
//! boxes that layout is measured to give there (`multicol_columns/pages.rs` in elidex-layout),
//! under the effects of the row. The plan does not have the pages called "derived": their
//! values are worked out from the same rules.

use super::*;
use crate::display_list::{DisplayItem, DisplayList};
use elidex_ecs::{EcsDom, Entity, ImageData, ShadowRootMode};
use elidex_plugin::transform_math::{mul_affine, IDENTITY};
use elidex_plugin::{Point, Size};
use elidex_text::FontDatabase;
use std::fmt::Write as _;

mod blocks;
mod changes;
mod clips;
mod overflow;
mod paper;

mod records;
mod runs;
mod splits;
mod viewport;

const VIEWPORT: Size = Size {
    width: 800.0,
    height: 600.0,
};

/// A digit is 10px wide and a line 20px high; line breaks in the text are kept.
const BODY: &str = "margin:0;font-family:'Elidex Test Digits';font-size:20px;line-height:20px;\
                    white-space:pre";

const TURNED: &str = "transform:rotate(180deg)";
const CLIPS: &str = "overflow:hidden";
const IN_FRONT: &str = "overflow:hidden;position:relative;z-index:0";

#[derive(Clone)]
struct Node {
    /// The tag; empty for a text, `#shadow` for the shadow tree of the parent.
    tag: &'static str,
    /// The name in a report, or the text.
    name: String,
    css: String,
    children: Tree,
}

type Tree = Vec<Node>;

fn node(tag: &'static str, name: &str, css: &str, children: Tree) -> Tree {
    let (name, css) = (name.into(), css.into());
    vec![Node {
        tag,
        name,
        css,
        children,
    }]
}

fn div(name: &str, css: &str, children: Tree) -> Tree {
    node("div", name, css, children)
}

fn span(name: &str, css: &str, children: Tree) -> Tree {
    node("span", name, css, children)
}

/// An inline-block, 20px wide and high.
fn atomic(name: &str, css: &str, children: Tree) -> Tree {
    let css = format!("display:inline-block;width:20px;height:20px;{css}");
    span(name, &css, children)
}

/// Blocks that a report calls `b`.
fn repeated(count: usize, css: &str) -> Tree {
    vec![div("b", css, Tree::new()); count].concat()
}

/// 20px high blocks.
fn blocks(count: usize) -> Tree {
    repeated(count, "height:20px")
}

fn text(content: &str) -> Tree {
    node("", content, "", Tree::new())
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

/// Something in the display list, in the coordinates of the page.
struct Painted {
    what: String,
    rect: Rect,
    /// All the clips around it together.
    clip: Option<Rect>,
    /// The element whose background it is.
    background: Option<Entity>,
}

/// Transform, clip and opacity boundaries must close in reverse order.
/// Scroll offsets are independent, since fixed boxes can leave them.
fn assert_nested(list: &DisplayList) {
    let mut stack = Vec::new();
    for (index, item) in list.iter().enumerate() {
        match item {
            DisplayItem::PushOpacity { alpha } => {
                assert!((0.0..1.0).contains(alpha));
                stack.push("opacity");
            }
            DisplayItem::PushTransform { .. } => stack.push("transform"),
            DisplayItem::PushClip { .. } => stack.push("clip"),
            DisplayItem::PopOpacity => assert_eq!(stack.pop(), Some("opacity"), "item {index}"),
            DisplayItem::PopTransform => assert_eq!(stack.pop(), Some("transform"), "item {index}"),
            DisplayItem::PopClip => assert_eq!(stack.pop(), Some("clip"), "item {index}"),
            _ => {}
        }
    }
    assert!(stack.is_empty(), "{stack:?}");
}

struct Page {
    dom: EcsDom,
    /// The elements and texts with their names. The background of an element has its index as
    /// its color, but for the container `M`, which has none.
    nodes: Vec<(String, Entity)>,
    fonts: FontDatabase,
}

impl Page {
    fn new(tree: &[Node]) -> Self {
        let mut dom = EcsDom::new();
        let document = dom.create_document_root();
        let body = dom.create_element_ownerless_fixture("body", Attributes::default());
        assert!(dom.append_child(document, body));
        dom.set_attribute(body, "style", BODY);
        let fonts =
            FontDatabase::from_fixture(include_bytes!("../../../tests/fixtures/digits.ttf"));
        let mut page = Self {
            dom,
            nodes: Vec::new(),
            fonts,
        };
        page.insert(body, tree);
        page
    }

    /// The container `M` with this style and content.
    fn laid_out(css: &str, content: Tree) -> Self {
        let mut page = Self::new(&div("M", css, content));
        page.lay_out();
        page
    }

    fn insert(&mut self, parent: Entity, tree: &[Node]) {
        for node in tree {
            if node.tag == "#shadow" {
                let root = self.dom.attach_shadow(parent, ShadowRootMode::Open);
                self.insert(root.unwrap(), &node.children);
                continue;
            }
            let entity = if node.tag.is_empty() {
                self.dom.create_text_ownerless_fixture(node.name.as_str())
            } else {
                self.dom
                    .create_element_ownerless_fixture(node.tag, Attributes::default())
            };
            assert!(self.dom.append_child(parent, entity));
            self.nodes.push((node.name.clone(), entity));
            if !node.tag.is_empty() {
                self.style(entity, &node.css);
            }
            if node.tag == "img" {
                let image = ImageData {
                    pixels: vec![0; 20 * 20 * 4].into(),
                    width: 20,
                    height: 20,
                };
                self.dom.set_image_fixture(entity, Some(image));
            }
            self.insert(entity, &node.children);
        }
    }

    fn style(&mut self, entity: Entity, css: &str) {
        let index = self.nodes.iter().position(|node| node.1 == entity).unwrap();
        let css = if self.nodes[index].0 == "M" {
            css.to_owned()
        } else {
            format!("background:rgb({},{},9);{css}", index / 256, index % 256)
        };
        self.dom.set_attribute(entity, "style", css.as_str());
    }

    fn restyle(&mut self, name: &str, css: &str) {
        self.style(self.named(name), css);
    }

    fn named(&self, name: &str) -> Entity {
        let node = self.nodes.iter().find(|node| node.0 == name);
        node.expect("a box with this name").1
    }

    fn lay_out(&mut self) {
        elidex_style::resolve_styles(&mut self.dom, &[], VIEWPORT);
        elidex_layout::layout_tree(&mut self.dom, VIEWPORT, &self.fonts);
    }

    fn paint(&self) -> Vec<Painted> {
        self.painted(&build_display_list(&self.dom, &self.fonts))
    }

    fn painted(&self, list: &DisplayList) -> Vec<Painted> {
        let mut out = Vec::new();
        assert_nested(list);
        let mut matrices = vec![IDENTITY];
        let mut clips: Vec<Rect> = Vec::new();
        for item in &list.0 {
            let matrix = *matrices.last().unwrap();
            let mut paint = |what: &str, rect, background| {
                let what = what.to_owned();
                out.push(Painted {
                    what,
                    rect: mapped(matrix, rect),
                    clip: clips.last().copied(),
                    background,
                });
            };
            match item {
                DisplayItem::PushOpacity { .. } | DisplayItem::PopOpacity => {}
                DisplayItem::PushTransform { affine } => {
                    matrices.push(mul_affine(matrix, *affine));
                }
                DisplayItem::PopTransform => {
                    matrices.pop();
                    assert!(!matrices.is_empty());
                }
                // Without scrolling the page is not in an offset that a fixed box can close.
                DisplayItem::PopScrollOffset => {
                    if matrices.len() > 1 {
                        matrices.pop();
                    }
                }
                DisplayItem::PushScrollOffset { scroll_offset }
                    if *scroll_offset == elidex_plugin::Vector::<f32>::ZERO => {}
                DisplayItem::PushClip { rect, .. } => {
                    let rect = mapped(matrix, *rect);
                    let outer = clips.last();
                    clips.push(outer.map_or(rect, |outer| intersection(*outer, rect)));
                }
                DisplayItem::PopClip => assert!(clips.pop().is_some()),
                DisplayItem::SolidRect { rect, color } => {
                    let index = usize::from(color.r) * 256 + usize::from(color.g);
                    if color.b == 9 {
                        let (name, entity) = &self.nodes[index];
                        paint(name, *rect, Some(*entity));
                    } else {
                        paint("border", *rect, None);
                    }
                }
                DisplayItem::Image { painting_area, .. } => paint("image", *painting_area, None),
                // The marker is centered on the half of the ascent of the first line.
                DisplayItem::RoundedRect { rect, .. } => {
                    let top = rect.origin.y + rect.size.height / 2.0 - self.ascent() / 2.0;
                    let area = Rect::new(rect.origin.x, top, rect.size.width, 20.0);
                    paint("marker", area, None);
                }
                DisplayItem::Text { glyphs, .. } => {
                    // Lines that no flow has are drawn as one, with a glyph for each break.
                    let is_joined = glyphs.iter().any(|glyph| glyph.glyph_id == 0);
                    #[allow(clippy::cast_precision_loss)]
                    let width = if is_joined {
                        0.0
                    } else {
                        10.0 * glyphs.len() as f32
                    };
                    let start = glyphs[0].position;
                    let rect = Rect::new(start.x, start.y - self.ascent(), width, 20.0);
                    paint(if is_joined { "joined" } else { "t" }, rect, None);
                }
                // On the same stack as the transforms, as in the renderer.
                DisplayItem::PushScrollOffset { scroll_offset } => {
                    let (x, y) = (f64::from(scroll_offset.x), f64::from(scroll_offset.y));
                    matrices.push(mul_affine(matrix, [1.0, 0.0, 0.0, 1.0, -x, -y]));
                }
                DisplayItem::StrokedRoundedRect { .. }
                | DisplayItem::LinearGradient { .. }
                | DisplayItem::RadialGradient { .. }
                | DisplayItem::ConicGradient { .. }
                | DisplayItem::RoundedBorderRing { .. }
                | DisplayItem::StyledBorderSegment { .. }
                | DisplayItem::Frame { .. } => panic!("{item:?}"),
            }
        }
        assert_eq!((matrices.len(), clips.len()), (1, 0), "all is closed");
        out
    }

    fn ascent(&self) -> f32 {
        let font = self
            .fonts
            .query(&["Elidex Test Digits"], 400, fontdb::Style::Normal);
        let metrics = self.fonts.font_metrics(font.unwrap(), 20.0);
        metrics.unwrap().ascent
    }

    /// The name of the box that is hit, `-` for the container and what is around it.
    fn hit(&self, x: f32, y: f32) -> &str {
        let hit =
            elidex_layout::hit_test(&self.dom, Point::new(x, y)).map(|hit| hit.target.entity());
        let node = self.nodes.iter().find(|node| Some(node.1) == hit);
        node.map_or("-", |node| if node.0 == "M" { "-" } else { &node.0 })
    }

    /// Hit testing finds at each point the box whose background is on top there, as far as its
    /// clip shows it (CSS 2 §11.1.1). A box that has no background in the display list, as a
    /// plain inline one, stands for the box around it.
    fn wrong_hits(&self, painted: &[Painted]) -> Vec<String> {
        let painted: Vec<_> = painted
            .iter()
            .filter_map(|item| {
                Some((
                    item.clip
                        .map_or(item.rect, |clip| intersection(item.rect, clip)),
                    item.background?,
                ))
            })
            .collect();
        let mut wrong = Vec::new();
        let mut points = Vec::new();
        for x in 0..42_u8 {
            for y in 0..8_u8 {
                points.push((f32::from(x) * 20.0 - 13.3, f32::from(y) * 20.0 - 13.3));
            }
        }
        for (rect, _) in &painted {
            let (right, bottom) = (rect.right() - 0.6, rect.bottom() - 0.6);
            let (left, top) = (rect.origin.x + 0.6, rect.origin.y + 0.6);
            points.extend([(left, top), (right, top), (left, bottom), (right, bottom)]);
        }
        for (x, y) in points {
            let point = Point::new(x, y);
            let hit = elidex_layout::hit_test(&self.dom, point).map(|hit| hit.target.entity());
            let mut hit = hit;
            while let Some(entity) = hit {
                if painted.iter().any(|(_, at)| *at == entity) {
                    break;
                }
                hit = self.dom.flat_tree_parent(entity);
            }
            let on_top = painted.iter().rev().find(|(rect, _)| rect.contains(point));
            let on_top = on_top.map(|(_, at)| *at);
            let name = |entity: Option<Entity>| {
                let node = self.nodes.iter().find(|node| Some(node.1) == entity);
                node.map_or("-", |node| node.0.as_str())
            };
            if hit != on_top {
                let (hit, on_top) = (name(hit), name(on_top));
                wrong.push(format!("at {x},{y}: hit {hit}, painted {on_top}"));
            }
        }
        wrong
    }
}

fn intersection(a: Rect, b: Rect) -> Rect {
    let (left, top) = (a.origin.x.max(b.origin.x), a.origin.y.max(b.origin.y));
    let right = a.right().min(b.right()).max(left);
    let bottom = a.bottom().min(b.bottom()).max(top);
    Rect::new(left, top, right - left, bottom - top)
}

/// The smallest upright rectangle around a rectangle under a matrix.
fn mapped(m: [f64; 6], rect: Rect) -> Rect {
    let (left, top) = (f64::from(rect.origin.x), f64::from(rect.origin.y));
    let (right, bottom) = (f64::from(rect.right()), f64::from(rect.bottom()));
    let corners = [(left, top), (right, top), (left, bottom), (right, bottom)];
    let xs = corners.map(|(x, y)| m[0] * x + m[2] * y + m[4]);
    let ys = corners.map(|(x, y)| m[1] * x + m[3] * y + m[5]);
    let min = |values: [f64; 4]| values.into_iter().fold(f64::INFINITY, f64::min);
    let max = |values: [f64; 4]| values.into_iter().fold(f64::NEG_INFINITY, f64::max);
    #[allow(clippy::cast_possible_truncation)]
    let [x, y, right, bottom] = [min(xs), min(ys), max(xs), max(ys)].map(|value| value as f32);
    Rect::new(x, y, right - x, bottom - y)
}

/// Rounded to 0.01.
fn number(value: f32) -> f64 {
    (f64::from(value) * 100.0).round() / 100.0 + 0.0
}

fn rect(rect: Rect) -> String {
    let Rect { origin, size } = rect;
    let [x, y, width, height] = [origin.x, origin.y, size.width, size.height].map(number);
    format!("{x},{y} {width}x{height}")
}

/// What is painted, in its order: an entry for what follows each other under one clip. Of
/// blocks `b` and lines `t` it gives the place, an x that does not change once; of a line that
/// is not one digit long also the width; of borders the number.
fn report(painted: &[Painted]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut index = 0;
    let mut clip = None;
    while let Some(first) = painted.get(index) {
        if out.is_empty() || clip != first.clip {
            clip = first.clip;
            out.push(clip.map_or("no clip:".into(), |clip| format!("in {}:", rect(clip))));
        }
        let line = out.last_mut().unwrap();
        let same = painted[index..]
            .iter()
            .take_while(|item| item.what == first.what && item.clip == clip);
        let same: Vec<_> = same.map(|item| item.rect).collect();
        match first.what.as_str() {
            "border" => {
                write!(line, " {} borders", same.len()).unwrap();
                index += same.len();
            }
            "b" | "t" | "marker" | "joined" => {
                write!(line, " {}", first.what).unwrap();
                let mut x = None;
                for rect in &same {
                    let next = number(rect.origin.x);
                    if x != Some(next) {
                        write!(line, " {next}:").unwrap();
                        x = Some(next);
                    }
                    write!(line, " {}", number(rect.origin.y)).unwrap();
                    if first.what == "t" && number(rect.size.width) != 10.0 {
                        write!(line, " ({} wide)", number(rect.size.width)).unwrap();
                    }
                }
                index += same.len();
            }
            name => {
                write!(line, " {name} {}", rect(first.rect)).unwrap();
                index += 1;
            }
        }
        line.push(';');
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

    /// The container `M` with this style and content: what is painted, and that the same is hit.
    fn page(&mut self, page: &str, css: &str, content: Tree, want: &[&str]) {
        self.laid_out(page, &Page::laid_out(css, content), want);
    }

    fn laid_out(&mut self, page: &str, laid_out: &Page, want: &[&str]) {
        let painted = laid_out.paint();
        self.check(page, &report(&painted), want);
        self.check(
            &format!("{page}, hits"),
            &laid_out.wrong_hits(&painted),
            &[],
        );
    }

    #[track_caller]
    fn done(self) {
        assert!(self.0.is_empty(), "{}", self.0);
    }
}

#[test]
fn opacity_groups_each_fragment_with_its_own_children() {
    for css in [
        "opacity:.5",
        "opacity:.5;overflow:hidden;transform:rotate(180deg)",
    ] {
        let page = Page::laid_out(&filled(2), div("C", css, blocks(10)));
        let list = build_display_list(&page.dom, &page.fonts);
        let painted = page.painted(&list);
        let mut groups = Vec::new();
        let mut current = None;
        for item in &list.0 {
            match item {
                DisplayItem::PushOpacity { alpha } => {
                    assert_eq!(*alpha, 0.5);
                    assert!(current.replace(0).is_none());
                }
                DisplayItem::SolidRect { .. } => *current.as_mut().unwrap() += 1,
                DisplayItem::PopOpacity => groups.push(current.take().unwrap()),
                _ => {}
            }
        }
        assert_eq!(groups, [6, 6]);
        for (column, items) in painted.as_chunks::<6>().0.iter().enumerate() {
            assert_eq!(items[0].what, "C");
            let x = if column == 0 { 0. } else { 200. };
            assert!(items.iter().all(|p| p.rect.origin.x == x));
        }
    }
}

#[test]
fn nested_opacity_groups_follow_each_fragment() {
    let page = Page::laid_out(
        &filled(2),
        div("C", "opacity:.5", div("W", "opacity:.25", blocks(10))),
    );
    let list = build_display_list(&page.dom, &page.fonts);
    let fills: Vec<_> = list
        .grouped_items()
        .filter_map(|(item, groups)| {
            matches!(item, DisplayItem::SolidRect { .. }).then_some(groups)
        })
        .collect();
    let column = [vec![vec![0.5]], vec![vec![0.5, 0.25]; 6]].concat();
    assert_eq!(fills, [column.clone(), column].concat());
}

#[test]
fn open_inline_opacity_stays_inside_each_paragraph_fragment() {
    for extra in ["", ";overflow:hidden;transform:translateX(5px)"] {
        let content = span("S", "position:relative;opacity:0", lines(10));
        let para = node(
            "p",
            "P",
            &format!("margin:0;background:red;opacity:.5{extra}"),
            content,
        );
        let page = Page::laid_out(&filled(2), para);
        let list = build_display_list(&page.dom, &page.fonts);
        assert_nested(&list);
        let mut backgrounds = 0;
        let mut texts = 0;
        for (item, groups) in list.grouped_items() {
            match item {
                DisplayItem::SolidRect { color, .. } if *color == elidex_plugin::CssColor::RED => {
                    assert_eq!(groups, [0.5], "paragraph background {backgrounds}");
                    backgrounds += 1;
                }
                DisplayItem::Text { .. } => {
                    assert_eq!(groups, [0.5, 0.0], "line {texts}");
                    texts += 1;
                }
                _ => {}
            }
        }
        assert_eq!((backgrounds, texts), (2, 10));
        assert_eq!(
            list.iter()
                .filter(|i| matches!(i, DisplayItem::PushOpacity { alpha: 0.0 }))
                .count(),
            2
        );
    }
}

#[test]
fn contents_opacity_has_no_box_to_group() {
    let content = span(
        "S",
        "display:contents;opacity:0",
        node("b", "B", "", text("1")),
    );
    let page = Page::laid_out("", content);
    let list = build_display_list(&page.dom, &page.fonts);
    let groups: Vec<_> = list
        .grouped_items()
        .filter_map(|(item, groups)| matches!(item, DisplayItem::Text { .. }).then_some(groups))
        .collect();
    assert_eq!(groups, [Vec::<f32>::new()]);
}
