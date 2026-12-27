//! CSS Grid 2 §11.6 and CSS Align 3 §9.1. A parent sees the baseline
//! after alignment, measured from the grid's content top.
use super::*;

fn check(inline: bool, grid: &str, children: &str, expected: f32) {
    let horizontal = !grid.contains("writing-mode:vertical");
    let display = if inline { "inline-grid" } else { "grid" };
    let grid = format!("display:{display};width:100px;height:100px;grid-template-columns:50px 50px;grid-template-rows:100px;align-items:baseline;{grid}{children}");
    let source = if inline {
        format!("display:block{{{grid}}}")
    } else {
        format!("display:flex;align-items:baseline{{{grid}}}{{width:10px;height:10px}}")
    };
    let (mut page, nodes) = build(&source);
    layout_tree(&mut page.dom, VIEWPORT, &FontDatabase::new());
    let grid = get_layout(&page.dom, nodes[1]);
    let parent = get_layout(&page.dom, nodes[0]);
    assert_eq!(grid.first_baseline, Some(expected), "{source}");
    // CSS Align 3 §9.2: the peer, a horizontal box 10px high, shares no baseline with a grid in
    // another block flow direction, and the row has that of its own direction.
    let shared = if inline || horizontal { expected } else { 10. };
    assert_eq!(parent.first_baseline, Some(shared), "{source}");
    if !inline {
        let peer = get_layout(&page.dom, *nodes.last().unwrap()).content;
        assert_eq!(
            peer.origin.y + peer.size.height,
            grid.content.origin.y + shared,
            "{source}"
        );
    }
}

fn cases(inline: bool) {
    check(
        inline,
        "",
        "{width:40px;height:40px;writing-mode:vertical-rl;direction:rtl}",
        100.,
    );
    check(inline, "", "{height:40px}", 40.);
    check(
        inline,
        "grid-template-rows:50px;align-content:end",
        "{height:20px}{height:40px}",
        90.,
    );
    check(
        inline,
        "writing-mode:vertical-rl;justify-items:end",
        "{width:20px;height:40px}",
        50.,
    );
    check(
        inline,
        "",
        "{height:20px;margin-top:auto}{height:40px}",
        40.,
    );
    check(
        inline,
        "grid-template-rows:30px 70px",
        "{height:20px;grid-row:1 / 3;writing-mode:vertical-rl;direction:rtl}",
        100.,
    );
    check(
        inline,
        "grid-template-rows:50px 50px",
        "{height:20px;grid-row:1 / 3;grid-column:1}{height:40px;grid-row:1;grid-column:2}",
        40.,
    );
    check(
        inline,
        "align-items:start",
        "{grid-column:2;grid-row:1;height:20px}{grid-column:1;grid-row:1;height:30px}",
        30.,
    );
    // With no participants the second cell has a natural baseline, so
    // it takes precedence over synthesis from the first cell.
    check(
        inline,
        "align-items:start",
        "{height:30px}{display:grid;height:40px;align-items:start{height:15px}}",
        15.,
    );
    check(
        inline,
        "align-items:end;grid-template-rows:30px 70px",
        "{height:20px;grid-row:2}",
        100.,
    );
}

#[test]
fn grid_export_in_flex_row() {
    cases(false);
}

#[test]
fn grid_export_in_inline_grid() {
    cases(true);
}
