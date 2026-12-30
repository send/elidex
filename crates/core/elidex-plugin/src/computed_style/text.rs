//! Text-related keyword enums and types.

use crate::CssValue;
use std::fmt;

/// CSS Text 3 §8.1. Inherit the computed length-percentage, not the
/// displacement of the parent line. Percentages use the block container's
/// content-box inline size and resolve to zero for intrinsic contributions.
#[derive(Clone, Debug, PartialEq)]
pub struct TextIndent {
    pub amount: super::Dimension,
    pub each_line: bool,
    pub hanging: bool,
}

impl Default for TextIndent {
    fn default() -> Self {
        Self {
            amount: super::Dimension::ZERO,
            each_line: false,
            hanging: false,
        }
    }
}

impl TextIndent {
    /// CSS Text 3 §8.1: one length-percentage and two optional flags in
    /// any order. Leave the declaration boundary and !important to the caller.
    pub fn parse(input: &mut cssparser::Parser<'_, '_>) -> Result<CssValue, crate::ParseError> {
        let mut amount = None;
        let mut hanging = false;
        let mut each_line = false;
        for _ in 0..3 {
            if !hanging
                && input
                    .try_parse(|i| i.expect_ident_matching("hanging"))
                    .is_ok()
            {
                hanging = true;
            } else if !each_line
                && input
                    .try_parse(|i| i.expect_ident_matching("each-line"))
                    .is_ok()
            {
                each_line = true;
            } else if amount.is_none() {
                amount = Some(
                    crate::css_resolve::strict::parse_length_or_percentage(input).map_err(
                        |()| crate::ParseError::simple("expected text-indent length or percentage"),
                    )?,
                );
            } else {
                break;
            }
        }
        Ok(Self::canonical(
            amount.ok_or_else(|| crate::ParseError::simple("missing text-indent amount"))?,
            hanging,
            each_line,
        ))
    }

    fn canonical(amount: CssValue, hanging: bool, each_line: bool) -> CssValue {
        if !hanging && !each_line {
            return amount;
        }
        let mut values = vec![amount];
        if hanging {
            values.push(CssValue::Keyword("hanging".into()));
        }
        if each_line {
            values.push(CssValue::Keyword("each-line".into()));
        }
        CssValue::SpaceList(values)
    }

    /// Compute lengths in the declaring element's context. Preserve percentages.
    #[must_use]
    pub fn resolve(value: &CssValue, ctx: &crate::ResolveContext) -> Self {
        let (amount, flags) = match value {
            CssValue::SpaceList(values) => {
                let Some(parts) = values.split_first() else {
                    return Self::default();
                };
                parts
            }
            other => (other, &[][..]),
        };
        let amount = crate::css_resolve::resolve_dimension(amount, ctx);
        if amount == super::Dimension::Auto {
            return Self::default();
        }
        let has = |flag: &str| {
            flags
                .iter()
                .any(|v| matches!(v,CssValue::Keyword(k) if k == flag))
        };
        Self {
            amount,
            hanging: has("hanging"),
            each_line: has("each-line"),
        }
    }

    /// CSS Text 3 §8.1 canonical order, shared with the specified value.
    #[must_use]
    pub fn to_css_value(&self) -> CssValue {
        Self::canonical(self.amount.to_css_value(), self.hanging, self.each_line)
    }
}

keyword_enum! {
    /// The CSS `text-align` property (CSS Text Level 3 §6.1).
    ///
    /// Per spec, initial value is `start` (direction-dependent).
    TextAlign {
        Start => "start",
        End => "end",
        Left => "left",
        Center => "center",
        Right => "right",
        Justify => "justify",
    }
}

impl TextAlign {
    /// CSS Text 3 §6.1. Only the document element has no parent style here.
    pub fn from_specified(keyword: &str, parent: Option<&crate::ComputedStyle>) -> Option<Self> {
        if keyword.eq_ignore_ascii_case("match-parent") {
            Some(parent.map_or(Self::Start, |p| p.text_align.resolve_direction(p.direction)))
        } else {
            Self::from_keyword(keyword)
        }
    }

    /// Resolve start/end in the inline base direction. In vertical writing
    /// left/right denote the corresponding line-relative edges.
    #[must_use]
    pub fn resolve_direction(self, direction: crate::Direction) -> Self {
        use crate::Direction::{Ltr, Rtl};
        match (self, direction) {
            (Self::Start, Ltr) | (Self::End, Rtl) => Self::Left,
            (Self::Start, Rtl) | (Self::End, Ltr) => Self::Right,
            _ => self,
        }
    }
}

keyword_enum! {
    /// The CSS `text-transform` property.
    TextTransform {
        None => "none",
        Uppercase => "uppercase",
        Lowercase => "lowercase",
        Capitalize => "capitalize",
    }
}

keyword_enum! {
    /// The CSS `white-space` property.
    WhiteSpace {
        Normal => "normal",
        Pre => "pre",
        NoWrap => "nowrap",
        PreWrap => "pre-wrap",
        PreLine => "pre-line",
    }
}

keyword_enum! {
    /// Marker placement (CSS Lists 3 §3.5).
    ListStylePosition {
        Outside => "outside",
        Inside => "inside",
    }
}

keyword_enum! {
    /// The CSS `list-style-type` property.
    ListStyleType {
        Disc => "disc",
        Circle => "circle",
        Square => "square",
        Decimal => "decimal",
        DecimalLeadingZero => "decimal-leading-zero",
        LowerRoman => "lower-roman",
        UpperRoman => "upper-roman",
        LowerAlpha => "lower-alpha",
        UpperAlpha => "upper-alpha",
        LowerLatin => "lower-latin",
        UpperLatin => "upper-latin",
        None => "none",
    }
}

keyword_enum! {
    /// The CSS `font-style` property.
    FontStyle {
        Normal => "normal",
        Italic => "italic",
        Oblique => "oblique",
    }
}

/// The CSS `text-decoration-line` property.
///
/// Not inherited. Multiple values possible (e.g. `underline overline line-through`).
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
#[allow(clippy::struct_excessive_bools)] // Each line keyword can be set independently.
pub struct TextDecorationLine {
    /// Whether `underline` is set.
    pub underline: bool,
    /// Whether `overline` is set.
    pub overline: bool,
    /// Whether `line-through` is set.
    pub line_through: bool,
    /// CSS Text Decoration 3 §2.1 permits retaining blink without painting it.
    pub blink: bool,
}

impl TextDecorationLine {
    fn flag(&mut self, name: &str) -> Option<&mut bool> {
        match name {
            "underline" => Some(&mut self.underline),
            "overline" => Some(&mut self.overline),
            "line-through" => Some(&mut self.line_through),
            "blink" => Some(&mut self.blink),
            _ => None,
        }
    }

    /// CSS Text Decoration 3 §2.1. Consume one line component, leaving
    /// adjacent style and color components for the shorthand.
    #[allow(clippy::result_unit_err)] // Same signature as the other CSS value parsers.
    pub fn parse(input: &mut cssparser::Parser<'_, '_>) -> Result<CssValue, ()> {
        let mut lines = Self::default();
        let mut none = false;
        loop {
            let start = input.state();
            let Ok(ident) = input.try_parse(cssparser::Parser::expect_ident_cloned) else {
                break;
            };
            if ident.eq_ignore_ascii_case("none") {
                if none || lines != Self::default() {
                    return Err(());
                }
                none = true;
                continue;
            }
            let Some(flag) = lines.flag(&ident.to_ascii_lowercase()) else {
                input.reset(&start);
                break;
            };
            if none || *flag {
                return Err(());
            }
            *flag = true;
        }
        if !none && lines == Self::default() {
            return Err(());
        }
        Ok(lines.to_css_value())
    }

    /// Resolve a single keyword or list after CSS-wide defaulting.
    #[must_use]
    pub fn from_css_value(value: &CssValue) -> Self {
        let items = match value {
            CssValue::SpaceList(items) => items.as_slice(),
            _ => std::slice::from_ref(value),
        };
        let mut lines = Self::default();
        for item in items {
            if let CssValue::Keyword(name) = item {
                if let Some(flag) = lines.flag(name) {
                    *flag = true;
                }
            }
        }
        lines
    }

    fn keywords(self) -> impl Iterator<Item = &'static str> {
        [
            (self.underline, "underline"),
            (self.overline, "overline"),
            (self.line_through, "line-through"),
            (self.blink, "blink"),
        ]
        .into_iter()
        .filter_map(|(set, name)| set.then_some(name))
    }

    /// Return the specified or computed lines in grammar order.
    #[must_use]
    pub fn to_css_value(self) -> CssValue {
        let mut values = self.keywords().map(|k| CssValue::Keyword(k.into()));
        let Some(first) = values.next() else {
            return CssValue::Keyword("none".into());
        };
        let Some(second) = values.next() else {
            return first;
        };
        CssValue::SpaceList([first, second].into_iter().chain(values).collect())
    }
}

impl fmt::Display for TextDecorationLine {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut names = self.keywords();
        f.write_str(names.next().unwrap_or("none"))?;
        for name in names {
            write!(f, " {name}")?;
        }
        Ok(())
    }
}

keyword_enum! {
    /// The CSS `text-decoration-style` property (CSS Text Decoration 3 §2.2).
    TextDecorationStyle {
        Solid => "solid",
        Double => "double",
        Dotted => "dotted",
        Dashed => "dashed",
        Wavy => "wavy",
    }
}

/// The CSS `line-height` property, preserving keyword/number semantics.
///
/// CSS Variables Level 1 requires `normal` and unitless `<number>` to be
/// inherited as-is and recomputed relative to each element's `font-size`.
/// Storing the resolved px value at computed time would lose this semantic.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum LineHeight {
    /// `line-height: normal` — typically 1.2 × font-size.
    #[default]
    Normal,
    /// Unitless number multiplier (e.g. `line-height: 1.5`).
    Number(f32),
    /// Absolute length in pixels (e.g. `line-height: 24px` or resolved from `%`).
    Px(f32),
}

impl LineHeight {
    /// Resolve to an absolute pixel value given the element's font size.
    #[must_use]
    pub fn resolve_px(self, font_size: f32) -> f32 {
        match self {
            Self::Normal => font_size * 1.2,
            Self::Number(n) => font_size * n,
            Self::Px(px) => px,
        }
    }
}

impl fmt::Display for LineHeight {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Normal => f.write_str("normal"),
            Self::Number(n) => write!(f, "{n}"),
            Self::Px(px) => write!(f, "{px}px"),
        }
    }
}
