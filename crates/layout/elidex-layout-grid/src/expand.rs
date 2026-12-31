//! The steps of the track sizing algorithm for flexible tracks and for free space: fit flexible
//! tracks to their items (CSS Grid 2 §12.5 step 4), maximize tracks, expand flexible tracks and
//! stretch `auto` tracks (§12.6 to §12.8).

use crate::track::{
    is_intrinsic_breadth, total_gutters, total_track_size, Constraint, ResolvedTrack,
    TrackContribution,
};
use elidex_plugin::TrackBreadth;

/// Maximize tracks (§12.6) in a definite `available`: the free space grows the base sizes of the
/// tracks that are not flexible, up to their growth limits.
pub(crate) fn maximize_tracks(tracks: &mut [ResolvedTrack], available: f32, gap: f32) {
    let bases: f32 = tracks.iter().map(|track| track.base).sum();
    let free = available - (bases + total_gutters(tracks, gap));
    grow_bases(tracks, free, |track| !track.is_flexible());
}

/// Distribute `space` equally to the base sizes of the tracks that `grows` selects, freezing each
/// at its growth limit. Returns the space that is left.
#[allow(clippy::cast_precision_loss)]
pub(crate) fn grow_bases(
    tracks: &mut [ResolvedTrack],
    mut space: f32,
    grows: impl Fn(&ResolvedTrack) -> bool,
) -> f32 {
    let unfrozen = |track: &ResolvedTrack| grows(track) && track.base < track.limit;
    // Each round but the last freezes at least one track.
    loop {
        let count = tracks.iter().filter(|track| unfrozen(track)).count();
        if space <= 0.0 || count == 0 {
            return space;
        }
        let share = space / count as f32;
        let mut frozen = false;
        for track in tracks.iter_mut().filter(|track| unfrozen(track)) {
            let room = track.limit - track.base;
            if room <= share {
                track.base = track.limit;
                space -= room;
                frozen = true;
            }
        }
        if !frozen {
            for track in tracks.iter_mut().filter(|track| unfrozen(track)) {
                track.base += share;
            }
            return 0.0;
        }
    }
}

/// Stretch `auto` tracks (§12.8): the tracks with an `auto` max track sizing function divide the
/// free space that the sized tracks leave of a definite `available`.
#[allow(clippy::cast_precision_loss)]
pub(crate) fn stretch_auto_tracks(tracks: &mut [ResolvedTrack], available: f32, gap: f32) {
    let free = available - total_track_size(tracks, gap);
    let stretched = |track: &ResolvedTrack| track.max_fn == TrackBreadth::Auto;
    let count = tracks.iter().filter(|track| stretched(track)).count();
    if free <= 0.0 || count == 0 {
        return;
    }
    let share = free / count as f32;
    for track in tracks.iter_mut().filter(|track| stretched(track)) {
        track.size += share;
    }
}

/// Grow the base sizes of the flexible tracks to hold the `items` that cross them (§12.5 step 4),
/// in the order of the sub-steps of step 3.
///
/// Both intrinsic constraints use min-content in place of the minimum. Only
/// max-content also grows an auto minimum by the max-content contribution.
pub(crate) fn fit_flexible_tracks(
    tracks: &mut [ResolvedTrack],
    items: &[&TrackContribution],
    gap: f32,
    constraint: Constraint,
    available: Option<f32>,
) {
    if items.is_empty() {
        return;
    }
    let definite = available.is_some();
    grow_by_factors(tracks, items, gap, is_intrinsic_breadth, |item| {
        item.minimum
            .filter(|_| {
                constraint == Constraint::Columns || (constraint == Constraint::Rows && definite)
            })
            .unwrap_or(item.min_content)
    });
    grow_by_factors(
        tracks,
        items,
        gap,
        |min| matches!(min, TrackBreadth::MinContent | TrackBreadth::MaxContent),
        |item| item.min_content,
    );
    grow_by_factors(
        tracks,
        items,
        gap,
        |min| match min {
            TrackBreadth::MaxContent => true,
            TrackBreadth::Auto => {
                constraint == Constraint::MaxContent
                    || (constraint == Constraint::Rows && !definite)
            }
            _ => false,
        },
        |item| item.max_content,
    );
}

/// Distribute what the spanned bases and the crossed gutters leave of the contribution of each
/// item to the flexible tracks whose min track sizing function `affects` selects (§12.5.1).
///
/// The space goes by flex factor. Where the factors of the spanned tracks sum to less than 1,
/// that part of it does, and the rest goes in equal parts. The items are taken together: a track
/// grows by the largest increase that any one item plans for it.
#[allow(clippy::cast_precision_loss)]
fn grow_by_factors(
    tracks: &mut [ResolvedTrack],
    items: &[&TrackContribution],
    gap: f32,
    affects: impl Fn(&TrackBreadth) -> bool,
    contribution: impl Fn(&TrackContribution) -> f32,
) {
    let affected = |track: &ResolvedTrack| track.flex_factor().filter(|_| affects(&track.min_fn));
    let mut planned = vec![0.0_f32; tracks.len()];
    for item in items {
        let spanned = item.spanned(tracks);
        let bases: f32 = spanned.iter().map(|track| track.base).sum();
        let space = contribution(item) - total_gutters(spanned, gap) - bases;
        let count = spanned.iter().filter_map(affected).count();
        if space <= 0.0 || count == 0 {
            continue;
        }
        let factors: f32 = spanned.iter().filter_map(affected).sum();
        let all_factors: f32 = spanned.iter().filter_map(ResolvedTrack::flex_factor).sum();
        // The affected factors can all be 0 beside another flexible track.
        let by_factor = if factors > 0.0 {
            all_factors.min(1.0)
        } else {
            0.0
        };
        let equal_part = (1.0 - by_factor) / count as f32;
        for (planned, track) in planned[item.start..].iter_mut().zip(spanned) {
            if let Some(factor) = affected(track) {
                let ratio = if factors > 0.0 { factor / factors } else { 0.0 };
                *planned = planned.max(space * (by_factor * ratio + equal_part));
            }
        }
    }
    for (track, planned) in tracks.iter_mut().zip(planned) {
        track.base += planned;
    }
}

/// 2^26 px, as for a flex base size: CSS Values 4 §5.1 allows a finite range.
const MAX_FLEXIBLE_SUM: f32 = 67_108_864.0;

/// Expand flexible tracks (§12.7), after the other tracks have their sizes. `items` are the items
/// that cross a flexible track; only an indefinite space reads them.
pub(crate) fn expand_flexible_tracks(
    tracks: &mut [ResolvedTrack],
    items: &[&TrackContribution],
    available: Option<f32>,
    gap: f32,
    constraint: Constraint,
) {
    let fr_in = |tracks: &[ResolvedTrack], space| {
        fr_size(
            tracks,
            space - total_gutters(tracks, gap),
            constraint == Constraint::Rows && available.is_some(),
        )
    };
    let fraction = if let Some(space) = available {
        fr_in(tracks, space)
    } else {
        let by_track = tracks
            .iter()
            .filter_map(|track| Some(track.base / track.flex_factor()?.max(1.0)));
        let by_item = items
            .iter()
            .map(|item| fr_in(item.spanned(tracks), item.max_content));
        let factors: f32 = tracks.iter().filter_map(ResolvedTrack::flex_factor).sum();
        // The space does not bound the products here, so an author's factor could make them
        // infinite. A track keeps its base size above this limit.
        by_track
            .chain(by_item)
            .fold(0.0, f32::max)
            .min(MAX_FLEXIBLE_SUM / factors)
    };
    for track in tracks {
        if let Some(factor) = track.flex_factor() {
            track.size = track.base.max(fraction * factor);
        }
    }
}

/// Find the size of an fr (§12.7.1): the largest size with which `tracks` do not exceed `space`,
/// which is without gutters. Not below 0.
///
/// Step 2 raises the sum of the flex factors to 1. For definite rows this is done once and
/// not in every restart: the base size of a track that is still flexible can lack the content of
/// its items (#11-grid-track-ignores-minimum-contribution), which the full rule would cut.
fn fr_size(tracks: &[ResolvedTrack], space: f32, definite_rows: bool) -> f32 {
    let all_factors: f32 = tracks.iter().filter_map(ResolvedTrack::flex_factor).sum();
    let raised_once = (1.0 - all_factors).max(0.0);
    let mut inflexible = vec![false; tracks.len()];
    // Each round but the last makes at least one track inflexible.
    loop {
        let mut leftover = space;
        let mut factors = 0.0_f32;
        for (track, &inflexible) in tracks.iter().zip(&inflexible) {
            match track.flex_factor() {
                Some(factor) if !inflexible => factors += factor,
                Some(_) => leftover -= track.base,
                None => leftover -= track.size,
            }
        }
        let sum = if definite_rows {
            factors + raised_once
        } else {
            factors.max(1.0)
        };
        // Without a factor above 0 no track reads the size of an fr.
        let fr = if sum > 0.0 {
            leftover.max(0.0) / sum
        } else {
            0.0
        };
        let mut restart = false;
        for (track, inflexible) in tracks.iter().zip(&mut inflexible) {
            let below_base = track
                .flex_factor()
                .is_some_and(|factor| fr * factor < track.base);
            if below_base && !*inflexible {
                *inflexible = true;
                restart = true;
            }
        }
        if !restart {
            return fr;
        }
    }
}
