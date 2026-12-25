//! How often `repeat(auto-fill | auto-fit, …)` repeats (CSS Grid 2 §7.2.3.2): the largest number
//! that fits a definite size or maximum, else the smallest that fulfils a definite minimum, else 1.
//!
//! The pages have the form of known_height.rs. `*grid-column:-2` is an item in the last explicit
//! column, so its place shows the number.

use super::known_height::{boxes, check};

/// `[x, width]` of each shown box.
#[track_caller]
fn check_inline(cases: &[(&str, &str, &[[f32; 2]])]) {
    check(cases, |boxes| {
        boxes
            .iter()
            .map(|rect| [rect.origin.x, rect.size.width])
            .collect()
    });
}

/// `[y, height]` of each shown box.
#[track_caller]
fn check_block(cases: &[(&str, &str, &[[f32; 2]])]) {
    check(cases, |boxes| {
        boxes
            .iter()
            .map(|rect| [rect.origin.y, rect.size.height])
            .collect()
    });
}

/// One form of the table: the sizes of the grid on the axis, and what comes out.
struct Form {
    /// The size properties; `SIZE` stands for `width` or `height`.
    sizes: &'static str,
    /// `auto-fill`: where the last explicit track starts, and the size of the grid.
    last_track: f32,
    fill: f32,
    /// `auto-fit` with two items: where the second column starts, and the width and the height.
    second_column: f32,
    fit_width: f32,
    fit_height: f32,
}

/// docs/plans/2026-12-flex-baselines.md §7.1: n tracks take 30n − 10.
const FORMS: [Form; 5] = [
    Form {
        sizes: "SIZE:100px",
        last_track: 60.,
        fill: 100.,
        second_column: 30.,
        fit_width: 100.,
        fit_height: 100.,
    },
    Form {
        sizes: "max-SIZE:100px",
        last_track: 60.,
        fill: 80.,
        second_column: 30.,
        fit_width: 50.,
        fit_height: 50.,
    },
    Form {
        sizes: "min-SIZE:100px",
        last_track: 90.,
        fill: 110.,
        second_column: 30.,
        fit_width: 100.,
        fit_height: 100.,
    },
    // The second item is in the next row: at x 0, and in an implicit row for the rows.
    Form {
        sizes: "",
        last_track: 0.,
        fill: 20.,
        second_column: 0.,
        fit_width: 20.,
        fit_height: 50.,
    },
    // The minimum wins (CSS 2 §10.4, §10.7).
    Form {
        sizes: "min-SIZE:160px;max-SIZE:100px",
        last_track: 120.,
        fill: 160.,
        second_column: 30.,
        fit_width: 160.,
        fit_height: 160.,
    },
];

/// `(page, boxes)` for each form and mode, on the axis of `size` and `track`.
fn pages(size: &str, track: &str) -> Vec<(String, Vec<[f32; 2]>)> {
    let columns = track == "column";
    let grid = if columns { "inline-grid" } else { "grid" };
    let mut pages = Vec::new();
    for form in &FORMS {
        let sizes = form.sizes.replace("SIZE", size);
        let page = |mode, items| {
            format!(
                "*display:{grid};{track}-gap:10px;\
                 grid-template-{track}s:repeat({mode},20px);{sizes}{items}"
            )
        };
        let last = format!("{{*grid-{track}:-2}}");
        pages.push((
            page("auto-fill", last.as_str()),
            vec![[0., form.fill], [form.last_track, 20.]],
        ));
        let (fit, second) = if columns {
            (form.fit_width, form.second_column)
        } else {
            (form.fit_height, 30.)
        };
        pages.push((
            page("auto-fit", "{*20}{*20}"),
            vec![[0., fit], [0., 20.], [second, 20.]],
        ));
    }
    pages
}

/// The pages as `check` takes them.
fn cases(pages: &[(String, Vec<[f32; 2]>)]) -> Vec<(&str, &str, &[[f32; 2]])> {
    pages
        .iter()
        .map(|(page, want)| ("a form", page.as_str(), want.as_slice()))
        .collect()
}

#[test]
fn auto_repeat_forms_of_columns() {
    check_inline(&cases(&pages("width", "column")));
}

#[test]
fn auto_repeat_forms_of_rows() {
    check_block(&cases(&pages("height", "row")));
}

/// The width that a box takes from its content is no size that the columns have to fit.
#[test]
fn the_shrunk_width_is_not_a_stated_size() {
    check_inline(&[
        (
            "no limits, a wide implicit column",
            "*display:inline-grid;column-gap:10px;grid-auto-columns:100px;\
             grid-template-columns:repeat(auto-fill,20px){*grid-column:2}",
            &[[0., 130.], [30., 100.]],
        ),
        // Two columns count 110 with their maximum. The minimum makes the grid 100 wide, and
        // two columns of 50 do not fit that. By §12.6 each column would be 45 wide
        // (#11-grid-maximize-tracks-takes-the-growth-limit).
        (
            "a minimum above the width of the container",
            "width:70px{*display:inline-grid;column-gap:10px;min-width:100px;\
             grid-template-columns:repeat(auto-fill,minmax(20px,50px)){*grid-column:-2}}",
            &[[0., 100.], [60., 50.]],
        ),
    ]);
}

/// The width 99.9 is made from three columns, and has to give three again.
#[test]
fn a_width_made_from_the_columns_gives_their_number_again() {
    check_inline(&[(
        "a grid item that is not stretched, with a maximum",
        "display:grid{*justify-self:start;display:grid;max-width:100px;\
         grid-template-columns:repeat(auto-fill,33.3px){*grid-column:-2}}",
        &[[0., 99.9], [66.6, 33.3]],
    )]);
}

/// The width of a positioned box is measured from its children only, without the tracks
/// (#11-intrinsic-contribution-producer): 0 here, so one column. The specification has 99.9 and
/// three columns.
#[test]
fn a_positioned_grid_is_measured_without_its_columns() {
    check_inline(&[(
        "a maximum",
        "*position:absolute;display:grid;max-width:100px;\
         grid-template-columns:repeat(auto-fill,33.3px){*grid-column:-2}",
        &[[0., 0.], [0., 33.3]],
    )]);
}

/// For the count a track is at least 1px (§7.2.3.2, the suggested floor), so there are 100. An
/// implicit track would be 30px wide.
#[test]
fn a_track_of_size_zero_counts_as_one_pixel() {
    check_inline(&[
        (
            "a minimum",
            "*display:inline-grid;min-width:100px;grid-auto-columns:30px;\
             grid-template-columns:repeat(auto-fill,0px){*grid-column:101}",
            &[[0., 100.], [0., 30.]],
        ),
        (
            "a maximum",
            "*display:inline-grid;max-width:100px;grid-auto-columns:30px;\
             grid-template-columns:repeat(auto-fill,0px){*grid-column:101}",
            &[[0., 30.], [0., 30.]],
        ),
    ]);
}

/// While the width is found a percentage gap is 0 (CSS Gaps 1 §2.3), so five columns fit and the
/// grid is 100 wide. In that width the gap is 10, and three columns fit.
#[test]
fn a_percentage_gap_counts_as_zero_only_while_the_width_is_found() {
    check_inline(&[(
        "a maximum",
        "*display:inline-grid;column-gap:10%;max-width:100px;\
         grid-template-columns:repeat(auto-fill,20px){*grid-column:-2}",
        &[[0., 100.], [60., 20.]],
    )]);
}

/// A percentage has no definite size to resolve against where only a minimum or a maximum limits
/// the height, so neither function of the second track is definite: one repetition, two rows.
#[test]
fn a_percentage_of_an_automatic_height_does_not_count() {
    const ROWS: &str = "grid-template-rows:repeat(auto-fill,35px minmax(10%,1fr)){*grid-row:-2}";
    let [minimum, maximum, definite] = ["min-height", "max-height", "height"]
        .map(|limit| format!("display:grid;{limit}:100px;{ROWS}"));
    check_block(&[
        ("a minimum", minimum.as_str(), &[[35., 65.]]),
        ("a maximum", maximum.as_str(), &[[35., 3.5]]),
        ("a height", definite.as_str(), &[[85., 15.]]),
    ]);
}

/// The second repetition would need 102px, because a track counts as at least 1px.
#[test]
fn a_track_below_the_floor_counts_as_the_floor() {
    check_inline(&[(
        "0.9px",
        "display:grid;width:101.8px;column-gap:100px;\
         grid-template-columns:repeat(auto-fill,0.9px){*grid-column:-2}",
        &[[0., 0.9]],
    )]);
}

/// The box around the grid is as wide as the tracks with the padding and border of the grid. The
/// grid fills that box: it takes its padding and border off and counts again. The number is the one
/// that the minimum width asked for.
#[test]
fn the_number_survives_the_way_through_the_outer_width() {
    let cases = [
        (33.3, 3.7, 10.1, 1.3, 30_u16),
        (33.3, 3.7, 10.1, 1.3, 100),
        (33.3, 3.7, 10.1, 1.3, 500),
        (20.1, 0., 10.1, 0., 50),
        (1.1, 0., 10.1, 0., 100),
        (17.7, 0., 10.1, 0., 115),
    ];
    let sources = cases.map(|(track, gap, padding, border, n)| {
        let min = f32::from(n) * (track + gap) - gap - track / 2.;
        format!(
            "width:20000px{{display:inline-block{{*display:grid;padding:0 {padding}px;\
             border:{border}px solid;column-gap:{gap}px;min-width:{min}px;\
             grid-template-columns:repeat(auto-fill,{track}px){{*grid-column:-2}}}}}}"
        )
    });
    let mut wrong = Vec::new();
    for ((track, gap, padding, border, n), source) in cases.into_iter().zip(&sources) {
        let boxes = boxes(source);
        let last_track = boxes[1].origin.x - padding - border;
        let number = (last_track / (track + gap)).round() + 1.;
        if (number - f32::from(n)).abs() > 0.5 {
            wrong.push((track, n, number, boxes[0].size.width));
        }
    }
    assert!(wrong.is_empty(), "track, wanted, got, width: {wrong:?}");
}

/// The row gap is a percentage of the height, which is definite also while the width is found: one
/// row of 20px and a gap of 100px, so the two items are beside each other.
#[test]
fn a_percentage_row_gap_counts_while_the_width_is_found() {
    check_inline(&[(
        "a stated height",
        "*display:inline-grid;height:100px;grid-auto-flow:column;row-gap:100%;\
         grid-template-rows:repeat(auto-fill,20px){width:30px;height:20px}{*width:30px;height:20px}",
        &[[0., 60.], [30., 30.]],
    )]);
}

/// A percentage limit on the width is cyclic while the width is found, so one column decides it.
/// The limit then applies to that width, and the columns are those that fit it. The specification
/// has 200px and seven columns also for the maximum: `#11-grid-auto-repeat-counts-a-fitted-width`.
#[test]
fn a_percentage_limit_applies_to_the_fitted_width_first() {
    let page = |limit| {
        format!(
            "width:400px{{*display:inline-grid;column-gap:10px;{limit}-width:50%;\
             grid-template-columns:repeat(auto-fill,20px){{*grid-column:-2}}}}"
        )
    };
    let [maximum, minimum] = ["max", "min"].map(page);
    check_inline(&[
        ("a maximum", maximum.as_str(), &[[0., 20.], [0., 20.]]),
        ("a minimum", minimum.as_str(), &[[0., 200.], [180., 20.]]),
    ]);
}

/// The limits are those of the content box: 100px here.
#[test]
fn padding_is_taken_off_a_border_box_limit() {
    check_inline(&[(
        "a maximum",
        "*display:inline-grid;box-sizing:border-box;padding:0 10px;column-gap:10px;\
         max-width:120px;grid-template-columns:repeat(auto-fill,20px){*grid-column:-2}",
        &[[0., 100.], [70., 20.]],
    )]);
}

/// Six items, 30px wide, fill columns of five rows.
#[test]
fn the_number_of_rows_decides_the_width_of_a_column_flow() {
    const GRID: &str = "display:inline-grid;grid-auto-flow:column;\
                        grid-template-rows:repeat(auto-fill,20px)";
    const ITEM: &str = "{width:30px;height:20px}";
    let items = ITEM.repeat(5) + "{*width:30px;height:20px}";
    let length = format!("*{GRID};max-height:100px{items}");
    let percentage = format!("height:200px{{*{GRID};max-height:50%{items}}}");
    let want: &[_] = &[[0., 60.], [30., 30.]];
    check_inline(&[
        ("a length", length.as_str(), want),
        (
            "a percentage of a definite height",
            percentage.as_str(),
            want,
        ),
    ]);
}

/// The columns of a vertical grid follow its height.
#[test]
fn columns_of_a_vertical_grid_are_counted_by_its_height() {
    check(
        &[(
            "a minimum",
            "*display:inline-grid;writing-mode:vertical-rl;column-gap:10px;min-height:100px;\
             grid-template-columns:repeat(auto-fill,20px)",
            &[[110.]],
        )],
        |boxes| boxes.iter().map(|rect| [rect.size.height]).collect(),
    );
}

/// Row 57 of the plan: an item of a column that is at least 300px high. Its content is measured
/// without its limits, which still decide the number of rows there.
#[test]
fn repetitions_in_a_flexed_grid() {
    const GROWN: &str = "GROWN;GRID;repeat(auto-fill,20px)";
    let page = |limit| format!("{GROWN}{limit}{{*grid-row:-2}}");
    let [fulfilled, grown, cut, free] = [
        ";min-height:310px",
        ";min-height:100px",
        ";max-height:300px",
        "",
    ]
    .map(page);
    let fifteen: &[_] = &[[280., 20.]];
    check_block(&[
        (
            "sixteen rows fulfil the minimum",
            fulfilled.as_str(),
            &[[300., 20.]],
        ),
        ("a minimum, grown", grown.as_str(), fifteen),
        ("a maximum, grown", cut.as_str(), fifteen),
        ("no limits, grown", free.as_str(), fifteen),
    ]);
}
