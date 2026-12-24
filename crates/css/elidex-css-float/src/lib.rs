//! CSS float, clear, visibility, pointer-events and vertical-align property handler.

use elidex_plugin::{
    css_resolve::{keyword_from, resolve_length},
    parse_css_keyword as parse_keyword, Clear, ComputedStyle, CssPropertyHandler, CssValue, Float,
    LengthUnit, ParseError, PointerEvents, PropertyDeclaration, ResolveContext, VerticalAlign,
    Visibility,
};

/// CSS float/clear/visibility/pointer-events/vertical-align property handler.
#[derive(Clone)]
pub struct FloatHandler;

impl FloatHandler {
    /// Register this handler in a CSS property registry.
    pub fn register(registry: &mut elidex_plugin::CssPropertyRegistry) {
        elidex_plugin::register_css_handler(registry, Self);
    }
}

impl CssPropertyHandler for FloatHandler {
    fn property_names(&self) -> &[&str] {
        &[
            "float",
            "clear",
            "visibility",
            "pointer-events",
            "vertical-align",
        ]
    }

    fn parse(
        &self,
        name: &str,
        input: &mut cssparser::Parser<'_, '_>,
    ) -> Result<Vec<PropertyDeclaration>, ParseError> {
        let value = match name {
            "float" => parse_keyword(input, &["none", "left", "right"])?,
            "clear" => parse_keyword(input, &["none", "left", "right", "both"])?,
            "pointer-events" => parse_keyword(input, PointerEvents::KEYWORDS)?,
            "visibility" => parse_keyword(input, &["visible", "hidden", "collapse"])?,
            "vertical-align" => parse_vertical_align(input)?,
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
            "float" => {
                elidex_plugin::resolve_keyword!(value, style.float, Float);
            }
            "clear" => {
                elidex_plugin::resolve_keyword!(value, style.clear, Clear);
            }
            "pointer-events" => {
                elidex_plugin::resolve_keyword!(value, style.pointer_events, PointerEvents);
            }
            "visibility" => {
                elidex_plugin::resolve_keyword!(value, style.visibility, Visibility);
            }
            "vertical-align" => {
                style.vertical_align = match value {
                    CssValue::Keyword(kw) => {
                        VerticalAlign::from_keyword(kw).unwrap_or(VerticalAlign::Baseline)
                    }
                    CssValue::Length(v, unit) => {
                        VerticalAlign::Length(resolve_length(*v, *unit, ctx))
                    }
                    CssValue::Percentage(pct) => VerticalAlign::Percentage(*pct),
                    _ => VerticalAlign::Baseline,
                };
            }
            _ => {}
        }
    }

    fn initial_value(&self, name: &str) -> CssValue {
        match name {
            "float" | "clear" => CssValue::Keyword("none".to_string()),
            "pointer-events" => CssValue::Keyword("auto".into()),
            "visibility" => CssValue::Keyword("visible".to_string()),
            "vertical-align" => CssValue::Keyword("baseline".to_string()),
            _ => CssValue::Initial,
        }
    }

    fn is_inherited(&self, name: &str) -> bool {
        matches!(name, "visibility" | "pointer-events")
    }

    fn affects_layout(&self, name: &str) -> bool {
        name != "pointer-events"
    }

    fn get_computed(&self, name: &str, style: &ComputedStyle) -> CssValue {
        match name {
            "float" => keyword_from(&style.float),
            "clear" => keyword_from(&style.clear),
            "pointer-events" => keyword_from(&style.pointer_events),
            "visibility" => keyword_from(&style.visibility),
            "vertical-align" => match &style.vertical_align {
                VerticalAlign::Length(px) => CssValue::Length(*px, LengthUnit::Px),
                VerticalAlign::Percentage(pct) => CssValue::Percentage(*pct),
                other => CssValue::Keyword(other.to_string()),
            },
            _ => CssValue::Initial,
        }
    }
}

const VERTICAL_ALIGN_KEYWORDS: &[&str] = &[
    "baseline",
    "sub",
    "super",
    "top",
    "text-top",
    "middle",
    "bottom",
    "text-bottom",
];

fn parse_vertical_align(input: &mut cssparser::Parser<'_, '_>) -> Result<CssValue, ParseError> {
    // Try keyword first
    if let Ok(v) = input.try_parse(|i| parse_keyword(i, VERTICAL_ALIGN_KEYWORDS)) {
        return Ok(v);
    }

    // Try length/percentage
    if let Ok(value) = input.try_parse(elidex_plugin::css_resolve::parse_length_or_percentage) {
        return Ok(value);
    }

    Err(ParseError {
        property: "vertical-align".into(),
        input: String::new(),
        message: "expected keyword, length, or percentage".into(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn float_handler_property_names() {
        let handler = FloatHandler;
        assert_eq!(
            handler.property_names(),
            &[
                "float",
                "clear",
                "visibility",
                "pointer-events",
                "vertical-align"
            ]
        );
    }

    #[test]
    fn float_handler_parse_float() {
        let handler = FloatHandler;
        let mut pi = cssparser::ParserInput::new("left");
        let mut parser = cssparser::Parser::new(&mut pi);
        let result = handler.parse("float", &mut parser).unwrap();
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].property, "float");
        assert_eq!(result[0].value, CssValue::Keyword("left".to_string()));
    }

    #[test]
    fn pointer_events_keywords_round_trip() {
        for &keyword in PointerEvents::KEYWORDS {
            let mixed = keyword.to_ascii_uppercase();
            let mut input = cssparser::ParserInput::new(&mixed);
            let mut parser = cssparser::Parser::new(&mut input);
            let parsed = FloatHandler.parse("pointer-events", &mut parser).unwrap();
            assert_eq!(parsed[0].value, CssValue::Keyword(keyword.into()));
            assert_eq!(
                PointerEvents::from_keyword(&mixed).unwrap().as_ref(),
                keyword
            );
        }
    }

    #[test]
    fn float_handler_parse_visibility() {
        let handler = FloatHandler;
        let mut pi = cssparser::ParserInput::new("hidden");
        let mut parser = cssparser::Parser::new(&mut pi);
        let result = handler.parse("visibility", &mut parser).unwrap();
        assert_eq!(result[0].value, CssValue::Keyword("hidden".to_string()));
    }

    #[test]
    fn float_handler_resolve_float() {
        let handler = FloatHandler;
        let ctx = ResolveContext::default();
        let mut style = ComputedStyle::default();
        handler.resolve("float", &CssValue::Keyword("left".into()), &ctx, &mut style);
        assert_eq!(style.float, Float::Left);
    }

    #[test]
    fn float_handler_inheritance() {
        let handler = FloatHandler;
        assert!(handler.is_inherited("visibility"));
        assert!(!handler.is_inherited("float"));
        assert!(!handler.is_inherited("clear"));
        assert!(!handler.is_inherited("vertical-align"));
    }

    #[test]
    fn float_handler_initial_values() {
        let handler = FloatHandler;
        assert_eq!(
            handler.initial_value("float"),
            CssValue::Keyword("none".to_string())
        );
        assert_eq!(
            handler.initial_value("visibility"),
            CssValue::Keyword("visible".to_string())
        );
    }

    #[test]
    fn float_handler_get_computed() {
        let handler = FloatHandler;
        let style = ComputedStyle {
            float: Float::Right,
            ..ComputedStyle::default()
        };
        assert_eq!(
            handler.get_computed("float", &style),
            CssValue::Keyword("right".to_string())
        );
    }

    #[test]
    fn vertical_align_parse_keyword() {
        let handler = FloatHandler;
        let mut pi = cssparser::ParserInput::new("middle");
        let mut parser = cssparser::Parser::new(&mut pi);
        let result = handler.parse("vertical-align", &mut parser).unwrap();
        assert_eq!(result[0].value, CssValue::Keyword("middle".to_string()));
    }

    #[test]
    fn vertical_align_parse_length() {
        let handler = FloatHandler;
        let mut pi = cssparser::ParserInput::new("10px");
        let mut parser = cssparser::Parser::new(&mut pi);
        let result = handler.parse("vertical-align", &mut parser).unwrap();
        assert_eq!(result[0].value, CssValue::Length(10.0, LengthUnit::Px));
    }

    #[test]
    fn vertical_align_parse_percentage() {
        let handler = FloatHandler;
        let mut pi = cssparser::ParserInput::new("50%");
        let mut parser = cssparser::Parser::new(&mut pi);
        let result = handler.parse("vertical-align", &mut parser).unwrap();
        assert_eq!(result[0].value, CssValue::Percentage(50.0));
    }
}
