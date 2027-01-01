//! HTML presentational attribute → CSS declaration conversion.
//!
//! Converts HTML attributes like `bgcolor`, `width`, `border`, `color`, `face`,
//! `size` into CSS declarations that participate in the cascade at author-origin,
//! specificity (0,0,0).
//!
//! # Phase 4 TODO
//!
//! - `<font size="+2">` relative sizes (needs parent reference in cascade)
//! - `cellpadding` nested table propagation

use elidex_bidi::{first_strong_direction, ParagraphLevel};
use elidex_css::Declaration;
use elidex_ecs::{Attributes, EcsDom, Entity, TextContent};
use elidex_plugin::{named_color, CssColor, CssValue, LengthUnit};

/// CSS box sides, used for border and padding property generation.
const SIDES: [&str; 4] = ["top", "right", "bottom", "left"];

/// CSS absolute-size keywords for `<font size="N">` (WHATWG §15.3.4).
///
/// HTML-specific mapping (1–7 only); CSS absolute sizes are in `elidex-css`.
const FONT_SIZE_KEYWORDS: [&str; 7] = [
    "x-small",
    "small",
    "medium",
    "large",
    "x-large",
    "xx-large",
    "xxx-large",
];

/// Generate presentational hint declarations for an entity.
///
/// Reads the entity's tag name and attributes, and returns CSS declarations
/// corresponding to HTML presentational attributes. These declarations
/// participate in the cascade at author-origin, specificity (0,0,0), ordered
/// before all author stylesheet rules.
///
/// # Performance
///
/// `Vec::new()` does not heap-allocate (capacity = 0), so the early returns
/// for non-element or attribute-less entities are allocation-free.
#[must_use]
pub fn get_presentational_hints(entity: Entity, dom: &EcsDom) -> Vec<Declaration> {
    dom.classify_known_element(entity, |ns, tag| {
        if ns == elidex_ecs::Namespace::Html {
            html_hints(entity, dom, tag)
        } else {
            Vec::new()
        }
    })
    .unwrap_or_default()
}

#[allow(clippy::too_many_lines)]
fn html_hints(entity: Entity, dom: &EcsDom, tag: &str) -> Vec<Declaration> {
    let Ok(attrs) = dom.world().get::<&Attributes>(entity) else {
        return Vec::new();
    };

    let mut decls = Vec::new();

    // dir attribute → direction CSS property (WHATWG §15.3.5).
    // Applies to all HTML elements, not just specific tags.
    push_dir_attr(&attrs, entity, dom, &mut decls);

    // Fast path: skip tags that never have other presentational hints.
    if !matches!(
        tag,
        "img"
            | "table"
            | "td"
            | "th"
            | "hr"
            | "canvas"
            | "video"
            | "embed"
            | "object"
            | "iframe"
            | "thead"
            | "tbody"
            | "tfoot"
            | "tr"
            | "body"
            | "div"
            | "p"
            | "h1"
            | "h2"
            | "h3"
            | "h4"
            | "h5"
            | "h6"
            | "caption"
            | "font"
    ) {
        return decls;
    }

    // width/height on replaced and table elements.
    // WHATWG: table/td/th width and td/th height use "ignoring zero" semantics.
    // hr only maps width (not height — hr uses the size attribute for height).
    match tag {
        "table" => {
            push_nonzero_dimension_attr(&attrs, "width", "width", &mut decls);
            push_dimension_attr(&attrs, "height", "height", &mut decls);
        }
        "td" | "th" => {
            push_nonzero_dimension_attr(&attrs, "width", "width", &mut decls);
            push_nonzero_dimension_attr(&attrs, "height", "height", &mut decls);
        }
        "hr" => {
            // WHATWG §15.3.11: only width is a presentational hint for <hr>.
            push_dimension_attr(&attrs, "width", "width", &mut decls);
        }
        "img" | "canvas" | "video" | "embed" | "object" | "iframe" => {
            push_dimension_attr(&attrs, "width", "width", &mut decls);
            push_dimension_attr(&attrs, "height", "height", &mut decls);
        }
        _ => {}
    }

    // bgcolor on table/body elements
    if matches!(
        tag,
        "table" | "thead" | "tbody" | "tfoot" | "tr" | "td" | "th" | "body"
    ) {
        push_color_attr(&attrs, "bgcolor", "background-color", &mut decls);
        // background attribute → background-image: url(...) (WHATWG §15.3.8)
        if let Some(url) = attrs.get("background").map(|v| v.to_scalar()) {
            let trimmed = url.trim();
            if !trimmed.is_empty() {
                decls.push(Declaration::new(
                    "background-image",
                    CssValue::Url(trimmed.to_string()),
                ));
            }
        }
    }

    // align on block elements → text-align (WHATWG §15.3.3)
    if matches!(
        tag,
        "div"
            | "p"
            | "h1"
            | "h2"
            | "h3"
            | "h4"
            | "h5"
            | "h6"
            | "caption"
            | "td"
            | "th"
            | "tr"
            | "thead"
            | "tbody"
            | "tfoot"
    ) {
        push_align_attr(&attrs, &mut decls);
    }

    // table[align] → float/margin centering (WHATWG §15.3.8, not text-align)
    if tag == "table" {
        push_table_align_attr(&attrs, &mut decls);
    }

    // border on table → border-*-width + border-*-style (WHATWG §15.3.8)
    if tag == "table" {
        push_table_border_attr(&attrs, &mut decls);
    }
    // border on img → only when border > 0 (WHATWG §15.4.3)
    if tag == "img" {
        push_img_border_attr(&attrs, &mut decls);
    }

    // cellspacing on table → border-spacing
    if tag == "table" {
        push_cellspacing_attr(&attrs, &mut decls);
    }

    // <font> attributes
    if tag == "font" {
        push_font_attrs(&attrs, &mut decls);
    }

    // valign on table cells → vertical-align (WHATWG §15.3.8)
    if matches!(tag, "td" | "th" | "thead" | "tbody" | "tfoot" | "tr") {
        push_valign_attr(&attrs, &mut decls);
    }

    // cellpadding: td/th inherits padding from parent table's cellpadding attribute
    if matches!(tag, "td" | "th") {
        decls.extend(get_cellpadding_hints(entity, dom));
    }

    decls
}

/// Push a dimension attribute (width/height) as a CSS declaration.
fn push_dimension_attr(
    attrs: &Attributes,
    attr_name: &str,
    css_prop: &str,
    decls: &mut Vec<Declaration>,
) {
    if let Some(val) = attrs.get(attr_name).map(|v| v.to_scalar()) {
        if let Some(css_val) = parse_dimension_value(&val) {
            decls.push(Declaration::new(css_prop, css_val));
        }
    }
}

/// Push a dimension attribute, ignoring zero values.
///
/// WHATWG specifies "maps to the dimension property (ignoring zero)" for
/// table/td/th width and td/th height — `width="0"` or `height="0"`
/// should produce no presentational hint.
fn push_nonzero_dimension_attr(
    attrs: &Attributes,
    attr_name: &str,
    css_prop: &str,
    decls: &mut Vec<Declaration>,
) {
    if let Some(val) = attrs.get(attr_name).map(|v| v.to_scalar()) {
        if let Some(css_val) = parse_dimension_value(&val) {
            // Reject zero values.
            let is_zero = matches!(
                css_val,
                CssValue::Length(v, _) | CssValue::Percentage(v) if v == 0.0
            );
            if !is_zero {
                decls.push(Declaration::new(css_prop, css_val));
            }
        }
    }
}

/// Parse a non-negative dimension value: bare digits → px, ends with "%" → percentage.
///
/// Returns `None` for empty, unparseable, negative, or non-finite values
/// (NaN/Infinity). Per WHATWG spec, HTML `width`/`height` attributes use
/// "rules for parsing non-negative integers/dimension values".
#[must_use]
fn parse_dimension_value(value: &str) -> Option<CssValue> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Some(pct) = trimmed.strip_suffix('%') {
        if let Ok(n) = pct.trim().parse::<f32>() {
            if n.is_finite() && n >= 0.0 {
                return Some(CssValue::Percentage(n));
            }
        }
    }
    // Bare digits → px
    if let Ok(n) = trimmed.parse::<f32>() {
        if n.is_finite() && n >= 0.0 {
            return Some(CssValue::Length(n, LengthUnit::Px));
        }
    }
    None
}

/// Push a color attribute as a CSS color declaration.
fn push_color_attr(
    attrs: &Attributes,
    attr_name: &str,
    css_prop: &str,
    decls: &mut Vec<Declaration>,
) {
    if let Some(val) = attrs.get(attr_name).map(|v| v.to_scalar()) {
        if let Some(color) = parse_html_color(&val) {
            decls.push(Declaration::new(css_prop, CssValue::Color(color)));
        }
    }
}

/// Parse a presentational hint using the HTML §2.3.6 legacy color rules.
#[must_use]
fn parse_html_color(value: &str) -> Option<CssColor> {
    // Step 1 tests the original input before step 2 strips ASCII whitespace.
    if value.is_empty() {
        return None;
    }
    let trimmed = value.trim_ascii();
    if trimmed.eq_ignore_ascii_case("transparent") {
        return None;
    }

    // Step 4 matches CSS named colors.
    if let Some(color) = named_color(trimmed) {
        return Some(color);
    }

    // Step 5 expands #RGB. The #RRGGBB fast path gives the same RGB as steps 6–19.
    if let Some(hex) = trimmed.strip_prefix('#') {
        if hex.len() == 3 && hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            let r = u8::from_str_radix(&hex[0..1], 16).ok()?;
            let g = u8::from_str_radix(&hex[1..2], 16).ok()?;
            let b = u8::from_str_radix(&hex[2..3], 16).ok()?;
            return Some(CssColor::new(r * 17, g * 17, b * 17, 255));
        }
        if hex.len() == 6 && hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
            let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
            let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
            return Some(CssColor::new(r, g, b, 255));
        }
    }

    // Steps 6–19 handle the remaining input.
    Some(legacy_color_algorithm(trimmed))
}

/// Convert the remaining input to RGB components (HTML §2.3.6 steps 6–19).
fn legacy_color_algorithm(input: &str) -> CssColor {
    // Steps 6–9 work on one byte per code point, so every count below is a
    // code-point count. Hex digits and '#' keep their own byte; every other
    // code point becomes '0' now (step 9 would map it to '0' anyway, and step 8
    // only looks for '#'). A non-BMP code point is two code points after step 6.
    // Only the first 128 code points survive step 7, so stop reading the input
    // once they are in hand (a non-BMP code point may push one past 128).
    let mut digits: Vec<u8> = Vec::with_capacity(input.len().min(129));
    for ch in input.chars() {
        if digits.len() >= 128 {
            break;
        }
        if ch as u32 > 0xFFFF {
            // Step 6: replace it with "00".
            digits.extend_from_slice(b"00");
        } else if ch.is_ascii_hexdigit() || ch == '#' {
            digits.push(ch as u8);
        } else {
            digits.push(b'0');
        }
    }

    // Step 7: keep at most the first 128 code points.
    digits.truncate(128);

    // Step 8 removes a leading '#'. Step 10 pads an empty remainder.
    if digits.first() == Some(&b'#') {
        digits.remove(0);
    }

    // Step 9: the only non-hex code points left are '#'s that step 8 did not
    // remove.
    for d in &mut digits {
        if *d == b'#' {
            *d = b'0';
        }
    }

    // Step 10: pad to multiple of 3 (min 3).
    while digits.len() < 3 || !digits.len().is_multiple_of(3) {
        digits.push(b'0');
    }

    // Step 11: split into 3 equal components.
    let mut comp_len = digits.len() / 3;
    let mut r_start = 0;
    let mut g_start = comp_len;
    let mut b_start = comp_len * 2;

    // Step 12: if component length > 8, remove leading chars to leave 8.
    if comp_len > 8 {
        let excess = comp_len - 8;
        r_start += excess;
        g_start += excess;
        b_start += excess;
        comp_len = 8;
    }

    // Step 13: while length > 2 and all 3 components start with '0',
    // remove that leading character from each.
    while comp_len > 2
        && digits[r_start] == b'0'
        && digits[g_start] == b'0'
        && digits[b_start] == b'0'
    {
        r_start += 1;
        g_start += 1;
        b_start += 1;
        comp_len -= 1;
    }

    // Step 14: if length > 2, truncate to first 2 characters.
    let take = comp_len.min(2);

    let parse2 = |start: usize| -> u8 {
        let slice = &digits[start..start + take];
        let hex_str = std::str::from_utf8(slice).unwrap_or("00");
        u8::from_str_radix(hex_str, 16).unwrap_or(0)
    };

    CssColor::rgb(parse2(r_start), parse2(g_start), parse2(b_start))
}

/// Push dir attribute → direction + unicode-bidi CSS declarations (WHATWG §15.3.5).
///
/// `dir="ltr"` → `direction: ltr; unicode-bidi: isolate`,
/// `dir="rtl"` → `direction: rtl; unicode-bidi: isolate`,
/// `dir="auto"` → first-strong-character algorithm determines direction.
fn push_dir_attr(attrs: &Attributes, entity: Entity, dom: &EcsDom, decls: &mut Vec<Declaration>) {
    if let Some(val) = attrs.get("dir").map(|v| v.to_scalar()) {
        let dir = match val.trim().to_ascii_lowercase().as_str() {
            "ltr" => "ltr",
            "rtl" => "rtl",
            "auto" => {
                // WHATWG §15.3.5: determine direction from descendant text content
                // using the first-strong-character algorithm (UAX #9 P2/P3).
                let text = collect_descendant_text(entity, dom);
                match first_strong_direction(&text) {
                    ParagraphLevel::Rtl => "rtl",
                    ParagraphLevel::Ltr => "ltr",
                }
            }
            _ => return,
        };
        decls.push(Declaration::new(
            "direction",
            CssValue::Keyword(dir.to_string()),
        ));
        decls.push(Declaration::new(
            "unicode-bidi",
            CssValue::Keyword("isolate".to_string()),
        ));
    }
}

/// Collect all descendant text content for first-strong-character detection.
///
/// Walks the authored subtree in pre-order, concatenating `TextContent` values: HTML
/// §3.2.6.4 reads the element's descendants, which are neither `::before` / `::after`
/// text nor a shadow tree.
/// Stops at a reasonable depth to avoid pathological cases.
fn collect_descendant_text(entity: Entity, dom: &EcsDom) -> String {
    let mut text = String::new();
    collect_text_recursive(entity, dom, &mut text, 0);
    text
}

/// Recursive helper for descendant text collection (depth-limited to 100).
fn collect_text_recursive(entity: Entity, dom: &EcsDom, out: &mut String, depth: u32) {
    if depth > 100 {
        return;
    }
    if let Ok(tc) = dom.world().get::<&TextContent>(entity) {
        out.push_str(&tc.0.to_scalar());
    }
    dom.visit_authored_children(entity, |child| {
        collect_text_recursive(child, dom, out, depth + 1);
    });
}

/// Push align attribute → text-align CSS declaration.
fn push_align_attr(attrs: &Attributes, decls: &mut Vec<Declaration>) {
    if let Some(val) = attrs.get("align").map(|v| v.to_scalar()) {
        let css_val = match val.trim().to_ascii_lowercase().as_str() {
            "left" => "left",
            "center" | "middle" => "center",
            "right" => "right",
            "justify" => "justify",
            _ => return,
        };
        decls.push(Declaration::new(
            "text-align",
            CssValue::Keyword(css_val.to_string()),
        ));
    }
}

/// Push valign attribute → vertical-align CSS declaration (WHATWG §15.3.8).
///
/// Maps `top`/`middle`/`bottom`/`baseline` to the corresponding `vertical-align` keyword.
fn push_valign_attr(attrs: &Attributes, decls: &mut Vec<Declaration>) {
    if let Some(val) = attrs.get("valign").map(|v| v.to_scalar()) {
        let css_val = match val.trim().to_ascii_lowercase().as_str() {
            "top" => "top",
            "middle" => "middle",
            "bottom" => "bottom",
            "baseline" => "baseline",
            _ => return,
        };
        decls.push(Declaration::new(
            "vertical-align",
            CssValue::Keyword(css_val.to_string()),
        ));
    }
}

/// Push table align attribute → float or margin auto centering (WHATWG §15.3.8).
///
/// Unlike block elements where align → text-align, on `<table>` the spec maps:
/// - `align="left"` → `float: left`
/// - `align="right"` → `float: right`
/// - `align="center"` → `margin-left: auto; margin-right: auto`
fn push_table_align_attr(attrs: &Attributes, decls: &mut Vec<Declaration>) {
    if let Some(val) = attrs.get("align").map(|v| v.to_scalar()) {
        match val.trim().to_ascii_lowercase().as_str() {
            "center" => {
                decls.push(Declaration::new("margin-left", CssValue::Auto));
                decls.push(Declaration::new("margin-right", CssValue::Auto));
            }
            "left" => {
                decls.push(Declaration::new(
                    "float",
                    CssValue::Keyword("left".to_string()),
                ));
            }
            "right" => {
                decls.push(Declaration::new(
                    "float",
                    CssValue::Keyword("right".to_string()),
                ));
            }
            _ => {}
        }
    }
}

/// Parse a non-negative finite `f32` from an HTML attribute value.
///
/// Returns `fallback` for empty, non-numeric, NaN, or Infinity values.
#[must_use]
fn parse_attr_f32(value: &str, fallback: f32) -> f32 {
    let parsed = value.trim().parse::<f32>().unwrap_or(fallback);
    if parsed.is_finite() {
        parsed.max(0.0)
    } else {
        fallback
    }
}

/// Push table border attribute → border-*-width + border-*-style.
///
/// Per WHATWG §15.3.8:
/// - Parse failure (empty string, non-numeric) → default 1px outset
/// - `border="0"` → border-*-width: 0 + border-*-style: none
/// - `border="N"` (N > 0) → border-*-width: Npx + border-*-style: outset
fn push_table_border_attr(attrs: &Attributes, decls: &mut Vec<Declaration>) {
    if let Some(val) = attrs.get("border").map(|v| v.to_scalar()) {
        let trimmed = val.trim();
        let width = if trimmed.is_empty() {
            1.0
        } else {
            parse_attr_f32(trimmed, 1.0)
        };
        // WHATWG §15.3.8: table border-style is outset (not solid).
        let style = if width > 0.0 { "outset" } else { "none" };
        for side in &SIDES {
            decls.push(Declaration::new(
                format!("border-{side}-width"),
                CssValue::Length(width, LengthUnit::Px),
            ));
            decls.push(Declaration::new(
                format!("border-{side}-style"),
                CssValue::Keyword(style.to_string()),
            ));
        }
    }
}

/// Push img border attribute → border-*-width + border-*-style.
///
/// Per WHATWG §15.4.3: only when the parsed border value is greater than zero.
/// `border="0"` and `border=""` produce no presentational hints for `<img>`.
fn push_img_border_attr(attrs: &Attributes, decls: &mut Vec<Declaration>) {
    if let Some(val) = attrs.get("border").map(|v| v.to_scalar()) {
        let trimmed = val.trim();
        if trimmed.is_empty() {
            return; // No hint for empty border attribute on img.
        }
        let width = parse_attr_f32(trimmed, 0.0);
        if width <= 0.0 {
            return; // No hint for border="0" on img.
        }
        for side in &SIDES {
            decls.push(Declaration::new(
                format!("border-{side}-width"),
                CssValue::Length(width, LengthUnit::Px),
            ));
            decls.push(Declaration::new(
                format!("border-{side}-style"),
                CssValue::Keyword("solid".to_string()),
            ));
        }
    }
}

/// Push cellspacing attribute → border-spacing-h/v.
fn push_cellspacing_attr(attrs: &Attributes, decls: &mut Vec<Declaration>) {
    if let Some(val) = attrs.get("cellspacing").map(|v| v.to_scalar()) {
        let spacing = parse_attr_f32(&val, 0.0);
        decls.push(Declaration::new(
            "border-spacing-h",
            CssValue::Length(spacing, LengthUnit::Px),
        ));
        decls.push(Declaration::new(
            "border-spacing-v",
            CssValue::Length(spacing, LengthUnit::Px),
        ));
    }
}

/// Push `<font>` attributes: color, face, size.
fn push_font_attrs(attrs: &Attributes, decls: &mut Vec<Declaration>) {
    // color → CSS color
    push_color_attr(attrs, "color", "color", decls);

    // face → font-family
    if let Some(face) = attrs.get("face").map(|v| v.to_scalar()) {
        let families: Vec<CssValue> = face
            .split(',')
            .map(|f| CssValue::Keyword(f.trim().to_string()))
            .filter(|v| !matches!(v, CssValue::Keyword(k) if k.is_empty()))
            .collect();
        if !families.is_empty() {
            decls.push(Declaration::new("font-family", CssValue::List(families)));
        }
    }

    // size → font-size keyword (absolute or relative +N/-N)
    // WHATWG §15.3.4: absolute sizes are [1,7], relative sizes adjust from base 3.
    if let Some(size_str) = attrs.get("size").map(|v| v.to_scalar()) {
        let trimmed = size_str.trim();
        let size_val = if trimmed.starts_with('+') || trimmed.starts_with('-') {
            // Relative size: +N or -N adjusts from base 3.
            #[allow(clippy::cast_sign_loss)] // clamp(1, 7) guarantees positive
            trimmed
                .parse::<i32>()
                .ok()
                .map(|delta| (3 + delta).clamp(1, 7) as usize)
        } else {
            trimmed.parse::<usize>().ok().map(|n| n.clamp(1, 7))
        };
        if let Some(clamped) = size_val {
            let keyword = FONT_SIZE_KEYWORDS[clamped - 1];
            decls.push(Declaration::new(
                "font-size",
                CssValue::Keyword(keyword.to_string()),
            ));
        }
    }
}

/// Check if a td/th's parent table has a cellpadding attribute,
/// and if so, generate padding declarations.
///
/// Called from `get_presentational_hints` for td/th elements.
fn get_cellpadding_hints(entity: Entity, dom: &EcsDom) -> Vec<Declaration> {
    // Walk up: td/th → tr → (thead/tbody/tfoot)? → table
    let mut ancestor = dom.get_parent(entity);
    for _ in 0..4 {
        let Some(parent) = ancestor else { break };
        if !dom.is_html_namespace(parent) {
            break;
        }
        if dom.matches_element_name(parent, elidex_ecs::ElementNameQuery::Html("table")) {
            let Ok(parent_attrs) = dom.world().get::<&Attributes>(parent) else {
                return Vec::new();
            };
            if let Some(val) = parent_attrs.get("cellpadding").map(|v| v.to_scalar()) {
                let padding = parse_attr_f32(&val, 0.0);
                // Emit padding even for 0 — overrides UA default `td { padding: 1px }`.
                return SIDES
                    .iter()
                    .map(|side| {
                        Declaration::new(
                            format!("padding-{side}"),
                            CssValue::Length(padding, LengthUnit::Px),
                        )
                    })
                    .collect();
            }
            return Vec::new();
        }
        ancestor = dom.get_parent(parent);
    }
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;
    use elidex_plugin::CssColor;

    #[test]
    fn image_width_hint_requires_an_html_image() {
        let mut dom = EcsDom::new();
        let mut attrs = Attributes::default();
        attrs.set("width", "100");
        let html = dom.create_element_ownerless_fixture("img", attrs.clone());
        let svg = dom.create_element_ns(
            "img",
            elidex_ecs::Namespace::Svg,
            attrs,
            elidex_ecs::NewNodeOwner::ownerless_fixture(),
        );
        assert!(!get_presentational_hints(html, &dom).is_empty());
        assert!(get_presentational_hints(svg, &dom).is_empty());
    }

    // --- parse_html_color safety ---

    #[test]
    fn parse_html_color_non_ascii_no_panic() {
        // HTML §2.3.6 steps 6 and 9 map these inputs to zeros.
        assert!(parse_html_color("あ").is_some());
        assert!(parse_html_color("ああ").is_some());
        assert!(parse_html_color("🔥").is_some());
        // All should produce black (all zeros).
        assert_eq!(parse_html_color("あ"), Some(CssColor::new(0, 0, 0, 255)));
    }

    #[test]
    fn parse_html_color_valid_hex() {
        assert_eq!(
            parse_html_color("#f00"),
            Some(CssColor::new(255, 0, 0, 255))
        );
        assert_eq!(
            parse_html_color("#ff0000"),
            Some(CssColor::new(255, 0, 0, 255))
        );
    }

    #[test]
    fn parse_html_color_named() {
        assert_eq!(parse_html_color("red"), Some(CssColor::RED));
        assert_eq!(parse_html_color("WHITE"), Some(CssColor::WHITE));
        // HTML §2.3.6 step 4 matches CSS named colors ASCII case-insensitively.
        assert_eq!(parse_html_color("GoLd"), Some(CssColor::rgb(255, 215, 0)));
        // The CSS2 system color Menu falls through to the numeric steps (0e0000).
        assert_eq!(parse_html_color("Menu"), Some(CssColor::rgb(14, 0, 0)));
    }

    #[test]
    fn parse_html_color_legacy_algorithm() {
        // "chucknorris" → replace non-hex: "c00c0000000" (11) → pad to 12: "c00c00000000"
        // split 3×4: "c00c"/"0000"/"0000"
        // step 13: first chars c/0/0 — not all '0', stop
        // step 14: len=4 > 2, truncate to first 2: "c0"/"00"/"00" → #c00000
        assert_eq!(
            parse_html_color("chucknorris"),
            Some(CssColor::new(0xc0, 0x00, 0x00, 255))
        );
    }

    // HTML §2.3.6 (rules for parsing a legacy color value) steps 7 and 9
    // count code points, not UTF-8 bytes.

    #[test]
    fn parse_html_color_legacy_multibyte_input_does_not_panic() {
        // "a" + 64 × "é" is 65 code points (129 bytes; byte 128 is inside the
        // last "é"). Step 7 keeps all 65. Step 9: "a" + 64 "0" → pad to 66 →
        // three components of 22. Step 12 removes 14 leading characters from
        // each, which drops the "a" → all zero → black.
        let input = format!("a{}", "é".repeat(64));
        assert_eq!(
            parse_html_color(&input),
            Some(CssColor::new(0x00, 0x00, 0x00, 255))
        );
    }

    #[test]
    fn parse_html_color_legacy_step9_one_zero_per_code_point() {
        // Step 9: "1é2" → "102" (3 code points) → components "1"/"0"/"2".
        assert_eq!(
            parse_html_color("1é2"),
            Some(CssColor::new(0x01, 0x00, 0x02, 255))
        );
    }

    #[test]
    fn parse_html_color_legacy_step7_limit_counts_code_points() {
        // 64 × "é" + 64 × "f" is exactly 128 code points, so step 7 keeps it all.
        // Step 9: 64 "0" + 64 "f" → pad to 129 → components of 43. Step 12
        // removes 35 from each: "00000000" / "ffffffff" / "fffffff0".
        // Step 14 → "00" / "ff" / "ff".
        let input = format!("{}{}", "é".repeat(64), "f".repeat(64));
        assert_eq!(
            parse_html_color(&input),
            Some(CssColor::new(0x00, 0xff, 0xff, 255))
        );
    }

    #[test]
    fn parse_html_color_legacy_step6_non_bmp_becomes_two_zeros() {
        // Step 6: "🔥f" → "00f" → components "0" / "0" / "f".
        assert_eq!(
            parse_html_color("🔥f"),
            Some(CssColor::new(0x00, 0x00, 0x0f, 255))
        );
    }

    #[test]
    fn parse_html_color_legacy_step7_keeps_the_128th_code_point() {
        // 127 "0" + "f" is 128 code points; step 7 keeps the "f". Pad to 129 →
        // components of 43; step 12 removes 35 → "00000000" / "00000000" /
        // "000000f0"; step 13 strips 6 → "00" / "00" / "f0".
        let input = format!("{}f", "0".repeat(127));
        assert_eq!(
            parse_html_color(&input),
            Some(CssColor::new(0x00, 0x00, 0xf0, 255))
        );
    }

    #[test]
    fn parse_html_color_legacy_step9_second_hash_becomes_zero() {
        // Step 8 removes only the first '#': "##ff12" → "#ff12". Step 9 maps
        // the remaining '#' to '0': "0ff12" → pad to 6 → "0f" / "f1" / "20".
        assert_eq!(
            parse_html_color("##ff12"),
            Some(CssColor::new(0x0f, 0xf1, 0x20, 255))
        );
    }

    #[test]
    fn parse_html_color_legacy_step7_truncates_at_128_code_points() {
        // 128 × "é" + 100 × "f": step 7 keeps the 128 "é" only → all zero → black.
        // Without the truncation the trailing "f"s would reach the components.
        let input = format!("{}{}", "é".repeat(128), "f".repeat(100));
        assert_eq!(
            parse_html_color(&input),
            Some(CssColor::new(0x00, 0x00, 0x00, 255))
        );
    }

    #[test]
    fn parse_html_color_legacy_bare_hex() {
        // Bare hex without '#' is handled by legacy algorithm.
        assert_eq!(
            parse_html_color("ff0000"),
            Some(CssColor::new(0xff, 0x00, 0x00, 255))
        );
        assert_eq!(
            parse_html_color("00ff00"),
            Some(CssColor::new(0x00, 0xff, 0x00, 255))
        );
    }

    #[test]
    fn parse_html_color_transparent_returns_none() {
        assert!(parse_html_color("transparent").is_none());
        assert!(parse_html_color("TRANSPARENT").is_none());
        assert!(parse_html_color("\t\nTrAnSpArEnT\x0c\r ").is_none());
    }

    #[test]
    fn parse_html_color_empty_returns_none() {
        assert!(parse_html_color("").is_none());
    }

    #[test]
    fn parse_html_color_whitespace_only_is_black() {
        assert_eq!(parse_html_color(" \t\n\x0c\r"), Some(CssColor::BLACK));
    }

    #[test]
    fn parse_html_color_lone_hash_is_black() {
        assert_eq!(parse_html_color("#"), Some(CssColor::BLACK));
    }

    #[test]
    fn parse_html_color_strips_only_infra_ascii_whitespace() {
        // Step 2 preserves NBSP and vertical tab. Steps 9–11 map each
        // prefix to zero and pad the digits to "00ed00".
        for input in ["\u{a0}red", "\x0bred"] {
            assert_eq!(parse_html_color(input), Some(CssColor::rgb(0, 0xed, 0)));
        }
    }

    #[test]
    fn parse_html_color_single_char() {
        // "f" → "f00" (pad to 3) → split 1/1/1: "f"/"0"/"0"
        // len=1, not > 2, so take as-is → 0x0f/0x00/0x00
        assert_eq!(
            parse_html_color("f"),
            Some(CssColor::new(0x0f, 0x00, 0x00, 255))
        );
    }

    // --- parse_dimension_value NaN/Infinity ---

    #[test]
    fn parse_dimension_rejects_nan() {
        assert!(parse_dimension_value("NaN").is_none());
    }

    #[test]
    fn parse_dimension_rejects_infinity() {
        assert!(parse_dimension_value("Infinity").is_none());
        assert!(parse_dimension_value("-Infinity").is_none());
    }

    #[test]
    fn parse_dimension_valid_number() {
        assert_eq!(
            parse_dimension_value("100"),
            Some(CssValue::Length(100.0, LengthUnit::Px))
        );
        assert_eq!(
            parse_dimension_value("50%"),
            Some(CssValue::Percentage(50.0))
        );
    }

    // --- parse_attr_f32 ---

    #[test]
    fn parse_attr_f32_nan_returns_fallback() {
        assert_eq!(parse_attr_f32("NaN", 1.0), 1.0);
        assert_eq!(parse_attr_f32("NaN", 0.0), 0.0);
    }

    #[test]
    fn parse_attr_f32_infinity_returns_fallback() {
        assert_eq!(parse_attr_f32("Infinity", 1.0), 1.0);
        assert_eq!(parse_attr_f32("-Infinity", 0.0), 0.0);
    }

    #[test]
    fn parse_attr_f32_negative_clamped_to_zero() {
        assert_eq!(parse_attr_f32("-5", 0.0), 0.0);
    }

    #[test]
    fn parse_attr_f32_valid() {
        assert_eq!(parse_attr_f32("10", 0.0), 10.0);
        assert_eq!(parse_attr_f32("  5  ", 0.0), 5.0);
    }
}
