use super::{make_anim_spec, ActiveAnimations, AnimationEngine, AnimationInstance};
use crate::apply::apply_animated_value;
use crate::instance::TransitionInstance;
use crate::style::{IterationCount, PlayState};
use crate::timing::TimingFunction;
use elidex_plugin::{ComputedStyle, CssValue};

// At p = 1 − 2⁻⁵³, the weights of 1 and 2⁻⁵⁴ sum to 3 × 2⁻⁵⁴ at f32 output.
fn assert_weighted_opacity(value: &CssValue) {
    let mut style = ComputedStyle::default();
    apply_animated_value(&mut style, "opacity", value);
    assert_eq!(style.opacity.to_bits(), 0x2540_0000);
}

#[test]
fn weighted_opacity_transition_near_end() {
    let transition = TransitionInstance::new(
        "opacity".into(),
        CssValue::Number(1.0),
        CssValue::Number(2.0_f32.powi(-54)),
        1.0,
        0.0,
        TimingFunction::Linear,
    );
    let mut target = ActiveAnimations::new(2);
    assert!(target.add_transition(1, transition).is_empty());
    target.sample_at(1, 1.0_f64.next_down(), &mut Vec::new());
    assert_weighted_opacity(&target.active_transitions()[0].current_value().unwrap());
}

#[test]
fn weighted_opacity_keyframes_near_end() {
    let spec = make_anim_spec("fade", 1.0, IterationCount::Number(1.0), PlayState::Running);
    let rule = format!("from {{opacity: 1}} to {{opacity: {}}}", 2.0_f32.powi(-54));
    let mut engine = AnimationEngine::new();
    engine.register_keyframes(crate::parse::parse_keyframes("fade", &rule));
    let mut target = ActiveAnimations::new(2);
    target.add_animation(1, AnimationInstance::new(&spec, 0.0));
    target.sample_at(1, 1.0_f64.next_down(), &mut Vec::new());
    let animation = &target.active_animations()[0];
    let values = engine.keyframe_values(
        "fade",
        animation.keyframe_sample().unwrap(),
        Some(animation.timing_function()),
        None,
    );
    assert_eq!(values.len(), 1);
    assert_eq!(values[0].0, "opacity");
    assert_weighted_opacity(&values[0].1);
}
