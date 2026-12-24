//! Grids with a minimum or maximum block size, in both writing modes.

use super::check;

#[test]
fn one_row() {
    check(
        "
        = B1-min: G2
        G;min-height:300px{20}
        0 0 300 20 | 0 0 300 20
        = B1-max: G2
        G;max-height:10px{20}
        0 0 300 20 | 0 0 300 20
        = B1-border-box: G2
        G;min-height:300px;box-sizing:border-box;padding:10px{20}
        0 0 300 40 | 10 10 280 20
        = B1-vh: G2
        G;min-height:100vh{20}
        0 0 300 20 | 0 0 300 20
        = B1-percent: G2
        ~height:400px{G;min-height:50%{20}}
        0 0 300 20 | 0 0 300 20
        = B1-percent-auto
        ~{G;min-height:50%{20}}
        0 0 300 20 | 0 0 300 20
        = B2-inline-grid: G2
        G;min-height:300px;display:inline-grid{20}
        0 0 300 20 | 0 0 300 20
        = B2-float: G2
        G;min-height:300px;float:left{20}
        0 0 300 20 | 0 0 300 20
        = B2-abspos: G2
        ~position:relative;width:300px{G;min-height:300px;position:absolute{20}}
        0 0 300 300 | 0 0 300 20
        = B2-flex-item: G1
        ~display:flex;flex-direction:column;width:300px{G;min-height:300px{20}}
        0 0 300 300 | 0 0 300 20
        = B2-grid-item: G1
        ~G;{G;min-height:300px{20}}
        0 0 300 300 | 0 0 300 20
        = an item of a row that is not stretched: G2
        ~display:flex;align-items:flex-start;width:300px{G;min-height:300px{20}}
        0 0 300 20 | 0 0 300 20
        = a growing item of a column
        display:flex;flex-direction:column;width:300px{G;flex-grow:1;min-height:300px{40}}{flex-grow:1{~height:20px}}
        0 0 300 580 | 0 0 300 300 | 0 0 300 40 | 0 300 300 280
        = max-height, a scroll container: G2
        ~{G;max-height:100px{overflow:auto{~height:200px}}}{height:10px}
        0 0 300 200 | 0 0 300 200 | 0 200 1200 10
        = max-height, no scroll container: G2
        ~{G;max-height:100px{200}}{height:10px}
        0 0 300 200 | 0 0 300 200 | 0 200 1200 10
        = height, a row above it: G2
        G;height:50px;grid-template-rows:minmax(10px,100px){10}
        0 0 300 50 | 0 0 300 100
        ",
    );
}

#[test]
fn several_rows() {
    check(
        "
        = B3-20-1fr-20: G2
        G;min-height:300px;grid-template-rows:20px 1fr 20px{10}{10}{10}
        0 0 300 40 | 0 0 300 20 | 0 20 300 0 | 0 20 300 20
        = B3-auto-1fr-auto: G2
        G;min-height:300px;grid-template-rows:auto 1fr auto{20}{100}{30}
        0 0 300 50 | 0 0 300 20 | 0 20 300 0 | 0 20 300 30
        = B3-two-auto: G2
        G;min-height:300px{20}{50}
        0 0 300 70 | 0 0 300 20 | 0 20 300 50
        = B3-center: G2
        G;min-height:300px;align-content:center;grid-template-rows:20px 20px{10}{10}
        0 0 300 40 | 0 0 300 20 | 0 20 300 20
        = B3-end: G2
        G;min-height:300px;align-content:end;grid-template-rows:20px 20px{10}{10}
        0 0 300 40 | 0 0 300 20 | 0 20 300 20
        = B3-space-between: G2
        G;min-height:300px;align-content:space-between;grid-template-rows:20px 20px{10}{10}
        0 0 300 40 | 0 0 300 20 | 0 20 300 20
        = B5: G2, G3
        G;min-height:100px;grid-template-rows:auto 1fr auto{20}{100}{30}
        0 0 300 50 | 0 0 300 20 | 0 20 300 0 | 0 20 300 30
        = B6-two-auto: G2
        G;min-height:300px;row-gap:10%{20}{50}
        0 0 300 70 | 0 0 300 20 | 0 27 300 50
        = B6-20-1fr: G2
        G;min-height:300px;row-gap:10%;grid-template-rows:20px 1fr{10}{10}
        0 0 300 20 | 0 0 300 20 | 0 22 300 0
        = B7: G2
        G;min-height:300px;grid-template-rows:20px 1fr 20px{10}{{height:100%}}{10}
        0 0 300 40 | 0 0 300 20 | 0 20 300 0 | 0 20 300 0 | 0 20 300 20
        = min-height, no item: G2
        G;position:relative;min-height:300px;grid-template-rows:minmax(10px,100px) 1fr{ABS;grid-row:1 / 2}{ABS;grid-row:2 / 3}
        0 0 300 100 | 0 0 300 100 | 0 100 300 0
        = min-height, a percentage row: G2, FB-2 of docs/plans/2026-12-flex-baselines.md
        G;min-height:300px;grid-template-rows:10% 20px{20}{20}
        0 0 300 40 | 0 0 300 20 | 0 20 300 20
        = min-height, a 0fr row: G2, G3
        G;min-height:300px;grid-template-rows:0fr 20px{40}{10}
        0 0 300 20 | 0 0 300 0 | 0 0 300 20
        = max-height, an item across a flexible row: G2
        G;max-height:60px;grid-template-rows:auto 1fr 20px{grid-row:1 / 3;height:100px}{10}
        0 0 300 120 | 0 0 300 100 | 0 100 300 20
        = max-height, a min-content minimum: G2
        G;max-height:20px;grid-template-rows:minmax(min-content,1fr){40}
        0 0 300 40 | 0 0 300 40
        ",
    );
}

#[test]
fn a_flexible_row_above_max_height() {
    check(
        "
        = B4-20-1fr-20: G3
        G;max-height:100px;grid-template-rows:20px 1fr 20px{10}{200}{10}
        0 0 300 40 | 0 0 300 20 | 0 20 300 0 | 0 20 300 20
        = B4-1fr: G3
        G;max-height:100px;grid-template-rows:1fr{200}
        0 0 300 0 | 0 0 300 0
        = a scroll container: G3
        G;max-height:100px;grid-template-rows:20px 1fr 20px{10}{overflow:auto{~height:200px}}{10}
        0 0 300 40 | 0 0 300 20 | 0 20 300 0 | 0 20 300 20
        = a scroll container with a height: G3
        G;max-height:100px;grid-template-rows:20px 1fr 20px{10}{overflow:auto;height:200px}{10}
        0 0 300 40 | 0 0 300 20 | 0 20 300 200 | 0 20 300 20
        = a scroll container with padding: G3
        G;max-height:100px;grid-template-rows:20px 1fr 20px{10}{overflow:auto;padding:40px{~height:200px}}{10}
        0 0 300 40 | 0 0 300 20 | 0 20 300 80 | 0 20 300 20
        = a scroll container with a percentage height: G3
        G;max-height:100px;grid-template-rows:20px 1fr 20px{10}{overflow:auto;height:100%{~height:200px}}{10}
        0 0 300 40 | 0 0 300 20 | 0 20 300 0 | 0 20 300 20
        = min-height 0: G3, G4
        G;max-height:100px;grid-template-rows:20px 1fr 20px{10}{min-height:0{~height:200px}}{10}
        0 0 300 40 | 0 0 300 20 | 0 20 300 0 | 0 20 300 20
        ",
    );
}

/// `vertical-rl`: rows run from right to left, and the width of the grid is its block size.
#[test]
fn vertical_grids() {
    check(
        "
        = D-auto: G3, #11-intrinsic-contribution-producer
        display:grid;writing-mode:vertical-rl;grid-template-rows:auto 1fr auto{{~width:20px;height:40px}}{{~width:100px;height:40px}}{{~width:30px;height:40px}}
        0 0 50 1200 | 30 0 20 1200 | 30 0 0 1200 | 0 0 30 1200
        = D-min-width: G2, #11-intrinsic-contribution-producer
        display:grid;writing-mode:vertical-rl;grid-template-rows:auto 1fr auto;min-width:300px{{~width:20px;height:40px}}{{~width:100px;height:40px}}{{~width:30px;height:40px}}
        0 0 50 1200 | 30 0 20 1200 | 30 0 0 1200 | 0 0 30 1200
        = D-auto-h100: G3
        display:grid;writing-mode:vertical-rl;grid-template-rows:auto 1fr auto;height:100px{{~width:20px;height:40px}}{{~width:100px;height:40px}}{{~width:30px;height:40px}}
        0 0 50 100 | 30 0 20 100 | 30 0 0 100 | 0 0 30 100
        = D-min-width-h100: G2
        display:grid;writing-mode:vertical-rl;grid-template-rows:auto 1fr auto;min-width:300px;height:100px{{~width:20px;height:40px}}{{~width:100px;height:40px}}{{~width:30px;height:40px}}
        0 0 50 100 | 30 0 20 100 | 30 0 0 100 | 0 0 30 100
        ",
    );
}
