//! How long one page render takes when nothing, a frame or one input has changed. A
//! measurement: run it by name in the release profile. The rows R1 to R5 are those of
//! `docs/plans/2026-12-frame-reuses-published-pass.md` §8, T1 to T11 those of its §18.
//!
//! To compare with a build that keeps no layout, give `probe::layouts` the body `0` and
//! `probe::since_layout_size` the body `0`: only these two use names of that change.

use std::fmt::Write as _;
use std::time::{Duration, Instant};

use elidex_ecs::{ElementState, Entity, ImageData, LinkStylesheet};
use elidex_plugin::ComputedStyle;
use elidex_render::Picture;

use super::iframe::{find_iframe_by_name, navigate_iframe};
use super::test_support::{base, build_test_content_state_with_url, eval, sent, serve_page};
use super::ContentState;
use crate::{build_pipeline_interactive, re_render, PipelineResult};

use probe::{compare, layouts, no_check, passes, since_layout_size};

/// What is counted beside the time.
mod probe {
    use std::time::{Duration, Instant};

    use crate::screen::check::{check_off, CheckOff, SCREEN_PASSES};
    use crate::screen::{FrameDuties, Screen};
    use crate::PipelineResult;

    pub(super) fn no_check() -> CheckOff {
        check_off()
    }

    pub(super) fn passes() -> u32 {
        SCREEN_PASSES.get()
    }

    pub(super) fn layouts() -> u32 {
        crate::screen::check::LAYOUT_RUNS.get()
    }

    pub(super) fn since_layout_size() -> usize {
        size_of::<elidex_ecs::SinceLayout<elidex_plugin::ComputedStyle>>()
    }

    /// The time of one comparison of the inputs, which must hold.
    pub(super) fn compare(p: &PipelineResult) -> Duration {
        let screen = Screen::from(p);
        let start = Instant::now();
        assert!(screen.current(&p.dom, FrameDuties::Done));
        start.elapsed()
    }
}

const BLOCKS: usize = 2_000;
const RENDERS: usize = 60;

const STYLE: &str = "body { margin: 0 }
    .b { margin: 1px; padding: 2px; border: 1px solid black; background: silver }
    @keyframes z { to { opacity: 0 } }";

fn blocks() -> String {
    "<div class=b>x</div>".repeat(BLOCKS)
}

/// The blocks of the pages of T1 to T9.
const KEEP_BLOCKS: usize = 1_100;

/// The children of T10, and its renders: one takes about ten times as long.
const MANY_CHILDREN: usize = 10_000;
const LONG_RENDERS: usize = 12;

/// `STYLE` and `css` on those blocks. The first has the id `x`.
fn keep_page(css: &str) -> PipelineResult {
    let blocks = "<div class=b>x</div>".repeat(KEEP_BLOCKS - 1);
    let html = format!("<body><div class=b id=x>x</div>{blocks}");
    build_pipeline_interactive(&html, &format!("{STYLE} {css}"))
}

fn many_rows() -> String {
    let mut html = "<link rel=stylesheet>".repeat(20);
    html += "<body>";
    html += &"<input value=x>".repeat(1_000);
    for _ in 0..100 {
        html += "<select>";
        for option in 0..50 {
            write!(html, "<option>option {option}</option>").unwrap();
        }
        html += "</select>";
    }
    html += &"<img>".repeat(500);
    for n in 0..1_000 {
        write!(html, "<a href='/{n}'>a</a> ").unwrap();
    }
    html
}

fn many_rows_page(css: &str) -> PipelineResult {
    let mut p = build_pipeline_interactive(&many_rows(), &format!("{STYLE} {css}"));
    for image in p.dom.query_by_tag("img") {
        let pixels = vec![0; 4].into();
        let (width, height) = (1, 1);
        let image_data = ImageData {
            width,
            height,
            pixels,
        };
        p.dom.set_image_fixture(image, Some(image_data));
    }
    for link in p.dom.query_by_tag("link") {
        let sheet = LinkStylesheet {
            origin_clean: true,
            source: "input { color: black }".into(),
            href: "sheet.css".into(),
            version: 1,
        };
        p.dom.world_mut().insert_one(link, sheet).unwrap();
    }
    p
}

fn median(mut times: Vec<Duration>) -> f64 {
    times.sort_unstable();
    times[times.len() / 2].as_secs_f64() * 1e3
}

/// The median time of a render after `act`, and the passes of all of them.
fn renders(name: &str, p: &mut PipelineResult, act: impl FnMut(&mut PipelineResult, usize)) -> f64 {
    renders_of(RENDERS, name, p, act)
}

fn renders_of(
    count: usize,
    name: &str,
    p: &mut PipelineResult,
    mut act: impl FnMut(&mut PipelineResult, usize),
) -> f64 {
    re_render(p);
    let before = (passes(), layouts());
    let times = (0..count)
        .map(|n| {
            act(p, n);
            let start = Instant::now();
            re_render(p);
            start.elapsed()
        })
        .collect();
    let time = median(times);
    eprintln!(
        "{name}: {time:.3} ms, {} passes and {} layouts in {count}",
        passes() - before.0,
        layouts() - before.1
    );
    time
}

fn after_a_frame_load(state: &mut ContentState) {
    state.page_changed();
    let frame = find_iframe_by_name(state, &"f".into()).unwrap();
    let child = base().join("child").unwrap();
    let mut before = 0;
    let times = (0..RENDERS)
        .map(|_| {
            serve_page(state, &child, "<p>child</p>");
            navigate_iframe(state, frame, &child);
            let start_passes = passes();
            let start = Instant::now();
            re_render(&mut state.pipeline);
            let time = start.elapsed();
            before += passes() - start_passes;
            time
        })
        .collect();
    eprintln!(
        "R2 after a frame load: {:.3} ms, {before} passes in {RENDERS}",
        median(times)
    );
}

/// One text change in a page with `frames` frames, each of [`BLOCKS`] blocks: the render,
/// the send and the taking over of what was sent.
fn sends_with_frames(frames: usize) {
    let frame = format!(
        "<iframe srcdoc='<style>{STYLE}</style><body>{}'></iframe>",
        blocks()
    );
    let (mut state, browser) = build_test_content_state_with_url(
        &format!(
            "<style>{STYLE}</style><body><p id=t>x</p>{}{}",
            blocks(),
            frame.repeat(frames)
        ),
        base(),
    );
    let mut picture = Picture::default();
    state.send_picture();
    for update in sent(&browser) {
        picture.apply(update);
    }
    let dom = &state.pipeline.dom;
    let shown = dom.query_by_tag("iframe").into_iter().filter(|&frame| {
        dom.iframe_navigable(frame)
            .is_some_and(|id| picture.frame(&id).is_some())
    });
    assert_eq!(shown.count(), frames);
    let times = (0..RENDERS)
        .map(|n| {
            let change = format!("document.getElementById('t').textContent = '{n}'");
            eval(&mut state.pipeline, &change);
            let start = Instant::now();
            state.page_changed();
            state.send_picture();
            for update in sent(&browser) {
                picture.apply(update);
            }
            start.elapsed()
        })
        .collect();
    eprintln!("a text change, {frames} frames: {:.3} ms", median(times));
}

#[test]
#[ignore = "a measurement"]
fn frame_render_timing() {
    let _off = no_check();
    let page = || build_pipeline_interactive(&format!("<body id=b>{}", blocks()), STYLE);

    let mut p = page();
    renders("R1 no change", &mut p, |_, _| {});
    renders("R5 one attribute", &mut p, |p, n| {
        eval(p, &format!("document.body.setAttribute('data-n', '{n}')"));
    });
    let list = (0..RENDERS)
        .map(|_| {
            let start = Instant::now();
            let _list = elidex_render::build_display_list_with_scroll(
                &p.dom,
                &p.font_db,
                p.caret_visible,
                p.scroll_offset(),
            );
            start.elapsed()
        })
        .collect();
    eprintln!("R1 the display list alone: {:.3} ms", median(list));

    let mut p = build_pipeline_interactive(
        &format!(
            "<body><div style='animation: z 1s paused'>x</div>{}",
            blocks()
        ),
        STYLE,
    );
    // As the first frame of a page does: an effect without a sample runs each pass.
    p.advance_animation_frame(Instant::now());
    renders("R5 a paused animation", &mut p, |_, _| {});

    let (mut state, _browser) = build_test_content_state_with_url(
        &format!(
            "<style>{STYLE}</style><body><iframe name=f></iframe>{}",
            blocks()
        ),
        base(),
    );
    after_a_frame_load(&mut state);

    let mut p = many_rows_page("");
    let links = p.dom.query_by_tag("link");
    renders("R3 many rows, no change", &mut p, |_, _| {});
    let comparison = (0..RENDERS).map(|_| compare(&p)).collect();
    eprintln!("R3 the comparison alone: {:.4} ms", median(comparison));
    let changing = *links.last().unwrap();
    renders(
        "R4 many rows, the source of the last link",
        &mut p,
        |p, n| {
            let source = format!("input {{ color: black }} /* {n} */");
            p.dom
                .world_mut()
                .get::<&mut LinkStylesheet>(changing)
                .unwrap()
                .source = source.into();
        },
    );
    for frames in [0, 1, 5] {
        sends_with_frames(frames);
    }
}

/// Put the pointer on `node` in every second render and take it away in the others.
fn hover(node: Entity) -> impl FnMut(&mut PipelineResult, usize) {
    move |p, n| {
        let bits = if n % 2 == 0 { ElementState::HOVER } else { 0 };
        let world = p.dom.world_mut();
        world.insert_one(node, ElementState(bits)).unwrap();
    }
}

fn first_block(p: &PipelineResult) -> Entity {
    p.dom.find_by_id(p.document, "x").unwrap()
}

#[test]
#[ignore = "a measurement"]
fn layout_keep_timing() {
    const COLOUR: &str = ".b:hover, a:hover { color: red }";
    let _off = no_check();

    let mut p = keep_page("");
    let node = first_block(&p);
    renders("T1 hover, no rule", &mut p, hover(node));
    let alone = (0..RENDERS)
        .map(|_| {
            let start = Instant::now();
            elidex_layout::layout_tree(&mut p.dom, p.viewport, &p.font_db);
            start.elapsed()
        })
        .collect();
    eprintln!("T1b layout alone: {:.3} ms", median(alone));

    let mut p = keep_page(COLOUR);
    let node = first_block(&p);
    renders("T2 hover, one colour", &mut p, hover(node));

    let mut p = keep_page("body.k { color: red }");
    renders("T3 an inherited colour", &mut p, |p, n| {
        let class = if n % 2 == 0 { "k" } else { "" };
        eval(
            p,
            &format!("document.body.setAttribute('class', '{class}')"),
        );
    });

    let mut p = keep_page("");
    renders("T4 one attribute", &mut p, |p, n| {
        eval(p, &format!("document.body.setAttribute('data-n', '{n}')"));
    });

    let mut properties = String::from(":root {");
    for n in 0..500 {
        write!(properties, "--p{n}: value {n};").unwrap();
    }
    let mut p = keep_page(&format!("{properties}}} {COLOUR}"));
    let node = first_block(&p);
    renders("T5 custom properties, one colour", &mut p, hover(node));

    let mut p = keep_page(&format!("{properties}}} :root.k {{ --p0: other }}"));
    renders("T11 one custom property of the root", &mut p, |p, n| {
        let class = if n % 2 == 0 { "k" } else { "" };
        let root = "document.documentElement";
        eval(p, &format!("{root}.setAttribute('class', '{class}')"));
    });

    let mut p = many_rows_page(COLOUR);
    let node = p.dom.query_by_tag("a")[0];
    renders("T6 many rows, one colour", &mut p, hover(node));

    let loads = (0..RENDERS)
        .map(|_| {
            let start = Instant::now();
            let mut p = keep_page("");
            re_render(&mut p);
            start.elapsed()
        })
        .collect();
    eprintln!("T7 the first load and frame: {:.3} ms", median(loads));

    let (style, since) = (size_of::<ComputedStyle>(), since_layout_size());
    eprintln!("T8 ComputedStyle: {style} bytes, SinceLayout of it: {since} bytes");
    assert!(since <= 16);

    let mut p = keep_page("");
    let set = "document.getElementById('x').firstChild.data";
    renders("T9 a new text each frame", &mut p, |p, n| {
        eval(p, &format!("{set} = 'text {n}'"));
    });

    let children = "<div class=b>x</div>".repeat(MANY_CHILDREN);
    let mut p = build_pipeline_interactive(
        &format!("<body><div id=x>{children}</div>"),
        &format!("{STYLE} #x:hover {{ color: red }}"),
    );
    let node = first_block(&p);
    let name = "T10 a colour that 10,000 children inherit";
    renders_of(LONG_RENDERS, name, &mut p, hover(node));
}
