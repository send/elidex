use super::*;

fn parse_prop(name: &str, input_str: &str) -> Vec<PropertyDeclaration> {
    let handler = TextHandler;
    let mut pi = cssparser::ParserInput::new(input_str);
    let mut parser = cssparser::Parser::new(&mut pi);
    handler.parse(name, &mut parser).unwrap()
}

fn parse_value(name: &str, input_str: &str) -> CssValue {
    parse_prop(name, input_str)[0].value.clone()
}

#[test]
fn list_style_type_admission_and_computed_names() {
    use elidex_plugin::{register_css_handler, CssPropertyRegistry};

    let mut registry = CssPropertyRegistry::new();
    register_css_handler(&mut registry, TextHandler);
    let mut failures = Vec::new();
    let ctx = ResolveContext::default();
    for (keyword, expected) in [
        ("disc", ListStyleType::Disc),
        ("circle", ListStyleType::Circle),
        ("square", ListStyleType::Square),
        ("decimal", ListStyleType::Decimal),
        ("decimal-leading-zero", ListStyleType::DecimalLeadingZero),
        ("lower-roman", ListStyleType::LowerRoman),
        ("upper-roman", ListStyleType::UpperRoman),
        ("lower-alpha", ListStyleType::LowerAlpha),
        ("upper-alpha", ListStyleType::UpperAlpha),
        ("lower-latin", ListStyleType::LowerLatin),
        ("upper-latin", ListStyleType::UpperLatin),
        ("none", ListStyleType::None),
    ] {
        let canonical = CssValue::Keyword(keyword.into());
        let mixed = format!("{}{}", keyword[..1].to_ascii_uppercase(), &keyword[1..]);
        let escaped = format!(r"\{:x} {}", keyword.as_bytes()[0], &keyword[1..]);
        for spelling in [keyword, &mixed, &escaped] {
            let mut check = |route: &str, parsed: Option<&CssValue>| {
                let mut style = ComputedStyle::default();
                if let Some(value) = parsed {
                    TextHandler.resolve("list-style-type", value, &ctx, &mut style);
                }
                let computed = TextHandler.get_computed("list-style-type", &style);
                if parsed != Some(&canonical)
                    || style.list_style_type != expected
                    || computed != canonical
                {
                    failures.push(format!(
                        "{keyword} {spelling:?} {route}: {parsed:?} -> {:?} -> {computed:?}",
                        style.list_style_type
                    ));
                }
            };
            for name in ["list-style-type", "list-style"] {
                let css = format!("{name}: {spelling}");
                for handlers in [None, Some(&registry)] {
                    let declarations =
                        elidex_css::parse_declaration_block_with_registry(&css, handlers);
                    let value = match declarations.as_slice() {
                        [rest @ .., decl]
                            if decl.property == "list-style-type"
                                && !decl.important
                                && rest.len() == usize::from(name == "list-style") =>
                        {
                            Some(&decl.value)
                        }
                        _ => None,
                    };
                    check(&format!("{name} registered={}", handlers.is_some()), value);
                }
            }
            // Registered declarations prefer the built-in parser, so exercise the handler directly too.
            let mut input = cssparser::ParserInput::new(spelling);
            let mut parser = cssparser::Parser::new(&mut input);
            let result = TextHandler.parse("list-style-type", &mut parser);
            let value = match result.as_deref() {
                Ok([decl]) if decl.property == "list-style-type" && parser.is_exhausted() => {
                    Some(&decl.value)
                }
                _ => None,
            };
            check("TextHandler", value);
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn list_style_position_cssom_values() {
    use elidex_css::parse_value_for_property;
    use elidex_plugin::CssPropertyRegistry;

    let mut registry = CssPropertyRegistry::new();
    TextHandler::register(&mut registry);
    let name = "list-style-position";
    for handlers in [None, Some(&registry)] {
        let parsed = parse_value_for_property(name, "InSiDe", handlers).unwrap();
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].property, name);
        assert_eq!(parsed[0].value, CssValue::Keyword("inside".into()));
        for invalid in ["", "none", "disc", "inside outside", "inside !important"] {
            assert!(
                parse_value_for_property(name, invalid, handlers).is_none(),
                "{invalid}"
            );
        }
        let expanded = parse_value_for_property("list-style", "none outside", handlers).unwrap();
        assert_eq!(expanded.len(), 2);
        assert_eq!(expanded[1].value, CssValue::Keyword("none".into()));
        assert_eq!(expanded[0].property, name);
        assert_eq!(expanded[0].value, CssValue::Keyword("outside".into()));
    }
}

#[test]
fn list_style_position_handler() {
    let name = "list-style-position";
    assert!(TextHandler.property_names().contains(&name));
    assert!(TextHandler.is_inherited(name));
    assert!(TextHandler.affects_layout(name));
    assert_eq!(
        TextHandler.initial_value(name),
        CssValue::Keyword("outside".into())
    );
    let mut style = ComputedStyle::default();
    for (input, expected) in [(r"\69 nSiDe", "inside"), ("Outside", "outside")] {
        let value = parse_value(name, input);
        assert_eq!(value, CssValue::Keyword(expected.into()));
        TextHandler.resolve(name, &value, &ResolveContext::default(), &mut style);
        assert_eq!(TextHandler.get_computed(name, &style), value);
    }
}

#[test]
fn list_style_type_handler_consumes_one_identifier() {
    let mut input = cssparser::ParserInput::new("upper-roman inside");
    let mut parser = cssparser::Parser::new(&mut input);
    TextHandler.parse("list-style-type", &mut parser).unwrap();
    parser.expect_ident_matching("inside").unwrap();
    for invalid in ["42", "unrepresented"] {
        let mut input = cssparser::ParserInput::new(invalid);
        let mut parser = cssparser::Parser::new(&mut input);
        assert!(TextHandler.parse("list-style-type", &mut parser).is_err());
    }
}

#[test]
fn cssom_attribute_webkit_requires_prefixed_support() {
    use elidex_css::css_style_attributes;
    use elidex_plugin::CssPropertyRegistry;

    let mut registry = CssPropertyRegistry::new();
    let names = [
        "WebkitExampleName",
        "webkitExampleName",
        "-webkit-example-name",
    ];
    registry.register_static("example-name", Box::new(TextHandler));
    for name in names {
        assert!(!css_style_attributes(&registry).contains_key(name));
    }
    registry.register_dynamic("-webkit-example-name".into(), Box::new(TextHandler));
    registry.register_dynamic("--custom".into(), Box::new(TextHandler));
    let attributes = css_style_attributes(&registry);
    assert!(!attributes.contains_key("--custom"));
    for name in names {
        assert_eq!(attributes.get(name).copied(), Some("-webkit-example-name"));
    }
    for name in [
        "webkit-example-name", // [spec] Invalid mixed CSS and IDL spelling.
        "webkitExample-name",
        "Webkitexamplename",
    ] {
        assert!(!attributes.contains_key(name));
    }
}

#[test]
fn property_names_count() {
    assert_eq!(TextHandler.property_names().len(), 21);
}

#[test]
fn parse_color_named() {
    let val = parse_value("color", "red");
    assert_eq!(val, CssValue::Color(CssColor::new(255, 0, 0, 255)));
}

#[test]
fn parse_color_currentcolor() {
    let val = parse_value("text-decoration-color", "currentcolor");
    assert_eq!(val, CssValue::Keyword("currentcolor".to_string()));
}

#[test]
fn parse_font_size_keyword() {
    let val = parse_value("font-size", "xx-large");
    assert_eq!(val, CssValue::Keyword("xx-large".to_string()));
}

#[test]
fn parse_font_size_length() {
    let val = parse_value("font-size", "24px");
    assert_eq!(val, CssValue::Length(24.0, LengthUnit::Px));
}

#[test]
fn parse_font_size_relative() {
    let val = parse_value("font-size", "smaller");
    assert_eq!(val, CssValue::Keyword("smaller".to_string()));
}

#[test]
fn parse_font_weight_number() {
    let val = parse_value("font-weight", "600");
    assert_eq!(val, CssValue::Number(600.0));
}

#[test]
fn parse_font_weight_keyword() {
    let val = parse_value("font-weight", "bold");
    assert_eq!(val, CssValue::Keyword("bold".to_string()));
}

#[test]
fn parse_font_family_quoted_and_generic() {
    let val = parse_value("font-family", "'Courier New', monospace");
    match val {
        CssValue::List(items) => {
            assert_eq!(items.len(), 2);
            assert_eq!(items[0], CssValue::String("Courier New".to_string()));
            assert_eq!(items[1], CssValue::Keyword("monospace".to_string()));
        }
        other => panic!("expected List, got {other:?}"),
    }
}

#[test]
fn font_family_handler_keeps_its_word_and_family_limits() {
    for count in [31, 32, 33] {
        let css = vec!["a"; count].join(" ");
        let mut input = cssparser::ParserInput::new(&css);
        let mut input = cssparser::Parser::new(&mut input);
        let d = TextHandler.parse("font-family", &mut input).unwrap();
        assert_eq!(
            d[0].value,
            CssValue::List(vec![CssValue::Keyword(vec!["a"; count.min(32)].join(" "))])
        );
        if count > 32 {
            input.expect_ident_matching("a").unwrap();
        }
        input.expect_exhausted().unwrap();
    }
    for count in [255, 256, 257] {
        let css = vec!["serif"; count].join(",");
        let mut input = cssparser::ParserInput::new(&css);
        let mut input = cssparser::Parser::new(&mut input);
        let d = TextHandler.parse("font-family", &mut input).unwrap();
        assert_eq!(
            d[0].value,
            CssValue::List(vec![CssValue::Keyword("serif".into()); count.min(256)])
        );
        if count > 256 {
            input.expect_ident_matching("serif").unwrap();
        }
        input.expect_exhausted().unwrap();
    }
}

#[test]
fn parse_font_family_multi_word_unquoted() {
    let val = parse_value("font-family", "Times New Roman, serif");
    match val {
        CssValue::List(items) => {
            assert_eq!(items.len(), 2);
            assert_eq!(items[0], CssValue::Keyword("Times New Roman".to_string()));
            assert_eq!(items[1], CssValue::Keyword("serif".to_string()));
        }
        other => panic!("expected List, got {other:?}"),
    }
}

#[test]
fn parse_line_height_normal() {
    let val = parse_value("line-height", "normal");
    assert_eq!(val, CssValue::Keyword("normal".to_string()));
}

#[test]
fn parse_line_height_number() {
    let val = parse_value("line-height", "1.5");
    assert_eq!(val, CssValue::Number(1.5));
}

#[test]
fn parse_line_height_px() {
    let val = parse_value("line-height", "24px");
    assert_eq!(val, CssValue::Length(24.0, LengthUnit::Px));
}

#[test]
fn parse_text_align_justify() {
    let val = parse_value("text-align", "justify");
    assert_eq!(val, CssValue::Keyword("justify".to_string()));
}

#[test]
fn parse_text_decoration_line_multiple() {
    let val = parse_value("text-decoration-line", "underline overline");
    match val {
        CssValue::SpaceList(items) => {
            assert_eq!(items.len(), 2);
            assert!(items.contains(&CssValue::Keyword("underline".to_string())));
            assert!(items.contains(&CssValue::Keyword("overline".to_string())));
        }
        other => panic!("expected SpaceList, got {other:?}"),
    }
}

#[test]
fn parse_text_decoration_line_none() {
    let val = parse_value("text-decoration-line", "none");
    assert_eq!(val, CssValue::Keyword("none".to_string()));
}

#[test]
fn parse_letter_spacing_normal() {
    let val = parse_value("letter-spacing", "normal");
    assert_eq!(val, CssValue::Keyword("normal".to_string()));
}

#[test]
fn parse_letter_spacing_length() {
    let val = parse_value("letter-spacing", "2px");
    assert_eq!(val, CssValue::Length(2.0, LengthUnit::Px));
}

#[test]
fn parse_writing_mode() {
    let val = parse_value("writing-mode", "vertical-rl");
    assert_eq!(val, CssValue::Keyword("vertical-rl".to_string()));
}

#[test]
fn parse_unicode_bidi() {
    assert_eq!(
        parse_value("unicode-bidi", "normal"),
        CssValue::Keyword("normal".into())
    );
    for value in [
        "embed",
        "isolate",
        "bidi-override",
        "isolate-override",
        "plaintext",
    ] {
        let mut input = cssparser::ParserInput::new(value);
        assert!(TextHandler
            .parse("unicode-bidi", &mut cssparser::Parser::new(&mut input))
            .is_err());
    }
}

#[test]
fn resolve_color_to_style() {
    let handler = TextHandler;
    let ctx = ResolveContext::default();
    let mut style = ComputedStyle::default();
    let red = CssColor::new(255, 0, 0, 255);
    handler.resolve("color", &CssValue::Color(red), &ctx, &mut style);
    assert_eq!(style.color, red);
}

#[test]
fn resolve_font_size_keyword_medium() {
    let handler = TextHandler;
    let ctx = ResolveContext {
        em_base: 16.0,
        ..ResolveContext::default()
    };
    let mut style = ComputedStyle::default();
    handler.resolve(
        "font-size",
        &CssValue::Keyword("large".to_string()),
        &ctx,
        &mut style,
    );
    assert_eq!(style.font_size, 18.0);
}

#[test]
fn resolve_font_size_em() {
    let handler = TextHandler;
    let ctx = ResolveContext {
        em_base: 20.0,
        ..ResolveContext::default()
    };
    let mut style = ComputedStyle::default();
    handler.resolve(
        "font-size",
        &CssValue::Length(2.0, LengthUnit::Em),
        &ctx,
        &mut style,
    );
    assert_eq!(style.font_size, 40.0);
}

#[test]
fn resolve_font_weight_bolder() {
    let handler = TextHandler;
    let ctx = ResolveContext::default();
    let mut style = ComputedStyle {
        font_weight: 400,
        ..ComputedStyle::default()
    };
    handler.resolve(
        "font-weight",
        &CssValue::Keyword("bolder".to_string()),
        &ctx,
        &mut style,
    );
    assert_eq!(style.font_weight, 700);
}

#[test]
fn resolve_font_weight_lighter() {
    let handler = TextHandler;
    let ctx = ResolveContext::default();
    let mut style = ComputedStyle {
        font_weight: 700,
        ..ComputedStyle::default()
    };
    handler.resolve(
        "font-weight",
        &CssValue::Keyword("lighter".to_string()),
        &ctx,
        &mut style,
    );
    assert_eq!(style.font_weight, 400);
}

#[test]
fn resolve_text_decoration_line_combined() {
    let handler = TextHandler;
    let ctx = ResolveContext::default();
    let mut style = ComputedStyle::default();
    handler.resolve(
        "text-decoration-line",
        &CssValue::SpaceList(vec![
            CssValue::Keyword("underline".to_string()),
            CssValue::Keyword("line-through".to_string()),
        ]),
        &ctx,
        &mut style,
    );
    assert!(style.text_decoration_line.underline);
    assert!(style.text_decoration_line.line_through);
    assert!(!style.text_decoration_line.overline);
}

#[test]
fn resolve_line_height_number() {
    let handler = TextHandler;
    let ctx = ResolveContext::default();
    let mut style = ComputedStyle::default();
    handler.resolve("line-height", &CssValue::Number(1.5), &ctx, &mut style);
    assert_eq!(style.line_height, LineHeight::Number(1.5));
}

#[test]
fn resolve_letter_spacing_value() {
    let handler = TextHandler;
    let ctx = ResolveContext::default();
    let mut style = ComputedStyle::default();
    handler.resolve(
        "letter-spacing",
        &CssValue::Length(3.0, LengthUnit::Px),
        &ctx,
        &mut style,
    );
    assert_eq!(style.letter_spacing, Some(3.0));
}

#[test]
fn resolve_letter_spacing_normal() {
    let handler = TextHandler;
    let ctx = ResolveContext::default();
    let mut style = ComputedStyle {
        letter_spacing: Some(5.0),
        ..ComputedStyle::default()
    };
    handler.resolve(
        "letter-spacing",
        &CssValue::Keyword("normal".to_string()),
        &ctx,
        &mut style,
    );
    assert_eq!(style.letter_spacing, None);
}

#[test]
fn inheritance_flags() {
    let handler = TextHandler;
    assert!(handler.is_inherited("color"));
    assert!(handler.is_inherited("font-size"));
    assert!(handler.is_inherited("font-weight"));
    assert!(handler.is_inherited("font-style"));
    assert!(handler.is_inherited("font-family"));
    assert!(handler.is_inherited("line-height"));
    assert!(handler.is_inherited("text-align"));
    assert!(handler.is_inherited("text-transform"));
    assert!(handler.is_inherited("white-space"));
    assert!(handler.is_inherited("list-style-type"));
    assert!(handler.is_inherited("writing-mode"));
    assert!(handler.is_inherited("text-orientation"));
    assert!(handler.is_inherited("direction"));
    assert!(handler.is_inherited("letter-spacing"));
    assert!(handler.is_inherited("word-spacing"));
    // Non-inherited.
    assert!(!handler.is_inherited("text-decoration-line"));
    assert!(!handler.is_inherited("text-decoration-style"));
    assert!(!handler.is_inherited("text-decoration-color"));
    assert!(!handler.is_inherited("unicode-bidi"));
}

#[test]
fn get_computed_roundtrip() {
    let handler = TextHandler;
    let style = ComputedStyle {
        text_align: TextAlign::Justify,
        ..ComputedStyle::default()
    };
    let val = handler.get_computed("text-align", &style);
    assert_eq!(val, CssValue::Keyword("justify".to_string()));
}

#[test]
fn initial_values() {
    let handler = TextHandler;
    assert_eq!(
        handler.initial_value("font-size"),
        CssValue::Length(16.0, LengthUnit::Px)
    );
    assert_eq!(
        handler.initial_value("font-weight"),
        CssValue::Number(400.0)
    );
    assert_eq!(
        handler.initial_value("text-decoration-line"),
        CssValue::Keyword("none".to_string())
    );
}

#[test]
fn affects_layout_flags() {
    let handler = TextHandler;
    assert!(!handler.affects_layout("color"));
    assert!(!handler.affects_layout("text-decoration-color"));
    assert!(handler.affects_layout("font-size"));
    assert!(handler.affects_layout("letter-spacing"));
}

#[test]
fn resolve_direction_rtl() {
    let handler = TextHandler;
    let ctx = ResolveContext::default();
    let mut style = ComputedStyle::default();
    handler.resolve(
        "direction",
        &CssValue::Keyword("rtl".to_string()),
        &ctx,
        &mut style,
    );
    assert_eq!(style.direction, Direction::Rtl);
}

#[test]
fn resolve_writing_mode_vertical() {
    let handler = TextHandler;
    let ctx = ResolveContext::default();
    let mut style = ComputedStyle::default();
    handler.resolve(
        "writing-mode",
        &CssValue::Keyword("vertical-lr".to_string()),
        &ctx,
        &mut style,
    );
    assert_eq!(style.writing_mode, WritingMode::VerticalLr);
}

#[test]
fn resolve_unicode_bidi() {
    let handler = TextHandler;
    let ctx = ResolveContext::default();
    let mut style = ComputedStyle::default();
    handler.resolve(
        "unicode-bidi",
        &CssValue::Keyword("isolate".to_string()),
        &ctx,
        &mut style,
    );
    assert_eq!(style.unicode_bidi, UnicodeBidi::Isolate);
}

#[test]
fn blink_registered_line_grammar() {
    let name = "text-decoration-line";
    for invalid in [
        "blink blink",
        "blink none",
        "none blink",
        "line-through line-through",
    ] {
        let mut input = cssparser::ParserInput::new(invalid);
        assert!(
            TextHandler
                .parse(name, &mut cssparser::Parser::new(&mut input))
                .is_err(),
            "{invalid}"
        );
    }
    let value = parse_value(name, "underline overline line-through blink");
    let mut style = ComputedStyle::default();
    TextHandler.resolve(name, &value, &ResolveContext::default(), &mut style);
    assert_eq!(
        style.text_decoration_line.to_string(),
        "underline overline line-through blink"
    );
    assert_eq!(TextHandler.get_computed(name, &style), value);
}

#[test]
fn match_parent_is_only_a_specified_value() {
    let value = parse_value("text-align", "MaTcH-PaReNt");
    assert_eq!(value, CssValue::Keyword("match-parent".into()));
    let mut style = ComputedStyle {
        direction: elidex_plugin::Direction::Rtl,
        ..ComputedStyle::default()
    };
    TextHandler.resolve("text-align", &value, &ResolveContext::default(), &mut style);
    assert_eq!(
        TextHandler.get_computed("text-align", &style),
        CssValue::Keyword("right".into())
    );
    let mut input = cssparser::ParserInput::new("match-parent left");
    let mut parser = cssparser::Parser::new(&mut input);
    assert!(parser
        .parse_entirely(|i| TextHandler
            .parse("text-align", i)
            .map_err(|_| i.new_custom_error::<(), ()>(())))
        .is_err());
}

#[test]
fn text_indent_grammar_and_computed_cssom() {
    let name = "text-indent";
    let mut registry = elidex_plugin::CssPropertyRegistry::new();
    TextHandler::register(&mut registry);
    assert!(TextHandler.property_names().contains(&name));
    assert!(TextHandler.is_inherited(name) && TextHandler.affects_layout(name));
    assert_eq!(TextHandler.initial_value(name).to_css_string(), "0px");
    let ctx = ResolveContext::default();
    // Built-in declarations take precedence even with a registry.
    let builtin = |value: &str| {
        let parsed = elidex_css::parse_value_for_property(name, value, None)?;
        Some(parsed.first()?.value.clone())
    };
    let handler = registry.resolve(name).unwrap();
    let registered = |value: &str| {
        let mut input = cssparser::ParserInput::new(value);
        let mut parser = cssparser::Parser::new(&mut input);
        let parsed = parser
            .parse_entirely(|i| {
                handler
                    .parse(name, i)
                    .map_err(|_| i.new_custom_error::<(), ()>(()))
            })
            .ok()?;
        Some(parsed.first()?.value.clone())
    };
    for parse in [&builtin as &dyn Fn(&str) -> Option<CssValue>, &registered] {
        for (value, canonical) in [
            ("0", "0px"),
            ("-5px", "-5px"),
            ("each-line 10% HANGING", "10% hanging each-line"),
            ("hanging 2px", "2px hanging"),
            ("2px each-line", "2px each-line"),
        ] {
            let parsed = parse(value).unwrap();
            let mut style = ComputedStyle::default();
            TextHandler.resolve(name, &parsed, &ctx, &mut style);
            assert_eq!(
                TextHandler.get_computed(name, &style).to_css_string(),
                canonical
            );
        }
        for invalid in [
            "",
            "each-line",
            "hanging each-line",
            "auto",
            "1",
            "1px 2%",
            "0 0",
            "1px junk",
            "1px, hanging",
            "hanging 0 hanging",
            "0 each-line each-line",
            "calc(2 * 3)",
            "1px !important",
        ] {
            assert!(parse(invalid).is_none(), "{invalid}");
        }
    }
}
