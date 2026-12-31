//! Grid track sizing algorithm.
//!
//! Resolves track sizes from `TrackSize` definitions (explicit or implicit),
//! including `fr` unit distribution, `minmax()`, and percentage resolution.
//! Implements the track sizing algorithm of CSS Grid 2 §12.3 with multi-span item support;
//! the steps that hand out free space are in `expand`.

use crate::expand::{
    expand_flexible_tracks, fit_flexible_tracks, grow_bases, maximize_tracks, stretch_auto_tracks,
};
use elidex_plugin::{TrackBreadth, TrackSize};

// ---------------------------------------------------------------------------
// ResolvedTrack
// ---------------------------------------------------------------------------

/// A resolved track with its final pixel size.
#[derive(Clone, Debug)]
pub(crate) struct ResolvedTrack {
    /// Base size — the minimum the track should be.
    pub(crate) base: f32,
    /// Growth limit — the maximum the track can grow to.
    pub(crate) limit: f32,
    /// The min track sizing function (CSS Grid 2 §12.2).
    pub(crate) min_fn: TrackBreadth,
    /// The max track sizing function (CSS Grid 2 §12.2).
    pub(crate) max_fn: TrackBreadth,
    /// A flexible track whose intrinsic minimum is written in `minmax()`. Until
    /// #11-grid-track-ignores-minimum-contribution only such a flexible track takes a base size
    /// in §12.5 steps 2 and 3; step 4 does not read this.
    pub(crate) written_minimum: bool,
    /// Final resolved size in pixels.
    pub(crate) size: f32,
    /// Whether this track was collapsed by auto-fit (CSS Grid §7.2.3.2).
    /// Collapsed tracks have size 0 and their adjacent gutters are also collapsed.
    pub(crate) collapsed: bool,
}

impl ResolvedTrack {
    /// A track with a fixed size.
    pub(crate) fn from_fixed_size(size: f32) -> Self {
        Self {
            base: size,
            limit: size,
            min_fn: TrackBreadth::Length(size),
            max_fn: TrackBreadth::Length(size),
            written_minimum: false,
            size,
            collapsed: false,
        }
    }

    /// The flex factor; `None` where the track is not flexible.
    pub(crate) fn flex_factor(&self) -> Option<f32> {
        match self.max_fn {
            TrackBreadth::Fr(factor) => Some(factor),
            _ => None,
        }
    }

    pub(crate) fn is_flexible(&self) -> bool {
        self.flex_factor().is_some()
    }

    /// Whether the items in the track give it a size.
    fn is_sized_by_items(&self) -> bool {
        if self.is_flexible() {
            self.written_minimum
        } else {
            is_intrinsic_breadth(&self.min_fn) || is_intrinsic_breadth(&self.max_fn)
        }
    }

    /// The base size (§12.5 step 2) that the track, with an `auto` minimum, takes from an item in
    /// it with the minimum contribution `minimum`. In an indefinite space this is the limited
    /// min-content contribution: at most the fixed max track sizing function or the argument of
    /// `fit-content()`, and at least the minimum contribution.
    fn base_for_minimum(&self, minimum: f32, min_content: f32, definite: bool) -> f32 {
        if definite {
            return minimum;
        }
        let cap = match self.max_fn {
            TrackBreadth::Length(px) | TrackBreadth::FitContent(px) => px,
            _ => f32::INFINITY,
        };
        min_content.min(cap).max(minimum)
    }

    /// Effective size for a non-fr track: `max(base, limit)` when limit is
    /// finite, otherwise just `base`.
    pub(crate) fn effective_non_fr_size(&self) -> f32 {
        if self.limit < f32::INFINITY {
            self.base.max(self.limit)
        } else {
            self.base
        }
    }
}

// ---------------------------------------------------------------------------
// TrackContribution
// ---------------------------------------------------------------------------

/// A grid item's intrinsic size contribution to the track sizing algorithm.
///
/// Each item contributes min-content and max-content sizes to the tracks it spans.
/// Items are processed by span size (span=1 first, then increasing span).
#[derive(Clone, Debug)]
pub(crate) struct TrackContribution {
    /// Starting track index (0-based).
    pub(crate) start: usize,
    /// Number of tracks spanned.
    pub(crate) span: usize,
    /// Min-content contribution (narrow-probe layout).
    pub(crate) min_content: f32,
    /// Max-content contribution (full-width layout).
    pub(crate) max_content: f32,
    /// The minimum contribution (CSS Grid 2 §12.5 step 2) where the caller knows it. `None`: the
    /// min-content contribution stands in for it, and for the limited min-content contribution
    /// of an indefinite space (#11-grid-track-ignores-minimum-contribution).
    pub(crate) minimum: Option<f32>,
}

impl TrackContribution {
    /// The tracks that the item spans.
    pub(crate) fn spanned<'t>(&self, tracks: &'t [ResolvedTrack]) -> &'t [ResolvedTrack] {
        let end = (self.start + self.span).min(tracks.len());
        tracks.get(self.start..end).unwrap_or_default()
    }
}

// ---------------------------------------------------------------------------
// Track resolution
// ---------------------------------------------------------------------------

/// CSS Grid 2 §12.2. A min-content constraint has zero free space, but
/// unlike a grid laid out at zero width it supplies no percentage basis.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Constraint {
    Rows,
    Columns,
    MinContent,
    MaxContent,
}

/// What the track sizing algorithm reads, for the columns or the rows of a grid.
pub(crate) struct TrackInput<'a> {
    pub(crate) definitions: &'a [TrackSize],
    /// Per-item intrinsic size contributions.
    pub(crate) contributions: &'a [TrackContribution],
    /// The tracks that `auto-fit` collapses, one flag per definition: a fixed size of 0 and,
    /// as in [`total_gutters`], no gutter beside them.
    pub(crate) collapsed: &'a [bool],
    /// The available grid space (CSS Grid 2 §12.2); `None` where it is indefinite.
    pub(crate) available: Option<f32>,
    pub(crate) gap: f32,
    pub(crate) constraint: Constraint,
    /// Whether the content distribution of the axis is `normal` or `stretch`: `auto` tracks then
    /// take the space that is left of a definite `available` (CSS Grid 2 §12.8).
    pub(crate) stretch: bool,
}

/// Size the tracks of one axis (CSS Grid 2 §12.3), in an indefinite space under a max-content
/// constraint.
pub(crate) fn resolve_tracks(input: &TrackInput<'_>) -> Vec<ResolvedTrack> {
    let &TrackInput {
        definitions,
        contributions,
        collapsed,
        available,
        gap,
        constraint,
        stretch,
    } = input;
    debug_assert_eq!(definitions.len(), collapsed.len());
    if definitions.is_empty() {
        return Vec::new();
    }

    // §12.4.
    let mut tracks: Vec<ResolvedTrack> = definitions
        .iter()
        .zip(collapsed)
        .map(|(def, &collapsed)| {
            if collapsed {
                // §7.2.3.2: "a fixed track sizing function of 0px".
                ResolvedTrack {
                    collapsed,
                    ..ResolvedTrack::from_fixed_size(0.0)
                }
            } else {
                initialize_track(def, available)
            }
        })
        .collect();

    // §12.5 steps 2 and 3. In a definite space an item that crosses a flexible track without a
    // known minimum contribution is counted here, for the other tracks that it crosses
    // (#11-grid-track-ignores-minimum-contribution).
    let (crossing, others): (Vec<_>, Vec<_>) = contributions.iter().partition(|item| {
        (available.is_none() || item.minimum.is_some())
            && item.spanned(&tracks).iter().any(ResolvedTrack::is_flexible)
    });
    resolve_intrinsic_sizes(&mut tracks, &others, available.is_some());

    // The growth limit of a fit-content() track is at most its argument.
    for (track, def) in tracks.iter_mut().zip(definitions) {
        if let TrackSize::FitContent(cap) = def {
            if let Some(limit) = cap.used_value(input.available) {
                track.limit = track.limit.min(limit).max(track.base);
            }
        }
    }

    if constraint == Constraint::Rows {
        complete_spanned_bases(&mut tracks, &others);
    }

    // §12.5 step 4. Step 5 is not done for the flexible tracks: nothing reads their growth limits
    // after this.
    fit_flexible_tracks(&mut tracks, &crossing, gap, constraint, available);

    // CSS Grid 2 §12.6–7. No free space and a zero flex fraction.
    if constraint == Constraint::MinContent {
        for track in &mut tracks {
            track.size = track.base;
        }
        return tracks;
    }

    // §12.6. In an indefinite space the free space is infinite.
    let shared_space = available.filter(|_| constraint == Constraint::Rows);
    if let Some(space) = shared_space {
        maximize_tracks(&mut tracks, space, gap);
    }
    for track in tracks.iter_mut().filter(|track| !track.is_flexible()) {
        track.size = if shared_space.is_some() {
            track.base
        } else {
            track.effective_non_fr_size()
        }
        .max(0.0);
    }

    expand_flexible_tracks(&mut tracks, &crossing, available, gap);

    if let (true, Some(space)) = (stretch, available) {
        stretch_auto_tracks(&mut tracks, space, gap);
    }

    tracks
}

/// Initialize a single track from its definition (§12.4).
///
/// Sets base size to the track minimum and growth limit to the track maximum.
/// Intrinsic tracks start at 0 base / infinity limit (before item contributions).
fn initialize_track(def: &TrackSize, available: Option<f32>) -> ResolvedTrack {
    let percentage_basis = available.unwrap_or(0.0);
    let track = |base, limit, min_fn, max_fn| ResolvedTrack {
        base,
        limit,
        min_fn,
        max_fn,
        written_minimum: false,
        size: 0.0,
        collapsed: false,
    };
    // §12.2: a `<flex>` or `fit-content()` track has the minimum `auto`.
    let unbounded = |max_fn| track(0.0, f32::INFINITY, TrackBreadth::Auto, max_fn);
    match def {
        TrackSize::Length(_) | TrackSize::Percentage(_) | TrackSize::Calc(_) => {
            ResolvedTrack::from_fixed_size(def.fixed_size(percentage_basis).unwrap_or_default())
        }
        TrackSize::Fr(f) => unbounded(TrackBreadth::Fr(*f)),
        TrackSize::Auto => unbounded(TrackBreadth::Auto),
        // §7.2.1: a percentage of an indefinite space is no limit.
        TrackSize::FitContent(cap) => unbounded(
            cap.used_value(available)
                .map_or(TrackBreadth::MaxContent, TrackBreadth::FitContent),
        ),
        TrackSize::MinMax(min_breadth, max_breadth) => ResolvedTrack {
            written_minimum: matches!(**max_breadth, TrackBreadth::Fr(_))
                && is_intrinsic_breadth(min_breadth),
            ..track(
                resolve_breadth_as_min(min_breadth, percentage_basis, 0.0, 0.0),
                resolve_breadth_as_max(max_breadth, percentage_basis, 0.0, 0.0),
                (**min_breadth).clone(),
                (**max_breadth).clone(),
            )
        },
    }
}

/// Whether the max track sizing function of a definition is flexible.
pub(crate) fn is_flexible_definition(definition: &TrackSize) -> bool {
    match definition {
        TrackSize::Fr(_) => true,
        TrackSize::MinMax(_, max) => matches!(**max, TrackBreadth::Fr(_)),
        _ => false,
    }
}

/// Check if a track breadth is intrinsic (Auto/MinContent/MaxContent/FitContent).
pub(crate) fn is_intrinsic_breadth(breadth: &TrackBreadth) -> bool {
    matches!(
        breadth,
        TrackBreadth::Auto
            | TrackBreadth::MinContent
            | TrackBreadth::MaxContent
            | TrackBreadth::FitContent(_)
    )
}

/// Resolve intrinsic track sizes from item contributions (§12.5 steps 2 and 3).
///
/// Processes items in order of increasing span:
/// 1. span=1 items set base/limit directly from min/max-content contributions
/// 2. span>1 items distribute extra space across spanned intrinsic tracks
///
/// A track with an `auto` minimum reads the minimum contribution of an item where that is known
/// (`base_for_minimum`).
fn resolve_intrinsic_sizes(
    tracks: &mut [ResolvedTrack],
    contributions: &[&TrackContribution],
    definite: bool,
) {
    // Separate span=1 and span>1 contributions.
    let mut multi_span: Vec<&TrackContribution> = Vec::new();

    // Process span=1 items first.
    for contrib in contributions {
        if contrib.span == 1 {
            if contrib.start < tracks.len() {
                let track = &mut tracks[contrib.start];
                if track.is_sized_by_items() {
                    let minimum = contrib
                        .minimum
                        .filter(|_| track.min_fn == TrackBreadth::Auto);
                    let base = minimum.map_or(contrib.min_content, |minimum| {
                        track.base_for_minimum(minimum, contrib.min_content, definite)
                    });
                    track.base = track.base.max(base);
                    let fixed_maximum = matches!(
                        track.max_fn,
                        TrackBreadth::Length(_)
                            | TrackBreadth::Percentage(_)
                            | TrackBreadth::Calc(_)
                    );
                    // Set limit from max-content. For infinity limits (uninitialized),
                    // directly replace; for finite limits, take the max. A fixed limit only
                    // follows the base size, where the minimum contribution is known.
                    if track.limit == f32::INFINITY {
                        track.limit = contrib.max_content;
                    } else if minimum.is_some() && fixed_maximum {
                        track.limit = track.limit.max(track.base);
                    } else {
                        track.limit = track.limit.max(contrib.max_content);
                    }
                }
            }
        } else {
            multi_span.push(contrib);
        }
    }

    // §12.4 step 2.3: If a track's growth limit is infinity after span=1,
    // set it equal to its base size.
    for track in tracks.iter_mut() {
        if !track.is_flexible() && track.limit == f32::INFINITY {
            track.limit = track.base;
        }
    }

    // Sort multi-span items by span (ascending) per §12.5.
    multi_span.sort_by_key(|c| c.span);

    // Process multi-span items.
    for contrib in &multi_span {
        let end = (contrib.start + contrib.span).min(tracks.len());
        if contrib.start >= tracks.len() || end <= contrib.start {
            continue;
        }

        // Distribute min-content contribution to base sizes.
        distribute_extra_to_bases(tracks, contrib.start, end, contrib.min_content);

        // Distribute max-content contribution to growth limits.
        distribute_extra_to_limits(tracks, contrib.start, end, contrib.max_content);
    }
}

/// Distribute what is left of the contribution of a spanning item to the base sizes, up to the
/// growth limits: first of the tracks that items give a size, then of the other tracks that are
/// not flexible (§12.5.1 steps 2.2 and 2.3).
///
/// `resolve_intrinsic_sizes` stops at growth limits that the same item raises afterwards.
fn complete_spanned_bases(tracks: &mut [ResolvedTrack], contributions: &[&TrackContribution]) {
    let mut spanning: Vec<_> = contributions.iter().filter(|item| item.span > 1).collect();
    spanning.sort_by_key(|item| item.span);
    for item in spanning {
        let end = (item.start + item.span).min(tracks.len());
        let Some(spanned) = tracks.get_mut(item.start..end) else {
            continue;
        };
        if !spanned.iter().any(ResolvedTrack::is_sized_by_items) {
            continue;
        }
        let bases: f32 = spanned.iter().map(|track| track.base).sum();
        let affected = |track: &ResolvedTrack| track.is_sized_by_items() && !track.is_flexible();
        let left = grow_bases(spanned, item.min_content - bases, affected);
        grow_bases(spanned, left, |track| {
            !track.is_sized_by_items() && !track.is_flexible()
        });
    }
}

/// Distribute extra min-content space across spanned track bases (§12.5).
///
/// Extra space = item contribution - sum of spanned track bases.
/// Distributes to intrinsic tracks only; if all tracks are fixed, skip
/// (CSS Grid §12.5: only intrinsic tracks participate in distribution).
fn distribute_extra_to_bases(
    tracks: &mut [ResolvedTrack],
    start: usize,
    end: usize,
    contribution: f32,
) {
    let current_sum: f32 = tracks[start..end].iter().map(|t| t.base).sum();
    let extra = contribution - current_sum;
    if extra <= 0.0 {
        return;
    }

    let intrinsic_count = tracks[start..end]
        .iter()
        .filter(|t| t.is_sized_by_items())
        .count();

    if intrinsic_count > 0 {
        distribute_evenly_with_freeze(tracks, start, end, extra, true, true);
    }
    // If all spanned tracks are fixed, do nothing — fixed tracks don't grow.
}

/// Distribute extra max-content space across spanned track limits (§12.5).
fn distribute_extra_to_limits(
    tracks: &mut [ResolvedTrack],
    start: usize,
    end: usize,
    contribution: f32,
) {
    let current_sum: f32 = tracks[start..end]
        .iter()
        .map(|t| {
            if t.limit < f32::INFINITY {
                t.limit
            } else {
                t.base
            }
        })
        .sum();
    let extra = contribution - current_sum;
    if extra <= 0.0 {
        return;
    }

    let intrinsic_count = tracks[start..end]
        .iter()
        .filter(|t| t.is_sized_by_items())
        .count();

    if intrinsic_count > 0 {
        distribute_evenly_with_freeze(tracks, start, end, extra, true, false);
    }
    // If all spanned tracks are fixed, do nothing — fixed tracks don't grow.
}

/// Distribute `extra` space evenly among eligible tracks with a freeze loop.
///
/// When `intrinsic_only` is true, only intrinsic tracks receive space.
/// When `to_base` is true, distributes to base; otherwise to limit.
/// Tracks that would exceed their limit (for base distribution) are frozen.
fn distribute_evenly_with_freeze(
    tracks: &mut [ResolvedTrack],
    start: usize,
    end: usize,
    extra: f32,
    intrinsic_only: bool,
    to_base: bool,
) {
    let count = end - start;
    let mut frozen = vec![false; count];
    let mut remaining = extra;

    // Each iteration freezes at least one track, so at most `count` iterations.
    for _ in 0..count {
        let eligible: usize = (0..count)
            .filter(|&i| !frozen[i] && (!intrinsic_only || tracks[start + i].is_sized_by_items()))
            .count();
        if eligible == 0 || remaining <= 0.0 {
            break;
        }

        #[allow(clippy::cast_precision_loss)]
        let share = remaining / eligible as f32;
        let mut newly_frozen = false;

        for i in 0..count {
            if frozen[i] || (intrinsic_only && !tracks[start + i].is_sized_by_items()) {
                continue;
            }
            let track = &tracks[start + i];
            if to_base && track.limit < f32::INFINITY {
                let new_base = track.base + share;
                if new_base > track.limit {
                    // Freeze at limit.
                    let added = track.limit - track.base;
                    tracks[start + i].base = track.limit;
                    remaining -= added;
                    frozen[i] = true;
                    newly_frozen = true;
                }
            }
        }

        if !newly_frozen {
            // No freezing needed — distribute evenly.
            for i in 0..count {
                if frozen[i] || (intrinsic_only && !tracks[start + i].is_sized_by_items()) {
                    continue;
                }
                if to_base {
                    tracks[start + i].base += share;
                } else if tracks[start + i].limit == f32::INFINITY {
                    tracks[start + i].limit = tracks[start + i].base + share;
                } else {
                    tracks[start + i].limit += share;
                }
            }
            break;
        }
    }
}

// ---------------------------------------------------------------------------
// Breadth resolution helpers
// ---------------------------------------------------------------------------

/// Resolve a `TrackBreadth` as a minimum value (CSS Grid §12.3).
fn resolve_breadth_as_min(
    breadth: &TrackBreadth,
    available: f32,
    min_content: f32,
    max_content: f32,
) -> f32 {
    match breadth {
        TrackBreadth::Length(_) | TrackBreadth::Percentage(_) | TrackBreadth::Calc(_) => {
            breadth.fixed_size(available).unwrap_or_default()
        }
        // CSS Grid §7.2.1: `<flex>` in the min position of `minmax()` is treated
        // as `auto` (resolved to min-content).
        TrackBreadth::Auto
        | TrackBreadth::MinContent
        | TrackBreadth::Fr(_)
        | TrackBreadth::FitContent(_) => min_content,
        TrackBreadth::MaxContent => max_content,
    }
}

/// Resolve a `TrackBreadth` as a maximum value (CSS Grid §12.3).
fn resolve_breadth_as_max(
    breadth: &TrackBreadth,
    available: f32,
    min_content: f32,
    max_content: f32,
) -> f32 {
    match breadth {
        TrackBreadth::Length(_) | TrackBreadth::Percentage(_) | TrackBreadth::Calc(_) => {
            breadth.fixed_size(available).unwrap_or_default()
        }
        TrackBreadth::Auto | TrackBreadth::MaxContent => max_content.max(0.0),
        TrackBreadth::MinContent => min_content.max(0.0),
        TrackBreadth::Fr(f) => {
            if *f > 0.0 {
                f32::INFINITY
            } else {
                0.0
            }
        }
        // CSS Grid §7.2.4: fit-content(limit) as max → min(limit, max-content).
        TrackBreadth::FitContent(limit) => limit.min(max_content).max(0.0),
    }
}

// ---------------------------------------------------------------------------
// Track positions and totals
// ---------------------------------------------------------------------------

/// Whether there is a gutter between two adjacent tracks: not beside a collapsed track.
/// By CSS Grid 2 §11.1 one gutter stays where a collapsed track has a gutter on both sides
/// (#11-grid-collapsed-track-drops-both-gutters).
fn has_gutter(track: &ResolvedTrack, next: &ResolvedTrack) -> bool {
    !track.collapsed && !next.collapsed
}

/// The sum of the gutters between the tracks.
#[allow(clippy::cast_precision_loss)]
pub(crate) fn total_gutters(tracks: &[ResolvedTrack], gap: f32) -> f32 {
    let count = tracks
        .windows(2)
        .filter(|pair| has_gutter(&pair[0], &pair[1]))
        .count();
    gap * count as f32
}

/// Compute track positions (cumulative offsets from the content edge).
///
/// Returns a vector of starting positions for each track.
pub(crate) fn compute_track_positions(tracks: &[ResolvedTrack], gap: f32) -> Vec<f32> {
    let mut positions = Vec::with_capacity(tracks.len());
    let mut offset = 0.0;
    for (i, track) in tracks.iter().enumerate() {
        positions.push(offset);
        offset += track.size;
        if tracks
            .get(i + 1)
            .is_some_and(|next| has_gutter(track, next))
        {
            offset += gap;
        }
    }
    positions
}

/// Get the total size of all tracks plus gaps. It is rounded once, not at each track, so that as
/// many repeated tracks fit it as were added up.
#[allow(clippy::cast_possible_truncation)]
pub(crate) fn total_track_size(tracks: &[ResolvedTrack], gap: f32) -> f32 {
    let sizes: f64 = tracks.iter().map(|t| f64::from(t.size)).sum();
    (sizes + f64::from(total_gutters(tracks, gap))) as f32
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn contrib(start: usize, span: usize, min: f32, max: f32) -> TrackContribution {
        TrackContribution {
            start,
            span,
            min_content: min,
            max_content: max,
            minimum: None,
        }
    }

    fn sized(
        definitions: &[TrackSize],
        available: f32,
        contributions: &[TrackContribution],
        stretch: bool,
    ) -> Vec<ResolvedTrack> {
        resolve_tracks(&TrackInput {
            definitions,
            contributions,
            collapsed: &vec![false; definitions.len()],
            available: Some(available),
            gap: 0.0,
            constraint: Constraint::Columns,
            stretch,
        })
    }

    #[test]
    fn single_span_unchanged() {
        // 2 auto tracks, span=1 items
        let defs = vec![TrackSize::Auto, TrackSize::Auto];
        let contribs = vec![contrib(0, 1, 50.0, 100.0), contrib(1, 1, 30.0, 80.0)];
        let tracks = sized(&defs, 500.0, &contribs, false);
        assert_eq!(tracks.len(), 2);
        // After maximize, auto tracks should grow to fill available space.
        // Track 0 has base=50, limit=100. Track 1 has base=30, limit=80.
        // Maximize: free=500-80=420. Track 0 grows to 100 (free=370), Track 1 grows to 80 (free=290).
        // Then infinite limit tracks get remaining (none here).
        assert!(tracks[0].size >= 100.0);
        assert!(tracks[1].size >= 80.0);
    }

    #[test]
    fn multi_span_equal_distribution() {
        // 2 auto tracks, one span=2 item
        let defs = vec![TrackSize::Auto, TrackSize::Auto];
        let contribs = vec![contrib(0, 2, 100.0, 200.0)];
        let tracks = sized(&defs, 500.0, &contribs, false);
        // Each track gets 50 min-content, 100 max-content initially.
        // After maximize, they should grow.
        assert!(tracks[0].size >= 50.0);
        assert!(tracks[1].size >= 50.0);
        let total = tracks[0].size + tracks[1].size;
        assert!(total >= 100.0);
    }

    #[test]
    fn multi_span_intrinsic_only_distribution() {
        // 1 fixed track (100px) + 1 auto track, span=2 item
        let defs = vec![TrackSize::Length(100.0), TrackSize::Auto];
        let contribs = vec![contrib(0, 2, 200.0, 300.0)];
        let tracks = sized(&defs, 500.0, &contribs, false);
        // Fixed track stays at 100. Auto track gets extra: 200-100=100 for base.
        assert_eq!(tracks[0].size, 100.0);
        assert!(tracks[1].size >= 100.0);
    }

    #[test]
    fn multi_span_freeze_loop() {
        // 3 auto tracks with span=1 items setting limits, plus a span=3 item
        let defs = vec![TrackSize::Auto, TrackSize::Auto, TrackSize::Auto];
        let contribs = vec![
            contrib(0, 1, 10.0, 20.0),
            contrib(1, 1, 10.0, 20.0),
            contrib(2, 1, 10.0, 20.0),
            contrib(0, 3, 90.0, 150.0),
        ];
        let tracks = sized(&defs, 500.0, &contribs, false);
        // span=1: each track base=10, limit=20
        // span=3 min=90: extra=90-30=60, each gets 20 → base=30 each
        // But limit was set to 20 by §12.4 step 2.3, so freeze loop applies
        assert_eq!(tracks.len(), 3);
        let total_base: f32 = tracks.iter().map(|t| t.size).sum();
        assert!(total_base >= 90.0);
    }

    #[test]
    fn growth_limit_infinity_init() {
        // Auto track with no span=1 items — limit should be set to base after span=1 phase
        let defs = vec![TrackSize::Auto, TrackSize::Auto];
        let contribs = vec![contrib(0, 2, 100.0, 200.0)];
        let tracks = sized(&defs, 500.0, &contribs, false);
        // After span=1 (none), limits go from infinity → 0 (base).
        // Then span=2 distributes. Each should get at least 50.
        assert!(tracks[0].size >= 50.0);
        assert!(tracks[1].size >= 50.0);
    }

    #[test]
    fn maximize_phase() {
        // Single auto track, small content, large available
        let defs = vec![TrackSize::Auto];
        let contribs = vec![contrib(0, 1, 50.0, 100.0)];
        let tracks = sized(&defs, 500.0, &contribs, false);
        // After maximize, track should grow up to limit then beyond (infinite limit → 500).
        // limit was set to 100 by span=1, then §12.4 step 2.3 doesn't apply (limit is finite).
        // maximize grows base from 50 to 100 (limit). Then no infinite limits.
        // effective_non_fr_size = max(100, 100) = 100.
        assert_eq!(tracks[0].size, 100.0);
    }

    #[test]
    fn stretch_auto_tracks_test() {
        let defs = vec![TrackSize::Auto, TrackSize::Length(100.0)];
        let contribs = vec![contrib(0, 1, 50.0, 80.0)];
        let tracks = sized(&defs, 500.0, &contribs, true);
        // Without stretch: auto track = 80 (limit after maximize).
        // With stretch: free = 500 - 80 - 100 = 320. Auto gets +320.
        assert_eq!(tracks[0].size, 400.0);
        assert_eq!(tracks[1].size, 100.0);
    }

    #[test]
    fn fit_content_uses_the_available_axis() {
        use elidex_plugin::Dimension;
        for cap in [Dimension::Length(50.), Dimension::Percentage(25.)] {
            let tracks = sized(
                &[TrackSize::FitContent(cap)],
                200.,
                &[contrib(0, 1, 10., 120.)],
                false,
            );
            assert_eq!(tracks[0].size, 50.);
        }
    }

    #[test]
    fn fit_content_spanning() {
        let defs = vec![
            TrackSize::FitContent(elidex_plugin::Dimension::Length(150.0)),
            TrackSize::Auto,
        ];
        let contribs = vec![contrib(0, 1, 30.0, 200.0), contrib(1, 1, 20.0, 60.0)];
        let tracks = sized(&defs, 500.0, &contribs, false);
        // FitContent(150) is intrinsic: base=30 (min-content), limit capped at min(150, 200)=150.
        // After §12.4 step 2.3: limit is finite (150), no change.
        // Maximize: base grows from 30 to 150 (limit).
        assert!(tracks[0].size <= 150.0);
        assert!(tracks[0].size >= 30.0);
    }

    #[test]
    fn fr_and_intrinsic_mixed() {
        let defs = vec![TrackSize::Fr(1.0), TrackSize::Auto];
        let contribs = vec![contrib(1, 1, 50.0, 100.0)];
        let tracks = sized(&defs, 500.0, &contribs, false);
        // Auto track: base=50, limit=100, after maximize grows to 100.
        // Fr track: remaining = 500 - 100 = 400.
        assert_eq!(tracks[1].size, 100.0);
        assert!((tracks[0].size - 400.0).abs() < 1.0);
    }

    #[test]
    fn empty_grid() {
        let defs: Vec<TrackSize> = vec![];
        let tracks = sized(&defs, 500.0, &[], false);
        assert!(tracks.is_empty());
    }

    #[test]
    fn negative_free_space() {
        // Items larger than available space — no overflow panic
        let defs = vec![TrackSize::Auto, TrackSize::Auto];
        let contribs = vec![contrib(0, 1, 300.0, 400.0), contrib(1, 1, 300.0, 400.0)];
        let tracks = sized(&defs, 500.0, &contribs, false);
        // Both tracks want 400, available is 500. Maximize grows to limit (400 each).
        // effective size = max(400, 400) = 400 each. Total = 800 > 500 but that's OK.
        assert_eq!(tracks[0].size, 400.0);
        assert_eq!(tracks[1].size, 400.0);
    }

    #[test]
    fn span_sort_order() {
        // Ensure span=2 is processed before span=3
        let defs = vec![TrackSize::Auto, TrackSize::Auto, TrackSize::Auto];
        let contribs = vec![contrib(0, 3, 300.0, 600.0), contrib(0, 2, 200.0, 400.0)];
        let tracks = sized(&defs, 1000.0, &contribs, false);
        // span=2 processed first: tracks[0..2] get 100 each (200/2).
        // span=3: sum bases = 300 (100+100+100 after span=2). 300-300=0, no extra.
        // Wait: span=2 only covers tracks 0..2. Track 2 base is 0.
        // span=2 first: extra=200-0=200, each of [0,1] gets 100 → base=100 each.
        // span=3: sum bases = 100+100+0=200. extra=300-200=100. Distributed to all 3.
        // Each gets ~33.3 → bases: 133.3, 133.3, 33.3
        let total: f32 = tracks.iter().map(|t| t.base).sum();
        assert!(total >= 300.0);
        assert_eq!(tracks.len(), 3);
    }
}
