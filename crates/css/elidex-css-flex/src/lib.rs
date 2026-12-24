//! CSS flexbox property handler plugin (flex-direction, flex-wrap,
//! justify-content, align-items/self/content, flex-grow/shrink/basis, order).

use elidex_plugin::{
    css_resolve::{
        keyword_from, parse_flex_basis, parse_flex_factor, resolve_flex_basis, resolve_flex_factor,
    },
    parse_css_keyword as parse_keyword, AlignContent, AlignItems, AlignSelf, ComputedStyle,
    CssPropertyHandler, CssValue, FlexDirection, FlexWrap, JustifyContent, ParseError,
    PropertyDeclaration, ResolveContext,
};

/// CSS flexbox property handler.
#[derive(Clone)]
pub struct FlexHandler;

impl FlexHandler {
    /// Register this handler in a CSS property registry.
    pub fn register(registry: &mut elidex_plugin::CssPropertyRegistry) {
        elidex_plugin::register_css_handler(registry, Self);
    }
}

impl CssPropertyHandler for FlexHandler {
    fn property_names(&self) -> &[&str] {
        &[
            "place-content",
            "place-items",
            "place-self",
            "flex-direction",
            "flex-wrap",
            "justify-content",
            "align-items",
            "align-content",
            "align-self",
            "flex-grow",
            "flex-shrink",
            "flex-basis",
            "order",
        ]
    }

    fn declaration_members<'a>(&'a self, property: &'a str) -> Vec<&'a str> {
        match elidex_plugin::css_resolve::place_members(property) {
            Some(members) => members.to_vec(),
            None => vec![property],
        }
    }

    fn serialize_shorthand(&self, property: &str, longhands: &[(&str, &str)]) -> Option<String> {
        let [align, justify] = elidex_plugin::css_resolve::place_members(property)?;
        let [(a, first), (j, second)] = longhands else {
            return None;
        };
        if (*a, *j) != (align, justify) {
            return None;
        }
        Some(
            if *second == elidex_plugin::css_resolve::place_default(property, first) {
                (*first).to_owned()
            } else {
                format!("{first} {second}")
            },
        )
    }

    fn parse(
        &self,
        name: &str,
        input: &mut cssparser::Parser<'_, '_>,
    ) -> Result<Vec<PropertyDeclaration>, ParseError> {
        if elidex_plugin::css_resolve::place_members(name).is_some() {
            return elidex_plugin::css_resolve::parse_place(name, input);
        }
        let value =
            match name {
                "flex-direction" => {
                    parse_keyword(input, &["row", "row-reverse", "column", "column-reverse"])?
                }
                "flex-wrap" => parse_keyword(input, &["nowrap", "wrap", "wrap-reverse"])?,
                "justify-content" | "align-content" => {
                    elidex_plugin::css_resolve::parse_content_alignment(name, input)?
                }
                "align-items" | "align-self" => {
                    elidex_plugin::css_resolve::parse_item_alignment(name, input)?
                }
                "flex-grow" | "flex-shrink" => parse_flex_factor(input)
                    .map_err(|()| ParseError::simple("invalid flex factor"))?,
                "flex-basis" => parse_flex_basis(input)
                    .map_err(|()| ParseError::simple("invalid flex basis"))?,
                "order" => parse_order(input)?,
                _ => return Ok(vec![]),
            };
        Ok(vec![PropertyDeclaration::new(name, value)])
    }

    fn resolve(
        &self,
        name: &str,
        value: &CssValue,
        ctx: &ResolveContext,
        style: &mut ComputedStyle,
    ) {
        match name {
            "flex-direction" => {
                elidex_plugin::resolve_keyword!(value, style.flex_direction, FlexDirection);
            }
            "flex-wrap" => {
                elidex_plugin::resolve_keyword!(value, style.flex_wrap, FlexWrap);
            }
            "justify-content" => {
                if let Some((keyword, safety)) = elidex_plugin::css_resolve::resolve_item_alignment(
                    value,
                    JustifyContent::from_keyword,
                ) {
                    style.justify_content = keyword;
                    style.justify_content_safety = safety;
                }
            }
            "align-items" => {
                if let Some((keyword, safety)) = elidex_plugin::css_resolve::resolve_item_alignment(
                    value,
                    AlignItems::from_keyword,
                ) {
                    style.align_items = keyword;
                    style.align_items_safety = safety;
                }
            }
            "align-content" => {
                if let Some((keyword, safety)) = elidex_plugin::css_resolve::resolve_item_alignment(
                    value,
                    AlignContent::from_keyword,
                ) {
                    style.align_content = keyword;
                    style.align_content_safety = safety;
                }
            }
            "align-self" => {
                if let Some((keyword, safety)) = elidex_plugin::css_resolve::resolve_item_alignment(
                    value,
                    AlignSelf::from_keyword,
                ) {
                    style.align_self = keyword;
                    style.align_self_safety = safety;
                }
            }
            "flex-grow" => {
                if let Some(n) = resolve_flex_factor(value, ctx) {
                    style.flex_grow = n;
                }
            }
            "flex-shrink" => {
                if let Some(n) = resolve_flex_factor(value, ctx) {
                    style.flex_shrink = n;
                }
            }
            "flex-basis" => {
                style.flex_basis = resolve_flex_basis(value, ctx);
            }
            "order" => {
                if let CssValue::Integer(n) = value {
                    style.order = *n;
                }
            }
            _ => {}
        }
    }

    fn initial_value(&self, name: &str) -> CssValue {
        match name {
            "flex-direction" => CssValue::Keyword("row".to_string()),
            "flex-wrap" => CssValue::Keyword("nowrap".to_string()),
            // CSS Box Alignment Level 3: initial value of justify-content and
            // align-content is `normal`, which behaves as `flex-start`/`stretch`
            // respectively in flex containers.
            "place-items" | "place-content" | "justify-content" | "align-content"
            | "align-items" => CssValue::Keyword("normal".to_string()),
            "flex-basis" => CssValue::Auto,
            "place-self" | "align-self" => CssValue::Keyword("auto".to_string()),
            "flex-grow" => CssValue::Number(0.0),
            "order" => CssValue::Integer(0),
            "flex-shrink" => CssValue::Number(1.0),
            _ => CssValue::Initial,
        }
    }

    fn is_inherited(&self, _name: &str) -> bool {
        false
    }

    fn affects_layout(&self, _name: &str) -> bool {
        true
    }

    fn get_computed(&self, name: &str, style: &ComputedStyle) -> CssValue {
        match name {
            "flex-direction" => keyword_from(&style.flex_direction),
            "flex-wrap" => keyword_from(&style.flex_wrap),
            "justify-content" => elidex_plugin::css_resolve::computed_item_alignment(
                &style.justify_content,
                style.justify_content_safety,
            ),
            "align-items" => elidex_plugin::css_resolve::computed_item_alignment(
                &style.align_items,
                style.align_items_safety,
            ),
            "align-content" => elidex_plugin::css_resolve::computed_item_alignment(
                &style.align_content,
                style.align_content_safety,
            ),
            "align-self" => elidex_plugin::css_resolve::computed_item_alignment(
                &style.align_self,
                style.align_self_safety,
            ),
            "flex-grow" => CssValue::Number(style.flex_grow),
            "flex-shrink" => CssValue::Number(style.flex_shrink),
            "flex-basis" => style.flex_basis.to_css_value(),
            "order" => CssValue::Integer(style.order),
            _ => CssValue::Initial,
        }
    }
}

fn parse_order(input: &mut cssparser::Parser<'_, '_>) -> Result<CssValue, ParseError> {
    input
        .expect_integer()
        .map(CssValue::Integer)
        .map_err(|_| ParseError {
            property: "order".into(),
            input: String::new(),
            message: "expected integer".into(),
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use elidex_plugin::{AlignmentSafety, FlexBasis, LengthUnit};

    fn parse(name: &str, css: &str) -> Vec<PropertyDeclaration> {
        let handler = FlexHandler;
        let mut pi = cssparser::ParserInput::new(css);
        let mut parser = cssparser::Parser::new(&mut pi);
        handler.parse(name, &mut parser).unwrap()
    }

    #[test]
    fn property_names_count() {
        let handler = FlexHandler;
        assert_eq!(handler.property_names().len(), 13);
    }

    #[test]
    fn parse_flex_direction_keywords() {
        for kw in &["row", "row-reverse", "column", "column-reverse"] {
            let result = parse("flex-direction", kw);
            assert_eq!(result[0].value, CssValue::Keyword(kw.to_string()));
        }
    }

    #[test]
    fn parse_flex_wrap_keywords() {
        for kw in &["nowrap", "wrap", "wrap-reverse"] {
            let result = parse("flex-wrap", kw);
            assert_eq!(result[0].value, CssValue::Keyword(kw.to_string()));
        }
    }

    #[test]
    fn parse_justify_content_keywords() {
        for kw in &[
            "normal",
            "flex-start",
            "flex-end",
            "center",
            "space-between",
            "space-around",
            "space-evenly",
            "stretch",
        ] {
            let result = parse("justify-content", kw);
            assert_eq!(result[0].value, CssValue::Keyword(kw.to_string()));
        }
    }

    #[test]
    fn parse_flex_grow_number() {
        let result = parse("flex-grow", "2.5");
        assert_eq!(result[0].value, CssValue::Number(2.5));
    }

    #[test]
    fn negative_flex_factor_is_rejected() {
        let mut input = cssparser::ParserInput::new("-1");
        assert!(FlexHandler
            .parse("flex-grow", &mut cssparser::Parser::new(&mut input))
            .is_err());
    }

    #[test]
    fn typed_basis_and_factor_ranges() {
        for value in ["-1px", "-5%", "2bogus"] {
            let mut input = cssparser::ParserInput::new(value);
            assert!(FlexHandler
                .parse("flex-basis", &mut cssparser::Parser::new(&mut input))
                .is_err());
        }
        for value in ["0em", "calc(10% + 2px)", "calc(-1px)"] {
            assert_eq!(parse("flex-basis", value).len(), 1);
        }
        for (value, expected) in [
            ("calc(1 + 1)", 2.),
            ("calc(2 - 3 + 2)", 1.),
            ("calc(-1)", 0.),
        ] {
            let mut style = ComputedStyle::default();
            for name in ["flex-grow", "flex-shrink"] {
                FlexHandler.resolve(
                    name,
                    &parse(name, value)[0].value,
                    &ResolveContext::default(),
                    &mut style,
                );
            }
            assert_eq!((style.flex_grow, style.flex_shrink), (expected, expected));
        }
    }

    #[test]
    fn parse_flex_shrink_number() {
        let result = parse("flex-shrink", "0");
        assert_eq!(result[0].value, CssValue::Number(0.0));
    }

    #[test]
    fn parse_flex_basis_auto() {
        let result = parse("flex-basis", "auto");
        assert_eq!(result[0].value, CssValue::Auto);
    }

    #[test]
    fn parse_flex_basis_length() {
        let result = parse("flex-basis", "100px");
        assert_eq!(result[0].value, CssValue::Length(100.0, LengthUnit::Px));
    }

    #[test]
    fn parse_flex_basis_percentage() {
        let result = parse("flex-basis", "50%");
        assert_eq!(result[0].value, CssValue::Percentage(50.0));
    }

    #[test]
    fn parse_order_integer() {
        let result = parse("order", "-3");
        assert_eq!(result[0].value, CssValue::Integer(-3));
    }

    #[test]
    fn parse_invalid_keyword_rejected() {
        let handler = FlexHandler;
        let mut pi = cssparser::ParserInput::new("invalid");
        let mut parser = cssparser::Parser::new(&mut pi);
        assert!(handler.parse("flex-direction", &mut parser).is_err());
    }

    #[test]
    fn resolve_flex_direction() {
        let handler = FlexHandler;
        let ctx = ResolveContext::default();
        let mut style = ComputedStyle::default();
        handler.resolve(
            "flex-direction",
            &CssValue::Keyword("column".into()),
            &ctx,
            &mut style,
        );
        assert_eq!(style.flex_direction, FlexDirection::Column);
    }

    #[test]
    fn resolve_flex_grow_shrink() {
        let handler = FlexHandler;
        let ctx = ResolveContext::default();
        let mut style = ComputedStyle::default();
        handler.resolve("flex-grow", &CssValue::Number(2.0), &ctx, &mut style);
        handler.resolve("flex-shrink", &CssValue::Number(0.5), &ctx, &mut style);
        assert_eq!(style.flex_grow, 2.0);
        assert_eq!(style.flex_shrink, 0.5);
    }

    #[test]
    fn resolve_flex_basis_length() {
        let handler = FlexHandler;
        let ctx = ResolveContext::default();
        let mut style = ComputedStyle::default();
        handler.resolve(
            "flex-basis",
            &CssValue::Length(200.0, LengthUnit::Px),
            &ctx,
            &mut style,
        );
        assert_eq!(style.flex_basis, FlexBasis::Length(200.0));
    }

    #[test]
    fn resolve_order() {
        let handler = FlexHandler;
        let ctx = ResolveContext::default();
        let mut style = ComputedStyle::default();
        handler.resolve("order", &CssValue::Integer(-2), &ctx, &mut style);
        assert_eq!(style.order, -2);
    }

    #[test]
    fn initial_values() {
        let handler = FlexHandler;
        assert_eq!(
            handler.initial_value("flex-direction"),
            CssValue::Keyword("row".into())
        );
        assert_eq!(handler.initial_value("flex-grow"), CssValue::Number(0.0));
        assert_eq!(handler.initial_value("flex-shrink"), CssValue::Number(1.0));
        assert_eq!(handler.initial_value("flex-basis"), CssValue::Auto);
        assert_eq!(handler.initial_value("order"), CssValue::Integer(0));
    }

    #[test]
    fn no_properties_inherited() {
        let handler = FlexHandler;
        for name in handler.property_names() {
            assert!(
                !handler.is_inherited(name),
                "{name} should not be inherited"
            );
        }
    }

    #[test]
    fn all_affect_layout() {
        let handler = FlexHandler;
        for name in handler.property_names() {
            assert!(handler.affects_layout(name), "{name} should affect layout");
        }
    }

    #[test]
    fn get_computed_roundtrip() {
        let handler = FlexHandler;
        let style = ComputedStyle {
            flex_direction: FlexDirection::ColumnReverse,
            flex_wrap: FlexWrap::WrapReverse,
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::Center,
            align_content: AlignContent::SpaceEvenly,
            align_self: AlignSelf::FlexEnd,
            flex_grow: 3.0,
            flex_shrink: 0.0,
            flex_basis: FlexBasis::Percentage(50.0),
            order: 5,
            ..ComputedStyle::default()
        };
        assert_eq!(
            handler.get_computed("flex-direction", &style),
            CssValue::Keyword("column-reverse".into())
        );
        assert_eq!(
            handler.get_computed("flex-wrap", &style),
            CssValue::Keyword("wrap-reverse".into())
        );
        assert_eq!(
            handler.get_computed("justify-content", &style),
            CssValue::Keyword("space-between".into())
        );
        assert_eq!(
            handler.get_computed("align-items", &style),
            CssValue::Keyword("center".into())
        );
        assert_eq!(
            handler.get_computed("align-content", &style),
            CssValue::Keyword("space-evenly".into())
        );
        assert_eq!(
            handler.get_computed("align-self", &style),
            CssValue::Keyword("flex-end".into())
        );
        assert_eq!(
            handler.get_computed("flex-grow", &style),
            CssValue::Number(3.0)
        );
        assert_eq!(
            handler.get_computed("flex-shrink", &style),
            CssValue::Number(0.0)
        );
        assert_eq!(
            handler.get_computed("flex-basis", &style),
            CssValue::Percentage(50.0)
        );
        assert_eq!(handler.get_computed("order", &style), CssValue::Integer(5));
    }

    #[test]
    fn content_alignment_grammar_and_serialization() {
        let mut style = ComputedStyle::default();
        for (name, input, expected) in [
            ("justify-content", "SaFe LEFT", "safe left"),
            ("justify-content", "UNSAFE Flow-End", "unsafe flow-end"),
            ("justify-content", "stretch", "stretch"),
            ("align-content", "first BASELINE", "baseline"),
            ("align-content", "Last baseline", "last baseline"),
            ("align-content", "Unsafe center", "unsafe center"),
            ("align-content", "center", "center"),
        ] {
            let value = &parse(name, input)[0].value;
            assert_eq!(value.to_css_string(), expected);
            FlexHandler.resolve(name, value, &ResolveContext::default(), &mut style);
            assert_eq!(
                FlexHandler.get_computed(name, &style).to_css_string(),
                expected
            );
        }
        for (name, value) in [
            ("align-content", "safe space-between"),
            ("align-content", "left"),
            ("justify-content", "baseline"),
            ("justify-content", "unsafe stretch"),
            ("align-content", "safe last baseline"),
            ("align-content", "safe normal"),
        ] {
            let mut input = cssparser::ParserInput::new(value);
            assert!(FlexHandler
                .parse(name, &mut cssparser::Parser::new(&mut input))
                .is_err());
        }
    }

    #[test]
    fn item_alignment_grammar() {
        for name in ["align-items", "align-self"] {
            for (value, expected) in [
                ("baseline last", "last baseline"),
                ("safe flow-start", "safe flow-start"),
                ("unsafe flex-end", "unsafe flex-end"),
            ] {
                assert_eq!(parse(name, value)[0].value.to_css_string(), expected);
            }
        }
    }

    #[test]
    fn parse_safe_justify_content() {
        let result = parse("justify-content", "safe center");
        assert_eq!(
            result[0].value,
            CssValue::ItemAlignment {
                safety: AlignmentSafety::Safe,
                position: "center".into()
            }
        );
    }

    #[test]
    fn parse_unsafe_align_content() {
        let result = parse("align-content", "unsafe flex-end");
        assert_eq!(
            result[0].value,
            CssValue::ItemAlignment {
                safety: AlignmentSafety::Unsafe,
                position: "flex-end".into()
            }
        );
    }

    #[test]
    fn resolve_safe_justify_content() {
        let handler = FlexHandler;
        let ctx = ResolveContext::default();
        let mut style = ComputedStyle::default();
        let val = CssValue::ItemAlignment {
            safety: AlignmentSafety::Safe,
            position: "center".into(),
        };
        handler.resolve("justify-content", &val, &ctx, &mut style);
        assert_eq!(style.justify_content, JustifyContent::Center);
        assert_eq!(style.justify_content_safety, Some(AlignmentSafety::Safe));
    }

    #[test]
    fn resolve_safe_align_content() {
        let handler = FlexHandler;
        let ctx = ResolveContext::default();
        let mut style = ComputedStyle::default();
        let val = CssValue::ItemAlignment {
            safety: AlignmentSafety::Safe,
            position: "flex-end".into(),
        };
        handler.resolve("align-content", &val, &ctx, &mut style);
        assert_eq!(style.align_content, AlignContent::FlexEnd);
        assert_eq!(style.align_content_safety, Some(AlignmentSafety::Safe));
    }

    #[test]
    fn get_computed_safe_justify_content() {
        let handler = FlexHandler;
        let style = ComputedStyle {
            justify_content: JustifyContent::Center,
            justify_content_safety: Some(AlignmentSafety::Safe),
            ..ComputedStyle::default()
        };
        assert_eq!(
            handler.get_computed("justify-content", &style),
            CssValue::ItemAlignment {
                safety: AlignmentSafety::Safe,
                position: "center".into()
            }
        );
    }

    #[test]
    fn parse_align_content_normal() {
        let result = parse("align-content", "normal");
        assert_eq!(result[0].value, CssValue::Keyword("normal".to_string()));
    }

    #[test]
    fn get_computed_normal_justify_content() {
        let handler = FlexHandler;
        let style = ComputedStyle::default();
        assert_eq!(
            handler.get_computed("justify-content", &style),
            CssValue::Keyword("normal".into()),
        );
    }

    #[test]
    fn get_computed_normal_align_content() {
        let handler = FlexHandler;
        let style = ComputedStyle::default();
        assert_eq!(
            handler.get_computed("align-content", &style),
            CssValue::Keyword("normal".into()),
        );
    }

    #[test]
    fn resolve_no_safety_is_unspecified() {
        let handler = FlexHandler;
        let ctx = ResolveContext::default();
        let mut style = ComputedStyle::default();
        handler.resolve(
            "justify-content",
            &CssValue::Keyword("center".into()),
            &ctx,
            &mut style,
        );
        assert_eq!(style.justify_content, JustifyContent::Center);
        assert_eq!(style.justify_content_safety, None);
    }

    #[test]
    fn parse_flex_basis_content() {
        let result = parse("flex-basis", "content");
        assert_eq!(result[0].value, CssValue::Keyword("content".to_string()));
    }

    #[test]
    fn resolve_flex_basis_content() {
        let handler = FlexHandler;
        let ctx = ResolveContext::default();
        let mut style = ComputedStyle::default();
        handler.resolve(
            "flex-basis",
            &CssValue::Keyword("content".into()),
            &ctx,
            &mut style,
        );
        assert_eq!(style.flex_basis, FlexBasis::Content);
    }

    #[test]
    fn get_computed_flex_basis_content_roundtrip() {
        let handler = FlexHandler;
        let style = ComputedStyle {
            flex_basis: FlexBasis::Content,
            ..ComputedStyle::default()
        };
        assert_eq!(
            handler.get_computed("flex-basis", &style),
            CssValue::Keyword("content".into())
        );
    }
}
