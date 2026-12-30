//! What the samples of the active effects leave for the question whether a style output differs
//! from the one the last layout saw.
use super::apply_active_animations;
use crate::{build_pipeline_interactive, re_render, FrameDuties, Screen};
use elidex_ecs::Entity;
use elidex_plugin::ComputedStyle;
use std::time::{Duration, Instant};

/// E3.
#[test]
fn a_sample_is_compared_with_the_style_of_the_last_layout() {
    let mut p = build_pipeline_interactive(
        "<div id=x>a</div><div>b</div>",
        "@keyframes z{from{opacity:0} to{opacity:1}} #x{opacity:.1;animation:z 1s linear}",
    );
    let target = p.dom.find_by_id(p.document, "x").unwrap();
    let opacity = |p: &crate::PipelineResult| {
        let style = p.dom.world().get::<&ComputedStyle>(target).unwrap();
        style.opacity
    };
    let changed =
        |p: &crate::PipelineResult| -> Vec<Entity> { p.dom.changed_style_outputs().collect() };
    let now = Instant::now();
    p.advance_animation_frame(now);
    p.advance_animation_frame(now + Duration::from_millis(500));
    re_render(&mut p);
    let shown = opacity(&p);
    assert_eq!(changed(&p), [], "control: the frame laid out");

    // The cascade writes the base value, the sample the one shown.
    let screen = Screen::from(&p);
    let _pass = screen.begin(
        &mut p.dom,
        &mut p.animation_engine,
        FrameDuties::Open,
        elidex_layout::LayoutEntry::capture(),
    );
    assert!((opacity(&p) - 0.1).abs() < 1e-6, "control: the base value");
    assert_eq!(changed(&p), [target], "control: after the cascade");
    apply_active_animations(&mut p);
    assert!((opacity(&p) - shown).abs() < 1e-6, "control");
    assert_eq!(changed(&p), [], "the value of the last layout again");

    p.advance_animation_frame(now + Duration::from_millis(750));
    apply_active_animations(&mut p);
    assert!(opacity(&p) > shown, "control: another sample");
    assert_eq!(changed(&p), [target], "another value");

    // No cascade has put the value of the last layout aside: the sample itself must.
    p.dom.settle_style_outputs();
    p.advance_animation_frame(now + Duration::from_millis(900));
    apply_active_animations(&mut p);
    assert_eq!(changed(&p), [target], "a sample alone");
}
