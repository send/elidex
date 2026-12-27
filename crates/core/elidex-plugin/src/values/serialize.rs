//! CSSOM serialization of specified values.

use super::{CssValue, TransformFunction};

/// Escape a string's contents per CSSOM "serialize a string" (the
/// caller supplies the surrounding quotes): `"` and `\` get a backslash
/// escape, U+0000 becomes U+FFFD, and other control characters become a
/// hex escape. Without this, a string value containing CSS-significant
/// characters would corrupt the declaration block on re-parse.
#[must_use]
pub fn escape_css_string(s: &str) -> String {
    use std::fmt::Write as _;
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '\0' => out.push('\u{FFFD}'),
            '\u{1}'..='\u{1f}' | '\u{7f}' => {
                let _ = write!(out, "\\{:x} ", ch as u32);
            }
            '"' | '\\' => {
                out.push('\\');
                out.push(ch);
            }
            _ => out.push(ch),
        }
    }
    out
}

// CSSOM §6.7.2. A missing reversed start has no numeric default.
fn serialize_counters<'a>(items: impl Iterator<Item = (&'a str, bool, Option<i32>)>) -> String {
    use std::fmt::Write as _;
    let mut out = String::new();
    for (name, reversed, value) in items {
        if !out.is_empty() {
            out.push(' ');
        }
        if reversed {
            out.push_str("reversed(");
        }
        cssparser::serialize_identifier(name, &mut out).expect("writing to a string");
        if reversed {
            out.push(')');
        }
        if let Some(n) = value {
            write!(out, " {n}").expect("writing to a string");
        }
    }
    if out.is_empty() {
        out.push_str("none");
    }
    out
}

impl CssValue {
    /// Convert this value to its CSS string representation (CSSOM
    /// "serialize a CSS value").
    ///
    /// This is the canonical value→text form backing `InlineStyle`
    /// storage and CSSOM `cssText` round-trips: the serialized text is
    /// written back into the `style` content attribute and re-parsed by
    /// the cascade, so every arm must produce re-parseable CSS. The
    /// match is exhaustive within the defining crate — adding a
    /// `CssValue` variant forces a serializer arm at compile time
    /// rather than silently corrupting the attribute round-trip.
    #[must_use]
    pub fn to_css_string(&self) -> String {
        match self {
            Self::CounterReset(items) => serialize_counters(items.iter().map(|entry| {
                use crate::CounterResetKind;
                match entry.kind {
                    CounterResetKind::Normal(n) => {
                        (entry.name.as_str(), false, (n != 0).then_some(n))
                    }
                    CounterResetKind::Reversed(start) => (entry.name.as_str(), true, start),
                }
            })),
            Self::CounterIncrement(items) => serialize_counters(
                items
                    .iter()
                    .map(|(name, n)| (name.as_str(), false, (*n != 1).then_some(*n))),
            ),
            Self::CounterSet(items) => serialize_counters(
                items
                    .iter()
                    .map(|(name, n)| (name.as_str(), false, (*n != 0).then_some(*n))),
            ),
            Self::Keyword(s) | Self::RawTokens(s) => s.clone(),
            // CSSOM "serialize a string": quoted + escaped. Unquoted
            // output would let CSS-significant characters inside the
            // string (`;`, `:`) shred the declaration block when the
            // serialized text is re-parsed (style-attribute write-back).
            Self::String(s) => format!("\"{}\"", escape_css_string(s)),
            Self::GridMinMax(pair) => format!(
                "minmax({}, {})",
                pair[0].to_css_string(),
                pair[1].to_css_string()
            ),
            Self::GridLineNames(names) => {
                let mut out = String::from("[");
                for (i, name) in names.iter().enumerate() {
                    if i > 0 {
                        out.push(' ');
                    }
                    cssparser::serialize_identifier(name, &mut out).expect("writing to a string");
                }
                out.push(']');
                out
            }
            Self::GridAutoRepeat { mode, pattern } => {
                let keyword = match mode {
                    crate::AutoRepeatMode::AutoFill => "auto-fill",
                    crate::AutoRepeatMode::AutoFit => "auto-fit",
                };
                let sizes = pattern
                    .iter()
                    .map(Self::to_css_string)
                    .collect::<Vec<_>>()
                    .join(" ");
                format!("repeat({keyword}, {sizes})")
            }
            Self::GridFitContent(cap) => format!("fit-content({})", cap.to_css_string()),
            Self::Length(n, unit) => format!("{n}{}", unit.as_str()),
            Self::Color(c) => c.to_string(),
            Self::Integer(n) => n.to_string(),
            Self::Number(n) => format!("{n}"),
            Self::Percentage(n) => format!("{n}%"),
            Self::Auto => "auto".into(),
            Self::Initial => "initial".into(),
            Self::Inherit => "inherit".into(),
            Self::Unset => "unset".into(),
            // KNOWN GAP: `List` does not record its separator, so this
            // comma-join is wrong for space-separated lists (grid track
            // lists, `text-decoration-line`) — those
            // values don't re-parse. Needs separator semantics on the
            // type: slot `#11-cssvalue-list-separator-fidelity`.
            Self::ItemAlignment { safety, position } => format!(
                "{} {position}",
                if *safety == crate::AlignmentSafety::Safe {
                    "safe"
                } else {
                    "unsafe"
                }
            ),
            Self::SpaceList(items) => items
                .iter()
                .map(Self::to_css_string)
                .collect::<Vec<_>>()
                .join(" "),
            Self::List(items) => items
                .iter()
                .map(Self::to_css_string)
                .collect::<Vec<_>>()
                .join(", "),
            Self::Custom(seq) if seq.items().is_empty() => " ".into(),
            Self::Pending(seq) | Self::Custom(seq) => seq.source().to_owned(),
            Self::Calc(expr) => expr.math_css(),
            Self::ComputedLength(value) => value.css_text(),
            Self::Time(secs) => {
                // CSS time values are stored in seconds; serialize to ms if
                // it's a clean millisecond value, otherwise use seconds.
                let ms = secs * 1000.0;
                #[allow(clippy::cast_possible_truncation)]
                if (ms - ms.round()).abs() < f32::EPSILON && ms >= 0.0 {
                    format!("{}ms", ms.round() as i32)
                } else {
                    format!("{secs}s")
                }
            }
            Self::Url(url) => format!("url(\"{}\")", escape_css_string(url)),
            Self::Angle(deg) => format!("{deg}deg"),
            Self::Gradient(g) => g.to_css_string(),
            Self::TransformList(funcs) => funcs
                .iter()
                .map(TransformFunction::to_css_string)
                .collect::<Vec<_>>()
                .join(" "),
        }
    }
}
