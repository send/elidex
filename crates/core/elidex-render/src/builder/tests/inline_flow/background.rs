//! CSS 2 Appendix E.2 step 7.2.1: each line paints behind its own text.
use super::*;
use elidex_ecs::{InlineBoxStart, Placement};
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
                inline_end: rect.size.width,
                inline_origin: 0.,
                boxes: vec![InlineBoxStart {
                    next: None,
                    geometry_only: false,
                    element: span,
                    rect: Rect::new(0., 0., rect.size.width, rect.size.height),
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
                    baseline: run_ascent(),
                }],
            })
            .collect(),
    );
    let placed = Placement::Definitive;
    dom.begin_layout_pass();
    dom.put_output(
        span,
        LayoutBox {
            content: Rect::new(0., 0., 80., 30.),
            ..Default::default()
        },
        placed,
    );
    // A shift of the flow leaves the client rectangles at their old position.
    let stale = lines.map(|mut r| {
        r.origin.y += 10.;
        r
    });
    dom.put_output(span, InlineClientRects(stale.to_vec()), placed);
    dom.put_output(span, flow, placed);
    let dl = build_display_list(&dom, &elidex_text::FontDatabase::new());
    let (boxes, order) = red_boxes_and_order(&dl);
    assert_eq!(boxes, lines);
    assert_eq!(order, "(BTBT)");

    elidex_layout_block::block::shift_descendants(
        &mut dom,
        &[span],
        elidex_plugin::Vector::new(7., 12.),
        false,
    );
    let moved = build_display_list(&dom, &elidex_text::FontDatabase::new());
    assert_eq!(
        red_boxes_and_order(&moved).0,
        [Rect::new(7., 12., 80., 20.), Rect::new(7., 22., 20., 20.)]
    );

    // A legacy text run has no matching flow geometry even if a box remains.
    let _ = dom.take_output::<InlineFlow>(span, placed);
    let legacy = build_display_list(&dom, &elidex_text::FontDatabase::new());
    assert_eq!(red_boxes_and_order(&legacy).1, "(T)");
}

fn red_boxes_and_order(dl: &crate::display_list::DisplayList) -> (Vec<Rect>, String) {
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
    (boxes, order)
}

#[test]
fn positioned_layer_paints_the_background_only_in_its_own_run() {
    use super::positioned::{paint, Case};
    let flow = paint(Case::Flow);
    let (boxes, order) = red_boxes_and_order(&flow);
    assert_eq!(boxes.len(), 1);
    assert_eq!(order, "TBT");
    let items = text_item_glyphs(&flow);
    assert!(items[1][0].position.x > items[0][0].position.x);

    let legacy = paint(Case::Legacy);
    assert_eq!(red_boxes_and_order(&legacy).1, "TT");
    let items = text_item_glyphs(&legacy);
    assert!((items[1][0].position.y - items[0][0].position.y - 12.).abs() < 0.01);
    for case in [
        Case::Isolated,
        Case::IsolatedZ,
        Case::Atomic,
        Case::Contents,
    ] {
        let dl = paint(case);
        assert!(red_boxes_and_order(&dl).0.is_empty(), "{case:?}");
    }
}

/// A forced empty line has a client rectangle but no background start.
/// Every subsequent background still belongs just before its own text.
fn check_after_empty_line(text: &str, painted: &[usize]) {
    use elidex_plugin::{LineHeight, Point, WhiteSpace};
    let fonts = elidex_text::FontDatabase::new();
    let style = ComputedStyle {
        display: Display::Block,
        white_space: WhiteSpace::Pre,
        font_family: test_font_family_strings(),
        line_height: LineHeight::Px(32.),
        ..Default::default()
    };
    let (mut dom, parent) = setup_block_element(style.clone(), LayoutBox::default());
    let mark = dom.create_element_ownerless_fixture("mark", Attributes::default());
    assert!(dom.append_child(parent, mark));
    dom.world_mut()
        .insert_one(
            mark,
            ComputedStyle {
                display: Display::Inline,
                background_color: CssColor::RED,
                ..style
            },
        )
        .unwrap();
    let node = dom.create_text_ownerless_fixture(text);
    assert!(dom.append_child(mark, node));

    let _ = elidex_layout_block::block::layout_block(&mut dom, parent, 200., Point::ZERO, &fonts);
    let dl = build_display_list(&dom, &fonts);
    let (boxes, order) = red_boxes_and_order(&dl);
    let lines = dom.inline_rects(mark, Some(0)).unwrap();
    assert_eq!(lines.len(), painted.len() + 1);
    assert!(lines[1].size.width.abs() < 0.01);
    let expected: Vec<_> = painted.iter().map(|&i| lines[i]).collect();
    assert_eq!(
        boxes, expected,
        "backgrounds after an empty line, order {order}"
    );
    assert_eq!(order, "BT".repeat(painted.len()));
    let glyphs = text_item_glyphs(&dl);
    for (rect, run) in boxes.iter().zip(glyphs) {
        assert_eq!(run.len(), 1);
        let baseline = run[0].position.y;
        assert!(rect.origin.y <= baseline && baseline <= rect.bottom());
    }
}

#[test]
fn background_after_empty_line_at_end() {
    check_after_empty_line("A\n\nB", &[0, 2]);
}

#[test]
fn background_after_empty_line_with_another_line() {
    check_after_empty_line("A\n\nB\nC", &[0, 2, 3]);
}

/// Boxless ancestors leave the mark in the enclosing flow (CSS Display 3 §2.5).
#[test]
fn positioned_contents_keeps_the_background_in_the_enclosing_run() {
    use crate::builder::paint::InlineBackgrounds;
    use elidex_plugin::{Point, Position};

    let fonts = elidex_text::FontDatabase::new();
    for depth in [1, 2] {
        let style = ComputedStyle {
            display: Display::Block,
            font_family: test_font_family_strings(),
            ..Default::default()
        };
        let (mut dom, parent) = setup_block_element(style.clone(), LayoutBox::default());
        let mut child = |owner, display, position, background_color| {
            let node = dom.create_element_ownerless_fixture("span", Attributes::default());
            assert!(dom.append_child(owner, node));
            dom.world_mut()
                .insert_one(
                    node,
                    ComputedStyle {
                        display,
                        position,
                        background_color,
                        ..style.clone()
                    },
                )
                .unwrap();
            node
        };
        let outer = child(
            parent,
            Display::Inline,
            Position::Static,
            CssColor::TRANSPARENT,
        );
        let mut wrapper = outer;
        for _ in 0..depth {
            wrapper = child(
                wrapper,
                Display::Contents,
                Position::Relative,
                CssColor::TRANSPARENT,
            );
        }
        let mark = child(wrapper, Display::Inline, Position::Static, CssColor::RED);
        let text = dom.create_text_ownerless_fixture("A");
        assert!(dom.append_child(mark, text));
        let _ =
            elidex_layout_block::block::layout_block(&mut dom, parent, 200., Point::ZERO, &fonts);
        assert!(dom.output::<InlineFlow>(outer).is_some());
        let dl = build_display_list(&dom, &fonts);
        assert_eq!(red_boxes_and_order(&dl).1, "BT", "depth {depth}");

        // The walk must still stop at a positioned box beyond the wrappers.
        dom.world_mut()
            .get::<&mut ComputedStyle>(outer)
            .unwrap()
            .position = Position::Relative;
        assert!(!InlineBackgrounds::in_run(&dom, parent, mark));
        assert!(InlineBackgrounds::in_run(&dom, outer, mark));
    }
}
