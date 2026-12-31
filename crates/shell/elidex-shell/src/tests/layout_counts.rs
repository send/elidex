//! Counts of one layout pass on nested pages, printed. For measurement.

use crate::build_pipeline_interactive;
use crate::screen::check::check_off;
use std::fmt::Write as _;

fn nested(open: &str, close: &str, depth: usize) -> String {
    let mut html = String::new();
    for level in 0..depth {
        html.push_str(open);
        let _ = write!(html, "<p>words of level {level}</p>");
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

#[test]
fn effects_are_said() {
    let _off = check_off();
    let css = "@keyframes fade { from { opacity: 0 } to { opacity: 1 } }
        @keyframes grow { from { width: 10px } to { width: 90px } }
        p { animation: fade 1ms forwards }
        i { animation: grow 5s infinite }
        b { animation: fade 5s infinite paused }
        u { animation: fade 5s 1000s }";
    let html = "<p>held</p><i>runs</i><b>paused</b><u>waits</u>";
    let mut result = build_pipeline_interactive(html, css);
    let begun = std::time::Instant::now();
    for step in 1..5 {
        eprintln!("FRAME {step}");
        let _ = result.advance_animation_frame(begun + std::time::Duration::from_millis(step * 50));
        crate::re_render(&mut result);
    }
}

#[test]
fn turned_tables_are_said() {
    let _off = check_off();
    let table = |inner: &str| format!("<table><tr><td>{inner}</td></tr></table>");
    let turned = |inner: &str| format!("<div style='writing-mode:vertical-rl'>{inner}</div>");
    for (name, html) in [
        ("plain", table("x")),
        ("nested", table(&table("x"))),
        ("nested over a turn", table(&turned(&table("x")))),
        ("turn outside", turned(&table(&table("x")))),
    ] {
        eprintln!("TURN {name}");
        let _ = build_pipeline_interactive(&html, "");
    }
}

#[test]
fn blocks_in_inlines_are_said() {
    let _off = check_off();
    for (said, html) in [
        ("0 and 0", "<p>a<b>b</b></p><div><p>x</p></div>"),
        ("1 and 1", "<a><div>x</div></a>"),
        ("2 and 2", "<a>x<b><div>x</div></b><p>x</p></a>"),
        ("0 and 0", "<a><div style='float:left'>x</div></a>"),
        (
            "0 and 0",
            "<a><span style='display:inline-block'><div>x</div></span></a>",
        ),
        (
            "0 and 0",
            "<div style='display:flex'><a><div>x</div></a></div>",
        ),
        (
            "1 and 1",
            "<div style='display:flex'><a><b><div>x</div></b></a></div>",
        ),
        (
            "0 and 0",
            "<div style='display:none'><a><div>x</div></a></div>",
        ),
    ] {
        eprintln!("INLINE {said}");
        let _ = build_pipeline_interactive(html, "");
    }
}

#[test]
fn positioned_inlines_and_text_in_columns_are_said() {
    let _off = check_off();
    for (said, html) in [
        ("1 static, 1 block", "<a><div>x</div></a>"),
        (
            "1 positioned, 1 block",
            "<a style='position:relative'><div>x</div></a>",
        ),
        (
            "1 and 1, 1 block in a positioned one",
            "<a style='position:relative'><b><div>x</div></b></a>",
        ),
        (
            "1 box, 1 text, 5",
            "<div style='columns:2'>a bcde <p>x</p> </div>",
        ),
        (
            "1 box, 2 texts, 2",
            "<div style='column-width:90px'>a<i>x</i>b</div>",
        ),
        ("0", "<div style='columns:2'> <p>x</p></div>"),
    ] {
        eprintln!("SPLIT {said}");
        let _ = build_pipeline_interactive(html, "");
    }
}

#[test]
fn inline_after_a_positioned_block_is_said() {
    let _off = check_off();
    let around = |middle: &str| format!("<div>ab {middle} <b>cd</b> e</div>");
    let relative = "<p style='position:relative'>x</p>";
    for (said, html) in [
        ("1 with 3", around(relative)),
        ("1 with 3", around("<p style='position:sticky'>x</p>")),
        ("0", around("<p>x</p>")),
        ("0", around("<p style='position:absolute'>x</p>")),
        ("0", format!("<div> {relative} after</div>")),
        ("0", format!("<div>before {relative} </div>")),
        (
            "1 with 0",
            format!("<div>a{relative}<span style='display:inline-block'></span></div>"),
        ),
        ("0", format!("<div>a{relative}<span></span></div>")),
        (
            "0",
            format!("<div style='display:none'><div>a{relative}b</div></div>"),
        ),
    ] {
        eprintln!("AFTER {said}");
        let _ = build_pipeline_interactive(&html, "");
    }
}

#[test]
fn generated_text_in_an_empty_element_is_said() {
    let _off = check_off();
    let css = "i::before { content: 'ab'; position: relative } b::after { content: 'c'; position: absolute }
        u::before { content: 'def'; position: fixed } s::before { content: 'g'; position: sticky }
        em::before { content: 'h' } q::before { content: ''; position: relative }
        p::after { content: 'jk' }";
    for (said, html) in [
        ("relative 1 (2)", "<i></i>"),
        ("absolute 1 (1)", "<b></b>"),
        ("fixed 1 (3)", "<u></u>"),
        ("sticky 1 (1)", "<s></s>"),
        ("0", "<em></em><q></q>"),
        (
            "relative 1 (2)",
            "<i><span style='display:none'>x</span></i>",
        ),
        ("white space, relative 1 (2)", "<i> </i>"),
        ("0", "<i>x</i><i><span></span></i>"),
        ("0", "<div style='display:none'><i></i></div>"),
        (
            "AFTER 1 with 2",
            "<p>a<span style='display:block;position:relative'>x</span></p>",
        ),
    ] {
        eprintln!("EMPTY {said}");
        let _ = build_pipeline_interactive(html, css);
    }
}

#[test]
fn generated_text_is_said_by_its_box() {
    let _off = check_off();
    for (said, style) in [
        ("inline 1 (2)", ""),
        ("inline 1 (2)", "position: relative"),
        ("inline-block 1 (2)", "display: inline-block"),
        ("inline-block 1 (2)", "display: inline-flex"),
        ("block 1 (2)", "display: block"),
        ("block 1 (2)", "display: flex"),
        ("float 1 (2)", "float: left"),
        ("absolute 1 (2)", "position: absolute; float: left"),
        ("absolute 1 (2)", "position: fixed"),
        ("0", "display: none"),
    ] {
        eprintln!("BOX {said}");
        let css = format!("p::after {{ content: 'a b'; {style} }}");
        let _ = build_pipeline_interactive("<p>text</p>", &css);
    }
}

#[test]
fn little_room_beside_a_float_is_said() {
    let _off = check_off();
    let page = |float: &str, style: &str, tag: &str| {
        format!(
            "<div style='width:200px'><div style='float:left;height:10px;{float}'></div>\
             <{tag} style='{style}'><i style='display:inline-block;width:100px'></i></{tag}></div>"
        )
    };
    for (said, html) in [
        ("1 1 0 0", page("width:150px", "overflow:hidden", "div")),
        (
            "1 1 0 0",
            page("width:150px;float:right", "overflow:hidden", "div"),
        ),
        ("1 1 0 0", page("width:150px", "display:flex", "div")),
        (
            "1 1 0 0",
            page("width:95px", "overflow:hidden;padding:0 5px", "div"),
        ),
        ("1 0 0 0", page("width:95px", "overflow:hidden", "div")),
        ("1 0 1 0", page("width:200px", "overflow:hidden", "div")),
        (
            "0 0 0 1",
            page("width:150px", "overflow:hidden;width:120px", "div"),
        ),
        ("0 0 0 0", page("width:150px", "", "div")),
        (
            "0 0 0 0",
            page("width:150px", "overflow:hidden;clear:both", "div"),
        ),
        (
            "0 0 0 0",
            page("width:150px", "overflow:hidden;position:absolute", "div"),
        ),
        (
            "0 0 0 0",
            page("width:150px", "overflow:hidden;display:none", "div"),
        ),
        (
            "0 0 0 0",
            format!(
                "<div style='display:flex'>{}</div>",
                "<p style='float:left;width:150px'>a</p><p style='overflow:hidden'>b</p>"
            ),
        ),
        (
            "1 1 0 0",
            format!(
                "<section>{}</section>",
                page("width:150px", "overflow:hidden", "div")
            ),
        ),
    ] {
        eprintln!("ROOM {said}");
        let _ = build_pipeline_interactive(&html, "");
    }
}
