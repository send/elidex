//! Counts of one layout pass on nested pages, printed. For measurement.

use crate::build_pipeline_interactive;
use crate::screen::check::check_off;

fn nested(open: &str, close: &str, depth: usize) -> String {
    let mut html = String::new();
    for level in 0..depth {
        html.push_str(open);
        html.push_str(&format!("<p>words of level {level}</p>"));
    }
    html.push_str("<p>the innermost words</p>");
    html.push_str(&close.repeat(depth));
    html
}

#[test]
fn counts_on_nested_boxes() {
    let _off = check_off();
    let rows = [
        (
            "grid of two fr",
            "<div style='display:grid;grid-template-columns:1fr 1fr'>",
            "</div>",
        ),
        (
            "inline-block",
            "<div style='display:inline-block'>",
            "</div>",
        ),
        ("float", "<div style='float:left'>", "</div>"),
        ("absolute", "<div style='position:absolute'>", "</div>"),
        ("overflow hidden", "<div style='overflow:hidden'>", "</div>"),
        ("table", "<table><tr><td>", "</td></tr></table>"),
    ];
    for (name, open, close) in rows {
        for depth in [2, 4, 6] {
            eprintln!("CASE {name} {depth}");
            let _ = build_pipeline_interactive(&nested(open, close, depth), "");
        }
    }
}
