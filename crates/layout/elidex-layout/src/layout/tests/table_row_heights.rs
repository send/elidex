//! The heights of the rows of a table (CSS Tables 3 §3.10), through `layout_tree`. The pages
//! are written as those of [`known_height`](super::known_height).

use super::known_height::check;

/// `[y, height]` of each shown box.
#[track_caller]
fn check_rows(cases: &[(&str, &str, &[[f32; 2]])]) {
    check(cases, |boxes| {
        boxes
            .iter()
            .map(|rect| [rect.origin.y, rect.size.height])
            .collect()
    });
}

/// The same rows in a table that is 300px high because its height is stated, because it is an
/// item that grew, and because its own minimum raised it.
#[track_caller]
fn check_in_each_table(rows: &str, want: &[[f32; 2]]) {
    let [stated, grown, raised] =
        ["STATED;", "GROWN;TABLE;", "RAISED;TABLE;"].map(|table| format!("{table}{rows}"));
    check_rows(&[
        ("a stated height", &stated, want),
        ("a grown item", &grown, want),
        ("a raised box", &raised, want),
    ]);
}

#[test]
fn cell_percentages_in_a_known_height() {
    let rows = "{*TR;{TD;height:75%{T}}}{*TR;{TD;height:25%{T}}}";
    let stated = format!("STATED;{rows}");
    let grown = format!("GROWN;TABLE;{rows}");
    let content = format!("CENTRE{{TABLE;width:100px{rows}}}");
    let want: &[_] = &[[0., 225.], [225., 75.]];
    check_rows(&[
        ("a stated height", &stated, want),
        ("a grown item", &grown, want),
        (
            "the height of the content is no height to share",
            &content,
            &[[0., 20.], [20., 20.]],
        ),
    ]);
}

#[test]
fn cell_percentages_in_a_set_height() {
    check_rows(&[(
        "a raised box",
        "RAISED;TABLE;{*TR;{TD;height:75%{T}}}{*TR;{TD;height:25%{T}}}",
        &[[0., 225.], [225., 75.]],
    )]);
}

/// The bases are 20 and 20, the references 225 and 150: the rows are at 260/335 of the way.
#[test]
fn cell_percentages_do_not_exceed_the_table() {
    check_in_each_table(
        "{*TR;{TD;height:75%{T}}}{*TR;{TD;height:50%{T}}}",
        &[[0., 179.10], [179.10, 120.90]],
    );
}

#[test]
fn cell_percentage_is_of_the_box_that_box_sizing_names() {
    check_rows(&[
        (
            "the content box",
            "STATED;{*TR;{TD;height:50%;padding:10px 0{T}}}{*TR;{TD;{T}}}",
            &[[0., 170.], [170., 130.]],
        ),
        (
            "the border box",
            "STATED;{*TR;{TD;height:50%;padding:10px 0;box-sizing:border-box{T}}}{*TR;{TD;{T}}}",
            &[[0., 150.], [150., 150.]],
        ),
    ]);
}

/// CSS Values 4 §10.11: "MUST be treated as if auto had been specified".
#[test]
fn mixed_percentages_and_lengths_are_auto() {
    let halves: &[_] = &[[0., 150.], [150., 150.]];
    check_rows(&[
        (
            "a cell",
            "STATED;{*TR;{TD;height:calc(60% + 10px){T}}}{*TR;{TD;{T}}}",
            halves,
        ),
        (
            "a row",
            "STATED;{*TR;height:calc(60% + 10px){TD;{T}}}{*TR;{TD;{T}}}",
            halves,
        ),
        (
            "a row group",
            "STATED;{TBODY;height:calc(60% + 10px){*TR;{TD;{T}}}}{TBODY;{*TR;{TD;{T}}}}",
            halves,
        ),
    ]);
}

/// The space of the cell is its width, 100px.
#[test]
fn space_of_a_vertical_cell() {
    check_in_each_table(
        "{*TR;{TD;writing-mode:vertical-rl;width:100px}}{*TR;{TD;{T}}}",
        &[[0., 190.], [190., 110.]],
    );
}

#[test]
fn percentage_child_does_not_size_the_row() {
    check_in_each_table(
        "{*TR;{TD;height:50%{height:200%}}}{*TR;{TD;{T}}}",
        &[[0., 150.], [150., 150.]],
    );
}

#[test]
fn scroll_container_in_a_percentage_cell() {
    check_rows(&[
        (
            "hidden keeps the content height during measurement",
            "STATED;{*TR;{TD;height:100%{height:100%;overflow:hidden{height:500px}}}}",
            &[[0., 500.]],
        ),
        (
            "it fills the table",
            "STATED;{*TR;{TD;height:100%{height:100%;overflow:auto{height:500px}}}}",
            &[[0., 300.]],
        ),
        (
            "it would be higher than the row",
            "STATED;{*TR;{TD;height:50%{height:200%;overflow:auto{height:500px}}}}{*TR;{TD;{T}}}",
            &[[0., 150.], [150., 150.]],
        ),
        (
            "it keeps its minimum",
            "STATED;{*TR;{TD;height:50%{height:100%;min-height:200px;overflow:auto\
             {height:500px}}}}{*TR;{TD;{T}}}",
            &[[0., 200.], [200., 100.]],
        ),
        (
            "a raised box, content lower than the table",
            "RAISED;TABLE;{*TR;{TD;height:100%{height:100%;overflow:auto{height:200px}}}}",
            &[[0., 300.]],
        ),
    ]);
}

/// Before the table has a height, the percentages are `auto` and the content makes it 500px high.
/// 300 is right (CSS Tables 3 §3.10.1, §3.10.2): `#11-table-first-pass-percentage-height-basis`.
#[test]
fn scroll_container_in_a_table_measured_without_a_height() {
    let rows = "{*TR;{TD;height:100%{height:100%;overflow:auto{height:500px}}}}";
    let grown = format!("GROWN;TABLE;{rows}");
    let raised = format!("RAISED;TABLE;{rows}");
    check_rows(&[
        ("a grown item", &grown, &[[0., 500.]]),
        ("a raised box", &raised, &[[0., 500.]]),
    ]);
}

#[test]
fn scroll_container_on_each_way_to_a_child_of_the_cell() {
    check_rows(&[
        (
            "a float",
            "STATED;{*TR;{TD;height:100%{float:left;height:100%;overflow:auto\
             {width:50px;height:500px}}}}",
            &[[0., 300.]],
        ),
        (
            "an inline-block",
            "STATED;{*TR;{TD;height:100%{display:inline-block;height:100%;overflow:auto\
             {width:50px;height:500px}}}}",
            &[[0., 300.]],
        ),
        (
            "an inline-block after a block",
            "STATED;{*TR;{TD;height:50%{T}{display:inline-block;height:200%;overflow:auto\
             {width:50px;height:500px}}}}{*TR;{TD;{T}}}",
            &[[0., 150.], [150., 150.]],
        ),
        (
            "a cell with columns",
            "STATED;{*TR;{TD;height:100%;column-count:2{height:100%;overflow:auto\
             {height:500px}}}}",
            &[[0., 300.]],
        ),
        (
            "a spanner",
            "STATED;{*TR;{TD;height:100%;column-count:2{column-span:all;height:100%;overflow:auto\
             {height:500px}}}}",
            &[[0., 300.]],
        ),
    ]);
}

#[test]
fn boxes_that_are_auto_while_the_cell_is_measured() {
    check_rows(&[
        (
            "a child that clips and does not scroll",
            "STATED;{*TR;{TD;height:50%{height:200%;overflow:hidden{height:500px}}}}{*TR;{TD;{T}}}",
            &[[0., 500.], [500., 20.]],
        ),
        (
            "a scroll container in a child without a height",
            "STATED;{*TR;{TD;height:100%{{height:100%;overflow:auto{height:500px}}}}}",
            &[[0., 500.]],
        ),
    ]);
}

#[test]
fn rest_is_shared_in_equal_parts() {
    check_in_each_table("{*TR;{TD;{T}}}{*TR;{TD;{T2}}}", &[[0., 140.], [140., 160.]]);
}

#[test]
fn rest_goes_to_auto_rows() {
    check_rows(&[(
        "one of three rows has a stated height",
        "STATED;{*TR;{TD;height:100px{T}}}{*TR;{TD;{T}}}{*TR;{TD;{T2}}}",
        &[[0., 100.], [100., 90.], [190., 110.]],
    )]);
}

#[test]
fn rest_goes_to_all_rows() {
    check_rows(&[(
        "each row has a stated height",
        "STATED;{*TR;{TD;height:50px{T}}}{*TR;{TD;height:100px{T}}}",
        &[[0., 125.], [125., 175.]],
    )]);
}

#[test]
fn rest_after_a_row_span() {
    check_rows(&[
        (
            "content that needs more than its rows",
            "STATED;{*TR;{SPAN2;TD;{T}{T}{T}{T}{T}}{TD;{T}}}{*TR;{TD;{T2}}}",
            &[[0., 140.], [140., 160.]],
        ),
        (
            // 75, 75 and 20 with the percentage. No cell of one row has a stated height, so
            // the rest, 130, goes to all three.
            "a percentage",
            "STATED;{*TR;{SPAN2;TD;height:50%{T}}{TD;{T}}}{*TR;{TD;{T}}}{*TR;{TD;{T}}}",
            &[[0., 118.33], [118.33, 118.33], [236.67, 63.33]],
        ),
    ]);
}

#[test]
fn empty_row_gets_a_part() {
    check_rows(&[(
        "a row without a cell between two others",
        "STATED;{*TR;{TD;{T}}}{*TR;}{*TR;{TD;{T}}}",
        &[[0., 106.67], [106.67, 86.67], [193.33, 106.67]],
    )]);
}

#[test]
fn spacing_is_not_shared() {
    check_rows(&[
        (
            "rows without a stated height",
            "*STATED;border-spacing:10px{*TR;{TD;{T}}}{*TR;{TD;{T2}}}",
            &[[0., 300.], [10., 125.], [145., 145.]],
        ),
        (
            "percentages",
            "*STATED;border-spacing:10px{*TR;{TD;height:75%{T}}}{*TR;{TD;height:25%{T}}}",
            &[[0., 300.], [10., 201.35], [221.35, 68.65]],
        ),
    ]);
}

#[test]
fn row_group_height_is_ignored() {
    check_rows(&[(
        "a length",
        "STATED;{TBODY;height:200px{*TR;{TD;{T}}}{*TR;{TD;{T2}}}}",
        &[[0., 140.], [140., 160.]],
    )]);
}

/// The rows of a vertical table lie side by side.
#[test]
fn rest_in_a_vertical_table() {
    check(
        &[(
            "rows 20px and 40px wide",
            "TABLE;writing-mode:vertical-rl;width:300px;height:100px\
             {*TR;{TD;{width:20px}}}{*TR;{TD;{width:40px}}}",
            &[[140.], [160.]],
        )],
        |boxes| boxes.iter().map(|rect| [rect.size.width]).collect(),
    );
}

#[test]
fn stated_row_height() {
    check_rows(&[(
        "a table without a height",
        "TABLE;width:100px{*TR;height:100px{TD;{T}}}",
        &[[0., 100.]],
    )]);
}

#[test]
fn stated_row_height_keeps_its_row() {
    check_rows(&[
        (
            "a length above a line",
            "STATED;{*TR;height:100px{TD;{T}}}{*TR;{TD;{T}}}",
            &[[0., 100.], [100., 200.]],
        ),
        (
            "a length above a line of twice the height",
            "STATED;{*TR;height:100px{TD;{T}}}{*TR;{TD;{T2}}}",
            &[[0., 100.], [100., 200.]],
        ),
        (
            "a percentage",
            "STATED;{*TR;height:50%{TD;{T}}}{*TR;{TD;{T}}}",
            &[[0., 150.], [150., 150.]],
        ),
    ]);
}

#[test]
fn row_span_over_a_stated_row() {
    check_rows(&[(
        "the span lacks 20px",
        "TABLE;width:100px{*TR;height:60px{SPAN2;TD;{T}{T}{T}{T}{T}}{TD;{T}}}{*TR;{TD;{T}}}",
        &[[0., 70.], [70., 30.]],
    )]);
}

/// A row group with a percentage is raised as a cell that spans its rows.
#[test]
fn row_group_percentage() {
    check_rows(&[
        (
            "a group of one row",
            "STATED;{TBODY;height:75%{*TR;{TD;{T}}}}{TBODY;{*TR;{TD;{T}}}}",
            &[[0., 225.], [225., 75.]],
        ),
        (
            "a group of two rows",
            "STATED;{TBODY;height:75%{*TR;{TD;{T}}}{*TR;{TD;{T2}}}}{TBODY;{*TR;{TD;{T}}}}",
            &[[0., 102.5], [102.5, 122.5], [225., 75.]],
        ),
    ]);
}

/// CSS 2 §17.4: the caption is outside the box that the height of the table is for. A height
/// that the parent gives is that of the box around both.
#[test]
fn caption_is_beside_the_height_of_the_table() {
    check_rows(&[
        (
            "above a row that fills the table",
            "*STATED;{*CAPTION}{*TR;{TD;height:100%}}",
            &[[0., 340.], [0., 40.], [40., 300.]],
        ),
        (
            "below a row that fills the table",
            "*STATED;{*caption-side:bottom;CAPTION}{*TR;{TD;height:100%}}",
            &[[0., 340.], [300., 40.], [0., 300.]],
        ),
        (
            "above rows higher than the table",
            "*STATED;{*CAPTION}{*TR;{TD;height:400px}}",
            &[[0., 440.], [0., 40.], [40., 400.]],
        ),
        (
            "in a table that its parent raised",
            "*RAISED;TABLE;{*CAPTION}{*TR;{TD;{T}}}{*TR;{TD;{T}}}",
            &[[0., 300.], [0., 40.], [40., 130.], [170., 130.]],
        ),
        (
            "in a table without rows",
            "*STATED;{*CAPTION}",
            &[[0., 340.], [0., 40.]],
        ),
        (
            "in a table with a minimum and no rows",
            "*TABLE;width:100px;min-height:100px{*CAPTION}",
            &[[0., 140.], [0., 40.]],
        ),
    ]);
}

/// The content still sizes a collapsed row: `#11-table-visibility-collapse-tracks`.
#[test]
fn collapsed_row_takes_no_height_of_its_own() {
    check_rows(&[
        (
            "a length",
            "TABLE;width:100px{*TR;visibility:collapse;height:100px{TD;}}{*TR;{TD;{T}}}",
            &[[0., 0.], [0., 20.]],
        ),
        (
            "the rest beside an auto row",
            "STATED;{*TR;visibility:collapse{TD;}}{*TR;{TD;{T}}}",
            &[[0., 0.], [0., 300.]],
        ),
        (
            "the rest beside a stated row",
            "STATED;{*TR;visibility:collapse{TD;}}{*TR;height:100px{TD;{T}}}",
            &[[0., 0.], [0., 300.]],
        ),
        (
            "a percentage beside rows that exceed the table",
            "STATED;{*TR;visibility:collapse;height:50%{TD;}}\
             {*TR;{TD;height:75%{T}}}{*TR;{TD;height:50%{T}}}",
            &[[0., 0.], [0., 179.10], [179.10, 120.90]],
        ),
        (
            "content",
            "STATED;{*TR;visibility:collapse{TD;{T}}}{*TR;{TD;{T}}}",
            &[[0., 20.], [20., 280.]],
        ),
    ]);
}

#[test]
fn percentages_whose_sum_is_beyond_f32() {
    check_rows(&[(
        "two rows of the same percentage",
        "STATED;{*TR;height:1e38%{TD;}}{*TR;height:1e38%{TD;}}",
        &[[0., 150.], [150., 150.]],
    )]);
}
