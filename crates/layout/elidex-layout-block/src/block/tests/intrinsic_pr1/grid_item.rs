//! §7.7 case 33, the block crate's half: the condition under which `GridItemSizing::resolve`
//! reads the item's content sizes (`GridItemSizing::uses_inner_inline`), so the grid measures
//! the content only then (plan §7.1(b)).

use super::*;
use crate::block::GridItemSizing;
use crate::PercentageBasis;

fn sizing(stretch: bool, replaced: bool) -> GridItemSizing {
    GridItemSizing {
        stretch: Size {
            width: stretch,
            height: stretch,
        },
        subgridded: Size {
            width: false,
            height: false,
        },
        inner_inline: IntrinsicSizes::default(),
        replaced,
        measured: Size {
            width: None,
            height: None,
        },
    }
}

/// Case 33: on a definite area, an item with `width: 50px`, a stretched item, a replaced
/// item, an auto-width item with `justify-self: start` (not stretched) and an item with
/// `width: 50%`; on an area indefinite on the item's inline axis (a `vertical-rl` item in a
/// horizontal grid, rows not sized), an item with `height: 50%`, the same stretched, and one
/// with `height: 50px`.
#[test]
fn case33_grid_item_sizing_reads_content_sizes() {
    let definite = PercentageBasis::new(
        Some(200.0),
        Some(100.0),
        elidex_plugin::WritingModeContext::default(),
    );
    let rows_indefinite = PercentageBasis::new(
        Some(200.0),
        None,
        elidex_plugin::WritingModeContext::default(),
    );
    let horizontal = |width: Dimension| ComputedStyle {
        width,
        ..st(Display::Block)
    };
    let vertical = |height: Dimension| ComputedStyle {
        height,
        writing_mode: WritingMode::VerticalRl,
        ..st(Display::Block)
    };
    let fixtures: [(&str, GridItemSizing, ComputedStyle, &PercentageBasis, bool); 8] = [
        (
            "definite, width 50px",
            sizing(false, false),
            horizontal(px(50.0)),
            &definite,
            false,
        ),
        (
            "definite, stretched",
            sizing(true, false),
            horizontal(Dimension::Auto),
            &definite,
            false,
        ),
        (
            "definite, replaced",
            sizing(false, true),
            horizontal(Dimension::Auto),
            &definite,
            false,
        ),
        (
            "definite, auto width, justify-self start",
            sizing(false, false),
            horizontal(Dimension::Auto),
            &definite,
            true,
        ),
        (
            "definite, width 50%",
            sizing(false, false),
            horizontal(pct(50.0)),
            &definite,
            false,
        ),
        (
            "indefinite, vertical-rl, height 50%",
            sizing(false, false),
            vertical(pct(50.0)),
            &rows_indefinite,
            true,
        ),
        (
            "indefinite, vertical-rl, height 50%, stretched",
            sizing(true, false),
            vertical(pct(50.0)),
            &rows_indefinite,
            true,
        ),
        (
            "indefinite, vertical-rl, height 50px",
            sizing(false, false),
            vertical(px(50.0)),
            &rows_indefinite,
            false,
        ),
    ];
    let mut case = Case::new("case 33 condition");
    for (what, sizing, style, basis, want) in fixtures {
        let got = sizing.uses_inner_inline(&style, basis);
        case.holds(&format!("{what}: reads = {want}"), got, got == want);
    }
    case.done();
}
