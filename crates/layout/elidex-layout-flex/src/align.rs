//! Align-content and justify-content offset computation (CSS Flexbox §9.4, §9.5).

use elidex_layout_block::content_alignment::{ContentAlignment, ContentDistribution as Dist};
use elidex_layout_block::total_gap;
use elidex_plugin::{AlignContent, AlignmentSafety, FlexWrap};

/// Compute justify-content start offset and gap.
///
/// `free_space` can be negative (§8.2): `Center` and `FlexEnd` then overflow the start edge, and
/// the distributing values fall back to the start.
#[allow(clippy::cast_precision_loss)] // item counts are small
pub(crate) fn compute_justify_offsets(justify: Dist, free_space: f32, count: usize) -> (f32, f32) {
    if count == 0 {
        return (0.0, 0.0);
    }
    let n = count as f32;
    let to_distribute = free_space.max(0.0);
    match justify {
        Dist::Start | Dist::Stretch => (0.0, 0.0),
        Dist::End => (free_space, 0.0),
        Dist::Center => (free_space / 2.0, 0.0),
        Dist::SpaceBetween => {
            if count <= 1 {
                (0.0, 0.0)
            } else {
                (0.0, to_distribute / (n - 1.0))
            }
        }
        Dist::SpaceAround => {
            let gap = to_distribute / n;
            (gap / 2.0, gap)
        }
        Dist::SpaceEvenly => {
            let gap = to_distribute / (n + 1.0);
            (gap, gap)
        }
    }
}

/// Result of align-content distribution.
pub(crate) struct AlignContentResult {
    /// Starting cross offset for each line.
    pub(crate) offsets: Vec<f32>,
    /// Effective cross sizes for each line (may be increased by stretch).
    pub(crate) effective_line_sizes: Vec<f32>,
}

#[allow(clippy::cast_precision_loss)] // line counts are small
pub(crate) fn compute_align_content_offsets(
    line_cross_sizes: &[f32],
    container_cross: f32,
    align_content: AlignContent,
    safety: AlignmentSafety,
    wrap: FlexWrap,
    gap_cross: f32,
) -> AlignContentResult {
    let n = line_cross_sizes.len();
    if n == 0 {
        return AlignContentResult {
            offsets: Vec::new(),
            effective_line_sizes: Vec::new(),
        };
    }
    if matches!(wrap, FlexWrap::Nowrap) {
        return AlignContentResult {
            offsets: vec![0.0],
            effective_line_sizes: line_cross_sizes.to_vec(),
        };
    }

    let total: f32 = line_cross_sizes.iter().sum();
    let total_cross_gap = total_gap(n, gap_cross);
    // Negative free space (§8.4): `Center` and `FlexEnd` overflow the start edge, and the values
    // that distribute it fall back to the start.
    let free = container_cross - total - total_cross_gap;
    let to_distribute = free.max(0.0);
    let nf = n as f32;
    let align_content =
        ContentAlignment::Align(align_content).resolve(wrap == FlexWrap::WrapReverse, safety, free);

    let mut cursor = match align_content {
        Dist::End => free,
        Dist::Center => free / 2.0,
        Dist::SpaceAround => to_distribute / (2.0 * nf),
        Dist::SpaceEvenly => to_distribute / (nf + 1.0),
        Dist::Start | Dist::SpaceBetween | Dist::Stretch => 0.0,
    };

    let gap = match align_content {
        Dist::SpaceBetween => {
            if n <= 1 {
                0.0
            } else {
                to_distribute / (nf - 1.0)
            }
        }
        Dist::SpaceAround => to_distribute / nf,
        Dist::SpaceEvenly => to_distribute / (nf + 1.0),
        Dist::Start | Dist::End | Dist::Center | Dist::Stretch => 0.0,
    };

    let stretch_extra = if matches!(align_content, Dist::Stretch) {
        to_distribute / nf
    } else {
        0.0
    };

    let mut offsets = Vec::with_capacity(n);
    let mut effective_line_sizes = Vec::with_capacity(n);
    for (i, &line_size) in line_cross_sizes.iter().enumerate() {
        offsets.push(cursor);
        effective_line_sizes.push(line_size + stretch_extra);
        cursor += line_size + stretch_extra;
        if i < n - 1 {
            cursor += gap + gap_cross;
        }
    }
    AlignContentResult {
        offsets,
        effective_line_sizes,
    }
}
