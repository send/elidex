//! CSS Animations and Transitions property handler plugin.
//!
//! Implements CSS Transitions Level 1 and CSS Animations Level 1
//! as a `CssPropertyHandler` plugin for the elidex browser engine.
//!
//! # Modules
//!
//! - [`timing`] — Timing functions (`cubic-bezier`, `steps`, named easings)
//! - [`style`] — `AnimStyle` ECS component
//! - [`parse`] — Property parsing and `@keyframes` rules
//! - [`resolve`] — Property value resolution
//! - [`interpolate`] — CSS value interpolation
//! - [`instance`] — Animation/transition instance tracking
//! - [`engine`] — Animation engine (tick, event dispatch)
//! - [`timeline`] — Document timeline
//! - [`detection`] — Transition change detection

/// Entity identifier (mirrors `hecs::Entity` as `u64` bits).
pub type EntityId = u64;

pub mod apply;
pub mod detection;
pub mod engine;
pub mod instance;
pub mod interpolate;
pub mod parse;
pub mod resolve;
pub mod style;
mod time;
pub mod timeline;
pub mod timing;

use elidex_plugin::{
    ComputedStyle, CssPropertyHandler, CssValue, ParseError, PropertyDeclaration, ResolveContext,
};

// ── Limits ──────────────────────────────────────────────────────────────
/// Maximum number of items in a comma-separated CSS list value to prevent
/// unbounded memory growth from malicious or malformed stylesheets.
pub(crate) const MAX_LIST_ITEMS: usize = 1024;

/// Maximum number of component values in a single `animation` shorthand entry.
///
/// The `animation` shorthand has 8 longhands (duration, timing-function, delay,
/// iteration-count, direction, fill-mode, play-state, name), so we try to parse
/// at most 8 components per comma-separated entry.
const MAX_ANIMATION_SHORTHAND_COMPONENTS: usize = 8;

/// Keep the registration names, affected members and expansion order together.
macro_rules! animation_families {
    ($transition:literal => [$($tr:literal),+], $animation:literal => [$($an:literal),+]) => {
        const TRANSITION_MEMBERS: [&str; 4] = [$($tr),+];
        const ANIMATION_MEMBERS: [&str; 8] = [$($an),+];
        const PROPERTY_NAMES: &[&str] = &[$transition, $($tr),+, $animation, $($an),+];
        const LONGHAND_NAMES: &[&str] = &[$($tr),+, $($an),+];
    };
}

animation_families!(
    "transition" => ["transition-property", "transition-duration", "transition-timing-function", "transition-delay"],
    "animation" => ["animation-name", "animation-duration", "animation-timing-function", "animation-delay",
                    "animation-iteration-count", "animation-direction", "animation-fill-mode", "animation-play-state"]
);

/// CSS animation/transition property handler.
#[derive(Clone)]
pub struct AnimHandler;

impl AnimHandler {
    /// Register this handler in a CSS property registry.
    pub fn register(registry: &mut elidex_plugin::CssPropertyRegistry) {
        elidex_plugin::register_css_handler(registry, Self);
    }
}

impl CssPropertyHandler for AnimHandler {
    fn property_names(&self) -> &[&str] {
        PROPERTY_NAMES
    }

    fn declaration_members<'a>(&'a self, property: &'a str) -> Vec<&'a str> {
        match property {
            "transition" => TRANSITION_MEMBERS.to_vec(),
            "animation" => ANIMATION_MEMBERS.to_vec(),
            _ => vec![property],
        }
    }

    fn parse(
        &self,
        name: &str,
        input: &mut cssparser::Parser<'_, '_>,
    ) -> Result<Vec<PropertyDeclaration>, ParseError> {
        match name {
            "transition" => parse::parse_transition_shorthand(input),
            "transition-property" => parse::parse_transition_property(input),
            "transition-duration"
            | "transition-delay"
            | "animation-duration"
            | "animation-delay" => parse::parse_time_list(name, input),
            "transition-timing-function" | "animation-timing-function" => {
                parse::parse_timing_function_list(name, input)
            }
            "animation-name" => parse::parse_animation_name(input),
            "animation-iteration-count" => parse::parse_iteration_count(input),
            "animation-direction" => parse::parse_animation_direction(input),
            "animation-fill-mode" => parse::parse_animation_fill_mode(input),
            "animation-play-state" => parse::parse_animation_play_state(input),
            "animation" => parse_animation_shorthand(input),
            _ => Ok(vec![]),
        }
    }

    fn resolve(
        &self,
        _name: &str,
        _value: &CssValue,
        _ctx: &ResolveContext,
        _style: &mut ComputedStyle,
    ) {
        // Animation/transition properties are resolved into AnimStyle ECS
        // component, not into ComputedStyle. The actual resolution happens
        // in the style walk phase via resolve::resolve_anim_property().
        // This is intentionally a no-op on ComputedStyle.
    }

    fn initial_value(&self, name: &str) -> CssValue {
        match name {
            "transition-property" => CssValue::RawTokens("all".into()),
            "transition-duration"
            | "transition-delay"
            | "animation-duration"
            | "animation-delay" => CssValue::Time(0.0),
            "transition-timing-function" | "animation-timing-function" => {
                CssValue::RawTokens("ease".into())
            }
            "animation-name" | "animation-fill-mode" => CssValue::Keyword("none".into()),
            "animation-iteration-count" => CssValue::Number(1.0),
            "animation-direction" => CssValue::Keyword("normal".into()),
            "animation-play-state" => CssValue::Keyword("running".into()),
            _ => CssValue::Initial,
        }
    }

    fn is_inherited(&self, _name: &str) -> bool {
        // No animation/transition properties are inherited.
        false
    }

    fn affects_layout(&self, _name: &str) -> bool {
        // Animation properties don't directly affect layout; the animated
        // property values do, but those are handled by their own handlers.
        false
    }

    fn get_computed(&self, name: &str, _style: &ComputedStyle) -> CssValue {
        // AnimStyle is stored as a separate ECS component, not on ComputedStyle.
        // Return the initial value as a fallback.
        self.initial_value(name)
    }
}

/// Parsed components of a single animation from the `animation` shorthand.
///
/// Also used as the parameter type for [`instance::AnimationInstance::new`]
/// to avoid a 9-parameter constructor.
#[derive(Clone, Debug, PartialEq)]
pub struct SingleAnimationSpec<N = String> {
    /// Parsed entries may have no name. Running instances always have one.
    pub name: N,
    pub duration: f32,
    pub timing_function: timing::TimingFunction,
    pub delay: f32,
    pub iteration_count: style::IterationCount,
    pub direction: style::AnimationDirection,
    pub fill_mode: style::AnimationFillMode,
    pub play_state: style::PlayState,
}

/// Parse the `animation` shorthand.
///
/// Syntax: `<duration> || <timing-function> || <delay> || <iteration-count> ||
///          <direction> || <fill-mode> || <play-state> || <name>`
fn parse_animation_shorthand(
    input: &mut cssparser::Parser<'_, '_>,
) -> Result<Vec<PropertyDeclaration>, ParseError> {
    let specs = parse::parse_comma_list(input, parse_single_animation)?;
    Ok(ANIMATION_MEMBERS
        .into_iter()
        .zip(extract_animation_lists(&specs))
        .map(|(member, value)| PropertyDeclaration::new(member, value))
        .collect())
}

/// Build a `CssValue` from a list of items (single → unwrapped, multiple → `List`).
fn list_value<T>(items: &[T], f: impl Fn(&T) -> CssValue) -> CssValue {
    let v: Vec<CssValue> = items.iter().map(f).collect();
    if v.len() == 1 {
        v.into_iter().next().expect("len == 1")
    } else {
        CssValue::List(v)
    }
}

/// Build a `CssValue` from a time list (single → `Time`, multiple → `List`).
pub(crate) fn time_list_value(times: &[f32]) -> CssValue {
    list_value(times, |t| CssValue::Time(*t))
}

/// Serialize a list of `Display` values as a comma-separated verbatim
/// `CssValue::RawTokens` (NOT `CssValue::String`, which `to_css_string`
/// quotes — these are identifier/keyword lists, not CSS strings).
pub(crate) fn display_list_value<T: std::fmt::Display>(items: &[T]) -> CssValue {
    CssValue::RawTokens(
        items
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join(", "),
    )
}

/// CSSOM §2.1: serialize each identifier before inserting list separators.
fn identifier_list_value<'a>(names: impl Iterator<Item = &'a str>) -> CssValue {
    let mut result = String::new();
    for (i, name) in names.enumerate() {
        if i > 0 {
            result.push_str(", ");
        }
        cssparser::serialize_identifier(name, &mut result)
            .expect("writing to a String is infallible");
    }
    CssValue::RawTokens(result)
}

/// CSS Animations 1 §3: use an identifier unless it would become a reserved word.
fn animation_names_value<'a>(names: impl Iterator<Item = Option<&'a str>>) -> CssValue {
    let mut result = String::new();
    for (index, name) in names.enumerate() {
        if index != 0 {
            result.push_str(", ");
        }
        match name {
            None => result.push_str("none"),
            Some(id)
                if id.eq_ignore_ascii_case("none")
                    || elidex_plugin::is_excluded_custom_ident(id) =>
            {
                cssparser::serialize_string(id, &mut result)
                    .expect("writing to a String is infallible");
            }
            Some(id) => cssparser::serialize_identifier(id, &mut result)
                .expect("writing to a String is infallible"),
        }
    }
    CssValue::RawTokens(result)
}

/// Extract the 8 animation longhand values from parsed shorthand specs.
fn extract_animation_lists(specs: &[SingleAnimationSpec<Option<String>>]) -> [CssValue; 8] {
    [
        animation_names_value(specs.iter().map(|s| s.name.as_deref())),
        time_list_value(&specs.iter().map(|s| s.duration).collect::<Vec<_>>()),
        display_list_value(
            &specs
                .iter()
                .map(|s| s.timing_function.clone())
                .collect::<Vec<_>>(),
        ),
        time_list_value(&specs.iter().map(|s| s.delay).collect::<Vec<_>>()),
        display_list_value(&specs.iter().map(|s| s.iteration_count).collect::<Vec<_>>()),
        display_list_value(&specs.iter().map(|s| s.direction).collect::<Vec<_>>()),
        display_list_value(&specs.iter().map(|s| s.fill_mode).collect::<Vec<_>>()),
        display_list_value(&specs.iter().map(|s| s.play_state).collect::<Vec<_>>()),
    ]
}

// CSS Animations 1 §4.9: other unset components take precedence over a name.
fn parse_single_animation(
    input: &mut cssparser::Parser<'_, '_>,
) -> Result<SingleAnimationSpec<Option<String>>, ParseError> {
    let mut name = None;
    let mut tnt = parse::TimeAndTiming::new();
    let mut iteration_count = None;
    let mut direction = None;
    let mut fill_mode = None;
    let mut play_state = None;
    for index in 0..MAX_ANIMATION_SHORTHAND_COMPONENTS {
        if index > 0 && parse::at_list_boundary(input) {
            break;
        }
        if iteration_count.is_none() {
            if let Ok(n) = input.try_parse(cssparser::Parser::expect_number) {
                if n < 0.0 || !n.is_finite() {
                    return Err(parse::parse_err("animation", "invalid iteration count"));
                }
                iteration_count = Some(style::IterationCount::Number(n));
                continue;
            }
        }
        if tnt.try_consume(input, true)? {
            continue;
        }
        let state = input.state();
        if let Ok(id) = input.expect_ident() {
            if iteration_count.is_none() && id.eq_ignore_ascii_case("infinite") {
                iteration_count = Some(style::IterationCount::Infinite);
                continue;
            }
            if direction.is_none() {
                direction = style::AnimationDirection::from_keyword(id);
                if direction.is_some() {
                    continue;
                }
            }
            if fill_mode.is_none() {
                fill_mode = style::AnimationFillMode::from_keyword(id);
                if fill_mode.is_some() {
                    continue;
                }
            }
            if play_state.is_none() {
                play_state = style::PlayState::from_keyword(id);
                if play_state.is_some() {
                    continue;
                }
            }
        }
        input.reset(&state);
        if name.is_some() {
            return Err(parse::parse_err("animation", "duplicate name"));
        }
        name = Some(parse::animation_name(input)?);
    }
    Ok(SingleAnimationSpec {
        name: name.flatten(),
        duration: tnt.duration,
        timing_function: tnt.timing_function,
        delay: tnt.delay,
        iteration_count: iteration_count.unwrap_or_default(),
        direction: direction.unwrap_or_default(),
        fill_mode: fill_mode.unwrap_or_default(),
        play_state: play_state.unwrap_or_default(),
    })
}

const _: () = {
    fn component<T: hecs::Component>() {}
    let _ = component::<engine::ActiveAnimations>;
    let _ = component::<timeline::DocumentTimeline>;
};

#[cfg(test)]
mod tests {
    use super::*;
    use elidex_plugin::CssPropertyHandler;

    #[test]
    fn identifier_list_storage_retokenizes_as_individual_identifiers() {
        for (property, input, member) in [
            ("animation-name", r"a\(, b\,c", "animation-name"),
            ("animation", r"1s a\(, 2s b\,c", "animation-name"),
            ("transition-property", r"a\(, b\,c", "transition-property"),
            ("transition", r"a\( 1s, b\,c 2s", "transition-property"),
        ] {
            let mut source = cssparser::ParserInput::new(input);
            let declarations = AnimHandler
                .parse(property, &mut cssparser::Parser::new(&mut source))
                .unwrap();
            let value = &declarations
                .iter()
                .find(|d| d.property == member)
                .unwrap()
                .value;
            let CssValue::RawTokens(raw) = value else {
                panic!("expected raw list in {member}")
            };
            let mut stored = cssparser::ParserInput::new(raw);
            let mut stored = cssparser::Parser::new(&mut stored);
            stored.expect_ident_matching("a(").unwrap();
            stored.expect_comma().unwrap();
            stored.expect_ident_matching("b,c").unwrap();
            stored.expect_exhausted().unwrap();
        }
    }

    #[test]
    fn handler_property_names() {
        let handler = AnimHandler;
        let names = handler.property_names();
        assert!(names.contains(&"transition"));
        assert!(names.contains(&"animation"));
        assert!(names.contains(&"transition-property"));
        assert!(names.contains(&"animation-name"));
        assert_eq!(names.len(), 14);
    }

    #[test]
    fn handler_parse_transition_duration() {
        let handler = AnimHandler;
        let mut pi = cssparser::ParserInput::new("0.3s");
        let mut parser = cssparser::Parser::new(&mut pi);
        let decls = handler.parse("transition-duration", &mut parser).unwrap();
        assert_eq!(decls.len(), 1);
        assert_eq!(decls[0].property, "transition-duration");
        assert_eq!(decls[0].value, CssValue::Time(0.3));
    }

    #[test]
    fn handler_parse_animation_name() {
        let handler = AnimHandler;
        let mut pi = cssparser::ParserInput::new("fadeIn");
        let mut parser = cssparser::Parser::new(&mut pi);
        let decls = handler.parse("animation-name", &mut parser).unwrap();
        assert_eq!(decls[0].value, CssValue::RawTokens("fadeIn".into()));
    }

    #[test]
    fn handler_initial_values() {
        let handler = AnimHandler;
        assert_eq!(
            handler.initial_value("transition-duration"),
            CssValue::Time(0.0)
        );
        assert_eq!(
            handler.initial_value("animation-name"),
            CssValue::Keyword("none".into())
        );
        assert_eq!(
            handler.initial_value("animation-iteration-count"),
            CssValue::Number(1.0)
        );
    }

    #[test]
    fn handler_not_inherited() {
        let handler = AnimHandler;
        for name in handler.property_names() {
            assert!(
                !handler.is_inherited(name),
                "{name} should not be inherited"
            );
        }
    }

    #[test]
    fn handler_not_affects_layout() {
        let handler = AnimHandler;
        for name in handler.property_names() {
            assert!(!handler.affects_layout(name));
        }
    }

    #[test]
    fn handler_register() {
        let mut registry = elidex_plugin::CssPropertyRegistry::new();
        AnimHandler::register(&mut registry);
        assert!(registry.resolve("transition-duration").is_some());
        assert!(registry.resolve("animation-name").is_some());
    }

    #[test]
    fn parse_transition_shorthand_basic() {
        let handler = AnimHandler;
        let mut pi = cssparser::ParserInput::new("opacity 0.3s ease");
        let mut parser = cssparser::Parser::new(&mut pi);
        let decls = handler.parse("transition", &mut parser).unwrap();
        assert_eq!(decls.len(), 4);
        assert_eq!(decls[0].property, "transition-property");
        assert_eq!(decls[1].property, "transition-duration");
        assert_eq!(decls[2].property, "transition-timing-function");
        assert_eq!(decls[3].property, "transition-delay");
    }

    #[test]
    fn parse_animation_shorthand_basic() {
        let handler = AnimHandler;
        let mut pi = cssparser::ParserInput::new("fadeIn 1s ease-in 0.5s infinite alternate");
        let mut parser = cssparser::Parser::new(&mut pi);
        let decls = handler.parse("animation", &mut parser).unwrap();
        assert_eq!(decls.len(), 8); // 8 longhands
                                    // animation-name is case-sensitive (CSS Animations Level 1 §3.1)
        assert_eq!(decls[0].property, "animation-name");
        assert_eq!(decls[0].value, CssValue::RawTokens("fadeIn".into()));
        // animation-duration
        assert_eq!(decls[1].property, "animation-duration");
        assert_eq!(decls[1].value, CssValue::Time(1.0));
    }

    #[test]
    fn parse_animation_shorthand_multiple() {
        let handler = AnimHandler;
        let mut pi = cssparser::ParserInput::new("fadeIn 1s, slideUp 0.5s");
        let mut parser = cssparser::Parser::new(&mut pi);
        let decls = handler.parse("animation", &mut parser).unwrap();
        // animation-name is case-sensitive; original casing must be preserved
        assert_eq!(
            decls[0].value,
            CssValue::RawTokens("fadeIn, slideUp".into())
        );
    }
}
