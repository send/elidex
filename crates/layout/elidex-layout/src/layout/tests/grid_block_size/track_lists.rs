//! Which tracks a grid has, and what a subgrid gives to them.

use super::check;

#[test]
fn an_auto_fit_list_and_fixed_lists() {
    check(
        "
        = auto-fit: G0
        G;grid-template-columns:repeat(auto-fit,minmax(100px,1fr)){10}
        0 0 300 10 | 0 0 100 10
        = auto-fit, an empty track between two items: #11-grid-collapsed-track-drops-both-gutters
        G;grid-template-columns:repeat(auto-fit,50px);column-gap:10px{grid-column:1{~height:10px}}{grid-column:3{~height:10px}}
        0 0 300 10 | 0 0 50 10 | 50 0 50 10
        = E1
        G;height:300px;grid-template-rows:auto 1fr auto{20}{100}{30}
        0 0 300 300 | 0 0 300 20 | 0 20 300 250 | 0 270 300 30
        = E2
        G;grid-template-rows:20px 30px{10}{10}
        0 0 300 50 | 0 0 300 20 | 0 20 300 30
        = E3
        G;{20}{50}
        0 0 300 70 | 0 0 300 20 | 0 20 300 50
        = two auto rows higher than the grid
        G;height:100px{80}{80}
        0 0 300 100 | 0 0 300 80 | 0 80 300 80
        ",
    );
}

/// CSS Grid 2 §9: neither a stated size nor a limit counts on a subgridded axis. In a document
/// these pages have an `auto` track (#11-css-property-handler-dual-implementation).
#[test]
fn subgrids() {
    check(
        "
        = padding: G0
        G;grid-template-rows:auto auto{SUBROWS;padding:5px 0{~height:20px}}
        0 0 300 40 | 0 0 300 40
        = padding, the second row first in the document: G0
        G;grid-template-rows:auto auto{SUBROWS;grid-row:2;padding:5px 0{~height:20px}}{grid-row:1{~height:10px}}
        0 0 300 50 | 0 20 300 30 | 0 0 300 20
        = padding on the columns: G0
        G;grid-template-columns:auto auto{display:grid;grid-template-columns:subgrid;width:80px;padding:0 5px{~height:10px}}{width:50px;height:10px}
        0 0 300 10 | 0 0 100 10 | 100 0 50 10
        = min-height
        G;{SUBROWS;min-height:100px{~height:20px}}
        0 0 300 20 | 0 0 300 20
        = height: G2
        G;{SUBROWS;height:50px{~height:20px}}
        0 0 300 50 | 0 0 300 50
        = height, on the columns of a vertical subgrid: G2
        G;{display:grid;grid-template-columns:subgrid;writing-mode:vertical-rl;height:50px{~width:10px;height:20px}}
        0 0 300 50 | 0 0 10 50
        = no parent grid: G2
        G;grid-template-rows:subgrid;min-height:100px{20}
        0 0 300 20 | 0 0 300 20
        ",
    );
}
