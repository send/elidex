//! Authored lists through stylesheet registration, style resolution and effect selection.
use crate::build_pipeline_interactive;
use elidex_css_anim::detection::detect_transitions;
use elidex_css_anim::style::{AnimStyle, TransitionProperty};
use elidex_css_anim::timing::{StepPosition, TimingFunction};
use elidex_plugin::CssValue;

fn resolve(declarations: &str) -> AnimStyle {
    let css = format!("div {{ animation-duration:1s; transition-duration:1s; {declarations} }}");
    let p = build_pipeline_interactive("<div></div>", &css);
    let target = p.dom.query_by_tag("div")[0];
    let style = p.dom.world().get::<&AnimStyle>(target).unwrap();
    (*style).clone()
}

const START: TimingFunction = TimingFunction::Steps(2, StepPosition::JumpStart);
const CUBIC: TimingFunction = TimingFunction::CubicBezier(0.25, 0.0, 0.75, 0.0);

#[test]
fn element_timing_lists_substitute_and_recover_at_the_declaration_boundary() {
    let style = resolve("--curves:steps(2,jump-start),linear; animation-timing-function:var(--curves); transition-timing-function:var(--missing,cubic-bezier(.25,0,.75,0),linear)");
    assert_eq!(
        style.animation_timing_function,
        [START, TimingFunction::Linear]
    );
    assert_eq!(
        style.transition_timing_function,
        [CUBIC, TimingFunction::Linear]
    );
    for property in ["animation-timing-function", "transition-timing-function"] {
        let timing_list = |style: AnimStyle| {
            if property == "animation-timing-function" {
                style.animation_timing_function
            } else {
                style.transition_timing_function
            }
        };
        let initial = timing_list(resolve(&format!("{property}:ease")));
        assert_eq!(initial, [TimingFunction::EASE]);
        for (value, expected) in [
            (
                "linear,unknown,step-end",
                vec![TimingFunction::Steps(1, StepPosition::JumpStart)],
            ),
            ("var(--invalid)", initial),
        ] {
            let style = resolve(&format!(
                "--invalid:linear,unknown,step-end; {property}:step-start; {property}:{value}"
            ));
            assert_eq!(timing_list(style), expected, "{property}: {value}");
        }
    }
}

#[test]
fn element_easing_selection_uses_the_base_property_length() {
    let changed = ["opacity", "width", "height"].map(|name| {
        (
            name.to_owned(),
            CssValue::Number(0.0),
            CssValue::Number(1.0),
        )
    });
    for (names, properties, used) in [
        (
            "a,b,c",
            "opacity,width,height",
            vec![START, TimingFunction::Linear, START],
        ),
        ("a", "opacity", vec![START]),
    ] {
        let style = resolve(&format!("animation-name:{names}; transition-property:{properties}; animation-timing-function:steps(2,start),linear; transition-timing-function:steps(2,start),linear"));
        assert_eq!(
            style.animation_timing_function,
            [START, TimingFunction::Linear]
        );
        assert_eq!(
            style.transition_timing_function,
            [START, TimingFunction::Linear]
        );
        let animations: Vec<_> = (0..style.animation_name.len())
            .map(|i| style.animation_spec(i).timing_function)
            .collect();
        let transitions: Vec<_> = detect_transitions(&style, &changed)
            .into_iter()
            .map(|t| t.timing_function)
            .collect();
        assert_eq!(animations, used);
        assert_eq!(transitions, used);
    }
}

#[test]
fn mixed_function_arguments_survive_longhand_and_shorthand_resolution() {
    for declarations in [
        "animation:1s steps(2,start) a, 2s cubic-bezier(.25,0,.75,0) b, 3s linear c; transition:opacity 1s steps(2,start), width 2s cubic-bezier(.25,0,.75,0), height 3s linear",
        "animation-name:a,b,c;transition-property:opacity,width,height;animation-timing-function:steps(2,jump-start),cubic-bezier(.25,0,.75,0),linear;transition-timing-function:steps(2,jump-start),cubic-bezier(.25,0,.75,0),linear",
    ] {
    let style = resolve(declarations);
    assert_eq!(style.animation_name, ["a", "b", "c"]);
    assert_eq!(
        style.transition_property,
        ["opacity", "width", "height"].map(|p| TransitionProperty::Property(p.to_owned()))
    );
    assert_eq!(
        style.animation_timing_function,
        [START, CUBIC, TimingFunction::Linear]
    );
    assert_eq!(
        style.transition_timing_function,
        style.animation_timing_function
    );
    }
}

#[test]
fn escaped_identifiers_keep_the_following_transition_index() {
    for (escaped, decoded) in [(r"a\(", "a("), (r"a\,b", "a,b"), (r"a\ ", "a ")] {
        for css in [
            format!("animation-name:{escaped},b; transition-property:{escaped},opacity; transition-duration:1s,2s"),
            format!("animation:1s {escaped},2s b; transition:1s {escaped},2s opacity"),
        ] {
            let style = resolve(&css);
            assert_eq!(style.animation_name, [decoded, "b"], "{css}");
            assert_eq!(style.transition_property, [decoded, "opacity"].map(|s| TransitionProperty::Property(s.to_owned())));
            let changed = [("opacity".to_owned(), CssValue::Number(0.0), CssValue::Number(1.0))];
            let transitions = detect_transitions(&style, &changed);
            assert_eq!(transitions.len(), 1);
            assert_eq!(transitions[0].property, "opacity");
            assert_eq!(transitions[0].duration, 2.0);
        }
    }
}
