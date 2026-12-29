//! One packing decision, shared by ordinary lines and tentative float lines.
use super::{
    fit, measure_segment_widths, trim_mandatory_break, FontDatabase, InlineItem, LinePacker,
    PackItem,
};

#[derive(Default, Clone, Copy)]
pub(super) struct Cursor {
    pub inline: f32,
    pub height: f32,
    pub on_line: bool,
    pub rendered: bool,
}

impl Cursor {
    pub fn advance(&mut self, width: f32, height: f32, content: bool) {
        self.inline += width;
        self.height = self.height.max(height);
        self.on_line = true;
        self.rendered |= content;
    }
    pub fn actual_height(&self, empty: f32) -> f32 {
        if self.rendered {
            self.height
        } else {
            self.height.max(empty)
        }
    }
}

#[derive(Default)]
pub(in crate::inline) struct Step {
    pub text: Option<fit::Fit>,
    pub height: f32,
    pub content: bool,
    pub overflow: bool,
    pub wrap_before: bool,
}

impl LinePacker {
    // A joined suffix cannot wrap before its first piece. Include its
    // width in the decision at the preceding legal break (items.rs).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn step(
        &mut self,
        pieces: &[PackItem],
        items: &[InlineItem],
        fonts: &FontDatabase,
        vertical: bool,
        width: f32,
        cursor: Cursor,
        cache: Option<&mut fit::Cache>,
    ) -> Step {
        let index = pieces[0].source().0;
        let item = &items[index];
        let joined = self.joined.get(index).copied().flatten();
        let mut step = Step::default();
        let needed = match (&pieces[0], item) {
            (PackItem::Text { .. }, InlineItem::Text(run)) => {
                let families = run.family_refs();
                let params = run.measure_params(&families);
                let axis = self.flow_align.axis;
                let line = fit::fit(
                    pieces,
                    index,
                    width - cursor.inline,
                    joined,
                    &mut self.lookahead_bytes,
                    |s| measure_segment_widths(fonts, &params, trim_mandatory_break(s), axis),
                    cache,
                );
                step.height = if vertical {
                    run.font_size
                } else {
                    run.line_height
                };
                step.content = !super::super::collapses_away(&line.text, run.white_space);
                // UAX #14 LB6/LB7 and CSS Text 3 §4.1.2: a forced
                // break and hanging spaces need no room at the line end.
                let hangs = !step.content
                    || line.trimmed <= 0.
                        && trim_mandatory_break(&line.text).len() < line.text.len();
                let needed = (!hangs).then_some(line.needed);
                step.text = Some(line);
                needed
            }
            (
                PackItem::Atomic { .. },
                InlineItem::Atomic {
                    inline_size,
                    block_size,
                    ..
                },
            ) => {
                step.height = *block_size;
                step.content = true;
                Some(*inline_size + joined.unwrap_or_default())
            }
            (PackItem::EmptyBox { .. }, InlineItem::Text(run)) => {
                step.height = run.empty_box.unwrap_or_default();
                None
            }
            _ => None,
        };
        step.overflow = needed.is_some_and(|w| cursor.inline + w > width);
        step.wrap_before = step.overflow && cursor.on_line && item.can_start_line();
        step
    }
}
