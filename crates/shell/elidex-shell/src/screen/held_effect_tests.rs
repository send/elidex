//! Which frames run style and layout on a page whose animation is paused or holds its last
//! value (A3 of the plan of the frame reuse).
use super::check::{check_off, check_off_and_on};
use super::frame_reuse_tests::{
    assert_full_pass, assert_opacity, effects, frame, style, timed_page, GENERATED_PAGE, SET_CLASS,
};
use super::reuse_tests::eval;
use super::*;
use crate::re_render;
use std::time::{Duration, Instant};

const HELD: &str = "@keyframes z{from{opacity:0} to{opacity:.5}}\
    @keyframes late{to{opacity:.25}}\
    #x{width:100px;opacity:1} #x.k{animation:z 1s linear forwards}\
    #x.paused{animation-play-state:paused} #x.later{animation-delay:1.5s}\
    #x.longer{animation-duration:4s} #x.other{animation-name:late} #x.none{animation-name:none}";

/// `#x` with an animation whose value time does not change: paused at a quarter of its
/// way, or past its end. The clock stands at the returned time.
fn held_page(paused: bool) -> (PipelineResult, Instant) {
    let (mut p, start) = timed_page(GENERATED_PAGE, HELD);
    eval(&mut p, SET_CLASS);
    frame(&mut p, 1, "start");
    let mut now = start + Duration::from_millis(500);
    p.advance_animation_frame(now);
    frame(&mut p, 1, "running");
    if paused {
        set_class(&mut p, "k paused");
        frame(&mut p, 1, "the pause");
    }
    now += Duration::from_millis(1500);
    p.advance_animation_frame(now);
    frame(&mut p, 1, "the last sample");
    assert_eq!(effects(&p), (0, 1), "control: the effect stays");
    assert_opacity(&p, if paused { 0.25 } else { 0.5 }, "held");
    (p, now)
}

fn set_class(p: &mut PipelineResult, class: &str) {
    eval(
        p,
        &format!("document.getElementById('x').setAttribute('class', '{class}')"),
    );
}

/// An effect that time does not change lets frames reuse the pass.
#[test]
fn a_paused_or_filling_effect_reuses_the_pass() {
    for paused in [true, false] {
        check_off_and_on(|| {
            let (mut p, mut now) = held_page(paused);
            for _ in 0..3 {
                now += Duration::from_millis(700);
                p.advance_animation_frame(now);
                frame(&mut p, 0, "held");
            }
            assert_full_pass(&mut p, "held");
        });
    }
}

/// An effect that runs, also before the end of its delay, makes every frame run.
#[test]
fn a_running_or_delayed_effect_runs_each_frame() {
    let _off = check_off();
    for animation in ["z 1s linear 100s", "z 100s linear"] {
        let (mut p, mut now) = timed_page(
            GENERATED_PAGE,
            &format!("@keyframes z{{to{{opacity:.5}}}} .k{{animation:{animation}}}"),
        );
        eval(&mut p, SET_CLASS);
        frame(&mut p, 1, animation);
        for _ in 0..3 {
            now += Duration::from_millis(10);
            p.advance_animation_frame(now);
            frame(&mut p, 1, animation);
        }
    }
}

/// An effect that stands still, but has no sample of its timing yet, makes every frame run.
#[test]
fn a_held_effect_without_its_sample_runs_each_frame() {
    let _off = check_off();
    let (mut p, start) = timed_page(GENERATED_PAGE, HELD);
    set_class(&mut p, "k paused");
    for _ in 0..3 {
        frame(&mut p, 1, "no sample yet");
    }
    let mut now = start + Duration::from_millis(500);
    p.advance_animation_frame(now);
    frame(&mut p, 1, "the first sample");
    frame(&mut p, 0, "sampled");

    set_class(&mut p, "k paused longer");
    for _ in 0..3 {
        frame(&mut p, 1, "an edit without a sample");
    }
    now += Duration::from_millis(500);
    p.advance_animation_frame(now);
    frame(&mut p, 1, "the sample of the edit");
    frame(&mut p, 0, "sampled again");
    assert_full_pass(&mut p, "sampled again");
}

/// A change of a held effect runs a pass, and the page then shows the sample of
/// its own time.
#[test]
fn a_change_of_a_held_effect_runs_the_pass() {
    let _off = check_off();
    // The paused effect stands at 0.5s; the filling one is at 2s of its own time.
    for (name, paused, class, now, later) in [
        ("resume", true, "k", 0.25, Some(0.375)),
        ("a delay while paused", true, "k paused later", 1., None),
        (
            "a duration while paused",
            true,
            "k paused longer",
            0.0625,
            None,
        ),
        ("a delay while filling", false, "k later", 0.25, Some(0.375)),
        (
            "a duration while filling",
            false,
            "k longer",
            0.25,
            Some(0.28125),
        ),
        ("another name", false, "k other", 1., Some(0.8125)),
        ("no name", false, "k none", 1., None),
    ] {
        let (mut p, clock) = held_page(paused);
        frame(&mut p, 0, name);
        set_class(&mut p, class);
        frame(&mut p, 1, name);
        assert_opacity(&p, now, name);
        p.advance_animation_frame(clock + Duration::from_millis(250));
        re_render(&mut p);
        assert_opacity(&p, later.unwrap_or(now), name);
        // The pass of an effect that runs is not published.
        if later.is_none() {
            assert_full_pass(&mut p, name);
        }
    }
}

/// An edit of the keyframes under a held effect, and its element out of the page and in
/// again.
#[test]
fn an_edit_under_a_held_effect_runs_the_pass() {
    let _off = check_off();
    let (mut p, _) = held_page(false);
    frame(&mut p, 0, "held");
    eval(
        &mut p,
        "var s = document.createElement('style');
         s.textContent = '@keyframes z{to{opacity:.75}}'; document.body.appendChild(s)",
    );
    frame(&mut p, 1, "a rule");
    assert_opacity(&p, 0.75, "a rule");
    frame(&mut p, 0, "after the rule");
    assert_full_pass(&mut p, "a rule");

    eval(&mut p, "var e = document.getElementById('x'); e.remove()");
    frame(&mut p, 1, "out");
    frame(&mut p, 0, "after it is out");
    assert_full_pass(&mut p, "out");
    eval(&mut p, "document.body.appendChild(e)");
    frame(&mut p, 1, "in again");
    assert_opacity(&p, 1., "a new animation starts at the value of the element");
}

/// The opacity and the effects of `#x` at each frame, and the events that it
/// got. Its animation stands still, `more` is added to its style, and later the name of the
/// animation goes. With `full`, no frame reuses a pass.
fn beside_a_transition(
    animation: &str,
    more: &str,
    full: bool,
) -> (Vec<(String, usize, usize)>, elidex_plugin::DomString) {
    let css = format!(
        "@keyframes z{{from{{opacity:0}} to{{opacity:.5}}}}\
         #x{{opacity:1;animation:{animation};{more}}} #x.none{{animation-name:none}}"
    );
    let mut p = crate::build_pipeline_interactive(GENERATED_PAGE, &css);
    eval(
        &mut p,
        "var log = [];
         for (const phase of ['run', 'start', 'end', 'cancel'])
             for (const kind of ['transition', 'animation'])
                 document.getElementById('x').addEventListener(kind + phase, e => log.push(e.type));",
    );
    // By the first frame an animation of 1ms is past its end.
    let start = Instant::now() + Duration::from_secs(1);
    let seen = (0..12)
        .map(|n| {
            if n == 7 {
                set_class(&mut p, "none");
            }
            p.advance_animation_frame(start + Duration::from_millis(400 * n));
            if full {
                unpublish(&mut p.dom);
            }
            re_render(&mut p);
            let opacity = format!("{:.3}", style(&p, |style| style.opacity));
            let (transitions, animations) = effects(&p);
            (opacity, transitions, animations)
        })
        .collect();
    eval(
        &mut p,
        "document.body.setAttribute('data-log', log.join(' '))",
    );
    let body = p.dom.query_by_tag("body")[0];
    let log = p.dom.get_attribute(body, "data-log").unwrap();
    (seen, log)
}

/// A transition of the same element compares styles in each pass, so frames give the values
/// and the events of full passes, before and after the animation goes.
#[test]
fn a_held_effect_beside_a_transition_gives_what_full_passes_give() {
    let _off = check_off();
    for animation in ["z 1s linear -.5s paused", "z 1ms forwards"] {
        for transition in ["transition:opacity 1s linear", "transition:all .5s .2s"] {
            assert_eq!(
                beside_a_transition(animation, transition, false),
                beside_a_transition(animation, transition, true),
                "{animation}, {transition}"
            );
        }
    }
}

/// A transition of no property or without time cannot start.
#[test]
fn a_held_effect_beside_a_transition_without_time_reuses_the_pass() {
    let _off = check_off();
    for (transition, passes) in [
        ("transition:opacity 0s", 0),
        ("transition:none 1s", 0),
        ("transition:opacity 1s", 1),
    ] {
        let css = format!(
            "@keyframes z{{to{{opacity:.5}}}} #x{{animation:z 1s -.5s paused;{transition}}}"
        );
        let mut p = crate::build_pipeline_interactive(GENERATED_PAGE, &css);
        let now = Instant::now();
        p.advance_animation_frame(now);
        frame(&mut p, 1, transition);
        frame(&mut p, passes, transition);
    }
}

/// The effects of a new document start after its first pass. The first frame shows the sample
/// of one that time no longer changes by then.
#[test]
fn the_first_frame_shows_an_effect_that_holds_its_value_from_the_start() {
    for (animation, opacity) in [("z 1ms forwards", 0.5), ("z 1s linear -.5s paused", 0.75)] {
        check_off_and_on(|| {
            let css = format!("@keyframes z{{to{{opacity:.5}}}} #x{{animation:{animation}}}");
            let mut p = crate::build_pipeline_interactive(GENERATED_PAGE, &css);
            let mut now = Instant::now() + Duration::from_secs(1);
            p.advance_animation_frame(now);
            frame(&mut p, 1, animation);
            assert_opacity(&p, opacity, animation);
            now += Duration::from_secs(1);
            p.advance_animation_frame(now);
            frame(&mut p, 0, animation);
            assert_full_pass(&mut p, animation);
        });
    }
}
