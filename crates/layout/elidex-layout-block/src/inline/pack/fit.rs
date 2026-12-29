//! Select one paint run from consecutive legal break pieces.
use super::{BreakOpportunity, PackItem};

use std::collections::HashMap;

type Widths = (f32, f32);

// Keys count backwards from the immutable run end, even after a line
// commits. Never key a range by its text: equal words can be distinct cuts.
#[derive(Default)]
pub(super) struct Cache {
    ranges: HashMap<(usize, usize), Widths>,
    searches: HashMap<usize, Search>,
    scans: usize,
}

impl Cache {
    pub(super) fn new(bytes: usize) -> Self {
        Self {
            scans: bytes,
            ..Self::default()
        }
    }
}

#[derive(Default)]
struct Search {
    text: String,
    ends: Vec<usize>,
    // Only a retry stores thresholds. Ordinary lines keep the original
    // byte offsets alone and never have to search them.
    thresholds: Vec<f32>,
    estimate: f32,
    // The first over-wide pair stops a scan, even with negative spacing.
    threshold: f32,
    forced: bool,
}

fn cost(text: &str) -> usize {
    let text = super::trim_mandatory_break(text);
    let trimmed = text.trim_end_matches(super::super::is_collapsible_space);
    text.len().saturating_add(if trimmed.len() == text.len() {
        0
    } else {
        trimmed.len()
    })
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

impl Search {
    fn extend(
        &mut self,
        items: &[PackItem],
        index: usize,
        available: f32,
        budget: &mut usize,
        mut scans: Option<&mut usize>,
        widths: &mut impl FnMut((usize, usize), &str, &mut usize, bool) -> Option<Widths>,
    ) {
        let start = items.len();
        let Search {
            text,
            ends,
            thresholds,
            estimate,
            threshold,
            forced,
        } = self;
        while !*forced && *threshold <= available {
            let n = ends.len();
            let Some((next, mandatory)) = items.get(n).and_then(|i| piece(i, index)) else {
                break;
            };
            // Bound scans across distinct starts too. A replay at this start
            // uses partition_point below and pays neither cost again.
            let scan = scans.as_deref_mut().unwrap_or(budget);
            let Some(rest) = scan.checked_sub(next.len()) else {
                break;
            };
            *scan = rest;
            let prev_start = if n == 1 { 0 } else { ends[n - 2] };
            let previous = &text[prev_start..];
            let previous_width = if n == 1 {
                *estimate
            } else {
                let Some((w, _)) = widths((start - n + 1, 1), previous, budget, false) else {
                    break;
                };
                w
            };
            let Some((pair, trimmed)) = widths(
                (start - n + 1, 2),
                &format!("{previous}{next}"),
                budget,
                false,
            ) else {
                break;
            };
            let prior = *estimate - previous_width;
            text.push_str(next);
            ends.push(text.len());
            *estimate = prior + pair;
            *threshold = threshold.max(prior + trimmed);
            *forced = mandatory;
            if scans.is_some() {
                thresholds.push(*threshold);
            }
        }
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
    let start = items.len();
    let mut local = Search::default();
    let (search, mut ranges, scans) = match cache.as_mut() {
        Some(c) => (
            c.searches.entry(start).or_default(),
            Some(&mut c.ranges),
            Some(&mut c.scans),
        ),
        None => (&mut local, None, None),
    };
    let retry = ranges.is_some();
    let mut widths = |key: (usize, usize), text: &str, budget: &mut usize, required: bool| {
        if let Some(entries) = ranges.as_mut() {
            if let Some(&w) = entries.get(&key) {
                return Some(w);
            }
            if !required {
                *budget = budget.checked_sub(cost(text))?;
            }
            let w = measure(text);
            entries.insert(key, w);
            Some(w)
        } else {
            Some(measure(text))
        }
    };
    let (first, forced) = piece(&items[0], index).expect("text dispatch");
    let initial = widths((start, 1), first, budget, true).expect("first piece is required");
    if search.ends.is_empty() {
        search.text.push_str(first);
        search.ends.push(first.len());
        search.estimate = initial.0;
        search.forced = forced;
        search.threshold = f32::NEG_INFINITY;
    }
    search.extend(items, index, available, budget, scans, &mut widths);
    let Search {
        text,
        ends,
        thresholds,
        forced,
        ..
    } = search;
    let upper = if retry {
        (thresholds.partition_point(|&t| t <= available) + 2).min(ends.len())
    } else {
        ends.len()
    };
    let needed = |count: usize, (full, trimmed): Widths| match joined {
        Some(rest) if items.get(count).is_none_or(|item| item.source().0 != index) => full + rest,
        _ => trimmed,
    };
    // A retry can spend up to six bytes per input byte on pairs and
    // individual pieces. Reserve the remaining two for the fitting prefix
    // instead of shaping the entire rejected prefix first.
    let mut best = (1, initial);
    for n in (2..=upper).rev().take(4) {
        if retry && n > 2 && thresholds[n - 2] > available {
            continue;
        }
        let Some(exact) = widths((start, n), &text[..ends[n - 1]], budget, false) else {
            continue;
        };
        if needed(n, exact) <= available {
            best = (n, exact);
            break;
        }
    }
    let (count, w) = best;
    let end = ends[count - 1];
    let forced = *forced && count == ends.len();
    let text = if retry {
        text[..end].to_owned()
    } else {
        text.truncate(end);
        std::mem::take(text)
    };
    Fit {
        text,
        count,
        full: w.0,
        trimmed: w.1,
        needed: needed(count, w),
        forced,
        wrap: !forced
            && items
                .get(count)
                .and_then(|item| piece(item, index))
                .is_some(),
    }
}

#[test]
fn line_band_distinct_ranges_are_scanned_and_measured_once_on_replay() {
    use std::cell::RefCell;
    use std::collections::HashSet;
    let words: Vec<_> = (0..1000)
        .map(|n| PackItem::Text {
            item_index: 0,
            text: format!("{n:09} "),
            start: crate::source_progress::SourcePosition::byte(10 * n),
            break_after: None,
        })
        .collect();
    let seen = RefCell::new(HashSet::new());
    let measure = |s: &str| {
        // The first word identifies the input position, the length the end.
        assert!(seen.borrow_mut().insert(s.to_owned()), "repeated {s}");
        let len = f32::from(u16::try_from(s.len()).unwrap());
        (len, len - 1.)
    };
    let mut budget = 8 * 10000;
    let mut cache = Cache::new(budget);
    for line in 0..100 {
        let remaining = &words[line * 10..];
        let run = |cache: &mut Cache, budget: &mut usize| {
            fit(remaining, 0, 100., None, budget, measure, Some(cache))
        };
        assert_eq!(run(&mut cache, &mut budget).count, 10);
        let before = (budget, cache.scans);
        assert_eq!(run(&mut cache, &mut budget).count, 10);
        assert_eq!(before, (budget, cache.scans));
    }
}
