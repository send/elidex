//! What a read of a computed value makes the renderer do, and what it leaves alone.
use super::check::{
    check_off, check_off_and_on, compare, compare_paths, LAYOUT_RUNS, SCREEN_PASSES,
};
use super::frame_reuse_tests::{assert_full_pass, assert_opacity, effects, see, timed_page};
use super::reuse_tests::{eval, x as x_of};
use super::*;
use crate::{build_pipeline_interactive, re_render};
use elidex_ecs::ElementNameQuery;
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
    page_of(PAGE)
}

/// Without a generated node, which every pass makes anew, a frame can keep the boxes.
fn keeping_page() -> PipelineResult {
    page_of(&PAGE.replace("#x::before{content:'a'}", ""))
}

fn page_of(html: &str) -> PipelineResult {
    let mut p = build_pipeline_interactive(html, "");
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

/// What a pass publishes or compares, besides the boxes ([`see`]) and [`Inputs`].
fn published(p: &PipelineResult) -> String {
    let dom = &p.dom;
    let world = dom.world();
    let mut rows = Vec::new();
    for (e, style, boxes, text, anim, before, effects) in &mut world.query::<(
        Entity,
        Option<&ComputedStyle>,
        Option<&LayoutBox>,
        Option<&elidex_ecs::TextContent>,
        Option<&elidex_css_anim::style::AnimStyle>,
        Option<&crate::animation::BeforeChange>,
        Option<&ActiveAnimations>,
    )>() {
        rows.push((
            e,
            format!("{style:?} {boxes:?} {text:?} {anim:?} {before:?} {effects:?}"),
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
        let (before, shown) = (published(&p), see(&mut p));
        let inputs = Inputs::read(&p.dom, p.document, &p.registry).unwrap();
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
        assert_eq!(compare(&shown, &see(&mut p)), None, "{sheets}");
        assert!(inputs.matches(&p.dom, p.document, &p.registry), "{sheets}");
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
        see(&mut p)
    };
    check_off_and_on(|| {
        let (read, unread) = (shown("getComputedStyle(e).display"), shown(""));
        assert_eq!(compare(&unread, &read), None);
    });
}

/// A rule that changed just before the read counts, whichever way it changed.
#[test]
fn a_new_element_answers_with_the_rules_of_now() {
    let _off = check_off();
    let blue = "'rgb(0, 0, 255)'";
    for (change, color) in [
        (
            "document.getElementById('s').append(' span{color:blue}');",
            blue,
        ),
        (
            "document.getElementById('s').textContent = 'span{color:blue}';",
            blue,
        ),
        (
            "document.styleSheets[0].insertRule('span.y{color:blue}', 0); e.className = 'y';",
            blue,
        ),
        // Without its rule the element has the inherited color.
        (
            "document.styleSheets[0].cssRules[0].selectorText = 'b';",
            "'rgb(0, 0, 0)'",
        ),
        ("document.styleSheets[0].deleteRule(0);", "'rgb(0, 0, 0)'"),
    ] {
        let mut p = page();
        let read = style("e).color", color);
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
    let add = "var e = document.createElement('span'); document.body.prepend(e);";
    let value = |p: &mut PipelineResult, target: &str, member: &str| {
        eval(p, &format!("{x}.setAttribute('v', {target}.{member});"));
        let world = p.dom.world();
        let attrs = world.get::<&elidex_ecs::Attributes>(x_of(p)).unwrap();
        attrs.get("v").map(|v| v.to_scalar().into_owned())
    };
    // The change stands between the answer and the box.
    for (target, change) in [
        ("e", ""),
        (x, ""),
        ("e", "e.style.cssText = 'padding:3px;height:50px';"),
        (x, "e.style.cssText = 'display:block;height:50px';"),
    ] {
        // What a page without any read shows after its next frame.
        let mut settled = page();
        eval(&mut settled, &format!("{add}{change}"));
        re_render(&mut settled);
        for member in MEMBERS {
            let mut p = page();
            eval(
                &mut p,
                &format!("{add}getComputedStyle(e).display;{change}"),
            );
            let before = SCREEN_PASSES.get();
            assert_eq!(
                value(&mut p, target, member),
                value(&mut settled, target, member),
                "{target}.{member} after {change}"
            );
            assert_eq!(SCREEN_PASSES.get() - before, 1, "{target}.{member}");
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

#[test]
fn bounding_rect_refreshes_boxes_after_a_style_read_of_a_new_element() {
    let _off = check_off();
    let mut p = page();
    let display = style("e).display", "'inline-block'");
    runs(&mut p, [0, 0], &format!("{ADD}{display}"));
    let width = is("e.getBoundingClientRect().width", "44");
    runs(&mut p, [1, 1], &width);
    runs(&mut p, [0, 0], &width);
}

/// Without the read in between, the passes and layouts are those of a page that ran a pass
/// at the first read of each new element.
#[test]
fn a_read_costs_no_pass_later() {
    let _off = check_off();
    let read = "getComputedStyle(e).display;";
    let mut p = keeping_page();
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

    // A state that changed after the answer is in the pass for the box.
    let mut p = page_of(&format!(
        "<style>:focus + p{{color:lime}}</style>{}<input id=c><p>w</p>",
        PAGE.replace("#x::before{content:'a'}", "")
    ));
    let focus = "document.getElementById('c').focus();";
    runs(&mut p, [1, 1], &format!("{ADD}{read}{focus}e.offsetWidth;"));
    let lime = {
        let world = p.dom.world();
        let mut styles = world.query::<(Entity, &ComputedStyle)>();
        let mut found = styles
            .iter()
            .filter(|(e, _)| p.dom.matches_element_name(*e, ElementNameQuery::Html("p")));
        found.next().expect("the paragraph").1.color
    };
    assert_eq!(lime.to_resolved_value_string(), "rgb(0, 255, 0)");
    let before = (SCREEN_PASSES.get(), LAYOUT_RUNS.get());
    re_render(&mut p);
    assert_eq!(
        (SCREEN_PASSES.get() - before.0, LAYOUT_RUNS.get() - before.1),
        (1, 0)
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
    let animated = |rule: &str| format!("{fade} #x{{opacity:.25}} #x.k{{animation:{rule}}}");
    for (css, count, at, opacity) in [
        (animated("f 1s linear"), (0, 1), 500, "0.5"),
        (animated("f 10s linear -5s paused"), (0, 1), 0, "0.5"),
        (animated("f 1s linear forwards"), (0, 1), 2000, "1"),
        (
            "#x{opacity:0;transition:opacity 1s linear} #x.k{opacity:1}".into(),
            (1, 0),
            500,
            "0.5",
        ),
    ] {
        let (mut p, now) = timed_page("<div id=x><i id=c>w</i></div>", &css);
        eval(&mut p, "document.getElementById('x').className = 'k'");
        re_render(&mut p);
        p.advance_animation_frame(now + Duration::from_millis(at));
        re_render(&mut p);
        assert_eq!(effects(&p), count, "{css}");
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
            style("e).display", "'inline'")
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

/// Every element of a page above the size that the check takes. The page has what the walk of a
/// pass hands down: items, lists, tables, contents, hidden subtrees, forms and shadow trees.
#[test]
fn a_larger_page_answers_as_a_pass() {
    let part = "<section style='display:flex;color:green'><span>a</span><i hidden>b<b>c</b></i>\
        </section><ol start=4><li>a<li value=9>b</ol><table><tr><th>h<td width=20>d</table>\
        <div style='display:contents;font-size:2em'><p style='width:3em'>c</p></div>\
        <div style='display:grid'><input><button>b</button><select><option>o</select></div>\
        <div class=host><u slot=a>s</u><u>t</u></div>";
    let html = format!(
        "<style>u{{padding:2px}} section > :first-child{{margin:1em}}</style>{}",
        part.repeat(8)
    );
    let mut p = page_of(&html);
    eval(
        &mut p,
        "for (const host of document.querySelectorAll('.host')) host.attachShadow({mode:'open'})\
         .innerHTML = '<style>:host{color:navy} ::slotted(u){margin:4px}</style>\
         <p><slot name=a></slot></p><slot></slot><slot name=b><em>f</em></slot>';",
    );
    re_render(&mut p);
    let elements = {
        let mut query = p.dom.world().query::<&elidex_ecs::NodeKind>();
        query
            .iter()
            .filter(|kind| **kind == elidex_ecs::NodeKind::Element)
            .count()
    };
    assert!(elements > 200, "{elements}");
    let screen = Screen::from(&p);
    compare_paths(&screen, &mut p.dom, usize::MAX);
}

/// Many elements added at once and each read once, and one read again and again.
#[test]
fn many_reads_run_no_pass() {
    let _off = check_off();
    let mut p = page();
    let source =
        "for (let i = 0; i < 200; i++) document.body.append(document.createElement('span'));\
        for (const e of document.querySelectorAll('span')) {\
          if (getComputedStyle(e).color !== 'rgb(255, 0, 0)') throw e;\
        }\
        for (let i = 0; i < 200; i++) getComputedStyle(document.body.lastChild).display;";
    runs(&mut p, [0, 0], source);
}

#[test]
fn dormant_sheet_edits_reach_both_style_reads_and_frames() {
    let _off = check_off();
    let mut p = page_of("<style id=s media=print>span{color:red}</style><div id=x></div>");
    let id = x_of(&p);
    p.dom
        .world_mut()
        .insert_one(id, ElementState(ElementState::HOVER))
        .unwrap();
    eval(
        &mut p,
        "var s=document.getElementById('s'), sheet=s.sheet;
        sheet.insertRule('#x:hover[media] span{color:blue}',0);
        if (sheet.cssRules.length !== 2) throw 'lost edit';
        document.getElementById('x').setAttribute('media','all');",
    );
    for (attr, expected) in [
        ("print", "'rgb(0, 0, 0)'"),
        ("screen", "'rgb(0, 0, 255)'"),
        ("print", "'rgb(0, 0, 0)'"),
    ] {
        let read = style("e).color", expected);
        runs(
            &mut p,
            [0, 0],
            &format!(
                "s.setAttribute('media','{attr}'); var e=document.createElement('span');
            document.getElementById('x').append(e); {read}"
            ),
        );
        re_render(&mut p);
        eval(&mut p, &read);
    }
}

#[test]
fn shadow_owner_media_agrees_on_new_paths_and_frames() {
    let _off = check_off();
    let mut p = page_of("<body></body>");
    for width in [599., 600., 599.] {
        p.viewport = elidex_plugin::Size::new(width, 600.);
        re_render(&mut p);
        let (host, child) = if width >= 600. {
            ("'rgb(255, 0, 0)'", "'rgb(0, 0, 255)'")
        } else {
            ("'rgb(0, 0, 0)'", "'rgb(0, 0, 0)'")
        };
        let read = format!("{}{}", style("h).color", host), style("u).color", child));
        let create = r#"var h = document.createElement('div'), u = document.createElement('u');
            h.attachShadow({mode:'open'}).innerHTML = '<style media="(min-width:600px)">:host{color:red} ::slotted(u){color:blue}</style><slot></slot>';
            h.append(u); document.body.append(h);"#;
        runs(&mut p, [0, 0], &format!("{create}{read}"));
        re_render(&mut p);
        eval(&mut p, &read);
    }
}

#[test]
fn element_scroll_offsets_refresh_before_clamping() {
    let _off = check_off();
    let mut p = page_of("<div id=x style='width:100px;height:80px;overflow:auto'><div style='width:300px;height:100px'></div></div>");
    eval(
        &mut p,
        r"
        var box = document.getElementById('x');
        var prop = Object.getOwnPropertyDescriptor(Element.prototype, 'scrollTop');
        if (!prop.enumerable || !prop.configurable || box.scrollTop !== 0) throw 'accessor';
        var hit = 0;
        try { prop.set.call({}, {valueOf(){hit++;return 10}}); throw 'accepted'; }
        catch(e) { if (!(e instanceof TypeError) || hit) throw e; }
        box.scrollLeft = 12.5;
        box.scrollTop = 1e100;
        if (box.scrollLeft !== 12.5 || box.scrollTop !== 20 || box.hasOwnProperty('scrollTop')) throw 'clamp';
    ",
    );
    runs(
        &mut p,
        [1, 1],
        r"
        box.scrollTop = {valueOf() {
            box.firstElementChild.style.height = '240px';
            return 240;
        }};
        if (box.scrollTop !== 160 || box.scrollLeft !== 12.5 || window.scrollY !== 0) throw 'stale';
    ",
    );
    assert_eq!(elidex_ecs::scroll_offset(&p.dom, x_of(&p)).y, 160.);
    runs(
        &mut p,
        [0, 0],
        r"
        for (var i=0; i<100; i++) {
            box.scrollTop = i;
            if (box.scrollTop !== i || box.scrollLeft !== 12.5) throw 'offset';
        }
        var marker = {};
        try { box.scrollTop = {valueOf(){throw marker}}; throw 'accepted'; }
        catch(e) { if (e !== marker) throw e; }
        box.scrollLeft = Infinity;
        if (box.scrollLeft !== 0 || box.scrollTop !== 99) throw 'nonfinite';
    ",
    );
}

#[test]
fn element_scroll_offsets_share_the_viewport_only_for_the_active_root() {
    let _off = check_off();
    let mut p = page_of("<div id=x style='width:100px;height:80px;overflow:hidden'><div style='height:240px'></div></div>");
    eval(
        &mut p,
        r"
        var box = document.getElementById('x');
        box.scrollTop = 140;
        if (box.scrollTop !== 140) throw 'hidden';
        box.style.overflow = 'clip';
        box.scrollTop = 100;
        if (box.scrollTop !== 0) throw 'clip';
        box.style.overflow = 'auto';
        box.scrollTop = { valueOf() { box.remove(); return 55; } };
        if (box.scrollTop !== 0) throw 'detached';
        var root = document.documentElement;
        window.scrollTo(7, 9);
        root.scrollTop = 24;
        if (root.scrollLeft !== 7 || window.scrollY !== 24) throw 'root y';
        root.scrollLeft = 33;
        if (root.scrollTop !== 24 || window.scrollX !== 33) throw 'root x';
    ",
    );
}

#[test]
fn element_scroll_offsets_posted_change_repaints_the_second_row() {
    use elidex_plugin::{CssColor, Point};
    use elidex_render::DisplayItem;

    let mut p = page_of(
        "<body style='margin:0'><div id=x style='height:80px;overflow:auto'>\
        <div id=first style='height:80px;background:red'></div>\
        <div id=second style='height:80px;background:blue'></div></div>",
    );
    let port = x_of(&p);
    let check = |page: &mut PipelineResult, id: &str, expected| {
        let point = Point::new(5., 5.);
        let row = page.dom.find_by_id(page.document, id).unwrap();
        assert_eq!(page.hit_test(point).unwrap().box_entity, row);
        // The two solid rows have no other transforms or nested scrollers.
        let mut offset = None;
        let mut painted = None;
        for item in page.display_list.iter() {
            match item {
                DisplayItem::PushScrollOffset {
                    owner: Some(node),
                    scroll_offset,
                } if *node == port => {
                    offset = Some(scroll_offset.y);
                }
                DisplayItem::PopScrollOffset => offset = None,
                DisplayItem::SolidRect { rect, color, .. }
                    if offset.is_some_and(|y| rect.contains(Point::new(point.x, point.y + y))) =>
                {
                    painted = Some(*color);
                }
                _ => {}
            }
        }
        assert_eq!(painted, Some(expected));
    };
    check(&mut p, "first", CssColor::RED);
    for changed in [true, false] {
        eval(&mut p, "onmessage=e=>{if(e.data===0)postMessage(1,'*');else document.getElementById('x').scrollTop=80};postMessage(0,'*')");
        let render = p.pump_host_turn();
        assert_eq!(elidex_ecs::scroll_offset(&p.dom, port).y, 80.);
        assert_eq!(render, Some(changed));
        if changed {
            p.render_after_tasks();
        }
        check(&mut p, "second", CssColor::BLUE);
    }
}

#[test]
fn reading_another_documents_text_or_width_keeps_the_current_pages_color_fresh() {
    let _off = check_off();
    for read in [
        "if (getComputedStyle(other.documentElement).width !== '') throw 'width';",
        "if (other.documentElement.innerText !== 'kept') throw 'text';",
    ] {
        let mut p = page_of("<div id=x>kept</div>");
        eval(
            &mut p,
            &format!(
                "const x = document.getElementById('x');
                 const other = document.cloneNode(true);
                 x.style.color = 'blue';
                 {read}
                 if (getComputedStyle(x).color !== 'rgb(0, 0, 255)') throw 'stale color';"
            ),
        );
    }
}

#[test]
fn element_scroll_offsets_inactive_document_does_not_commit_a_temporary_shrink() {
    let _off = check_off();
    // Known gap (#11-forced-style-layout-flush-on-script-read): a parent
    // reading a same-origin frame needs the frame's own up-to-date layout.
    // This reader can only leave its last published boxes in place. The VM
    // still exposes null for contentDocument, so use a clone for isolation.
    for read in [
        "if (other.documentElement.scrollTop !== 0) throw 'clone';",
        "other.documentElement.scrollLeft = 3;",
        "node.scrollTop = {valueOf(){other.adoptNode(node);return 1}};",
    ] {
        let mut p = page_of("<div id=x style='height:80px;overflow:auto'><div style='height:240px'></div></div><div id=node>kept</div>");
        eval(&mut p, "var box=document.getElementById('x'), other=document.cloneNode(true), node=document.getElementById('node');box.scrollTop=140;if(box.scrollTop!==140)throw 'setup';");
        runs(&mut p, [0,0], &format!("box.firstElementChild.style.height='80px';{read}box.firstElementChild.style.height='240px';"));
        assert_eq!(elidex_ecs::scroll_offset(&p.dom, x_of(&p)).y, 140.);
        eval(&mut p, "if(box.scrollTop!==140)throw 'lost';");
    }
}

#[test]
fn element_scroll_offsets_recheck_the_other_axis_and_current_box() {
    let _off = check_off();
    let mut p = page_of("<div id=x style='height:80px;width:100px;overflow:auto'><div style='height:240px;width:300px'></div></div>");
    eval(&mut p, "var box=document.getElementById('x');box.scrollTop={valueOf(){box.scrollLeft=55;return 140}};");
    runs(
        &mut p,
        [0, 0],
        "for(var i=0;i<100;i++)if(box.scrollTop!==140||box.scrollLeft!==55)throw 'axes';",
    );
    eval(
        &mut p,
        r"
        box.firstElementChild.style.height='90px';
        if(box.scrollTop!==10)throw 'shrink';
        box.style.display='none';
        if(box.scrollTop!==0||box.scrollLeft!==0)throw 'no box';
    ",
    );
}
