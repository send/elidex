//! CSS 2 Appendix E.2 step 7.2.1: each line paints behind its own text.
use super::*;
use elidex_ecs::{InlineBoxStart, NonAtomicInlineBox, Placement};
use elidex_plugin::{ComputedStyle, CssColor, Display, InlineClientRects, LayoutBox};

#[test]
fn overlapping_lines_interleave_backgrounds_with_text_inside_opacity() {
    let (mut dom, parent) = setup_block_element(
        ComputedStyle {
            display: Display::Block,
            ..Default::default()
        },
        LayoutBox {
            content: Rect::new(0., 0., 100., 50.),
            ..Default::default()
        },
    );
    let span = dom.create_element_ownerless_fixture("mark", Attributes::default());
    assert!(dom.append_child(parent, span));
    dom.world_mut()
        .insert_one(
            span,
            ComputedStyle {
                display: Display::Inline,
                font_family: test_font_family_strings(),
                opacity: 0.5,
                background_color: CssColor::RED,
                ..Default::default()
            },
        )
        .unwrap();
    let text = dom.create_text_ownerless_fixture("AB");
    assert!(dom.append_child(span, text));
    let lines = [Rect::new(0., 0., 80., 20.), Rect::new(0., 10., 20., 20.)];
    let flow = InlineFlow::single(
        0,
        lines
            .iter()
            .enumerate()
            .map(|(fragment, rect)| InlineFlowLine {
                boxes: vec![InlineBoxStart {
                    element: span,
                    fragment,
                    before_run: 0,
                }],
                block_start: rect.origin.y,
                block_size: 10.,
                justify_word_spacing: 0.,
                runs: vec![InlineFlowRun::Text {
                    entity: span,
                    text: ["A", "B"][fragment].into(),
                    inline_start: 0.,
                }],
            })
            .collect(),
    );
    let placed = Placement::Definitive;
    dom.begin_layout_pass();
    dom.put_output(span, NonAtomicInlineBox, placed);
    dom.put_output(
        span,
        LayoutBox {
            content: Rect::new(0., 0., 80., 30.),
            ..Default::default()
        },
        placed,
    );
    dom.put_output(span, InlineClientRects(lines.to_vec()), placed);
    dom.put_output(span, flow, placed);
    let dl = build_display_list(&dom, &elidex_text::FontDatabase::new());
    let mut boxes = Vec::new();
    let order: String =
        dl.0.iter()
            .filter_map(|item| match item {
                DisplayItem::SolidRect { rect, color } if *color == CssColor::RED => {
                    boxes.push(*rect);
                    Some('B')
                }
                DisplayItem::Text { .. } => Some('T'),
                DisplayItem::PushOpacity { .. } => Some('('),
                DisplayItem::PopOpacity => Some(')'),
                _ => None,
            })
            .collect();
    assert_eq!(boxes, lines);
    assert_eq!(order, "(BTBT)");
}
