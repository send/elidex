//! The steps of the track sizing algorithm that hand out free space: maximize tracks,
//! expand flexible tracks and stretch `auto` tracks (CSS Grid 2 §12.6 to §12.8).

use crate::track::{total_gutters, total_track_size, ResolvedTrack};
use elidex_plugin::TrackBreadth;

/// Maximize tracks (§12.6).
///
/// If free space is positive, grow the bases of tracks that are not flexible up to their growth
/// limits, which are finite after §12.5.
pub(crate) fn maximize_tracks(tracks: &mut [ResolvedTrack], available: f32, gap: f32) {
    let gutters = total_gutters(tracks, gap);

    let used: f32 = tracks.iter().map(|t| t.base).sum();
    let mut free = available - used - gutters;
    if free <= 0.0 {
        return;
    }

    for track in tracks.iter_mut() {
        if track.is_flexible() || free <= 0.0 {
            continue;
        }
        if track.base < track.limit {
            let grow = (track.limit - track.base).min(free);
            track.base += grow;
            free -= grow;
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

/// Distribute remaining space among `fr` tracks.
///
/// Implements CSS Grid §12.7.1 "Finding the Size of an fr":
/// 1. Sum non-fr track sizes + gaps.
/// 2. Remaining = available - `non_fr_sum`.
/// 3. Sum all fr values. If sum < 1, clamp to 1 (§12.7.1 step 2).
/// 4. Each fr track gets: (remaining / `effective_fr`) * `fr_value`.
/// 5. If a track's fr-size < base, freeze it at base and redistribute.
///
/// A flexible track ends at no less than its base, also where all factors are 0.
pub(crate) fn distribute_fr(tracks: &mut [ResolvedTrack], available: f32, gap: f32) {
    let gutters = total_gutters(tracks, gap);

    let non_fr_sum: f32 = tracks
        .iter()
        .filter(|t| !t.is_flexible())
        .map(ResolvedTrack::effective_non_fr_size)
        .sum();

    let remaining = (available - non_fr_sum - gutters).max(0.0);

    let total_fr: f32 = tracks.iter().filter_map(ResolvedTrack::flex_factor).sum();
    let effective_fr = total_fr.max(1.0);

    let mut frozen = vec![false; tracks.len()];
    let mut remaining_space = remaining;
    let mut remaining_fr = effective_fr;

    // O(n) bound: each iteration freezes at least one track, so at most n iterations.
    loop {
        let mut newly_frozen = false;
        for (i, track) in tracks.iter().enumerate() {
            let Some(factor) = track.flex_factor().filter(|_| !frozen[i]) else {
                continue;
            };
            let hypothetical = remaining_space * factor / remaining_fr;
            if hypothetical < track.base {
                frozen[i] = true;
                remaining_space = (remaining_space - track.base).max(0.0);
                remaining_fr = (remaining_fr - factor).max(0.0);
                newly_frozen = true;
            }
        }
        if !newly_frozen {
            break;
        }
    }

    remaining_space = remaining_space.max(0.0);

    for (i, track) in tracks.iter_mut().enumerate() {
        if let Some(factor) = track.flex_factor() {
            if frozen[i] {
                track.size = track.base;
            } else if remaining_fr > 0.0 {
                track.size = remaining_space * factor / remaining_fr;
                track.size = track.size.max(track.base);
            } else {
                track.size = track.base;
            }
        }
    }
}
