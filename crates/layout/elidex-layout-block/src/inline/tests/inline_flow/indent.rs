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
            assert_eq!(LAST_RUN.take(), Some((key, expected)));
            progress = layout.continuation;
        }
        assert!(progress.is_none());
    }
}
