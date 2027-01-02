//! Paged consume: a flow carrying one fragment per page paints only the fragment
//! whose `generation` matches the page being walked (`expected_generation`).

use super::*;

/// On the paged path (`expected_generation == Some(g)`), a flow carrying a
/// fragment per page paints ONLY the fragment whose `generation` matches the
/// page being walked — the render half of the I-paged per-page consume (D4).
#[test]
#[allow(unused_must_use)]
fn paged_consume_paints_only_matching_generation() {
    let (mut dom, div) = setup_block_element(
        elidex_plugin::ComputedStyle {
            display: elidex_plugin::Display::Block,
            font_family: test_font_family_strings(),
            ..Default::default()
        },
        elidex_plugin::LayoutBox {
            content: Rect::new(0.0, 0.0, 800.0, 40.0),
            layout_generation: 2,
            ..Default::default()
        },
    );
    let text = dom.create_text_ownerless_fixture("PageOnePageTwo");
    dom.append_child(div, text);

    // The run-start carries two fragments — one per page it spans.
    dom.world_mut().insert_one(
        text,
        InlineFlow {
            column_vertical: None,
            fragments: vec![
                InlineFragment {
                    heads: std::collections::HashMap::new(),
                    generation: 1,
                    column: None,
                    lines: vec![InlineFlowLine {
                        inline_end: 0.,
                        inline_origin: 0.,
                        boxes: elidex_ecs::InlineBoxStarts::new(),
                        block_start: 0.0,
                        block_size: 20.0,
                        justify_word_spacing: 0.0,
                        runs: vec![InlineFlowRun::Text {
                            entity: div,
                            text: "PageOne".to_string(),
                            inline_start: 0.0,
                            baseline: run_ascent(),
                        }],
                    }],
                },
                InlineFragment {
                    heads: std::collections::HashMap::new(),
                    generation: 2,
                    column: None,
                    lines: vec![InlineFlowLine {
                        inline_end: 0.,
                        inline_origin: 0.,
                        boxes: elidex_ecs::InlineBoxStarts::new(),
                        block_start: 0.0,
                        block_size: 20.0,
                        justify_word_spacing: 0.0,
                        runs: vec![InlineFlowRun::Text {
                            entity: div,
                            text: "PageTwo".to_string(),
                            inline_start: 0.0,
                            baseline: run_ascent(),
                        }],
                    }],
                },
            ],
        },
    );

    let dl = second_page(&dom, div);

    // Exactly the page-2 fragment paints: one Text item (page 1 is filtered out).
    let items = text_item_glyphs(&dl);
    assert_eq!(
        items.len(),
        1,
        "only the generation-2 fragment paints on page 2, not generation-1"
    );
}

/// Paint `div` as on page 2.
fn second_page(dom: &EcsDom, div: elidex_ecs::Entity) -> crate::display_list::DisplayList {
    let font_db = elidex_text::FontDatabase::new();
    let mut dl = crate::display_list::DisplayList::default();
    let mut ctx = PaintContext {
        dom,
        output: crate::builder::Output {
            sites: None,
            font_db: &font_db,
            caret_visible: false,
        },
        dl: &mut dl,
        scroll_offset: elidex_plugin::Vector::<f32>::ZERO,
        counter_state: elidex_style::counter::CounterState::new(),
        paged: true,
        canvas_source: None,
        screen_root: None,
        expected_generation: Some(2),
        continuation_entities: None,
        columns: super::super::super::columns::PaintColumns::default(),
        open: Vec::new(),
        clipped_groups: Vec::new(),
    };
    let perspective = elidex_plugin::transform_math::Perspective::default();
    walk(&mut ctx, div, 0, &perspective, false, None);
    dl
}

/// A flow without a fragment of this page has nothing to paint on it. A run without a flow is
/// painted from the DOM.
#[test]
fn a_flow_of_another_page_is_not_a_missing_flow() {
    for (has_flow, count) in [(true, 0), (false, 1)] {
        let (mut dom, div) = setup_block_element(
            elidex_plugin::ComputedStyle {
                display: elidex_plugin::Display::Block,
                font_family: test_font_family_strings(),
                ..Default::default()
            },
            elidex_plugin::LayoutBox {
                content: Rect::new(0.0, 0.0, 800.0, 40.0),
                layout_generation: 2,
                ..Default::default()
            },
        );
        let text = dom.create_text_ownerless_fixture("one");
        assert!(dom.append_child(div, text));
        if has_flow {
            let line = InlineFlowLine {
                inline_origin: 0.,
                inline_end: 0.0,
                boxes: elidex_ecs::InlineBoxStarts::new(),
                block_start: 0.0,
                block_size: 20.0,
                justify_word_spacing: 0.0,
                runs: vec![InlineFlowRun::Text {
                    entity: div,
                    text: "one".to_string(),
                    inline_start: 0.0,
                    baseline: run_ascent(),
                }],
            };
            let fragments = vec![InlineFragment {
                heads: std::collections::HashMap::new(),
                generation: 1,
                column: None,
                lines: vec![line],
            }];
            let flow = InlineFlow {
                column_vertical: None,
                fragments,
            };
            dom.world_mut().insert_one(text, flow).unwrap();
        }
        let dl = second_page(&dom, div);
        assert_eq!(text_item_glyphs(&dl).len(), count, "flow: {has_flow}");
    }
}
