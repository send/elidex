//! The places of flex items (CSS Flexbox 1 §8), through styles. The form of a table is the one of
//! grid_block_size.rs.

use super::grid_block_size::check;

/// The main axis: `justify-content` with free space, in both directions and both reverses.
#[test]
fn items_by_justify_content() {
    check(
        "
        = row flex-start
        display:flex;width:300px;height:100px;justify-content:flex-start{width:40px;height:20px}{width:60px;height:30px}
        0 0 300 100 | 0 0 40 20 | 40 0 60 30
        = row flex-end
        display:flex;width:300px;height:100px;justify-content:flex-end{width:40px;height:20px}{width:60px;height:30px}
        0 0 300 100 | 200 0 40 20 | 240 0 60 30
        = row center
        display:flex;width:300px;height:100px;justify-content:center{width:40px;height:20px}{width:60px;height:30px}
        0 0 300 100 | 100 0 40 20 | 140 0 60 30
        = row space-between
        display:flex;width:300px;height:100px;justify-content:space-between{width:40px;height:20px}{width:60px;height:30px}
        0 0 300 100 | 0 0 40 20 | 240 0 60 30
        = row space-around
        display:flex;width:300px;height:100px;justify-content:space-around{width:40px;height:20px}{width:60px;height:30px}
        0 0 300 100 | 50 0 40 20 | 190 0 60 30
        = row space-evenly
        display:flex;width:300px;height:100px;justify-content:space-evenly{width:40px;height:20px}{width:60px;height:30px}
        0 0 300 100 | 66.67 0 40 20 | 173.33 0 60 30
        = row-reverse flex-start
        display:flex;width:300px;height:100px;flex-direction:row-reverse;justify-content:flex-start{width:40px;height:20px}{width:60px;height:30px}
        0 0 300 100 | 260 0 40 20 | 200 0 60 30
        = row-reverse flex-end
        display:flex;width:300px;height:100px;flex-direction:row-reverse;justify-content:flex-end{width:40px;height:20px}{width:60px;height:30px}
        0 0 300 100 | 60 0 40 20 | 0 0 60 30
        = row-reverse center
        display:flex;width:300px;height:100px;flex-direction:row-reverse;justify-content:center{width:40px;height:20px}{width:60px;height:30px}
        0 0 300 100 | 160 0 40 20 | 100 0 60 30
        = row-reverse space-between
        display:flex;width:300px;height:100px;flex-direction:row-reverse;justify-content:space-between{width:40px;height:20px}{width:60px;height:30px}
        0 0 300 100 | 260 0 40 20 | 0 0 60 30
        = row rtl
        display:flex;width:300px;height:100px;direction:rtl{width:40px;height:20px}{width:60px;height:30px}
        0 0 300 100 | 260 0 40 20 | 200 0 60 30
        = row-reverse rtl
        display:flex;width:300px;height:100px;direction:rtl;flex-direction:row-reverse{width:40px;height:20px}{width:60px;height:30px}
        0 0 300 100 | 0 0 40 20 | 40 0 60 30
        = a gap
        display:flex;width:300px;height:100px;column-gap:10px;justify-content:center{width:40px;height:20px}{width:60px;height:30px}
        0 0 300 100 | 95 0 40 20 | 145 0 60 30
        = column flex-start
        display:flex;width:300px;height:100px;flex-direction:column;justify-content:flex-start{width:40px;height:20px}{width:60px;height:30px}
        0 0 300 100 | 0 0 40 20 | 0 20 60 30
        = column flex-end
        display:flex;width:300px;height:100px;flex-direction:column;justify-content:flex-end{width:40px;height:20px}{width:60px;height:30px}
        0 0 300 100 | 0 50 40 20 | 0 70 60 30
        = column center
        display:flex;width:300px;height:100px;flex-direction:column;justify-content:center{width:40px;height:20px}{width:60px;height:30px}
        0 0 300 100 | 0 25 40 20 | 0 45 60 30
        = column space-between
        display:flex;width:300px;height:100px;flex-direction:column;justify-content:space-between{width:40px;height:20px}{width:60px;height:30px}
        0 0 300 100 | 0 0 40 20 | 0 70 60 30
        = column-reverse flex-start
        display:flex;width:300px;height:100px;flex-direction:column-reverse;justify-content:flex-start{width:40px;height:20px}{width:60px;height:30px}
        0 0 300 100 | 0 80 40 20 | 0 50 60 30
        = column-reverse flex-end
        display:flex;width:300px;height:100px;flex-direction:column-reverse;justify-content:flex-end{width:40px;height:20px}{width:60px;height:30px}
        0 0 300 100 | 0 30 40 20 | 0 0 60 30
        ",
    );
}

/// Negative free space.
#[test]
fn items_that_are_too_long() {
    check(
        "
        = row flex-start
        display:flex;width:80px;height:100px;justify-content:flex-start{flex:none;width:40px;height:20px}{flex:none;width:60px;height:30px}
        0 0 80 100 | 0 0 40 20 | 40 0 60 30
        = row flex-end
        display:flex;width:80px;height:100px;justify-content:flex-end{flex:none;width:40px;height:20px}{flex:none;width:60px;height:30px}
        0 0 80 100 | -20 0 40 20 | 20 0 60 30
        = row center
        display:flex;width:80px;height:100px;justify-content:center{flex:none;width:40px;height:20px}{flex:none;width:60px;height:30px}
        0 0 80 100 | -10 0 40 20 | 30 0 60 30
        = row space-between
        display:flex;width:80px;height:100px;justify-content:space-between{flex:none;width:40px;height:20px}{flex:none;width:60px;height:30px}
        0 0 80 100 | 0 0 40 20 | 40 0 60 30
        = row space-evenly
        display:flex;width:80px;height:100px;justify-content:space-evenly{flex:none;width:40px;height:20px}{flex:none;width:60px;height:30px}
        0 0 80 100 | 0 0 40 20 | 40 0 60 30
        = row-reverse flex-start
        display:flex;width:80px;height:100px;flex-direction:row-reverse;justify-content:flex-start{flex:none;width:40px;height:20px}{flex:none;width:60px;height:30px}
        0 0 80 100 | 40 0 40 20 | -20 0 60 30
        = row-reverse flex-end
        display:flex;width:80px;height:100px;flex-direction:row-reverse;justify-content:flex-end{flex:none;width:40px;height:20px}{flex:none;width:60px;height:30px}
        0 0 80 100 | 60 0 40 20 | 0 0 60 30
        = row-reverse center
        display:flex;width:80px;height:100px;flex-direction:row-reverse;justify-content:center{flex:none;width:40px;height:20px}{flex:none;width:60px;height:30px}
        0 0 80 100 | 50 0 40 20 | -10 0 60 30
        = column flex-end
        display:flex;width:300px;height:40px;flex-direction:column;justify-content:flex-end{flex:none;width:40px;height:20px}{flex:none;width:60px;height:30px}
        0 0 300 40 | 0 -10 40 20 | 0 10 60 30
        ",
    );
}

/// Flexbox §8.1.
#[test]
fn auto_margins() {
    check(
        "
        = start
        display:flex;width:300px;height:100px{margin-left:auto;width:40px;height:20px}{width:60px;height:30px}
        0 0 300 100 | 200 0 40 20 | 240 0 60 30
        = both sides
        display:flex;width:300px;height:100px{margin:0 auto;width:40px;height:20px}{width:60px;height:30px}
        0 0 300 100 | 100 0 40 20 | 240 0 60 30
        = before justify-content
        display:flex;width:300px;height:100px;justify-content:center{margin-right:auto;width:40px;height:20px}{width:60px;height:30px}
        0 0 300 100 | 0 0 40 20 | 240 0 60 30
        = row-reverse, start
        display:flex;width:300px;height:100px;flex-direction:row-reverse{margin-right:auto;width:40px;height:20px}{width:60px;height:30px}
        0 0 300 100 | 60 0 40 20 | 0 0 60 30
        = cross axis
        display:flex;width:300px;height:100px{margin:auto 0;width:40px;height:20px}{width:60px;height:30px}
        0 0 300 100 | 0 40 40 20 | 40 0 60 30
        = cross start
        display:flex;width:300px;height:100px{margin-top:auto;width:40px;height:20px}{width:60px;height:30px}
        0 0 300 100 | 0 80 40 20 | 40 0 60 30
        = column
        display:flex;width:300px;height:100px;flex-direction:column{margin-top:auto;width:40px;height:20px}{width:60px;height:30px}
        0 0 300 100 | 0 50 40 20 | 0 70 60 30
        = column, cross start
        display:flex;width:300px;height:100px;flex-direction:column{margin-left:auto;width:40px;height:20px}{width:60px;height:30px}
        0 0 300 100 | 260 0 40 20 | 0 20 60 30
        = no free space
        display:flex;width:80px;height:100px{flex:none;margin:0 auto;width:40px;height:20px}{flex:none;width:60px;height:30px}
        0 0 80 100 | 0 0 40 20 | 40 0 60 30
        ",
    );
}

/// Wrapped lines and `align-items`.
#[test]
fn lines_and_the_cross_axis() {
    check(
        "
        = wrap
        display:flex;width:100px;height:100px;align-content:flex-start;flex-wrap:wrap{width:40px;height:20px}{width:60px;height:30px}{width:60px;height:30px}
        0 0 100 100 | 0 0 40 20 | 40 0 60 30 | 0 30 60 30
        = wrap-reverse
        display:flex;width:100px;height:100px;align-content:flex-start;flex-wrap:wrap-reverse{width:40px;height:20px}{width:60px;height:30px}{width:60px;height:30px}
        0 0 100 100 | 0 80 40 20 | 40 70 60 30 | 0 40 60 30
        = wrap, justify-content on each line
        display:flex;width:100px;height:100px;align-content:flex-start;flex-wrap:wrap;justify-content:flex-end{width:60px;height:30px}{width:60px;height:30px}{width:40px;height:20px}
        0 0 100 100 | 40 0 60 30 | 0 30 60 30 | 60 30 40 20
        = align-items center
        display:flex;width:300px;height:100px;align-items:center{width:40px;height:20px}{width:60px;height:30px}
        0 0 300 100 | 0 40 40 20 | 40 35 60 30
        = align-items flex-end
        display:flex;width:300px;height:100px;align-items:flex-end{width:40px;height:20px}{width:60px;height:30px}
        0 0 300 100 | 0 80 40 20 | 40 70 60 30
        ",
    );
}

/// A collapsed item stands alone at the main-start edge of its line.
#[test]
fn a_collapsed_item() {
    check(
        "
        = flex-start
        display:flex;width:300px;height:100px;align-items:flex-start{width:40px;height:20px}{width:50px;height:10px;visibility:collapse}
        0 0 300 100 | 0 0 40 20 | 0 0 0 10
        = center
        display:flex;width:300px;height:100px;align-items:center{width:40px;height:20px}{width:50px;height:10px;visibility:collapse}
        0 0 300 100 | 0 40 40 20 | 0 45 0 10
        = flex-end
        display:flex;width:300px;height:100px;align-items:flex-end{width:40px;height:20px}{width:50px;height:10px;visibility:collapse}
        0 0 300 100 | 0 80 40 20 | 0 90 0 10
        = baseline
        display:flex;width:300px;height:100px;align-items:baseline{width:40px;height:20px}{width:50px;height:10px;visibility:collapse}
        0 0 300 100 | 0 0 40 20 | 0 0 0 10
        = stretch
        display:flex;width:300px;height:100px{width:40px;height:20px}{width:50px;visibility:collapse}
        0 0 300 100 | 0 0 40 20 | 0 0 0 100
        = justify-content does not move it
        display:flex;width:300px;height:100px;justify-content:center{width:40px;height:20px}{width:50px;height:10px;visibility:collapse}
        0 0 300 100 | 130 0 40 20 | 0 0 0 10
        = rtl
        display:flex;width:300px;height:100px;direction:rtl{width:40px;height:20px}{width:50px;height:10px;visibility:collapse}
        0 0 300 100 | 260 0 40 20 | 300 0 0 10
        ",
    );
}

/// Items with a baseline 15px and 30px below their top (§8.3).
#[test]
fn a_baseline_row() {
    check(
        "
        = a column
        display:flex;width:400px;align-items:baseline{flex:0 0 100px;display:flex;flex-direction:column;align-items:baseline{~padding:15px 0 5px{~text:A}}{~text:A}}{flex:0 0 100px{~text:A}}
        0 0 400 60 | 0 0 100 60 | 100 15 100 20
        = a column-reverse
        display:flex;width:400px;align-items:baseline{flex:0 0 100px;display:flex;flex-direction:column-reverse{~text:A}{~padding:15px 0 5px{~text:A}}}{flex:0 0 100px{~text:A}}
        0 0 400 60 | 0 0 100 60 | 100 40 100 20
        = a vertical block
        display:flex;width:400px;align-items:baseline{flex:0 0 100px;writing-mode:vertical-rl;min-height:40px;max-height:40px{~writing-mode:horizontal-tb{~text:A}}}{flex:0 0 100px{~text:A}}
        0 0 400 40 | 0 0 100 40 | 100 0 100 20
        = a vertical row
        display:flex;width:400px;align-items:baseline{flex:0 0 100px;display:flex;writing-mode:vertical-rl{~writing-mode:horizontal-tb{~text:A}}{~height:40px}}{flex:0 0 100px{~text:A}}
        0 0 400 60 | 0 0 100 60 | 100 0 100 20
        = a vertical column with horizontal items
        display:flex;writing-mode:vertical-rl;flex-direction:column;align-items:baseline;width:400px{flex:0 0 100px;writing-mode:horizontal-tb{~text:A}}{flex:0 0 100px;padding:15px 0 5px;writing-mode:horizontal-tb{~text:A}}
        0 0 400 40 | 300 15 100 20 | 200 0 100 40
        = two lines
        display:flex;width:200px;align-items:baseline;flex-wrap:wrap{flex:0 0 100px{~text:A}}{flex:0 0 100px;padding:15px 0 5px{~text:A}}{flex:0 0 100px{~text:A}}{flex:0 0 100px;padding:15px 0 5px{~text:A}}
        0 0 200 80 | 0 15 100 20 | 100 0 100 40 | 0 55 100 20 | 100 40 100 40
        ",
    );
}
