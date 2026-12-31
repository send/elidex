//! Where the glyphs of a run and the box around them are on a page that layout made: each run
//! at the ascent of its own font below its line, a rectangle at the top of its line, and both
//! moved together with the line.

use super::*;
use elidex_ecs::{EcsDom, Entity};
use elidex_plugin::{
    ComputedStyle, CssColor, Display, InlineClientRects, LayoutBox, Size, Vector, WritingMode,
};
use elidex_text::{FontDatabase, ShapeAxis};

const VIEWPORT: Size = Size {
    width: 800.0,
    height: 600.0,
};

/// A digit and a space are half an em wide. Every line is 30px high.
const BODY: &str = "margin:0;font-family:'Elidex Test Digits';font-size:20px;line-height:30px";

struct Doc {
    dom: EcsDom,
    fonts: FontDatabase,
    block: Entity,
}

impl Doc {
    /// A block with this style in the body.
    fn new(css: &str) -> Self {
        let mut dom = EcsDom::new();
        let document = dom.create_document_root();
        let body = dom.create_element_ownerless_fixture("body", Attributes::default());
        assert!(dom.append_child(document, body));
        dom.set_attribute(body, "style", BODY);
        let fonts =
            FontDatabase::from_fixture(include_bytes!("../../../../tests/fixtures/digits.ttf"));
        let mut doc = Self {
            dom,
            fonts,
            block: body,
        };
        doc.block = doc.element(body, "div", css);
        doc
    }

    fn element(&mut self, parent: Entity, tag: &str, css: &str) -> Entity {
        let element = self
            .dom
            .create_element_ownerless_fixture(tag, Attributes::default());
        assert!(self.dom.append_child(parent, element));
        self.dom.set_attribute(element, "style", css);
        element
    }

    fn text(&mut self, parent: Entity, text: &str) {
        let node = self.dom.create_text_ownerless_fixture(text);
        assert!(self.dom.append_child(parent, node));
    }

    fn lay_out(&mut self) {
        elidex_style::resolve_styles(&mut self.dom, &[], VIEWPORT);
        elidex_layout::layout_tree(&mut self.dom, VIEWPORT, &self.fonts);
    }

    fn paint(&self) -> crate::display_list::DisplayList {
        build_display_list(&self.dom, &self.fonts)
    }

    /// Ascent, and ascent and descent together, of the font at this size.
    fn metrics(&self, size: f32) -> (f32, f32) {
        let style = fontdb::Style::Normal;
        let font = self.fonts.query(&["Elidex Test Digits"], 400, style);
        let metrics = self.fonts.font_metrics(font.unwrap(), size).unwrap();
        (metrics.ascent, metrics.ascent - metrics.descent)
    }
}

/// The place of the first glyph of each run.
fn pens(dl: &crate::display_list::DisplayList) -> Vec<(f32, f32)> {
    text_item_glyphs(dl)
        .iter()
        .map(|glyphs| (glyphs[0].position.x, glyphs[0].position.y))
        .collect()
}

fn moved(pens: &[(f32, f32)], x: f32, y: f32) -> Vec<(f32, f32)> {
    pens.iter().map(|pen| (pen.0 + x, pen.1 + y)).collect()
}

fn check_pens(got: &[(f32, f32)], want: &[(f32, f32)]) {
    assert_eq!(got.len(), want.len(), "{got:?} for {want:?}");
    let near = |a: f32, b: f32| (a - b).abs() < 0.01;
    let mut pairs = got.iter().zip(want);
    assert!(
        pairs.all(|(a, b)| near(a.0, b.0) && near(a.1, b.1)),
        "{got:?} for {want:?}"
    );
}

/// The rectangles of `span` and its background are `want`.
fn check_rects(doc: &Doc, span: Entity, want: &[Rect]) {
    let rects = match doc.dom.output::<InlineClientRects>(span) {
        Some(rects) => rects.0.clone(),
        None => vec![doc.dom.output::<LayoutBox>(span).unwrap().content],
    };
    assert_eq!(rects, want);
    let list = doc.paint();
    let painted: Vec<_> = list
        .iter()
        .filter_map(|item| match item {
            DisplayItem::SolidRect { rect, color } if *color == CssColor::RED => Some(*rect),
            _ => None,
        })
        .collect();
    assert_eq!(painted, want);
}

#[test]
fn the_box_of_a_span_is_at_the_top_of_each_of_its_lines() {
    let mut doc = Doc::new("width:60px");
    let block = doc.block;
    doc.text(block, "12");
    let span = doc.element(block, "span", "background:red");
    doc.text(span, "34 56");
    doc.text(block, "7");
    let (ascent, height) = doc.metrics(20.0);

    doc.lay_out();
    let want = [
        Rect::new(20.0, 0.0, 30.0, height),
        Rect::new(0.0, 30.0, 20.0, height),
    ];
    // The space at the end of the first line hangs in the box.
    check_rects(&doc, span, &want);
    let line = 30.0 + ascent;
    check_pens(
        &pens(&doc.paint()),
        &[(0.0, ascent), (20.0, ascent), (0.0, line), (20.0, line)],
    );

    doc.dom.set_attribute(block, "style", "width:200px");
    doc.lay_out();
    check_rects(&doc, span, &[Rect::new(20.0, 0.0, 50.0, height)]);
    check_pens(
        &pens(&doc.paint()),
        &[(0.0, ascent), (20.0, ascent), (70.0, ascent)],
    );
}

/// The text of an element without a box is larger than the font of the box around it.
#[test]
fn the_box_of_a_span_has_its_own_font_around_a_contents_element() {
    let mut doc = Doc::new("");
    let block = doc.block;
    let span = doc.element(block, "span", "background:red");
    doc.text(span, "1");
    let css = "display:contents;font-size:40px;line-height:30px";
    let contents = doc.element(span, "span", css);
    doc.text(contents, "2");
    doc.text(span, "3");
    doc.lay_out();
    let (small, height) = doc.metrics(20.0);
    let (large, _) = doc.metrics(40.0);
    check_rects(&doc, span, &[Rect::new(0.0, 0.0, 40.0, height)]);
    check_pens(
        &pens(&doc.paint()),
        &[(0.0, small), (10.0, large), (30.0, small)],
    );
}

/// Four lines, with a larger digit on the first and on the third.
fn four_lines() -> Doc {
    let mut doc = Doc::new("");
    let block = doc.element(doc.block, "div", "white-space:pre");
    for lines in ["2\n3\n", "5\n6"] {
        let span = doc.element(block, "span", "font-size:40px");
        doc.text(span, "1");
        doc.text(block, lines);
    }
    doc
}

/// Without a break, and the runs on the first two lines.
fn unbroken() -> (Vec<(f32, f32)>, usize) {
    let mut doc = four_lines();
    doc.lay_out();
    let pens = pens(&doc.paint());
    let (small, large) = (doc.metrics(20.0).0, doc.metrics(40.0).0);
    let line = |top: f32| {
        [
            (0.0, top + large),
            (20.0, top + small),
            (0.0, top + 30.0 + small),
        ]
    };
    check_pens(&pens, &[line(0.0), line(60.0)].concat());
    (pens, 3)
}

#[test]
fn runs_of_two_sizes_move_together_with_a_shifted_block() {
    let mut doc = four_lines();
    doc.lay_out();
    let before = pens(&doc.paint());
    let block = doc.block;
    let delta = Vector::new(7.0, 12.0);
    elidex_layout_block::block::shift_descendants(&mut doc.dom, &[block], delta, false);
    check_pens(&pens(&doc.paint()), &moved(&before, 7.0, 12.0));
}

#[test]
fn runs_of_two_sizes_move_together_to_the_next_page() {
    let (whole, first) = unbroken();
    let mut doc = four_lines();
    elidex_style::resolve_styles(&mut doc.dom, &[], VIEWPORT);
    let pages = elidex_style::page::fixture(400.0, 60.0, 0.0, "");
    let lists = build_paged_display_lists_interleaved(&mut doc.dom, &doc.fonts, &pages).pages;
    assert_eq!(lists.len(), 2);
    check_pens(&pens(&lists[0]), &whole[..first]);
    check_pens(&pens(&lists[1]), &moved(&whole[first..], 0.0, -60.0));
}

#[test]
fn runs_of_two_sizes_move_together_to_the_next_column() {
    let (whole, first) = unbroken();
    let mut doc = four_lines();
    let css = "columns:2;column-gap:0;column-fill:auto;width:400px;height:60px";
    doc.dom.set_attribute(doc.block, "style", css);
    doc.lay_out();
    let next = moved(&whole[first..], 200.0, -60.0);
    check_pens(&pens(&doc.paint()), &[&whole[..first], &next].concat());
}

const FACES: [&[u8]; 2] = [
    include_bytes!("../../../../../../text/elidex-shaping/tests/fixtures/latin.ttf"),
    include_bytes!("../../../../../../text/elidex-shaping/tests/fixtures/kana.ttf"),
];
const BLOCK_START: f32 = 30.0;

/// Text runs on one line of a flow that is made by hand, each with its `baseline`: the glyphs
/// of each painted item.
fn by_hand(
    fonts: &FontDatabase,
    writing_mode: WritingMode,
    runs: &[(&str, f32)],
) -> Vec<Vec<crate::display_list::GlyphEntry>> {
    let style = ComputedStyle {
        display: Display::Block,
        font_family: vec!["serif".into(), "Kana".into()],
        writing_mode,
        ..Default::default()
    };
    let (mut dom, block) = setup_block_element(style, LayoutBox::default());
    let node = dom.create_text_ownerless_fixture("x");
    assert!(dom.append_child(block, node));
    let runs = runs.iter().map(|&(text, baseline)| InlineFlowRun::Text {
        entity: block,
        text: text.into(),
        inline_start: 0.0,
        baseline,
    });
    let line = InlineFlowLine {
        inline_end: 0.0,
        inline_origin: 0.0,
        boxes: elidex_ecs::InlineBoxStarts::new(),
        block_start: BLOCK_START,
        block_size: 20.0,
        justify_word_spacing: 0.0,
        runs: runs.collect(),
    };
    let flow = InlineFlow::single(0, vec![line]);
    dom.world_mut().insert_one(node, flow).unwrap();
    let list = build_display_list(&dom, fonts);
    text_item_glyphs(&list).into_iter().cloned().collect()
}

/// The ascent of the first font at the size of [`by_hand`], and the first glyph of `text`
/// shaped on this axis.
fn shaped(fonts: &FontDatabase, text: &str, axis: ShapeAxis) -> (f32, elidex_text::ShapedGlyph) {
    let params = elidex_text::TextMeasureParams {
        families: &["serif", "Kana"],
        font_size: ComputedStyle::default().font_size,
        weight: 400,
        style: fontdb::Style::Normal,
        letter_spacing: 0.0,
        word_spacing: 0.0,
    };
    let shaped = elidex_text::shape_runs(fonts, &params, text, axis).unwrap();
    (shaped.metrics.ascent, shaped.runs[0].glyphs[0])
}

fn heights(items: &[Vec<crate::display_list::GlyphEntry>]) -> Vec<f32> {
    let glyphs = items.iter().flatten();
    glyphs.map(|glyph| glyph.position.y).collect()
}

/// The baseline is 7px below the ascent, where no reader can get it from the font.
#[test]
fn horizontal_glyphs_are_at_the_baseline_of_their_run() {
    let fonts = FontDatabase::from_fixtures(&FACES, "Straße Å");
    let (ascent, _) = shaped(&fonts, "A", ShapeAxis::Horizontal);
    let y = |baseline: f32| BLOCK_START + baseline;
    let (low, lower) = (ascent + 7.0, ascent + 9.0);
    let paint = |runs: &[(&str, f32)]| by_hand(&fonts, WritingMode::HorizontalTb, runs);

    let items = paint(&[("A", low), ("B", lower)]);
    assert_eq!(heights(&items), [y(low), y(lower)]);

    // One run in two faces, in three spans: three items.
    let items = paint(&[("Aあ漢B", low)]);
    assert_eq!(items.len(), 3);
    assert_eq!(heights(&items), [y(low); 4]);

    // Painted from the second run to the first.
    let items = paint(&[("אא", low), ("ב", lower)]);
    assert_eq!(items.iter().map(Vec::len).collect::<Vec<_>>(), [1, 2]);
    assert_eq!(heights(&items), [y(lower), y(low), y(low)]);
}

#[test]
fn vertical_glyphs_are_around_the_baseline_of_their_run() {
    let fonts = FontDatabase::from_fixtures(&FACES, "Straße Å");
    let (ascent, _) = shaped(&fonts, "A", ShapeAxis::Horizontal);
    let baseline = ascent + 7.0;
    for mode in [WritingMode::VerticalRl, WritingMode::VerticalLr] {
        let axis = ShapeAxis::from_mode(mode, ComputedStyle::default().text_orientation);
        for text in ["A", "あ"] {
            let (_, glyph) = shaped(&fonts, text, axis);
            let items = by_hand(&fonts, mode, &[(text, baseline)]);
            let x = BLOCK_START + baseline + glyph.x_offset;
            assert_eq!(items[0][0].position.x, x, "{text} in {mode:?}");
        }
    }
}
