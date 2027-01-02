//! The max-content size is the same for an asker that reads only it and for one that reads the
//! min-content size too.

use super::column_flex_cross::{Page, VIEWPORT};
use super::output_census::fonts;
use super::*;
use crate::intrinsic::TRACK_MEASURES;
use elidex_layout_block::intrinsic::{content_sizes, max_content_size};
use elidex_layout_block::{LayoutEnv, NoProbe};
use std::fmt::Write as _;

/// The largest tree that is checked: each box is asked with all that is in it.
const MOST: usize = 300;

thread_local! {
    static CHECKED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Asks every element of a tree that a test laid out both ways. The check lays nothing out, so a
/// box across the writing mode counts zero, and it leaves the counters of the test as they are.
pub(in crate::layout) fn check(dom: &mut EcsDom, document: Entity, input: &LayoutInput<'_>) {
    let mut elements = vec![document];
    let mut next = 0;
    while let Some(&node) = elements.get(next) {
        elements.extend(dom.composed_children(node));
        next += 1;
        if elements.len() > MOST {
            return;
        }
    }
    let counted = TRACK_MEASURES.get();
    let mut env = LayoutEnv::from_input(input, DISPATCH);
    env.no_probe = NoProbe::Definite;
    let unknown = Size {
        width: None,
        height: None,
    };
    let mut wrong = String::new();
    elidex_layout_table::trace::paused(|| {
        for element in elements {
            let Some(style) = elidex_layout_block::try_get_style(dom, element) else {
                continue;
            };
            let both = content_sizes(dom, element, unknown, &env).max_content;
            let alone = max_content_size(dom, element, unknown, &env);
            CHECKED.set(CHECKED.get() + 1);
            if (both - alone).abs() > 0.001 {
                let display = style.display;
                write!(
                    wrong,
                    "\n  {element:?} {display:?}: {alone} alone, {both} with the min-content"
                )
                .unwrap();
            }
        }
    });
    TRACK_MEASURES.set(counted);
    assert!(wrong.is_empty(), "max-content:{wrong}");
}

fn text(page: &mut Page, parent: Entity, text: &str) {
    let node = page.dom.create_text_ownerless_fixture(text);
    assert!(page.dom.append_child(parent, node));
}

/// The width of `float`, laid out with the font whose `A` and space are 10px wide.
fn width_of(page: &mut Page, float: Entity) -> f32 {
    page.resolve_styles();
    layout_tree(&mut page.dom, VIEWPORT, &fonts());
    get_layout(&page.dom, float).content.size.width
}

const FONT: &str = "font-family:serif;font-size:20px";

/// The max-content size is no less than the min-content size (CSS Sizing 3 §2.1). An atomic with
/// a negative outer width takes from its line: 40 − 10 is less than the word alone, 40.
#[test]
fn a_negative_atomic_does_not_take_from_the_word_before_it() {
    let mut page = Page::new();
    let float = page.add(page.body, &format!("float:left;{FONT}"));
    text(&mut page, float, "AAAA");
    page.add(
        float,
        "display:inline-block;width:1px;height:5px;margin-right:-11px",
    );
    assert_eq!(width_of(&mut page, float), 40.);
}

/// The first line has 20 less, so the line of both boxes is 30. The second box alone, after a
/// soft wrap, is 40 (CSS Text 3 §8.1; CSS Sizing 3 §2.1): its min-content size is read.
#[test]
fn an_atomic_after_a_soft_wrap_does_not_have_the_negative_indent() {
    let mut page = Page::new();
    let float = page.add(page.body, &format!("float:left;text-indent:-20px;{FONT}"));
    page.add(float, "display:inline-block;width:10px;height:5px");
    let atomic = page.add(float, "display:inline-block;text-indent:0");
    text(&mut page, atomic, "AAAA");
    assert_eq!(width_of(&mut page, float), 40.);
}

/// The line is 20 + 10 − 40 + 20, less than one word.
#[test]
fn negative_word_spacing_does_not_make_the_line_narrower_than_a_word() {
    let mut page = Page::new();
    let float = page.add(page.body, &format!("float:left;word-spacing:-40px;{FONT}"));
    text(&mut page, float, "AA AA");
    assert_eq!(width_of(&mut page, float), 20.);
}

const BOXES: [&str; 14] = [
    "",
    "",
    "display:inline",
    "display:inline-block",
    "display:inline-block",
    "float:left",
    "float:right",
    "display:flex",
    "display:inline-flex;flex-wrap:wrap",
    "display:grid",
    "overflow:hidden",
    "column-count:2;column-gap:4px",
    "clear:left",
    "writing-mode:vertical-rl",
];

const EXTRAS: [&str; 20] = [
    "",
    "",
    "margin-right:-11px",
    "margin-left:-30px",
    "margin:0 -25px",
    "text-indent:-20px",
    "text-indent:20px hanging",
    "text-indent:-15px each-line",
    "text-indent:15px hanging each-line",
    "text-indent:0",
    "letter-spacing:-8px",
    "word-spacing:-35px",
    "width:40px",
    "width:50%",
    "min-width:35px",
    "max-width:25px",
    "max-width:50%",
    "padding:0 5px;border-left:3px solid",
    "white-space:nowrap",
    "white-space:pre-line",
];

const TEXTS: [&str; 5] = ["A", "AAAA", "AA AAAA A", " A AAA ", "AAA A\nAA AAAA"];

/// The numbers of one fixed sequence (a linear congruential generator).
struct Numbers(u64);

impl Numbers {
    fn below(&mut self, end: usize) -> usize {
        self.0 = (self.0.wrapping_mul(6_364_136_223_846_793_005)).wrapping_add(1);
        usize::try_from(self.0 >> 40).unwrap() % end
    }

    fn pick(&mut self, from: &[&'static str]) -> &'static str {
        from[self.below(from.len())]
    }

    fn fill(&mut self, page: &mut Page, parent: Entity, levels: usize) {
        for _ in 0..=self.below(4) {
            let extra = self.pick(&EXTRAS);
            let kind = self.below(if levels == 0 { 3 } else { 9 });
            match kind {
                0 => text(page, parent, self.pick(&TEXTS)),
                1 => {
                    page.add(
                        parent,
                        &format!("display:inline-block;width:10px;height:5px;{extra}"),
                    );
                }
                2 => {
                    let button = page.add_button(parent, &format!("display:inline-block;{extra}"));
                    text(page, button, self.pick(&TEXTS));
                }
                3 => {
                    let display = self.pick(&["display:table", "display:inline-table"]);
                    let table = page.add(parent, &format!("{display};{extra}"));
                    let row = page.add(table, "display:table-row");
                    for _ in 0..=self.below(2) {
                        let cell = page.add(row, "display:table-cell");
                        self.fill(page, cell, levels - 1);
                    }
                }
                _ => {
                    let css = format!("{};{extra}", self.pick(&BOXES));
                    let node = page.add(parent, &css);
                    self.fill(page, node, levels - 1);
                }
            }
        }
    }
}

/// [`check`] runs in the layout of each tree.
#[test]
fn the_max_content_does_not_depend_on_what_else_is_asked() {
    let fonts = fonts();
    let mut numbers = Numbers(1);
    CHECKED.set(0);
    for tree in 0..200 {
        let mut page = Page::new();
        let root = page.add(page.body, FONT);
        numbers.fill(&mut page, root, 3);
        page.resolve_styles();
        println!("tree {tree}: {}", page.rules);
        layout_tree(&mut page.dom, VIEWPORT, &fonts);
    }
    assert!(CHECKED.get() > 2000, "{}", CHECKED.get());
}
