//! The steps of track sizing that hand out free space, on tracks without a layout.

use crate::helpers::percentage_tracks_to_auto;
use crate::track::{resolve_tracks, total_track_size, TrackContribution, TrackInput};
use elidex_plugin::{Dimension, TrackBreadth, TrackSize};

fn minmax(min: TrackBreadth, max: TrackBreadth) -> TrackSize {
    TrackSize::MinMax(Box::new(min), Box::new(max))
}

/// The sizes in a definite space; `content` is the size of an item in each track.
fn sizes(
    definitions: &[TrackSize],
    content: Option<f32>,
    collapsed: &[bool],
    available: f32,
    stretch: bool,
) -> Vec<f32> {
    let contributions: Vec<_> = content
        .iter()
        .flat_map(|&size| {
            (0..definitions.len()).map(move |start| TrackContribution {
                start,
                span: 1,
                min_content: size,
                max_content: size,
            })
        })
        .collect();
    resolve_tracks(&TrackInput {
        definitions,
        contributions: &contributions,
        collapsed,
        available: Some(available),
        gap: 0.0,
        stretch,
    })
    .iter()
    .map(|track| track.size)
    .collect()
}

/// CSS Grid 2 §12.8: only an `auto` max track sizing function takes the free space. A row whose
/// percentage behaves as `auto` has none.
#[test]
fn only_auto_maxima_are_stretched() {
    let mut definitions = vec![
        TrackSize::Auto,
        minmax(TrackBreadth::Length(10.0), TrackBreadth::Auto),
        minmax(TrackBreadth::Auto, TrackBreadth::MinContent),
        minmax(TrackBreadth::Auto, TrackBreadth::MaxContent),
        TrackSize::FitContent(Dimension::Length(50.0)),
        TrackSize::Length(20.0),
        TrackSize::Auto,
    ];
    definitions.extend(percentage_tracks_to_auto(vec![TrackSize::Percentage(50.0)]));
    let mut collapsed = [false; 8];
    collapsed[6] = true;
    assert_eq!(
        sizes(&definitions, Some(10.0), &collapsed, 300.0, true),
        [120.0, 120.0, 10.0, 10.0, 10.0, 20.0, 0.0, 10.0]
    );
}

/// CSS Grid 2 §12.5 step 5: without an item the growth limit is the base size, below the
/// argument of `fit-content()`.
#[test]
fn an_empty_fit_content_track_has_no_size() {
    assert_eq!(
        sizes(
            &[TrackSize::FitContent(Dimension::Length(50.0))],
            None,
            &[false],
            300.0,
            true
        ),
        [0.0]
    );
}

/// CSS Grid 2 §12.7.1 step 4: a flexible track that keeps its base size counts as inflexible,
/// and the factors that are left can sum to 0.
#[test]
fn zero_factors_beside_a_base_size() {
    let zero = TrackSize::Fr(0.0);
    let at_least = |base, factor| minmax(TrackBreadth::Length(base), TrackBreadth::Fr(factor));
    for (definitions, available, want) in [
        ([zero.clone(), at_least(200.0, 1.0)], 100.0, [0.0, 200.0]),
        (
            [at_least(40.0, 0.0), TrackSize::Fr(1.0)],
            300.0,
            [40.0, 260.0],
        ),
        ([at_least(40.0, 0.0), zero], 300.0, [40.0, 0.0]),
    ] {
        assert_eq!(
            sizes(&definitions, None, &[false; 2], available, true),
            want
        );
    }
}

/// CSS Grid 2 §7.2.3.2: the flexible tracks beside a collapsed track share its size and its
/// gutter, and the grid stays full.
#[test]
fn flexible_tracks_take_the_space_of_collapsed_tracks() {
    let repeated = minmax(TrackBreadth::Length(80.0), TrackBreadth::Fr(1.0));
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
