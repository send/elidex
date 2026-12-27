//! CSS value parsing utilities.
//!
//! Provides parsers for lengths, percentages, keywords, and the `auto` value
//! used across property declaration parsing.

use crate::{CalcExpr, CssValue, LengthUnit};
use cssparser::{Parser, Token};

/// CSS Fragmentation 3 §3.3 and CSS Multicol 1 §3.2: `<integer [1,∞]>`.
pub fn parse_positive_integer(
    input: &mut Parser<'_, '_>,
    prop: &str,
) -> Result<CssValue, crate::ParseError> {
    let n = input.expect_integer().map_err(|_| crate::ParseError {
        property: prop.into(),
        input: String::new(),
        message: "expected positive integer".into(),
    })?;
    if n < 1 {
        return Err(crate::ParseError {
            property: prop.into(),
            input: n.to_string(),
            message: "value must be >= 1".into(),
        });
    }
    Ok(CssValue::Integer(n))
}

/// Try to parse a Dimension token or bare zero into a `CssValue`.
///
/// Shared logic for `parse_length` and `parse_length_or_percentage`.
fn try_dimension_or_zero(token: &cssparser::Token) -> Option<CssValue> {
    match *token {
        cssparser::Token::Dimension {
            value, ref unit, ..
        } if value.is_finite() => parse_length_unit(unit)
            .ok()
            .map(|u| CssValue::Length(value, u)),
        cssparser::Token::Number { value: 0.0, .. } => Some(CssValue::Length(0.0, LengthUnit::Px)),
        _ => None,
    }
}

/// Parse a CSS length value (e.g. `10px`, `2em`, `0`).
///
/// Unitless `0` is treated as `0px` per CSS specification.
/// Also accepts `calc()` expressions that resolve to a length.
/// Rejects `calc()` containing percentage terms (use [`parse_length_or_percentage`]
/// for properties that accept `<length-percentage>`).
#[allow(clippy::result_unit_err)] // cssparser convention: Parser methods return Result<T, ()>.
pub fn parse_length(input: &mut Parser) -> Result<CssValue, ()> {
    // Try calc() first (may resolve to a length).
    if let Ok(val) = input.try_parse(parse_calc) {
        match &val {
            CssValue::Calc(expr) if !expr.contains_percentage() => return Ok(val),
            CssValue::Length(_, _) => return Ok(val),
            _ => return Err(()),
        }
    }
    let token = input.next().map_err(|_| ())?;
    try_dimension_or_zero(token).ok_or(())
}

/// Parse a non-negative length without percentages. CSS Values 4 §10.12
/// defers range checking of calculations until computed-value time.
#[allow(clippy::result_unit_err)]
pub fn parse_non_negative_length(input: &mut Parser) -> Result<CssValue, ()> {
    let value = parse_length(input)?;
    match value {
        CssValue::Length(n, _) if n < 0. => Err(()),
        _ => Ok(value),
    }
}

/// Parse a length or percentage value, including `calc()` expressions.
#[allow(clippy::result_unit_err)] // cssparser convention: Parser methods return Result<T, ()>.
pub fn parse_length_or_percentage(input: &mut Parser) -> Result<CssValue, ()> {
    // Try calc() first.
    if let Ok(val) = input.try_parse(parse_calc) {
        return Ok(val);
    }
    parse_literal_length_or_percentage(input)
}

// cssparser stores the fraction in binary32. Multiplying that rounded
// number by 100 changes e.g. 60% to 60.000004%. Read the percentage
// points from the already validated token, rounding only once.
fn percentage_points(token: &str) -> Result<f32, ()> {
    let points = token
        .strip_suffix('%')
        .ok_or(())?
        .parse::<f32>()
        .map_err(|_| ())?;
    points.is_finite().then_some(points).ok_or(())
}

/// Parse a single length or percentage token in a grammar without math functions.
#[allow(clippy::result_unit_err)]
pub fn parse_literal_length_or_percentage(input: &mut Parser) -> Result<CssValue, ()> {
    input.skip_whitespace();
    let start = input.position();
    let token = input.next().map_err(|_| ())?;
    if let Some(val) = try_dimension_or_zero(token) {
        return Ok(val);
    }
    match *token {
        cssparser::Token::Percentage { unit_value, .. } if unit_value.is_finite() => Ok(
            CssValue::Percentage(percentage_points(input.slice_from(start))?),
        ),
        _ => Err(()),
    }
}

/// Preserve legacy literal and linear inputs for pixel-only consumers.
/// A comparison needing a box must not displace a supported declaration.
#[allow(clippy::result_unit_err)]
pub fn parse_scalar_box_length(input: &mut Parser) -> Result<CssValue, ()> {
    let value = parse_non_negative_length_or_percentage(input)?;
    if matches!(&value,CssValue::Calc(e) if e.has_comparison() && e.contains_percentage()) {
        return Err(());
    }
    Ok(value)
}

/// Parse a non-negative length or percentage value.
///
/// Returns `Err(())` if the value is negative. `calc()` expressions are
/// accepted — per CSS Values 4 §§9.1, 10.12, out-of-range `calc()` results
/// are clamped at the top level at computed-value time when possible, or at
/// used-value time when the result depends on used-value inputs.
#[allow(clippy::result_unit_err)] // cssparser convention: Parser methods return Result<T, ()>.
pub fn parse_non_negative_length_or_percentage(input: &mut Parser) -> Result<CssValue, ()> {
    let val = parse_length_or_percentage(input)?;
    match &val {
        CssValue::Length(px, _) if *px < 0.0 => Err(()),
        CssValue::Percentage(pct) if *pct < 0.0 => Err(()),
        // Preserve the calculation until the applicable range can be applied.
        _ => Ok(val),
    }
}

/// Parse a length, percentage, or `auto` keyword.
#[allow(clippy::result_unit_err)] // cssparser convention: Parser methods return Result<T, ()>.
pub fn parse_length_percentage_or_auto(input: &mut Parser) -> Result<CssValue, ()> {
    if let Ok(val) = input.try_parse(|i| {
        let ident = i.expect_ident().map_err(|_| ())?;
        if ident.eq_ignore_ascii_case("auto") {
            Ok(CssValue::Auto)
        } else {
            Err(())
        }
    }) {
        return Ok(val);
    }
    parse_length_or_percentage(input)
}

/// CSS Values 4 §6: strict length units with available reference inputs.
#[allow(clippy::result_unit_err)]
pub fn parse_length_unit(unit: &str) -> Result<LengthUnit, ()> {
    LengthUnit::SUPPORTED
        .iter()
        .copied()
        .find(|u| unit.eq_ignore_ascii_case(u.as_str()))
        .ok_or(())
}

/// CSS Flexbox 1 §§7.2.1–2: a nonnegative number or number-typed math function.
#[allow(clippy::result_unit_err)]
pub fn parse_flex_factor(input: &mut Parser) -> Result<CssValue, ()> {
    if let Ok(n) = input.try_parse(Parser::expect_number) {
        return (n.is_finite() && n >= 0.0)
            .then_some(CssValue::Number(n))
            .ok_or(());
    }
    parse_typed_calc(input, CalcType::Number)
}

/// CSS Flexbox 1 §7.2.3: content or a supported width value.
#[allow(clippy::result_unit_err)]
pub fn parse_flex_basis(input: &mut Parser) -> Result<CssValue, ()> {
    if input
        .try_parse(|p| p.expect_ident_matching("content"))
        .is_ok()
    {
        return Ok(CssValue::Keyword("content".into()));
    }
    if input.try_parse(|p| p.expect_ident_matching("auto")).is_ok() {
        return Ok(CssValue::Auto);
    }
    parse_non_negative_length_or_percentage(input)
}

// --- calc() expression parser (CSS Values Level 3 §8) ---

/// Maximum nesting depth for `calc()` parenthesized sub-expressions.
///
/// Prevents stack overflow from deeply nested input like `calc(((((...)))))`.
pub(super) const MAX_CALC_DEPTH: u32 = 32;

/// Maximum number of AST nodes in a `calc()` expression.
///
/// Prevents stack overflow in recursive resolvers (`resolve_calc_typed`,
/// `infer_calc_type`) from deeply left-recursive trees built by long flat
/// expressions like `calc(1px + 1px + 1px + ...)`.
pub(super) const MAX_CALC_NODES: u32 = 256;

/// Parse a `calc()` function into a `CssValue::Calc`.
///
/// After parsing the expression tree, validates type correctness per
/// CSS Values 4 §10.9.
fn parse_calc(input: &mut Parser) -> Result<CssValue, ()> {
    parse_typed_calc(input, CalcType::LengthPercentage)
}

fn parse_typed_calc(input: &mut Parser, expected: CalcType) -> Result<CssValue, ()> {
    let name = input.expect_function().map_err(|_| ())?.clone();
    let mut node_count = u32::from(!name.eq_ignore_ascii_case("calc"));
    let expr = input
        .parse_nested_block(|block| {
            math_body(&name, block, 0, &mut node_count)
                .map_err(|()| block.current_source_location().new_custom_error(()))
        })
        .map_err(|_: cssparser::ParseError<'_, ()>| ())?;
    // Validate type correctness before accepting.
    if infer_calc_type(&expr) != Some(expected) {
        return Err(());
    }
    Ok(CssValue::Calc(Box::new(expr)))
}

/// CSS Values 4 §§10.1–2, 10.8. All arguments share the enclosing budgets.
fn math_body(name: &str, input: &mut Parser, depth: u32, nodes: &mut u32) -> Result<CalcExpr, ()> {
    use crate::Comparison;
    if name.eq_ignore_ascii_case("calc") {
        return parse_calc_sum(input, depth, nodes);
    }
    if name.eq_ignore_ascii_case("clamp") {
        let mut args = Vec::with_capacity(3);
        let lower = input
            .try_parse(|i| i.expect_ident_matching("none"))
            .is_err();
        if lower {
            args.push(parse_calc_sum(input, depth, nodes)?);
        }
        input.expect_comma().map_err(|_| ())?;
        args.push(parse_calc_sum(input, depth, nodes)?);
        input.expect_comma().map_err(|_| ())?;
        let upper = input
            .try_parse(|i| i.expect_ident_matching("none"))
            .is_err();
        if upper {
            args.push(parse_calc_sum(input, depth, nodes)?);
        }
        return Ok(CalcExpr::Compare(Comparison::Clamp { lower, upper }, args));
    }
    let op = if name.eq_ignore_ascii_case("min") {
        Comparison::Min
    } else if name.eq_ignore_ascii_case("max") {
        Comparison::Max
    } else {
        return Err(());
    };
    let mut args = vec![parse_calc_sum(input, depth, nodes)?];
    while input.try_parse(Parser::expect_comma).is_ok() {
        args.push(parse_calc_sum(input, depth, nodes)?);
    }
    Ok(CalcExpr::Compare(op, args))
}

/// Parse a calc sum: `<product> [ ['+' | '-'] <product> ]*`.
///
/// CSS Values 4 §10.8 requires whitespace on both sides of binary + and −.
fn parse_calc_sum(input: &mut Parser, depth: u32, nodes: &mut u32) -> Result<CalcExpr, ()> {
    let mut left = parse_calc_product(input, depth, nodes)?;
    loop {
        let op = input.try_parse(|i| {
            i.expect_whitespace().map_err(|_| ())?;
            let op = match i.next().map_err(|_| ())? {
                Token::Delim(op @ ('+' | '-')) => *op,
                _ => return Err(()),
            };
            i.expect_whitespace().map_err(|_| ())?;
            Ok(op)
        });
        match op {
            Ok('+') => {
                let right = parse_calc_product(input, depth, nodes)?;
                *nodes += 1;
                if *nodes > MAX_CALC_NODES {
                    return Err(());
                }
                left = CalcExpr::Add(Box::new(left), Box::new(right));
            }
            Ok('-') => {
                let right = parse_calc_product(input, depth, nodes)?;
                *nodes += 1;
                if *nodes > MAX_CALC_NODES {
                    return Err(());
                }
                left = CalcExpr::Sub(Box::new(left), Box::new(right));
            }
            _ => break,
        }
    }
    Ok(left)
}

/// Parse a calc product: `<value> [ ['*' | '/'] <value> ]*`.
fn parse_calc_product(input: &mut Parser, depth: u32, nodes: &mut u32) -> Result<CalcExpr, ()> {
    let mut left = parse_calc_value(input, depth, nodes)?;
    loop {
        let op = input.try_parse(|i| {
            let tok = i.next().map_err(|_| ())?;
            match tok {
                Token::Delim('*') => Ok('*'),
                Token::Delim('/') => Ok('/'),
                _ => Err(()),
            }
        });
        match op {
            Ok('*') => {
                let right = parse_calc_value(input, depth, nodes)?;
                *nodes += 1;
                if *nodes > MAX_CALC_NODES {
                    return Err(());
                }
                left = CalcExpr::Mul(Box::new(left), Box::new(right));
            }
            Ok('/') => {
                let right = parse_calc_value(input, depth, nodes)?;
                *nodes += 1;
                if *nodes > MAX_CALC_NODES {
                    return Err(());
                }
                left = CalcExpr::Div(Box::new(left), Box::new(right));
            }
            _ => break,
        }
    }
    Ok(left)
}

/// Parse a calc leaf value: `<number>` | `<dimension>` | `<percentage>` | `( <sum> )`.
fn parse_calc_value(input: &mut Parser, depth: u32, nodes: &mut u32) -> Result<CalcExpr, ()> {
    *nodes += 1;
    if *nodes > MAX_CALC_NODES {
        return Err(());
    }

    // CSS Values 4 §10.1: nested calc() acts as parentheses. Both forms
    // share the enclosing expression's depth and node budgets.
    if let Ok(expr) = input.try_parse(|i| {
        let name = if i.try_parse(Parser::expect_parenthesis_block).is_ok() {
            "calc".into()
        } else {
            i.expect_function().map_err(|_| ())?.clone()
        };
        if depth >= MAX_CALC_DEPTH {
            return Err(());
        }
        i.parse_nested_block(|block| {
            math_body(&name, block, depth + 1, nodes)
                .map_err(|()| block.current_source_location().new_custom_error(()))
        })
        .map_err(|_: cssparser::ParseError<'_, ()>| ())
    }) {
        return Ok(expr);
    }

    // CSS Values 4 §10.9.2: tokens have only one zero. Arithmetic
    // inside a calculation may subsequently produce a signed zero.
    let literal = |n: f32| if n == 0. { 0. } else { n };
    input.skip_whitespace();
    let start = input.position();
    let token = input.next().map_err(|_| ())?;
    match *token {
        // CSS Values 4 §10.7.2: constants are numbers inside math only.
        Token::Ident(ref name) if name.eq_ignore_ascii_case("infinity") => {
            Ok(CalcExpr::Number(f32::INFINITY))
        }
        Token::Ident(ref name) if name.eq_ignore_ascii_case("-infinity") => {
            Ok(CalcExpr::Number(f32::NEG_INFINITY))
        }
        Token::Ident(ref name) if name.eq_ignore_ascii_case("NaN") => {
            Ok(CalcExpr::Number(f32::NAN))
        }
        Token::Number { value, .. } if value.is_finite() => Ok(CalcExpr::Number(literal(value))),
        Token::Dimension {
            value, ref unit, ..
        } if value.is_finite() => {
            let u = parse_length_unit(unit)?;
            Ok(CalcExpr::Length(literal(value), u))
        }
        Token::Percentage { unit_value, .. } if unit_value.is_finite() => Ok(CalcExpr::Percentage(
            literal(percentage_points(input.slice_from(start))?),
        )),
        _ => Err(()),
    }
}

// --- calc() type validation (CSS Values 4 §10.9) ---

/// The resolved type of a `calc()` sub-expression.
#[derive(Clone, Copy, PartialEq)]
enum CalcType {
    /// A `<number>` (unitless).
    Number,
    /// A `<length>` or `<percentage>` (dimensional).
    LengthPercentage,
}

/// Infer the result type of a `calc()` expression, returning `None` if
/// the expression violates CSS Values 4 §10.9 type rules:
/// - `+`/`-`: both operands must be the same type
/// - `*`: at least one operand must be `<number>`
/// - `/`: the right operand must be `<number>`
fn infer_calc_type(expr: &CalcExpr) -> Option<CalcType> {
    match expr {
        CalcExpr::Compare(_, args) => {
            let (first, rest) = args.split_first()?;
            let ty = infer_calc_type(first)?;
            rest.iter()
                .all(|a| infer_calc_type(a) == Some(ty))
                .then_some(ty)
        }
        CalcExpr::Number(_) => Some(CalcType::Number),
        CalcExpr::Length(..) | CalcExpr::Percentage(_) => Some(CalcType::LengthPercentage),
        CalcExpr::Add(a, b) | CalcExpr::Sub(a, b) => {
            let ta = infer_calc_type(a)?;
            let tb = infer_calc_type(b)?;
            if ta == tb {
                Some(ta)
            } else {
                None
            }
        }
        CalcExpr::Mul(a, b) => {
            let ta = infer_calc_type(a)?;
            let tb = infer_calc_type(b)?;
            match (ta, tb) {
                (CalcType::Number, CalcType::Number) => Some(CalcType::Number),
                (CalcType::Number, CalcType::LengthPercentage)
                | (CalcType::LengthPercentage, CalcType::Number) => {
                    Some(CalcType::LengthPercentage)
                }
                _ => None,
            }
        }
        CalcExpr::Div(a, b) => {
            let ta = infer_calc_type(a)?;
            let tb = infer_calc_type(b)?;
            if tb != CalcType::Number {
                return None;
            }
            Some(ta)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cssparser::ParserInput;

    #[test]
    fn declared_unit_survives_until_reference_context_resolution() {
        let ctx = crate::ResolveContext {
            em_base: 20.,
            root_font_size: 16.,
            viewport: crate::Size::new(200., 100.),
            resolution_dppx: 1.,
        };
        for (input, suffix, px) in [
            ("1IN", "in", 96.),
            ("2.54cm", "cm", 96.),
            ("25.4mm", "mm", 96.),
            ("101.6Q", "q", 96.),
            ("72pt", "pt", 96.),
            ("6pc", "pc", 96.),
            ("96px", "px", 96.),
            ("1em", "em", 20.),
            ("1rem", "rem", 16.),
            ("10VW", "vw", 20.),
            ("10LVW", "lvw", 20.),
            ("10vh", "vh", 10.),
            ("10lvh", "lvh", 10.),
            ("10vmin", "vmin", 10.),
            ("10lvmin", "lvmin", 10.),
            ("10vmax", "vmax", 20.),
            ("10lvmax", "lvmax", 20.),
            ("10SVW", "svw", 20.),
            ("10SVH", "svh", 10.),
            ("10SVMIN", "svmin", 10.),
            ("10SVMAX", "svmax", 20.),
            ("10DVW", "dvw", 20.),
            ("10DVH", "dvh", 10.),
            ("10DVMIN", "dvmin", 10.),
            ("10DVMAX", "dvmax", 20.),
        ] {
            let CssValue::Length(value, unit) = length(input).unwrap() else {
                panic!("{input}")
            };
            assert_eq!(unit.as_str(), suffix);
            assert!(
                (crate::css_resolve::resolve_length(value, unit, &ctx) - px).abs() < 0.0001,
                "{input}"
            );
        }
    }

    fn length(css: &str) -> Result<CssValue, ()> {
        let mut input = ParserInput::new(css);
        let mut parser = Parser::new(&mut input);
        parse_length(&mut parser)
    }

    fn length_or_pct(css: &str) -> Result<CssValue, ()> {
        let mut input = ParserInput::new(css);
        let mut parser = Parser::new(&mut input);
        parse_length_or_percentage(&mut parser)
    }

    fn length_pct_auto(css: &str) -> Result<CssValue, ()> {
        let mut input = ParserInput::new(css);
        let mut parser = Parser::new(&mut input);
        parse_length_percentage_or_auto(&mut parser)
    }

    #[test]
    fn comparison_grammar_and_types() {
        for input in [
            "min()",
            "max(1px,)",
            "min(,1px)",
            "min(1px,,2px)",
            "min(0,1px)",
            "max(1px,2px,3)",
            "clamp(1px,2px)",
            "clamp(1px,2px,3px,4px)",
            "min(none,1px)",
            "clamp(1px,none,3px)",
            "clamp(none + 1px,2px,none)",
            "min(1px+ 2px,3px)",
            "max(1px +2px)",
            "min(1px 2px)",
            "min(1px,abs(2px))",
            "calc(min(1px,2px)*3px)",
        ] {
            assert!(length_or_pct(input).is_err(), "{input}");
        }
        assert!(length("min(1px,max(2px,0%))").is_err());
        for (input, text) in [
            ("calc(MIN(50%,40px))", "min(50%, 40px)"),
            ("MaX(1px,2px,1px)", "calc(2px)"),
            ("clamp(none,20%,none)", "calc(20%)"),
            ("calc(clamp(8px,4px,6px))", "calc(8px)"),
            ("clamp(none,5px,4px)", "calc(4px)"),
            ("clamp(4px,1px,none)", "calc(4px)"),
            ("min(1px + 2px,5px)", "calc(3px)"),
        ] {
            let value = length_or_pct(input).unwrap();
            assert_eq!(value.to_css_string(), text);
            assert_eq!(length_or_pct(text).unwrap().to_css_string(), text);
        }
    }

    #[test]
    fn comparison_serialization_preserves_computed_tree_and_used_value() {
        let computed = |source: &str| {
            let value = length_or_pct(source).unwrap();
            crate::css_resolve::resolve_dimension(&value, &crate::ResolveContext::default())
        };
        let negative = "clamp(10px,min(50%,20px) / (0 * -1),30px)";
        let positive = "clamp(10px,min(50%,20px) / 0,30px)";
        assert_ne!(computed(negative), computed(positive));
        let sum = format!("calc(min(50%, 10px){})", " + 1px".repeat(34));
        let product = format!("calc(min(50%, 10px){})", " * 1".repeat(80));
        for (source, expected) in [
            (negative, 10.),
            (positive, 30.),
            (&sum, 44.),
            (&product, 10.),
            ("min(50%, 40px, 20px)", 20.),
            ("min(50%)", 100.),
            ("max(1px / 0, 2px)", f32::MAX),
            ("min(-InFiNiTy * 1px, 2px)", f32::MIN),
            ("max(NaN * 1px, 2px)", 0.),
            ("calc(min(50%,40px) - (min(20%,10px) + 3px))", 27.),
        ] {
            let first = computed(source);
            let text = length_or_pct(source).unwrap().to_css_string();
            let second = computed(&text);
            assert_eq!(first, second, "{source} -> {text}");
            assert_eq!(second.used_value(Some(200.)), Some(expected), "{text}");
            if let crate::Dimension::Calc(_) = first {
                assert_eq!(first, computed(&first.css_text()));
            }
        }
        assert_eq!(computed("min(50%)").css_text(), "50%");
        assert_eq!(computed("min(50%,40px,20px)").css_text(), "min(50%, 20px)");
        assert_eq!(
            length_or_pct(&sum).unwrap().to_css_string(),
            "calc(min(50%, 10px) + 34px)"
        );
    }

    #[test]
    fn comparisons_share_depth_and_sibling_budgets() {
        for (n, ok) in [(32, true), (33, false)] {
            let nested = format!("calc({}1px{})", "min(".repeat(n), ")".repeat(n));
            assert_eq!(length(&nested).is_ok(), ok);
        }
        for (n, ok) in [(255, true), (256, false)] {
            let list = format!("max({})", vec!["1px"; n].join(","));
            assert_eq!(length(&list).is_ok(), ok);
        }
    }

    #[test]
    fn parse_px_length() {
        assert_eq!(length("10px"), Ok(CssValue::Length(10.0, LengthUnit::Px)));
    }

    #[test]
    fn parse_em_length() {
        assert_eq!(length("2em"), Ok(CssValue::Length(2.0, LengthUnit::Em)));
    }

    #[test]
    fn parse_rem_length() {
        assert_eq!(length("1.5rem"), Ok(CssValue::Length(1.5, LengthUnit::Rem)));
    }

    #[test]
    fn parse_viewport_units() {
        assert_eq!(length("50vw"), Ok(CssValue::Length(50.0, LengthUnit::Vw)));
        assert_eq!(length("100vh"), Ok(CssValue::Length(100.0, LengthUnit::Vh)));
    }

    #[test]
    fn parse_percentage() {
        assert_eq!(length_or_pct("50%"), Ok(CssValue::Percentage(50.0)));
        for token in ["60%", "  /* comment */ 60.0%", "6e1%"] {
            assert_eq!(length_or_pct(token), Ok(CssValue::Percentage(60.)));
            assert_eq!(
                length_or_pct(&format!("calc({token})")),
                Ok(CssValue::Calc(Box::new(CalcExpr::Percentage(60.))))
            );
        }
    }

    #[test]
    fn parse_auto_keyword() {
        assert_eq!(length_pct_auto("auto"), Ok(CssValue::Auto));
    }

    #[test]
    fn parse_zero_no_unit() {
        assert_eq!(length("0"), Ok(CssValue::Length(0.0, LengthUnit::Px)));
    }

    #[test]
    fn parse_negative_length() {
        assert_eq!(length("-5px"), Ok(CssValue::Length(-5.0, LengthUnit::Px)));
    }

    #[test]
    fn calc_simple_addition() {
        let val = length_or_pct("calc(10px + 20px)").unwrap();
        match val {
            CssValue::Calc(expr) => match *expr {
                CalcExpr::Add(a, b) => {
                    assert_eq!(*a, CalcExpr::Length(10.0, LengthUnit::Px));
                    assert_eq!(*b, CalcExpr::Length(20.0, LengthUnit::Px));
                }
                _ => panic!("expected Add, got {expr:?}"),
            },
            _ => panic!("expected Calc, got {val:?}"),
        }
    }

    #[test]
    fn calc_subtraction() {
        let val = length_or_pct("calc(100% - 20px)").unwrap();
        match val {
            CssValue::Calc(expr) => match *expr {
                CalcExpr::Sub(a, b) => {
                    assert_eq!(*a, CalcExpr::Percentage(100.0));
                    assert_eq!(*b, CalcExpr::Length(20.0, LengthUnit::Px));
                }
                _ => panic!("expected Sub, got {expr:?}"),
            },
            _ => panic!("expected Calc, got {val:?}"),
        }
    }

    #[test]
    fn calc_multiplication() {
        let val = length_or_pct("calc(10px * 3)").unwrap();
        match val {
            CssValue::Calc(expr) => match *expr {
                CalcExpr::Mul(a, b) => {
                    assert_eq!(*a, CalcExpr::Length(10.0, LengthUnit::Px));
                    assert_eq!(*b, CalcExpr::Number(3.0));
                }
                _ => panic!("expected Mul, got {expr:?}"),
            },
            _ => panic!("expected Calc, got {val:?}"),
        }
    }

    #[test]
    fn calc_division() {
        let val = length_or_pct("calc(100px / 2)").unwrap();
        match val {
            CssValue::Calc(expr) => match *expr {
                CalcExpr::Div(a, b) => {
                    assert_eq!(*a, CalcExpr::Length(100.0, LengthUnit::Px));
                    assert_eq!(*b, CalcExpr::Number(2.0));
                }
                _ => panic!("expected Div, got {expr:?}"),
            },
            _ => panic!("expected Calc, got {val:?}"),
        }
    }

    #[test]
    fn calc_parenthesized() {
        // calc((10px + 5px) * 2)
        let val = length_or_pct("calc((10px + 5px) * 2)").unwrap();
        assert!(matches!(val, CssValue::Calc(_)));
    }

    #[test]
    fn calc_in_auto_context() {
        // calc() should work in length-percentage-or-auto context too
        let val = length_pct_auto("calc(50% + 10px)").unwrap();
        assert!(matches!(val, CssValue::Calc(_)));
    }

    #[test]
    fn calc_with_em_units() {
        let val = length_or_pct("calc(2em + 10px)").unwrap();
        match val {
            CssValue::Calc(expr) => match *expr {
                CalcExpr::Add(a, b) => {
                    assert_eq!(*a, CalcExpr::Length(2.0, LengthUnit::Em));
                    assert_eq!(*b, CalcExpr::Length(10.0, LengthUnit::Px));
                }
                _ => panic!("expected Add"),
            },
            _ => panic!("expected Calc"),
        }
    }

    // --- calc() type validation tests (CSS Values 4 §10.9) ---

    #[test]
    fn calc_rejects_length_times_length() {
        // <length> * <length> is invalid.
        assert!(length_or_pct("calc(10px * 5px)").is_err());
    }

    #[test]
    fn calc_rejects_divide_by_length() {
        // Divisor must be <number>.
        assert!(length_or_pct("calc(100px / 5px)").is_err());
    }

    #[test]
    fn calc_rejects_add_mixed_types() {
        // <length> + <number> is invalid.
        assert!(length_or_pct("calc(10px + 5)").is_err());
    }

    #[test]
    fn calc_allows_number_times_length() {
        // <number> * <length> is valid.
        assert!(length_or_pct("calc(3 * 10px)").is_ok());
    }

    #[test]
    fn calc_allows_length_plus_percentage() {
        // Both are dimensional — allowed in length-percentage contexts.
        assert!(length_or_pct("calc(10px + 50%)").is_ok());
    }

    #[test]
    fn calc_shares_block_budgets() {
        let nested = "calc((".repeat(16);
        let ends = "))".repeat(16);
        assert!(length_or_pct(&format!("calc({nested}1px{ends})")).is_ok());
        assert!(length_or_pct(&format!("calc({nested}(1px){ends})")).is_err());
        // 127 leaves, 126 additions and three inner blocks.
        let group = |n| vec!["1px"; n].join(" + ");
        let expr = format!(
            "calc({}) + calc({}) + calc({})",
            group(42),
            group(42),
            group(43)
        );
        assert!(length_or_pct(&format!("calc({expr})")).is_ok());
        assert!(length_or_pct(&format!("calc(({expr}))")).is_err());
    }

    #[test]
    fn calc_rejects_deeply_nested() {
        // Deeply nested parentheses must be rejected to prevent stack overflow.
        let deep = format!("calc({}1px{})", "(".repeat(40), ")".repeat(40));
        assert!(length_or_pct(&deep).is_err());
        let nested = format!("{}1px{}", "calc(".repeat(40), ")".repeat(40));
        assert!(length_or_pct(&nested).is_err());
        assert!(length_or_pct("calc(calc(1px + 2px) * 3)").is_ok());
        assert!(length_or_pct("calc(calc(1px + 2) * 3)").is_err());
    }

    #[test]
    fn calc_rejects_pure_number_in_length_context() {
        // calc(1 + 2) evaluates to a pure <number>, invalid in length/percentage context.
        assert!(length_or_pct("calc(1 + 2)").is_err());
        assert!(length_or_pct("calc(3 * 4)").is_err());
    }

    #[test]
    fn calc_rejects_too_many_nodes() {
        // Long flat expressions exceeding MAX_CALC_NODES must be rejected.
        let terms: Vec<&str> = (0..300).map(|_| "1px").collect();
        let expr = format!("calc({})", terms.join(" + "));
        assert!(length_or_pct(&expr).is_err());
    }
}
