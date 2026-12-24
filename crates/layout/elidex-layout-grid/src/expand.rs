//! The steps of the track sizing algorithm that hand out free space: maximize tracks,
//! expand flexible tracks and stretch `auto` tracks (CSS Grid 2 §12.6 to §12.8).

use crate::track::ResolvedTrack;
use elidex_layout_block::total_gap;

/// Phase 3: Maximize tracks (§12.5).
///
/// If free space is positive, grow non-fr track bases up to their growth limits.
#[allow(clippy::cast_precision_loss)]
pub(crate) fn maximize_tracks(tracks: &mut [ResolvedTrack], available: f32, gap: f32) {
    let total_gap = total_gap(tracks.len(), gap);

    let used: f32 = tracks.iter().map(|t| t.base).sum();
    let mut free = available - used - total_gap;
    if free <= 0.0 {
        return;
    }

    // Grow non-fr tracks that have room between base and limit.
    // Process tracks with finite limits first.
    for track in tracks.iter_mut() {
        if track.fr > 0.0 || free <= 0.0 {
            continue;
        }
        if track.limit < f32::INFINITY && track.base < track.limit {
            let grow = (track.limit - track.base).min(free);
            track.base += grow;
            free -= grow;
        }
    }

    // If there's still free space, grow tracks with infinite limits.
    if free > 0.0 {
        let infinite_count = tracks
            .iter()
            .filter(|t| t.fr == 0.0 && t.limit == f32::INFINITY)
            .count();
        if infinite_count > 0 {
            let share = free / infinite_count as f32;
            for track in tracks.iter_mut() {
                if track.fr == 0.0 && track.limit == f32::INFINITY {
                    track.base += share;
                }
            }
        }
    }
}

/// Phase 4: Stretch auto tracks (§12.6).
///
/// When `align-content`/`justify-content` is `normal` or `stretch`,
/// auto tracks are expanded equally to fill remaining space.
#[allow(clippy::cast_precision_loss)]
pub(crate) fn stretch_auto_tracks(tracks: &mut [ResolvedTrack], available: f32, gap: f32) {
    let total_gap = total_gap(tracks.len(), gap);

    let used: f32 = tracks
        .iter()
        .map(|t| {
            if t.fr == 0.0 {
                t.effective_non_fr_size()
            } else {
                0.0
            }
        })
        .sum();
    let free = available - used - total_gap;
    if free <= 0.0 {
        return;
    }

    let auto_count = tracks.iter().filter(|t| t.intrinsic && t.fr == 0.0).count();
    if auto_count == 0 {
        return;
    }

    let share = free / auto_count as f32;
    for track in tracks.iter_mut() {
        if track.intrinsic && track.fr == 0.0 {
            let current = track.effective_non_fr_size();
            let new_size = current + share;
            track.base = new_size;
            track.limit = new_size;
        }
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
pub(crate) fn distribute_fr(tracks: &mut [ResolvedTrack], available: f32, gap: f32) {
    let total_gap = total_gap(tracks.len(), gap);

    let non_fr_sum: f32 = tracks
        .iter()
        .filter(|t| t.fr == 0.0)
        .map(ResolvedTrack::effective_non_fr_size)
        .sum();

    let remaining = (available - non_fr_sum - total_gap).max(0.0);

    let total_fr: f32 = tracks.iter().map(|t| t.fr).sum();
    if total_fr <= 0.0 {
        return;
    }

    let effective_fr = total_fr.max(1.0);

    let mut frozen = vec![false; tracks.len()];
    let mut remaining_space = remaining;
    let mut remaining_fr = effective_fr;

    // O(n) bound: each iteration freezes at least one track, so at most n iterations.
    loop {
        let mut newly_frozen = false;
        for (i, track) in tracks.iter().enumerate() {
            if frozen[i] || track.fr <= 0.0 {
                continue;
            }
            let hypothetical = remaining_space * track.fr / remaining_fr;
            if hypothetical < track.base {
                frozen[i] = true;
                remaining_space = (remaining_space - track.base).max(0.0);
                remaining_fr = (remaining_fr - track.fr).max(0.0);
                newly_frozen = true;
            }
        }
        if !newly_frozen {
            break;
        }
    }

    remaining_space = remaining_space.max(0.0);

    for (i, track) in tracks.iter_mut().enumerate() {
        if track.fr > 0.0 {
            if frozen[i] {
                track.size = track.base;
            } else if remaining_fr > 0.0 {
                track.size = remaining_space * track.fr / remaining_fr;
                track.size = track.size.max(track.base);
            } else {
                track.size = track.base;
            }
        }
    }
}
