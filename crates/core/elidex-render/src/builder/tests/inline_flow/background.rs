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
                }]
                .into(),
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

#[test]
fn legacy_skips_a_positioned_subtree_painted_by_its_own_layer() {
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
    let mut child = |parent, position, background_color| {
        let e = dom.create_element_ownerless_fixture("span", Attributes::default());
        assert!(dom.append_child(parent, e));
        dom.world_mut()
            .insert_one(
                e,
                ComputedStyle {
                    display: Display::Inline,
                    position,
                    background_color,
                    font_family: test_font_family_strings(),
                    ..Default::default()
                },
            )
            .unwrap();
        dom.put_output(
            e,
            LayoutBox {
                content: Rect::new(0., 0., 40., 20.),
                ..Default::default()
            },
            Placement::Definitive,
        );
        dom.put_output(e, NonAtomicInlineBox, Placement::Definitive);
        e
    };
    use elidex_plugin::Position::{Relative, Static};
    let outer = child(parent, Static, CssColor::TRANSPARENT);
    let positioned = child(outer, Relative, CssColor::TRANSPARENT);
    let mark = child(positioned, Static, CssColor::RED);
    let text = dom.create_text_ownerless_fixture("B");
    assert!(dom.append_child(mark, text));
    let dl = build_display_list(&dom, &elidex_text::FontDatabase::new());
    assert_eq!(text_item_glyph_counts(&dl), [1]);
    assert_eq!(
        dl.0.iter()
            .filter(
                |item| matches!(item, DisplayItem::SolidRect {color,..} if *color == CssColor::RED)
            )
            .count(),
        1
    );
}
