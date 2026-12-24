//! Grid fragmentation (CSS Grid L1 §10): where the rows of a grid break.

use elidex_ecs::{EcsDom, Entity};
use elidex_layout_block::{
    block::fragmentation::{
        find_best_break, is_avoid_break_value, is_forced_break, BreakCandidate, BreakClass,
    },
    BreakToken, BreakTokenData,
};

use crate::{track, GridItem};

/// CSS Grid Level 1 §10: Fragmenting Grid Layout.
///
/// When the grid container is inside a fragmentainer, the block-axis extent
/// of row tracks is checked against the available block size. Between rows,
/// break opportunities are evaluated (forced breaks, avoid constraints).
///
/// Returns `(break_token, propagated_break_before, propagated_break_after)`.
#[allow(clippy::too_many_arguments, clippy::too_many_lines)]
pub(crate) fn compute_grid_fragmentation(
    dom: &EcsDom,
    entity: Entity,
    items: &[GridItem],
    row_tracks: &[track::ResolvedTrack],
    gap_row: f32,
    frag: elidex_layout_block::FragmentainerContext,
    resume_row: usize,
) -> (
    Option<BreakToken>,
    Option<elidex_plugin::BreakValue>,
    Option<elidex_plugin::BreakValue>,
) {
    let frag_type = frag.fragmentation_type;
    let available = frag.available_block_size;
    let num_rows = row_tracks.len();

    // Propagated breaks: break-before from items in the first row,
    // break-after from items in the last row.
    let propagated_before = items
        .iter()
        .filter(|item| item.row_start == 0)
        .find_map(|item| {
            let st = elidex_layout_block::try_get_style(dom, item.entity)?;
            if is_forced_break(st.break_before, frag_type) {
                Some(st.break_before)
            } else {
                None
            }
        });

    let last_row = if num_rows > 0 { num_rows - 1 } else { 0 };
    let propagated_after = items
        .iter()
        .filter(|item| item.row_start + item.row_span > last_row)
        .find_map(|item| {
            let st = elidex_layout_block::try_get_style(dom, item.entity)?;
            if is_forced_break(st.break_after, frag_type) {
                Some(st.break_after)
            } else {
                None
            }
        });

    if num_rows == 0 {
        return (None, propagated_before, propagated_after);
    }

    // Accumulate consumed block size from row tracks.
    let mut consumed: f32 = 0.0;

    // Account for rows before resume_row (already consumed in prior fragment).
    for (row_idx, track) in row_tracks.iter().enumerate().take(resume_row.min(num_rows)) {
        consumed += track.size;
        if row_idx + 1 < resume_row.min(num_rows) {
            consumed += gap_row;
        }
    }

    let mut candidates: Vec<BreakCandidate> = Vec::new();

    for (row_idx, track) in row_tracks
        .iter()
        .enumerate()
        .skip(resume_row)
        .take(num_rows - resume_row)
    {
        let row_size = track.size;

        // Check forced break-before on items starting at this row (not first row).
        if row_idx > resume_row {
            let has_forced_before =
                items
                    .iter()
                    .filter(|item| item.row_start == row_idx)
                    .any(|item| {
                        elidex_layout_block::try_get_style(dom, item.entity)
                            .is_some_and(|st| is_forced_break(st.break_before, frag_type))
                    });
            if has_forced_before {
                let child_break_tokens =
                    collect_spanning_item_breaks(items, row_tracks, gap_row, row_idx);
                let bt = BreakToken {
                    entity,
                    consumed_block_size: consumed,
                    mode_data: Some(BreakTokenData::Grid {
                        row_index: row_idx,
                        child_break_tokens,
                    }),
                };
                return (Some(bt), propagated_before, propagated_after);
            }
        }

        // Check forced break-after on items ending at the previous row.
        if row_idx > resume_row && row_idx > 0 {
            let prev_row_end = row_idx; // items ending at row_idx-1 have row_start + row_span == row_idx
            let has_forced_after = items
                .iter()
                .filter(|item| item.row_start + item.row_span == prev_row_end)
                .any(|item| {
                    elidex_layout_block::try_get_style(dom, item.entity)
                        .is_some_and(|st| is_forced_break(st.break_after, frag_type))
                });
            if has_forced_after {
                let child_break_tokens =
                    collect_spanning_item_breaks(items, row_tracks, gap_row, row_idx);
                let bt = BreakToken {
                    entity,
                    consumed_block_size: consumed,
                    mode_data: Some(BreakTokenData::Grid {
                        row_index: row_idx,
                        child_break_tokens,
                    }),
                };
                return (Some(bt), propagated_before, propagated_after);
            }
        }

        // Record a break candidate between rows (Class A break opportunity).
        if row_idx > resume_row {
            let violates_avoid = check_avoid_between_rows(dom, items, row_idx, frag_type);
            candidates.push(BreakCandidate {
                child_index: row_idx,
                class: BreakClass::A,
                cursor_block: consumed,
                violates_avoid,
                orphan_widow_penalty: false,
            });
        }

        // CSS Grid 2 §11.1: discard the gutter at a fragment boundary.
        // Charge it only when both adjacent rows are in this fragment.
        if row_idx > resume_row {
            consumed += gap_row;
        }
        // Add this row's size to consumed.
        consumed += row_size;

        // Check if consumed exceeds available space.
        if consumed > available && !candidates.is_empty() {
            if let Some(best_idx) = find_best_break(&candidates, available) {
                let break_row = candidates[best_idx].child_index;
                let consumed_at_break = candidates[best_idx].cursor_block;
                let child_break_tokens =
                    collect_spanning_item_breaks(items, row_tracks, gap_row, break_row);
                let bt = BreakToken {
                    entity,
                    consumed_block_size: consumed_at_break,
                    mode_data: Some(BreakTokenData::Grid {
                        row_index: break_row,
                        child_break_tokens,
                    }),
                };
                return (Some(bt), propagated_before, propagated_after);
            }
        }
    }

    // All rows fit — no break needed.
    (None, propagated_before, propagated_after)
}

/// Collect break tokens for grid items that span across a row break boundary.
///
/// An item spans across `break_row` if `item.row_start < break_row` and
/// `item.row_start + item.row_span > break_row`. For each such item, the
/// consumed block size is the sum of row track sizes and gaps from the item's
/// start row up to (but not including) `break_row`.
#[must_use]
fn collect_spanning_item_breaks(
    items: &[GridItem],
    row_tracks: &[track::ResolvedTrack],
    gap_row: f32,
    break_row: usize,
) -> Vec<(Entity, Box<BreakToken>)> {
    let mut result = Vec::new();
    let num_rows = row_tracks.len();

    for item in items {
        let item_end = item.row_start + item.row_span;
        // Item must start before break_row and end after break_row to span the boundary.
        if item.row_start >= break_row || item_end <= break_row {
            continue;
        }

        // Compute consumed block size: sum of tracks from item.row_start to break_row - 1,
        // plus inter-row gaps between those tracks.
        let mut consumed: f32 = 0.0;
        for (row_idx, track) in row_tracks
            .iter()
            .enumerate()
            .skip(item.row_start)
            .take(break_row.min(num_rows).saturating_sub(item.row_start))
        {
            consumed += track.size;
            if row_idx + 1 < break_row && row_idx + 1 < num_rows {
                consumed += gap_row;
            }
        }

        let item_bt = BreakToken {
            entity: item.entity,
            consumed_block_size: consumed,
            mode_data: None,
        };
        result.push((item.entity, Box::new(item_bt)));
    }

    result
}

/// Check whether breaking between rows at `row_idx` violates an avoid constraint.
fn check_avoid_between_rows(
    dom: &EcsDom,
    items: &[GridItem],
    row_idx: usize,
    frag_type: elidex_layout_block::FragmentationType,
) -> bool {
    // break-after on items ending at row_idx - 1.
    if row_idx > 0 {
        for item in items.iter().filter(|i| i.row_start + i.row_span == row_idx) {
            if let Some(st) = elidex_layout_block::try_get_style(dom, item.entity) {
                if is_avoid_break_value(st.break_after, frag_type) {
                    return true;
                }
            }
        }
    }

    // break-before on items starting at row_idx.
    for item in items.iter().filter(|i| i.row_start == row_idx) {
        if let Some(st) = elidex_layout_block::try_get_style(dom, item.entity) {
            if is_avoid_break_value(st.break_before, frag_type) {
                return true;
            }
        }
    }

    false
}
