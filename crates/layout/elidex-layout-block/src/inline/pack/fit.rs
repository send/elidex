//! Select one paint run from consecutive legal break pieces.
use super::{BreakOpportunity, PackItem};

pub(super) struct Fit {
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
#[allow(clippy::too_many_arguments)]
pub(super) fn fit(
    items: &[PackItem],
    index: usize,
    available: f32,
    joined: Option<f32>,
    budget: &mut usize,
    first_widths: (f32, f32),
    mut end_available: impl FnMut() -> f32,
    measure: impl Fn(&str) -> (f32, f32),
) -> Fit {
    let (first, mut forced) = piece(&items[0], index).expect("text dispatch");
    let mut text = first.to_owned();
    let (full, trimmed) = first_widths;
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
        let Some(rest) = budget.checked_sub(next.len()) else {
            break;
        };
        *budget = rest;
        if ends.len() > 1 {
            previous_width = measure(previous).0;
        }
        let (pair, pair_trimmed) = measure(&format!("{previous}{next}"));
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
            let exact = measure(&text[..ends[n - 1]]);
            let width = needed(n, exact);
            if width > available {
                return None;
            }
            let at_end = items.get(n).is_none_or(|item| item.source().0 != index);
            (!at_end || width <= end_available()).then_some((n, exact))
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
