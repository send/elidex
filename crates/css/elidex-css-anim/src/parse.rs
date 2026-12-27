//! CSS animation/transition property parsing and `@keyframes` rule parsing.

use crate::timing::{StepPosition, TimingFunction};
use elidex_plugin::{CssValue, ParseError, PropertyDeclaration};

use crate::MAX_LIST_ITEMS;

/// Maximum length of a single animation-name identifier.
const MAX_IDENTIFIER_LENGTH: usize = 256;

/// Parse a comma-separated list of items, up to `MAX_LIST_ITEMS`.
///
/// Calls `parse_one` for each item. If `parse_one` returns `Err`, propagates
/// the error. Stops when a comma is not found after an item.
pub(crate) fn parse_comma_list<T>(
    input: &mut cssparser::Parser<'_, '_>,
    mut parse_one: impl FnMut(&mut cssparser::Parser<'_, '_>) -> Result<T, ParseError>,
) -> Result<Vec<T>, ParseError> {
    let mut items = Vec::new();
    loop {
        if items.len() >= MAX_LIST_ITEMS {
            break;
        }
        items.push(parse_one(input)?);
        if input.try_parse(cssparser::Parser::expect_comma).is_err() {
            break;
        }
    }
    Ok(items)
}

/// Parse a `<time>` value, returning seconds.
///
/// Returns negative values (valid for delays). Use `parse_duration_time()`
/// for duration properties that reject negative values.
pub fn parse_time(input: &mut cssparser::Parser<'_, '_>) -> Result<f32, ParseError> {
    parse_seconds(input, false).map(crate::time::delay)
}

fn parse_seconds(
    input: &mut cssparser::Parser<'_, '_>,
    for_duration: bool,
) -> Result<f32, ParseError> {
    input.skip_whitespace();
    let start = input.position();
    let token = input
        .next()
        .map_err(|_| parse_err("time", "unexpected EOF"))?;
    match *token {
        cssparser::Token::Dimension {
            value, ref unit, ..
        } => {
            let lower = unit.to_ascii_lowercase();
            let seconds = match lower.as_str() {
                "s" => value,
                "ms" => value / 1000.0,
                _ => return Err(parse_err("time", &format!("unknown unit: {lower}"))),
            };
            if for_duration && seconds == 0.0 {
                // The tokenizer stores binary32. Preserve a nonzero significand
                // that underflowed, so a positive duration cannot become zero.
                let text = input.slice_from(start);
                let significant = text
                    .bytes()
                    .take_while(|b| matches!(b, b'0'..=b'9' | b'.' | b'+' | b'-'));
                if significant.into_iter().any(|b| matches!(b, b'1'..=b'9')) {
                    return Ok(crate::time::MIN_DURATION.copysign(value));
                }
            }
            Ok(seconds)
        }
        // Browsers accept unitless 0 for backwards compatibility with
        // CSS Transitions / Animations, even though CSS Values Level 3 §5.1
        // strictly requires a unit for <time> values.
        cssparser::Token::Number { value: 0.0, .. } => Ok(0.0),
        _ => Err(parse_err("time", "expected time value")),
    }
}

/// Parse a `<time>` value that must be non-negative (for durations).
///
/// `transition-duration` and `animation-duration` do not accept negative
/// values (CSS Transitions §2.1, CSS Animations §3.2). Delays may be
/// negative and should use [`parse_time`] directly.
pub fn parse_duration_time(input: &mut cssparser::Parser<'_, '_>) -> Result<f32, ParseError> {
    let t = parse_seconds(input, true)?;
    if t < 0.0 {
        return Err(parse_err("duration", "negative duration"));
    }
    Ok(crate::time::duration(t))
}

/// Parse a `<timing-function>` value.
pub fn parse_timing_function(
    input: &mut cssparser::Parser<'_, '_>,
) -> Result<TimingFunction, ParseError> {
    // Try keyword
    if let Ok(ident) = input.try_parse(|i| -> Result<String, ()> {
        let id = i.expect_ident().map_err(|_| ())?;
        Ok(id.to_ascii_lowercase())
    }) {
        return match ident.as_str() {
            "linear" => Ok(TimingFunction::Linear),
            "ease" => Ok(TimingFunction::EASE),
            "ease-in" => Ok(TimingFunction::EASE_IN),
            "ease-out" => Ok(TimingFunction::EASE_OUT),
            "ease-in-out" => Ok(TimingFunction::EASE_IN_OUT),
            "step-start" => Ok(TimingFunction::Steps(1, StepPosition::JumpStart)),
            "step-end" => Ok(TimingFunction::Steps(1, StepPosition::JumpEnd)),
            _ => Err(parse_err(
                "timing-function",
                &format!("unknown keyword: {ident}"),
            )),
        };
    }

    // Try cubic-bezier()
    if let Ok(tf) = input.try_parse(|i| -> Result<TimingFunction, ()> {
        i.expect_function_matching("cubic-bezier").map_err(|_| ())?;
        i.parse_nested_block(|args| {
            parse_cubic_bezier_args(args).map_err(|()| args.new_custom_error(()))
        })
        .map_err(|_: cssparser::ParseError<'_, ()>| ())
    }) {
        return Ok(tf);
    }

    // Try steps()
    if let Ok(tf) = input.try_parse(|i| -> Result<TimingFunction, ()> {
        i.expect_function_matching("steps").map_err(|_| ())?;
        i.parse_nested_block(|args| parse_steps_args(args).map_err(|()| args.new_custom_error(())))
            .map_err(|_: cssparser::ParseError<'_, ()>| ())
    }) {
        return Ok(tf);
    }

    Err(parse_err("timing-function", "expected timing function"))
}

/// Parse `transition-property` value.
pub fn parse_transition_property(
    input: &mut cssparser::Parser<'_, '_>,
) -> Result<Vec<PropertyDeclaration>, ParseError> {
    let props = parse_comma_list(input, transition_property)?;
    Ok(vec![PropertyDeclaration::new(
        "transition-property",
        transition_value(&props)?,
    )])
}

fn transition_property(input: &mut cssparser::Parser<'_, '_>) -> Result<String, ParseError> {
    let id = input
        .expect_ident()
        .map_err(|_| parse_err("transition-property", "expected identifier"))?;
    if elidex_plugin::is_excluded_custom_ident(id) {
        return Err(parse_err("transition-property", "reserved identifier"));
    }
    Ok(if id.starts_with("--") {
        id.to_string()
    } else {
        id.to_ascii_lowercase()
    })
}

// CSS Transitions 1 §2.1: none is only valid as the entire list.
fn transition_value(props: &[String]) -> Result<CssValue, ParseError> {
    if props.len() > 1 && props.iter().any(|p| p == "none") {
        return Err(parse_err("transition-property", "none must stand alone"));
    }
    Ok(crate::identifier_list_value(
        props.iter().map(String::as_str),
    ))
}

/// Parse a comma-separated `<time>` list for duration or delay properties.
///
/// Duration properties (`transition-duration`, `animation-duration`) reject
/// negative values via [`parse_duration_time`]. Delay properties accept
/// negative values via [`parse_time`].
pub fn parse_time_list(
    name: &str,
    input: &mut cssparser::Parser<'_, '_>,
) -> Result<Vec<PropertyDeclaration>, ParseError> {
    let is_duration = name.ends_with("-duration");
    let values = parse_comma_list(input, |i| {
        if is_duration {
            parse_duration_time(i)
        } else {
            parse_time(i)
        }
    })?;
    Ok(vec![PropertyDeclaration::new(
        name,
        crate::time_list_value(&values),
    )])
}

/// Parse `transition-timing-function` or `animation-timing-function` list.
pub fn parse_timing_function_list(
    name: &str,
    input: &mut cssparser::Parser<'_, '_>,
) -> Result<Vec<PropertyDeclaration>, ParseError> {
    let fns = parse_comma_list(input, parse_timing_function)?;
    // Serialize as string
    let serialized = fns
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(", ");
    Ok(vec![PropertyDeclaration::new(
        name,
        CssValue::RawTokens(serialized),
    )])
}

/// CSS Animations 1 §4.1: preserve inactive slots for longhand list matching.
pub fn parse_animation_name(
    input: &mut cssparser::Parser<'_, '_>,
) -> Result<Vec<PropertyDeclaration>, ParseError> {
    let names = parse_comma_list(input, animation_name)?;
    Ok(vec![PropertyDeclaration::new(
        "animation-name",
        crate::animation_names_value(names.iter().map(Option::as_deref)),
    )])
}

pub(crate) fn animation_name(
    input: &mut cssparser::Parser<'_, '_>,
) -> Result<Option<String>, ParseError> {
    use cssparser::Token;
    let name = match input.next() {
        Ok(Token::Ident(id)) if id.eq_ignore_ascii_case("none") => return Ok(None),
        Ok(Token::Ident(id)) if !elidex_plugin::is_excluded_custom_ident(id) => id,
        Ok(Token::QuotedString(string)) if !string.is_empty() => string,
        _ => {
            return Err(parse_err(
                "animation-name",
                "expected keyframes name or none",
            ))
        }
    };
    if name.len() > MAX_IDENTIFIER_LENGTH {
        return Err(parse_err("animation-name", "name too long"));
    }
    Ok(Some(name.to_string()))
}

/// Parse `animation-iteration-count`.
pub fn parse_iteration_count(
    input: &mut cssparser::Parser<'_, '_>,
) -> Result<Vec<PropertyDeclaration>, ParseError> {
    let counts = parse_comma_list(input, |i| {
        if i.try_parse(|i| i.expect_ident_matching("infinite")).is_ok() {
            Ok("infinite".to_string())
        } else {
            let n = i.expect_number().map_err(|_| {
                parse_err("animation-iteration-count", "expected number or infinite")
            })?;
            if n < 0.0 || !n.is_finite() {
                return Err(parse_err("animation-iteration-count", "negative value"));
            }
            Ok(n.to_string())
        }
    })?;
    let serialized = counts.join(", ");
    Ok(vec![PropertyDeclaration::new(
        "animation-iteration-count",
        CssValue::RawTokens(serialized),
    )])
}

/// Parse `animation-direction` (comma-separated keywords).
pub fn parse_animation_direction(
    input: &mut cssparser::Parser<'_, '_>,
) -> Result<Vec<PropertyDeclaration>, ParseError> {
    parse_keyword_list(
        "animation-direction",
        input,
        &["normal", "reverse", "alternate", "alternate-reverse"],
    )
}

/// Parse `animation-fill-mode` (comma-separated keywords).
pub fn parse_animation_fill_mode(
    input: &mut cssparser::Parser<'_, '_>,
) -> Result<Vec<PropertyDeclaration>, ParseError> {
    parse_keyword_list(
        "animation-fill-mode",
        input,
        &["none", "forwards", "backwards", "both"],
    )
}

/// Parse `animation-play-state` (comma-separated keywords).
pub fn parse_animation_play_state(
    input: &mut cssparser::Parser<'_, '_>,
) -> Result<Vec<PropertyDeclaration>, ParseError> {
    parse_keyword_list("animation-play-state", input, &["running", "paused"])
}

fn parse_keyword_list(
    name: &str,
    input: &mut cssparser::Parser<'_, '_>,
    allowed: &[&str],
) -> Result<Vec<PropertyDeclaration>, ParseError> {
    let values = parse_comma_list(input, |i| {
        let ident = i
            .expect_ident()
            .map_err(|_| parse_err(name, "expected keyword"))?;
        let lower = ident.to_ascii_lowercase();
        if !allowed.contains(&lower.as_str()) {
            return Err(parse_err(name, &format!("unexpected keyword: {lower}")));
        }
        Ok(lower)
    })?;
    let serialized = values.join(", ");
    Ok(vec![PropertyDeclaration::new(
        name,
        CssValue::RawTokens(serialized),
    )])
}

// --- @keyframes parsing ---

/// A single `@keyframes` rule.
#[derive(Clone, Debug, PartialEq)]
pub struct KeyframesRule {
    /// The animation name.
    pub name: String,
    /// Keyframe blocks sorted by offset (0.0..=1.0).
    pub keyframes: Vec<Keyframe>,
}

/// A single keyframe within a `@keyframes` rule.
#[derive(Clone, Debug, PartialEq)]
pub struct Keyframe {
    /// Offset as a fraction (0.0 = `from`/`0%`, 1.0 = `to`/`100%`).
    pub offset: f32,
    /// Property declarations at this keyframe.
    pub declarations: Vec<PropertyDeclaration>,
    /// Per-keyframe timing function (CSS Animations L1 §3.1).
    ///
    /// If `Some`, this timing function is used for the interval starting at
    /// this keyframe. If `None`, the animation's overall timing function applies.
    pub timing_function: Option<IntervalTiming>,
}

/// CSS Animations §3.1 interval descriptor. Pending declarations keep their
/// specified components until sampling has an element substitution context.
#[derive(Clone, Debug, PartialEq)]
pub enum IntervalTiming {
    Resolved(TimingFunction),
    Pending(elidex_plugin::component_values::ComponentValues),
}

impl IntervalTiming {
    pub(crate) fn resolved(&self) -> Option<&TimingFunction> {
        match self {
            Self::Resolved(timing) => Some(timing),
            Self::Pending(_) => None,
        }
    }
}

/// Parse `@keyframes <name> { ... }` rule body.
///
/// The `name` should already be extracted by the at-rule parser.
/// `block_text` is the content between `{` and `}`.
/// Maximum number of keyframe blocks parsed from a single `@keyframes` rule.
const MAX_KEYFRAMES: usize = 1000;

/// Maximum byte length of `@keyframes` block input accepted for parsing.
const MAX_KEYFRAMES_INPUT_BYTES: usize = 65_536;

#[must_use]
pub fn parse_keyframes(name: &str, block_text: &str) -> KeyframesRule {
    parse_keyframes_with_registry(name, block_text, None)
}

/// Capture keyframe declarations in the stylesheet's admitting grammar (CSS Animations 1 §3).
#[must_use]
pub fn parse_keyframes_with_registry(
    name: &str,
    block_text: &str,
    registry: Option<&elidex_plugin::CssPropertyRegistry>,
) -> KeyframesRule {
    if block_text.len() > MAX_KEYFRAMES_INPUT_BYTES {
        return KeyframesRule {
            name: name.to_string(),
            keyframes: Vec::new(),
        };
    }
    let mut keyframes = Vec::new();
    let mut pi = cssparser::ParserInput::new(block_text);
    let mut input = cssparser::Parser::new(&mut pi);
    let mut reader = KeyframeReader { registry };
    for (offsets, (declarations, timing_function)) in
        cssparser::StyleSheetParser::new(&mut input, &mut reader)
            .take(MAX_KEYFRAMES)
            .flatten()
    {
        for offset in offsets {
            if keyframes.len() >= MAX_KEYFRAMES {
                break;
            }
            keyframes.push(Keyframe {
                offset,
                declarations: declarations.clone(),
                timing_function: timing_function.clone(),
            });
        }

        if keyframes.len() >= MAX_KEYFRAMES {
            break;
        }
    }

    keyframes.sort_by(|a, b| {
        a.offset
            .partial_cmp(&b.offset)
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    // Normalize near-equal offsets to canonical values before dedup
    for i in 1..keyframes.len() {
        if (keyframes[i].offset - keyframes[i - 1].offset).abs() < 1e-6 {
            keyframes[i].offset = keyframes[i - 1].offset;
        }
    }

    // CSS Animations Level 1 §3.2: merge duplicate offsets (last wins per property).
    keyframes.dedup_by(|later, earlier| {
        if (later.offset - earlier.offset).abs() < 1e-6 {
            // Merge later's declarations into earlier (earlier is kept by dedup_by).
            // Later declarations win for same property names.
            let replaced: std::collections::HashSet<_> = later
                .declarations
                .iter()
                .map(|new| new.property.as_str())
                .collect();
            earlier
                .declarations
                .retain(|old| !replaced.contains(old.property.as_str()));
            earlier.declarations.append(&mut later.declarations);
            // Later keyframe's timing function wins if present.
            if later.timing_function.is_some() {
                earlier.timing_function = later.timing_function.take();
            }
            true // Remove `later`
        } else {
            false
        }
    });

    // CSS Animations Level 1 §4.2: if 0% (from) or 100% (to) keyframes
    // are missing, synthesize them with empty declarations so the animation
    // engine interpolates from/to the element's computed values.
    if !keyframes.iter().any(|k| k.offset.abs() < 1e-6) {
        keyframes.insert(
            0,
            Keyframe {
                offset: 0.0,
                declarations: Vec::new(),
                timing_function: None,
            },
        );
    }
    if !keyframes.iter().any(|k| (k.offset - 1.0).abs() < 1e-6) {
        keyframes.push(Keyframe {
            offset: 1.0,
            declarations: Vec::new(),
            timing_function: None,
        });
    }

    KeyframesRule {
        name: name.to_string(),
        keyframes,
    }
}

type FrameDeclarations = (Vec<PropertyDeclaration>, Option<IntervalTiming>);
type FrameBlock = (Vec<f32>, FrameDeclarations);

struct KeyframeReader<'a> {
    registry: Option<&'a elidex_plugin::CssPropertyRegistry>,
}

impl cssparser::AtRuleParser<'_> for KeyframeReader<'_> {
    type Prelude = ();
    type AtRule = FrameBlock;
    type Error = ();
}

impl<'i> cssparser::QualifiedRuleParser<'i> for KeyframeReader<'_> {
    type Prelude = Vec<f32>;
    type QualifiedRule = FrameBlock;
    type Error = ();

    fn parse_prelude<'t>(
        &mut self,
        input: &mut cssparser::Parser<'i, 't>,
    ) -> Result<Vec<f32>, cssparser::ParseError<'i, ()>> {
        let mut offsets = Vec::new();
        loop {
            let offset = input.parse_until_before(cssparser::Delimiter::Comma, |item| {
                let offset = match item.next()? {
                    cssparser::Token::Ident(name) if name.eq_ignore_ascii_case("from") => 0.0,
                    cssparser::Token::Ident(name) if name.eq_ignore_ascii_case("to") => 1.0,
                    cssparser::Token::Percentage { unit_value, .. }
                        if (0.0..=1.0).contains(unit_value) =>
                    {
                        *unit_value
                    }
                    _ => return Err(item.new_custom_error(())),
                };
                Ok(offset)
            })?;
            offsets.push(offset);
            if offsets.len() == MAX_KEYFRAMES {
                while input.next().is_ok() {}
                break;
            }
            if input.is_exhausted() {
                break;
            }
            input.expect_comma()?;
        }
        Ok(offsets)
    }

    fn parse_block<'t>(
        &mut self,
        offsets: Vec<f32>,
        _: &cssparser::ParserState,
        input: &mut cssparser::Parser<'i, 't>,
    ) -> Result<FrameBlock, cssparser::ParseError<'i, ()>> {
        const MAX_DECLARATIONS_PER_BLOCK: usize = 1024;
        let mut declarations = Vec::new();
        let mut timing = None;
        for (property, source) in cssparser::RuleBodyParser::new(input, &mut FrameDeclarationReader)
            .take(MAX_DECLARATIONS_PER_BLOCK)
            .flatten()
        {
            if property.eq_ignore_ascii_case("animation-timing-function") {
                let parsed_value = elidex_css::parse_raw_token_value(source);
                if let CssValue::Pending(pending) = parsed_value {
                    timing = Some(IntervalTiming::Pending(pending));
                    continue;
                }
                let mut pi = cssparser::ParserInput::new(source);
                let mut value = cssparser::Parser::new(&mut pi);
                if let Ok(parsed) = parse_timing_function(&mut value) {
                    if value.is_exhausted() {
                        timing = Some(IntervalTiming::Resolved(parsed));
                    }
                }
            } else if let Some(parsed) =
                elidex_css::parse_value_for_property(&property, source, self.registry)
            {
                declarations.extend(
                    parsed
                        .into_iter()
                        .map(|d| PropertyDeclaration::new(d.property, d.value)),
                );
            }
        }
        Ok((offsets, (declarations, timing)))
    }
}

/// CSS Syntax §5.5.6 and CSS Animations §3: consume the original value span
/// and discard important declarations before interval timing extraction.
struct FrameDeclarationReader;
type FrameDeclaration<'i> = (String, &'i str);

impl<'i> cssparser::DeclarationParser<'i> for FrameDeclarationReader {
    type Declaration = FrameDeclaration<'i>;
    type Error = ();

    fn parse_value<'t>(
        &mut self,
        name: cssparser::CowRcStr<'i>,
        input: &mut cssparser::Parser<'i, 't>,
        _: &cssparser::ParserState,
    ) -> Result<Self::Declaration, cssparser::ParseError<'i, ()>> {
        let start = input.position();
        while let Ok(token) = input.next_including_whitespace_and_comments() {
            if matches!(token, cssparser::Token::Delim('!')) {
                return Err(input.new_custom_error(()));
            }
        }
        let property = if name.starts_with("--") {
            name.to_string()
        } else {
            name.to_ascii_lowercase()
        };
        Ok((property, input.slice_from(start)))
    }
}

impl<'i> cssparser::AtRuleParser<'i> for FrameDeclarationReader {
    type Prelude = ();
    type AtRule = FrameDeclaration<'i>;
    type Error = ();
}

impl<'i> cssparser::QualifiedRuleParser<'i> for FrameDeclarationReader {
    type Prelude = ();
    type QualifiedRule = FrameDeclaration<'i>;
    type Error = ();
}

impl<'i> cssparser::RuleBodyItemParser<'i, FrameDeclaration<'i>, ()> for FrameDeclarationReader {
    fn parse_declarations(&self) -> bool {
        true
    }
    fn parse_qualified(&self) -> bool {
        false
    }
}

fn parse_cubic_bezier_args(args: &mut cssparser::Parser<'_, '_>) -> Result<TimingFunction, ()> {
    let x1 = args.expect_number().map_err(|_| ())?;
    args.expect_comma().map_err(|_| ())?;
    let y1 = args.expect_number().map_err(|_| ())?;
    args.expect_comma().map_err(|_| ())?;
    let x2 = args.expect_number().map_err(|_| ())?;
    args.expect_comma().map_err(|_| ())?;
    let y2 = args.expect_number().map_err(|_| ())?;
    if !(0.0..=1.0).contains(&x1) || !(0.0..=1.0).contains(&x2) {
        return Err(());
    }
    Ok(TimingFunction::CubicBezier(x1, y1, x2, y2))
}

fn parse_steps_args(args: &mut cssparser::Parser<'_, '_>) -> Result<TimingFunction, ()> {
    let count = args.expect_integer().map_err(|_| ())?;
    if !(1..=10_000).contains(&count) {
        return Err(());
    }
    // Per CSS Easing Functions Level 2, steps(n, jump-none) requires n >= 2.
    let position = if args.try_parse(cssparser::Parser::expect_comma).is_ok() {
        let ident = args.expect_ident().map_err(|_| ())?;
        match ident.to_ascii_lowercase().as_str() {
            "start" | "jump-start" => StepPosition::JumpStart,
            "end" | "jump-end" => StepPosition::JumpEnd,
            "jump-none" => StepPosition::JumpNone,
            "jump-both" => StepPosition::JumpBoth,
            _ => return Err(()),
        }
    } else {
        StepPosition::JumpEnd
    };
    // jump-none requires at least 2 steps (n-1 intervals must be >= 1).
    if position == StepPosition::JumpNone && count < 2 {
        return Err(());
    }
    #[allow(clippy::cast_sign_loss)]
    Ok(TimingFunction::Steps(count as u32, position))
}

/// Accumulated time and timing-function state shared by transition and
/// animation shorthand parsers.
pub(crate) struct TimeAndTiming {
    pub duration: f32,
    pub delay: f32,
    pub timing_function: TimingFunction,
    /// Whether `duration` has been set (first `<time>` = duration, second = delay).
    found_duration: bool,
    found_delay: bool,
    found_timing: bool,
}

impl TimeAndTiming {
    /// Create with default values (0s duration, ease, 0s delay).
    pub(crate) fn new() -> Self {
        Self {
            duration: 0.0,
            delay: 0.0,
            timing_function: TimingFunction::EASE,
            found_duration: false,
            found_delay: false,
            found_timing: false,
        }
    }

    /// Try to consume one `<timing-function>` or `<time>` token from the input.
    ///
    /// Returns `true` if a token was consumed. This is the shared core of
    /// `parse_single_transition` and `parse_single_animation`: both use
    /// "first `<time>` = duration, second `<time>` = delay" semantics with
    /// an interleaved `<timing-function>`.
    ///
    /// If `reject_negative_duration` is true, a negative first `<time>` value
    /// returns an error (CSS Transitions §2.1, CSS Animations §3.2).
    pub(crate) fn try_consume(
        &mut self,
        input: &mut cssparser::Parser<'_, '_>,
        reject_negative_duration: bool,
    ) -> Result<bool, ParseError> {
        if !self.found_timing {
            if let Ok(tf) = input.try_parse(parse_timing_function) {
                self.timing_function = tf;
                self.found_timing = true;
                return Ok(true);
            }
        }
        if self.found_delay {
            return Ok(false);
        }
        if let Ok(t) = input.try_parse(|i| parse_seconds(i, !self.found_duration)) {
            if self.found_duration {
                self.delay = crate::time::delay(t);
                self.found_delay = true;
            } else {
                if reject_negative_duration && t < 0.0 {
                    return Err(parse_err("duration", "negative duration is invalid"));
                }
                self.duration = crate::time::duration(t);
                self.found_duration = true;
            }
            return Ok(true);
        }
        Ok(false)
    }
}

pub(crate) fn parse_err(property: &str, message: &str) -> ParseError {
    ParseError {
        property: property.into(),
        input: String::new(),
        message: message.into(),
    }
}

/// Parse the `transition` shorthand into longhand declarations.
///
/// Syntax: `<property> || <duration> || <timing-function> || <delay>`
/// Multiple transitions separated by commas.
pub fn parse_transition_shorthand(
    input: &mut cssparser::Parser<'_, '_>,
) -> Result<Vec<PropertyDeclaration>, ParseError> {
    let mut properties = Vec::new();
    let mut durations = Vec::new();
    let mut timing_fns = Vec::new();
    let mut delays = Vec::new();

    loop {
        if properties.len() >= MAX_LIST_ITEMS {
            break;
        }
        let (prop, dur, tf, del) = parse_single_transition(input)?;
        properties.push(prop);
        durations.push(dur);
        timing_fns.push(tf);
        delays.push(del);
        if input.try_parse(cssparser::Parser::expect_comma).is_err() {
            break;
        }
    }

    let values = [
        transition_value(&properties)?,
        crate::time_list_value(&durations),
        crate::display_list_value(&timing_fns),
        crate::time_list_value(&delays),
    ];
    Ok(crate::TRANSITION_MEMBERS
        .into_iter()
        .zip(values)
        .map(|(member, value)| PropertyDeclaration::new(member, value))
        .collect())
}

// Time/timing-function parsing delegated to `TimeAndTiming::try_consume()`,
// shared with `parse_single_animation` in lib.rs.
fn parse_single_transition(
    input: &mut cssparser::Parser<'_, '_>,
) -> Result<(String, f32, TimingFunction, f32), ParseError> {
    let mut property = None;
    let mut tnt = TimeAndTiming::new();

    // Up to 4 components in any order:
    // <property> || <duration> || <timing-function> || <delay>
    for index in 0..4 {
        if index > 0 && at_list_boundary(input) {
            break;
        }
        // Try timing function and time values via shared helper.
        // Reject negative duration per CSS Transitions §2.1.
        if tnt.try_consume(input, true)? {
            continue;
        }
        if property.is_some() {
            return Err(parse_err("transition", "duplicate property"));
        }
        property = Some(transition_property(input)?);
    }
    Ok((
        property.unwrap_or_else(|| "all".into()),
        tnt.duration,
        tnt.timing_function,
        tnt.delay,
    ))
}

// Leave list separators, !important and inline declaration boundaries to the caller.
pub(crate) fn at_list_boundary(input: &mut cssparser::Parser<'_, '_>) -> bool {
    let state = input.state();
    let end = matches!(
        input.next(),
        Err(_)
            | Ok(cssparser::Token::Comma
                | cssparser::Token::Semicolon
                | cssparser::Token::Delim('!'))
    );
    input.reset(&state);
    end
}

#[cfg(test)]
#[path = "parse_tests.rs"]
mod parse_tests;
