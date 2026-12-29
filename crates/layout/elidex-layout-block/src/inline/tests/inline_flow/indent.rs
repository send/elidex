//! CSS Text 3 §8.1 across page, column and anonymous run boundaries.
use super::fragment::cursor_fixture;
use super::*;

#[test]
fn indent_page_and_column_resume_follow_the_last_committed_break() {
    use crate::FragmentationType::{Column, Page};
    for fragmentation_type in [Page, Column] {
        let (mut dom, parent, key, mut style, db) = cursor_fixture("1\n2 3");
        style.white_space = elidex_plugin::WhiteSpace::PreWrap;
        style.text_indent.amount = Dimension::Length(5.);
        dom.world_mut().insert_one(parent, style).unwrap();
        let mut progress = None;
        for expected in [
            IndentLine::First,
            IndentLine::AfterForcedBreak,
            IndentLine::Continuation,
        ] {
            let frag = InlineFragConstraint {
                available_block: 1.,
                orphans: 1,
                widows: 1,
                progress,
                fragmentation_type,
            };
            let layout = layout_inline_context_fragmented(
                &mut dom,
                &[key],
                1.,
                Some(1.),
                parent,
                None,
                None,
                Point::ZERO,
                &env(&db),
                Some(&frag),
            );
            assert_eq!(layout.first_line_kind, expected);
            progress = layout.continuation;
        }
        assert!(progress.is_none());
    }
}

#[test]
fn indent_terminal_break_before_float_matches_fragment_resume() {
    for fragmentation_type in [
        crate::FragmentationType::Page,
        crate::FragmentationType::Column,
    ] {
        let (mut dom, parent, key, mut style, db) = cursor_fixture("1");
        style.text_indent.amount = Dimension::Length(5.);
        dom.world_mut().insert_one(parent, style.clone()).unwrap();
        let br = dom.create_element_ownerless_fixture("br", Attributes::default());
        let float = dom.create_element_ownerless_fixture("aside", Attributes::default());
        let block = dom.create_element_ownerless_fixture("div", Attributes::default());
        for (node, display, side) in [
            (br, Display::Inline, elidex_plugin::Float::None),
            (float, Display::Block, elidex_plugin::Float::Left),
            (block, Display::Block, elidex_plugin::Float::None),
        ] {
            dom.world_mut()
                .insert_one(
                    node,
                    ComputedStyle {
                        display,
                        float: side,
                        ..style.clone()
                    },
                )
                .unwrap();
        }
        let frag = InlineFragConstraint {
            available_block: 100.,
            orphans: 1,
            widows: 1,
            progress: None,
            fragmentation_type,
        };
        let mut line = IndentLine::First;
        let result = layout_styled_context(
            &mut dom,
            &[br],
            100.,
            Some(100.),
            parent,
            None,
            None,
            Point::ZERO,
            &env(&db),
            Some(&frag),
            &style,
            &mut line,
        );
        assert_eq!(result.line_count, 1);
        assert_eq!(line, IndentLine::AfterForcedBreak);
        for child in [block, br] {
            let mut resumed =
                IndentLine::before_run(&dom, parent, &style, &[child, float], Some(100.));
            let next = layout_styled_context(
                &mut dom,
                &[key],
                100.,
                Some(100.),
                parent,
                None,
                None,
                Point::ZERO,
                &env(&db),
                Some(&frag),
                &style,
                &mut resumed,
            );
            assert_eq!(next.first_line_kind, line);
            assert_eq!(next.line_count, 1);
        }
    }
}
