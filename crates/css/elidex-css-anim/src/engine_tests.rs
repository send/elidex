use super::*;
use crate::instance::TransitionInstance;
use crate::timing::TimingFunction;
use elidex_plugin::{CssValue, LengthUnit};

#[path = "transition_change_tests.rs"]
mod transition_change_tests;
#[path = "weighted_sample_tests.rs"]
mod weighted_sample_tests;

#[test]
fn backwards_fill_skips_jump_start_until_active_start() {
    use crate::style::{AnimationFillMode, IterationCount, PlayState};
    let mut spec = make_anim_spec("fade", 1.0, IterationCount::Infinite, PlayState::Running);
    spec.fill_mode = AnimationFillMode::Backwards;
    spec.delay = 1.0;
    spec.timing_function = TimingFunction::Steps(2, crate::timing::StepPosition::JumpStart);
    assert_opacity_samples(&spec, &[(0.5, 0.0), (1.0, 0.5)]);
}

fn assert_opacity_samples(spec: &crate::SingleAnimationSpec, samples: &[(f64, f32)]) {
    let mut target = ActiveAnimations::new(2);
    target.add_animation(1, AnimationInstance::new(spec, 0.0));
    let mut engine = AnimationEngine::new();
    engine.register_keyframes(crate::parse::parse_keyframes(
        &spec.name,
        "from {opacity:0} to {opacity:1}",
    ));
    for &(time, expected) in samples {
        target.sample_at(1, time, &mut Vec::new());
        let animation = &target.active_animations()[0];
        let values = engine.keyframe_values(
            &spec.name,
            animation.keyframe_sample().unwrap(),
            Some(animation.timing_function()),
            None,
        );
        assert_eq!(
            values,
            vec![("opacity".into(), CssValue::Number(expected))],
            "at {time}s"
        );
    }
}

#[test]
fn iteration_events_follow_sampled_phase_changes() {
    use crate::style::{IterationCount, PlayState};
    use AnimationEventKind::{End, Iteration, Start};
    let spec = make_anim_spec(
        "count",
        1.0,
        IterationCount::Number(3.0),
        PlayState::Running,
    );
    for intermediate in [false, true] {
        let mut target = ActiveAnimations::new(2);
        target.add_animation(1, AnimationInstance::new(&spec, 0.0));
        let mut sample = |now| {
            let mut events = Vec::new();
            target.sample_at(1, now, &mut events);
            events
                .into_iter()
                .map(|(_, event)| {
                    let AnimationEvent::Animation(a) = event else {
                        panic!("expected animation")
                    };
                    (a.kind, a.elapsed_time)
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(sample(0.0), [(Start, 0.0)]);
        if intermediate {
            assert_eq!(sample(2.4), [(Iteration, 2.0)]);
        }
        assert_eq!(sample(3.1), [(End, 3.0)]);
    }
}

#[test]
fn has_running_false_when_all_finished() {
    let mut engine = ActiveAnimations::new(0);
    let spec = make_anim_spec(
        "test",
        0.1,
        crate::style::IterationCount::Number(1.0),
        crate::style::PlayState::Running,
    );
    let anim = AnimationInstance::new(&spec, 0.0);
    engine.add_animation(1, anim);
    assert!(engine.has_running());

    // Tick past completion.
    tick(&mut engine, 0.2);
    // has_active is true (animation retained for fill cleanup), but has_running is false.
    assert!(
        !engine.has_running(),
        "has_running should be false when all animations are finished"
    );
}

#[test]
fn has_running_true_while_active() {
    let mut engine = ActiveAnimations::new(0);
    let trans = TransitionInstance::new(
        "opacity".into(),
        CssValue::Number(0.0),
        CssValue::Number(1.0),
        1.0,
        0.0,
        TimingFunction::Linear,
    );
    let _ = engine.add_transition(1, trans);
    assert!(engine.has_running());
}

fn make_anim_spec(
    name: &str,
    duration: f32,
    iteration_count: crate::style::IterationCount,
    play_state: crate::style::PlayState,
) -> crate::SingleAnimationSpec {
    crate::SingleAnimationSpec {
        name: name.into(),
        duration,
        timing_function: TimingFunction::Linear,
        delay: 0.0,
        iteration_count,
        direction: crate::style::AnimationDirection::Normal,
        fill_mode: crate::style::AnimationFillMode::None,
        play_state,
    }
}

#[test]
fn engine_add_and_tick_transition() {
    let mut engine = ActiveAnimations::new(0);
    let trans = TransitionInstance::new(
        "opacity".into(),
        CssValue::Number(1.0),
        CssValue::Number(0.0),
        0.3,
        0.0,
        TimingFunction::Linear,
    );
    let cancel_events = engine.add_transition(1, trans);
    assert!(cancel_events.is_empty(), "no existing transition to cancel");
    assert!(engine.has_active());

    // Tick halfway — emits transitionrun + transitionstart (no delay)
    let events = tick(&mut engine, 0.15);
    assert_eq!(events.len(), 2);
    assert!(matches!(
        &events[0].1,
        AnimationEvent::Transition(TransitionEventData { kind: TransitionEventKind::Run, property, .. }) if property == "opacity"
    ));
    assert!(matches!(
        &events[1].1,
        AnimationEvent::Transition(TransitionEventData { kind: TransitionEventKind::Start, property, .. }) if property == "opacity"
    ));
    assert_eq!(engine.active_transitions().len(), 1);

    // Tick to completion — emits only transitionend (run/start already dispatched)
    let events = tick(&mut engine, 0.2);
    assert_eq!(events.len(), 1);
    assert!(matches!(
        &events[0].1,
        AnimationEvent::Transition(TransitionEventData { kind: TransitionEventKind::End, property, .. }) if property == "opacity"
    ));

    // Transition removed after completion
    assert!(!engine.has_active());
}

#[test]
fn engine_transition_with_delay() {
    let mut engine = ActiveAnimations::new(0);
    let trans = TransitionInstance::new(
        "width".into(),
        CssValue::Length(100.0, LengthUnit::Px),
        CssValue::Length(200.0, LengthUnit::Px),
        0.5,
        0.2,
        TimingFunction::Linear,
    );
    let _ = engine.add_transition(1, trans);

    // During delay — transitionrun fires on first tick, but not transitionstart yet
    let events = tick(&mut engine, 0.1);
    assert_eq!(events.len(), 1, "only transitionrun during delay");
    assert!(matches!(
        &events[0].1,
        AnimationEvent::Transition(TransitionEventData { kind: TransitionEventKind::Run, property, .. }) if property == "width"
    ));

    // Past delay — transitionstart fires
    let events = tick(&mut engine, 0.3);
    assert_eq!(events.len(), 1, "transitionstart when delay ends");
    assert!(matches!(
        &events[0].1,
        AnimationEvent::Transition(TransitionEventData { kind: TransitionEventKind::Start, property, .. }) if property == "width"
    ));

    // Complete — transitionend fires
    let events = tick(&mut engine, 0.4);
    assert_eq!(events.len(), 1);
    assert!(matches!(
        &events[0].1,
        AnimationEvent::Transition(TransitionEventData {
            kind: TransitionEventKind::End,
            ..
        })
    ));
}

#[test]
fn engine_animation_end() {
    let mut engine = ActiveAnimations::new(0);
    let spec = make_anim_spec(
        "fadeIn",
        1.0,
        crate::style::IterationCount::Number(1.0),
        crate::style::PlayState::Running,
    );
    let anim = AnimationInstance::new(&spec, 0.0);
    engine.add_animation(1, anim);

    // First tick past delay: emits AnimationStart (no delay, so starts immediately).
    let events = tick(&mut engine, 0.5);
    assert_eq!(events.len(), 1);
    assert!(matches!(
        &events[0].1,
        AnimationEvent::Animation(AnimationEventData { kind: AnimationEventKind::Start, name, .. }) if name == "fadeIn"
    ));

    // Second tick completes the animation: emits AnimationEnd.
    let events = tick(&mut engine, 0.6);
    assert_eq!(events.len(), 1);
    assert!(matches!(
        &events[0].1,
        AnimationEvent::Animation(AnimationEventData { kind: AnimationEventKind::End, name, .. }) if name == "fadeIn"
    ));
}

#[test]
fn engine_infinite_animation() {
    let mut engine = ActiveAnimations::new(0);
    let spec = make_anim_spec(
        "spin",
        1.0,
        crate::style::IterationCount::Infinite,
        crate::style::PlayState::Running,
    );
    let anim = AnimationInstance::new(&spec, 0.0);
    engine.add_animation(1, anim);

    // Should never finish; animation start + iteration events are expected but
    // no AnimationEnd should ever be emitted.
    for _ in 0..100 {
        let events = tick(&mut engine, 0.5);
        assert!(
            events.iter().all(|(_, e)| !matches!(
                e,
                AnimationEvent::Animation(AnimationEventData {
                    kind: AnimationEventKind::End,
                    ..
                })
            )),
            "infinite animation should never emit AnimationEnd"
        );
    }
    assert!(engine.has_active());
}

#[test]
fn engine_paused_animation() {
    let mut engine = ActiveAnimations::new(0);
    let spec = make_anim_spec(
        "test",
        1.0,
        crate::style::IterationCount::Number(1.0),
        crate::style::PlayState::Paused,
    );
    let anim = AnimationInstance::new(&spec, 0.0);
    engine.add_animation(1, anim);

    // The first frame observes the active phase at held time zero.
    let events = tick(&mut engine, 2.0);
    assert!(matches!(&events[..], [(_, AnimationEvent::Animation(a))]
        if a.kind == AnimationEventKind::Start && a.elapsed_time == 0.0));
    assert!(tick(&mut engine, 2.0).is_empty());
    assert_eq!(engine.active_animations()[0].hold_time(), Some(0.0));
    assert!(engine.has_active());
}

#[test]
fn engine_replace_transition_same_property() {
    let mut engine = ActiveAnimations::new(0);
    let t1 = TransitionInstance::new(
        "opacity".into(),
        CssValue::Number(1.0),
        CssValue::Number(0.0),
        1.0,
        0.0,
        TimingFunction::Linear,
    );
    let cancel1 = engine.add_transition(1, t1);
    assert!(cancel1.is_empty(), "no previous transition to cancel");
    tick(&mut engine, 0.5);

    // Replace with new transition for same property — should emit TransitionCancel
    let t2 = TransitionInstance::new(
        "opacity".into(),
        CssValue::Number(0.5),
        CssValue::Number(0.0),
        0.5,
        0.0,
        TimingFunction::Linear,
    );
    let cancel2 = engine.add_transition(1, t2);
    assert!(matches!(&cancel2[..],
        [(_, AnimationEvent::Transition(TransitionEventData { kind: TransitionEventKind::Cancel, property, .. }))] if property == "opacity"
    ));

    assert_eq!(engine.active_transitions().len(), 1);
}

#[test]
fn engine_replace_finished_transition_no_cancel() {
    let mut engine = ActiveAnimations::new(0);
    let mut t1 = TransitionInstance::new(
        "opacity".into(),
        CssValue::Number(1.0),
        CssValue::Number(0.0),
        0.1,
        0.0,
        TimingFunction::Linear,
    );
    // Mark as already finished — should not produce TransitionCancel
    t1.finished = true;
    let _ = engine.add_transition(1, t1);

    let t2 = TransitionInstance::new(
        "opacity".into(),
        CssValue::Number(0.5),
        CssValue::Number(0.0),
        0.5,
        0.0,
        TimingFunction::Linear,
    );
    let cancel = engine.add_transition(1, t2);
    assert!(
        cancel.is_empty(),
        "finished transition does not fire TransitionCancel"
    );
}

#[test]
fn engine_register_keyframes() {
    let mut engine = AnimationEngine::new();
    let rule = crate::parse::parse_keyframes("fadeIn", "from { opacity: 0; } to { opacity: 1; }");
    engine.register_keyframes(rule);
    assert!(engine.get_keyframes("fadeIn").is_some());
    assert!(engine.get_keyframes("nonexistent").is_none());
}

#[test]
fn engine_default() {
    let engine = ActiveAnimations::new(0);
    assert!(!engine.has_active());
}

#[test]
fn engine_tick_nan_dt_is_noop() {
    let mut engine = ActiveAnimations::new(0);
    let trans = TransitionInstance::new(
        "opacity".into(),
        CssValue::Number(1.0),
        CssValue::Number(0.0),
        1.0,
        0.0,
        TimingFunction::Linear,
    );
    let _ = engine.add_transition(1, trans);
    let events = tick(&mut engine, f64::NAN);
    assert!(events.is_empty(), "NaN dt should produce no events");
    assert!(engine.has_active(), "transition should still be active");
}

#[test]
fn engine_tick_negative_dt_is_noop() {
    let mut engine = ActiveAnimations::new(0);
    let trans = TransitionInstance::new(
        "opacity".into(),
        CssValue::Number(1.0),
        CssValue::Number(0.0),
        1.0,
        0.0,
        TimingFunction::Linear,
    );
    let _ = engine.add_transition(1, trans);
    let events = tick(&mut engine, -0.5);
    assert!(events.is_empty(), "negative dt should produce no events");
}

#[test]
fn engine_animation_limit_enforced() {
    let mut engine = ActiveAnimations::new(0);
    for i in 0..=MAX_ANIMATIONS_PER_ENTITY {
        let spec = make_anim_spec(
            &format!("anim{i}"),
            1.0,
            crate::style::IterationCount::Number(1.0),
            crate::style::PlayState::Running,
        );
        let anim = AnimationInstance::new(&spec, 0.0);
        engine.add_animation(1, anim);
    }
    // Should cap at MAX_ANIMATIONS_PER_ENTITY
    assert_eq!(engine.active_animations().len(), MAX_ANIMATIONS_PER_ENTITY);
}

#[test]
fn keyframe_values_per_keyframe_timing() {
    // Per CSS Animations L1 §3.9.1: animation-timing-function inside a
    // keyframe block applies to the interval starting at that keyframe.
    let mut engine = AnimationEngine::new();
    let rule = crate::parse::parse_keyframes(
        "test",
        "from { opacity: 0; animation-timing-function: steps(1, end); } to { opacity: 1; }",
    );
    // Verify the from keyframe has a per-keyframe timing function.
    assert!(
        rule.keyframes[0].timing_function.is_some(),
        "from keyframe should have per-keyframe timing function"
    );
    engine.register_keyframes(rule);

    // With steps(1, end), the interval [0%, 100%) maps to 0.0 and at 100% maps to 1.0.
    // At progress=0.5 (halfway), steps(1, end) should output 0.0 (step hasn't fired yet).
    let values = engine.keyframe_values("test", 0.5, Some(&TimingFunction::Linear), None);
    let opacity_val = values.iter().find(|(p, _)| p == "opacity");
    assert!(opacity_val.is_some(), "should have opacity value");
    let (_, val) = opacity_val.unwrap();
    // steps(1, end) at t=0.5 → 0.0, so interpolated opacity = 0 + (1-0)*0.0 = 0.0
    match val {
        CssValue::Number(n) | CssValue::Length(n, _) => assert!(
            (*n - 0.0).abs() < 0.01,
            "expected ~0.0 with steps(1, end) at t=0.5, got {n}"
        ),
        other => panic!("unexpected value type: {other:?}"),
    }
}

#[test]
fn keyframe_values_fallback_to_anim_timing() {
    // When keyframe has no per-keyframe timing, the animation's timing applies.
    let mut engine = AnimationEngine::new();
    let rule = crate::parse::parse_keyframes("test", "from { opacity: 0; } to { opacity: 1; }");
    assert!(
        rule.keyframes[0].timing_function.is_none(),
        "from keyframe should have no per-keyframe timing"
    );
    engine.register_keyframes(rule);

    // With steps(1, end) as the animation-level timing, at progress=0.5 opacity should be 0.
    let values = engine.keyframe_values(
        "test",
        0.5,
        Some(&TimingFunction::Steps(
            1,
            crate::timing::StepPosition::JumpEnd,
        )),
        None,
    );
    let opacity_val = values.iter().find(|(p, _)| p == "opacity");
    assert!(opacity_val.is_some());
    let (_, val) = opacity_val.unwrap();
    match val {
        CssValue::Number(n) => assert!(
            (*n - 0.0).abs() < 0.01,
            "expected ~0.0 with steps(1, end) anim timing at t=0.5, got {n}"
        ),
        CssValue::Length(n, _) => assert!((*n - 0.0).abs() < 0.01, "expected ~0.0, got {n}"),
        other => panic!("unexpected value type: {other:?}"),
    }
}

#[test]
fn keyframe_values_no_timing_uses_linear() {
    // When no timing function is provided at all, raw progress is used (linear).
    let mut engine = AnimationEngine::new();
    let rule = crate::parse::parse_keyframes("test", "from { width: 0px; } to { width: 100px; }");
    engine.register_keyframes(rule);

    let values = engine.keyframe_values("test", 0.5, None, None);
    let width_val = values.iter().find(|(p, _)| p == "width");
    assert!(width_val.is_some());
    let (_, val) = width_val.unwrap();
    match val {
        CssValue::Length(n, _) => assert!(
            (*n - 50.0).abs() < 0.5,
            "expected ~50.0 with no timing (linear), got {n}"
        ),
        other => panic!("unexpected value type: {other:?}"),
    }
}

#[test]
fn running_predicate_tracks_live_vectors() {
    let mut engine = ActiveAnimations::new(0);
    assert!(!engine.has_running());

    let trans = TransitionInstance::new(
        "opacity".into(),
        CssValue::Number(0.0),
        CssValue::Number(1.0),
        1.0,
        0.0,
        TimingFunction::Linear,
    );
    let _ = engine.add_transition(1, trans);
    assert!(engine.has_running());

    // Tick past completion.
    tick(&mut engine, 2.0);
    assert!(!engine.has_running());

    let spec = make_anim_spec(
        "test",
        0.5,
        crate::style::IterationCount::Number(1.0),
        crate::style::PlayState::Running,
    );
    engine.add_animation(2, AnimationInstance::new(&spec, 0.0));
    assert!(engine.has_running());

    let _ = engine.cancel_all(2);
    assert!(!engine.has_running());
}

#[test]
fn duplicate_offset_overrides_expanded_member_and_sets_interval_timing() {
    let rule = crate::parse::parse_keyframes("test", "from {flex:0 0 auto} 50% {flex:2 4 auto} 50% {flex-grow:6; animation-timing-function:steps(1,end)} to {flex:10 8 auto}");
    let mut engine = AnimationEngine::new();
    engine.register_keyframes(rule);
    for (p, grow, shrink) in [(0.25, 3., 2.), (0.75, 6., 4.)] {
        let values = engine.keyframe_values("test", p, Some(&TimingFunction::Linear), None);
        assert!(values.contains(&("flex-grow".into(), CssValue::Number(grow))));
        assert!(values.contains(&("flex-shrink".into(), CssValue::Number(shrink))));
    }
}

impl AnimationEngine {
    #[must_use]
    pub(crate) fn keyframe_values(
        &self,
        name: &str,
        progress: impl Into<crate::instance::KeyframeSample>,
        anim_timing: Option<&crate::timing::TimingFunction>,
        underlying_values: Option<&std::collections::HashMap<String, elidex_plugin::CssValue>>,
    ) -> Vec<(String, elidex_plugin::CssValue)> {
        let ctx = elidex_plugin::ResolveContext::default();
        self.keyframe_values_for_target(
            name,
            progress,
            anim_timing,
            &KeyframeTarget {
                line_height: ctx.em_base * 1.2,
                underlying: underlying_values,
                lengths: &ctx,
                font_lengths: &ctx,
                defaulted: &|_, _| panic!("test requires a target for explicit defaulting"),
            },
        )
    }
}

#[test]
fn supports_keyframes_follow_the_environment_without_a_sheet_edit() {
    let sheets = [Arc::new(elidex_css::parse_stylesheet(
        "@supports (display:grid){@media (min-width:500px){@keyframes wide {to{opacity:1}}}}
         @media screen{@supports (unknown:x){@keyframes hidden {to{opacity:0}}}}",
        elidex_css::Origin::Author,
    ))];
    let mut engine = AnimationEngine::new();
    for width in [400., 800., 400.] {
        let env = elidex_css::media::MediaEnvironment {
            viewport_width: width,
            ..Default::default()
        };
        engine.sync_stylesheets(&sheets, &env);
        assert_eq!(engine.get_keyframes("wide").is_some(), width >= 500.);
        assert!(engine.get_keyframes("hidden").is_none());
    }
}

#[test]
fn stylesheet_order_selects_existing_captures() {
    let sheet = |v| {
        Arc::new(elidex_css::parse_stylesheet(
            &format!("@keyframes same {{to {{order:{v}}}}}"),
            elidex_css::Origin::Author,
        ))
    };
    let first = sheet(1);
    let second = sheet(2);
    let mut engine = AnimationEngine::new();
    engine.sync_stylesheets(
        std::slice::from_ref(&first),
        &elidex_css::media::MediaEnvironment::default(),
    );
    let initial = std::ptr::from_ref(engine.get_keyframes("same").unwrap());
    engine.sync_stylesheets(
        &[Arc::clone(&first), Arc::clone(&second)],
        &elidex_css::media::MediaEnvironment::default(),
    );
    let overriding = std::ptr::from_ref(engine.get_keyframes("same").unwrap());
    assert_ne!(initial, overriding);
    engine.sync_stylesheets(
        &[second, first],
        &elidex_css::media::MediaEnvironment::default(),
    );
    assert_eq!(
        initial,
        std::ptr::from_ref(engine.get_keyframes("same").unwrap())
    );
    engine.prune_unused_keyframes(&std::collections::HashSet::new());
    assert_eq!(
        initial,
        std::ptr::from_ref(engine.get_keyframes("same").unwrap())
    );
    engine.sync_stylesheets(&[], &elidex_css::media::MediaEnvironment::default());
    assert!(engine.get_keyframes("same").is_none());
}

#[test]
fn pruning_standalone_override_reveals_original_sheet_capture() {
    let sheet = Arc::new(elidex_css::parse_stylesheet(
        "@keyframes same {to {order:1}}",
        elidex_css::Origin::Author,
    ));
    let sheets = std::slice::from_ref(&sheet);
    let mut engine = AnimationEngine::new();
    engine.sync_stylesheets(sheets, &elidex_css::media::MediaEnvironment::default());
    let captured = std::ptr::from_ref(engine.get_keyframes("same").unwrap());
    engine.register_keyframes(crate::parse::parse_keyframes("same", "to {order:2}"));
    assert_ne!(
        captured,
        std::ptr::from_ref(engine.get_keyframes("same").unwrap())
    );
    engine.prune_unused_keyframes(&std::collections::HashSet::new());
    engine.sync_stylesheets(sheets, &elidex_css::media::MediaEnvironment::default());
    assert_eq!(
        captured,
        std::ptr::from_ref(engine.get_keyframes("same").unwrap())
    );
}

#[test]
fn zero_duration_infinite_animation_finishes_without_iterations() {
    let mut engine = ActiveAnimations::new(0);
    let spec = make_anim_spec(
        "instant",
        0.0,
        crate::style::IterationCount::Infinite,
        crate::style::PlayState::Running,
    );
    engine.add_animation(1, AnimationInstance::new(&spec, 0.0));

    let events = tick(&mut engine, 0.0);
    let sequence: Vec<_> = events
        .into_iter()
        .map(|(target, event)| {
            let AnimationEvent::Animation(event) = event else {
                panic!("unexpected transition")
            };
            (target, event.kind, event.elapsed_time)
        })
        .collect();
    assert_eq!(
        sequence,
        [
            (1, AnimationEventKind::Start, 0.0),
            (1, AnimationEventKind::End, 0.0)
        ]
    );
    assert!(tick(&mut engine, 1.0).is_empty());
}

fn tick(effects: &mut ActiveAnimations, dt: f64) -> Vec<(EntityId, AnimationEvent)> {
    let mut events = Vec::new();
    effects.tick(1, dt, &mut events);
    events
}

#[test]
fn absolute_time_is_independent_of_intermediate_samples() {
    use crate::style::{IterationCount, PlayState};
    let spec = make_anim_spec("a", 0.01, IterationCount::Infinite, PlayState::Running);
    for intermediate in [false, true] {
        let mut target = ActiveAnimations::new(2);
        target.add_animation(1, AnimationInstance::new(&spec, 0.0));
        target.sample_at(1, 0.0, &mut Vec::new());
        if intermediate {
            target.sample_at(1, 0.001, &mut Vec::new());
        }
        target.sample_at(1, 0.013, &mut Vec::new());
        assert_eq!(target.active_animations()[0].current_time(), Some(0.013));
    }
}

#[test]
fn transition_end_uses_the_exact_clock_boundary() {
    use crate::timing::StepPosition;
    let mut target = ActiveAnimations::new(2);
    let transition = TransitionInstance::new(
        "opacity".into(),
        CssValue::Number(0.0),
        CssValue::Number(1.0),
        33_554_432.0,
        -33_554_430.0,
        TimingFunction::Steps(1, StepPosition::JumpEnd),
    );
    assert!(target.add_transition(1, transition).is_empty());
    target.sample_at(1, 0.0, &mut Vec::new());
    let mut events = Vec::new();
    target.sample_at(1, 1.999_999_999, &mut events);
    assert!(events.is_empty(), "{events:?}");
    assert_eq!(
        target.active_transitions()[0].current_value(),
        Some(CssValue::Number(0.0))
    );
    target.sample_at(1, 2.0, &mut events);
    assert!(
        matches!(&events[..], [(_, AnimationEvent::Transition(e))] if e.kind == TransitionEventKind::End && e.scheduled == Some(2.0))
    );
    events.clear();
    target.sample_at(1, 2.000_000_001, &mut events);
    assert!(events.is_empty() && target.active_transitions().is_empty());
}

#[test]
fn iteration_events_after_u32() {
    use crate::style::{IterationCount, PlayState};
    let mut spec = make_anim_spec(
        "a",
        crate::time::MIN_DURATION,
        IterationCount::Infinite,
        PlayState::Running,
    );
    spec.delay = -4096.0;
    let mut target = ActiveAnimations::new(2);
    target.add_animation(1, AnimationInstance::new(&spec, 0.0));
    target.sample_at(1, 0.0, &mut Vec::new());
    let mut events = Vec::new();
    target.sample_at(1, 1.0, &mut events);
    assert!(events.iter().any(|(_, e)| matches!(e, AnimationEvent::Animation(a) if a.kind == AnimationEventKind::Iteration && a.elapsed_time == 4097.0)), "{events:?}");
}

#[test]
fn queue_load_preserves_sample() {
    use crate::style::{IterationCount, PlayState};
    let spec = make_anim_spec("a", 2.0, IterationCount::Infinite, PlayState::Running);
    let mut target = ActiveAnimations::new(2);
    target.add_animation(1, AnimationInstance::new(&spec, 0.0));
    let mut events = Vec::new();
    target.sample_at(1, 0.0, &mut events);
    let transition = TransitionInstance::new(
        "opacity".into(),
        CssValue::Number(0.0),
        CssValue::Number(1.0),
        2.0,
        0.0,
        TimingFunction::Linear,
    );
    assert!(target.add_transition(1, transition).is_empty());
    events.resize(MAX_EVENTS_PER_TICK - 1, events[0].clone());
    target.sample_at(1, 1.0, &mut events);
    assert_eq!(target.active_animations()[0].progress(), Some(0.5));
    assert_eq!(
        target.active_transitions()[0].current_value(),
        Some(CssValue::Number(0.5))
    );
    assert_eq!(events.len(), MAX_EVENTS_PER_TICK);
    target.sample_at(1, 2.0, &mut events);
    assert!(target.active_transitions().is_empty());
    assert_eq!(events.len(), MAX_EVENTS_PER_TICK);
}

#[test]
fn short_duration_keeps_adjacent_iteration_boundaries_distinct() {
    use crate::style::{IterationCount, PlayState};
    let unit = crate::time::MIN_DURATION;
    let mut spec = make_anim_spec(
        "a",
        3.0 * unit,
        IterationCount::Infinite,
        PlayState::Running,
    );
    spec.delay = -2.0_f32.powi(30);
    let mut target = ActiveAnimations::new(2);
    target.add_animation(1, AnimationInstance::new(&spec, 0.0));
    target.sample_at(1, 0.0, &mut Vec::new());
    let mut events = Vec::new();
    target.sample_at(1, f64::from(unit), &mut events);
    assert!(events.is_empty());
    let boundary = 2.0 * f64::from(unit);
    target.sample_at(1, boundary, &mut events);
    assert!(matches!(&events[..], [(_, AnimationEvent::Animation(a))]
        if a.kind == AnimationEventKind::Iteration && a.elapsed_time == 2.0_f64.powi(30) + boundary && a.scheduled == Some(boundary)));
}

#[test]
fn iteration_one_nanosecond_before_boundary() {
    use crate::style::{IterationCount, PlayState};
    let mut spec = make_anim_spec("a", 1.0, IterationCount::Infinite, PlayState::Running);
    spec.delay = -16_777_216.0;
    let mut target = ActiveAnimations::new(2);
    target.add_animation(1, AnimationInstance::new(&spec, 0.0));
    target.sample_at(1, 0.0, &mut Vec::new());
    let mut events = Vec::new();
    target.sample_at(1, 0.999_999_999, &mut events);
    assert!(events.is_empty(), "{events:?}");
    target.sample_at(1, 1.0, &mut events);
    assert!(
        matches!(&events[..], [(_, AnimationEvent::Animation(a))] if a.kind == AnimationEventKind::Iteration && a.scheduled == Some(1.0))
    );
    events.clear();
    target.sample_at(1, 1.000_000_001, &mut events);
    assert!(events.is_empty());
}

#[test]
fn forward_iteration_elapsed_time_rounds_at_midpoint() {
    use crate::style::{IterationCount, PlayState};
    let mut spec = make_anim_spec(
        "x",
        f32::from_bits(0x3580_0001),
        IterationCount::Infinite,
        PlayState::Running,
    );
    spec.delay = 2.0_f32.powi(-54);
    let mut target = ActiveAnimations::new(2);
    target.add_animation(1, AnimationInstance::new(&spec, 0.0));
    target.sample_at(1, 1.0, &mut Vec::new());
    let mut events = vec![];
    target.sample_at(1, 4_194_304.503_907_522, &mut events);
    assert!(
        matches!(&events[..],[(_, AnimationEvent::Animation(a))] if a.kind == AnimationEventKind::Iteration && a.elapsed_time == 4_194_304.503_907_205),
        "{events:?}"
    );
}

#[test]
fn transition_selects_interior_and_final_steps_at_their_boundaries() {
    use crate::timing::StepPosition;
    let mut transition = TransitionInstance::new(
        "opacity".into(),
        CssValue::Number(0.0),
        CssValue::Number(1.0),
        1.0,
        0.0,
        TimingFunction::Steps(2, StepPosition::JumpEnd),
    );
    let mut target = ActiveAnimations::new(2);
    assert!(target.add_transition(1, transition.clone()).is_empty());
    for (now, expected) in [
        (0.499_999_999, 0.0),
        (0.5, 0.5),
        (0.500_000_001, 0.5),
        (0.999_999_999, 0.5),
        (1.0, 1.0),
        (1.000_000_001, 1.0),
    ] {
        target.sample_at(1, now, &mut Vec::new());
        transition.elapsed = now;
        assert_eq!(
            transition.current_value(),
            Some(CssValue::Number(expected)),
            "at {now}"
        );
        if now < 1.0 {
            assert_eq!(
                target.active_transitions()[0].current_value(),
                transition.current_value()
            );
        } else {
            assert!(target.active_transitions().is_empty());
        }
    }
}

#[test]
fn cubic_transition_uses_the_original_parameter_above_half_time() {
    for (x1, x2, successors) in [(0.0, 1.0, 1), (0.25, 0.75, 5)] {
        let mut transition = TransitionInstance::new(
            "order".into(),
            CssValue::Integer(0),
            CssValue::Integer(1),
            1.0,
            0.0,
            TimingFunction::CubicBezier(x1, 1.0, x2, 0.0),
        );
        transition.elapsed = f64::from_bits(0.5_f64.to_bits() + successors);
        let mut style = elidex_plugin::ComputedStyle::default();
        crate::apply::apply_animated_value(
            &mut style,
            "order",
            &transition.current_value().unwrap(),
        );
        assert_eq!(style.order, 1, "at successor {successors}");
    }
}

#[test]
fn cubic_transition_rounds_the_inverse_before_interpolating_order() {
    let mut transition = TransitionInstance::new(
        "order".into(),
        CssValue::Integer(0),
        CssValue::Integer(1),
        1.0,
        0.0,
        TimingFunction::CubicBezier(0.0, 5.0, 0.0, -4.0),
    );
    // x(u) = u³. At this time the inverse rounds to nextUp(0.5),
    // whose eased value falls just below the integer rounding threshold.
    transition.elapsed = 0.125_f64.next_up().next_up();
    let mut style = elidex_plugin::ComputedStyle::default();
    crate::apply::apply_animated_value(&mut style, "order", &transition.current_value().unwrap());
    assert_eq!(style.order, 0);
}

#[test]
fn cubic_transition_preserves_integer_tie_at_exact_parameter() {
    // At parameter 1/2, x = 3/16 + 1/8 and y = 3/8 + 1/8.
    // Reflecting the x controls exercises inversion from the upper endpoint.
    for (x1, x2, time) in [(0.0, 0.5, 0.3125), (0.5, 1.0, 0.6875)] {
        let mut transition = TransitionInstance::new(
            "order".into(),
            CssValue::Integer(0),
            CssValue::Integer(1),
            1.0,
            0.0,
            TimingFunction::CubicBezier(x1, 0.0, x2, 1.0),
        );
        transition.elapsed = time;
        let mut style = elidex_plugin::ComputedStyle::default();
        crate::apply::apply_animated_value(
            &mut style,
            "order",
            &transition.current_value().unwrap(),
        );
        assert_eq!(style.order, 1, "at {time}");
    }
}

#[test]
fn cubic_transition_near_stationary_midpoint() {
    let mut transition = TransitionInstance::new(
        "opacity".into(),
        CssValue::Number(0.0),
        CssValue::Number(1.0),
        1.0,
        0.0,
        TimingFunction::CubicBezier(1.0, 0.0, 2.0_f32.powi(-60), 0.0),
    );
    // With u = 1/2 + d, x - 1/2 = 4d³ + 3·2⁻⁶⁰·u²·(1-u).
    // Reference y = u³ from 100-decimal-digit bisection of the Bernstein curve.
    for (time, expected) in [
        (0.5_f64.next_down(), 0.124_998_194_163_868_4),
        (0.5, 0.124_999_675_073_893_04),
        (0.5_f64.next_up(), 0.125_002_268_589_387_3),
    ] {
        transition.elapsed = time;
        let Some(CssValue::Number(actual)) = transition.current_value() else {
            panic!("missing opacity at {time}");
        };
        assert!(
            (f64::from(actual) - expected).abs() <= f64::from(actual.next_up() - actual),
            "at {time}: {actual} vs {expected}"
        );
    }
}

#[test]
fn precision_cubic_transition() {
    let transition = TransitionInstance::new(
        "opacity".into(),
        CssValue::Number(0.0),
        CssValue::Number(1.0),
        1.0,
        0.0,
        TimingFunction::CubicBezier(1.0, 0.0, 1.0, 0.0),
    );
    let mut target = ActiveAnimations::new(2);
    let _ = target.add_transition(1, transition);
    target.sample_at(1, 1.0 - 2_f64.powi(-27), &mut Vec::new());
    let Some(CssValue::Number(y)) = target.active_transitions()[0].current_value() else {
        panic!()
    };
    let reference = (511.0_f64 / 512.0).powi(3);
    assert!(
        (f64::from(y) - reference).abs() <= 2_f64.powi(-24),
        "actual {y} reference {reference}"
    );
}

#[test]
fn precision_animation_step() {
    use crate::style::{IterationCount, PlayState};
    let mut spec = make_anim_spec("x", 1.0, IterationCount::Infinite, PlayState::Running);
    spec.timing_function = TimingFunction::Steps(2, crate::timing::StepPosition::JumpEnd);
    let delta = 2_f64.powi(-28);
    assert_opacity_samples(
        &spec,
        &[
            (0.5 - delta, 0.0),
            (0.5, 0.5),
            (0.5 + delta, 0.5),
            (1.0 - delta, 0.5),
            (1.0, 0.0),
            (1.0 + delta, 0.0),
        ],
    );
}
