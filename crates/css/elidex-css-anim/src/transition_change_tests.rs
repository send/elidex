//! CSS Transitions 1 §3 #starting, steps 2 and 4.2.
use super::*;
use crate::style::{AnimStyle, TransitionProperty};

fn opacity(duration: f32, delay: f32) -> AnimStyle {
    AnimStyle {
        transition_property: vec![
            TransitionProperty::All,
            TransitionProperty::Property("opacity".into()),
        ],
        transition_duration: vec![2.0, duration],
        transition_delay: vec![delay],
        ..AnimStyle::default()
    }
}

fn started() -> ActiveAnimations {
    let mut target = ActiveAnimations::new(0);
    let transition = TransitionInstance::new(
        "opacity".into(),
        CssValue::Number(1.0),
        CssValue::Number(0.0),
        1.0,
        0.0,
        TimingFunction::Linear,
    );
    assert!(target.add_transition(1, transition).is_empty());
    tick(&mut target, 0.5);
    target
}

#[test]
fn changed_endpoint_without_positive_duration_cancels_once() {
    for (duration, delay) in [(0.0, 0.0), (1.0, -1.0), (1.0, -1.5)] {
        let mut target = started();
        let style = opacity(duration, delay);
        let mut events = Vec::new();
        let end = CssValue::Number(0.0);
        // Merely changing the timing does not interrupt an unchanged endpoint.
        assert!(target
            .transition_before_change(1, "opacity", end.clone(), &end, &style, &mut events)
            .is_none());
        assert_eq!(target.active_transitions().len(), 1);
        assert!(events.is_empty());
        let after = CssValue::Number(0.75);
        assert!(target
            .transition_before_change(1, "opacity", end, &after, &style, &mut events)
            .is_none());
        assert!(matches!(&events[..],
            [(_, AnimationEvent::Transition(TransitionEventData {kind: TransitionEventKind::Cancel, property, ..}))] if property == "opacity"
        ));
        // No sampled transition overrides the new computed opacity.
        assert!(target.active_transitions().is_empty());
        assert!(tick(&mut target, 1.0).is_empty());
    }
}

#[test]
fn changed_completed_endpoint_without_positive_duration_clears_history() {
    let mut target = started();
    tick(&mut target, 0.5);
    assert!(target.has_transition_history());
    let mut events = Vec::new();
    assert!(target
        .transition_before_change(
            1,
            "opacity",
            CssValue::Number(0.0),
            &CssValue::Number(0.75),
            &opacity(1.0, -1.0),
            &mut events
        )
        .is_none());
    assert!(!target.has_transition_history());
    assert!(events.is_empty());
}
