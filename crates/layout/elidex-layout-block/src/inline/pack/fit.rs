//! Select one paint run from consecutive legal break pieces.
use super::{BreakOpportunity, PackItem};

/// Only lines that may be retried need a cache. Keep one per item, so
/// matching text always has the same font, spacing and writing direction.
#[derive(Default)]
pub(super) struct Cache(
    std::collections::HashMap<usize, std::collections::HashMap<String, (f32, f32)>>,
);

impl Cache {
    fn widths(
        &mut self,
        index: usize,
        text: &str,
        budget: &mut usize,
        required: bool,
        measure: &impl Fn(&str) -> (f32, f32),
    ) -> Option<(f32, f32)> {
        let text = super::trim_mandatory_break(text);
        let entries = self.0.entry(index).or_default();
        if let Some(&widths) = entries.get(text) {
            return Some(widths);
        }
        if !required {
            let trimmed = text.trim_end_matches(super::super::is_collapsible_space);
            let extra = if trimmed.len() == text.len() {
                0
            } else {
                trimmed.len()
            };
            *budget = budget.checked_sub(text.len().saturating_add(extra))?;
        }
        let widths = measure(text);
        entries.insert(text.to_owned(), widths);
        Some(widths)
    }
}

pub(in crate::inline) struct Fit {
    pub text: String,
    pub count: usize,
    pub full: f32,
    pub trimmed: f32,
    /// What must fit: `trimmed`, or `full` and what joins the item if this is its end.
    pub needed: f32,
    pub forced: bool,
    pub wrap: bool,
}

fn piece(item: &PackItem, index: usize) -> Option<(&str, bool)> {
    match item {
        PackItem::Text {
            item_index,
            text,
            break_after,
            ..
        } if *item_index == index => {
            Some((text, *break_after == Some(BreakOpportunity::Mandatory)))
        }
        _ => None,
    }
}

/// Estimate with adjacent pairs, then check the actual line and one extra cut.
/// Ligatures spanning three or more pieces can leave a longer fitting cut undiscovered.
pub(super) fn fit(
    items: &[PackItem],
    index: usize,
    available: f32,
    joined: Option<f32>,
    budget: &mut usize,
    measure: impl Fn(&str) -> (f32, f32),
    mut cache: Option<&mut Cache>,
) -> Fit {
    let retry = cache.is_some();
    let mut widths = |text: &str, budget: &mut usize, required| match &mut cache {
        Some(c) => c.widths(index, text, budget, required, &measure),
        None => Some(measure(text)),
    };
    let (first, mut forced) = piece(&items[0], index).expect("text dispatch");
    let mut text = first.to_owned();
    let (full, trimmed) = widths(first, budget, true).expect("first piece is required");
    let mut estimate = full;
    let mut previous = first;
    let mut previous_width = full;
    let mut ends = vec![first.len()];
    while !forced {
        let Some((next, mandatory)) = items.get(ends.len()).and_then(|item| piece(item, index))
        else {
            break;
        };
        // Charge speculative bytes across the entire input, including scans
        // discarded when both the candidate and bounded backoffs overflow.
        if !retry {
            let Some(rest) = budget.checked_sub(next.len()) else {
                break;
            };
            *budget = rest;
        }
        if ends.len() > 1 {
            let Some((width, _)) = widths(previous, budget, false) else {
                break;
            };
            previous_width = width;
        }
        let Some((pair, pair_trimmed)) = widths(&format!("{previous}{next}"), budget, false) else {
            break;
        };
        let prior = estimate - previous_width;
        estimate = prior + pair;
        text.push_str(next);
        ends.push(text.len());
        forced = mandatory;
        if prior + pair_trimmed > available {
            break;
        }
        previous = next;
    }
    let needed = |count: usize, (full, trimmed): (f32, f32)| match joined {
        Some(rest) if items.get(count).is_none_or(|item| item.source().0 != index) => full + rest,
        _ => trimmed,
    };
    // The rejected next boundary, candidate and at most two shorter cuts.
    let (count, widths) = (2..=ends.len())
        .rev()
        .take(4)
        .find_map(|n| {
            let exact = widths(&text[..ends[n - 1]], budget, false)?;
            (needed(n, exact) <= available).then_some((n, exact))
        })
        .unwrap_or((1, (full, trimmed)));
    text.truncate(ends[count - 1]);
    let forced = forced && count == ends.len();
    let wrap = !forced
        && items
            .get(count)
            .and_then(|item| piece(item, index))
            .is_some();
    Fit {
        text,
        count,
        full: widths.0,
        trimmed: widths.1,
        needed: needed(count, widths),
        forced,
        wrap,
    }
}
