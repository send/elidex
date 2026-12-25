//! Flexible tracks in an indefinite space, and the minimum that a track takes from its items
//! (CSS Grid 2 §12.5 and §12.7).

use super::check;

#[test]
fn rows_of_an_auto_height() {
    check(
        "
        = A1
        G;grid-template-rows:1fr{20}
        0 0 300 20 | 0 0 300 20
        = A2
        G;grid-template-rows:1fr 20px{20}
        0 0 300 40 | 0 0 300 20
        = A3
        G;grid-template-rows:auto 1fr auto{20}{100}{30}
        0 0 300 150 | 0 0 300 20 | 0 20 300 100 | 0 120 300 30
        = A4
        G;grid-template-rows:1fr 1fr{20}{50}
        0 0 300 100 | 0 0 300 50 | 0 50 300 50
        = A5
        G;grid-template-rows:1fr 2fr{20}{100}
        0 0 300 150 | 0 0 300 50 | 0 50 300 100
        = A6
        G;grid-template-rows:0.5fr{40}
        0 0 300 40 | 0 0 300 40
        = A7
        G;grid-template-rows:0.25fr 0.25fr{40}{20}
        0 0 300 60 | 0 0 300 40 | 0 40 300 20
        = 0.5fr 0.5fr: G4
        G;grid-template-rows:0.5fr 0.5fr{80}{10}
        0 0 300 120 | 0 0 300 80 | 0 80 300 40
        = A8a
        G;grid-template-rows:minmax(0,1fr){50}
        0 0 300 50 | 0 0 300 50
        = A8b
        G;grid-template-rows:minmax(0,1fr) minmax(0,1fr){20}{50}
        0 0 300 100 | 0 0 300 50 | 0 50 300 50
        = A9
        G;grid-template-rows:minmax(30px,1fr){10}
        0 0 300 30 | 0 0 300 30
        = A10
        G;grid-template-rows:repeat(3,1fr);row-gap:5px{10}{20}{60}
        0 0 300 190 | 0 0 300 60 | 0 65 300 60 | 0 130 300 60
        = A12
        G;grid-auto-rows:1fr{20}{50}
        0 0 300 100 | 0 0 300 50 | 0 50 300 50
        = A13
        G;grid-template-rows:1fr 1fr{20}
        0 0 300 40 | 0 0 300 20
        = A14-flex-item
        ~display:flex;flex-direction:column;width:300px{G;grid-template-rows:auto 1fr auto{20}{100}{30}}
        0 0 300 150 | 0 0 300 20 | 0 20 300 100 | 0 120 300 30
        = A14-float
        G;grid-template-rows:auto 1fr auto;float:left{20}{100}{30}
        0 0 300 150 | 0 0 300 20 | 0 20 300 100 | 0 120 300 30
        = A14-inline-grid
        G;grid-template-rows:auto 1fr auto;display:inline-grid{20}{100}{30}
        0 0 300 150 | 0 0 300 20 | 0 20 300 100 | 0 120 300 30
        = A14-grid-item
        ~G;{G;grid-template-rows:auto 1fr auto{20}{100}{30}}
        0 0 300 150 | 0 0 300 20 | 0 20 300 100 | 0 120 300 30
        = minmax(50%, 1fr)
        G;grid-template-rows:minmax(50%,1fr){40}
        0 0 300 40 | 0 0 300 40
        = minmax(0, 0.5fr)
        G;grid-template-rows:minmax(0,0.5fr){40}
        0 0 300 20 | 0 0 300 10
        = 0.5fr, a scroll container
        G;grid-template-rows:0.5fr{overflow:auto{~height:40px}}
        0 0 300 40 | 0 0 300 20
        = 0fr
        G;grid-template-rows:0fr{40}
        0 0 300 40 | 0 0 300 40
        = 0fr, a scroll container
        G;grid-template-rows:0fr{overflow:hidden{~height:40px}}
        0 0 300 40 | 0 0 300 0
        = minmax(0, 0fr), a scroll container
        G;grid-template-rows:minmax(0,0fr){overflow:hidden{~height:40px}}
        0 0 300 0 | 0 0 300 0
        = 0.5fr, a stretched grid item: G4
        ~G;{G;grid-template-rows:0.5fr{40}}
        0 0 300 40 | 0 0 300 20
        = 0.25fr 0.25fr, a stretched grid item: G4
        ~G;{G;grid-template-rows:0.25fr 0.25fr{40}{20}}
        0 0 300 60 | 0 0 300 15 | 0 15 300 15
        = 0fr 100px, a stretched grid item: G4
        ~G;{G;grid-template-rows:0fr 100px{40}{10}}
        0 0 300 140 | 0 0 300 0 | 0 0 300 100
        = 0fr 100px
        G;grid-template-rows:0fr 100px{40}{10}
        0 0 300 140 | 0 0 300 40 | 0 40 300 100
        ",
    );
}

#[test]
fn items_across_a_flexible_row() {
    check(
        "
        = A11a
        G;grid-template-rows:1fr 1fr{grid-row:span 2{~height:80px}}
        0 0 300 80 | 0 0 300 80
        = A11a with a gap
        G;grid-template-rows:1fr 1fr;row-gap:10px{grid-row:span 2{~height:80px}}
        0 0 300 80 | 0 0 300 80
        = A11b
        G;grid-template-rows:20px 1fr{grid-row:span 2{~height:80px}}
        0 0 300 80 | 0 0 300 80
        = 1fr 1fr, the higher item second
        G;grid-template-rows:1fr 1fr{grid-area:1 / 1{~height:20px}}{grid-area:1 / 1 / 3{~height:100px}}
        0 0 300 100 | 0 0 300 50 | 0 0 300 100
        = 1fr 1fr, the higher item first
        G;grid-template-rows:1fr 1fr{grid-area:1 / 1 / 3{~height:100px}}{grid-area:1 / 1{~height:20px}}
        0 0 300 100 | 0 0 300 100 | 0 0 300 50
        = minmax(min-content, 1fr) 1fr
        G;position:relative;grid-template-rows:minmax(min-content,1fr) 1fr{grid-row:1 / 3{~height:100px}}{ABS;grid-row:1 / 2}{ABS;grid-row:2 / 3}
        0 0 300 100 | 0 0 300 100 | 0 0 300 100 | 0 100 300 0
        = auto 0fr
        G;position:relative;grid-template-rows:auto 0fr{grid-row:1 / 3{~height:40px}}{ABS;grid-row:1 / 2}{ABS;grid-row:2 / 3}
        0 0 300 40 | 0 0 300 40 | 0 0 300 40 | 0 40 300 0
        = auto 1fr auto in a column flex container
        ~display:flex;flex-direction:column;width:300px{G;grid-template-rows:auto 1fr auto;grid-template-columns:100px 100px{grid-area:1 / 1 / 3{~height:100px}}{grid-area:2 / 2 / 4{~height:100px}}}{height:10px}
        0 0 300 100 | 0 0 100 100 | 100 0 100 100 | 0 100 300 10
        = auto 1fr in a stated height
        G;height:300px;grid-template-rows:auto 1fr;grid-template-columns:100px 100px{grid-row:1 / 3{~height:100px}}{grid-row:2{~height:10px}}
        0 0 300 300 | 0 0 100 300 | 100 0 100 300
        ",
    );
}

/// CSS Grid 2 §6.6: the automatic minimum size of an item across a flexible row is 0. Where the
/// rows of the first item end up lower than its content, the content lies over the next row.
#[test]
fn a_plain_item_across_a_flexible_row() {
    check(
        "
        = max-height
        G;max-height:60px;grid-template-rows:auto 1fr 20px{grid-row:1 / 3{height:100px}}{10}
        0 0 300 60 | 0 0 300 40 | 0 0 300 100 | 0 40 300 20
        = height
        G;height:100px;grid-template-rows:auto 1fr 20px{grid-row:1 / 3{height:200px}}{10}
        0 0 300 100 | 0 0 300 80 | 0 0 300 200 | 0 80 300 20
        = height, minmax(auto, 1fr) 20px
        G;position:relative;height:50px;grid-template-rows:minmax(auto,1fr) 20px{grid-row:1 / 3{height:100px}}{ABS;grid-row:2 / 3}
        0 0 300 50 | 0 0 300 50 | 0 0 300 100 | 0 30 300 20
        = height with room, another flexible row
        G;height:300px;grid-template-rows:auto 1fr 1fr{grid-row:1 / 3{height:200px}}{10}
        0 0 300 300 | 0 0 300 150 | 0 0 300 200 | 0 150 300 150
        = the same, min-content 1fr 1fr
        G;height:300px;grid-template-rows:min-content 1fr 1fr{grid-row:1 / 3{height:200px}}{10}
        0 0 300 300 | 0 0 300 150 | 0 0 300 200 | 0 150 300 150
        = max-height with room, another flexible row
        G;max-height:300px;grid-template-rows:auto 1fr 1fr{grid-row:1 / 3{height:200px}}{10}
        0 0 300 300 | 0 0 300 150 | 0 0 300 200 | 0 150 300 150
        = an auto height, a factor below 1 beside another flexible row
        G;grid-template-rows:auto 0.5fr 1fr{grid-row:1 / 3{height:120px}}{10}
        0 0 300 240 | 0 0 300 80 | 0 0 300 120 | 0 80 300 160
        = an auto height, a factor below 1
        G;grid-template-rows:min-content 0.5fr 20px{grid-row:1 / 3{height:200px}}{10}
        0 0 300 220 | 0 0 300 100 | 0 0 300 200 | 0 100 300 20
        = an auto height, a percentage gap
        G;row-gap:10%;grid-template-rows:auto 1fr 20px 20px{grid-row:1 / 3{height:200px}}{10}
        0 0 300 240 | 0 0 300 152 | 0 0 300 200 | 0 176 300 20
        ",
    );
}

/// The next row is clear of the first item. The first two grids are so only because no other
/// flexible row, no factor below 1 and no percentage gap takes the space.
#[test]
fn rows_that_hold_an_item_across_a_flexible_row() {
    check(
        "
        = min-height on the grid
        G;min-height:100px;grid-template-rows:auto 1fr 20px{grid-row:1 / 3{height:200px}}{10}
        0 0 300 220 | 0 0 300 200 | 0 0 300 200 | 0 200 300 20
        = height, room for the content
        G;height:300px;grid-template-rows:auto 1fr 20px{grid-row:1 / 3{height:200px}}{10}
        0 0 300 300 | 0 0 300 280 | 0 0 300 200 | 0 280 300 20
        = another flexible row, min-height on the item
        G;height:300px;grid-template-rows:auto 1fr 1fr{grid-row:1 / 3;min-height:200px{height:200px}}{10}
        0 0 300 300 | 0 0 300 200 | 0 0 300 200 | 0 200 300 100
        = another flexible row, minmax(min-content, 1fr)
        G;height:300px;grid-template-rows:auto minmax(min-content,1fr) 1fr{grid-row:1 / 3{height:200px}}{10}
        0 0 300 300 | 0 0 300 200 | 0 0 300 200 | 0 200 300 100
        ",
    );
}

#[test]
fn a_huge_flex_factor_gives_finite_boxes() {
    let page = super::boxes("G;grid-template-rows:auto 1fr 1e38fr{20}{100}{10}");
    let sizes = page.split([' ', '|']).filter(|size| !size.is_empty());
    let sizes: Vec<f32> = sizes.map(|size| size.parse().unwrap()).collect();
    assert_eq!(sizes.len(), 16);
    assert!(sizes.iter().all(|size| size.is_finite()), "{page}");
}

/// The width of these grids is their max-content width, where the flexible tracks are sized in an
/// indefinite space (CSS Grid 2 §12.7).
/// Floats and absolutely positioned boxes do not ask for it yet: row 9 of the plan of
/// `#11-intrinsic-contribution-producer`.
#[test]
fn columns_of_a_shrink_to_fit_grid() {
    check(
        "
        = C-float-1fr
        ~position:relative;width:300px{display:grid;float:left;grid-template-columns:1fr{{~width:50px;height:10px}}}
        0 0 50 10 | 0 0 50 10
        = C-float-1fr-1fr: #11-intrinsic-contribution-producer
        ~position:relative;width:300px{display:grid;float:left;grid-template-columns:1fr 1fr{{~width:20px;height:10px}}{{~width:50px;height:10px}}}
        0 0 50 10 | 0 0 25 10 | 25 0 25 10
        = C-float-auto-1fr: #11-intrinsic-contribution-producer
        ~position:relative;width:300px{display:grid;float:left;grid-template-columns:auto 1fr{{~width:20px;height:10px}}{{~width:50px;height:10px}}}
        0 0 50 10 | 0 0 50 10 | 50 0 0 10
        = C-float-minmax0
        ~position:relative;width:300px{display:grid;float:left;grid-template-columns:minmax(0,1fr){{~width:50px;height:10px}}}
        0 0 50 10 | 0 0 50 10
        = C-float-1fr-2fr: #11-intrinsic-contribution-producer
        ~position:relative;width:300px{display:grid;float:left;grid-template-columns:1fr 2fr{{~width:20px;height:10px}}{{~width:50px;height:10px}}}
        0 0 50 10 | 0 0 16.67 10 | 16.67 0 33.33 10
        = C-inline-grid-1fr
        ~position:relative;width:300px{display:inline-grid;grid-template-columns:1fr{{~width:50px;height:10px}}}
        0 0 50 10 | 0 0 50 10
        = C-inline-grid-1fr-1fr
        ~position:relative;width:300px{display:inline-grid;grid-template-columns:1fr 1fr{{~width:20px;height:10px}}{{~width:50px;height:10px}}}
        0 0 100 10 | 0 0 50 10 | 50 0 50 10
        = C-inline-grid-auto-1fr: S4
        ~position:relative;width:300px{display:inline-grid;grid-template-columns:auto 1fr{{~width:20px;height:10px}}{{~width:50px;height:10px}}}
        0 0 70 10 | 0 0 70 10 | 70 0 0 10
        = C-inline-grid-minmax0
        ~position:relative;width:300px{display:inline-grid;grid-template-columns:minmax(0,1fr){{~width:50px;height:10px}}}
        0 0 50 10 | 0 0 50 10
        = C-inline-grid-1fr-2fr
        ~position:relative;width:300px{display:inline-grid;grid-template-columns:1fr 2fr{{~width:20px;height:10px}}{{~width:50px;height:10px}}}
        0 0 75 10 | 0 0 25 10 | 25 0 50 10
        = C-abspos-1fr
        ~position:relative;width:300px{display:grid;position:absolute;grid-template-columns:1fr{{~width:50px;height:10px}}}
        0 0 50 10 | 0 0 50 10
        = C-abspos-1fr-1fr: #11-intrinsic-contribution-producer
        ~position:relative;width:300px{display:grid;position:absolute;grid-template-columns:1fr 1fr{{~width:20px;height:10px}}{{~width:50px;height:10px}}}
        0 0 50 10 | 0 0 25 10 | 25 0 25 10
        = C-abspos-auto-1fr: #11-intrinsic-contribution-producer
        ~position:relative;width:300px{display:grid;position:absolute;grid-template-columns:auto 1fr{{~width:20px;height:10px}}{{~width:50px;height:10px}}}
        0 0 50 10 | 0 0 50 10 | 50 0 0 10
        = C-abspos-minmax0
        ~position:relative;width:300px{display:grid;position:absolute;grid-template-columns:minmax(0,1fr){{~width:50px;height:10px}}}
        0 0 50 10 | 0 0 50 10
        = C-abspos-1fr-2fr: #11-intrinsic-contribution-producer
        ~position:relative;width:300px{display:grid;position:absolute;grid-template-columns:1fr 2fr{{~width:20px;height:10px}}{{~width:50px;height:10px}}}
        0 0 50 10 | 0 0 16.67 10 | 16.67 0 33.33 10
        = C-control-300
        G;grid-template-columns:1fr 1fr{{~width:20px;height:10px}}{{~width:50px;height:10px}}
        0 0 300 10 | 0 0 150 10 | 150 0 150 10
        = minmax(50%, 1fr) twice
        ~width:300px{display:inline-grid;grid-template-columns:minmax(50%,1fr) minmax(50%,1fr){{~width:80px;height:10px}}{{~width:10px;height:10px}}}
        0 0 160 10 | 0 0 80 10 | 80 0 80 10
        = minmax(100px, 50%)
        ~width:100px{display:inline-grid;grid-template-columns:minmax(100px,50%){width:200px;height:10px}}
        0 0 100 10 | 0 0 200 10
        = minmax(auto, 1fr)
        ~width:300px{display:inline-grid;grid-template-columns:minmax(auto,1fr){width:80px;height:10px}}
        0 0 80 10 | 0 0 80 10
        = an empty flexible column
        ~width:300px{display:inline-grid;grid-template-columns:30px 1fr;column-gap:7px{height:10px}}
        0 0 37 10 | 0 0 30 10
        = no items
        ~width:300px{display:inline-grid;grid-template-columns:30px 1fr;column-gap:7px;height:10px}
        0 0 37 10
        = an item across a fixed and a flexible column
        ~width:300px{display:inline-grid;grid-template-columns:30px 1fr;column-gap:7px{grid-column:1 / 3{~width:100px;height:10px}}}
        0 0 100 10 | 0 0 100 10
        = factors below 1
        ~width:300px{display:inline-grid;grid-template-columns:0.5fr{width:40px;height:10px}}
        0 0 40 10 | 0 0 40 10
        = a percentage beside a flexible column
        ~width:300px{display:inline-grid;grid-template-columns:50% 1fr{width:20px;height:10px}{width:50px;height:10px}}
        0 0 70 10 | 0 0 20 10 | 35 0 50 10
        = two words in each column
        ~display:grid;justify-items:start;width:300px{display:grid;grid-template-columns:1fr 1fr{{~text:AA AA}}{{~text:AA AA}}}
        0 0 100 20 | 0 0 50 20 | 50 0 50 20
        = two words in each column, and less space than their max-content
        ~display:grid;justify-items:start;width:60px{display:grid;grid-template-columns:1fr 1fr{{~text:AA AA}}{{~text:AA AA}}}
        0 0 60 40 | 0 0 30 40 | 30 0 30 40
        ",
    );
}

/// CSS Grid 2 §6.6. An item with `width: auto` also needs the true column contributions (S4).
#[test]
fn the_automatic_minimum_of_a_definite_space() {
    check(
        "
        = G1: G4, S4
        display:grid;width:100px;grid-template-columns:1fr 1fr{{~width:80px;height:10px}}{{~width:10px;height:10px}}
        0 0 100 10 | 0 0 50 10 | 50 0 50 10
        = G2: G4
        display:grid;width:100px;grid-template-columns:1fr 1fr{width:80px{~height:10px}}{{~width:10px;height:10px}}
        0 0 100 10 | 0 0 80 10 | 50 0 50 10
        = G3-word: G4, S4
        display:grid;width:100px;grid-template-columns:1fr 1fr{{~text:AAAAAAAA}}{{~width:10px;height:10px}}
        0 0 100 20 | 0 0 50 20 | 50 0 50 20
        = G3-two-words
        display:grid;width:100px;grid-template-columns:1fr 1fr{{~text:AAA AAA}}{{~width:10px;height:10px}}
        0 0 100 40 | 0 0 50 40 | 50 0 50 40
        = G4
        display:grid;width:100px;grid-template-columns:minmax(0,1fr) minmax(0,1fr){{~width:80px;height:10px}}{{~width:10px;height:10px}}
        0 0 100 10 | 0 0 50 10 | 50 0 50 10
        = G5-hidden
        display:grid;width:100px;grid-template-columns:1fr 1fr{overflow:hidden{~width:80px;height:10px}}{{~width:10px;height:10px}}
        0 0 100 10 | 0 0 50 10 | 50 0 50 10
        = G5-hidden-word
        display:grid;width:100px;grid-template-columns:1fr 1fr{overflow:hidden{~text:AAAAAAAA}}{{~width:10px;height:10px}}
        0 0 100 20 | 0 0 50 20 | 50 0 50 20
        = G6-min-width-0
        display:grid;width:100px;grid-template-columns:1fr 1fr{min-width:0{~width:80px;height:10px}}{{~width:10px;height:10px}}
        0 0 100 10 | 0 0 50 10 | 50 0 50 10
        = G6-min-width-30px
        display:grid;width:100px;grid-template-columns:1fr 1fr{min-width:30px{~width:80px;height:10px}}{{~width:10px;height:10px}}
        0 0 100 10 | 0 0 50 10 | 50 0 50 10
        = G7-1fr-2fr: G4, S4
        display:grid;width:100px;grid-template-columns:1fr 2fr{{~width:60px;height:10px}}{{~width:10px;height:10px}}
        0 0 100 10 | 0 0 33.33 10 | 33.33 0 66.67 10
        = G7-repeat: G4, S4
        display:grid;width:100px;grid-template-columns:repeat(3,1fr);column-gap:5px{{~width:10px;height:10px}}{{~width:50px;height:10px}}{{~width:10px;height:10px}}
        0 0 100 10 | 0 0 30 10 | 35 0 30 10 | 70 0 30 10
        = G8
        display:grid;width:100px;grid-template-columns:1fr 1fr{grid-column:span 2{~width:120px;height:10px}}{10}{10}
        0 0 100 20 | 0 0 100 10 | 0 10 50 10 | 50 10 50 10
        = G9: G4
        display:grid;width:100px;height:100px;grid-template-rows:1fr 1fr{80}{10}
        0 0 100 100 | 0 0 100 50 | 0 50 100 50
        = minmax(auto, 1fr) twice
        display:grid;position:relative;width:100px;grid-template-columns:minmax(auto,1fr) minmax(auto,1fr){width:80px;height:10px}{ABS;grid-column:2 / 3}
        0 0 100 10 | 0 0 80 10 | 80 0 20 10
        = auto 1fr auto, an item across the flexible column: G4
        display:grid;position:relative;width:100px;grid-template-columns:auto 1fr auto{grid-column:span 2;width:200px;height:10px}{width:10px;height:10px}{ABS;grid-column:2 / 3}
        0 0 100 10 | 0 0 200 10 | 200 0 10 10 | 200 0 0 10
        = rows minmax(10%, 50px)
        G;grid-template-rows:minmax(10%,50px){80}
        0 0 300 50 | 0 0 300 50
        = rows minmax(auto, 50px): G4
        G;grid-template-rows:minmax(auto,50px){80}
        0 0 300 80 | 0 0 300 80
        = rows fit-content(20px), a scroll container
        G;grid-template-rows:fit-content(20px){overflow:auto{~height:40px}}
        0 0 300 20 | 0 0 300 20
        ",
    );
}

/// CSS Grid 2 §12.5 step 2: the grid finds its size from max(minimum, min(content, cap)), here
/// min(80, 50). In that size the row grows from its minimum of 0 to its growth limit, the cap.
#[test]
fn a_scroll_container_in_a_row_with_a_fixed_maximum() {
    check(
        "
        = minmax(auto, 50px)
        G;grid-template-rows:minmax(auto,50px){overflow:auto{~height:80px}}
        0 0 300 50 | 0 0 300 50
        = beside a higher row
        G;grid-template-rows:minmax(auto,50px) auto{overflow:auto{~height:80px}}{overflow:auto{~height:100px}}
        0 0 300 150 | 0 0 300 50 | 0 50 300 100
        = minmax(auto, 50%), auto for the size of the grid: FB-2 of docs/plans/2026-12-flex-baselines.md
        G;grid-template-rows:minmax(auto,50%){overflow:auto{~height:40px}}
        0 0 300 40 | 0 0 300 40
        ",
    );
}
