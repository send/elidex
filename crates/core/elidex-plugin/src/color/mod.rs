//! CSS color parsing.
//!
//! Supports named colors (CSS Color Level 4, all 148), hex notation
//! (`#RGB`, `#RRGGBB`, `#RGBA`, `#RRGGBBAA`), `rgb()`/`rgba()`,
//! `hsl()`/`hsla()`, `hwb()`, and the `transparent` keyword.
//!
//! Polar-notation components (`hsl()` saturation/lightness, `hwb()`
//! whiteness/blackness) are percentage-only; bare `<number>` components and the
//! `none` keyword are deferred (under `#11-css-color4-extended-syntax`) as one
//! uniform CSS Color 4 extension across the polar functions — added to all at
//! once, not bolted onto a single one. The
//! wider-gamut functions `lab()`/`lch()`/`oklab()`/`oklch()`/`color()` and the
//! context-dependent keywords `currentColor`/`<system-color>` need the CSS
//! Color 4 float pipeline / used-value resolution and are out of scope here
//! (`#11-css-color4-extended-syntax`).

use cssparser::{Parser, ParserInput};

use crate::CssColor;

impl CssColor {
    /// Shortest equivalent CSS Color 4 §6.1 keyword, if one exists.
    #[must_use]
    pub fn shortest_keyword(&self) -> Option<&'static str> {
        NAMED_COLORS
            .iter()
            .filter_map(|(name, color)| (color == self).then_some(*name))
            .min_by_key(|name| name.len())
    }

    /// Parse a complete CSS `<color>` string, rejecting trailing tokens.
    ///
    /// Wraps [`parse_color`] with a whole-string exhaustion check: `"red"`,
    /// `"#ff0000"`, `"rgb(255 0 0)"` parse; `"red junk"` / `"#fff x"` /
    /// `""` return `None`. The engine-independent string entry point used by
    /// `elidex-form`'s `<input type=color>` value sanitization (HTML
    /// §4.10.5.1.14) — co-located with the color grammar so CSS and form
    /// share one parse home.
    #[must_use]
    pub fn parse_str(s: &str) -> Option<CssColor> {
        let mut input = ParserInput::new(s);
        let mut parser = Parser::new(&mut input);
        let color = parse_color(&mut parser).ok()?;
        // Reject leftover tokens (e.g. a second color or stray identifier).
        parser.expect_exhausted().ok()?;
        Some(color)
    }
}

/// All 148 CSS Color Level 4 named colors, sorted for binary search.
static NAMED_COLORS: &[(&str, CssColor)] = &[
    ("aliceblue", CssColor::rgb(240, 248, 255)),
    ("antiquewhite", CssColor::rgb(250, 235, 215)),
    ("aqua", CssColor::rgb(0, 255, 255)),
    ("aquamarine", CssColor::rgb(127, 255, 212)),
    ("azure", CssColor::rgb(240, 255, 255)),
    ("beige", CssColor::rgb(245, 245, 220)),
    ("bisque", CssColor::rgb(255, 228, 196)),
    ("black", CssColor::rgb(0, 0, 0)),
    ("blanchedalmond", CssColor::rgb(255, 235, 205)),
    ("blue", CssColor::rgb(0, 0, 255)),
    ("blueviolet", CssColor::rgb(138, 43, 226)),
    ("brown", CssColor::rgb(165, 42, 42)),
    ("burlywood", CssColor::rgb(222, 184, 135)),
    ("cadetblue", CssColor::rgb(95, 158, 160)),
    ("chartreuse", CssColor::rgb(127, 255, 0)),
    ("chocolate", CssColor::rgb(210, 105, 30)),
    ("coral", CssColor::rgb(255, 127, 80)),
    ("cornflowerblue", CssColor::rgb(100, 149, 237)),
    ("cornsilk", CssColor::rgb(255, 248, 220)),
    ("crimson", CssColor::rgb(220, 20, 60)),
    ("cyan", CssColor::rgb(0, 255, 255)),
    ("darkblue", CssColor::rgb(0, 0, 139)),
    ("darkcyan", CssColor::rgb(0, 139, 139)),
    ("darkgoldenrod", CssColor::rgb(184, 134, 11)),
    ("darkgray", CssColor::rgb(169, 169, 169)),
    ("darkgreen", CssColor::rgb(0, 100, 0)),
    ("darkgrey", CssColor::rgb(169, 169, 169)),
    ("darkkhaki", CssColor::rgb(189, 183, 107)),
    ("darkmagenta", CssColor::rgb(139, 0, 139)),
    ("darkolivegreen", CssColor::rgb(85, 107, 47)),
    ("darkorange", CssColor::rgb(255, 140, 0)),
    ("darkorchid", CssColor::rgb(153, 50, 204)),
    ("darkred", CssColor::rgb(139, 0, 0)),
    ("darksalmon", CssColor::rgb(233, 150, 122)),
    ("darkseagreen", CssColor::rgb(143, 188, 143)),
    ("darkslateblue", CssColor::rgb(72, 61, 139)),
    ("darkslategray", CssColor::rgb(47, 79, 79)),
    ("darkslategrey", CssColor::rgb(47, 79, 79)),
    ("darkturquoise", CssColor::rgb(0, 206, 209)),
    ("darkviolet", CssColor::rgb(148, 0, 211)),
    ("deeppink", CssColor::rgb(255, 20, 147)),
    ("deepskyblue", CssColor::rgb(0, 191, 255)),
    ("dimgray", CssColor::rgb(105, 105, 105)),
    ("dimgrey", CssColor::rgb(105, 105, 105)),
    ("dodgerblue", CssColor::rgb(30, 144, 255)),
    ("firebrick", CssColor::rgb(178, 34, 34)),
    ("floralwhite", CssColor::rgb(255, 250, 240)),
    ("forestgreen", CssColor::rgb(34, 139, 34)),
    ("fuchsia", CssColor::rgb(255, 0, 255)),
    ("gainsboro", CssColor::rgb(220, 220, 220)),
    ("ghostwhite", CssColor::rgb(248, 248, 255)),
    ("gold", CssColor::rgb(255, 215, 0)),
    ("goldenrod", CssColor::rgb(218, 165, 32)),
    ("gray", CssColor::rgb(128, 128, 128)),
    ("green", CssColor::rgb(0, 128, 0)),
    ("greenyellow", CssColor::rgb(173, 255, 47)),
    ("grey", CssColor::rgb(128, 128, 128)),
    ("honeydew", CssColor::rgb(240, 255, 240)),
    ("hotpink", CssColor::rgb(255, 105, 180)),
    ("indianred", CssColor::rgb(205, 92, 92)),
    ("indigo", CssColor::rgb(75, 0, 130)),
    ("ivory", CssColor::rgb(255, 255, 240)),
    ("khaki", CssColor::rgb(240, 230, 140)),
    ("lavender", CssColor::rgb(230, 230, 250)),
    ("lavenderblush", CssColor::rgb(255, 240, 245)),
    ("lawngreen", CssColor::rgb(124, 252, 0)),
    ("lemonchiffon", CssColor::rgb(255, 250, 205)),
    ("lightblue", CssColor::rgb(173, 216, 230)),
    ("lightcoral", CssColor::rgb(240, 128, 128)),
    ("lightcyan", CssColor::rgb(224, 255, 255)),
    ("lightgoldenrodyellow", CssColor::rgb(250, 250, 210)),
    ("lightgray", CssColor::rgb(211, 211, 211)),
    ("lightgreen", CssColor::rgb(144, 238, 144)),
    ("lightgrey", CssColor::rgb(211, 211, 211)),
    ("lightpink", CssColor::rgb(255, 182, 193)),
    ("lightsalmon", CssColor::rgb(255, 160, 122)),
    ("lightseagreen", CssColor::rgb(32, 178, 170)),
    ("lightskyblue", CssColor::rgb(135, 206, 250)),
    ("lightslategray", CssColor::rgb(119, 136, 153)),
    ("lightslategrey", CssColor::rgb(119, 136, 153)),
    ("lightsteelblue", CssColor::rgb(176, 196, 222)),
    ("lightyellow", CssColor::rgb(255, 255, 224)),
    ("lime", CssColor::rgb(0, 255, 0)),
    ("limegreen", CssColor::rgb(50, 205, 50)),
    ("linen", CssColor::rgb(250, 240, 230)),
    ("magenta", CssColor::rgb(255, 0, 255)),
    ("maroon", CssColor::rgb(128, 0, 0)),
    ("mediumaquamarine", CssColor::rgb(102, 205, 170)),
    ("mediumblue", CssColor::rgb(0, 0, 205)),
    ("mediumorchid", CssColor::rgb(186, 85, 211)),
    ("mediumpurple", CssColor::rgb(147, 112, 219)),
    ("mediumseagreen", CssColor::rgb(60, 179, 113)),
    ("mediumslateblue", CssColor::rgb(123, 104, 238)),
    ("mediumspringgreen", CssColor::rgb(0, 250, 154)),
    ("mediumturquoise", CssColor::rgb(72, 209, 204)),
    ("mediumvioletred", CssColor::rgb(199, 21, 133)),
    ("midnightblue", CssColor::rgb(25, 25, 112)),
    ("mintcream", CssColor::rgb(245, 255, 250)),
    ("mistyrose", CssColor::rgb(255, 228, 225)),
    ("moccasin", CssColor::rgb(255, 228, 181)),
    ("navajowhite", CssColor::rgb(255, 222, 173)),
    ("navy", CssColor::rgb(0, 0, 128)),
    ("oldlace", CssColor::rgb(253, 245, 230)),
    ("olive", CssColor::rgb(128, 128, 0)),
    ("olivedrab", CssColor::rgb(107, 142, 35)),
    ("orange", CssColor::rgb(255, 165, 0)),
    ("orangered", CssColor::rgb(255, 69, 0)),
    ("orchid", CssColor::rgb(218, 112, 214)),
    ("palegoldenrod", CssColor::rgb(238, 232, 170)),
    ("palegreen", CssColor::rgb(152, 251, 152)),
    ("paleturquoise", CssColor::rgb(175, 238, 238)),
    ("palevioletred", CssColor::rgb(219, 112, 147)),
    ("papayawhip", CssColor::rgb(255, 239, 213)),
    ("peachpuff", CssColor::rgb(255, 218, 185)),
    ("peru", CssColor::rgb(205, 133, 63)),
    ("pink", CssColor::rgb(255, 192, 203)),
    ("plum", CssColor::rgb(221, 160, 221)),
    ("powderblue", CssColor::rgb(176, 224, 230)),
    ("purple", CssColor::rgb(128, 0, 128)),
    ("rebeccapurple", CssColor::rgb(102, 51, 153)),
    ("red", CssColor::rgb(255, 0, 0)),
    ("rosybrown", CssColor::rgb(188, 143, 143)),
    ("royalblue", CssColor::rgb(65, 105, 225)),
    ("saddlebrown", CssColor::rgb(139, 69, 19)),
    ("salmon", CssColor::rgb(250, 128, 114)),
    ("sandybrown", CssColor::rgb(244, 164, 96)),
    ("seagreen", CssColor::rgb(46, 139, 87)),
    ("seashell", CssColor::rgb(255, 245, 238)),
    ("sienna", CssColor::rgb(160, 82, 45)),
    ("silver", CssColor::rgb(192, 192, 192)),
    ("skyblue", CssColor::rgb(135, 206, 235)),
    ("slateblue", CssColor::rgb(106, 90, 205)),
    ("slategray", CssColor::rgb(112, 128, 144)),
    ("slategrey", CssColor::rgb(112, 128, 144)),
    ("snow", CssColor::rgb(255, 250, 250)),
    ("springgreen", CssColor::rgb(0, 255, 127)),
    ("steelblue", CssColor::rgb(70, 130, 180)),
    ("tan", CssColor::rgb(210, 180, 140)),
    ("teal", CssColor::rgb(0, 128, 128)),
    ("thistle", CssColor::rgb(216, 191, 216)),
    ("tomato", CssColor::rgb(255, 99, 71)),
    ("turquoise", CssColor::rgb(64, 224, 208)),
    ("violet", CssColor::rgb(238, 130, 238)),
    ("wheat", CssColor::rgb(245, 222, 179)),
    ("white", CssColor::rgb(255, 255, 255)),
    ("whitesmoke", CssColor::rgb(245, 245, 245)),
    ("yellow", CssColor::rgb(255, 255, 0)),
    ("yellowgreen", CssColor::rgb(154, 205, 50)),
];

/// Look up an ASCII case-insensitive CSS Color 4 §6.1 named color.
#[must_use]
pub fn named_color(name: &str) -> Option<CssColor> {
    NAMED_COLORS
        .binary_search_by(|(keyword, _)| {
            keyword
                .bytes()
                .cmp(name.bytes().map(|b| b.to_ascii_lowercase()))
        })
        .ok()
        .map(|i| NAMED_COLORS[i].1)
}

/// Parse a CSS color value from a cssparser token stream.
///
/// Supports: named colors, hex (`#RGB`, `#RRGGBB`, `#RGBA`, `#RRGGBBAA`),
/// `rgb()`/`rgba()`, `hsl()`/`hsla()`, `hwb()`, and `transparent`.
#[allow(clippy::result_unit_err)] // cssparser convention: Parser methods return Result<T, ()>.
pub fn parse_color(input: &mut Parser) -> Result<CssColor, ()> {
    let token = input.next().map_err(|_| ())?;
    match token {
        cssparser::Token::Ident(ref name) => {
            if name.eq_ignore_ascii_case("transparent") {
                return Ok(CssColor::TRANSPARENT);
            }
            named_color(name).ok_or(())
        }
        cssparser::Token::IDHash(ref hash) | cssparser::Token::Hash(ref hash) => {
            parse_hex_color(hash.as_ref())
        }
        cssparser::Token::Function(ref name) => {
            let lower = name.to_ascii_lowercase();
            match lower.as_str() {
                "rgb" | "rgba" => input
                    .parse_nested_block(|i| {
                        parse_rgb_function(i).map_err(|()| i.new_custom_error(()))
                    })
                    .map_err(|_: cssparser::ParseError<'_, ()>| ()),
                "hsl" | "hsla" => input
                    .parse_nested_block(|i| {
                        parse_hsl_function(i).map_err(|()| i.new_custom_error(()))
                    })
                    .map_err(|_: cssparser::ParseError<'_, ()>| ()),
                "hwb" => input
                    .parse_nested_block(|i| {
                        parse_hwb_function(i).map_err(|()| i.new_custom_error(()))
                    })
                    .map_err(|_: cssparser::ParseError<'_, ()>| ()),
                _ => Err(()),
            }
        }
        _ => Err(()),
    }
}

/// Parse a hex color string (without the `#` prefix, which cssparser strips).
fn parse_hex_color(hex: &str) -> Result<CssColor, ()> {
    let bytes = hex.as_bytes();
    // Extract RGB components: short form (3/4 digits) expands each nibble,
    // long form (6/8 digits) uses byte pairs.
    let (r, g, b, a) = match bytes.len() {
        3 | 4 => {
            let r = hex_digit(bytes[0])? * 17;
            let g = hex_digit(bytes[1])? * 17;
            let b = hex_digit(bytes[2])? * 17;
            let a = if bytes.len() == 4 {
                hex_digit(bytes[3])? * 17
            } else {
                255
            };
            (r, g, b, a)
        }
        6 | 8 => {
            let r = hex_byte(bytes[0], bytes[1])?;
            let g = hex_byte(bytes[2], bytes[3])?;
            let b = hex_byte(bytes[4], bytes[5])?;
            let a = if bytes.len() == 8 {
                hex_byte(bytes[6], bytes[7])?
            } else {
                255
            };
            (r, g, b, a)
        }
        _ => return Err(()),
    };
    Ok(CssColor::new(r, g, b, a))
}

fn hex_digit(c: u8) -> Result<u8, ()> {
    match c {
        b'0'..=b'9' => Ok(c - b'0'),
        b'a'..=b'f' => Ok(c - b'a' + 10),
        b'A'..=b'F' => Ok(c - b'A' + 10),
        _ => Err(()),
    }
}

fn hex_byte(hi: u8, lo: u8) -> Result<u8, ()> {
    Ok(hex_digit(hi)? * 16 + hex_digit(lo)?)
}

/// Parse the contents of `rgb(r, g, b)` or `rgba(r, g, b, a)`.
///
/// Supports both comma-separated and space-separated syntax (CSS Color Level 4):
/// - `rgb(255, 0, 0)` / `rgba(255, 0, 0, 0.5)` (legacy comma syntax)
/// - `rgb(255 0 0)` / `rgb(255 0 0 / 0.5)` (modern space syntax)
fn parse_rgb_function(input: &mut Parser) -> Result<CssColor, ()> {
    let r = parse_color_component(input)?;

    // Detect separator: comma or space.
    let is_comma = input.try_parse(Parser::expect_comma).is_ok();

    let g = parse_color_component(input)?;
    if is_comma {
        input.expect_comma().map_err(|_| ())?;
    }
    let b = parse_color_component(input)?;

    // Optional alpha.
    let a = if is_comma {
        if input.try_parse(Parser::expect_comma).is_ok() {
            parse_alpha_component(input)?
        } else {
            255
        }
    } else if input
        .try_parse(|i| i.expect_delim('/').map_err(|_| ()))
        .is_ok()
    {
        parse_alpha_component(input)?
    } else {
        255
    };
    Ok(CssColor::new(r, g, b, a))
}

fn parse_component(input: &mut Parser, scale_number: f32) -> Result<u8, ()> {
    let token = input.next().map_err(|_| ())?;
    match *token {
        cssparser::Token::Number { value, .. } => Ok(clamp_u8(value * scale_number)),
        cssparser::Token::Percentage { unit_value, .. } => Ok(clamp_u8(unit_value * 255.0)),
        _ => Err(()),
    }
}

/// Parse a single color component (0–255 integer or percentage).
fn parse_color_component(input: &mut Parser) -> Result<u8, ()> {
    parse_component(input, 1.0)
}

/// Parse an alpha component.
///
/// Per CSS Color Level 4, alpha is a `<number>` in `[0, 1]` or a `<percentage>`.
/// Out-of-range values are clamped.
fn parse_alpha_component(input: &mut Parser) -> Result<u8, ()> {
    parse_component(input, 255.0)
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn clamp_u8(v: f32) -> u8 {
    // Clamping to [0, 255] guarantees the cast is safe.
    v.round().clamp(0.0, 255.0) as u8
}

/// Pure hue → sRGB sextant at full chroma (C = 1), components in `[0, 1]`.
///
/// The hue-only half of the HSL/HWB conversions, factored out so both share one
/// sextant implementation (One-issue-one-way). `hsl_to_rgb` scales this by the
/// chroma `C` and adds the lightness offset `m`; `hwb_to_rgb` mixes it with
/// whiteness/blackness. Non-finite hue is treated as 0 and the value is
/// normalized to `[0, 360)` (CSS Color Level 4 §4.3, the `<hue>` syntax).
#[allow(clippy::many_single_char_names)] // h/x are standard color-model notation.
fn hue_to_rgb01(h: f32) -> (f32, f32, f32) {
    // Guard against infinity/NaN — treat as 0 (CSS Color Level 4 §4.3, the `<hue>` syntax).
    let h = if h.is_finite() { h } else { 0.0 };
    // Normalize hue to [0, 360).
    let h = ((h % 360.0) + 360.0) % 360.0;
    let h_prime = h / 60.0;
    // `x` at C = 1 (the general-chroma `x` is this scaled by C).
    let x = 1.0 - (h_prime % 2.0 - 1.0).abs();
    if h_prime < 1.0 {
        (1.0, x, 0.0)
    } else if h_prime < 2.0 {
        (x, 1.0, 0.0)
    } else if h_prime < 3.0 {
        (0.0, 1.0, x)
    } else if h_prime < 4.0 {
        (0.0, x, 1.0)
    } else if h_prime < 5.0 {
        (x, 0.0, 1.0)
    } else {
        (1.0, 0.0, x)
    }
}

/// Convert HSL to RGB (CSS Color Level 4 algorithm).
///
/// - `h`: hue in degrees (0–360, wraps around)
/// - `s`: saturation (0.0–1.0)
/// - `l`: lightness (0.0–1.0)
#[allow(clippy::many_single_char_names)] // h/s/l are standard HSL color model notation.
fn hsl_to_rgb(h: f32, s: f32, l: f32) -> (u8, u8, u8) {
    let s = s.clamp(0.0, 1.0);
    let l = l.clamp(0.0, 1.0);

    let (r, g, b) = hue_to_rgb01(h);
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let m = l - c / 2.0;
    (
        clamp_u8((r * c + m) * 255.0),
        clamp_u8((g * c + m) * 255.0),
        clamp_u8((b * c + m) * 255.0),
    )
}

/// Convert HWB to sRGB (CSS Color Level 4 §8.1 `hwbToRgb`).
///
/// - `h`: hue in degrees (normalized inside `hue_to_rgb01`)
/// - `w`: whiteness as a raw fraction (normally `[0, 1]`, but out-of-range is
///   valid per §8 — e.g. `150%` → `1.5`)
/// - `blackness`: blackness as a raw fraction (same out-of-range allowance)
///
/// When `w + blackness ≥ 1` the color is achromatic (a shade of grey
/// `w / (w + blackness)` computed from the *raw* ratio, the hue is powerless);
/// otherwise the pure hue is mixed toward white by `w` over the
/// `1 − w − blackness` span. Out-of-gamut results are clamped once by `clamp_u8`.
///
/// A raw `<percentage>` can overflow f32 to ±∞ (e.g. `1e999%`). Left as ∞, the
/// achromatic ratio `∞ / ∞` yields NaN, which `clamp_u8` would render as an
/// erroneous black; instead a non-finite component is replaced with a large
/// finite magnitude (÷4 keeps the `w + blackness` sum finite too) so it
/// saturates to the white/black it implies — matching how CSS clamps ±∞ to the
/// allowed range (CSS Values 4 §10.12) and how the sRGB conversion clamps
/// out-of-gamut results.
#[allow(clippy::many_single_char_names)] // h/w are standard HWB color model notation.
fn hwb_to_rgb(h: f32, w: f32, blackness: f32) -> (u8, u8, u8) {
    let finite = |v: f32| {
        if v.is_finite() {
            v
        } else if v > 0.0 {
            f32::MAX / 4.0
        } else if v < 0.0 {
            -f32::MAX / 4.0
        } else {
            0.0 // NaN
        }
    };
    let w = finite(w);
    let blackness = finite(blackness);

    if w + blackness >= 1.0 {
        // Achromatic: R = G = B = whiteness / (whiteness + blackness).
        let grey = clamp_u8((w / (w + blackness)) * 255.0);
        return (grey, grey, grey);
    }
    let (r, g, b) = hue_to_rgb01(h);
    let span = 1.0 - w - blackness;
    let mix = |channel: f32| clamp_u8((channel * span + w) * 255.0);
    (mix(r), mix(g), mix(b))
}

/// Parse a hue value: `<number>` or `<angle>` (deg/grad/rad/turn).
fn parse_hue(input: &mut Parser) -> Result<f32, ()> {
    let token = input.next().map_err(|_| ())?;
    match *token {
        cssparser::Token::Number { value, .. } => Ok(value),
        cssparser::Token::Dimension {
            value, ref unit, ..
        } => {
            let lower = unit.to_ascii_lowercase();
            match lower.as_str() {
                "deg" => Ok(value),
                "grad" => Ok(value * 360.0 / 400.0),
                "rad" => Ok(value * 180.0 / std::f32::consts::PI),
                "turn" => Ok(value * 360.0),
                _ => Err(()),
            }
        }
        _ => Err(()),
    }
}

/// Parse a `<percentage>` and return its raw unit value (`50%` → `0.5`),
/// **unclamped**.
///
/// Used for `hwb()` whiteness/blackness: CSS Color Level 4 §8 states out-of-range
/// W/B are not invalid, and §8.1 derives the achromatic color from the *original*
/// `W / (W + B)` ratio — so clamping each side to `[0, 1]` first would distort
/// that ratio (`hwb(0 150% 50%)` must be 75% grey, not 67%). Out-of-gamut results
/// are clamped once at the final sRGB conversion (`clamp_u8`), per the spec's
/// `hwbToRgb` reference algorithm.
fn parse_percentage_raw_unit_value(input: &mut Parser) -> Result<f32, ()> {
    let token = input.next().map_err(|_| ())?;
    match *token {
        cssparser::Token::Percentage { unit_value, .. } => Ok(unit_value),
        _ => Err(()),
    }
}

/// Parse a percentage value, clamp to 0.0–1.0, and return.
///
/// CSS Color Level 4 §4.2.4: saturation and lightness are clamped to [0%, 100%].
fn parse_percentage_unit_value(input: &mut Parser) -> Result<f32, ()> {
    parse_percentage_raw_unit_value(input).map(|v| v.clamp(0.0, 1.0))
}

/// Parse the contents of `hsl(h, s%, l%)` or `hsla(h, s%, l%, a)`.
///
/// Supports both comma-separated and space-separated syntax (CSS Color Level 4).
#[allow(clippy::many_single_char_names)] // h/s/l are standard HSL color model notation.
fn parse_hsl_function(input: &mut Parser) -> Result<CssColor, ()> {
    let h = parse_hue(input)?;

    // Detect separator: comma or space.
    let is_comma = input.try_parse(Parser::expect_comma).is_ok();

    let s = parse_percentage_unit_value(input)?;
    if is_comma {
        input.expect_comma().map_err(|_| ())?;
    }
    let l = parse_percentage_unit_value(input)?;

    let (r, g, b) = hsl_to_rgb(h, s, l);

    // Optional alpha.
    let a = if is_comma {
        if input.try_parse(Parser::expect_comma).is_ok() {
            parse_alpha_component(input)?
        } else {
            255
        }
    } else if input
        .try_parse(|i| i.expect_delim('/').map_err(|_| ()))
        .is_ok()
    {
        parse_alpha_component(input)?
    } else {
        255
    };

    Ok(CssColor::new(r, g, b, a))
}

/// Parse the contents of `hwb(h w% b%)` or `hwb(h w% b% / a)` (CSS Color 4 §8).
///
/// Space-separated only: `hwb()` is new in CSS Color 4 and has **no** legacy
/// comma syntax — commas inside `hwb()` are an error. Whiteness and blackness
/// are `<percentage>` parsed **unclamped** (CSS Color 4 §8: out-of-range W/B are
/// not invalid; `hwb_to_rgb` normalizes the achromatic case via the raw
/// `W/(W+B)` ratio and `clamp_u8` handles the gamut once). This is percentage-
/// only, matching the engine's polar-component surface (`hsl()`); bare
/// `<number>` components and the `none` keyword are deferred as a uniform
/// polar-function extension (see the module docs), not added to `hwb()` alone.
#[allow(clippy::many_single_char_names)] // h/w/b are standard HWB color model notation.
fn parse_hwb_function(input: &mut Parser) -> Result<CssColor, ()> {
    let h = parse_hue(input)?;
    let w = parse_percentage_raw_unit_value(input)?;
    let blackness = parse_percentage_raw_unit_value(input)?;

    let (r, g, b) = hwb_to_rgb(h, w, blackness);

    // Optional alpha via the modern `/ <alpha>` form only (no legacy comma).
    let a = if input
        .try_parse(|i| i.expect_delim('/').map_err(|_| ()))
        .is_ok()
    {
        parse_alpha_component(input)?
    } else {
        255
    };

    Ok(CssColor::new(r, g, b, a))
}

#[cfg(test)]
mod tests;
