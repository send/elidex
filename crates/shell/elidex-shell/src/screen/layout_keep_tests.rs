//! When a pass that ran style keeps the boxes of the last publication, when it lays out, and
//! that the page looks the same either way.
use super::check::{check_off, check_off_and_on, LAYOUT_RUNS, SCREEN_PASSES};
use super::frame_reuse_tests::{
    assert_full_pass, assert_new_page, assert_opacity, assert_read_pass, effects, frame, ready,
    reusable, see, timed_page, SCREEN_EDITS,
};
use super::reuse_tests::{eval, x, READ};
use super::*;
use crate::{build_pipeline_interactive, re_render};
use elidex_ecs::{Placement, PseudoElementMarker, TextContent};
use elidex_plugin::{ComputedStyle, LayoutBox, Overflow, Rect};
use std::sync::atomic::Ordering;
use std::time::Duration;

type Act<'a> = (&'a str, &'a dyn Fn(&mut PipelineResult));
type FrameEdit = fn(&mut IframeData);
type Edit = fn(&mut PipelineResult);
type PutPixels = fn(&mut PipelineResult, u8);

fn counts() -> (u32, u32) {
    (SCREEN_PASSES.get(), LAYOUT_RUNS.get())
}

/// `act` runs `passes` passes, of which `layouts` lay out.
#[track_caller]
fn runs(
    p: &mut PipelineResult,
    [passes, layouts]: [u32; 2],
    name: &str,
    act: impl FnOnce(&mut PipelineResult),
) {
    let before = counts();
    act(p);
    let after = counts();
    assert_eq!(
        (after.0 - before.0, after.1 - before.1),
        (passes, layouts),
        "{name}: passes, layouts"
    );
}

/// One frame that runs style and keeps the boxes.
#[track_caller]
fn keeps(p: &mut PipelineResult, name: &str) {
    runs(p, [1, 0], name, re_render);
}

/// One frame that runs style and layout.
#[track_caller]
fn lays_out(p: &mut PipelineResult, name: &str) {
    runs(p, [1, 1], name, re_render);
}

/// Run each prefix of `acts` on a page of its own, with the check off and on. The full pass
/// comes only after the last act of a prefix, because it would repair what the next act is
/// to find.
fn each_prefix(page: impl Fn() -> PipelineResult, acts: &[Act<'_>]) {
    check_off_and_on(|| {
        for end in 1..=acts.len() {
            let mut p = page();
            ready(&mut p, "first frame");
            for (_, act) in &acts[..end] {
                act(&mut p);
            }
            assert_full_pass(&mut p, acts[end - 1].0);
        }
    });
}

fn by_id(p: &PipelineResult, id: &str) -> Entity {
    p.dom.find_by_id(p.document, id).unwrap()
}

/// Replace the state bits of `#id`. No revision counts the write.
fn set_state(p: &mut PipelineResult, id: &str, bits: u16) {
    let node = by_id(p, id);
    p.dom
        .world_mut()
        .insert_one(node, ElementState(bits))
        .unwrap();
}

/// The hover bit on `#x`, which no rule reads unless the cell says so.
fn hover(p: &mut PipelineResult) {
    set_state(p, "x", HOVER);
}

const HOVER: u16 = ElementState::HOVER;

fn published(p: &PipelineResult) -> bool {
    p.dom.world().get::<&Published>(p.document).is_ok()
}

/// L1: a state that no matching rule reads. The frame publishes the boxes with the new
/// states, so the next frame and a read reuse the whole pass.
#[test]
fn a_state_without_a_matching_rule_keeps_layout() {
    let css = "b:hover{color:red}";
    let text = "<body><div id=x>ok</div><b>b</b>";
    for (name, html, bits) in [
        ("hover", text, ElementState::HOVER),
        ("active", text, ElementState::ACTIVE),
        ("focus", "<body><input id=x value=ab>", ElementState::FOCUS),
    ] {
        let page = || {
            let mut p = build_pipeline_interactive(html, css);
            // A new page has no focus and so no caret.
            p.caret_visible = false;
            p
        };
        let new_page = |p: &PipelineResult| assert_new_page(p, name, html, css);
        each_prefix(
            page,
            &[
                (name, &|p| {
                    set_state(p, "x", bits);
                    keeps(p, name);
                    new_page(p);
                }),
                ("the next frame", &|p| {
                    runs(p, [0, 0], name, re_render);
                    new_page(p);
                }),
                ("a read", &|p| {
                    runs(p, [0, 0], name, |p| eval(p, READ));
                    new_page(p);
                }),
            ],
        );
    }
}

/// L4: the propagation to the viewport writes the overflow of the root back in every pass.
#[test]
fn an_overflow_that_goes_to_the_viewport_keeps_layout() {
    for (css, id) in [
        ("html{overflow:hidden}", "x"),
        ("html:hover{overflow:hidden}", "h"),
    ] {
        each_prefix(
            || build_pipeline_interactive("<html id=h><body><div id=x>ok</div>", css),
            &[(css, &|p| {
                let before = p.viewport_overflow.overflow_x;
                assert_eq!(before == Overflow::Hidden, id == "x", "{css}: control");
                set_state(p, id, HOVER);
                keeps(p, css);
                assert_eq!(p.viewport_overflow.overflow_x, Overflow::Hidden, "{css}");
            })],
        );
    }
}

/// L10b: the frame that keeps layout still does the work of a frame.
#[test]
fn a_kept_layout_skips_no_duty_of_the_frame() {
    check_off_and_on(|| {
        for start in [false, true] {
            let (mut p, now) = timed_page(
                "<body><div id=x>ok</div>",
                "#x:hover{transition:opacity 1s linear}",
            );
            let number = |p: &PipelineResult| p.transition_generation.load(Ordering::Relaxed);
            let before = number(&p);
            hover(&mut p);
            keeps(&mut p, "a new transition property");
            assert_eq!(number(&p), before + 1, "the frame looked for transitions");
            if !start {
                assert_full_pass(&mut p, "a new transition property");
                continue;
            }
            eval(&mut p, "document.getElementById('x').style.opacity = '0'");
            lays_out(&mut p, "start");
            assert_eq!(effects(&p), (1, 0), "one transition");
            assert_opacity(&p, 1., "start");
            p.advance_animation_frame(now + Duration::from_millis(500));
            re_render(&mut p);
            assert_opacity(&p, 0.5, "halfway");
        }
    });
}

const WIDER: &str = "document.getElementById('x').setAttribute('style','width:33px')";

/// L11: the frame after a read runs style for its duties and keeps the boxes of the read.
#[test]
fn the_frame_after_a_read_keeps_its_layout() {
    each_prefix(
        || build_pipeline_interactive("<body><div id=x>ok</div>", ""),
        &[
            ("read", &|p| {
                runs(p, [1, 1], "read", |p| eval(p, &format!("{WIDER}; {READ}")));
                assert_read_pass(p);
            }),
            ("frame", &|p| keeps(p, "frame")),
            ("next frame", &|p| {
                runs(p, [0, 0], "next frame", re_render);
            }),
        ],
    );
}

/// L11b: a read keeps layout as well, and so does the frame after it.
#[test]
fn a_read_keeps_layout() {
    each_prefix(
        || build_pipeline_interactive("<body><div id=x>ok</div>", ""),
        &[
            ("read", &|p| {
                hover(p);
                runs(p, [1, 0], "read", |p| eval(p, READ));
                assert_read_pass(p);
            }),
            ("frame", &|p| keeps(p, "frame")),
        ],
    );
}

/// L13: the rectangles of an inline box of several lines stay.
#[test]
fn a_kept_layout_keeps_the_rectangles_of_an_inline_box() {
    const HTML: &str = "<body><div style='width:1px;\
        font-family:Arial,Liberation Sans,DejaVu Sans,Noto Sans'><span id=x>aa bb cc</span></div>";
    let rects = |p: &PipelineResult| -> Vec<Rect> { p.dom.inline_rects(x(p), None).unwrap() };
    each_prefix(
        || build_pipeline_interactive(HTML, ""),
        &[("lines", &|p| {
            hover(p);
            keeps(p, "lines");
            let mut new_page = build_pipeline_interactive(HTML, "");
            re_render(&mut new_page);
            assert_eq!(rects(p).len(), 3, "one for each line");
            assert_eq!(rects(p), rects(&new_page), "those of a new page");
        })],
    );
}

const LOADING_READ: &str = "<body><div id=x>ok</div>\
    <script>void getComputedStyle(document.getElementById('x')).width</script>";
const LOADING: &str = "<body><div id=x>ok</div><script>void 0</script>";

/// L12: the pass at the end of the load keeps the boxes of a read that a script made.
#[test]
fn the_initial_pass_keeps_the_layout_of_a_read() {
    check_off_and_on(|| {
        let before = counts();
        let mut p = build_pipeline_interactive(LOADING_READ, "");
        let after = counts();
        assert_eq!(
            (after.0 - before.0, after.1 - before.1),
            (2, 1),
            "the read and the initial pass"
        );
        frame(&mut p, 0, "first frame");
        assert_new_page(&p, "first frame", LOADING, "");
        assert_full_pass(&mut p, "first frame");
    });
}

/// L2: a style that layout reads comes, goes and comes again, with a kept frame between.
#[test]
fn a_changed_style_lays_out_each_time() {
    const CSS: &str = "#x:hover{padding-left:9px}";
    let act = |bits: u16, name: &'static str| {
        move |p: &mut PipelineResult| {
            let before = see(p);
            set_state(p, "x", bits);
            lays_out(p, name);
            let change = super::check::compare(&before, &see(p));
            assert!(change.is_some(), "{name}: control, a visible change");
        }
    };
    each_prefix(
        || build_pipeline_interactive("<body><div id=x>ok</div><b id=b>b</b>", CSS),
        &[
            ("on", &act(HOVER, "on")),
            ("off", &act(0, "off")),
            ("on again", &act(HOVER, "on again")),
            // L1 counts such a frame. The values it leaves are those that the next act is
            // compared with.
            ("kept", &|p| {
                set_state(p, "b", HOVER);
                re_render(p);
            }),
            ("off again", &act(0, "off again")),
        ],
    );
}

/// The hover bit on `#x`, together with `edit`, runs a frame that lays out.
fn hover_lays_out(
    name: &str,
    page: impl Fn() -> PipelineResult,
    edit: impl Fn(&mut PipelineResult),
    shown: impl Fn(&PipelineResult),
) {
    each_prefix(
        page,
        &[(name, &|p| {
            hover(p);
            edit(p);
            lays_out(p, name);
            shown(p);
        })],
    );
}

/// L3: the key is all of `ComputedStyle`, a colour included.
#[test]
fn a_changed_colour_lays_out() {
    hover_lays_out(
        "colour",
        || build_pipeline_interactive("<body><div id=x>ok</div>", "#x:hover{color:red}"),
        |_| {},
        |p| {
            let style = p.dom.world().get::<&ComputedStyle>(x(p)).unwrap();
            assert_eq!(style.color, elidex_plugin::CssColor::RED, "control");
        },
    );
}

/// The text of each generated node.
fn generated_texts(p: &PipelineResult) -> Vec<String> {
    p.dom
        .world()
        .query::<(&TextContent, &PseudoElementMarker)>()
        .iter()
        .map(|(text, _)| text.0.to_scalar().into_owned())
        .collect()
}

/// L5: a generated node comes and goes. When it goes, no style differs.
#[test]
fn a_generated_node_that_comes_or_goes_lays_out() {
    each_prefix(
        || build_pipeline_interactive("<body><div id=x>ok</div>", "#x:hover::before{content:'a'}"),
        &[
            ("on", &|p| {
                hover(p);
                lays_out(p, "on");
                assert_eq!(generated_texts(p), ["a"]);
            }),
            ("off", &|p| {
                set_state(p, "x", 0);
                lays_out(p, "off");
                assert!(generated_texts(p).is_empty());
            }),
        ],
    );
}

/// L5b: a page with a generated node makes it again in every pass, and so lays out.
#[test]
fn a_page_with_a_generated_node_lays_out() {
    let html = "<body><div id=x>ok</div><p>p</p>";
    hover_lays_out(
        "constant",
        || build_pipeline_interactive(html, "p::before{content:'a'}"),
        |_| {},
        |p| assert_eq!(generated_texts(p), ["a"]),
    );
}

/// L6: another generated text, from a counter and from an attribute.
#[test]
fn a_changed_generated_text_lays_out() {
    let page = |css: &'static str| {
        move || build_pipeline_interactive("<body><div id=x data-x=old>ok</div>", css)
    };
    // An element's counter properties are resolved only where it also declares `content`
    // (`#11-list-counter-baking-ua-rule-and-hints`).
    hover_lays_out(
        "counter",
        page("#x:hover{counter-reset:c 5;content:normal} #x::before{content:counter(c)}"),
        |_| {},
        |p| assert_eq!(generated_texts(p), ["5"]),
    );
    hover_lays_out(
        "attribute",
        page("#x::before{content:attr(data-x)}"),
        |p| {
            let set = "document.getElementById('x').setAttribute('data-x','new')";
            eval(p, set);
        },
        |p| assert_eq!(generated_texts(p), ["new"]),
    );
}

/// L7: the cascade gives an anonymous table box another style than layout does.
#[test]
fn a_page_with_an_anonymous_table_box_lays_out() {
    let html = "<body><div id=x>ok</div><div><div style='display:table-cell'>c</div></div>";
    hover_lays_out(
        "table cell",
        || build_pipeline_interactive(html, ""),
        |_| {},
        |p| {
            let mut wrappers = p.dom.world().query::<&elidex_ecs::AnonymousTableMarker>();
            assert!(wrappers.iter().len() > 0, "control: a wrapper");
        },
    );
}

fn bitmap([width, height]: [u32; 2], value: u8) -> ImageData {
    let bytes = usize::try_from(width * height * 4).unwrap();
    ImageData {
        width,
        height,
        pixels: vec![value; bytes].into(),
    }
}

fn image(p: &mut PipelineResult, size: [u32; 2]) {
    let node = by_id(p, "i");
    p.dom.set_image_fixture(node, Some(bitmap(size, 0)));
}

/// L8: the state and, in the same turn, a size that is no style.
#[test]
fn a_new_replaced_size_lays_out() {
    let page = |tag: &'static str| {
        move || {
            let html = format!("<body><div id=x>ok</div>{tag}");
            build_pipeline_interactive(&html, "")
        }
    };
    let control = |p: &mut PipelineResult, edit: fn(&mut FormControlState)| {
        let node = by_id(p, "i");
        edit(
            &mut p
                .dom
                .world_mut()
                .get::<&mut FormControlState>(node)
                .unwrap(),
        );
    };
    hover_lays_out(
        "image",
        || {
            let mut p = page("<img id=i>")();
            image(&mut p, [1, 1]);
            p
        },
        |p| image(p, [2, 1]),
        |_| {},
    );
    let canvas = |p: &mut PipelineResult, size| {
        let node = by_id(p, "i");
        p.dom.world_mut().insert_one(node, bitmap(size, 0)).unwrap();
    };
    hover_lays_out(
        "canvas",
        || {
            let mut p = page("<canvas id=i></canvas>")();
            canvas(&mut p, [1, 1]);
            p
        },
        |p| canvas(p, [2, 1]),
        |p| assert_eq!(p.dom.image_dimensions(by_id(p, "i")), Some((2, 1))),
    );
    hover_lays_out(
        "control size",
        page("<textarea id=i></textarea>"),
        |p| control(p, |control| control.rows += 1),
        |_| {},
    );
    hover_lays_out(
        "control kind",
        page("<input id=i value=ab>"),
        |p| control(p, |control| control.kind = FormControlKind::Password),
        |_| {},
    );
    let axes: [(&str, FrameEdit); 2] = [
        ("frame width", |frame| frame.width += 1),
        ("frame height", |frame| frame.height += 1),
    ];
    for (name, edit) in axes {
        hover_lays_out(
            name,
            page("<iframe id=i></iframe>"),
            |p| {
                let node = by_id(p, "i");
                let world = p.dom.world_mut();
                edit(&mut world.get::<&mut IframeData>(node).unwrap());
            },
            |_| {},
        );
    }
}

const IMAGE_PAGE: &str = "<body><div id=x>ok</div><img id=i>";

/// L8c: a request ends after the layout. No component comes or goes.
#[test]
fn an_image_that_arrives_lays_out() {
    let request = |p: &mut PipelineResult| {
        let base = Arc::new(url::Url::parse("https://a.test/").unwrap());
        let encoding = elidex_ecs::DocumentEncoding::default();
        let environment = Arc::new(elidex_ecs::UrlEnvironment::new(base, encoding));
        let batch = elidex_ecs::ParsedImageBatch::new(p.document);
        let node = by_id(p, "i");
        let work = p
            .dom
            .bind_parsed_image(&batch, node, &environment, "i.png")
            .unwrap();
        work.expect("a new request").0
    };
    for (name, size) in [("arrives", Some((2, 1))), ("fails", None)] {
        check_off_and_on(|| {
            let mut p = build_pipeline_interactive(IMAGE_PAGE, "");
            let attempt = request(&mut p);
            ready(&mut p, "pending");
            hover(&mut p);
            let image = size.map(|(width, height)| bitmap([width, height], 0));
            p.dom.complete_image(&attempt, image);
            let layouts = u32::from(size.is_some());
            runs(&mut p, [1, layouts], name, re_render);
            assert_eq!(p.dom.image_dimensions(by_id(&p, "i")), size);
            assert_full_pass(&mut p, name);
        });
    }
}

/// L8d: the image leaves the element, by its release or through another document.
#[test]
fn an_image_that_goes_lays_out() {
    let edits: [(&str, Edit); 2] = [
        ("released", |p| {
            let node = by_id(p, "i");
            p.dom.set_image_fixture(node, None);
        }),
        ("adopted by another document and back", |p| {
            eval(
                p,
                "const i = document.getElementById('i');
                new DOMParser().parseFromString('', 'text/html').adoptNode(i);
                document.body.appendChild(i);",
            );
        }),
    ];
    for (name, edit) in edits {
        hover_lays_out(
            name,
            || {
                let mut p = build_pipeline_interactive(IMAGE_PAGE, "");
                image(&mut p, [2, 1]);
                p
            },
            edit,
            |p| assert_eq!(p.dom.image_dimensions(by_id(p, "i")), None, "{name}"),
        );
    }
}

/// L8e: other pixels of the same size keep the boxes and are drawn.
#[test]
fn new_pixels_of_the_same_size_keep_layout() {
    use elidex_render::DisplayItem;
    let drawn = |p: &PipelineResult| -> Vec<Vec<u8>> {
        p.display_list
            .iter()
            .filter_map(|item| match item {
                DisplayItem::Image { pixels, .. } => Some(pixels.data().to_vec()),
                _ => None,
            })
            .collect()
    };
    let puts: [(&str, &str, PutPixels); 2] = [
        ("image", IMAGE_PAGE, |p, value| {
            let node = by_id(p, "i");
            p.dom.set_image_fixture(node, Some(bitmap([2, 2], value)));
        }),
        (
            "canvas",
            "<body><div id=x>ok</div><canvas id=i></canvas>",
            |p, value| {
                let node = by_id(p, "i");
                let image = bitmap([2, 2], value);
                p.dom.world_mut().insert_one(node, image).unwrap();
            },
        ),
    ];
    for (name, html, put) in puts {
        each_prefix(
            || {
                let mut p = build_pipeline_interactive(html, "");
                put(&mut p, 1);
                p
            },
            &[(name, &|p| {
                assert_eq!(drawn(p), [vec![1; 16]], "{name}: control");
                hover(p);
                put(p, 2);
                keeps(p, name);
                assert_eq!(drawn(p), [vec![2; 16]], "{name}: the new pixels");
            })],
        );
    }
}

fn holds(p: &PipelineResult, screen: &Screen) -> bool {
    let last = p.dom.world().get::<&Published>(p.document).unwrap();
    last.layout_inputs_hold(&p.dom, screen, elidex_layout::LayoutEntry::capture())
}

/// L8b: each input but the states refuses by itself, without a change of style.
#[test]
fn each_input_but_the_states_refuses_the_old_layout() {
    fn link(p: &mut PipelineResult, edit: fn(&mut LinkStylesheet)) {
        let node = by_id(p, "l");
        let world = p.dom.world_mut();
        edit(&mut world.get::<&mut LinkStylesheet>(node).unwrap());
    }
    let page = || {
        let html = "<link rel=stylesheet id=l><body><x-box id=x>ok</x-box>";
        let mut p = build_pipeline_interactive(html, "");
        let sheet = LinkStylesheet {
            origin_clean: true,
            source: "div{width:17px}".into(),
            href: "sheet.css".into(),
            version: 1,
        };
        let node = by_id(&p, "l");
        p.dom.world_mut().insert_one(node, sheet).unwrap();
        ready(&mut p, "inputs");
        p
    };
    let edits: [(&str, Edit); 6] = [
        ("defined", |p| {
            let node = x(p);
            let state = CustomElementState::custom("x-box");
            p.dom.world_mut().insert_one(node, state).unwrap();
        }),
        ("link source", |p| {
            link(p, |sheet| sheet.source = "div{width:17px}".into());
        }),
        ("link version", |p| link(p, |sheet| sheet.version += 1)),
        ("link location", |p| {
            link(p, |sheet| sheet.href = "other.css".into());
        }),
        ("scripting", |p| {
            let mark = elidex_style::ua::ScriptingDisabled;
            p.dom.world_mut().insert_one(p.document, mark).unwrap();
        }),
        ("revision", |p| {
            eval(p, "document.body.setAttribute('data-a','b')");
        }),
    ];
    let mut held = Vec::new();
    for (name, edit) in edits {
        let mut p = page();
        let screen = Screen::from(&p);
        assert!(holds(&p, &screen), "{name}: control");
        edit(&mut p);
        if holds(&p, &screen) {
            held.push(name);
        }
    }
    let mut p = page();
    for (name, edit) in SCREEN_EDITS {
        let mut screen = Screen::from(&p);
        edit(&mut screen);
        if holds(&p, &screen) {
            held.push(name);
        }
    }
    assert!(held.is_empty(), "{held:?}");

    hover(&mut p);
    let screen = Screen::from(&p);
    assert!(holds(&p, &screen), "the states alone do not refuse");
    assert!(!screen.current(&p.dom, FrameDuties::Open));
}

/// L9: something wrote a box after the publication.
#[test]
fn a_box_written_since_the_publication_lays_out() {
    hover_lays_out(
        "box",
        || build_pipeline_interactive("<body><div id=x>ok</div>", ""),
        |p| {
            let node = x(p);
            let same = (*p.dom.world().get::<&LayoutBox>(node).unwrap()).clone();
            assert!(p.dom.put_output(node, same, Placement::Definitive));
        },
        |_| {},
    );
}

/// L10: the first sample of a transition is the published value, so only the new effect
/// refuses.
#[test]
fn a_frame_that_starts_an_effect_lays_out() {
    check_off_and_on(|| {
        let (mut p, _) = timed_page(
            "<body><div id=x>ok</div>",
            "#x{opacity:0;transition:opacity 1s linear} #x:hover{opacity:1}",
        );
        hover(&mut p);
        lays_out(&mut p, "start");
        assert_eq!(effects(&p), (1, 0), "one transition");
        assert_opacity(&p, 0., "start");
        assert!(!published(&p), "an active effect publishes nothing");
        lays_out(&mut p, "the next frame");

        // An animation starts, and the cascade writes the published style again: only what
        // the frame does after it can refuse.
        let (mut p, _) = timed_page(
            "<body><div id=x>ok</div>",
            "@keyframes z{from{padding-left:9px}} #x:hover{animation:z 1s linear}",
        );
        hover(&mut p);
        lays_out(&mut p, "start of an animation");
        assert_eq!(effects(&p), (0, 1), "one animation");
        assert!(!published(&p), "an active animation publishes nothing");
    });
}

/// K5: the check of a kept layout lays out, and leaves the counts, the duties and the next
/// frame as they are without it.
#[test]
fn a_checked_kept_layout_disturbs_nothing() {
    let page = || {
        let mut p = build_pipeline_interactive("<body><div id=x>ok</div>", "");
        ready(&mut p, "check");
        p
    };
    let generation = |p: &PipelineResult| p.dom.published_screen_generation().unwrap();

    let mut p = page();
    let before = generation(&p);
    hover(&mut p);
    keeps(&mut p, "frame");
    assert_ne!(generation(&p), before, "frame: the check laid out");
    assert!(reusable(&p), "frame: the duties");
    runs(&mut p, [0, 0], "the frame after the frame", re_render);

    let mut p = page();
    let before = generation(&p);
    hover(&mut p);
    runs(&mut p, [1, 0], "read", |p| eval(p, READ));
    assert_ne!(generation(&p), before, "read: the check laid out");
    assert_read_pass(&p);
    runs(&mut p, [0, 0], "the read after the read", |p| eval(p, READ));

    let load = || {
        let before = counts();
        let p = build_pipeline_interactive(LOADING_READ, "");
        let after = counts();
        (p, (after.0 - before.0, after.1 - before.1))
    };
    let (unchecked, counted) = {
        let _off = check_off();
        load()
    };
    let (mut p, checked) = load();
    assert_eq!(
        counted,
        (2, 1),
        "initial pass: it keeps the boxes of the read"
    );
    assert_eq!(checked, counted, "initial pass");
    assert!(
        generation(&p) > generation(&unchecked),
        "initial pass: the check laid out"
    );
    assert!(reusable(&p), "initial pass: the duties");
    runs(&mut p, [0, 0], "the first frame", re_render);
}

#[test]
fn changing_only_a_float_width_reflows_the_next_blocks_line() {
    const HTML: &str = "<body><div id=x></div><div id=next><span id=atom></span></div>";
    const CSS: &str = "body{margin:0;width:100px;font-size:12px;line-height:16px}
        #x{float:left;width:20px;height:32px} #x:hover{width:40px}
        #atom{display:inline-block;width:70px;height:16px;vertical-align:top}";
    fn geometry(p: &PipelineResult) -> [Rect; 2] {
        let screen = p.dom.screen_geometry().unwrap();
        ["atom", "next"].map(|id| screen.union_border_boxes(by_id(p, id)).unwrap())
    }
    check_off_and_on(|| {
        let mut p = build_pipeline_interactive(HTML, CSS);
        ready(&mut p, "initial");
        let initial = geometry(&p);
        assert_eq!(initial[0], Rect::new(20., 0., 70., 16.));
        hover(&mut p);
        lays_out(&mut p, "wider float");
        let wide = geometry(&p);
        assert_eq!(wide[0], Rect::new(0., 32., 70., 16.));
        assert_eq!(wide[1].size.height, 48.);
        let fresh = build_pipeline_interactive(HTML, &format!("{CSS} #x{{width:40px}}"));
        assert_eq!(wide, geometry(&fresh));
        set_state(&mut p, "x", 0);
        lays_out(&mut p, "original float");
        assert_eq!(initial, geometry(&p));
    });
}

#[test]
fn changing_only_a_float_width_rewraps_text_like_a_fresh_document() {
    const HTML: &str =
        "<body><div id=x></div><div id=next>aa aa aa aa aa aa aa aa aa aa aa aa</div>";
    const CSS: &str =
        "body{margin:0;width:100px;font:16px/20px Arial,Liberation Sans,DejaVu Sans,Noto Sans}
        #x{float:left;width:20px;height:80px} #x:hover{width:60px}";
    fn geometry(p: &PipelineResult) -> (Vec<elidex_plugin::Point>, f32) {
        let starts = p
            .display_list
            .ungrouped_items()
            .filter_map(|item| match item {
                elidex_render::DisplayItem::Text { glyphs, .. } => Some(glyphs[0].position),
                _ => None,
            })
            .collect();
        (
            starts,
            p.dom
                .screen_geometry()
                .unwrap()
                .union_border_boxes(by_id(p, "next"))
                .unwrap()
                .size
                .height,
        )
    }
    check_off_and_on(|| {
        let mut p = build_pipeline_interactive(HTML, CSS);
        ready(&mut p, "initial");
        let first = geometry(&p);
        hover(&mut p);
        lays_out(&mut p, "wider");
        let wide = geometry(&p);
        assert!(wide.0.len() > first.0.len() && wide.1 > first.1);
        assert_eq!(
            wide,
            geometry(&build_pipeline_interactive(
                HTML,
                &format!("{CSS} #x{{width:60px}}")
            ))
        );
        runs(&mut p, [0, 0], "read again", re_render);
        assert_eq!(wide, geometry(&p));
        set_state(&mut p, "x", 0);
        lays_out(&mut p, "restored");
        assert_eq!(first, geometry(&p));
    });
}

#[test]
fn scrolling_an_element_keeps_layout() {
    let _off = check_off();
    let mut p = build_pipeline_interactive(
        "<body><div id=x style='height:40px;overflow:auto'><div style='height:200px'></div></div>",
        "div{display:block}",
    );
    re_render(&mut p);
    let node = x(&p);
    assert!(elidex_ecs::scroll_to(
        &mut p.dom,
        node,
        elidex_plugin::Vector::new(0., 50.)
    ));
    runs(&mut p, [0, 0], "element scroll alone", re_render);
    // Even when style runs, the new offset is not a layout input.
    hover(&mut p);
    keeps(&mut p, "style after element scroll");
    assert_eq!(elidex_ecs::scroll_offset(&p.dom, node).y, 50.);
}
