//! What a read of a computed value makes the renderer do, and what it leaves alone.
use super::check::{check_off, check_off_and_on, LAYOUT_RUNS, SCREEN_PASSES};
use super::frame_reuse_tests::{assert_full_pass, assert_opacity, effects, timed_page};
use super::reuse_tests::{eval, x as x_of};
use super::*;
use crate::{build_pipeline_interactive, re_render};
use elidex_plugin::LayoutBox;
use std::time::Duration;

const PAGE: &str = "<style id=s>span{display:inline-block;color:red;width:40px;height:20px;\
     border:2px solid} #x::before{content:'a'} .t{color:lime}</style>\
     <main style='display:flex'></main><div id=x class=x>some words</div>";
const ADD: &str = "var e = document.createElement('span'); document.body.append(e);";
const MEMBERS: [&str; 8] = [
    "offsetWidth",
    "offsetHeight",
    "offsetTop",
    "offsetLeft",
    "clientWidth",
    "clientHeight",
    "clientTop",
    "clientLeft",
];

fn page() -> PipelineResult {
    let mut p = build_pipeline_interactive(PAGE, "");
    re_render(&mut p);
    p
}

/// `source` throws unless `value` is `expected`.
fn is(value: &str, expected: &str) -> String {
    format!(
        "if (({value}) !== {expected}) throw '{} is ' + ({value});",
        value.replace('\'', "")
    )
}

fn style(value: &str, expected: &str) -> String {
    is(&format!("getComputedStyle({value}"), expected)
}

/// `source` causes `passes` passes, of which `layouts` lay out.
#[track_caller]
fn runs(p: &mut PipelineResult, [passes, layouts]: [u32; 2], source: &str) {
    let before = (SCREEN_PASSES.get(), LAYOUT_RUNS.get());
    eval(p, source);
    assert_eq!(
        (SCREEN_PASSES.get() - before.0, LAYOUT_RUNS.get() - before.1),
        (passes, layouts),
        "{source}: passes, layouts"
    );
}

/// All that a pass publishes, or compares.
fn published(p: &PipelineResult) -> String {
    let dom = &p.dom;
    let world = dom.world();
    let mut rows = Vec::new();
    for (e, style, boxes, text, anim, before) in &mut world.query::<(
        Entity,
        Option<&ComputedStyle>,
        Option<&LayoutBox>,
        Option<&elidex_ecs::TextContent>,
        Option<&elidex_css_anim::style::AnimStyle>,
        Option<&crate::animation::BeforeChange>,
    )>() {
        rows.push((
            e,
            format!("{style:?} {boxes:?} {text:?} {anim:?} {}", before.is_some()),
        ));
    }
    rows.sort_unstable();
    format!(
        "{:?} {} {} {:?} {} {} {rows:?}",
        dom.published_screen_generation(),
        dom.authored_revision(),
        dom.generated_revision(),
        world
            .get::<&Published>(p.document)
            .map(|last| (last.generation, last.generated, last.duties))
            .ok(),
        elidex_style::uses_document_base(dom, p.document),
        dom.style_outputs_changed(),
    )
}

#[test]
fn a_new_element_answers_without_a_pass() {
    let _off = check_off();
    let mut p = page();
    for parent in ["document.body", "document.querySelector('main')"] {
        let minimum = if parent.contains("main") {
            "'auto'"
        } else {
            "'0px'"
        };
        let source = [
            format!("var e = document.createElement('span'); {parent}.append(e);"),
            style("e).color", "'rgb(255, 0, 0)'"),
            style("e).minWidth", minimum),
            style("e).color", "'rgb(255, 0, 0)'"),
        ]
        .concat();
        runs(&mut p, [0, 0], &source);
    }
    // What a box decides runs a pass, as do the background and the rendered text.
    for (read, passes) in [
        (style("e).width", "'40px'"), 1),
        (style("e).backgroundImage", "'none'"), 1),
        (is("e.innerText", "''"), 1),
    ] {
        runs(&mut p, [passes, 1], &format!("{ADD}{read}"));
    }
}

/// The published styles and boxes, the generated nodes and all that a pass compares are the
/// same before and after a read, with no sheet collected yet and with all of them.
#[test]
fn the_read_publishes_nothing() {
    let _off = check_off();
    let mut p = page();
    eval(&mut p, ADD);
    for sheets in ["cold", "warm"] {
        if sheets == "cold" {
            eval(
                &mut p,
                "document.getElementById('s').append(' b{color:tan}')",
            );
        }
        let before = published(&p);
        runs(
            &mut p,
            [0, 0],
            &[
                style("e).display", "'inline-block'"),
                style("document.getElementById('x')).color", "'rgb(0, 0, 0)'"),
            ]
            .concat(),
        );
        assert!(
            before == published(&p),
            "{sheets}: a read changed something"
        );
    }
}

/// The frame after a read shows what a frame without the read shows.
#[test]
fn a_read_changes_nothing_in_the_next_frame() {
    let shown = |read: &str| {
        let mut p = page();
        eval(&mut p, &format!("{ADD}e.append('words');{read}"));
        re_render(&mut p);
        assert_full_pass(&mut p, read);
        format!("{:?}", p.display_list)
    };
    check_off_and_on(|| assert_eq!(shown("getComputedStyle(e).display"), shown("")));
}

/// A rule that changed just before the read counts, whichever way it changed.
#[test]
fn a_new_element_answers_with_the_rules_of_now() {
    let _off = check_off();
    for change in [
        "document.getElementById('s').append(' span{color:blue}');",
        "document.getElementById('s').textContent = 'span{color:blue}';",
        "document.styleSheets[0].insertRule('span.y{color:blue}', 0); e.className = 'y';",
        "document.styleSheets[0].cssRules[0].style.color = 'blue';",
        "document.styleSheets[0].deleteRule(0); e.style.color = 'blue';",
    ] {
        let mut p = page();
        let read = style("e).color", "'rgb(0, 0, 255)'");
        runs(&mut p, [0, 0], &format!("{ADD}{change}{read}"));
        // And once more after a first answer.
        let read = style("e).color", "'rgb(0, 128, 0)'");
        let again = "document.getElementById('s').append(' span{color:green !important}');";
        runs(&mut p, [0, 0], &format!("{again}{read}"));
    }
}

/// An ancestor that script has changed gives the new value to the new element. After that
/// answer the elements that have a style give the new one too, also after a pass for boxes.
#[test]
fn an_answer_is_of_the_tree_of_now() {
    let _off = check_off();
    let mut p = page();
    let x = "document.getElementById('x')";
    let source = [
        "document.body.style.color = 'blue';",
        &style(&format!("{x}).color"), "'rgb(0, 0, 0)'"),
        "var e = document.createElement('p'); document.body.append(e);",
        &style("e).color", "'rgb(0, 0, 255)'"),
        &style(&format!("{x}).color"), "'rgb(0, 0, 255)'"),
        "var b = document.createElement('span'); document.body.append(b);",
    ]
    .concat();
    runs(&mut p, [0, 0], &source);
    runs(&mut p, [1, 1], &is("b.offsetWidth", "44"));
    let source = [
        "b.style.color = 'green';",
        &style("b).color", "'rgb(0, 128, 0)'"),
    ]
    .concat();
    runs(&mut p, [0, 0], &source);
    // The frame starts anew: a published style answers again.
    re_render(&mut p);
    let source = [
        "b.style.color = 'red';",
        &style("b).color", "'rgb(0, 128, 0)'"),
    ]
    .concat();
    runs(&mut p, [0, 0], &source);
}

/// Every member that reads a box, on a page of its own: after the style of a new element the
/// boxes are those with the element, for one pass. Without the read they are the last ones.
#[test]
fn a_box_after_a_style_read_is_of_the_tree_of_now() {
    let _off = check_off();
    let x = "document.getElementById('x')";
    for member in MEMBERS {
        // What a page without any read shows after its next frame.
        let mut settled = page();
        eval(
            &mut settled,
            "var e = document.createElement('span'); document.body.prepend(e);",
        );
        re_render(&mut settled);
        let mut p = page();
        eval(
            &mut p,
            "var e = document.createElement('span'); document.body.prepend(e); \
             getComputedStyle(e).display",
        );
        for target in ["e", x] {
            let value = |p: &mut PipelineResult| {
                eval(p, &format!("{x}.setAttribute('v', {target}.{member});"));
                let x = x_of(p);
                let world = p.dom.world();
                let attrs = world.get::<&elidex_ecs::Attributes>(x).unwrap();
                attrs.get("v").map(|v| v.to_scalar().into_owned())
            };
            let before = SCREEN_PASSES.get();
            let (now, then) = (value(&mut p), value(&mut settled));
            assert_eq!(now, then, "{target}.{member}");
            assert_eq!(SCREEN_PASSES.get() - before, u32::from(target == "e"));
        }
    }
    let mut p = page();
    let read = is("e.offsetParent", "document.body");
    runs(
        &mut p,
        [1, 1],
        &format!("{ADD}getComputedStyle(e).display;{read}"),
    );

    // For the comparison: no style read, no pass, no box.
    let mut p = page();
    runs(
        &mut p,
        [0, 0],
        &format!("{ADD}{}", is("e.offsetWidth", "0")),
    );
    // A change between the answer and the box counts. One after the box waits for the frame.
    let source = format!(
        "getComputedStyle(e).display; e.style.width = '90px';{}",
        is("e.offsetWidth", "94")
    );
    runs(&mut p, [1, 1], &source);
    runs(
        &mut p,
        [0, 0],
        &format!("e.style.width = '10px';{}", is("e.offsetWidth", "94")),
    );
}

/// Without the read in between, the passes and layouts are those of a page that ran a pass
/// at the first read of each new element.
#[test]
fn a_read_costs_no_pass_later() {
    let _off = check_off();
    let read = "getComputedStyle(e).display;";
    let mut p = page();
    runs(&mut p, [0, 0], &format!("{ADD}{read}{ADD}{read}{read}"));
    runs(&mut p, [1, 1], "e.offsetWidth; e.offsetTop; e.clientLeft;");
    // The frame owes its own duties, and keeps the boxes.
    let before = (SCREEN_PASSES.get(), LAYOUT_RUNS.get());
    re_render(&mut p);
    assert_eq!(
        (SCREEN_PASSES.get() - before.0, LAYOUT_RUNS.get() - before.1),
        (1, 0)
    );
    runs(
        &mut p,
        [1, 1],
        &format!("{ADD}{read}getComputedStyle(e).width; e.offsetWidth;"),
    );

    // Away while a box is read: the second answer owes a pass again.
    let mut p = page();
    let source = format!("{ADD}{read}e.remove(); document.body.offsetWidth;");
    runs(&mut p, [1, 1], &source);
    let source = format!("document.body.append(e);{read}document.body.offsetWidth;");
    runs(&mut p, [1, 1], &source);
}

/// Values that an animation writes: the element with the effect gives the sample, whether it
/// runs, waits or has ended; its child gives what a pass gives it.
#[test]
fn an_element_with_an_effect_gives_its_sample() {
    let _off = check_off();
    let fade = "@keyframes f{from{opacity:0;color:rgb(0,0,0)} to{opacity:1;color:rgb(200,0,0)}}";
    for (rule, at, opacity) in [
        ("f 1s linear", 500, "0.5"),
        ("f 10s linear -5s paused", 0, "0.5"),
        ("f 1s linear forwards", 2000, "1"),
    ] {
        let css = format!("{fade} #x{{opacity:.25;animation:{rule}}}");
        let (mut p, now) = timed_page("<div id=x><i id=c>w</i></div>", &css);
        p.advance_animation_frame(now + Duration::from_millis(at));
        re_render(&mut p);
        assert_eq!(effects(&p), (0, 1), "{rule}");
        let child = "getComputedStyle(document.getElementById('c')).color";
        let source = format!(
            "{ADD}var before = {child}; getComputedStyle(e).display; {} {}",
            style(
                "document.getElementById('x')).opacity",
                &format!("'{opacity}'")
            ),
            is(child, "before"),
        );
        runs(&mut p, [1, 1], &source);
        // Asked again, the published style has the sample.
        let source = style(
            "document.getElementById('x')).opacity",
            &format!("'{opacity}'"),
        );
        runs(&mut p, [0, 0], &source);
    }
}

/// A read starts no transition. The frame starts it once, from the style of the last frame.
#[test]
fn a_transition_starts_in_the_frame() {
    let _off = check_off();
    let css = "#x{opacity:0;transition:opacity 1s linear}";
    let (mut p, now) = timed_page("<div id=x>w</div>", css);
    let x = "document.getElementById('x')";
    eval(
        &mut p,
        &format!(
            "{x}.style.opacity = 1; {ADD} {}",
            style(&format!("e).display"), "'inline'")
        ),
    );
    eval(&mut p, &style(&format!("{x}).opacity"), "'1'"));
    assert_eq!(effects(&p), (0, 0));
    re_render(&mut p);
    assert_eq!(effects(&p), (1, 0));
    assert_opacity(&p, 0., "the start");
    p.advance_animation_frame(now + Duration::from_millis(500));
    re_render(&mut p);
    assert_eq!(effects(&p), (1, 0));
    assert_opacity(&p, 0.5, "half way");
}

#[test]
fn outside_the_flat_tree_there_is_no_answer() {
    let _off = check_off();
    let mut p = page();
    let source = [
        "var e = document.createElement('span');",
        &style("e).display", "''"),
        "var host = document.createElement('div'); document.body.append(host);",
        "host.attachShadow({mode: 'open'}); host.append(e);",
        &style("e).display", "''"),
    ]
    .concat();
    runs(&mut p, [0, 0], &source);
}
