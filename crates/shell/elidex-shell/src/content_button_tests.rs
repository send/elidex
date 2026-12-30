//! HTML §4.10.6 activation and §4.10.22.3 submission through a primary click.

use super::test_support::{
    base, build_test_content_state_with_url, entity, probe_attr, serve_page,
};
use super::{event_handlers, ContentState};
use crate::ipc::{ModifierState, MouseClickEvent};
use elidex_layout::HitTestQuery;
use elidex_plugin::{LayoutBox, Point};

fn page(attrs: &str) -> String {
    // Fixed positioning is tracked separately in #11-fixed-element-without-layout-box.
    format!(
        r#"<!doctype html><form id="f" method="get" action="/base">
        <button id="b" name="b" value="v" formmethod="post" formaction="/override" {attrs}>Submit</button>
        </form><div id="log" data-click="0" data-submit="0"></div>"#
    )
}

fn click_button(state: &mut ContentState, script: &str) {
    let result = state.pipeline.eval_script(&format!(
        "var b=document.getElementById('b'), f=document.getElementById('f'), log=document.getElementById('log'); {script}"
    ));
    assert!(result.error.is_none(), "{result:?}");
    let button = state.pipeline.dom.query_by_tag("button")[0];
    press(state, button);
}

fn press(state: &mut ContentState, target: elidex_ecs::Entity) {
    let bounds = state
        .pipeline
        .dom
        .world()
        .get::<&LayoutBox>(target)
        .expect("the target has a layout box")
        .border_box();
    assert!(
        bounds.size.width > 0.0 && bounds.size.height > 0.0,
        "{bounds:?}"
    );
    let point = bounds.center();
    let hit = state
        .pipeline
        .hit_test(&HitTestQuery {
            point,
            scroll: state.viewport_scroll.scroll_offset,
        })
        .expect("hit the centre of the target");
    assert_eq!(hit.entity, target);
    event_handlers::handle_click(
        state,
        &MouseClickEvent {
            point,
            client_point: Point::new(f64::from(point.x), f64::from(point.y)),
            button: 0,
            mods: ModifierState::default(),
            placement_seq: 0,
        },
    );
}

#[test]
fn auto_button_activation_reads_attributes_after_click() {
    for (attrs, listener, submits) in [
        ("", "", "1"),
        ("commandfor=x", "", "0"),
        ("command=show-popover", "", "0"),
        ("type=submit commandfor=x", "", "1"),
        ("", "b.setAttribute('commandfor','x')", "0"),
        ("commandfor=x", "b.removeAttribute('commandfor')", "1"),
        ("", "e.preventDefault()", "0"),
        ("disabled", "", "0"),
        ("", "b.disabled=true", "0"),
    ] {
        let (mut state, _browser) = build_test_content_state_with_url(&page(attrs), base());
        click_button(
            &mut state,
            &format!(
                r"
            var clicks=0, submits=0;
            b.addEventListener('click', function(e) {{
                log.setAttribute('data-click', String(++clicks)); {listener}
            }});
            f.addEventListener('submit', function(e) {{
                e.preventDefault(); log.setAttribute('data-submit', String(++submits));
            }});
        "
            ),
        );
        if attrs != "disabled" {
            assert_eq!(
                probe_attr(&state.pipeline, "log", "data-click").as_deref(),
                Some("1"),
                "{attrs} {listener}"
            );
        }
        assert_eq!(
            probe_attr(&state.pipeline, "log", "data-submit").as_deref(),
            Some(submits),
            "{attrs} {listener}"
        );
    }
}

#[test]
fn auto_button_submit_listener_changes_override_but_keeps_entry() {
    for (attrs, listener, expected) in [
        ("", "b.setAttribute('commandfor','x')", "GET /base?b=v"),
        (
            "",
            "b.setAttribute('command','show-popover')",
            "GET /base?b=v",
        ),
        ("", "", "POST /override"),
        (
            "type=submit",
            "b.setAttribute('commandfor','x')",
            "POST /override",
        ),
    ] {
        let (mut state, _browser) = build_test_content_state_with_url(&page(attrs), base());
        let target = expected.split_once(' ').unwrap().1;
        serve_page(&mut state, &base().join(target).unwrap(), "<p>done</p>");
        let network = std::rc::Rc::clone(&state.pipeline.network_handle);
        click_button(
            &mut state,
            &format!("f.addEventListener('submit', function() {{ {listener} }});"),
        );
        let requests = network.drain_recorded_requests();
        assert_eq!(requests.len(), 1, "{attrs} {listener}");
        let request = &requests[0];
        let actual = format!(
            "{} {}",
            request.method,
            &request.url[url::Position::BeforePath..]
        );
        assert_eq!(actual, expected, "{attrs} {listener}");
    }
}

/// HTML §4.10.22.3: a GET submission replaces the query, also with an empty one, and a
/// POST submission keeps the query. Both keep the fragment.
#[test]
fn the_query_and_fragment_of_a_submission() {
    const FIELD: &str = "<input name=q value=1>";
    for (page, form, fields, expected) in [
        ("/p", "action=/x", "", "/x?"),
        ("/p", "action='/x?old=1#f'", "", "/x?#f"),
        ("/p", "action='/x?old=1#f'", FIELD, "/x?q=1#f"),
        ("/p#here", "", "", "/p?#here"),
        ("/p", "method=post action=/x", "", "/x"),
        ("/p", "method=post action='/x?old=1#f'", FIELD, "/x?old=1#f"),
        ("/p", "method=post action='/p#f'", FIELD, "/p#f"),
        ("/p#here", "method=post", FIELD, "/p#here"),
    ] {
        let html = format!(
            "<!doctype html><form id=f {form}>{fields}<button id=b>go</button></form>\
             <div id=log></div>"
        );
        let page = base().join(page).unwrap();
        let (mut state, _browser) = build_test_content_state_with_url(&html, page);
        serve_page(&mut state, &base().join(expected).unwrap(), "<p>done</p>");
        let network = std::rc::Rc::clone(&state.pipeline.network_handle);
        click_button(&mut state, "");
        let requests = network.drain_recorded_requests();
        assert_eq!(requests.len(), 1, "{form}");
        assert_eq!(
            &requests[0].url[url::Position::BeforePath..],
            expected,
            "{form}"
        );
        let shown = state.pipeline.url.as_ref().expect("the page has a URL");
        assert_eq!(&shown[url::Position::BeforePath..], expected, "{form}");
    }
}

/// HTML §4.10.22.3 steps 12 to 14: a button's `formaction` counts also if it is empty,
/// and an empty action is the document's URL as the submit listeners left it.
#[test]
fn the_action_of_a_submission() {
    const PUSH: &str = "history.pushState(null, '', '/moved/page?old=1')";
    for (form, button, listener, expected) in [
        ("action=/base", "formaction=''", "", "/dir/page?q=1"),
        ("action=/base", "", "", "/base?q=1"),
        ("", "", "", "/dir/page?q=1"),
        ("action=''", "", PUSH, "/moved/page?q=1"),
        ("action=/base", "formaction=''", PUSH, "/moved/page?q=1"),
        ("action=next", "", PUSH, "/moved/next?q=1"),
    ] {
        let html = format!(
            "<!doctype html><form id=f {form}><input name=q value=1>\
             <button id=b {button}>go</button></form><div id=log></div>"
        );
        let page = base().join("/dir/page").unwrap();
        let (mut state, _browser) = build_test_content_state_with_url(&html, page);
        serve_page(&mut state, &base().join(expected).unwrap(), "<p>done</p>");
        let network = std::rc::Rc::clone(&state.pipeline.network_handle);
        click_button(
            &mut state,
            &format!("f.addEventListener('submit', function() {{ {listener} }});"),
        );
        let requests = network.drain_recorded_requests();
        assert_eq!(requests.len(), 1, "{form} {button} {listener}");
        assert_eq!(
            &requests[0].url[url::Position::BeforePath..],
            expected,
            "{form} {button} {listener}"
        );
    }
}

/// HTML §4.10.22.3 steps 1 and 5.9: a form that is not in the page is not submitted, and
/// a listener of the submission can take it out.
#[test]
fn a_form_that_leaves_the_page_is_not_submitted() {
    const TO_ANOTHER_DOCUMENT: &str =
        "new DOMParser().parseFromString('<p></p>', 'text/html').body.appendChild(f)";
    for (target, listener, events, requests) in [
        ("f", "f.remove()", "1", 0),
        ("f", "f.parentNode.remove()", "1", 0),
        ("f", TO_ANOTHER_DOCUMENT, "1", 0),
        ("f", "f.remove(); document.body.appendChild(f)", "1", 1),
        ("f", "b.remove()", "1", 1),
        ("b", "f.remove()", "0", 0),
    ] {
        let html = "<!doctype html><div id=log></div><div><form id=f action=/to>\
                    <button id=b>go</button></form></div>";
        let page = base().join("/dir/page").unwrap();
        let (mut state, _browser) = build_test_content_state_with_url(html, page);
        serve_page(&mut state, &base().join("/to").unwrap(), "<p>done</p>");
        let network = std::rc::Rc::clone(&state.pipeline.network_handle);
        let event = if target == "f" { "submit" } else { "click" };
        click_button(
            &mut state,
            &format!(
                "var n = 0; log.setAttribute('data-n', '0');
                 f.addEventListener('submit', function() {{
                     log.setAttribute('data-n', String(++n)); }});
                 {target}.addEventListener('{event}', function() {{ {listener}; }});"
            ),
        );
        assert_eq!(
            network.drain_recorded_requests().len(),
            requests,
            "{target}: {listener}"
        );
        if requests == 0 {
            assert_eq!(
                probe_attr(&state.pipeline, "log", "data-n").as_deref(),
                Some(events)
            );
        }
    }
}

/// HTML §4.10.18.3: a button's `form` attribute names its form owner, wherever the
/// button is. A press submits or resets that form and no other.
#[test]
fn a_press_acts_on_the_form_that_the_button_names() {
    for (kind, event) in [("submit", "submit"), ("reset", "reset")] {
        for (button_in, attrs, expected) in [
            ("body", "form=f", "f"),
            ("other", "form=f", "f"),
            ("other", "", "other"),
            ("other", "form=none", ""),
            ("body", "", ""),
        ] {
            let button = format!("<button id=b type={kind} {attrs}>go</button>");
            let (inside, outside) = match button_in {
                "other" => (button.as_str(), ""),
                _ => ("", button.as_str()),
            };
            // The template's form has the same ID in another tree.
            let html = format!(
                "<!doctype html><template><form id=f class=template></form></template>\
                 <form id=other>{inside}</form><form id=f></form>{outside}<div id=log></div>"
            );
            let (mut state, _browser) = build_test_content_state_with_url(&html, base());
            click_button(
                &mut state,
                &format!(
                    "document.addEventListener('{event}', function(e) {{
                        e.preventDefault();
                        log.setAttribute('data-forms',
                            (log.getAttribute('data-forms') || '') + e.target.id + e.target.className);
                    }});"
                ),
            );
            assert_eq!(
                probe_attr(&state.pipeline, "log", "data-forms").unwrap_or_default(),
                expected,
                "{kind} {button_in} {attrs}"
            );
        }
    }
}

/// DOM §2.9 *dispatch* step 6: a press at any depth inside a button activates the
/// button, unless an element with its own activation behavior is nearer.
#[test]
fn a_press_inside_a_button_activates_the_button() {
    let span = "<span id=t></span>";
    for (before, inner, after, expected) in [
        ("<button>", span, "</button>", "submit"),
        ("<button><b>", span, "</b></button>", "submit"),
        ("<button>", "<img id=t>", "</button>", "submit"),
        ("<button type=reset>", span, "</button>", "reset"),
        ("<button type=button>", span, "</button>", ""),
        ("<button disabled>", span, "</button>", ""),
        ("<button><a href='#x'>", span, "</a></button>", ""),
        ("<button><a>", span, "</a></button>", "submit"),
        ("<button><label>", span, "</label></button>", ""),
        (
            "<button><details open><summary>",
            span,
            "</summary></details></button>",
            "",
        ),
        ("<button><summary>", span, "</summary></button>", "submit"),
    ] {
        let inner = inner.replace(
            "id=t",
            "id=t style='display:inline-block;width:20px;height:20px'",
        );
        let html = format!(
            "<!doctype html><form id=f>{before}{inner}{after}</form><div id=log></div>\
             <script>for (const type of ['submit', 'reset'])
                 document.addEventListener(type, e => {{
                     e.preventDefault();
                     const log = document.getElementById('log');
                     log.setAttribute('data-log', (log.getAttribute('data-log') || '') + type);
                 }});</script>"
        );
        let (mut state, _browser) = build_test_content_state_with_url(&html, base());
        let target = entity(&state, "t");
        press(&mut state, target);
        assert_eq!(
            probe_attr(&state.pipeline, "log", "data-log").unwrap_or_default(),
            expected,
            "{before}{after}"
        );
    }
}

/// DOM §2.9 *dispatch* finds the activation target before a listener runs: a `click`
/// listener that takes the pressed element out of the button does not change it.
#[test]
fn a_click_listener_may_replace_the_content_of_the_button() {
    for (kind, event) in [("submit", "submit"), ("reset", "reset")] {
        for change in [
            "b.textContent = 'Sending';",
            "document.getElementById('other').appendChild(document.getElementById('t'));",
        ] {
            let html = format!(
                "<!doctype html><form id=f><button id=b type={kind}>\
                 <span id=t style='display:inline-block;width:20px;height:20px'></span></button></form>\
                 <form id=g><button id=other type={kind}></button></form><div id=log></div>\
                 <script>const b = document.getElementById('b');
                     b.addEventListener('click', () => {{ {change} }});
                     document.addEventListener('{event}', e => {{
                         e.preventDefault();
                         const log = document.getElementById('log');
                         log.setAttribute('data-log', (log.getAttribute('data-log') || '') + e.target.id);
                     }});</script>"
            );
            let (mut state, _browser) = build_test_content_state_with_url(&html, base());
            let target = entity(&state, "t");
            press(&mut state, target);
            assert_eq!(
                probe_attr(&state.pipeline, "log", "data-log").unwrap_or_default(),
                "f",
                "{kind} {change}"
            );
        }
    }
}

/// An input in a button has its own activation behavior: a press on it changes the input
/// and does not submit through the button.
#[test]
fn a_press_on_an_input_in_a_button_acts_on_the_input() {
    for kind in ["checkbox", "radio"] {
        let html = format!(
            "<!doctype html><form><button><input type={kind} id=t></button></form>\
             <div id=log></div><script>document.addEventListener('submit', e => {{
                 e.preventDefault();
                 document.getElementById('log').setAttribute('data-log', 'submit');
             }});</script>"
        );
        let (mut state, _browser) = build_test_content_state_with_url(&html, base());
        let target = entity(&state, "t");
        press(&mut state, target);
        let checked = {
            let world = state.pipeline.dom.world();
            let control = world.get::<&elidex_form::FormControlState>(target);
            control.is_ok_and(|control| control.checked)
        };
        assert!(checked, "{kind}");
        assert_eq!(
            probe_attr(&state.pipeline, "log", "data-log"),
            None,
            "{kind}"
        );
    }
}
