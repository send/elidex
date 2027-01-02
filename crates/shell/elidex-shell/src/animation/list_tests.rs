//! Authored lists through stylesheet registration, style resolution and effect selection.
use crate::build_pipeline_interactive;
use elidex_css_anim::detection::{detect_transitions, TransitionList};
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
            .map(|i| style.animation_spec(i).unwrap().timing_function)
            .collect();
        let transitions: Vec<_> = detect_transitions(&TransitionList::new(&style, None), &changed)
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
    assert_eq!(style.animation_name, ["a", "b", "c"].map(|s|Some(s.to_owned())));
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
            assert_eq!(style.animation_name, [decoded, "b"].map(|s|Some(s.to_owned())), "{css}");
            assert_eq!(style.transition_property, [decoded, "opacity"].map(|s| TransitionProperty::Property(s.to_owned())));
            let changed = [("opacity".to_owned(), CssValue::Number(0.0), CssValue::Number(1.0))];
            let transitions = detect_transitions(&TransitionList::new(&style,None), &changed);
            assert_eq!(transitions.len(), 1);
            assert_eq!(transitions[0].property, "opacity");
            assert_eq!(transitions[0].duration, 2.0);
        }
    }
}

#[test]
fn authored_name_forms_reject_invalid_lists_as_a_unit() {
    for invalid in [
        "animation-name:x, default",
        "animation-name:x, initial",
        "animation-name:x, REVERT-RULE",
        "animation-name:x, \"\"",
        "animation:1s initial",
        "animation:1s x y",
        "animation:1s x,",
        "animation:1s default",
    ] {
        let style = resolve(&format!("animation-name:old; {invalid}"));
        assert_eq!(
            style.animation_name,
            resolve("animation-name:old").animation_name,
            "{invalid}"
        );
    }
    for invalid in [
        "transition-property:x, none",
        "transition-property:x, default",
        "transition-property:x, Revert",
        "transition:1s none, 2s x",
        "transition:1s initial",
        "transition:1s x y",
    ] {
        let style = resolve(&format!("transition-property:opacity; {invalid}"));
        assert_eq!(
            style.transition_property,
            [TransitionProperty::Property("opacity".into())],
            "{invalid}"
        );
    }
}

#[test]
fn quoted_names_keep_reserved_words_and_slots_through_resolution() {
    let expected = [
        None,
        Some("none"),
        Some("default"),
        Some("initial"),
        Some("a,b"),
        Some("a b"),
        Some("Fade"),
    ]
    .map(|x| x.map(str::to_owned));
    for css in [
        r#"animation-name: NoNe,"none","default","initial","a,b","a b",Fade"#,
        r#"animation: 1s,1s "none",1s "default",1s "initial",1s a\,b,1s "a b",1s "Fade""#,
    ] {
        let style = resolve(css);
        assert_eq!(style.animation_name, expected, "{css}");
        assert!(style.animation_spec(0).is_none());
        assert_eq!(style.animation_spec(1).unwrap().name, "none");
    }
    assert_eq!(
        resolve("animation:3s none backwards").animation_name,
        [Some("backwards".into())]
    );
    assert_eq!(
        resolve("transition:1s NoNe").transition_property,
        [TransitionProperty::None]
    );
    assert_eq!(
        resolve("transition-property:all,--Mixed").transition_property,
        [
            TransitionProperty::All,
            TransitionProperty::Property("--Mixed".into())
        ]
    );
}

#[test]
fn shorthand_matching_preserves_the_original_timing_indices() {
    use elidex_plugin::{CssColor, LengthUnit};
    let mut changes: Vec<_> = ["top", "right", "bottom", "left"]
        .map(|side| {
            (
                format!("border-{side}-color"),
                CssValue::Color(CssColor::BLACK),
                CssValue::Color(CssColor::WHITE),
            )
        })
        .into();
    for name in ["width", "margin-left", "margin-right"] {
        changes.push((
            name.into(),
            CssValue::Length(1., LengthUnit::Px),
            CssValue::Length(2., LengthUnit::Px),
        ));
    }
    for (names, indices) in [
        ("border-color", vec![0, 0, 0, 0]),
        ("border-color,border-left-color", vec![0, 0, 0, 1]),
        ("border-left-color,border-color", vec![1, 1, 1, 1]),
        (
            "all,border-color,unknown,border-left-color",
            vec![1, 1, 1, 3, 0, 0, 0],
        ),
        ("border-left-color,border-color,all", vec![2; 7]),
        (
            "all,border-color,border-left-color",
            vec![1, 1, 1, 2, 0, 0, 0],
        ),
        ("border,border-top-color", vec![1, 0, 0, 0]),
        ("margin,margin-left", vec![1, 0]),
    ] {
        let style=resolve(&format!("transition-property:{names}; transition-duration:1s,2s; transition-delay:0s,.1s,.2s; transition-timing-function:linear,ease-in"));
        let actual = detect_transitions(&TransitionList::new(&style, None), &changes);
        let expected: Vec<_> = changes
            .iter()
            .skip(if names.starts_with("margin") { 5 } else { 0 })
            .zip(indices)
            .map(|((name, _, _), i): (_, usize)| {
                (
                    name.as_str(),
                    [1., 2.][i % 2],
                    [0., 0.1, 0.2][i % 3],
                    style.transition_timing_function[i % 2].clone(),
                )
            })
            .collect();
        let actual: Vec<_> = actual
            .iter()
            .map(|t| {
                (
                    t.property.as_str(),
                    t.duration,
                    t.delay,
                    t.timing_function.clone(),
                )
            })
            .collect();
        assert_eq!(actual, expected, "{names}");
    }
}
