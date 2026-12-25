//! The arithmetic of CSS Tables 3 §3.10.5 on its own.

use crate::row_heights::{final_heights, share_spans, RowSize, Span};

fn row(base: f32, reference: f32, stated: bool) -> RowSize {
    RowSize {
        base,
        reference,
        stated,
        collapsed: false,
    }
}

#[test]
fn without_a_height_the_rows_have_their_base_sizes() {
    let rows = [row(20., 150., true), row(0., 0., false)];
    assert_eq!(final_heights(&rows, None), [20., 0.]);
}

#[test]
fn base_sizes_that_reach_the_height_stay() {
    let rows = [row(20., 225., true), row(30.1, 75., true)];
    for available in [-10., 0., 50., 20. + 30.1] {
        assert_eq!(final_heights(&rows, Some(available)), [20., 30.1]);
    }
}

#[test]
fn weighted_mean_of_base_and_reference() {
    // The third row has no part in it: its sizes are the same.
    let rows = [
        row(20., 220., true),
        row(20., 120., true),
        row(10., 10., false),
    ];
    assert_eq!(final_heights(&rows, Some(200.)), [120., 70., 10.]);
    // Both ends are exact.
    assert_eq!(final_heights(&rows, Some(50.)), [20., 20., 10.]);
    assert_eq!(final_heights(&rows, Some(350.)), [220., 120., 10.]);
}

#[test]
fn rest_goes_to_the_auto_rows_or_to_all() {
    let auto = [
        row(100., 100., true),
        row(0., 0., false),
        row(40., 40., false),
    ];
    assert_eq!(final_heights(&auto, Some(300.)), [100., 80., 120.]);
    let stated = [row(50., 50., true), row(20., 100., true)];
    assert_eq!(final_heights(&stated, Some(300.)), [125., 175.]);
}

#[test]
fn rows_without_a_size_share_the_height() {
    let rows = [RowSize::default(); 2];
    assert_eq!(final_heights(&rows, Some(0.)), [0., 0.]);
    assert_eq!(final_heights(&rows, Some(100.)), [50., 50.]);
}

#[test]
fn spans_raise_both_sizes_by_equal_parts() {
    let mut rows = [
        row(20., 0., false),
        row(40., 90., true),
        row(10., 0., false),
    ];
    let spans = [
        Span {
            rows: 0..2,
            base: 100.,
            reference: 0.,
        },
        Span {
            rows: 1..3,
            base: 0.,
            reference: 150.,
        },
    ];
    // The first span lacks 30 of 100 beside the spacing, and nothing with the reference sizes.
    // The second lacks nothing, and 40 of 150.
    share_spans(&mut rows, &spans, 10.);
    assert_eq!(
        rows,
        [
            row(35., 35., false),
            row(55., 110., true),
            row(10., 30., false)
        ]
    );
}

#[test]
fn collapsed_rows_keep_their_base_sizes() {
    let collapsed = RowSize {
        collapsed: true,
        ..row(20., 150., false)
    };
    let rows = [collapsed, row(20., 220., true)];
    assert_eq!(final_heights(&rows, Some(140.)), [20., 120.]);
    assert_eq!(final_heights(&rows, Some(300.)), [20., 280.]);
    assert_eq!(final_heights(&[collapsed; 2], Some(300.)), [20., 20.]);
}

#[test]
fn sizes_beyond_f32_share_the_height() {
    for huge in [3e38, f32::MAX, f32::INFINITY] {
        let mut rows = [row(0., huge, true), row(0., huge, true)];
        assert_eq!(final_heights(&rows, Some(300.)), [150., 150.]);
        let span = Span {
            rows: 0..2,
            base: 0.,
            reference: huge,
        };
        share_spans(&mut rows, &[span], 0.);
        assert_eq!(final_heights(&rows, Some(300.)), [150., 150.]);
    }
    let mut rows = [row(20., f32::NAN, true), row(20., 20., false)];
    share_spans(&mut rows, &[], 0.);
    assert_eq!(final_heights(&rows, Some(300.)), [20., 280.]);
}
