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
                minimum: None,
            })
        })
        .collect();
    resolve_tracks(&TrackInput {
        definitions,
        contributions: &contributions,
        collapsed,
        available: Some(available),
        gap: 0.0,
        constraint: crate::track::Constraint::Columns,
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
            constraint: crate::track::Constraint::Columns,
            stretch: false,
        });
        let sizes: Vec<_> = tracks.iter().map(|track| track.size).collect();
        assert_eq!(sizes, want);
        assert_eq!(total_track_size(&tracks, 10.0), 300.0);
    }
}

/// The row sizes in `available`, with items of (start, span, content, minimum contribution).
fn rows(
    definitions: &[TrackSize],
    items: &[(usize, usize, f32, Option<f32>)],
    available: Option<f32>,
) -> Vec<f32> {
    rows_with_gap(definitions, items, available, 0.0)
}

fn rows_with_gap(
    definitions: &[TrackSize],
    items: &[(usize, usize, f32, Option<f32>)],
    available: Option<f32>,
    gap: f32,
) -> Vec<f32> {
    let contributions: Vec<_> = items
        .iter()
        .map(|&(start, span, content, minimum)| TrackContribution {
            start,
            span,
            min_content: content,
            max_content: content,
            minimum,
        })
        .collect();
    resolve_tracks(&TrackInput {
        definitions,
        contributions: &contributions,
        collapsed: &vec![false; definitions.len()],
        available,
        gap,
        constraint: crate::track::Constraint::Rows,
        stretch: true,
    })
    .iter()
    .map(|track| track.size)
    .collect()
}

/// CSS Grid 2 §12.6: equal shares, frozen at the growth limits.
#[test]
fn rows_share_the_free_space_up_to_their_growth_limits() {
    let up_to = |limit| minmax(TrackBreadth::Length(10.0), TrackBreadth::Length(limit));
    let definitions = [up_to(30.0), up_to(100.0), up_to(100.0)];
    for (available, want) in [
        (Some(20.0), [10.0, 10.0, 10.0]),
        (Some(60.0), [20.0, 20.0, 20.0]),
        (Some(130.0), [30.0, 50.0, 50.0]),
        (Some(300.0), [30.0, 100.0, 100.0]),
        (None, [30.0, 100.0, 100.0]),
    ] {
        assert_eq!(rows(&definitions, &[], available), want, "{available:?}");
    }
    // Columns also get 10 + (60 - 3 × 10) / 3 each under §12.6.
    assert_eq!(
        sizes(&definitions, None, &[false; 3], 60.0, true),
        [20.0, 20.0, 20.0]
    );
}

/// CSS Grid 2 §12.5 step 2: the base size of a track with an `auto` minimum is the minimum
/// contribution in a definite space, and the min-content contribution under a constraint.
#[test]
fn a_known_minimum_contribution_is_the_base_size_in_a_definite_space() {
    let min_content = minmax(TrackBreadth::MinContent, TrackBreadth::Auto);
    for (first, minimum, available, want) in [
        (&TrackSize::Auto, Some(0.0), Some(60.0), 40.0),
        (&TrackSize::Auto, Some(0.0), Some(300.0), 190.0),
        (&TrackSize::Auto, Some(0.0), None, 100.0),
        (&TrackSize::Auto, Some(100.0), Some(60.0), 100.0),
        (&TrackSize::Auto, None, Some(60.0), 100.0),
        (&min_content, Some(0.0), Some(60.0), 100.0),
    ] {
        let definitions = [first.clone(), TrackSize::Auto];
        let items = [(0, 1, 100.0, minimum), (1, 1, 20.0, None)];
        let sizes = rows(&definitions, &items, available);
        assert_eq!(sizes[0], want, "{first:?} {minimum:?} {available:?}");
    }
}

/// CSS Grid 2 §12.5 step 2: with a known minimum contribution the base size in an indefinite
/// space is max(minimum, min(content, cap)), and the growth limit is at least the base size. So a
/// track has the same size in both spaces: max(minimum, min(cap, content)).
#[test]
fn a_cap_limits_the_contribution_of_an_item_with_a_known_minimum() {
    let fit = TrackSize::FitContent(Dimension::Length(20.0));
    let up_to = |max| minmax(TrackBreadth::Auto, max);
    let fixed = up_to(TrackBreadth::Length(50.0));
    let percentage = percentage_tracks_to_auto(vec![up_to(TrackBreadth::Percentage(50.0))]);
    for (definition, content, minimum, want) in [
        (&fit, 40.0, Some(0.0), 20.0),
        (&fit, 40.0, Some(30.0), 30.0),
        (&fit, 10.0, Some(0.0), 10.0),
        (&fixed, 80.0, Some(0.0), 50.0),
        (&fixed, 80.0, Some(60.0), 60.0),
        // A percentage of an indefinite space is no cap.
        (&percentage[0], 80.0, Some(0.0), 80.0),
        // #11-grid-track-ignores-minimum-contribution.
        (&fit, 40.0, None, 40.0),
        (&fixed, 80.0, None, 80.0),
    ] {
        for available in [None, Some(300.0)] {
            assert_eq!(
                rows(
                    std::slice::from_ref(definition),
                    &[(0, 1, content, minimum)],
                    available
                ),
                [want],
                "{definition:?} {content} {minimum:?} {available:?}"
            );
        }
    }
}

/// In the size that they give the grid, rows keep their sizes, and in a smaller one they still
/// hold an item that crosses them.
#[test]
fn rows_in_the_size_of_their_sum() {
    let up_to = |min, max| minmax(min, TrackBreadth::Length(max));
    let fixed = TrackBreadth::Length(10.0);
    let percentage = percentage_tracks_to_auto(vec![up_to(TrackBreadth::Percentage(80.0), 100.0)]);
    for definitions in [
        [TrackSize::Auto, TrackSize::Auto],
        [up_to(fixed.clone(), 100.0), TrackSize::Auto],
        [TrackSize::Auto, TrackSize::Fr(1.0)],
        [
            TrackSize::FitContent(Dimension::Length(20.0)),
            minmax(fixed, TrackBreadth::Fr(3.0)),
        ],
        [percentage[0].clone(), TrackSize::Length(20.0)],
    ] {
        let across = [(0, 2, 150.0, Some(150.0))];
        let natural = rows(&definitions, &across, None);
        let sum = natural.iter().sum();
        assert_eq!(rows(&definitions, &across, Some(sum)), natural);
        if definitions[0] == TrackSize::Auto || definitions[1] == TrackSize::Auto {
            let small: f32 = rows(&definitions, &across, Some(40.0)).iter().sum();
            assert_eq!(small, 150.0, "{definitions:?}");
        }
    }
}

/// CSS Grid 2 §12.5 step 4 and §12.7 in an indefinite space: the items size the flexible rows.
#[test]
fn flexible_rows_in_an_indefinite_space() {
    let fr = TrackSize::Fr;
    let at_least = |base, factor| minmax(TrackBreadth::Length(base), TrackBreadth::Fr(factor));
    let min_content = |factor| minmax(TrackBreadth::MinContent, TrackBreadth::Fr(factor));
    let cases: Vec<(Vec<TrackSize>, Vec<_>, f32, Vec<f32>)> = vec![
        (vec![fr(1.0)], vec![], 0.0, vec![0.0]),
        (
            vec![TrackSize::Auto, fr(1.0), TrackSize::Auto],
            vec![(0, 1, 20.0), (1, 1, 100.0), (2, 1, 30.0)],
            0.0,
            vec![20.0, 100.0, 30.0],
        ),
        (
            vec![fr(1.0), fr(2.0)],
            vec![(0, 1, 20.0), (1, 1, 100.0)],
            0.0,
            vec![50.0, 100.0],
        ),
        (
            vec![at_least(30.0, 1.0)],
            vec![(0, 1, 10.0)],
            0.0,
            vec![30.0],
        ),
        // Factors that sum to 0.5: half of the space by factor, half in equal parts.
        (
            vec![fr(0.125), fr(0.375)],
            vec![(0, 2, 80.0)],
            0.0,
            vec![30.0, 50.0],
        ),
        (
            vec![fr(0.0), fr(0.0)],
            vec![(0, 2, 80.0)],
            0.0,
            vec![40.0, 40.0],
        ),
        // The one track that grows has the factor 0 beside a sum of 1. Its base is the fraction.
        (
            vec![
                minmax(TrackBreadth::Auto, TrackBreadth::Fr(0.0)),
                at_least(0.0, 1.0),
            ],
            vec![(0, 2, 80.0)],
            0.0,
            vec![80.0, 80.0],
        ),
        // The crossed gutters, in step 4 and in the size of an fr.
        (
            vec![fr(1.0), fr(1.0), fr(1.0)],
            vec![(0, 2, 90.0)],
            10.0,
            vec![40.0, 40.0, 40.0],
        ),
        (
            vec![at_least(0.0, 1.0), at_least(0.0, 1.0)],
            vec![(0, 2, 90.0)],
            10.0,
            vec![40.0, 40.0],
        ),
        // The items are taken together: the second adds nothing to the second row.
        (
            vec![fr(1.0), fr(1.0), fr(1.0)],
            vec![(0, 2, 100.0), (1, 2, 60.0)],
            0.0,
            vec![50.0, 50.0, 50.0],
        ),
        // The bases of the `auto` rows are complete before the second item is counted.
        (
            vec![TrackSize::Auto, TrackSize::Auto, fr(1.0)],
            vec![(0, 2, 200.0), (1, 2, 100.0)],
            0.0,
            vec![100.0, 100.0, 0.0],
        ),
        (
            vec![min_content(1.0), fr(1.0)],
            vec![(0, 2, 100.0)],
            0.0,
            vec![50.0, 50.0],
        ),
    ];
    for (definitions, items, gap, want) in cases {
        let items: Vec<_> = items
            .iter()
            .map(|&(start, span, content)| (start, span, content, None))
            .collect();
        let sizes = rows_with_gap(&definitions, &items, None, gap);
        assert_eq!(sizes, want, "{definitions:?} {items:?}");
    }
}

/// CSS Grid 2 §12.5 step 4 in a definite space: only a known minimum contribution, and the
/// min-content contribution for a content-based minimum, give a flexible row its base size.
#[test]
fn flexible_rows_in_a_definite_space() {
    let fr = TrackSize::Fr(1.0);
    let min_content = minmax(TrackBreadth::MinContent, TrackBreadth::Fr(1.0));
    let written = minmax(TrackBreadth::Auto, TrackBreadth::Fr(1.0));
    for (first, span, minimum, want) in [
        (&fr, 1, Some(80.0), [80.0, 20.0]),
        (&fr, 1, Some(0.0), [50.0, 50.0]),
        // #11-grid-track-ignores-minimum-contribution.
        (&fr, 1, None, [50.0, 50.0]),
        (&written, 1, None, [80.0, 20.0]),
        (&TrackSize::Auto, 2, None, [80.0, 20.0]),
        (&written, 1, Some(0.0), [50.0, 50.0]),
        (&min_content, 1, Some(0.0), [80.0, 20.0]),
        (&min_content, 2, Some(0.0), [80.0, 20.0]),
        (&TrackSize::Auto, 2, Some(0.0), [0.0, 100.0]),
    ] {
        let definitions = [first.clone(), fr.clone()];
        let sizes = rows(&definitions, &[(0, span, 80.0, minimum)], Some(100.0));
        assert_eq!(sizes, want, "{first:?} {span} {minimum:?}");
    }
}

/// CSS Grid 2 §12.7.1 step 2: the sum of the factors is at least 1, in every restart for an item
/// in an indefinite space, and once in a definite space
/// (#11-grid-track-ignores-minimum-contribution).
#[test]
fn factors_below_one_beside_a_track_at_its_base() {
    let half = |base| minmax(TrackBreadth::Length(base), TrackBreadth::Fr(0.5));
    let definitions = [half(80.0), half(0.0)];
    let across = [(0, 2, 150.0, None)];
    assert_eq!(rows(&definitions, &across, None), [80.0, 40.0]);
    assert_eq!(rows(&definitions, &[], Some(100.0)), [80.0, 20.0]);
}

/// CSS Values 4 §5.1: a flex factor has no upper limit, and the rows stay finite.
#[test]
fn huge_flex_factors_give_finite_rows() {
    for factor in [1e38, f32::MAX, f32::INFINITY] {
        let definitions = [
            TrackSize::Auto,
            TrackSize::Fr(1.0),
            TrackSize::Fr(factor),
            TrackSize::Fr(factor),
        ];
        let items = [
            (0, 1, 20.0, Some(20.0)),
            (1, 1, 100.0, Some(100.0)),
            (2, 2, 50.0, Some(50.0)),
        ];
        let natural = rows(&definitions, &items, None);
        let sum: f32 = natural.iter().sum();
        assert!(sum.is_finite(), "{factor}: {natural:?}");
        assert_eq!(natural[..2], [20.0, 100.0], "{factor}");
        let sized = rows(&definitions, &items, Some(sum));
        assert!(sized.iter().sum::<f32>().is_finite(), "{factor}: {sized:?}");
    }
}

/// CSS Grid 2 §7.2.1 and §12.5. A definite zero resolves percentages.
#[test]
fn intrinsic_columns_keep_the_definite_side_of_minmax() {
    use crate::helpers::intrinsic_columns;
    use crate::track::Constraint;
    use TrackBreadth::{Auto, Length, MaxContent, Percentage};
    let defs = vec![
        minmax(Percentage(50.), Length(100.)),
        minmax(Length(20.), Percentage(50.)),
        minmax(Percentage(20.), Percentage(50.)),
    ];
    let normalized = intrinsic_columns(defs.clone());
    assert_eq!(
        normalized,
        [
            minmax(Auto, Length(100.)),
            minmax(Length(20.), MaxContent),
            minmax(Auto, MaxContent),
        ]
    );
    let base = |definitions: &[TrackSize], constraint, available| {
        resolve_tracks(&TrackInput {
            definitions,
            contributions: &[TrackContribution {
                start: 0,
                span: 1,
                min_content: 80.,
                max_content: 90.,
                minimum: Some(0.),
            }],
            collapsed: &[false; 3],
            available,
            gap: 0.,
            constraint,
            stretch: false,
        })[0]
            .base
    };
    assert_eq!(base(&normalized, Constraint::MinContent, None), 80.);
    assert_eq!(base(&defs, Constraint::Columns, Some(0.)), 0.);
}

/// CSS Grid 2 §12.5 step 4, before flexible expansion (§12.7).
#[test]
fn flexible_auto_minimum_distinguishes_both_intrinsic_constraints() {
    use crate::track::Constraint;
    for (constraint, available, expected) in [
        (Constraint::Columns, Some(0.), 0.),
        (Constraint::Columns, None, 0.),
        (Constraint::MinContent, None, 40.),
        (Constraint::MaxContent, None, 100.),
    ] {
        let tracks = resolve_tracks(&TrackInput {
            definitions: &[TrackSize::Fr(1.)],
            contributions: &[TrackContribution {
                start: 0,
                span: 1,
                min_content: 40.,
                max_content: 100.,
                minimum: Some(0.),
            }],
            collapsed: &[false],
            available,
            gap: 0.,
            constraint,
            stretch: false,
        });
        assert_eq!(tracks[0].base, expected);
    }
}

fn column_item(
    start: usize,
    span: usize,
    minimum: f32,
    min_content: f32,
    max_content: f32,
) -> TrackContribution {
    TrackContribution {
        start,
        span,
        minimum: Some(minimum),
        min_content,
        max_content,
    }
}

fn columns(
    definitions: &[TrackSize],
    contributions: &[TrackContribution],
    width: Option<f32>,
    gap: f32,
) -> Vec<(f32, f32, f32)> {
    use crate::track::Constraint;
    resolve_tracks(&TrackInput {
        definitions,
        contributions,
        collapsed: &vec![false; definitions.len()],
        available: width,
        gap,
        constraint: if width.is_some() {
            Constraint::Columns
        } else {
            Constraint::MinContent
        },
        stretch: false,
    })
    .iter()
    .map(|t| (t.base, t.limit, t.size))
    .collect()
}

#[test]
fn a_column_uses_the_minimum_only_in_normal_layout() {
    for minimum in [0., 100.] {
        let items = [column_item(0, 1, minimum, 100., 100.)];
        let sizes = |def, width| columns(&[def], &items, width, 0.)[0].2;
        assert_eq!(sizes(TrackSize::Auto, Some(50.)), minimum.max(50.));
        assert_eq!(sizes(TrackSize::Auto, None), 100.);
        assert_eq!(
            sizes(TrackSize::FitContent(Dimension::Length(60.)), None),
            minimum.max(60.)
        );
    }
}

#[test]
fn columns_share_space_until_a_growth_limit_freezes() {
    use TrackBreadth::{Length, MaxContent, MinContent};
    let items = [column_item(0, 1, 0., 40., 100.)];
    assert_eq!(
        columns(&[minmax(MinContent, MinContent)], &items, Some(150.), 0.)[0].2,
        40.
    );
    assert_eq!(
        columns(&[minmax(Length(0.), MaxContent)], &items, Some(20.), 0.)[0].2,
        20.
    );
    let pair = [TrackSize::Auto, TrackSize::Auto];
    let unequal = [
        column_item(0, 1, 0., 20., 20.),
        column_item(1, 1, 0., 100., 100.),
    ];
    assert_eq!(
        columns(&pair, &unequal, Some(80.), 0.),
        [(20., 20., 20.), (60., 100., 60.)]
    );
    let large = [
        column_item(0, 1, 300., 300., 300.),
        column_item(1, 1, 300., 300., 300.),
    ];
    assert_eq!(
        columns(&pair, &large, Some(300.), 0.),
        [(300., 300., 300.); 2]
    );
}

#[test]
fn equal_spans_plan_increases_together_and_count_each_gutter_once() {
    let defs = vec![TrackSize::Auto; 3];
    let mut items = [
        column_item(0, 2, 50., 50., 110.),
        column_item(1, 2, 50., 50., 110.),
    ];
    for _ in 0..2 {
        assert_eq!(columns(&defs, &items, Some(80.), 10.), [(20., 50., 20.); 3]);
        items.reverse();
    }
}

#[test]
fn an_unbounded_column_takes_the_remainder_of_a_span() {
    let defs = [TrackSize::Auto, TrackSize::Auto];
    let mut items = [
        column_item(0, 1, 10., 10., 10.),
        column_item(0, 2, 30., 30., 100.),
    ];
    for _ in 0..2 {
        assert_eq!(
            columns(&defs, &items, Some(30.), 0.),
            [(10., 10., 10.), (20., 90., 20.)]
        );
        items.reverse();
    }
}

#[test]
fn a_fractional_column_restarts_after_freezing_its_neighbor() {
    let defs = [
        minmax(TrackBreadth::Length(80.), TrackBreadth::Fr(0.5)),
        TrackSize::Fr(0.5),
    ];
    for (minimum, want) in [(0., 10.), (20., 20.)] {
        let tracks = columns(
            &defs,
            &[column_item(1, 1, minimum, minimum, minimum)],
            Some(100.),
            0.,
        );
        assert_eq!((tracks[0].2, tracks[1].2), (80., want));
    }
}

#[test]
fn a_previous_items_intrinsic_limit_is_not_a_fixed_cap() {
    let mut items = [
        column_item(0, 1, 0., 10., 10.),
        column_item(0, 1, 0., 40., 100.),
    ];
    for _ in 0..2 {
        let tracks = resolve_tracks(&TrackInput {
            definitions: &[TrackSize::Auto],
            contributions: &items,
            collapsed: &[false],
            available: None,
            gap: 0.,
            constraint: crate::track::Constraint::MinContent,
            stretch: false,
        });
        assert_eq!((tracks[0].base, tracks[0].limit), (40., 100.));
        items.reverse();
    }
}

#[test]
fn a_fixed_maximum_cannot_reduce_a_fixed_minimum() {
    let def = minmax(TrackBreadth::Length(60.), TrackBreadth::Length(20.));
    assert_eq!(columns(&[def], &[], Some(100.), 0.), [(60., 60., 60.)]);
}
