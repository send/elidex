//! The steps of the track sizing algorithm that hand out free space: maximize tracks,
//! expand flexible tracks and stretch `auto` tracks (CSS Grid 2 §12.6 to §12.8).

use crate::track::{total_gutters, total_track_size, ResolvedTrack};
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

/// Distribute remaining space among `fr` tracks.
///
/// Implements CSS Grid §12.7.1 "Finding the Size of an fr":
/// 1. Sum non-fr track sizes, which are final here, + gaps.
/// 2. Remaining = available - `non_fr_sum`.
/// 3. Sum all fr values. If sum < 1, clamp to 1 (§12.7.1 step 2).
/// 4. Each fr track gets: (remaining / `effective_fr`) * `fr_value`.
/// 5. If a track's fr-size < base, freeze it at base and redistribute.
///
/// A flexible track ends at no less than its base, also where all factors are 0.
pub(crate) fn distribute_fr(tracks: &mut [ResolvedTrack], available: f32, gap: f32) {
    let non_fr_sum: f32 = tracks
        .iter()
        .filter(|t| !t.is_flexible())
        .map(|t| t.size)
        .sum();

    let remaining = (available - (non_fr_sum + total_gutters(tracks, gap))).max(0.0);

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
