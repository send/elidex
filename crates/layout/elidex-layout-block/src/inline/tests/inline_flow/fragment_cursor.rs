//! Source positions across forced and soft line breaks.
use super::fragment::cursor_fixture;
use super::*;
use elidex_ecs::InlineFlow;

#[test]
fn fragment_cursor_keeps_original_nodes_across_collapse_transform_and_atomics() {
    use crate::source_progress::SourcePosition;
    let (mut dom, parent, first, style, font_db) = cursor_fixture("A   ");
    let empty = dom.create_element_ownerless_fixture("span", Attributes::default());
    let nested = dom.create_element_ownerless_fixture("span", Attributes::default());
    let word = dom.create_text_ownerless_fixture("   ß  C ");
    let atomic = dom.create_element_ownerless_fixture("img", Attributes::default());
    let last = dom.create_text_ownerless_fixture("D");
    dom.append_child(parent, empty);
    dom.append_child(parent, nested);
    dom.append_child(nested, word);
    dom.append_child(parent, atomic);
    dom.append_child(parent, last);
    dom.world_mut()
        .insert_one(
            empty,
            ComputedStyle {
                padding: elidex_plugin::EdgeSizes {
                    left: elidex_plugin::Dimension::Length(1.0),
                    ..Default::default()
                },
                ..style.clone()
            },
        )
        .unwrap();
    dom.world_mut()
        .insert_one(
            nested,
            ComputedStyle {
                text_transform: elidex_plugin::TextTransform::Uppercase,
                ..style.clone()
            },
        )
        .unwrap();
    dom.world_mut()
        .insert_one(
            atomic,
            ComputedStyle {
                display: elidex_plugin::Display::InlineBlock,
                width: elidex_plugin::Dimension::Length(10.0),
                height: elidex_plugin::Dimension::Length(10.0),
                ..style
            },
        )
        .unwrap();
    let children = dom.composed_children(parent);
    let mut progress = None;
    for (i, expected) in ["A", "SS", "C", "", "D"].into_iter().enumerate() {
        let frag = InlineFragConstraint {
            available_block: 0.0,
            orphans: 1,
            widows: 1,
            progress,
            fragmentation_type: crate::FragmentationType::Page,
        };
        progress = layout_inline_context_fragmented(
            &mut dom,
            &children,
            1.0,
            Some(1.0),
            parent,
            None,
            None,
            Point::ZERO,
            &env(&font_db),
            Some(&frag),
        )
        .continuation;
        let flow = dom.world().get::<&InlineFlow>(first).unwrap();
        let runs = &flow.fragments[0].lines[0].runs;
        let text: String = runs.iter().filter_map(|r| r.text()).collect();
        assert_eq!(text.trim_end(), expected);
        if i == 3 {
            assert!(
                matches!(runs[0],elidex_ecs::InlineFlowRun::AtomicBox {entity,..} if entity==atomic)
            );
        }
        if let Some(cursor) = &progress {
            assert!(cursor.is_finished(parent, first));
            assert!(cursor.is_finished(parent, empty));
            assert!(cursor.covers(
                parent,
                word,
                crate::source_progress::SourcePosition::byte(0)..SourcePosition::byte(if i == 0 {
                    3
                } else {
                    7
                })
            ));
            assert_eq!(cursor.is_finished(parent, atomic), i >= 3);
        }
    }
    assert!(progress.is_none());
}

#[test]
fn fragment_cursor_keeps_zero_height_committed_line_and_geometry() {
    let (mut dom, parent, _, style, font_db) = cursor_fixture("");
    let mut nodes = Vec::new();
    for (word, height) in [("A", 16.0), ("B", 0.0), ("C", 16.0)] {
        let span = dom.create_element_ownerless_fixture("span", Attributes::default());
        let text = dom.create_text_ownerless_fixture(word);
        dom.append_child(parent, span);
        dom.append_child(span, text);
        dom.world_mut()
            .insert_one(
                span,
                ComputedStyle {
                    line_height: elidex_plugin::LineHeight::Px(height),
                    ..style.clone()
                },
            )
            .unwrap();
        nodes.push((span, text));
    }
    let children = dom.composed_children(parent);
    let key = children[0];
    let mut progress = None;
    for expected in ["AB", "C"] {
        let frag = InlineFragConstraint {
            available_block: 16.0,
            orphans: 1,
            widows: 1,
            progress,
            fragmentation_type: crate::FragmentationType::Page,
        };
        progress = layout_inline_context_fragmented(
            &mut dom,
            &children,
            1.0,
            Some(1.0),
            parent,
            None,
            None,
            Point::ZERO,
            &env(&font_db),
            Some(&frag),
        )
        .continuation;
        let flow = dom.world().get::<&InlineFlow>(key).unwrap();
        let lines = &flow.fragments[0].lines;
        let words: String = lines
            .iter()
            .flat_map(|l| &l.runs)
            .filter_map(|r| r.text())
            .collect();
        assert_eq!(words, expected);
        if expected == "AB" {
            let cursor = progress.as_ref().unwrap();
            assert!(cursor.is_finished(parent, nodes[1].1));
            assert!(!cursor.is_finished(parent, nodes[2].1));
            assert_eq!((lines[1].block_start, lines[1].block_size), (16.0, 0.0));
            assert_eq!(
                dom.world()
                    .get::<&elidex_plugin::LayoutBox>(nodes[1].0)
                    .unwrap()
                    .content
                    .origin
                    .y,
                16.0
            );
            assert!(dom
                .world()
                .get::<&elidex_plugin::LayoutBox>(nodes[2].0)
                .is_err());
        }
    }
    assert!(progress.is_none());
}

#[test]
fn fragment_cursor_tracks_forced_then_soft_break() {
    let (mut dom, parent, key, mut style, font_db) = cursor_fixture("a\nß c");
    style.white_space = elidex_plugin::WhiteSpace::PreWrap;
    style.text_transform = elidex_plugin::TextTransform::Uppercase;
    dom.world_mut().insert_one(parent, style).unwrap();
    let mut progress = None;
    for expected in ["A", "SS", "C"] {
        let frag = InlineFragConstraint {
            available_block: 1.0,
            orphans: 1,
            widows: 1,
            progress,
            fragmentation_type: crate::FragmentationType::Page,
        };
        progress = layout_inline_context_fragmented(
            &mut dom,
            &[key],
            1.0,
            Some(1.0),
            parent,
            None,
            None,
            Point::ZERO,
            &env(&font_db),
            Some(&frag),
        )
        .continuation;
        let flow = dom.world().get::<&InlineFlow>(key).unwrap();
        let text: String = flow.fragments[0]
            .lines
            .iter()
            .flat_map(|l| &l.runs)
            .filter_map(|r| r.text())
            .collect();
        assert_eq!(text.trim_end(), expected);
    }
    assert!(progress.is_none());
}
