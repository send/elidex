//! CSS Grid 2 §§7.2.2–3. Line names are boundaries, not tracks.
use super::{parse_track_size, resolve_track_size};
use crate::{
    AutoRepeatMode, AutoRepeatTracks, CssValue, GridTrackList, LengthUnit, ParseError,
    ResolveContext, TrackSection,
};
use cssparser::Parser;

/// Parse `[line-names]` bracket block: `[ident1 ident2 ...]`.
#[allow(clippy::result_unit_err)] // cssparser backtracking
pub fn parse_line_names(input: &mut Parser) -> Result<Vec<String>, ()> {
    input.expect_square_bracket_block().map_err(|_| ())?;
    input
        .parse_nested_block(
            |block| -> Result<Vec<String>, cssparser::ParseError<'_, ()>> {
                let mut names = Vec::new();
                while let Ok(ident) =
                    block.try_parse(|b| b.expect_ident().map(std::string::ToString::to_string))
                {
                    if is_forbidden_grid_ident(&ident) {
                        return Err(block.new_custom_error(()));
                    }
                    names.push(ident);
                }
                Ok(names)
            },
        )
        .map_err(|_: cssparser::ParseError<'_, ()>| ())
}

/// Merge names meeting at a repeat or template-area boundary.
pub fn push_names(values: &mut Vec<CssValue>, names: Vec<String>) {
    if names.is_empty() {
        return;
    }
    if let Some(CssValue::GridLineNames(previous)) = values.last_mut() {
        previous.extend(names);
    } else {
        values.push(CssValue::GridLineNames(names));
    }
}

/// Parse a track list up to its enclosing grammar's separator.
pub fn parse_template_tracks(input: &mut Parser) -> Result<CssValue, ParseError> {
    let mut items = Vec::new();
    let mut auto = false;
    loop {
        if let Ok(names) = input.try_parse(parse_line_names) {
            push_names(&mut items, names);
        }
        if let Ok(track) = input.try_parse(parse_track_size) {
            items.push(track);
        } else if let Ok((count, pattern)) = input.try_parse(parse_repeat) {
            match count {
                RepeatCount::Fixed(n) => {
                    for _ in 0..n {
                        for item in &pattern {
                            if let CssValue::GridLineNames(names) = item {
                                push_names(&mut items, names.clone());
                            } else {
                                items.push(item.clone());
                            }
                        }
                    }
                }
                RepeatCount::Auto(mode) => {
                    if auto {
                        return Err(ParseError::simple("multiple automatic repeats"));
                    }
                    auto = true;
                    items.push(CssValue::GridAutoRepeat { mode, pattern });
                }
            }
        } else {
            break;
        }
    }
    if items
        .iter()
        .all(|item| matches!(item, CssValue::GridLineNames(_)))
    {
        return Err(ParseError::simple("missing track size"));
    }
    if auto && !items.iter().all(fixed_or_line_or_repeat) {
        return Err(ParseError::simple("automatic repeat needs fixed tracks"));
    }
    Ok(CssValue::SpaceList(items))
}

fn fixed_or_line_or_repeat(value: &CssValue) -> bool {
    matches!(
        value,
        CssValue::GridLineNames(_) | CssValue::GridAutoRepeat { .. }
    ) || is_fixed_track_value(value)
}

enum RepeatCount {
    Fixed(usize),
    Auto(AutoRepeatMode),
}

fn parse_repeat(input: &mut Parser) -> Result<(RepeatCount, Vec<CssValue>), ()> {
    input.expect_function_matching("repeat").map_err(|_| ())?;
    input
        .parse_nested_block(|args| {
            let count = if let Ok(n) = args.try_parse(Parser::expect_integer) {
                if n <= 0 {
                    return Err(args.new_custom_error(()));
                }
                RepeatCount::Fixed(usize::try_from(n).map_err(|_| args.new_custom_error(()))?)
            } else if args
                .try_parse(|p| p.expect_ident_matching("auto-fill"))
                .is_ok()
            {
                RepeatCount::Auto(AutoRepeatMode::AutoFill)
            } else {
                args.expect_ident_matching("auto-fit")?;
                RepeatCount::Auto(AutoRepeatMode::AutoFit)
            };
            args.expect_comma()?;
            let mut pattern = Vec::new();
            loop {
                if let Ok(names) = args.try_parse(parse_line_names) {
                    push_names(&mut pattern, names);
                }
                if args.is_exhausted() {
                    break;
                }
                let track = parse_track_size(args).map_err(|()| args.new_custom_error(()))?;
                if matches!(count, RepeatCount::Auto(_)) && !is_fixed_track_value(&track) {
                    return Err(args.new_custom_error(()));
                }
                pattern.push(track);
            }
            let tracks = pattern
                .iter()
                .filter(|v| !matches!(v, CssValue::GridLineNames(_)))
                .count();
            if tracks == 0 {
                return Err(args.new_custom_error(()));
            }
            // Bound the expansion in tracks, including multi-track patterns.
            let count = match count {
                RepeatCount::Fixed(n) => RepeatCount::Fixed(n.min((10_000 / tracks).max(1))),
                RepeatCount::Auto(mode) => RepeatCount::Auto(mode),
            };
            Ok((count, pattern))
        })
        .map_err(|_: cssparser::ParseError<'_, ()>| ())
}

/// Check whether a parsed track-size `CssValue` is a `<fixed-size>` per
/// CSS Grid §7.2.3.2. Valid forms:
///   - `<fixed-breadth>` (length or percentage, not `fr`)
///   - `minmax(<fixed-breadth>, <track-breadth>)` — any max OK if min is fixed
///   - `minmax(<inflexible-breadth>, <fixed-breadth>)` — any non-fr min OK if max is fixed
fn is_fixed_track_value(v: &CssValue) -> bool {
    match v {
        _ if is_fixed_breadth_value(v) => true,
        CssValue::GridMinMax(pair) => {
            is_fixed_breadth_value(&pair[0])
                || (is_inflexible_breadth_value(&pair[0]) && is_fixed_breadth_value(&pair[1]))
        }
        _ => false,
    }
}

/// Check whether a track-breadth `CssValue` is a fixed (definite) size.
/// `fr` units are not fixed.
fn is_fixed_breadth_value(v: &CssValue) -> bool {
    match v {
        CssValue::Calc(_) | CssValue::Percentage(_) => true,
        CssValue::Length(_, unit) => *unit != LengthUnit::Fr,
        _ => false,
    }
}

/// Check whether a track-breadth is inflexible (anything except `fr`).
fn is_inflexible_breadth_value(v: &CssValue) -> bool {
    !matches!(v, CssValue::Length(_, unit) if *unit == LengthUnit::Fr)
}

/// Grid line identifiers (CSS Grid 2 §§7.2.2, 8.3). Named cells inside
/// template strings use ident code points instead (§7.3).
pub fn is_forbidden_grid_ident(s: &str) -> bool {
    s.eq_ignore_ascii_case("auto") || s.eq_ignore_ascii_case("span")
        // Keep the current whole-value fallback until #11-css-wide-revert-keyword.
        || (crate::is_excluded_custom_ident(s) && !s.eq_ignore_ascii_case("revert-rule"))
}

/// Resolve a list once for the style cascade and the registered handler.
#[must_use]
pub fn resolve_track_list(value: &CssValue, ctx: &ResolveContext) -> GridTrackList {
    let items = match value {
        CssValue::Keyword(k) if k == "none" => return GridTrackList::default(),
        CssValue::List(items)
            if items.first().and_then(CssValue::as_keyword) == Some("subgrid") =>
        {
            let line_names = items[1..]
                .iter()
                .map(|v| match v {
                    CssValue::List(names) => names
                        .iter()
                        .filter_map(CssValue::as_keyword)
                        .map(String::from)
                        .collect(),
                    _ => vec![],
                })
                .collect();
            return GridTrackList::Subgrid { line_names };
        }
        CssValue::List(items) | CssValue::SpaceList(items) => items.as_slice(),
        other => std::slice::from_ref(other),
    };
    for (index, item) in items.iter().enumerate() {
        if let CssValue::GridAutoRepeat { mode, pattern } = item {
            return GridTrackList::AutoRepeat(Box::new(AutoRepeatTracks {
                mode: *mode,
                before: section(&items[..index], ctx),
                pattern: section(pattern, ctx),
                after: section(&items[index + 1..], ctx),
            }));
        }
    }
    GridTrackList::Explicit(section(items, ctx))
}

fn section(items: &[CssValue], ctx: &ResolveContext) -> TrackSection {
    let mut result = TrackSection::default();
    for value in items {
        if let CssValue::GridLineNames(names) = value {
            result
                .line_names
                .resize_with(result.tracks.len() + 1, Vec::new);
            result.line_names[result.tracks.len()].extend_from_slice(names);
        } else {
            result.tracks.push(resolve_track_size(value, ctx));
        }
    }
    if !items.is_empty() {
        result
            .line_names
            .resize_with(result.tracks.len() + 1, Vec::new);
    }
    result
}

#[cfg(test)]
mod keyword_tests {
    #[test]
    fn grid_exclusions_keep_the_current_revert_rule_fallback() {
        for word in [
            "AUTO",
            "SpAn",
            "default",
            "inherit",
            "initial",
            "unset",
            "ReVeRt",
            "revert-layer",
        ] {
            assert!(super::is_forbidden_grid_ident(word));
        }
        assert!(!super::is_forbidden_grid_ident("Revert-Rule"));
    }
}
