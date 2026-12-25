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
    /// Whether the row has `visibility: collapse`. It gets no more than its base size, that of
    /// its content (`#11-table-visibility-collapse-tracks`).
    pub collapsed: bool,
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
            rows.iter().map(|row| finite(size(row))).sum::<f64>()
                + f64::from(spacing) * (count - 1.0)
        };
        let base = (finite(span.base) - room(|row| row.base)).max(0.0) / count;
        let need = finite(span.reference.max(span.base));
        let reference = (need - room(|row| row.reference.max(row.base))).max(0.0) / count;
        for row in rows {
            row.reference = narrow(finite(row.reference.max(row.base)) + reference);
            row.base = narrow(finite(row.base) + base);
        }
    }
    for row in rows {
        row.reference = row.reference.max(row.base);
    }
}

/// The final height of each row, where the rows of the table share `available`
/// (CSS Tables 3 §3.10.5). `None` is a table without a known height.
pub(crate) fn final_heights(rows: &[RowSize], available: Option<f32>) -> Vec<f32> {
    let reference = |row: &RowSize| {
        finite(if row.collapsed {
            row.base
        } else {
            row.reference
        })
    };
    let bases: f64 = rows.iter().map(|row| finite(row.base)).sum();
    let references: f64 = rows.iter().map(reference).sum();
    let shown = rows.iter().filter(|row| !row.collapsed).count();
    let Some(available) = available
        .map(f64::from)
        .filter(|&available| available > bases && shown > 0)
    else {
        return rows.iter().map(|row| row.base).collect();
    };
    if available < references {
        let part = (available - bases) / (references - bases);
        let mean = |row: &RowSize| finite(row.base) + (reference(row) - finite(row.base)) * part;
        return rows.iter().map(|row| narrow(mean(row))).collect();
    }
    let auto = |row: &RowSize| !row.collapsed && !row.stated;
    let auto_rows = rows.iter().filter(|row| auto(row)).count();
    let takers = if auto_rows == 0 { shown } else { auto_rows };
    let part = (available - references) / count(takers);
    rows.iter()
        .map(|row| {
            let grows = auto(row) || (auto_rows == 0 && !row.collapsed);
            narrow(reference(row) + if grows { part } else { 0.0 })
        })
        .collect()
}

/// A size as a term of a sum. The sum of the rows of a table can be beyond `f32`; an infinite
/// size counts as the largest finite one, and one that is no number as 0.
#[allow(clippy::manual_clamp)] // `clamp` keeps what is no number.
fn finite(size: f32) -> f64 {
    f64::from(size.max(0.0).min(f32::MAX))
}

#[allow(clippy::cast_possible_truncation)] // The one place that goes back to `f32`.
fn narrow(size: f64) -> f32 {
    size.min(f64::from(f32::MAX)) as f32
}

#[allow(clippy::cast_precision_loss)] // A table has at most 65,534 rows.
fn count(rows: usize) -> f64 {
    rows as f64
}
