//! The lines about the boxes of a page. For measurement.

use std::time::{Duration, Instant};

use crate::build_pipeline_interactive;
use crate::screen::boxes_said::{due, lines};
use crate::screen::check::check_off;
use crate::screen::Screen;

const PAGE: &str = "<!doctype html><head><style>
    body { margin: 0 }
    .zqbar { position: sticky; top: 0; height: 275px; background: #111; color: #eee }
    .zqveil { visibility: hidden }
    .zqodd { color: zqnocolor; zoom: 2; display: block }
    .zqodd:has(b) { color: red; width: 1px }
    @container (min-width: 1px) { .zqodd { color: blue } }
    .zqflex { display: flex }
    .zqgrid { display: grid }
    @keyframes zqslide { from { transform: translateX(0) } to { transform: translateX(10px) } }
    .zqclip { overflow: hidden }
    .zqmove { animation: zqslide 100s infinite }
    .zqmove::before { content: 'secretsix' }
    .zqabs { position: absolute }
    </style><style media=\"print\">* { color: black !important }</style></head>
    <body><header class=\"zqbar\"><div class=\"zqveil\">secretone</div>
    <div class=\"zqodd\">secrettwo<b>secretthree</b></div>
    <zq-thing style=\"display:none\"><i>secretfour</i></zq-thing></header>
    <div class=\"zqflex\"><div class=\"zqgrid\"><div class=\"zqflex\"><p>secretfive</p></div></div></div>
    <div class=\"zqclip\"><div class=\"zqmove\"><div class=\"zqabs\">secretseven</div></div></div>
    </body>";

#[test]
fn lines_about_boxes_are_said() {
    let _off = check_off();
    let mut result = build_pipeline_interactive(PAGE, "");
    let begun = Instant::now();
    for step in 1..4 {
        let _ = result.advance_animation_frame(begun + Duration::from_millis(step * 50));
        crate::re_render(&mut result);
    }
    let screen = Screen::from(&result);
    let said = lines(&mut result.dom, &screen);
    let all = said.join("\n");
    eprintln!("{all}");
    for part in [
        "top box: header Block Sticky, X 0 Y 0 W ",
        " H 275, background dark, 5 elements inside",
        "inside: depth 1 div Block Static, ",
        "visibility Hidden, opacity 1, background none, text dark",
        "; lost: color, zoom; lost rules: :has(){color, width}, @container{color}",
        "inside: depth 1 custom None Static, no box",
        "colour if every sheet applied: ",
        "sheet 2 of 2, link media print, in @media none, important yes, selector universal",
        "sheet 1 of 2, link media none, in @media none, important no, selector class",
        "(1 of them in a rule dropped whole, by kind :has() 1, @container 1)",
        "deepest: ",
        "Block>Flex>Grid>Flex>Block",
        "nesting: most flex 2, grid 1, table 0, block ",
        "moving: div Block Static, X 0 Y ",
        ", 1 child elements (1 descendants), text own no inside yes, before yes after no, \
         ancestor clips: div hidden/hidden and 1 such ancestors, \
         inside: 0 fixed 1 absolute 0 sticky",
    ] {
        assert!(all.contains(part), "{part}");
    }
    assert!(
        !all.contains("depth 2 i "),
        "inside a box that is not there"
    );
    for hidden in ["secret", "zq"] {
        assert!(!all.contains(hidden), "{hidden}");
    }
}

#[test]
fn lines_about_boxes_are_due_for_large_pages_only() {
    let now = Instant::now();
    assert!(!due(300, (0, None), now));
    assert!(due(301, (0, None), now));
    assert!(!due(301, (6, None), now));
    assert!(!due(301, (1, Some(now)), now + Duration::from_secs(4)));
    assert!(due(301, (1, Some(now)), now + Duration::from_secs(5)));
}
