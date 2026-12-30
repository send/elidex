//! Which edits make a frame run style and layout, which leave the published pass in use,
//! and that the page looks the same either way.
use super::check::{check_off, check_off_and_on, compare, observe, Seen, SCREEN_PASSES};
use super::reuse_tests::{eval, generated, x, READ};
use super::*;
use crate::content::test_support::glyphs;
use crate::pipeline::build_paged_pipeline;
use crate::{build_pipeline_interactive, re_render};
use elidex_ecs::{Attributes, ShadowRootMode};
use elidex_plugin::{ComputedStyle, EdgeSizes, Overflow, PageGeometry, Vector};
use elidex_render::{DisplayItem, DisplayList};
use std::time::{Duration, Instant};

pub(super) fn reusable(p: &PipelineResult) -> bool {
    Screen::from(p).current(&p.dom, FrameDuties::Done)
}

/// One frame, which runs `passes` passes of style and layout.
#[track_caller]
pub(super) fn frame(p: &mut PipelineResult, passes: u32, name: &str) {
    let before = SCREEN_PASSES.get();
    re_render(p);
    assert_eq!(SCREEN_PASSES.get() - before, passes, "{name}: passes");
}

/// One frame, after which the next would reuse the pass.
#[track_caller]
pub(super) fn ready(p: &mut PipelineResult, name: &str) {
    re_render(p);
    assert!(reusable(p), "{name}: control, a reusable pass");
}

pub(super) fn see(p: &mut PipelineResult) -> Seen {
    let root = p
        .dom
        .children_iter(p.document)
        .find(|&child| p.dom.is_element(child));
    Seen {
        observation: observe(&mut p.dom, p.document, root).expect("a published pass"),
        list: Some(format!("{:?}", p.display_list)),
    }
}

/// The page shows what a full pass on the same page shows.
#[track_caller]
pub(super) fn assert_full_pass(p: &mut PipelineResult, name: &str) {
    let shown = see(p);
    let _off = check_off();
    unpublish(&mut p.dom);
    frame(p, 1, name);
    assert_eq!(compare(&shown, &see(p)), None, "{name}: a full pass");
}

/// The boxes under `node`, named by sibling indices from the document.
fn boxes(dom: &EcsDom, node: Entity, path: &str, out: &mut Vec<String>) {
    let geometry = dom.screen_geometry().expect("a completed screen pass");
    for fragment in geometry.box_fragments(node) {
        out.push(format!("{path}: {fragment:?}"));
    }
    if let Some(root) = dom.get_shadow_root(node) {
        boxes(dom, root, &format!("{path}/shadow"), out);
    }
    for (index, child) in dom.children_iter(node).enumerate() {
        boxes(dom, child, &format!("{path}/{index}"), out);
    }
}

/// The page shows what a new page made from `html` shows after one frame.
#[track_caller]
pub(super) fn assert_new_page(p: &PipelineResult, name: &str, html: &str, css: &str) {
    let mut new_page = build_pipeline_interactive(html, css);
    re_render(&mut new_page);
    let [got, want] = [p, &new_page].map(|p| {
        let mut out = Vec::new();
        boxes(&p.dom, p.document, "", &mut out);
        (elidex_layout::screen_content_extent(&p.dom), out)
    });
    assert_eq!(got, want, "{name}: extent and boxes of a new page");
    assert_eq!(
        format!("{:?}", p.display_list),
        format!("{:?}", new_page.display_list),
        "{name}: display list of a new page"
    );
}

/// Make an edit after which the frame must run. What the frame changed, if anything.
#[track_caller]
fn runs_after(
    p: &mut PipelineResult,
    name: &str,
    edit: impl FnOnce(&mut PipelineResult),
) -> Option<String> {
    let _off = check_off();
    ready(p, name);
    let before = see(p);
    edit(p);
    assert!(!reusable(p), "{name}: the pass is still current");
    frame(p, 1, name);
    let change = compare(&before, &see(p));
    assert_full_pass(p, name);
    change
}

const VISIBLE: &str = "control, a visible edit";

const PAGE_CSS: &str = "div,hr{background:#ddd;border:0} .k{width:50px} .l{width:90px}";
const PAGE: &str = "<body><style id=s>#a{height:20px}</style>\
    <div id=p><div id=a class=k>aa</div><div id=b style='width:60px'>bb</div></div>\
    <div id=q></div><hr id=r width=70><div id=h></div><script>\
    var byId = s => document.getElementById(s);\
    var shadowText = document.createTextNode('i{display:block;height:5px;background:red}');\
    var shadow = byId('h').attachShadow({mode:'open'});\
    shadow.appendChild(document.createElement('style')).appendChild(shadowText);\
    shadow.appendChild(document.createElement('i'));</script>";

/// Each row is a name and a script. The first is also compared with a new page, made from
/// `PAGE` with `from` replaced by `to`.
fn script_edits([from, to]: [&str; 2], rows: &[(&str, &str)]) {
    assert_eq!(PAGE.matches(from).count(), 1, "{from}: control");
    for (index, &(name, script)) in rows.iter().enumerate() {
        let mut p = build_pipeline_interactive(PAGE, PAGE_CSS);
        let change = runs_after(&mut p, name, |p| eval(p, script));
        assert!(change.is_some(), "{name}: {VISIBLE}");
        if index == 0 {
            let _off = check_off();
            assert_new_page(&p, name, &PAGE.replace(from, to), PAGE_CSS);
        }
    }
}

/// C1: tree edits.
#[test]
fn a_tree_edit_runs_the_frame() {
    let insert = "byId('p').appendChild(document.createElement('div')).textContent='cc'";
    script_edits(
        [">bb</div>", ">bb</div><div>cc</div>"],
        &[
            ("insert", insert),
            ("remove", "byId('a').remove()"),
            ("move", "byId('q').appendChild(byId('a'))"),
            ("shadow root", "byId('p').attachShadow({mode:'open'})"),
        ],
    );
}

/// C2: attribute edits.
#[test]
fn an_attribute_edit_runs_the_frame() {
    script_edits(
        ["class=k", "class=k style='width:33px'"],
        &[
            ("set style", "byId('a').setAttribute('style','width:33px')"),
            ("remove style", "byId('b').removeAttribute('style')"),
            ("set class", "byId('a').setAttribute('class','l')"),
            ("remove class", "byId('a').removeAttribute('class')"),
            ("set width", "byId('r').setAttribute('width','30')"),
            ("remove width", "byId('r').removeAttribute('width')"),
        ],
    );
}

/// C3: text edits, also of style sheets.
#[test]
fn a_text_edit_runs_the_frame() {
    let set_shadow = "shadowText.data='i{display:block;height:9px;background:red}'";
    script_edits(
        [">bb</div>", ">ccc</div>"],
        &[
            ("set", "byId('b').firstChild.data='ccc'"),
            ("splice", "byId('b').firstChild.replaceData(0,1,'cc')"),
            ("set sheet", "byId('s').firstChild.data='#a{height:30px}'"),
            (
                "splice sheet",
                "byId('s').firstChild.appendData('#b{height:30px}')",
            ),
            ("set shadow sheet", set_shadow),
            (
                "splice shadow sheet",
                "shadowText.appendData('i{height:9px}')",
            ),
        ],
    );
}

const SLOT_PAGE: &str = "<body><div id=x><b id=c>cc</b></div><script>\
    var slot = document.createElement('slot');\
    document.getElementById('x').attachShadow({mode:'open',slotAssignment:'manual'})\
    .appendChild(slot);</script>";
const ASSIGN: &str = "slot.assign(document.getElementById('c'))";

/// C4: `slot.assign()`.
#[test]
fn a_slot_assignment_runs_the_frame() {
    let mut p = build_pipeline_interactive(SLOT_PAGE, "");
    let change = runs_after(&mut p, "assign", |p| eval(p, ASSIGN));
    assert!(change.is_some(), "{VISIBLE}");
}

/// Reject a removal, which starts a recovery. It stays pending, because the shadow host
/// `host` names itself as its root. Nothing here is connected.
fn leave_a_recovery_pending(dom: &mut EcsDom) {
    let [host, parent, child] = ["section", "article", "b"]
        .map(|tag| dom.create_element_ownerless_fixture(tag, Attributes::default()));
    assert!(dom.append_child(parent, child));
    dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
    dom.set_shadow_redirect_fixture(host, host);
    dom.set_slot_predecessor_fixture(child, Some(child));
    assert!(!dom.remove_child(parent, child));
}

/// C4, while a recovery is pending: the assignment then takes the world-wide sweep
/// instead of its host's version.
#[test]
fn a_slot_assignment_during_a_pending_recovery_runs_the_frame() {
    let mut p = build_pipeline_interactive(SLOT_PAGE, "");
    leave_a_recovery_pending(&mut p.dom);
    let change = runs_after(&mut p, "assign", |p| {
        let sweeps = p.dom.projection_recovery_sweeps_fixture();
        eval(p, ASSIGN);
        // Only a pending recovery makes an assignment sweep.
        assert!(
            p.dom.projection_recovery_sweeps_fixture() > sweeps,
            "control: the recovery was still pending"
        );
    });
    assert!(change.is_some(), "{VISIBLE}");
}

/// Write a component of `#x`. No revision counts the write, so only the row of that
/// component can refuse the reuse. What the frame changed, if anything.
#[track_caller]
fn component_edit(
    name: &str,
    mut p: PipelineResult,
    edit: impl FnOnce(&mut PipelineResult, Entity),
) -> Option<String> {
    let target = x(&p);
    runs_after(&mut p, name, |p| {
        let revision = p.dom.authored_revision();
        edit(p, target);
        assert_eq!(p.dom.authored_revision(), revision, "{name}: control");
    })
}

/// C5: an element state.
#[test]
fn a_hover_bit_runs_the_frame() {
    let css = "#x{width:10px} #x:hover{width:80px}";
    let p = build_pipeline_interactive("<body><div id=x>ok</div>", css);
    let change = component_edit("hover", p, |p, x| {
        let state = ElementState(ElementState::HOVER);
        p.dom.world_mut().insert_one(x, state).unwrap();
    });
    assert!(change.is_some(), "{VISIBLE}");
}

/// C6: a custom element becomes defined.
#[test]
fn a_defined_custom_element_runs_the_frame() {
    let css = "x-box{display:block;width:10px} x-box:defined{width:80px}";
    let p = build_pipeline_interactive("<body><x-box id=x></x-box>", css);
    let change = component_edit("defined", p, |p, x| {
        let state = CustomElementState::custom("x-box");
        p.dom.world_mut().insert_one(x, state).unwrap();
    });
    assert!(change.is_some(), "{VISIBLE}");
}

/// C7: the intrinsic size of a control.
#[test]
fn textarea_rows_run_the_frame() {
    let p = build_pipeline_interactive("<body><textarea id=x></textarea>", "");
    let change = component_edit("rows", p, |p, x| {
        let world = p.dom.world_mut();
        world.get::<&mut FormControlState>(x).unwrap().rows += 1;
    });
    assert!(change.is_some(), "{VISIBLE}");
}

/// C7: the kind of a control, at an equal size.
#[test]
fn a_control_kind_of_equal_size_runs_the_frame() {
    let p = build_pipeline_interactive("<body><input id=x value=ab>", "");
    let _ = component_edit("kind", p, |p, x| {
        let world = p.dom.world_mut();
        let mut control = world.get::<&mut FormControlState>(x).unwrap();
        assert_eq!(control.kind, FormControlKind::TextInput, "control");
        let size = elidex_form::form_intrinsic_size(&control);
        control.kind = FormControlKind::Password;
        assert_eq!(elidex_form::form_intrinsic_size(&control), size, "control");
    });
}

/// C8: the size of a frame element.
#[test]
fn an_iframe_width_runs_the_frame() {
    let p = build_pipeline_interactive("<body><iframe id=x></iframe>", "");
    let change = component_edit("iframe width", p, |p, x| {
        p.dom.world_mut().get::<&mut IframeData>(x).unwrap().width += 1;
    });
    assert!(change.is_some(), "{VISIBLE}");
}

/// C9: the size of an image, and its removal.
#[test]
fn an_image_size_runs_the_frame() {
    let set = |p: &mut PipelineResult, x: Entity, [width, height]: [u32; 2]| {
        let bytes = usize::try_from(width * height * 4).unwrap();
        let image = ImageData {
            width,
            height,
            pixels: vec![0; bytes].into(),
        };
        p.dom.set_image_fixture(x, Some(image));
    };
    for (name, size) in [
        ("wider", Some([2, 1])),
        ("higher", Some([1, 2])),
        ("removed", None),
    ] {
        let mut p = build_pipeline_interactive("<body><img id=x>", "");
        let target = x(&p);
        set(&mut p, target, [1, 1]);
        let change = component_edit(name, p, |p, x| {
            if let Some(size) = size {
                set(p, x, size);
            } else {
                p.dom.set_image_fixture(x, None);
            }
        });
        assert!(change.is_some(), "{name}: {VISIBLE}");
    }
}

/// `edit` changes one half of the linked sheet of `#x`.
#[track_caller]
fn link_edit(name: &str, edit: fn(&mut LinkStylesheet)) -> Option<String> {
    let html = "<link rel=stylesheet id=x><body><div>ok</div>";
    let mut p = build_pipeline_interactive(html, "");
    let sheet = LinkStylesheet {
        source: "div{width:17px}".into(),
        href: "sheet.css".into(),
        version: 1,
    };
    let target = x(&p);
    p.dom.world_mut().insert_one(target, sheet).unwrap();
    component_edit(name, p, |p, x| {
        edit(&mut p.dom.world_mut().get::<&mut LinkStylesheet>(x).unwrap());
    })
}

/// C10: another source with the same version.
#[test]
fn a_linked_source_of_equal_version_runs_the_frame() {
    let change = link_edit("source", |sheet| sheet.source = "div{width:42px}".into());
    assert!(change.is_some(), "{VISIBLE}");
}

/// C10: another version of the same source.
#[test]
fn a_linked_version_of_equal_source_runs_the_frame() {
    let _ = link_edit("version", |sheet| sheet.version += 1);
}

/// C11: scripting is disabled.
#[test]
fn disabled_scripting_runs_the_frame() {
    let p = build_pipeline_interactive("<body><noscript id=x>ok</noscript>", "");
    let change = component_edit("scripting", p, |p, _| {
        let mark = elidex_style::ua::ScriptingDisabled;
        p.dom.world_mut().insert_one(p.document, mark).unwrap();
    });
    assert!(change.is_some(), "{VISIBLE}");
}

type ScreenEdit = (&'static str, fn(&mut Screen));

/// An edit of each value of `Screen` alone.
pub(super) const SCREEN_EDITS: [ScreenEdit; 6] = [
    ("viewport", |s| s.viewport.width += 1.),
    ("scale", |s| s.media.resolution_dppx += 1.),
    ("colour scheme", |s| {
        s.media.color_scheme = elidex_css::media::ColorScheme::Dark;
    }),
    ("engine mode", |s| s.mode = EngineMode::BrowserCore),
    ("fonts", |s| {
        s.fonts = Arc::new(FontDatabase::from_fixtures(&[], "fixture"));
    }),
    ("registry", |s| {
        s.registry = Arc::new(crate::create_css_property_registry());
    }),
];

/// C12: each value of `Screen` alone. A frame makes its own `Screen`, so none runs here.
#[test]
fn each_screen_value_refuses_the_reuse() {
    let mut p = build_pipeline_interactive("<body><div>ok</div>", "");
    ready(&mut p, "screen");
    let screen = Screen::from(&p);
    let mut reused = SCREEN_EDITS.to_vec();
    reused.retain(|(_, edit)| {
        let mut changed = screen.clone();
        edit(&mut changed);
        changed.current(&p.dom, FrameDuties::Done)
    });
    let reused: Vec<_> = reused.iter().map(|(name, _)| *name).collect();
    assert!(reused.is_empty(), "{reused:?}");
}

const GENERATED_PAGE: &str = "<body><div id=x></div>";
const GENERATED_CSS: &str = "#x::before{content:'a'}";
const REMOVE_GENERATED: &str = "document.getElementById('x').replaceChildren()";

/// G1, the frame: script removes a generated node, which no authored revision counts.
#[test]
fn a_frame_makes_a_removed_generated_node_again() {
    let mut p = build_pipeline_interactive(GENERATED_PAGE, GENERATED_CSS);
    let change = runs_after(&mut p, "removed", |p| {
        assert_eq!(generated(&p.dom), [true], "control");
        let revision = p.dom.authored_revision();
        eval(p, REMOVE_GENERATED);
        assert_eq!(generated(&p.dom), [false], "control: removed");
        assert_eq!(p.dom.authored_revision(), revision, "control");
    });
    assert_eq!(change, None, "the page is as it was");
    let _off = check_off();
    assert_new_page(&p, "removed", GENERATED_PAGE, GENERATED_CSS);
}

/// G1c: with the check on, a frame and a read reuse a pass while a detached generated
/// node is in the world.
#[test]
fn a_checked_reuse_leaves_detached_generated_nodes_out() {
    let mut p = build_pipeline_interactive(GENERATED_PAGE, GENERATED_CSS);
    ready(&mut p, "detached");
    eval(&mut p, REMOVE_GENERATED);
    frame(&mut p, 1, "the frame after the removal");
    assert_eq!(generated(&p.dom), [false, true], "control: one is detached");
    frame(&mut p, 0, "the next frame");
    let passes = SCREEN_PASSES.get();
    eval(&mut p, READ);
    assert_eq!(SCREEN_PASSES.get(), passes, "the read");
}

/// P1, the frame: after a print without a page area, which writes only styles, the frame
/// brings the screen's styles back.
#[test]
fn the_frame_after_a_print_runs() {
    let mut p = build_pipeline_interactive(
        "<body><div id=x>ok</div>",
        "@media print{#x{color:red;width:10px}}",
    );
    let change = runs_after(&mut p, "print", |p| {
        let counters = (p.dom.authored_revision(), p.dom.generated_revision());
        let sheets = p.print_sheets();
        let device = PageGeometry {
            sheet: Size::new(400., 600.),
            margins: EdgeSizes::uniform(400.),
        };
        let color = |p: &PipelineResult| style(p, |style| style.color);
        let screen_color = color(p);
        let _ = build_paged_pipeline(&mut p.dom, &sheets, &p.font_db, device, p.engine_mode);
        assert_ne!(color(p), screen_color, "control: print wrote its styles");
        assert_eq!(
            (p.dom.authored_revision(), p.dom.generated_revision()),
            counters,
            "control"
        );
    });
    assert_eq!(change, None, "the screen is as before the print");
}

/// `script` turns the page `before` into the page `after`: the frame that runs and the
/// one that reuses its pass both show the new page.
fn leaves_no_old_output(name: &str, css: &str, before: &str, script: &str, after: &str) {
    check_off_and_on(|| {
        let mut p = build_pipeline_interactive(before, css);
        ready(&mut p, name);
        eval(&mut p, script);
        for passes in [1, 0] {
            frame(&mut p, passes, name);
            assert_new_page(&p, &format!("{name}, {passes} passes"), after, css);
        }
    });
}

const SET_CLASS: &str = "document.getElementById('x').setAttribute('class','k')";
const REMOVE_CLASS: &str = "document.getElementById('x').removeAttribute('class')";

/// The page with and without the class `k` on `#x`, in both directions.
fn class_leaves_no_old_output(css: &str, with: &str) {
    let without = with.replace(" class=k", "");
    assert_ne!(with, without, "control");
    leaves_no_old_output("remove", css, with, REMOVE_CLASS, &without);
    leaves_no_old_output("add", css, &without, SET_CLASS, with);
}

/// S1: `dir=auto` does not see right-to-left generated text of the pass before.
#[test]
fn auto_direction_reads_no_old_generated_text() {
    class_leaves_no_old_output(
        ".k::before{content:'\u{5d0}'} #x{width:50px;height:20px;background:red}",
        "<body><div dir=auto><div id=x class=k></div></div>",
    );
}

/// S2: `:empty` does not see the generated node of the pass before.
#[test]
fn empty_reads_no_old_generated_node() {
    class_leaves_no_old_output(
        "i{display:block;height:20px;width:20px;background:red} .k::before{content:'x'}\
         i:nth-last-child(1 of :empty){width:50px}",
        "<body><div><i></i><i id=x class=k></i></div>",
    );
}

/// A child of a relative box changes its style from `before` to `after`.
fn style_leaves_no_old_output(before: &str, after: &str) {
    let html = |style: &str| {
        format!(
            "<body><div style='position:relative;top:10px'>\
             <div id=x style='{style}'>text</div></div>"
        )
    };
    let script = format!("document.getElementById('x').setAttribute('style','{after}')");
    leaves_no_old_output(after, "", &html(before), &script, &html(after));
}

/// S3: a box that is gone counts for no extent and is not moved again.
#[test]
fn contents_leaves_no_old_box() {
    style_leaves_no_old_output("height:5000px", "height:5000px;display:contents");
}

/// S4: the lines of a block that became a flex container are not painted or moved.
#[test]
fn flex_leaves_no_old_lines() {
    style_leaves_no_old_output("", "display:flex");
}

/// U1: nothing changed. G1b: the generated nodes that a pass makes do not refuse the reuse
/// of that pass.
#[test]
fn an_unchanged_page_is_reused() {
    check_off_and_on(|| {
        for (name, html, css) in [
            ("U1", PAGE, PAGE_CSS),
            ("G1b", GENERATED_PAGE, GENERATED_CSS),
        ] {
            let mut p = build_pipeline_interactive(html, css);
            ready(&mut p, name);
            frame(&mut p, 0, name);
            assert_full_pass(&mut p, name);
        }
    });
}

struct PaintRow {
    name: &'static str,
    html: &'static str,
    setup: &'static str,
    act: fn(&mut PipelineResult),
    /// Whether the second list shows what `act` did to the first.
    shown: fn(&DisplayList, &DisplayList) -> bool,
}

fn rects(list: &DisplayList) -> usize {
    list.iter()
        .filter(|item| matches!(item, DisplayItem::SolidRect { .. }))
        .count()
}

fn scrolled_to(list: &DisplayList, offset: Vector) -> bool {
    list.iter().any(|item| {
        matches!(item, DisplayItem::PushScrollOffset { scroll_offset } if *scroll_offset == offset)
    })
}

/// U2: typing, the caret and scrolling only paint.
#[test]
fn typing_caret_and_scroll_reuse_the_pass() {
    // The default family `serif` has no font on the Linux CI, and text without a font is
    // not painted.
    const INPUT: &str = "<body><input id=x value=ab \
        style='font-family:Arial,Liberation Sans,DejaVu Sans,Noto Sans'>";
    const FOCUS: &str = "document.getElementById('x').focus()";
    let rows = [
        PaintRow {
            name: "typing",
            html: INPUT,
            setup: FOCUS,
            act: |p| {
                let target = x(p);
                let edit = elidex_form::apply_user_edit(&mut p.dom, target, |control| {
                    elidex_form::form_control_key_input_action(control, "c", "KeyC")
                });
                assert!(edit.is_some_and(|edit| edit.changed), "control");
            },
            shown: |before, after| glyphs(after) == glyphs(before) + 1,
        },
        PaintRow {
            name: "caret blink",
            html: INPUT,
            setup: FOCUS,
            act: |p| p.caret_visible = false,
            shown: |before, after| rects(after) + 1 == rects(before),
        },
        PaintRow {
            name: "scroll",
            html: "<body>\
                <div style='position:fixed;top:0;width:10px;height:10px;background:red'></div>\
                <div style='position:sticky;top:0;height:10px;background:blue'></div>\
                <div style='height:3000px'></div>",
            setup: "",
            act: |p| p.scroll_offset = Vector::new(0., 50.),
            shown: |before, after| {
                let offset = Vector::new(0., 50.);
                !scrolled_to(before, offset) && scrolled_to(after, offset)
            },
        },
    ];
    check_off_and_on(|| {
        for row in &rows {
            let mut p = build_pipeline_interactive(row.html, "");
            eval(&mut p, row.setup);
            ready(&mut p, row.name);
            let before = p.display_list.clone();
            (row.act)(&mut p);
            frame(&mut p, 0, row.name);
            assert!((row.shown)(&before, &p.display_list), "{}", row.name);
            assert_full_pass(&mut p, row.name);
        }
    });
}

#[test]
fn replacing_an_image_at_equal_size_repaints_without_layout() {
    check_off_and_on(|| {
        let mut p = build_pipeline_interactive("<body><img id=x>", "");
        let target = x(&p);
        let replace = |p: &mut PipelineResult, value: u8| {
            p.dom.set_image_fixture(
                target,
                Some(ImageData {
                    width: 2,
                    height: 2,
                    pixels: vec![value; 16].into(),
                }),
            );
        };
        let drawn = |p: &PipelineResult| {
            p.display_list
                .iter()
                .find_map(|item| match item {
                    DisplayItem::Image { pixels, .. } => Some(pixels.id()),
                    _ => None,
                })
                .unwrap()
        };
        replace(&mut p, 1);
        ready(&mut p, "img");
        let first = drawn(&p);
        replace(&mut p, 2);
        frame(&mut p, 0, "img");
        assert_ne!(first, drawn(&p));
        assert_eq!(
            drawn(&p),
            p.dom.image_for_paint(target).unwrap().pixels.id()
        );
        assert_full_pass(&mut p, "img");
    });
}

#[test]
fn canvas_size_and_presence_invalidate_the_pass_independently_of_img() {
    let mut p = build_pipeline_interactive("<body><img id=i><canvas id=x></canvas>", "");
    let img = p.dom.find_by_id(p.document, "i").unwrap();
    let canvas = x(&p);
    let bitmap = |width: u32, height: u32| ImageData {
        width,
        height,
        pixels: vec![0; usize::try_from(width * height * 4).unwrap()].into(),
    };
    p.dom.set_image_fixture(img, Some(bitmap(1, 1)));
    for size in [Some((1, 1)), Some((2, 1)), Some((2, 2)), None] {
        let change = runs_after(&mut p, "canvas dimensions", |p| {
            if let Some((w, h)) = size {
                p.dom.world_mut().insert_one(canvas, bitmap(w, h)).unwrap();
            } else {
                p.dom.world_mut().remove_one::<ImageData>(canvas).unwrap();
            }
        });
        assert!(change.is_some(), "{VISIBLE}");
        assert_eq!(p.dom.image_dimensions(img), Some((1, 1)));
    }
}

/// U3: a canvas draws at the same size.
#[test]
fn a_canvas_draw_reuses_the_pass() {
    let pixels = |p: &PipelineResult| -> Vec<Vec<u8>> {
        p.display_list
            .iter()
            .filter_map(|item| match item {
                DisplayItem::Image { pixels, .. } => Some(pixels.data().to_vec()),
                _ => None,
            })
            .collect()
    };
    check_off_and_on(|| {
        let mut p = build_pipeline_interactive("<body><canvas id=x width=4 height=4></canvas>", "");
        // A context is good for one script turn only
        // (`#11-canvas-context-identity-across-batches-and-documents`).
        let draw = |p: &mut PipelineResult, width: u32| {
            let context = "document.getElementById('x').getContext('2d')";
            eval(p, &format!("{context}.fillRect(0,0,{width},4)"));
            p.sync_dirty_canvases();
        };
        draw(&mut p, 2);
        ready(&mut p, "canvas");
        let before = pixels(&p);
        assert_eq!(before.len(), 1, "control: one picture");
        draw(&mut p, 4);
        frame(&mut p, 0, "canvas");
        let after = pixels(&p);
        assert_eq!(after.len(), 1);
        assert_ne!(after, before, "the new pixels");
        assert_full_pass(&mut p, "canvas");
    });
}

const FADE_CSS: &str = "#x{width:100px;opacity:0;transition:opacity 1s linear} #x.k{opacity:1}";

fn style<T>(p: &PipelineResult, value: impl Fn(&ComputedStyle) -> T) -> T {
    value(&p.dom.world().get::<&ComputedStyle>(x(p)).unwrap())
}

#[track_caller]
pub(super) fn assert_opacity(p: &PipelineResult, expected: f32, name: &str) {
    let opacity = style(p, |style| style.opacity);
    assert!(
        (opacity - expected).abs() < 1e-4,
        "{name}: opacity {opacity}, expected {expected}"
    );
}

/// A page after a frame, and the time at which its document's clock stands.
#[track_caller]
pub(super) fn timed_page(html: &str, css: &str) -> (PipelineResult, Instant) {
    let mut p = build_pipeline_interactive(html, css);
    let now = Instant::now();
    p.advance_animation_frame(now);
    ready(&mut p, "timed page");
    (p, now)
}

/// The transitions and animations on `#x`.
pub(super) fn effects(p: &PipelineResult) -> (usize, usize) {
    p.dom
        .world()
        .get::<&ActiveAnimations>(x(p))
        .map_or((0, 0), |e| {
            (e.active_transitions().len(), e.active_animations().len())
        })
}

/// The frame just made started the transition of `FADE_CSS` at opacity 0.
#[track_caller]
fn assert_fades_from_zero(p: &mut PipelineResult, now: Instant, name: &str) {
    assert_eq!(effects(p), (1, 0), "{name}: one transition");
    assert_opacity(p, 0., name);
    p.advance_animation_frame(now + Duration::from_millis(500));
    re_render(p);
    assert_opacity(p, 0.5, name);
}

/// The published pass is that of a read.
#[track_caller]
pub(super) fn assert_read_pass(p: &PipelineResult) {
    assert!(
        Screen::from(p).current(&p.dom, FrameDuties::Open),
        "control: the read published its pass"
    );
    assert!(!reusable(p), "the pass of a read is no frame's");
}

/// F1: a frame does not take the pass of a layout read, which starts no transition.
#[test]
fn a_transition_starts_after_a_read() {
    let _off = check_off();
    let (mut p, now) = timed_page(GENERATED_PAGE, FADE_CSS);
    eval(&mut p, &format!("{SET_CLASS}; {READ}"));
    assert_read_pass(&p);
    frame(&mut p, 1, "read");
    assert_fades_from_zero(&mut p, now, "read");
}

/// F2: the same for an animation and for the overflow of the viewport.
#[test]
fn an_animation_and_the_viewport_overflow_follow_a_read() {
    let _off = check_off();
    let (mut p, _) = timed_page(
        GENERATED_PAGE,
        "@keyframes z{from{opacity:0} to{opacity:1}} .k{animation-name:z;animation-duration:1s}",
    );
    assert_ne!(p.viewport_overflow.overflow_x, Overflow::Hidden, "control");
    eval(
        &mut p,
        &format!(
            "{SET_CLASS}; document.documentElement.setAttribute('style','overflow:hidden'); {READ}"
        ),
    );
    assert_read_pass(&p);
    assert_eq!(effects(&p), (0, 0), "control: the read starts nothing");
    frame(&mut p, 1, "read");
    assert_eq!(effects(&p), (0, 1), "one animation");
    assert_eq!(p.viewport_overflow.overflow_x, Overflow::Hidden);
}

/// F3: a second read, which reuses the pass of the first, does not make it a frame's.
#[test]
fn a_transition_starts_after_a_read_hit() {
    let _off = check_off();
    let (mut p, now) = timed_page(GENERATED_PAGE, FADE_CSS);
    let passes = SCREEN_PASSES.get();
    eval(&mut p, &format!("{SET_CLASS}; {READ}; {READ}"));
    assert_eq!(SCREEN_PASSES.get(), passes + 1, "control: the second hit");
    assert_read_pass(&p);
    frame(&mut p, 1, "two reads");
    assert_fades_from_zero(&mut p, now, "two reads");
}

/// F4: the first frame after the load reuses the initial pass.
#[test]
fn the_first_frame_reuses_the_initial_pass() {
    check_off_and_on(|| {
        let mut p = build_pipeline_interactive(PAGE, PAGE_CSS);
        frame(&mut p, 0, "first frame");
        assert_full_pass(&mut p, "first frame");
    });
}

/// F5: a baseline that a read captured is still right after a reused frame.
#[test]
fn a_transition_after_a_reused_frame_starts_from_the_published_value() {
    check_off_and_on(|| {
        let (mut p, now) = timed_page(GENERATED_PAGE, FADE_CSS);
        eval(&mut p, READ);
        assert!(
            p.dom
                .world()
                .get::<&crate::animation::BeforeChange>(x(&p))
                .is_ok(),
            "control: the read captured a baseline"
        );
        frame(&mut p, 0, "after the read");
        eval(&mut p, SET_CLASS);
        frame(&mut p, 1, "after the edit");
        assert_fades_from_zero(&mut p, now, "after the edit");
    });
}

/// Run the transition of `FADE_CSS` to its end. The last frame before the end painted a
/// sampled value.
fn faded_page(setup: &str) -> PipelineResult {
    let (mut p, now) = timed_page(GENERATED_PAGE, FADE_CSS);
    eval(&mut p, &format!("{setup}; {SET_CLASS}"));
    frame(&mut p, 1, "start");
    assert_fades_from_zero(&mut p, now, "running");
    p.advance_animation_frame(now + Duration::from_millis(1100));
    assert_eq!(effects(&p), (0, 0), "control: the transition ended");
    p
}

/// A1: the frame after the end of a transition paints the base value.
#[test]
fn the_frame_after_a_transition_runs() {
    let _off = check_off();
    let mut p = faded_page("");
    frame(&mut p, 1, "ended");
    assert_opacity(&p, 1., "ended");
    assert_full_pass(&mut p, "ended");
}

/// A2: the same, where a listener for the end reads layout and so publishes a pass.
#[test]
fn the_frame_after_a_transition_with_a_reading_listener_runs() {
    let _off = check_off();
    let mut p = faded_page(&format!(
        "document.getElementById('x').addEventListener('transitionend', () => {{ {READ} }})"
    ));
    assert_read_pass(&p);
    frame(&mut p, 1, "ended");
    assert_opacity(&p, 1., "ended");
    assert_full_pass(&mut p, "ended");
}

/// A3: an effect that does not move now still makes every frame run.
#[test]
fn a_delayed_paused_or_filling_effect_runs_each_frame() {
    let _off = check_off();
    for (name, animation, millis) in [
        ("delayed", "z 1s linear 100s", 10),
        ("paused", "z 1s linear paused", 10),
        ("filling", "z 1s linear forwards", 2000),
    ] {
        let (mut p, now) = timed_page(
            GENERATED_PAGE,
            &format!(
                "@keyframes z{{from{{opacity:0}} to{{opacity:.5}}}} .k{{animation:{animation}}}"
            ),
        );
        eval(&mut p, SET_CLASS);
        frame(&mut p, 1, name);
        p.advance_animation_frame(now + Duration::from_millis(millis));
        for _ in 0..2 {
            assert_eq!(effects(&p), (0, 1), "{name}: control, one effect");
            assert!(!reusable(&p), "{name}");
            frame(&mut p, 1, name);
        }
    }
}

/// K4: with the check on, the frame after a checked read hit reuses the pass.
#[test]
fn a_frame_after_a_checked_read_hit_is_reused() {
    let mut p = build_pipeline_interactive("<body><div id=x>ok</div>", GENERATED_CSS);
    ready(&mut p, "read hit");
    let passes = SCREEN_PASSES.get();
    eval(&mut p, READ);
    assert_eq!(SCREEN_PASSES.get(), passes, "control: a read hit");
    frame(&mut p, 0, "the frame after the read hit");
    assert!(reusable(&p), "the check keeps the duties of the pass");
}

#[test]
fn a_later_pass_with_more_room_revisits_the_layout() {
    use elidex_stack::test_seam::with_rendering_space;
    let _off = check_off();
    let mut p = build_pipeline_interactive("<div id=x>one</div>", "");
    ready(&mut p, "initial");
    eval(&mut p, "document.getElementById('x').style.width='47px'");
    with_rendering_space(0, 0, || {
        frame(&mut p, 1, "changed");
        assert!(elidex_layout::partial_layout(&p.dom, p.document));
        assert!(p.dom.published_screen_generation().is_some());
        frame(&mut p, 0, "same entry");
    });
    frame(&mut p, 1, "more room");
    assert!(!elidex_layout::partial_layout(&p.dom, p.document));
    assert_eq!(
        p.dom
            .world()
            .get::<&elidex_plugin::LayoutBox>(x(&p))
            .unwrap()
            .content
            .size
            .width,
        47.
    );
    with_rendering_space(0, 0, || frame(&mut p, 0, "keep complete layout"));
}

#[test]
fn a_partial_pass_uses_the_update_entry_across_a_bucket_boundary() {
    const UNIT: usize = 64 * 1024;
    use elidex_stack::test_seam::with_rendering_space;
    let _off = check_off();
    let mut p = build_pipeline_interactive("<div id=x>one</div>", "");
    ready(&mut p, "initial");
    eval(&mut p, "document.getElementById('x').style.width='47px'");
    let screen = Screen::from(&p);
    let entry = with_rendering_space(0, UNIT, elidex_layout::LayoutEntry::capture);
    with_rendering_space(0, UNIT - 1, || {
        assert_eq!(
            crate::style_and_layout(&mut p, &screen, entry),
            LayoutRun::Ran
        );
    });
    assert!(elidex_layout::partial_layout(&p.dom, p.document));
    with_rendering_space(0, 2 * UNIT, || {
        assert!(screen.current_at(&p.dom, FrameDuties::Done, entry));
        assert_eq!(
            crate::style_and_layout(&mut p, &screen, entry),
            LayoutRun::Kept
        );
        assert!(!Screen::from(&p).current(&p.dom, FrameDuties::Done));
    });
    with_rendering_space(0, 2 * UNIT - 1, || frame(&mut p, 0, "same bucket"));
    frame(&mut p, 1, "recovered");
}
