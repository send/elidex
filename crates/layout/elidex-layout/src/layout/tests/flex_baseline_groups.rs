//! Whose baseline a flex container uses, and where it reads it (CSS Flexbox 1 §§8.3, 8.5, 9.4,
//! CSS Align 3 §9): the pages of docs/plans/2026-12-flex-baselines.md §5, one test for each row.
//!
//! Beside the abbreviations of `check_rows`, `TWICE` is a block with a line twice as high as that
//! of `T`, 40px, with its baseline 29.6px below its top.

use super::column_flex_cross::Page;
use super::flex_baseline::{check_rows, STATED};
use super::known_height::boxes;
use super::*;

/// A centre row with an edge below and one item without a baseline, whose bottom edge at 30px is
/// the baseline of the row.
const EDGE: &str = "align-items:center;padding-bottom:10px{width:30px;height:30px}";
/// Items in a vertical writing mode, with a height that does not come from the available space.
const HIGH: &str = "ITEM;writing-mode:vertical-rl;min-height:40px;max-height:40px";
const LOW: &str = "min-height:20px;max-height:20px";
/// Horizontal content of such an item.
const ACROSS: &str = "writing-mode:horizontal-tb";
/// The top of `T` where its baseline is that of a box at the top of the line with a baseline 30px
/// below its top.
const AT_30: f32 = 30. - 14.8;

/// One page: the row, then the items marked with `*`, each `[y, height]`.
#[track_caller]
fn check_row(items: &str, want: &[[f32; 2]]) {
    let items = items.replace("TWICE", "font-size:32px;line-height:40px{T}");
    check_rows(&[("the page", &items, want)]);
}

/// Row 7. The baseline of an item with a stated height is that of its text.
#[test]
fn stated_cross_size_is_asked() {
    check_row(
        "{*ITEM;height:40px{T}}{*ITEM{T}}",
        &[[0., 40.], [0., 40.], [0., 20.]],
    );
}

/// Row 8. `position:relative` moves the box and not the baseline (CSS 2 §9.4.3).
#[test]
fn relative_offset_does_not_move_the_baseline() {
    check_row(
        "{*ITEM;CENTRE{position:relative;top:10px{T}}}{*ITEM{T}}",
        &[[0., 20.], [0., 20.], [0., 20.]],
    );
}

/// Row 9. CSS Flexbox 1 §8.5, main-axis step 3: an item without a baseline is passed over.
#[test]
fn first_item_with_a_baseline_set() {
    check_row(
        "{*ITEM;CENTRE{width:30px;height:30px}{T}}{*ITEM{T}}",
        &[[0., 30.], [0., 30.], [5., 20.]],
    );
}

/// Row 10. §8.5, main-axis step 4 and cross-axis step 1: the border edge of the first item, if
/// none has a baseline.
#[test]
fn synthesized_read_by_a_flex_row() {
    for direction in ["row", "column"] {
        check_row(
            &format!("{{*ITEM;display:flex;flex-direction:{direction};{EDGE}}}{{*ITEM{{T}}}}"),
            &[[0., 40.], [0., 40.], [AT_30, 20.]],
        );
    }
}

/// Row 11. CSS Align 3 §9.1: the first child of a block that has a baseline gives it.
#[test]
fn synthesized_read_by_a_block() {
    check_row(
        &format!("{{*ITEM{{display:flex;{EDGE}}}{{T}}}}{{*ITEM{{T}}}}"),
        &[[0., 60.], [0., 60.], [AT_30, 20.]],
    );
}

/// Row 12. The same through a line box.
#[test]
fn synthesized_read_by_a_line() {
    check_row(
        &format!("{{*ITEM{{display:inline-flex;{EDGE}}}}}{{*ITEM{{T}}}}"),
        &[[0., 40.], [0., 40.], [AT_30, 20.]],
    );
}

/// `[y, height]` of the shown boxes of a page that is no row.
fn heights(page: &str) -> Vec<[f32; 2]> {
    boxes(page)
        .iter()
        .map(|rect| [rect.origin.y, rect.size.height])
        .collect()
}

#[track_caller]
fn check_heights(page: &str, want: &[[f32; 2]]) {
    let got = heights(page);
    let same = got.len() == want.len()
        && std::iter::zip(got.iter().flatten(), want.iter().flatten())
            .all(|(a, b)| (a - b).abs() < 0.05);
    assert!(same, "{page}\n  got {got:?}, want {want:?}");
}

/// Row 13. CSS Tables 3 §3.10.4: the cells of a row are aligned by their baselines.
#[test]
fn synthesized_read_by_a_cell() {
    let cells = format!("{{TD;{{display:flex;{EDGE}}}}}{{TD;{{*T}}}}");
    check_heights(
        &format!("TABLE;border-spacing:0{{*TR;{cells}}}"),
        &[[0., 40.], [AT_30, 20.]],
    );
}

/// Row 14. CSS Grid 2 §11.6.
#[test]
fn synthesized_read_by_a_grid() {
    let grid = "*display:grid;grid-template-columns:100px 100px;align-items:baseline";
    check_heights(
        &format!("{grid}{{display:flex;{EDGE}}}{{*T}}"),
        &[[0., 40.], [AT_30, 20.]],
    );
}

/// Row 16. The baselines of a container in a vertical writing mode are vertical (§8.5), so the
/// block has that of the text below the container.
#[test]
fn vertical_container_has_no_horizontal_baseline() {
    let vertical = format!("display:flex;writing-mode:vertical-rl{{{ACROSS}{{T}}}}{{height:40px}}");
    check_row(
        &format!("{{*ITEM{{{vertical}}}{{T}}}}{{*ITEM{{T}}}}"),
        &[[0., 80.], [0., 80.], [60., 20.]],
    );
}

/// Row 21. CSS Align 3 §9.2: another block flow direction, another group.
#[test]
fn orthogonal_item_is_its_own_group() {
    check_row(
        "{*ITEM;writing-mode:vertical-rl;min-height:100px;max-height:100px}{*ITEM{T}}",
        &[[0., 100.], [0., 100.], [0., 20.]],
    );
}

/// Row 22.
#[test]
fn edge_of_another_group_moves_nothing() {
    check_row(
        &format!("{{*{HIGH}{{{ACROSS};padding-left:10px{{T}}}}}}{{*ITEM{{T}}}}"),
        &[[0., 40.], [0., 40.], [0., 20.]],
    );
}

/// Row 28.
#[test]
fn horizontal_and_vertical_are_two_groups() {
    check_row(
        &format!("{{*{HIGH}{{{ACROSS};TWICE}}}}{{*ITEM{{T}}}}"),
        &[[0., 40.], [0., 40.], [0., 20.]],
    );
}

/// Row 29.
#[test]
fn opposite_block_flows_are_two_groups() {
    check_row(
        &format!(
            "{{*{HIGH}{{{ACROSS};TWICE}}}}{{*ITEM;writing-mode:vertical-lr;{LOW}{{{ACROSS}{{T}}}}}}"
        ),
        &[[0., 40.], [0., 40.], [0., 20.]],
    );
}

/// Row 31. Items of one block flow direction are aligned, and CSS Flexbox 1 §9.4 step 2.1 collects
/// only those whose inline axis is the main axis: the second item overflows the line.
#[test]
fn vertical_group_is_not_collected() {
    check_row(
        &format!("{{*{HIGH}{{{ACROSS};TWICE}}}}{{*{HIGH}{{{ACROSS}{{T}}}}}}"),
        &[[0., 40.], [0., 40.], [14.8, 40.]],
    );
}

/// Row 33. The baseline of a row with two groups is that of its horizontal one.
#[test]
fn own_baseline_with_two_groups() {
    let row = format!("display:flex;align-items:baseline{{{HIGH}{{{ACROSS};TWICE}}}}{{ITEM{{T}}}}");
    check_row(
        &format!("{{*ITEM;{row}}}{{*ITEM{{T}}}}"),
        &[[0., 40.], [0., 40.], [0., 20.]],
    );
}

/// Row 25. CSS Flexbox 1 §8.3: with `wrap-reverse` the cross-start edge is the bottom one.
#[test]
fn reversed_line_is_flush_with_the_bottom() {
    check_row(
        "{*flex:1 0 100%;display:flex;height:60px;flex-wrap:wrap-reverse;align-items:baseline\
         {*ITEM{T}}{*ITEM;TWICE}}",
        &[[0., 60.], [0., 60.], [34.8, 20.], [20., 40.]],
    );
}

/// Row 23, not as the specification has it: the row should be at y 4.8 and the text at 0. The
/// table answers a distance on the x axis (`#11-baseline-answer-has-no-axis`).
#[test]
fn baseline_answer_has_no_axis_in_a_vertical_table() {
    let table = "*TABLE;writing-mode:vertical-rl;height:10px;border-spacing:0{TR;{TD;width:40px}}";
    check_row(
        &format!("{{*ITEM;CENTRE{{{table}}}}}{{*ITEM{{T}}}}"),
        &[[0., 45.2], [0., 10.], [0., 10.], [25.2, 20.]],
    );
}

/// Row 26, not as the specification has it: the lines of the two items should be on one vertical
/// baseline, with the first at x 370. No item is aligned by its baseline on a vertical main axis (the same slot).
#[test]
fn baseline_answer_has_no_axis_in_a_column() {
    let item = "writing-mode:vertical-rl;width";
    let found: Vec<_> = boxes(&format!(
        "width:400px;COLUMN;align-items:baseline{{*{item}:20px{{T}}}}\
         {{*{item}:40px;font-size:32px;line-height:40px{{T}}}}"
    ))
    .iter()
    .map(|rect| [rect.origin.x, rect.size.width])
    .collect();
    assert_eq!(found, [[380., 20.], [360., 40.]]);
}

/// Row 32, not as the specification has it: the second item should be at y 0. The first adds an
/// edge on the x axis to a distance on the y axis (the same slot).
#[test]
fn baseline_answer_has_no_axis_in_a_vertical_block() {
    let second = format!("ITEM;writing-mode:vertical-rl;{LOW}{{{ACROSS}{{T}}}}");
    check_row(
        &format!("{{*{HIGH}{{{ACROSS};padding-left:10px{{T}}}}}}{{*{second}}}"),
        &[[0., 40.], [0., 40.], [10., 20.]],
    );
}

/// Row 27, not as the specification has it: the block should be at y 4.8, with its baseline at
/// its bottom edge (CSS Align 3 §9.1, `#11-scroll-container-baseline-not-clamped`).
#[test]
fn scroll_container_baseline_not_clamped() {
    check_row(
        "{*ITEM;overflow:hidden;max-height:10px{T}}{*ITEM{T}}",
        &[[0., 20.], [0., 10.], [0., 20.]],
    );
}

/// CSS Align 3 §9.1: the baseline of a flex container that is a scroll container is not below its
/// bottom border edge, whether it is that of a box or of a text.
#[test]
fn baseline_of_a_flex_scroll_container() {
    let small = "{*width:10px;height:10px}";
    for (overflow, box_y, text_y) in [("hidden", 0., 14.8 - 10.), ("clip", 30., 0.)] {
        let inner = format!("width:80px;min-width:0;height:10px;overflow:{overflow};CENTRE");
        let start = "align-items:flex-start";
        check_row(
            &format!("{{*{inner};{start}{{width:20px;height:40px}}}}{small}"),
            &[[0., 10. + box_y], [0., 10.], [box_y, 10.]],
        );
        check_row(
            &format!("{{*{inner};{start}{{T}}}}{{*ITEM{{T}}}}"),
            &[[0., 20.], [text_y, 10.], [0., 20.]],
        );
    }
}

/// CSS Flexbox 1 §8.5, main-axis step 2: the items aligned by their last baselines come before
/// the first item of the line.
#[test]
fn last_baselines_give_the_baseline_of_a_row() {
    let items = "{align-self:flex-start;width:10px;height:10px}{width:10px;height:40px}{width:10px;height:20px}";
    check_row(
        &format!("{{*CENTRE;width:80px;height:40px;align-items:last baseline{items}}}{{*width:10px;height:10px}}"),
        &[[0., 40.], [0., 40.], [30., 10.]],
    );
}

/// The edges between an item's border box and its baseline are those its layout returns: half of
/// the collapsed borders of a table (CSS Tables 3 §3.4), and not those of its style.
#[test]
fn collapsed_borders_count_as_returned() {
    let table = "TABLE;border-collapse:collapse{TR;{TD;border:10px solid{*T}}}";
    let found = heights(&format!(
        "display:flex;align-items:baseline;width:400px{{flex:0 0 100px;{table}}}{{*flex:0 0 100px{{T}}}}"
    ));
    let [in_table, beside] = found[..] else {
        panic!("two boxes are shown")
    };
    assert!(
        (in_table[0] - beside[0]).abs() < 0.05,
        "one baseline: {found:?}"
    );
    assert!(beside[0] > 0., "the table has an edge: {found:?}");
}

/// How often the innermost of `k` nested items is laid out. The rows around it have the alignments
/// `aligns` in turn, from the outside, and every item has `sizes`. With `collapsed`, each row has a
/// collapsed item too, so its lines are made in two rounds (CSS Flexbox 1 §9.4 step 4).
fn layouts(k: usize, aligns: &[&str], sizes: &str, collapsed: bool) -> usize {
    let mut page = Page::new();
    let mut around = page.body;
    for align in aligns.iter().cycle().take(k) {
        let row = format!("{sizes};visibility:visible;display:flex;align-items:{align}");
        around = page.add(around, &row);
        if collapsed {
            page.add(around, &format!("{sizes};height:5px;visibility:collapse"));
        }
    }
    let inner = page.add(around, sizes);
    TRACK_CHILD.set(Some(inner));
    TRACK_TOTAL.set(0);
    page.layout();
    TRACK_CHILD.set(None);
    TRACK_TOTAL.get()
}

/// The layouts of the innermost of 1, 4 and 8 nested items (§4.4 of the plan): under a probe an
/// item whose baseline is known is not laid out a second time.
#[test]
fn layouts_in_nested_baseline_rows() {
    let stated = format!("{STATED};height:50px");
    // The width of the content is asked for once more.
    let measured = "min-width:0;height:50px";
    let got = [
        (&["baseline"][..], stated.as_str(), false),
        (&["baseline"], measured, false),
        (&["center"], &stated, false),
        (&["baseline", "center"], &stated, false),
        (&["baseline"], &format!("{stated};flex-shrink:0"), true),
        // The items shrink, so each one has another main size in the second round.
        (&["baseline"], &stated, true),
    ]
    .map(|(aligns, sizes, collapsed)| [1, 4, 8].map(|k| layouts(k, aligns, sizes, collapsed)));
    let want = [
        [2, 5, 9],
        [3, 31, 511],
        [1, 1, 1],
        [2, 3, 5],
        [2, 5, 9],
        [3, 31, 511],
    ];
    assert_eq!(got, want);
}
