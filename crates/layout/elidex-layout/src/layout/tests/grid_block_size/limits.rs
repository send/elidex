//! Grids with a minimum or maximum block size, in both writing modes.

use super::check;

#[test]
fn one_row() {
    check(
        "
        = B1-min
        G;min-height:300px{20}
        0 0 300 300 | 0 0 300 300
        = B1-max
        G;max-height:10px{20}
        0 0 300 10 | 0 0 300 20
        = B1-border-box
        G;min-height:300px;box-sizing:border-box;padding:10px{20}
        0 0 300 300 | 10 10 280 280
        = B1-vh
        G;min-height:100vh{20}
        0 0 300 768 | 0 0 300 768
        = B1-percent
        ~height:400px{G;min-height:50%{20}}
        0 0 300 200 | 0 0 300 200
        = B1-percent-auto
        ~{G;min-height:50%{20}}
        0 0 300 20 | 0 0 300 20
        = B2-inline-grid
        G;min-height:300px;display:inline-grid{20}
        0 0 300 300 | 0 0 300 300
        = B2-float
        G;min-height:300px;float:left{20}
        0 0 300 300 | 0 0 300 300
        = B2-abspos
        ~position:relative;width:300px{G;min-height:300px;position:absolute{20}}
        0 0 300 300 | 0 0 300 300
        = B2-flex-item
        ~display:flex;flex-direction:column;width:300px{G;min-height:300px{20}}
        0 0 300 300 | 0 0 300 300
        = B2-grid-item
        ~G;{G;min-height:300px{20}}
        0 0 300 300 | 0 0 300 300
        = an item of a row that is not stretched
        ~display:flex;align-items:flex-start;width:300px{G;min-height:300px{20}}
        0 0 300 300 | 0 0 300 300
        = a growing item of a column
        display:flex;flex-direction:column;width:300px{G;flex-grow:1;min-height:300px{40}}{flex-grow:1{~height:20px}}
        0 0 300 580 | 0 0 300 300 | 0 0 300 300 | 0 300 300 280
        = max-height, a scroll container
        ~{G;max-height:100px{overflow:auto{~height:200px}}}{height:10px}
        0 0 300 100 | 0 0 300 100 | 0 100 1200 10
        = max-height, no scroll container
        ~{G;max-height:100px{200}}{height:10px}
        0 0 300 100 | 0 0 300 200 | 0 100 1200 10
        = height, a row above it
        G;height:50px;grid-template-rows:minmax(10px,100px){10}
        0 0 300 50 | 0 0 300 50
        ",
    );
}

#[test]
fn several_rows() {
    check(
        "
        = B3-20-1fr-20
        G;min-height:300px;grid-template-rows:20px 1fr 20px{10}{10}{10}
        0 0 300 300 | 0 0 300 20 | 0 20 300 260 | 0 280 300 20
        = B3-auto-1fr-auto
        G;min-height:300px;grid-template-rows:auto 1fr auto{20}{100}{30}
        0 0 300 300 | 0 0 300 20 | 0 20 300 250 | 0 270 300 30
        = B3-two-auto
        G;min-height:300px{20}{50}
        0 0 300 300 | 0 0 300 135 | 0 135 300 165
        = two implicit rows minmax(auto, 1fr): each fr is 300 / 2, above both contents
        G;min-height:300px;grid-auto-rows:minmax(auto,1fr){20}{50}
        0 0 300 300 | 0 0 300 150 | 0 150 300 150
        = B3-center
        G;min-height:300px;align-content:center;grid-template-rows:20px 20px{10}{10}
        0 0 300 300 | 0 130 300 20 | 0 150 300 20
        = B3-end
        G;min-height:300px;align-content:end;grid-template-rows:20px 20px{10}{10}
        0 0 300 300 | 0 260 300 20 | 0 280 300 20
        = B3-space-between
        G;min-height:300px;align-content:space-between;grid-template-rows:20px 20px{10}{10}
        0 0 300 300 | 0 0 300 20 | 0 280 300 20
        = B5
        G;min-height:100px;grid-template-rows:auto 1fr auto{20}{100}{30}
        0 0 300 150 | 0 0 300 20 | 0 20 300 100 | 0 120 300 30
        = B6-two-auto
        G;min-height:300px;row-gap:10%{20}{50}
        0 0 300 300 | 0 0 300 120 | 0 150 300 150
        = B6-20-1fr
        G;min-height:300px;row-gap:10%;grid-template-rows:20px 1fr{10}{10}
        0 0 300 300 | 0 0 300 20 | 0 50 300 250
        = B7
        G;min-height:300px;grid-template-rows:20px 1fr 20px{10}{{height:100%}}{10}
        0 0 300 300 | 0 0 300 20 | 0 20 300 260 | 0 20 300 260 | 0 280 300 20
        = min-height, no item
        G;position:relative;min-height:300px;grid-template-rows:minmax(10px,100px) 1fr{ABS;grid-row:1 / 2}{ABS;grid-row:2 / 3}
        0 0 300 300 | 0 0 300 100 | 0 100 300 200
        = min-height, a percentage row
        G;min-height:300px;grid-template-rows:10% 20px{20}{20}
        0 0 300 300 | 0 0 300 30 | 0 30 300 20
        = min-height, a 0fr row
        G;min-height:300px;grid-template-rows:0fr 20px{40}{10}
        0 0 300 300 | 0 0 300 40 | 0 40 300 20
        = max-height, an item across a flexible row
        G;max-height:60px;grid-template-rows:auto 1fr 20px{grid-row:1 / 3;height:100px}{10}
        0 0 300 60 | 0 0 300 100 | 0 100 300 20
        = max-height, a min-content minimum
        G;max-height:20px;grid-template-rows:minmax(min-content,1fr){40}
        0 0 300 20 | 0 0 300 40
        ",
    );
}

/// Two rows of 80 in a grid of 100 leave -60. By default the alignment is unsafe (CSS Align 3
/// §4.4.1): `center` starts the rows at -60 / 2. `safe` starts them at 0.
#[test]
fn aligned_rows_above_max_height() {
    check(
        "
        = center
        G;max-height:100px;align-content:center{80}{80}
        0 0 300 100 | 0 -30 300 80 | 0 50 300 80
        = safe center
        G;max-height:100px;align-content:safe center{80}{80}
        0 0 300 100 | 0 0 300 80 | 0 80 300 80
        ",
    );
}

/// CSS Grid 2 §12.5 step 2: a scroll container in a row gives it the outer size at its minimum
/// size, or its own size where that is stated.
#[test]
fn scroll_containers_above_max_height() {
    check(
        "
        = height
        G;max-height:100px{overflow:auto;height:200px}
        0 0 300 100 | 0 0 300 200
        = height, a percentage
        G;max-height:100px{overflow:auto;height:100%{~height:200px}}
        0 0 300 100 | 0 0 300 100
        = min-height
        G;max-height:100px{overflow:hidden;min-height:150px;padding:10px{~height:200px}}
        0 0 300 100 | 0 0 300 170
        = min-height, border-box
        G;max-height:100px{overflow:hidden;min-height:150px;padding:10px;box-sizing:border-box{~height:200px}}
        0 0 300 100 | 0 0 300 150
        = two beside a plain item
        G;max-height:100px{overflow:auto{~height:200px}}{overflow:auto{~height:200px}}{20}
        0 0 300 100 | 0 0 300 40 | 0 40 300 40 | 0 80 300 20
        ",
    );
}

/// CSS Grid 2 §12.5 step 2: the base size of the rows is 0 in the size that their contents give.
#[test]
fn scroll_containers_in_flexible_rows() {
    check(
        "
        = minmax(auto, 1fr) twice
        G;grid-template-rows:minmax(auto,1fr) minmax(auto,1fr){overflow:hidden{~height:20px}}{overflow:hidden{~height:50px}}
        0 0 300 100 | 0 0 300 50 | 0 50 300 50
        = minmax(auto, 1fr) twice, a stretched grid item
        ~G;{G;grid-template-rows:minmax(auto,1fr) minmax(auto,1fr){overflow:hidden{~height:20px}}{overflow:hidden{~height:50px}}}
        0 0 300 100 | 0 0 300 50 | 0 50 300 50
        = height
        G;height:70px;grid-template-rows:minmax(auto,1fr) minmax(auto,1fr){overflow:hidden{~height:20px}}{overflow:hidden{~height:50px}}
        0 0 300 70 | 0 0 300 35 | 0 35 300 35
        = max-height
        G;max-height:40px;grid-template-rows:minmax(auto,1fr) minmax(auto,1fr){overflow:hidden{~height:20px}}{overflow:hidden{~height:50px}}
        0 0 300 40 | 0 0 300 20 | 0 20 300 20
        = min-height
        G;min-height:300px;grid-template-rows:minmax(auto,1fr) minmax(auto,1fr){overflow:hidden{~height:20px}}{overflow:hidden{~height:50px}}
        0 0 300 300 | 0 0 300 150 | 0 150 300 150
        = minmax(auto, 0fr)
        G;grid-template-rows:minmax(auto,0fr){overflow:hidden{~height:40px}}
        0 0 300 40 | 0 0 300 0
        ",
    );
}

#[test]
fn a_flexible_row_above_max_height() {
    check(
        "
        = B4-20-1fr-20
        G;max-height:100px;grid-template-rows:20px 1fr 20px{10}{200}{10}
        0 0 300 100 | 0 0 300 20 | 0 20 300 200 | 0 220 300 20
        = B4-1fr
        G;max-height:100px;grid-template-rows:1fr{200}
        0 0 300 100 | 0 0 300 200
        = a scroll container
        G;max-height:100px;grid-template-rows:20px 1fr 20px{10}{overflow:auto{~height:200px}}{10}
        0 0 300 100 | 0 0 300 20 | 0 20 300 60 | 0 80 300 20
        = a scroll container with a height
        G;max-height:100px;grid-template-rows:20px 1fr 20px{10}{overflow:auto;height:200px}{10}
        0 0 300 100 | 0 0 300 20 | 0 20 300 200 | 0 220 300 20
        = a scroll container with padding
        G;max-height:100px;grid-template-rows:20px 1fr 20px{10}{overflow:auto;padding:40px{~height:200px}}{10}
        0 0 300 100 | 0 0 300 20 | 0 20 300 80 | 0 100 300 20
        = a scroll container with a percentage height
        G;max-height:100px;grid-template-rows:20px 1fr 20px{10}{overflow:auto;height:100%{~height:200px}}{10}
        0 0 300 100 | 0 0 300 20 | 0 20 300 60 | 0 80 300 20
        = min-height 0
        G;max-height:100px;grid-template-rows:20px 1fr 20px{10}{min-height:0{~height:200px}}{10}
        0 0 300 100 | 0 0 300 20 | 0 20 300 60 | 0 80 300 20
        ",
    );
}

/// `vertical-rl`: rows run from right to left, and the width of the grid is its block size.
#[test]
fn vertical_grids() {
    check(
        "
        = D-auto: #11-intrinsic-contribution-producer
        display:grid;writing-mode:vertical-rl;grid-template-rows:auto 1fr auto{{~width:20px;height:40px}}{{~width:100px;height:40px}}{{~width:30px;height:40px}}
        0 0 150 1200 | 130 0 20 1200 | 30 0 100 1200 | 0 0 30 1200
        = D-min-width: #11-intrinsic-contribution-producer
        display:grid;writing-mode:vertical-rl;grid-template-rows:auto 1fr auto;min-width:300px{{~width:20px;height:40px}}{{~width:100px;height:40px}}{{~width:30px;height:40px}}
        0 0 300 1200 | 280 0 20 1200 | 30 0 250 1200 | 0 0 30 1200
        = D-auto-h100
        display:grid;writing-mode:vertical-rl;grid-template-rows:auto 1fr auto;height:100px{{~width:20px;height:40px}}{{~width:100px;height:40px}}{{~width:30px;height:40px}}
        0 0 150 100 | 130 0 20 100 | 30 0 100 100 | 0 0 30 100
        = D-min-width-h100
        display:grid;writing-mode:vertical-rl;grid-template-rows:auto 1fr auto;min-width:300px;height:100px{{~width:20px;height:40px}}{{~width:100px;height:40px}}{{~width:30px;height:40px}}
        0 0 300 100 | 280 0 20 100 | 30 0 250 100 | 0 0 30 100
        ",
    );
}

/// CSS Sizing 3 §5.2.1 rule 4. A cyclic percentage in the minimum
/// resolves against zero, leaving 80px for the middle row. Once placed,
/// the item resolves its minimum against that row and occupies 88px.
#[test]
fn a_cyclic_minimum_keeps_its_length() {
    check(
        "
        = horizontal
        G;max-height:100px;grid-template-rows:20px 1fr 20px{10}{min-height:calc(80px + 10%){~height:80px}}{10}
        0 0 300 100 | 0 0 300 20 | 0 20 300 88 | 0 100 300 20
        = vertical
        display:grid;writing-mode:vertical-rl;height:300px;max-width:100px;grid-template-rows:20px 1fr 20px{{~width:10px}}{min-width:calc(80px + 10%){~width:80px}}{{~width:10px}}
        0 0 100 300 | 80 0 20 300 | 0 0 88 300 | -20 0 20 300
        ",
    );
}
