//! Which tracks take the free space of a definite size (CSS Grid 2 §12.7 and §12.8).

use super::check;

#[test]
fn auto_rows() {
    check(
        "
        = centred in the viewport
        display:grid;align-items:center;justify-items:center;min-height:100vh{width:100px;height:20px}
        0 0 1200 768 | 550 374 100 20
        = one row
        G;height:300px{20}
        0 0 300 300 | 0 0 300 300
        = two rows
        G;height:300px{20}{50}
        0 0 300 300 | 0 0 300 135 | 0 135 300 165
        = align-content center
        G;height:300px;align-content:center{20}{50}
        0 0 300 300 | 0 115 300 20 | 0 135 300 50
        = align-content start
        G;height:300px;align-content:start{20}{50}
        0 0 300 300 | 0 0 300 20 | 0 20 300 50
        = height above max-height
        G;height:300px;max-height:100px{20}
        0 0 300 100 | 0 0 300 100
        ",
    );
}

/// CSS Grid 2 §§9, 12.8: ignore the inherited axis width, then share (300 - 50) / 2.
#[test]
fn auto_columns() {
    check(
        "
        = justify-content normal
        G;grid-template-columns:auto auto{width:20px;height:10px}{width:50px;height:10px}
        0 0 300 10 | 0 0 20 10 | 135 0 50 10
        = justify-content stretch
        G;grid-template-columns:auto auto;justify-content:stretch{width:20px;height:10px}{width:50px;height:10px}
        0 0 300 10 | 0 0 20 10 | 135 0 50 10
        = justify-content start
        G;grid-template-columns:auto auto;justify-content:start{width:20px;height:10px}{width:50px;height:10px}
        0 0 300 10 | 0 0 20 10 | 20 0 50 10
        = no item
        G;position:relative;grid-template-columns:auto auto{ABS;grid-column:1 / 2}{ABS;grid-column:2 / 3}
        0 0 300 0 | 0 0 150 0 | 150 0 150 0
        = no item, justify-content start
        G;position:relative;grid-template-columns:auto auto;justify-content:start{ABS;grid-column:1 / 2}{ABS;grid-column:2 / 3}
        0 0 300 0 | 0 0 0 0 | 0 0 0 0
        = a subgrid with a width
        G;grid-template-columns:auto auto{display:grid;grid-template-columns:subgrid;width:80px{~height:10px}}{width:50px;height:10px}
        0 0 300 10 | 0 0 125 10 | 125 0 50 10
        ",
    );
}

/// CSS Grid 2 §12.7.1 step 2: beside a track that keeps its base size, a `0.5fr` track without
/// content takes (100 - 80) × 0.5 = 10. With content that fills this space, it takes all.
#[test]
fn flex_factors_beside_a_track_at_its_base() {
    check(
        "
        = columns, 20px of content
        display:grid;width:100px;grid-template-columns:minmax(80px,0.5fr) 0.5fr{10}{{width:20px;height:10px}}
        0 0 100 10 | 0 0 80 10 | 80 0 20 10 | 80 0 20 10
        = columns, an empty track
        display:grid;position:relative;width:100px;grid-template-columns:minmax(80px,0.5fr) 0.5fr{10}{ABS;grid-column:2 / 3}
        0 0 100 10 | 0 0 80 10 | 80 0 10 10
        = rows, 20px of content
        G;height:100px;grid-template-rows:minmax(80px,0.5fr) 0.5fr{10}{{height:20px}}
        0 0 300 100 | 0 0 300 80 | 0 80 300 20 | 0 80 300 20
        = rows, an empty track: G4
        G;position:relative;height:100px;grid-template-rows:minmax(80px,0.5fr) 0.5fr{10}{ABS;grid-row:2 / 3}
        0 0 300 100 | 0 0 300 80 | 0 80 300 20
        ",
    );
}

/// CSS Grid 2 §§6.6, 12.5 step 4: 0fr adds nothing to the automatic base of 80 or 10.
#[test]
fn flex_factors_below_one() {
    check(
        "
        = 0fr 100px, a word
        G;grid-template-columns:0fr 100px{{~text:AAAAAAAA}}{10}
        0 0 300 20 | 0 0 80 20 | 80 0 100 20
        = 0fr 100px, the first column empty
        G;grid-template-columns:0fr 100px{grid-column:2{~height:10px}}
        0 0 300 10 | 0 0 100 10
        = 0fr 100px, a stated width
        G;grid-template-columns:0fr 100px{width:10px;height:10px}{10}
        0 0 300 10 | 0 0 10 10 | 10 0 100 10
        = 0fr 1fr
        G;grid-template-columns:0fr 1fr{width:10px;height:10px}{width:10px;height:10px}
        0 0 300 10 | 0 0 10 10 | 10 0 10 10
        = rows 0fr 100px: G4
        G;height:300px;grid-template-rows:0fr 100px{40}{10}
        0 0 300 300 | 0 0 300 0 | 0 0 300 100
        = rows minmax(auto, 0fr) 100px
        G;height:300px;grid-template-rows:minmax(auto,0fr) 100px{40}{10}
        0 0 300 300 | 0 0 300 40 | 0 40 300 100
        = rows auto 0fr, an item across both
        G;position:relative;height:300px;grid-template-rows:auto 0fr{grid-row:1 / 3{~height:40px}}{ABS;grid-row:1 / 2}{ABS;grid-row:2 / 3}
        0 0 300 300 | 0 0 300 300 | 0 0 300 300 | 0 300 300 0
        = rows auto 0.5fr, an item across both
        G;height:300px;grid-template-rows:auto 0.5fr;grid-template-columns:100px 100px{grid-row:1 / 3{~height:100px}}{grid-row:2{~height:10px}}
        0 0 300 300 | 0 0 100 300 | 100 150 100 150
        = a shrink-to-fit grid of minmax(0, 0fr)
        ~width:300px{display:inline-grid;grid-template-columns:minmax(0,0fr){width:80px;height:10px}}
        0 0 0 10 | 0 0 80 10
        ",
    );
}

#[test]
fn place_shorthands_position_tracks_and_items() {
    check("
        = center the track and the item
        G;height:300px;grid-template-columns:200px;grid-template-rows:100px;place-content:center;place-items:center{width:100px;height:20px}
        0 0 300 300 | 100 140 100 20
        = override item alignment on both axes
        G;height:300px;grid-template-columns:200px;grid-template-rows:100px;place-content:end start;place-items:center{width:100px;height:20px;place-self:start end}
        0 0 300 300 | 100 200 100 20
    ");
}
