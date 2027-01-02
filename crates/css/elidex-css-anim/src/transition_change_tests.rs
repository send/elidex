//! CSS Transitions 1 §3 #starting, steps 2 and 4.2.
use super::*;
use crate::detection::TransitionList;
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
            .transition_before_change(
                1,
                "opacity",
                end.clone(),
                &end,
                &TransitionList::new(&style, None),
                &mut events
            )
            .is_none());
        assert_eq!(target.active_transitions().len(), 1);
        assert!(events.is_empty());
        let after = CssValue::Number(0.75);
        assert!(target
            .transition_before_change(
                1,
                "opacity",
                end,
                &after,
                &TransitionList::new(&style, None),
                &mut events
            )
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
            &TransitionList::new(&opacity(1.0, -1.0), None),
            &mut events
        )
        .is_none());
    assert!(!target.has_transition_history());
    assert!(events.is_empty());
}

#[test]
fn background_change_to_current_mixed_value_only_cancels() {
    use elidex_plugin::{CalcExpr, Comparison, ResolveContext};
    let comparison = || {
        CalcExpr::Compare(
            Comparison::Min,
            vec![CalcExpr::Percentage(10.), CalcExpr::Percentage(20.)],
        )
    };
    for name in ["background-position", "background-size"] {
        let layer = |x| {
            crate::interpolate::layers::computed(
                name,
                &CssValue::SpaceList(vec![x, CssValue::Percentage(50.)]),
                &ResolveContext::default(),
            )
        };
        let style = AnimStyle {
            transition_property: vec![TransitionProperty::Property(name.into())],
            transition_duration: vec![1.],
            ..AnimStyle::default()
        };
        let end = layer(CssValue::Percentage(50.));
        for (start, midpoint) in [
            (
                CssValue::Length(10., LengthUnit::Px),
                CalcExpr::Add(
                    Box::new(CalcExpr::Percentage(25.)),
                    Box::new(CalcExpr::Length(5., LengthUnit::Px)),
                ),
            ),
            (
                CssValue::Calc(Box::new(comparison())),
                CalcExpr::Add(
                    Box::new(CalcExpr::Mul(
                        Box::new(comparison()),
                        Box::new(CalcExpr::Number(0.5)),
                    )),
                    Box::new(CalcExpr::Percentage(25.)),
                ),
            ),
        ] {
            let mut target = ActiveAnimations::new(0);
            let transition = TransitionInstance::new(
                name.into(),
                layer(start),
                end.clone(),
                1.,
                0.,
                TimingFunction::Linear,
            );
            assert!(target.add_transition(1, transition).is_empty());
            tick(&mut target, 0.5);
            let after = layer(CssValue::Calc(Box::new(midpoint)));
            let mut events = Vec::new();
            assert!(target
                .transition_before_change(
                    1,
                    name,
                    end.clone(),
                    &after,
                    &TransitionList::new(&style, None),
                    &mut events
                )
                .is_none());
            assert!(target.active_transitions().is_empty());
            assert!(matches!(
                &events[..],
                [(
                    _,
                    AnimationEvent::Transition(TransitionEventData {
                        kind: TransitionEventKind::Cancel,
                        ..
                    })
                )]
            ));
        }
    }
}
