//! The heights of the rows of a table (CSS Tables 3 §3.10), along its block axis.

use std::ops::Range;

/// The two sizes that the final height of a row is worked out from (CSS Tables 3 §3.10.5).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct RowSize {
    /// The height in a table without a height: a percentage counts 0.
    pub base: f32,
    /// The height with percentages of the table's height. Not below `base` after [`share_spans`].
    pub reference: f32,
    /// Whether a stated length or percentage sizes the row, so that it is no "auto-height" row.
    pub stated: bool,
}

impl RowSize {
    /// Raise the row to the size that a length or a percentage states, if there is one.
    pub(crate) fn raise(&mut self, stated: Option<f32>) {
        self.reference = self.reference.max(stated.unwrap_or(0.0));
        self.stated |= stated.is_some();
    }
}

/// What a cell or a row group needs of the rows it spans, with the spacing between them.
pub(crate) struct Span {
    pub rows: Range<usize>,
    pub base: f32,
    pub reference: f32,
}

/// Raise the rows of each span, in order, by equal parts of what they lack, for both sizes.
pub(crate) fn share_spans(rows: &mut [RowSize], spans: &[Span], spacing: f32) {
    for span in spans {
        let rows = &mut rows[span.rows.clone()];
        let count = count(rows.len());
        let room = |size: fn(&RowSize) -> f32| {
            rows.iter().map(size).sum::<f32>() + spacing * (count - 1.0)
        };
        let base = (span.base - room(|row| row.base)).max(0.0) / count;
        let need = span.reference.max(span.base);
        let reference = (need - room(|row| row.reference.max(row.base))).max(0.0) / count;
        for row in rows {
            row.reference = row.reference.max(row.base) + reference;
            row.base += base;
        }
    }
    for row in rows {
        row.reference = row.reference.max(row.base);
    }
}

/// The final height of each row, where the rows of the table share `available`
/// (CSS Tables 3 §3.10.5). `None` is a table without a known height.
pub(crate) fn final_heights(rows: &[RowSize], available: Option<f32>) -> Vec<f32> {
    let base: f32 = rows.iter().map(|row| row.base).sum();
    let reference: f32 = rows.iter().map(|row| row.reference).sum();
    let Some(available) = available.filter(|&available| available > base) else {
        return rows.iter().map(|row| row.base).collect();
    };
    if available < reference {
        let part = (available - base) / (reference - base);
        return rows
            .iter()
            .map(|row| row.base + (row.reference - row.base) * part)
            .collect();
    }
    let auto_rows = rows.iter().filter(|row| !row.stated).count();
    let takers = if auto_rows == 0 {
        rows.len()
    } else {
        auto_rows
    };
    let part = (available - reference) / count(takers);
    rows.iter()
        .map(|row| {
            let takes = auto_rows == 0 || !row.stated;
            row.reference + if takes { part } else { 0.0 }
        })
        .collect()
}

#[allow(clippy::cast_precision_loss)] // A table has at most 65,534 rows.
fn count(rows: usize) -> f32 {
    rows as f32
}
