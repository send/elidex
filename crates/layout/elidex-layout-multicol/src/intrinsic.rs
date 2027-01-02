//! The content measure of a multi-column container.

use elidex_ecs::EcsDom;
use elidex_layout_block::intrinsic::{compute_block_intrinsic, ContentQuestion};
use elidex_layout_block::{resolve_gap, IntrinsicSizes, LayoutEnv};

use crate::{split_segments, Segment};

/// The content sizes of a multi-column container.
///
/// CSS has no formula for them. This one is derived from CSS Sizing 3 §2.1 (the max-content
/// inline size is the narrowest inline size that fits the contents) and CSS Multi-column 1
/// §3.4 (the count and the width of the columns follow from the used width): the smallest width
/// at which each column is at least C, the size of the contents in the columns. With g the
/// column gap, n `column-count` and w `column-width`, at least 1px:
///
/// - n only: n·C + (n − 1)·g.
/// - w, and C + g < 2·(w + g), so that a width of C has one column: C.
/// - n and w, otherwise: n·C + (n − 1)·g, since the count stops at n.
/// - w only, otherwise: the definition does not decide it (more width gives more columns, never
///   columns of C), so the size stays C.
///
/// A percentage gap is cyclic here. CSS Gaps 1 §2.3 defines that case for grid and flex only and
/// says nothing about columns; that it counts as zero here too is elidex's choice. A
/// `column-span: all` child stands outside the columns: the size is at least its contribution.
pub fn compute_multicol_intrinsic(
    dom: &mut EcsDom,
    question: &ContentQuestion<'_>,
    env: &LayoutEnv<'_>,
) -> IntrinsicSizes {
    let mut content = IntrinsicSizes::default();
    let mut spanners = IntrinsicSizes::default();
    let segments = split_segments(dom, &question.children(dom));
    // The spanner that ends a segment is a block-level child of the box.
    let beside_blocks = segments.len() > 1;
    for segment in segments {
        let (largest, children) = match &segment {
            Segment::Normal(children) => (&mut content, children.as_slice()),
            Segment::Spanner(child) => (&mut spanners, std::slice::from_ref(child)),
        };
        let sizes =
            compute_block_intrinsic(dom, &question.for_children(children, beside_blocks), env)
                .both();
        largest.min_content = largest.min_content.max(sizes.min_content);
        largest.max_content = largest.max_content.max(sizes.max_content);
    }

    let style = question.style();
    let gap = resolve_gap(&style.column_gap, None, style.font_size);
    let count = style.column_count.map(|n| n.max(1));
    let width = style
        .column_width
        .used_value(None)
        .filter(|w| w.is_finite() && *w >= 0.)
        .map(|w| w.max(1.));
    let columns = |content: f32| match (count, width) {
        (_, Some(width)) if content + gap < 2. * (width + gap) => content,
        #[allow(clippy::cast_precision_loss)]
        (Some(n), _) => n as f32 * content + (n - 1) as f32 * gap,
        (None, _) => content,
    };
    IntrinsicSizes {
        min_content: columns(content.min_content).max(spanners.min_content),
        max_content: columns(content.max_content).max(spanners.max_content),
    }
}
