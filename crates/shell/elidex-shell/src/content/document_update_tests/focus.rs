//! The focus across documents, and input that reaches a frame.

use elidex_dom_api::focus::current_focus;
use elidex_plugin::CssColor;

use super::super::iframe;
use super::super::picture_tests::{changes_of, id_of, references};
use super::super::test_support::{
    base, build_test_content_state_with_url, entity, eval, iframe_entity, sent, serve_page,
    take_updates, url, user_key,
};
use super::{assert_log, child, click, has_rect, log, page, turn};

/// A control that is red while it has the focus.
const FOCUS_RED: &str = "<style>body { margin: 0 } input { width: 100px; height: 20px }
    input:focus { background: red }</style><input id=i>";

fn focused(p: &crate::PipelineResult) -> Option<elidex_ecs::Entity> {
    current_focus(&p.dom, p.document)
}

/// T9: a control in the frame has the focus, and page script hides the `<iframe>`.
#[test]
fn a_frame_that_loses_the_focus_in_an_update_of_the_page_is_painted_without_it() {
    let (mut state, browser) = page(&format!(
        "<style>body {{ margin: 0 }}</style><iframe id=f srcdoc='{FOCUS_RED}'></iframe>"
    ));
    click(&mut state, 5.0, 5.0);
    super::settle(&mut state, &browser);
    assert!(has_rect(
        &child(&mut state, "f").display_list,
        CssColor::RED
    ));
    eval(
        &mut state.pipeline,
        "document.getElementById('f').hidden = true",
    );
    turn(&mut state);

    let updates = sent(&browser);
    assert_eq!(updates.len(), 1, "{updates:?}");
    let id = id_of(&state, entity(&state, "f"));
    let [Some(list)] = changes_of(&updates[0], &id)[..] else {
        panic!("{updates:?}");
    };
    assert!(!has_rect(list, CssColor::RED));
}

/// T10: page script inserts a frame whose script focuses a button and disables it.
#[test]
fn the_first_list_of_a_new_frame_shows_its_focus_fixup() {
    let (mut state, browser) = page("<body></body>");
    eval(
        &mut state.pipeline,
        "const f = document.createElement('iframe'); f.id = 'f';
         f.srcdoc = '<style>button { background: lime } button:focus { background: red }</style>'
             + '<button id=b>x</button><script>const b = document.getElementById(\"b\");'
             + 'b.focus(); b.disabled = true;</' + 'script>';
         document.body.appendChild(f);",
    );
    turn(&mut state);

    let updates = sent(&browser);
    let id = id_of(&state, entity(&state, "f"));
    let first = updates
        .iter()
        .find(|u| u.page.as_ref().is_some_and(|p| references(p).contains(&id)))
        .expect("the reference");
    let list = changes_of(first, &id).pop().flatten().expect("a list");
    assert!(has_rect(list, CssColor::rgb(0, 255, 0)));
    assert!(!has_rect(list, CssColor::RED));
}

/// T12: a click, then a key, in a frame that has the focus of the page already.
#[test]
fn input_in_the_focused_frame_updates_the_frame_alone() {
    let (mut state, browser) = page(
        "<style>body { margin: 0 }</style>
         <iframe id=f srcdoc='<style>body { margin: 0 }</style>
             <div id=c style=\"height:50px\"></div>'></iframe>",
    );
    eval(
        child(&mut state, "f"),
        "const c = document.getElementById('c'); let n = 0;
         const grow = () => c.setAttribute('style', 'height:' + (50 + ++n) + 'px');
         c.addEventListener('click', grow); document.addEventListener('keydown', grow);",
    );
    click(&mut state, 5.0, 5.0);
    super::settle(&mut state, &browser);

    click(&mut state, 5.0, 5.0);
    assert_eq!(take_updates(&mut state), (0, 1), "click");
    let updates = sent(&browser);
    assert_eq!(updates.len(), 1, "{updates:?}");
    assert!(updates[0].page.is_none(), "click: {updates:?}");

    user_key(&mut state, "a");
    assert_eq!(take_updates(&mut state), (0, 1), "key");
    let updates = sent(&browser);
    assert_eq!(updates.len(), 1, "{updates:?}");
    assert!(updates[0].page.is_none(), "key: {updates:?}");
}

/// T18: a click in a frame moves the focus of the page from a control to the `<iframe>`.
#[test]
fn a_click_in_a_frame_repaints_the_control_that_lost_the_focus() {
    let (mut state, browser) = page(
        "<style>body { margin: 0 } iframe { display: block }
             input { width: 100px; height: 20px } input:focus { background: red }</style>
         <iframe id=f style='width:100px;height:50px' srcdoc='<p></p>'></iframe><input id=i>",
    );
    // The control comes after the frame, so that the click at the corner hits the frame.
    eval(&mut state.pipeline, "document.getElementById('i').focus()");
    state.page_changed();
    super::settle(&mut state, &browser);
    assert_eq!(focused(&state.pipeline), Some(entity(&state, "i")));
    assert!(
        has_rect(&state.pipeline.display_list, CssColor::RED),
        "precondition"
    );
    click(&mut state, 5.0, 5.0);

    assert_eq!(take_updates(&mut state).0, 1);
    assert!(!has_rect(&state.pipeline.display_list, CssColor::RED));
}

/// U10: the page's button takes the focus back in its `blur`, and the click is on an input
/// of the frame.
#[test]
fn a_focus_that_the_page_takes_back_leaves_the_frame_without_it() {
    let (mut state, browser) = page(&format!(
        "<style>body {{ margin: 0 }} iframe {{ display: block }}</style>
         <iframe id=f srcdoc='{FOCUS_RED}'></iframe><button id=b>b</button>"
    ));
    eval(
        &mut state.pipeline,
        "const b = document.getElementById('b'); b.focus();
         b.addEventListener('blur', () => b.focus());",
    );
    super::settle(&mut state, &browser);
    click(&mut state, 5.0, 5.0);

    let button = entity(&state, "b");
    assert_eq!(
        focused(&state.pipeline),
        Some(button),
        "the page took it back"
    );
    assert_eq!(take_updates(&mut state).0, 0);
    assert_eq!(focused(child(&mut state, "f")), None);
    assert!(!has_rect(
        &child(&mut state, "f").display_list,
        CssColor::RED
    ));
    let id = id_of(&state, entity(&state, "f"));
    let updates = sent(&browser);
    let lists: Vec<_> = updates
        .iter()
        .flat_map(|update| changes_of(update, &id))
        .flatten()
        .collect();
    assert!(!lists.is_empty(), "{updates:?}");
    assert!(lists.iter().all(|list| !has_rect(list, CssColor::RED)));
}

/// U15: a control in the frame has the focus. In one turn the observer of the page focuses
/// a button of the page, and the frame has an update of its own.
#[test]
fn a_focus_that_an_observer_of_the_page_takes_is_gone_from_the_frame_in_the_same_turn() {
    let (mut state, browser) = page(&format!(
        "<style>body {{ margin: 0 }} iframe {{ display: block }}</style>
         <iframe id=f srcdoc='{FOCUS_RED}'></iframe><button id=b>b</button>"
    ));
    click(&mut state, 5.0, 5.0);
    super::settle(&mut state, &browser);
    assert!(focused(child(&mut state, "f")).is_some(), "precondition");
    let active = log("' + document.activeElement.tagName + '");
    eval(
        child(&mut state, "f"),
        &format!(
            "localStorage.setItem('log', '');
             new ResizeObserver(() => {{ {active} }}).observe(document.getElementById('i'));"
        ),
    );
    eval(
        &mut state.pipeline,
        "const b = document.getElementById('b');
         new IntersectionObserver(() => b.focus()).observe(b);",
    );
    turn(&mut state);

    assert_eq!(focused(&state.pipeline), Some(entity(&state, "b")));
    assert_eq!(focused(child(&mut state, "f")), None);
    assert_log(&mut state.pipeline, "BODY;");
    let updates = sent(&browser);
    let id = id_of(&state, entity(&state, "f"));
    let [Some(list)] = changes_of(&updates[0], &id)[..] else {
        panic!("{updates:?}");
    };
    assert!(!has_rect(list, CssColor::RED));
}

/// U11: the `blur` of a disabled button focuses a second one and disables it.
#[test]
fn a_fixup_that_is_owed_again_runs_in_the_next_update_and_then_no_more() {
    let (mut state, browser) = page("<button id=a>a</button><button id=b>b</button>");
    let blur = log("b-blur");
    eval(
        &mut state.pipeline,
        &format!(
            "const a = document.getElementById('a'), b = document.getElementById('b');
             localStorage.setItem('log', ''); a.focus();
             a.addEventListener('blur', () => {{ b.focus(); b.disabled = true; }});
             b.addEventListener('blur', () => {{ {blur} }});"
        ),
    );
    super::settle(&mut state, &browser);
    eval(&mut state.pipeline, "a.disabled = true");
    turn(&mut state);
    assert_log(&mut state.pipeline, "");
    turn(&mut state);
    assert_log(&mut state.pipeline, "b-blur;");
    take_updates(&mut state);
    for _ in 0..3 {
        turn(&mut state);
    }
    assert_eq!(take_updates(&mut state), (0, 0));
}

/// U5: a key is routed to a frame in another thread.
#[test]
fn a_key_for_a_frame_thread_leaves_the_page() {
    let remote = url("https://child.example/page");
    let (mut state, _browser) = build_test_content_state_with_url(
        "<style>body { margin: 0 }</style><div id=d></div>",
        base(),
    );
    serve_page(&mut state, &remote, "<p>child</p>");
    eval(
        &mut state.pipeline,
        "const f = document.createElement('iframe'); f.src = 'https://child.example/page';
         document.getElementById('d').appendChild(f);",
    );
    assert!(iframe::rescan_iframes_by_diff(&mut state));
    state.page_changed();
    click(&mut state, 5.0, 5.0);
    assert_eq!(state.focused_iframe, Some(iframe_entity(&state)));
    turn(&mut state);
    take_updates(&mut state);

    user_key(&mut state, "a");

    assert_eq!(take_updates(&mut state).0, 0);
    state.iframes.destroy_all(&mut state.pipeline.dom);
}
