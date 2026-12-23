//! Table fixup from markup to boxes: an auto-width table is measured on the boxes fixup
//! makes (CSS Tables 3 §2.2.1: fixup is part of box generation), so its first layout
//! gives what every later layout of the unchanged page gives.

use super::{build_pipeline_interactive, re_render, PipelineResult};

/// Each cell holds one fixed-width block, so a cell's min- and max-content are equal and
/// the table's width is their sum. (An explicit cell width would hide a measure taken
/// before fixup.)
const CSS: &str = "* { font-family: Arial, Liberation Sans, DejaVu Sans, Noto Sans } \
    body { margin: 0 } \
    #t { display: inline-table; border-spacing: 0 } \
    .cell { display: table-cell; padding: 0 } \
    .w30 { width: 30px; height: 10px } \
    .w70 { width: 70px; height: 10px }";

fn table_width(p: &PipelineResult) -> f32 {
    let table = p.dom.find_by_id(p.document, "t").expect("missing #t");
    p.dom
        .screen_geometry()
        .expect("a completed layout")
        .union_border_boxes(table)
        .expect("a box for #t")
        .size
        .width
}

#[test]
fn inline_table_of_direct_cells_is_as_wide_as_its_cells_in_the_first_layout() {
    let mut p = build_pipeline_interactive(
        "<div id='t'><div class='cell'><div class='w30'></div></div>\
         <div class='cell'><div class='w70'></div></div></div>",
        CSS,
    );
    let first = table_width(&p);
    re_render(&mut p);
    assert_eq!([first, table_width(&p)], [100.0, 100.0]);
}
