//! The order of the updates of one turn, which documents they reach, and the observers.

use elidex_plugin::CssColor;

use super::super::navigation::{handle_navigate, HistoryCursorOp};
use super::super::picture_tests::{changes_of, id_of, references};
use super::super::test_support::{entity, eval, sent, serve_page, take_updates, url};
use super::{assert_log, child, has_pixel, has_rect, log, page, turn};

/// A page with a frame that holds a box.
const ONE_FRAME: &str = "<div id=p></div>
    <iframe id=f srcdoc='<div id=c style=\"height:20px;background:red\"></div>'></iframe>";

/// A timer that paints the box of the document lime, or gives the page's box a size.
fn repaint(id: &str) -> String {
    format!(
        "setTimeout(() => document.getElementById('{id}')
             .setAttribute('style', 'height:20px;background:lime'), 0)"
    )
}

/// T1: a timer in the frame changes the frame.
#[test]
fn a_timer_of_a_frame_updates_the_frame_alone() {
    let (mut state, browser) = page(ONE_FRAME);
    eval(child(&mut state, "f"), &repaint("c"));
    turn(&mut state);

    assert_eq!(take_updates(&mut state), (0, 1));
    let updates = sent(&browser);
    assert_eq!(updates.len(), 1, "{updates:?}");
    assert!(updates[0].page.is_none(), "{updates:?}");
}

/// Observe the box `#{id}` of a document, and log `item` when its size changes.
fn log_resizes(id: &str, item: &str) -> String {
    let log = log(item);
    format!("new ResizeObserver(() => {{ {log} }}).observe(document.getElementById('{id}'));")
}

/// T2: the page and the frame change in one turn.
#[test]
fn one_turn_updates_the_page_and_then_the_frame_in_one_message() {
    let (mut state, browser) = page(ONE_FRAME);
    eval(&mut state.pipeline, &log_resizes("p", "page"));
    eval(child(&mut state, "f"), &log_resizes("c", "frame"));
    super::settle(&mut state, &browser);
    eval(&mut state.pipeline, "localStorage.setItem('log', '')");
    eval(&mut state.pipeline, &repaint("p"));
    let resize = repaint("c").replace("height:20px", "height:30px");
    eval(child(&mut state, "f"), &resize);
    take_updates(&mut state);
    turn(&mut state);

    assert_eq!(take_updates(&mut state), (1, 1));
    let updates = sent(&browser);
    assert_eq!(updates.len(), 1, "{updates:?}");
    let id = id_of(&state, entity(&state, "f"));
    assert!(updates[0].page.is_some());
    assert_eq!(changes_of(&updates[0], &id).len(), 1);
    assert_log(&mut state.pipeline, "page;frame;");
}

/// T3: two frames change; the one that was made second is first in the tree.
#[test]
fn frames_update_in_tree_order() {
    const BOX: &str = "<div id=c style=height:10px></div>";
    let (mut state, browser) = page(&format!("<iframe id=a srcdoc='{BOX}'></iframe>"));
    eval(
        &mut state.pipeline,
        &format!(
            "const b = document.createElement('iframe'); b.id = 'b'; b.srcdoc = '{BOX}';
             document.body.insertBefore(b, document.getElementById('a'));"
        ),
    );
    super::settle(&mut state, &browser);
    for name in ["a", "b"] {
        eval(child(&mut state, name), &log_resizes("c", name));
    }
    super::settle(&mut state, &browser);
    eval(&mut state.pipeline, "localStorage.setItem('log', '')");
    for name in ["a", "b"] {
        eval(child(&mut state, name), &repaint("c"));
    }
    turn(&mut state);

    assert_log(&mut state.pipeline, "b;a;");
}

const CANVAS: &str = "<canvas id=cv width=10 height=10></canvas>";

/// Fill the canvas of the document with `color`.
fn fill(color: &str) -> String {
    format!(
        "{{ const x = document.getElementById('cv').getContext('2d');
            x.fillStyle = '{color}'; x.fillRect(0, 0, 10, 10) }}"
    )
}

/// T7: a window message makes the frame draw on its canvas, which keeps its size.
#[test]
fn a_canvas_of_a_frame_updates_the_frame() {
    let (mut state, browser) = page(&format!("<iframe id=f srcdoc='{CANVAS}'></iframe>"));
    let frame = child(&mut state, "f");
    eval(frame, &fill("#ff0000"));
    eval(
        frame,
        &format!("window.onmessage = () => {{ {} }}", fill("#00ff00")),
    );
    super::settle(&mut state, &browser);
    assert!(has_pixel(
        &child(&mut state, "f").display_list,
        [255, 0, 0, 255]
    ));
    eval(child(&mut state, "f"), "window.postMessage(1, '*')");
    turn(&mut state);

    assert_eq!(take_updates(&mut state), (0, 1));
    let updates = sent(&browser);
    assert_eq!(updates.len(), 1, "{updates:?}");
    assert!(updates[0].page.is_none(), "{updates:?}");
    let id = id_of(&state, entity(&state, "f"));
    let [Some(list)] = changes_of(&updates[0], &id)[..] else {
        panic!("{updates:?}");
    };
    assert!(has_pixel(list, [0, 255, 0, 255]));
}

/// T8: the page draws on its canvas; the frame is idle.
#[test]
fn a_canvas_of_the_page_updates_the_page_alone() {
    let (mut state, browser) = page(&format!("{CANVAS}<iframe></iframe>"));
    eval(&mut state.pipeline, &fill("#ff0000"));
    super::settle(&mut state, &browser);
    eval(
        &mut state.pipeline,
        &format!("setTimeout(() => {{ {} }}, 0)", fill("#00ff00")),
    );
    turn(&mut state);

    assert_eq!(take_updates(&mut state), (1, 0));
    let updates = sent(&browser);
    assert_eq!(updates.len(), 1, "{updates:?}");
    assert!(updates[0].frames.is_empty(), "{updates:?}");
    assert!(has_pixel(
        updates[0].page.as_ref().unwrap(),
        [0, 255, 0, 255]
    ));
}

/// T11: a script of the page changes only the frame's document.
#[test]
fn a_change_of_a_frame_leaves_the_page_and_shows_the_new_list() {
    let (mut state, browser) = page(ONE_FRAME);
    eval(
        child(&mut state, "f"),
        "document.getElementById('c').setAttribute('style', 'height:20px;background:lime')",
    );
    turn(&mut state);

    assert_eq!(take_updates(&mut state), (0, 1));
    let updates = sent(&browser);
    assert_eq!(updates.len(), 1, "{updates:?}");
    assert!(updates[0].page.is_none());
    let id = id_of(&state, entity(&state, "f"));
    let [Some(list)] = changes_of(&updates[0], &id)[..] else {
        panic!("{updates:?}");
    };
    assert!(has_rect(list, CssColor::rgb(0, 255, 0)));
}

/// T22: a navigation to a page with an `<iframe srcdoc>`.
#[test]
fn the_first_message_of_a_new_page_has_the_list_of_its_frame() {
    let (mut state, browser) = page("<p></p>");
    let next = url("https://example.com/next");
    serve_page(
        &mut state,
        &next,
        "<iframe id=f srcdoc='<div style=\"height:20px;background:red\"></div>'></iframe>",
    );
    assert!(handle_navigate(
        &mut state,
        &next,
        HistoryCursorOp::Push,
        None
    ));

    let updates = sent(&browser);
    let first = updates.iter().find(|u| u.page.is_some()).expect("a page");
    let id = id_of(&state, entity(&state, "f"));
    assert_eq!(
        references(first.page.as_ref().unwrap()),
        std::slice::from_ref(&id)
    );
    // What the tab's table holds after that message.
    let list = changes_of(first, &id).pop().flatten().expect("a list");
    assert!(has_rect(list, CssColor::RED));
}

/// A button that the focus fixup will blur, and a box that both layout observers watch.
const THREE_REPORTS: &str = "<style>body { margin: 0 }</style>
    <button id=b>b</button><div id=box style='width:10px;height:10px'></div>";

/// Log the blur and each later report under names that start with `who`.
fn log_three(who: &str) -> String {
    let [blur, resize, intersection] =
        ["blur", "resize", "intersection"].map(|step| log(&format!("{who}-{step}")));
    format!(
        "const b = document.getElementById('b'), box = document.getElementById('box');
         b.focus(); b.addEventListener('blur', () => {{ {blur} }});
         new ResizeObserver(() => {{ {resize} }}).observe(box);
         new IntersectionObserver(() => {{ {intersection} }}).observe(box);"
    )
}

/// Disable the button, resize the box and move it out of view, all in a task.
const CHANGE_THREE: &str = "setTimeout(() => {
    document.getElementById('b').disabled = true;
    document.getElementById('box').setAttribute('style', 'width:20px;height:10px;margin-top:5000px');
}, 0)";

/// U6: the page and the frame each have the three reports, and all change in one turn.
#[test]
fn the_page_reports_before_its_frame() {
    let (mut state, browser) = page(&format!(
        "{THREE_REPORTS}<iframe id=f srcdoc=\"{THREE_REPORTS}\"></iframe>"
    ));
    eval(&mut state.pipeline, &log_three("page"));
    eval(child(&mut state, "f"), &log_three("frame"));
    super::settle(&mut state, &browser);
    eval(&mut state.pipeline, "localStorage.setItem('log', '')");
    eval(&mut state.pipeline, CHANGE_THREE);
    eval(child(&mut state, "f"), CHANGE_THREE);
    turn(&mut state);

    assert_log(
        &mut state.pipeline,
        "page-blur;page-resize;page-intersection;frame-blur;frame-resize;frame-intersection;",
    );
}
