//! The steps of track sizing that hand out free space, on tracks without a layout.

use crate::track::{resolve_tracks, total_track_size, TrackInput};
use elidex_plugin::{TrackBreadth, TrackSize};

/// CSS Grid 2 §7.2.3.2: the flexible tracks beside a collapsed track share its size and its
/// gutter, and the grid stays full.
#[test]
fn flexible_tracks_take_the_space_of_collapsed_tracks() {
    let repeated = TrackSize::MinMax(
        Box::new(TrackBreadth::Length(80.0)),
        Box::new(TrackBreadth::Fr(1.0)),
    );
    for (implicit, collapsed, want) in [
        (repeated.clone(), [false, true, true], [300.0, 0.0, 0.0]),
        (
            TrackSize::Fr(1.0),
            [true, false, false],
            [0.0, 145.0, 145.0],
        ),
        (
            TrackSize::Length(40.0),
            [true, false, false],
            [0.0, 250.0, 40.0],
        ),
    ] {
        let tracks = resolve_tracks(&TrackInput {
            definitions: &[repeated.clone(), repeated.clone(), implicit],
            contributions: &[],
            collapsed: &collapsed,
            available: Some(300.0),
            gap: 10.0,
            stretch: false,
        });
        let sizes: Vec<_> = tracks.iter().map(|track| track.size).collect();
        assert_eq!(sizes, want);
        assert_eq!(total_track_size(&tracks, 10.0), 300.0);
    }
}
