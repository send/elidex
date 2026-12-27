use super::*;

#[test]
fn timing_conversion_respects_supported_seconds() {
    let min = 2.0_f32.powi(-20);
    let max = 2.0_f32.powi(31);
    for (input, expected) in [
        (0.0, 0.0),
        (min.next_down(), min),
        (min, min),
        (min.next_up(), min.next_up()),
        (max.next_down(), max.next_down()),
        (max, max),
        (max.next_up(), max),
    ] {
        let css = format!("{input}s");
        let mut input = cssparser::ParserInput::new(&css);
        assert_eq!(
            parse_duration_time(&mut cssparser::Parser::new(&mut input)).unwrap(),
            expected
        );
    }
    for (css, expected) in [("1e40s", max), ("1e-50s", min), ("1e-44ms", min)] {
        let mut input = cssparser::ParserInput::new(css);
        assert_eq!(
            parse_duration_time(&mut cssparser::Parser::new(&mut input)).unwrap(),
            expected
        );
    }
}

#[test]
fn parse_time_seconds() {
    let mut pi = cssparser::ParserInput::new("0.3s");
    let mut parser = cssparser::Parser::new(&mut pi);
    assert_eq!(parse_time(&mut parser).unwrap(), 0.3);
}

#[test]
fn parse_time_milliseconds() {
    let mut pi = cssparser::ParserInput::new("200ms");
    let mut parser = cssparser::Parser::new(&mut pi);
    assert_eq!(parse_time(&mut parser).unwrap(), 0.2);
}

#[test]
fn parse_time_zero() {
    let mut pi = cssparser::ParserInput::new("0");
    let mut parser = cssparser::Parser::new(&mut pi);
    assert_eq!(parse_time(&mut parser).unwrap(), 0.0);
}

#[test]
fn parse_timing_ease() {
    let mut pi = cssparser::ParserInput::new("ease");
    let mut parser = cssparser::Parser::new(&mut pi);
    assert_eq!(
        parse_timing_function(&mut parser).unwrap(),
        TimingFunction::EASE
    );
}

#[test]
fn parse_timing_linear() {
    let mut pi = cssparser::ParserInput::new("linear");
    let mut parser = cssparser::Parser::new(&mut pi);
    assert_eq!(
        parse_timing_function(&mut parser).unwrap(),
        TimingFunction::Linear
    );
}

#[test]
fn parse_timing_cubic_bezier() {
    let mut pi = cssparser::ParserInput::new("cubic-bezier(0.1, 0.2, 0.3, 0.4)");
    let mut parser = cssparser::Parser::new(&mut pi);
    assert_eq!(
        parse_timing_function(&mut parser).unwrap(),
        TimingFunction::CubicBezier(0.1, 0.2, 0.3, 0.4)
    );
}

#[test]
fn parse_timing_cubic_bezier_out_of_range() {
    // x1 must be in [0, 1]
    let mut pi = cssparser::ParserInput::new("cubic-bezier(1.5, 0.0, 0.5, 1.0)");
    let mut parser = cssparser::Parser::new(&mut pi);
    assert!(parse_timing_function(&mut parser).is_err());
}

#[test]
fn parse_timing_steps() {
    let mut pi = cssparser::ParserInput::new("steps(4, start)");
    let mut parser = cssparser::Parser::new(&mut pi);
    assert_eq!(
        parse_timing_function(&mut parser).unwrap(),
        TimingFunction::Steps(4, StepPosition::JumpStart)
    );
}

#[test]
fn parse_timing_steps_default_end() {
    let mut pi = cssparser::ParserInput::new("steps(3)");
    let mut parser = cssparser::Parser::new(&mut pi);
    assert_eq!(
        parse_timing_function(&mut parser).unwrap(),
        TimingFunction::Steps(3, StepPosition::JumpEnd)
    );
}

#[test]
fn parse_timing_step_start() {
    let mut pi = cssparser::ParserInput::new("step-start");
    let mut parser = cssparser::Parser::new(&mut pi);
    assert_eq!(
        parse_timing_function(&mut parser).unwrap(),
        TimingFunction::Steps(1, StepPosition::JumpStart)
    );
}

#[test]
fn parse_transition_property_single() {
    let mut pi = cssparser::ParserInput::new("opacity");
    let mut parser = cssparser::Parser::new(&mut pi);
    let decls = parse_transition_property(&mut parser).unwrap();
    assert_eq!(decls.len(), 1);
    assert_eq!(decls[0].value, CssValue::RawTokens("opacity".into()));
}

#[test]
fn parse_transition_property_all() {
    let mut pi = cssparser::ParserInput::new("all");
    let mut parser = cssparser::Parser::new(&mut pi);
    let decls = parse_transition_property(&mut parser).unwrap();
    assert_eq!(decls[0].value, CssValue::RawTokens("all".into()));
}

#[test]
fn parse_transition_property_multiple() {
    let mut pi = cssparser::ParserInput::new("opacity, width, color");
    let mut parser = cssparser::Parser::new(&mut pi);
    let decls = parse_transition_property(&mut parser).unwrap();
    assert_eq!(
        decls[0].value,
        CssValue::RawTokens("opacity, width, color".into())
    );
}

#[test]
fn parse_time_list_single() {
    let mut pi = cssparser::ParserInput::new("0.3s");
    let mut parser = cssparser::Parser::new(&mut pi);
    let decls = parse_time_list("transition-duration", &mut parser).unwrap();
    assert_eq!(decls[0].value, CssValue::Time(0.3));
}

#[test]
fn parse_time_list_multiple() {
    let mut pi = cssparser::ParserInput::new("0.3s, 0.5s");
    let mut parser = cssparser::Parser::new(&mut pi);
    let decls = parse_time_list("transition-duration", &mut parser).unwrap();
    match &decls[0].value {
        CssValue::List(items) => {
            assert_eq!(items.len(), 2);
            assert_eq!(items[0], CssValue::Time(0.3));
            assert_eq!(items[1], CssValue::Time(0.5));
        }
        _ => panic!("expected List"),
    }
}

#[test]
fn parse_animation_name_single() {
    let mut pi = cssparser::ParserInput::new("fadeIn");
    let mut parser = cssparser::Parser::new(&mut pi);
    let decls = parse_animation_name(&mut parser).unwrap();
    assert_eq!(decls[0].value, CssValue::RawTokens("fadeIn".into()));
}

#[test]
fn parse_animation_name_none() {
    let mut pi = cssparser::ParserInput::new("none");
    let mut parser = cssparser::Parser::new(&mut pi);
    let decls = parse_animation_name(&mut parser).unwrap();
    assert_eq!(decls[0].value, CssValue::RawTokens("none".into()));
}

#[test]
fn parse_iteration_count_number() {
    let mut pi = cssparser::ParserInput::new("3");
    let mut parser = cssparser::Parser::new(&mut pi);
    let decls = parse_iteration_count(&mut parser).unwrap();
    assert_eq!(decls[0].value, CssValue::RawTokens("3".into()));
}

#[test]
fn parse_iteration_count_infinite() {
    let mut pi = cssparser::ParserInput::new("infinite");
    let mut parser = cssparser::Parser::new(&mut pi);
    let decls = parse_iteration_count(&mut parser).unwrap();
    assert_eq!(decls[0].value, CssValue::RawTokens("infinite".into()));
}

#[test]
fn parse_direction_keywords() {
    let mut pi = cssparser::ParserInput::new("alternate");
    let mut parser = cssparser::Parser::new(&mut pi);
    let decls = parse_animation_direction(&mut parser).unwrap();
    assert_eq!(decls[0].value, CssValue::RawTokens("alternate".into()));
}

#[test]
fn parse_fill_mode_both() {
    let mut pi = cssparser::ParserInput::new("both");
    let mut parser = cssparser::Parser::new(&mut pi);
    let decls = parse_animation_fill_mode(&mut parser).unwrap();
    assert_eq!(decls[0].value, CssValue::RawTokens("both".into()));
}

#[test]
fn parse_play_state_paused() {
    let mut pi = cssparser::ParserInput::new("paused");
    let mut parser = cssparser::Parser::new(&mut pi);
    let decls = parse_animation_play_state(&mut parser).unwrap();
    assert_eq!(decls[0].value, CssValue::RawTokens("paused".into()));
}

#[test]
fn keyframes_parse_basic() {
    let rule = parse_keyframes("fadeIn", "from { opacity: 0; } to { opacity: 1; }");
    assert_eq!(rule.name, "fadeIn");
    assert_eq!(rule.keyframes.len(), 2);
    assert_eq!(rule.keyframes[0].offset, 0.0);
    assert_eq!(rule.keyframes[1].offset, 1.0);
}

#[test]
fn keyframes_parse_percentage() {
    let rule = parse_keyframes(
        "slide",
        "0% { width: 0px; } 50% { width: 50px; } 100% { width: 100px; }",
    );
    assert_eq!(rule.keyframes.len(), 3);
    assert_eq!(rule.keyframes[0].offset, 0.0);
    assert_eq!(rule.keyframes[1].offset, 0.5);
    assert_eq!(rule.keyframes[2].offset, 1.0);
}

#[test]
fn keyframes_parse_multiple_selectors() {
    let rule = parse_keyframes("test", "0%, 100% { opacity: 1; } 50% { opacity: 0; }");
    // 0% and 100% share same block → 2 keyframes, plus 50% → 3 total
    assert_eq!(rule.keyframes.len(), 3);
}

#[test]
fn keyframes_parse_color() {
    let rule = parse_keyframes("color-anim", "from { color: red; } to { color: blue; }");
    assert_eq!(
        rule.keyframes[0].declarations[0].value,
        CssValue::Color(elidex_plugin::CssColor::RED)
    );
    assert_eq!(
        rule.keyframes[1].declarations[0].value,
        CssValue::Color(elidex_plugin::CssColor::BLUE)
    );
}

#[test]
fn transition_shorthand_basic() {
    let mut pi = cssparser::ParserInput::new("opacity 0.3s ease");
    let mut parser = cssparser::Parser::new(&mut pi);
    let decls = parse_transition_shorthand(&mut parser).unwrap();
    assert_eq!(decls.len(), 4);
    // property
    assert_eq!(decls[0].property, "transition-property");
    assert_eq!(decls[0].value, CssValue::RawTokens("opacity".into()));
    // duration
    assert_eq!(decls[1].property, "transition-duration");
    assert_eq!(decls[1].value, CssValue::Time(0.3));
}

#[test]
fn hex_color_parse() {
    let value = elidex_css::parse_raw_token_value("#ff0000");
    assert_eq!(value, CssValue::Color(elidex_plugin::CssColor::RED));
}

#[test]
fn hex_color_short() {
    let value = elidex_css::parse_raw_token_value("#f00");
    assert_eq!(
        value,
        CssValue::Color(elidex_plugin::CssColor::rgb(255, 0, 0))
    );
}

// F22: Multi-transition shorthand parse test.
//
// "opacity 0.3s, transform 0.5s ease-in" should produce two sets of
// transition longhand values, each property carrying two comma-separated
// entries.
#[test]
fn transition_shorthand_multi_value() {
    let mut pi = cssparser::ParserInput::new("opacity 0.3s, transform 0.5s ease-in");
    let mut parser = cssparser::Parser::new(&mut pi);
    let decls = parse_transition_shorthand(&mut parser).unwrap();

    // Should produce 4 longhands: property, duration, timing-function, delay
    assert_eq!(decls.len(), 4);

    // transition-property: "opacity, transform"
    assert_eq!(decls[0].property, "transition-property");
    assert_eq!(
        decls[0].value,
        CssValue::RawTokens("opacity, transform".into())
    );

    // transition-duration: list with 0.3s and 0.5s
    assert_eq!(decls[1].property, "transition-duration");
    match &decls[1].value {
        CssValue::List(items) => {
            assert_eq!(items.len(), 2);
            assert_eq!(items[0], CssValue::Time(0.3));
            assert_eq!(items[1], CssValue::Time(0.5));
        }
        other => panic!("expected List for transition-duration, got {other:?}"),
    }

    // transition-timing-function: the second entry should be ease-in.
    // ease-in is stored internally as CubicBezier(0.42, 0.0, 1.0, 1.0) and
    // serialized as "cubic-bezier(0.42, 0, 1, 1)".
    assert_eq!(decls[2].property, "transition-timing-function");
    let tf_str = match &decls[2].value {
        CssValue::RawTokens(s) => s.clone(),
        other => panic!("expected String for timing-function, got {other:?}"),
    };
    // The string contains two entries: the default "ease" for the first
    // transition and "ease-in" for the second (named curve serialization).
    assert!(
        tf_str.contains("ease-in"),
        "second timing function should be ease-in: {tf_str}"
    );
}

// F23: steps(1, jump-none) should be rejected.
//
// Per CSS Easing Functions Level 2, jump-none requires at least 2 steps
// because jump-none produces (n-1) intervals and 0 intervals is invalid.
#[test]
fn steps_jump_none_count_one_rejected() {
    let mut pi = cssparser::ParserInput::new("steps(1, jump-none)");
    let mut parser = cssparser::Parser::new(&mut pi);
    assert!(
        parse_timing_function(&mut parser).is_err(),
        "steps(1, jump-none) should be rejected: n=1 with jump-none produces 0 intervals"
    );
}

#[test]
fn keyframes_reject_important_declarations() {
    for opacity in [".5 !important", "var(--a,.5) !ImPoRtAnT"] {
        let rule = parse_keyframes(
            "test",
            &format!("from {{ opacity: {opacity}; width: 2px; }}"),
        );
        let frame = &rule.keyframes[0];
        assert_eq!(frame.declarations.len(), 1);
        assert_eq!(frame.declarations[0].property, "width");
    }
}

// S4-2: Missing from/to keyframes should be auto-generated.
#[test]
fn keyframes_auto_generate_from_to() {
    let rule = parse_keyframes("test", "50% { opacity: 0.5; }");
    assert_eq!(rule.keyframes.len(), 3, "should have from, 50%, and to");
    assert_eq!(rule.keyframes[0].offset, 0.0);
    assert!(
        rule.keyframes[0].declarations.is_empty(),
        "synthesized from should have empty declarations"
    );
    assert_eq!(rule.keyframes[1].offset, 0.5);
    assert_eq!(rule.keyframes[2].offset, 1.0);
    assert!(
        rule.keyframes[2].declarations.is_empty(),
        "synthesized to should have empty declarations"
    );
}

// S4-2: Existing from/to should not be duplicated.
#[test]
fn keyframes_no_duplicate_from_to() {
    let rule = parse_keyframes(
        "test",
        "from { opacity: 0; } 50% { opacity: 0.5; } to { opacity: 1; }",
    );
    assert_eq!(rule.keyframes.len(), 3);
    assert!(!rule.keyframes[0].declarations.is_empty());
    assert!(!rule.keyframes[2].declarations.is_empty());
}

#[test]
fn keyframes_preserve_quoted_and_commented_delimiters() {
    let rule = parse_keyframes(
        "test",
        r#"from { content: "\"};!important"; width: 2px/*;}*/; } to { opacity: 1; }"#,
    );
    assert_eq!(rule.keyframes[0].declarations.len(), 2);
    assert_eq!(rule.keyframes[1].declarations[0].property, "opacity");
}

#[test]
fn keyframes_with_content_brace_in_string() {
    let rule = parse_keyframes(
        "test",
        r#"from { content: "}"; opacity: 0; } to { opacity: 1; }"#,
    );
    assert_eq!(rule.keyframes.len(), 2);
    assert!(!rule.keyframes[0].declarations.is_empty());
}

// Per-keyframe timing function (CSS Animations L1 §3.1).
#[test]
fn keyframes_per_keyframe_timing_function() {
    let rule = parse_keyframes(
        "test",
        "from { opacity: 0; animation-timing-function: ease-in; } to { opacity: 1; }",
    );
    assert_eq!(rule.keyframes.len(), 2);
    // The from keyframe should have a per-keyframe timing function.
    assert_eq!(
        rule.keyframes[0].timing_function,
        Some(IntervalTiming::Resolved(TimingFunction::EASE_IN)),
    );
    // animation-timing-function should be removed from declarations.
    assert!(
        rule.keyframes[0]
            .declarations
            .iter()
            .all(|d| d.property != "animation-timing-function"),
        "animation-timing-function should not be in declarations"
    );
    // The to keyframe should have no per-keyframe timing function.
    assert_eq!(rule.keyframes[1].timing_function, None);
}

// Per-keyframe timing with steps().
#[test]
fn keyframes_per_keyframe_timing_steps() {
    let rule = parse_keyframes(
        "test",
        "0% { width: 0px; animation-timing-function: steps(4, end); } 100% { width: 100px; }",
    );
    assert_eq!(
        rule.keyframes[0].timing_function,
        Some(IntervalTiming::Resolved(TimingFunction::Steps(
            4,
            StepPosition::JumpEnd
        ))),
    );
}

// No per-keyframe timing when not declared.
#[test]
fn keyframes_no_per_keyframe_timing() {
    let rule = parse_keyframes("test", "from { opacity: 0; } to { opacity: 1; }");
    assert_eq!(rule.keyframes[0].timing_function, None);
    assert_eq!(rule.keyframes[1].timing_function, None);
}

#[test]
fn keyframes_preserve_pending_timing_and_value_spans() {
    for (source, fallback) in [("var(--ease,)", ""), ("var(--ease,linear)", "linear")] {
        let rule = parse_keyframes("t", &format!(
            "from {{ animation-timing-function: linear }} from {{ animation-timing-function: {source}; opacity:var(--alpha,.5/*;}}*/); width:2px; animation-timing-function:ease !IMPORTANT }} to {{ width: 4px }}"
        ));
        let frame = &rule.keyframes[0];
        let Some(IntervalTiming::Pending(seq)) = &frame.timing_function else {
            panic!("expected pending interval timing");
        };
        let range = seq.arguments(0).1.unwrap();
        let text: String = seq.items()[range]
            .iter()
            .map(|c| &seq.source()[c.span.clone()])
            .collect();
        assert_eq!(text, fallback);
        assert_eq!(frame.declarations.len(), 2);
        assert_eq!(
            frame.declarations[0].value.to_css_string(),
            "var(--alpha,.5/*;}*/)"
        );
        assert_eq!(frame.declarations[1].property, "width");
        assert_eq!(
            rule.keyframes[1].declarations[0].value.to_css_string(),
            "4px"
        );
    }
}

#[test]
fn authored_name_forms_serialize_as_identifiers_except_reserved_words() {
    use elidex_plugin::CssPropertyHandler;
    for (property, source, expected) in [
        (
            "animation-name",
            r#"NoNe, "none", "None", "a,b", "Fade", "default", "initial""#,
            r#"none, "none", "None", a\,b, Fade, "default", "initial""#,
        ),
        (
            "animation",
            r#"1s "none", 2s "a,b", 3s "Fade""#,
            r#""none", a\,b, Fade"#,
        ),
        (
            "animation",
            "1s linear linear, 2s both reverse running reverse",
            "linear, reverse",
        ),
    ] {
        let mut input = cssparser::ParserInput::new(source);
        let mut parser = cssparser::Parser::new(&mut input);
        let decls = crate::AnimHandler.parse(property, &mut parser).unwrap();
        assert!(parser.is_exhausted());
        assert_eq!(decls[0].value.to_css_string(), expected);
    }
}

#[test]
fn shorthand_names_stop_before_inline_declaration_boundaries() {
    let mut registry = elidex_plugin::CssPropertyRegistry::new();
    crate::AnimHandler::register(&mut registry);
    let decls = elidex_css::parse_declaration_block_with_registry(
        r#"animation:1s "none" !important; transition: 2s opacity; animation-name: Last"#,
        Some(&registry),
    );
    assert_eq!(decls.len(), 13);
    assert!(decls[..8].iter().all(|d| d.important));
    assert_eq!(decls[0].value.to_css_string(), r#""none""#);
    assert_eq!(decls[8].value.to_css_string(), "opacity");
    assert_eq!(decls[12].value.to_css_string(), "Last");
}
