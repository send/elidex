//! The commit of a line: its box, the rectangles and runs on it, and their alignment.

use elidex_ecs::{InlineFlowLine, InlineFlowRun};
use elidex_plugin::{Direction, TextAlign};

use super::super::{is_collapsible_space, IndentLine};
use super::justify::{align_offset, bake_justify, justify_opportunity_counts, FlushReason};
use super::{LineBox, LineMembers, LinePacker};

impl LinePacker {
    // CSS 2 §10.3.7: map each inline placeholder's natural cursor to the line.
    fn commit_static_positions(
        &mut self,
        offset: f32,
        block_start: f32,
        cum_at: impl Fn(f32) -> f32,
    ) {
        for entity in self.pending_positions.drain(..) {
            if let Some((_, point)) = self.static_positions.get_mut(&entity) {
                point.x += offset + cum_at(point.x);
                point.y = block_start;
            }
        }
    }

    /// Emit the current line as a line box, then reset line state. A line with no
    /// rendered content — only collapsible white space that collapses away —
    /// generates no box at all (CSS 2 §9.2.2.1 / §9.4.2): it is not pushed and
    /// does not advance the block cursor, so it does not skew `line_count` or
    /// fragmentation.
    // A cohesive per-line commit: line box, entity-rect bounds, and the per-group
    // text-align/justify flow-line bake (incl. cross-flow `cum_at` positioning) — long
    // like the sibling `pack` / `layout_inline_context_fragmented`. (The justify math
    // helpers it calls live in the `justify` submodule.)
    #[allow(clippy::too_many_lines)]
    pub(super) fn flush_line(&mut self, reason: FlushReason) {
        #[cfg(test)]
        let prior = self.line_boxes.len();
        let empty_box = self.empty_box.take();
        let left = self.room.map_or(0., |r| r.band.start);
        let indent = self.indent();
        let block_start = self.current_block_offset;
        if let Some((block_size, baseline)) = empty_box.filter(|_| !self.any_rendered_content) {
            self.any_rendered_content = true;
            self.current_line_height = self.current_line_height.max(block_size);
            self.first_baseline = self
                .first_baseline
                .or(baseline.map(|baseline| self.current_block_offset + baseline));
        }
        if self.any_rendered_content {
            let ordinal = self.line_boxes.len();
            self.line_boxes.push(LineBox {
                end: self.current_block_offset + self.current_line_height,
            });
            // Commit this line's inline-element rectangles into entity_bounds (→ each
            // inline element's LayoutBox / getClientRects geometry). The commit is done
            // below: the rects ride the SAME per-line natural→painted transform as the
            // runs (`offset` + justify `cum_at`), merged to one box fragment per line
            // per element (`commit_aligned_entity_rects`). Each fragment takes the
            // line's *final* height (it may have grown after the fragment was placed);
            // per-entity bounds union all committed fragments (a multi-line inline's
            // box must enclose every line).
            let line_height = self.current_line_height;
            // Commit the line's positioned members into flow_lines, per group,
            // baking the per-line text-align offset into each run's inline_start.
            // The offset is line-level (computed once from the whole line's trimmed
            // width — excluding the trailing collapsible-whitespace hang of the last
            // segment, CSS Text 3 §4.1.2), so every group on the line shifts by the
            // same amount. Each group with runs appends one InlineFlowLine to its own
            // flow_lines bucket.
            let fa = self.flow_align;
            // Trimmed line width / free space — trailing collapsible spaces hang and
            // count toward neither alignment NOR justification (CSS Text 3 §4.1.2).
            let line_width = self.current_inline - self.current_line_last_hang;
            let remaining = self
                .room
                .map_or(fa.containing_inline_size - indent, |r| r.available)
                - line_width;
            let free = remaining.max(0.0);
            // `text-align: justify` (CSS Text 3 §6.4) is suppressed on the block's
            // last line / a forced-break line (§6.3/§6.1 → start-aligned) and in
            // vertical writing modes (pre-existing render-capability limit — the
            // vertical path lacks word-spacing; see `is_vertical`), matching legacy.
            // Only the TOP-LEVEL run group *distributes* free space within itself
            // (`justify_word_spacing > 0`); a sub-flow group does NOT justify
            // internally (per-flow justify of a sparse sub-flow over the parent's
            // full width would over-stretch it — that line-unified case is slot
            // `#11-justify-subflow-line-unified`). But sub-flow groups + positioned
            // atomics ARE shifted by the cumulative top-level expansion at their
            // inline position (`cum_at` below), so positioned content rides the same
            // justification as the surrounding text and never overlaps it.
            let justify_eligible = fa.text_align == TextAlign::Justify
                && !fa.is_vertical
                && reason == FlushReason::SoftWrap;
            // Per-run justification opportunities of the top-level group (interior
            // word-separators; the trailing collapsible hang of the last run is
            // excluded, §4.1.2). A justify line with zero opportunities (a single
            // word, or a word before an inline-block that forced the wrap) is
            // *unexpandable* — §6.4.3 falls back to `text-align-last` = start.
            // Computed before the drain so it drives BOTH the offset and the bake.
            // Where the last content of the other groups (a sub-flow run or a positioned
            // atomic) starts. A space of the top-level group before it precedes more
            // inline-level content, so it does not hang and stays an opportunity. White
            // space alone is no content: it hangs as well at the end of the line.
            let others_start = self
                .current_line_runs
                .iter()
                .filter(|(k, _)| Some(**k) != fa.top_level_key)
                .flat_map(|(_, members)| members.runs.iter())
                .filter(|run| {
                    run.text()
                        .is_none_or(|text| !text.chars().all(is_collapsible_space))
                })
                .map(InlineFlowRun::inline_start)
                .chain(self.current_line_relpos_atomics.iter().map(|(_, s)| *s))
                .fold(f32::NEG_INFINITY, f32::max);
            let top_run_opportunities = justify_eligible
                .then(|| {
                    fa.top_level_key
                        .and_then(|k| self.current_line_runs.get(&k).map(|members| &members.runs))
                })
                .flatten()
                .map(|runs| justify_opportunity_counts(runs, others_start));
            let distribute = top_run_opportunities
                .as_ref()
                .is_some_and(|c| c.iter().sum::<usize>() > 0);
            // Line-level start/center/end offset, baked into every run's
            // `inline_start`. A *distributed* justify line resolves to `Justify` →
            // `align_offset` 0 (it fills the box from the start edge; `bake_justify`
            // does the distribution). Any other justify line — suppressed
            // (last/forced/vertical) OR unexpandable (zero opportunities) — is
            // start-aligned per §6.3/§6.4.3 (`text-align-last: auto` → `start`), NOT
            // left-pinned, so an RTL such line lands on the right (start) edge.
            // CSS Text 3 §§6.1, 8.1: overflow on an indented line falls back to start.
            let offset_align = if (indent != 0. && remaining < 0.)
                || (fa.text_align == TextAlign::Justify && !distribute)
            {
                TextAlign::Start.resolve_direction(fa.direction)
            } else {
                fa.text_align.resolve_direction(fa.direction)
            };
            // Indenting narrows the start side. Keep signed overflow on
            // indented lines, but never distribute negative justification.
            let offset = if indent == 0. {
                left + align_offset(offset_align, free)
            } else {
                let start = if fa.direction == Direction::Ltr {
                    indent
                } else {
                    0.
                };
                left + start + align_offset(offset_align, remaining)
            };
            // Cross-flow justify coordination. When distributing, capture the
            // top-level group's (natural `inline_start`, opportunity count) pairs and
            // `extra = free / Σ opportunities`. `cum_at(pos)` is the cumulative
            // expansion of all top-level opportunities *before* `pos` — the same `cum`
            // `bake_justify` accrues for the top-level runs, exposed position-keyed so
            // sub-flow groups + positioned atomics ride the identical justification
            // (they shift right with the surrounding text instead of staying at their
            // natural cursor and being overlapped). `None` (non-distributing line) →
            // `cum_at` is 0 and every group gets only the line-level `offset`.
            let justify_dist = distribute.then(|| {
                let per_run = top_run_opportunities.as_ref().expect("distribute ⇒ Some");
                #[allow(clippy::cast_precision_loss)] // opportunity count is small
                let extra = free / per_run.iter().sum::<usize>() as f32;
                let positions: Vec<(f32, usize)> = fa
                    .top_level_key
                    .and_then(|k| self.current_line_runs.get(&k).map(|members| &members.runs))
                    .map(|runs| {
                        runs.iter()
                            .map(InlineFlowRun::inline_start)
                            .zip(per_run.iter().copied())
                            .collect()
                    })
                    .unwrap_or_default();
                (extra, positions)
            });
            let cum_at = |pos: f32| -> f32 {
                justify_dist.as_ref().map_or(0.0, |(extra, positions)| {
                    #[allow(clippy::cast_precision_loss)]
                    let seps = positions
                        .iter()
                        .filter(|(start, _)| *start < pos)
                        .map(|(_, n)| *n)
                        .sum::<usize>() as f32;
                    extra * seps
                })
            };
            // Preserve the old float-only adjustment on zero-indent lines.
            if indent == 0. {
                self.commit_static_positions(left, block_start, |_| 0.);
            } else {
                self.commit_static_positions(offset, block_start, cum_at);
            }
            let extra = justify_dist.as_ref().map(|(e, _)| *e);
            // Commit this line's inline-element rects (getClientRects / LayoutBox) in
            // painted coords — the 4th consumer of the same per-line natural→painted
            // transform the runs (`bake_justify`) and relpos placements use (`offset`
            // + `cum_at`), merged to one box fragment per line per element.
            self.commit_aligned_entity_rects(line_height, offset, cum_at);
            for (group_key, LineMembers { mut runs, boxes }) in self.current_line_runs.drain() {
                if runs.is_empty() && boxes.is_empty() {
                    continue;
                }
                // The glyph column is in the middle of the line, whose size is known now.
                for run in runs.iter_mut().filter(|_| fa.is_vertical) {
                    if let InlineFlowRun::Text { baseline, .. } = run {
                        *baseline = line_height / 2.0;
                    }
                }
                let justify_word_spacing =
                    if let (true, Some(e)) = (Some(group_key) == fa.top_level_key, extra) {
                        // Top-level distributing group: line offset + `bake_justify`'s
                        // sequential `cum` (== `cum_at` at each run's position). jws = extra.
                        for r in &mut runs {
                            *r.inline_start_mut() += offset;
                        }
                        bake_justify(&mut runs, e, top_run_opportunities.as_ref().expect("Some"));
                        e
                    } else {
                        // Sub-flow group (or any non-distributing group): line offset +
                        // the cumulative top-level expansion at the run's natural position,
                        // so it rides the justification (no overlap). No internal justify.
                        for r in &mut runs {
                            let shift = offset + cum_at(r.inline_start());
                            *r.inline_start_mut() += shift;
                        }
                        0.0
                    };
                self.flow_lines.entry(group_key).or_default().push((
                    ordinal,
                    InlineFlowLine {
                        inline_origin: 0.,
                        inline_end: offset + line_width + if distribute { free } else { 0. },
                        block_start,
                        block_size: line_height,
                        runs,
                        boxes,
                        justify_word_spacing,
                    },
                ));
            }
            // Commit the line's positioned-atomic placements (relpos/sticky): line
            // `offset` + the cumulative top-level justify expansion at the atomic's
            // natural position (`cum_at`), so the box rides the same justification as
            // the surrounding text (slice 3p-b-2 + justify). A flat list, not
            // group-keyed: the caller folds with the IFC-root origin and repositions
            // each box; these are NOT flow members (render Layer 6 paints the
            // positioned box, so a flow member would double-paint).
            for (entity, inline_start) in self.current_line_relpos_atomics.drain(..) {
                self.relpos_atomic_placements.push((
                    ordinal,
                    entity,
                    inline_start + offset + cum_at(inline_start),
                    block_start,
                ));
            }
            self.current_block_offset += self.current_line_height;
            self.indent_line = match reason {
                FlushReason::Forced => IndentLine::AfterForcedBreak,
                FlushReason::SoftWrap | FlushReason::LastLine => IndentLine::Continuation,
            };
        } else {
            // Suppressed line (collapsible whitespace only): discard its rects so no
            // phantom getClientRects geometry is produced (CSS 2 §9.2.2.1). Likewise
            // discard the tentative flow runs + relpos-atomic placements (no box on a
            // no-box line, so nothing to reposition).
            self.current_line_entity_rects.clear();
            self.current_line_runs.clear();
            self.current_line_relpos_atomics.clear();
            self.commit_static_positions(left, block_start, |_| 0.);
        }
        #[cfg(test)]
        self.check_line(prior);
        self.room = None;
        self.current_inline = 0.0;
        self.current_line_height = 0.0;
        self.pending_space_height = 0.;
        self.current_line_last_hang = 0.0;
        self.any_rendered_content = false;
    }

    pub(super) fn force_break(&mut self) {
        // A forced break (a preserved segment break under `white-space: pre*`, or a
        // `<br>`) always produces a real line, even when blank — e.g. a blank line in
        // `<pre>` has height. With normal/nowrap collapsing, segment breaks are
        // transformed to spaces upstream, so this path is reached only for genuine
        // forced breaks; mark the line as rendered content so it keeps its height.
        self.any_rendered_content = true;
        self.flush_line(FlushReason::Forced);
        self.on_line = false;
    }
}
