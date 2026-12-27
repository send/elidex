//! Form control rendering: text inputs, passwords, checkboxes, radios, buttons,
//! textareas, selects.

use elidex_form::{FormControlKind, FormControlState};
use elidex_plugin::{ComputedStyle, CssColor, LayoutBox, Rect};
use elidex_text::{FontDatabase, ShapedTextWithFonts, UnicodeSegmentation};

use crate::display_list::{DisplayItem, DisplayList};

use super::{glyph::emit_horizontal, text::shape_label};
use elidex_plugin::Point;

/// Return scroll offset clamped to a finite, non-negative value.
fn safe_scroll_offset(fcs: &FormControlState) -> f32 {
    let v = fcs.scroll_offset_x;
    if v.is_finite() {
        v.max(0.0)
    } else {
        0.0
    }
}

/// Compute the text rendering origin for a form control.
///
/// Returns `(scroll-adjusted x, baseline y)` as a `Point`.
fn text_origin(content: &Rect, fcs: &FormControlState, ascent: f32) -> elidex_plugin::Point {
    elidex_plugin::Point::new(
        content.origin.x - safe_scroll_offset(fcs),
        content.origin.y + ascent,
    )
}

/// Build a vertical-spanning rect within `content` (for caret / selection).
///
/// The rect spans the full height of `content` at position `x` with the given `width`.
fn content_vspan_rect(content: &Rect, x: f32, width: f32) -> Rect {
    Rect::new(x, content.origin.y, width, content.size.height)
}

/// Placeholder text color (grey).
const PLACEHOLDER_COLOR: CssColor = CssColor {
    r: 169,
    g: 169,
    b: 169,
    a: 255,
};

/// Caret width in pixels.
const CARET_WIDTH: f32 = 1.0;

/// Checkbox/radio checkmark fill color.
const CHECKMARK_COLOR: CssColor = CssColor {
    r: 0,
    g: 0,
    b: 0,
    a: 255,
};

/// Selection highlight color (semi-transparent blue).
const SELECTION_COLOR: CssColor = CssColor {
    r: 51,
    g: 144,
    b: 255,
    a: 100,
};

/// Password mask character.
const PASSWORD_MASK_STR: &str = "\u{2022}";
/// Maximum mask characters to render (visual display is clipped to content box).
const MAX_MASK_RENDER_CHARS: usize = 2000;

/// Checkbox check indicator inset factor.
const CHECKBOX_INSET_FACTOR: f32 = 0.25;

/// Radio check indicator inset factor.
const RADIO_INSET_FACTOR: f32 = 0.3;

/// Dropdown arrow indicator string.
const DROPDOWN_ARROW: &str = "\u{25BE}";

/// Right-edge offset for dropdown arrow (CSS pixels).
const DROPDOWN_ARROW_OFFSET: f32 = 14.0;

/// Emit display items for a form control element.
pub(crate) fn emit_form_control(
    entity: elidex_ecs::Entity,
    lb: &LayoutBox,
    fcs: &FormControlState,
    style: &ComputedStyle,
    ctx: &mut super::PaintContext<'_>,
) {
    let super::Output::Paint {
        font_db,
        caret_visible,
    } = ctx.output
    else {
        return;
    };
    let dl = &mut *ctx.dl;
    let is_focused = ctx
        .dom
        .world()
        .get::<&elidex_ecs::ElementState>(entity)
        .is_ok_and(|s| s.contains(elidex_ecs::ElementState::FOCUS));

    match fcs.kind {
        FormControlKind::TextInput
        | FormControlKind::TextArea
        | FormControlKind::Email
        | FormControlKind::Url
        | FormControlKind::Tel
        | FormControlKind::Search
        | FormControlKind::Password
        | FormControlKind::Number => {
            emit_text_input(lb, fcs, style, font_db, dl, is_focused, caret_visible);
        }
        FormControlKind::Checkbox => {
            emit_check_indicator(lb, fcs, dl, CHECKBOX_INSET_FACTOR);
        }
        FormControlKind::Radio => {
            emit_check_indicator(lb, fcs, dl, RADIO_INSET_FACTOR);
        }
        FormControlKind::SubmitButton
        | FormControlKind::ResetButton
        | FormControlKind::Button
        | FormControlKind::Range
        | FormControlKind::Color
        | FormControlKind::Date
        | FormControlKind::DatetimeLocal
        | FormControlKind::Time
        | FormControlKind::Week
        | FormControlKind::Month
        | FormControlKind::File => {
            if ctx.dom.has_tag(entity, "input") {
                ctx.dom.with_attribute(entity, "value", |value| {
                    let live = fcs.value();
                    let display = value.map(elidex_plugin::DomString::to_scalar);
                    let label = fcs
                        .kind
                        .input_button_label(display.as_deref())
                        .unwrap_or(&live);
                    emit_button(lb, label, style, font_db, dl);
                });
            } else {
                emit_button(lb, &fcs.value(), style, font_db, dl);
            }
        }
        FormControlKind::Select => {
            emit_select(lb, fcs, style, font_db, dl);
        }
        // Hidden/Output/Meter/Progress: no visual representation yet.
        FormControlKind::Hidden
        | FormControlKind::Output
        | FormControlKind::Meter
        | FormControlKind::Progress => {}
    }
}

/// A line's byte offsets include inserted IME text. Passwords only expose
/// the masked clusters to font selection, placement and cursor measurement.
struct FieldText<'a> {
    text: std::borrow::Cow<'a, str>,
    caret: usize,
    selection: std::ops::Range<usize>,
    composition: std::ops::Range<usize>,
}

impl<'a> FieldText<'a> {
    fn new(fcs: &'a FormControlState) -> Self {
        let mut text = fcs.value();
        let caret = fcs.safe_cursor_pos();
        let (mut start, mut end) = fcs.safe_selection_range();
        if fcs.kind == FormControlKind::Password {
            let masked =
                |i| text[..i].chars().take(MAX_MASK_RENDER_CHARS).count() * PASSWORD_MASK_STR.len();
            return Self {
                caret: masked(caret),
                selection: masked(start)..masked(end),
                composition: 0..0,
                text: PASSWORD_MASK_STR
                    .repeat(fcs.char_count().min(MAX_MASK_RENDER_CHARS))
                    .into(),
            };
        }
        let mut composition = caret..caret;
        if let Some(comp) = &fcs.composition_text {
            text.to_mut().insert_str(caret, comp);
            composition.end += comp.len();
            if start >= caret {
                start += comp.len();
            }
            if end > caret {
                end += comp.len();
            }
        }
        Self {
            text,
            caret,
            selection: start..end,
            composition,
        }
    }
}

/// Glyph clusters use absolute byte indices within this line, even after
/// a face change. Never reshape a prefix: it can change kerning and ligatures.
fn offset(shaped: &ShapedTextWithFonts, line: &str, byte: usize) -> f32 {
    let glyphs = shaped.runs.iter().flat_map(|r| &r.glyphs);
    let rtl = match (glyphs.clone().next(), glyphs.clone().next_back()) {
        (Some(a), Some(b)) if a.cluster != b.cluster => a.cluster > b.cluster,
        _ => matches!(
            elidex_text::first_strong_direction(line),
            elidex_text::ParagraphLevel::Rtl
        ),
    };
    // A ligature can span several editing boundaries. Track the last
    // cluster before the caret, even for descending glyph order.
    let (mut start, mut end) = (0, line.len());
    let mut advance = 0.0;
    let mut x = 0.0;
    for glyph in glyphs {
        let cluster = glyph.cluster as usize;
        if (cluster < byte) != rtl {
            x += glyph.x_advance;
        }
        if cluster >= byte {
            end = end.min(cluster);
        } else if cluster >= start {
            if cluster > start {
                start = cluster;
                advance = 0.0;
            }
            advance += glyph.x_advance;
        }
    }
    if byte == end || byte == 0 {
        return x;
    }
    // The sum above includes the whole cluster for LTR and none for RTL.
    // Move back by the share following the caret in logical order.
    let mut remaining = 0.0;
    let mut total = 0.0;
    for (index, grapheme) in line[start..end].grapheme_indices(true) {
        total += 1.0;
        if start + index + grapheme.len() > byte {
            remaining += 1.0;
        }
    }
    let correction = advance * (remaining / total);
    if rtl {
        x + correction
    } else {
        x - correction
    }
}

/// Check the top before even scanning for the next newline. The exact
/// baseline of a partially visible line still depends on its selected face.
fn field_lines<'a>(
    text: &'a str,
    multiline: bool,
    content: &Rect,
    height: f32,
) -> impl Iterator<Item = (f32, &'a str)> {
    let bottom = content.bottom();
    std::iter::successors(Some(content.origin.y), move |y| Some(y + height))
        .take_while(move |&top| !multiline || top < bottom)
        .zip(text.splitn(if multiline { usize::MAX } else { 1 }, '\n'))
}

/// Emit text input, password or textarea, shaping each visible line once.
fn emit_text_input(
    lb: &LayoutBox,
    fcs: &FormControlState,
    style: &ComputedStyle,
    font_db: &FontDatabase,
    dl: &mut DisplayList,
    is_focused: bool,
    caret_visible: bool,
) {
    let content = &lb.content;
    let field = FieldText::new(fcs);
    if field.text.is_empty() && !fcs.placeholder.is_empty() && fcs.composition_text.is_none() {
        if let Some(shaped) = shape_label(font_db, style, &fcs.placeholder) {
            let origin = text_origin(content, fcs, shaped.metrics.ascent);
            emit_horizontal(
                &shaped,
                origin,
                style.font_size,
                PLACEHOLDER_COLOR,
                font_db,
                dl,
            );
        }
        return;
    }
    let multiline = fcs.kind == FormControlKind::TextArea;
    let height = if multiline {
        style.font_size * 1.2
    } else {
        content.size.height
    };
    let mut start = 0;
    for (top, line) in field_lines(&field.text, multiline, content, height) {
        let Some(shaped) = shape_label(font_db, style, line) else {
            return;
        };
        let baseline = top + shaped.metrics.ascent;
        if multiline && baseline > content.bottom() {
            break;
        }
        let rect = Rect::new(
            content.origin.x,
            top,
            content.size.width,
            height.min(content.bottom() - top),
        );
        let origin = text_origin(&rect, fcs, shaped.metrics.ascent);
        let end = start + line.len();
        let x = |pos: usize| origin.x + offset(&shaped, line, pos.clamp(start, end) - start);
        let span = |range: &std::ops::Range<usize>| {
            if range.is_empty() || range.end <= start || range.start >= end {
                return None;
            }
            let (a, b) = (x(range.start), x(range.end));
            Some((a.min(b), (b - a).abs()))
        };
        if let Some((left, width)) = span(&field.selection) {
            dl.push(DisplayItem::SolidRect {
                rect: content_vspan_rect(&rect, left, width),
                color: SELECTION_COLOR,
            });
        }
        emit_horizontal(&shaped, origin, style.font_size, style.color, font_db, dl);
        if let Some((left, width)) = span(&field.composition) {
            dl.push(DisplayItem::SolidRect {
                rect: Rect::new(left, baseline + 2., width, 1.),
                color: style.color,
            });
        }
        if is_focused && caret_visible && (start..=end).contains(&field.caret) {
            dl.push(DisplayItem::SolidRect {
                rect: content_vspan_rect(&rect, x(field.caret), CARET_WIDTH),
                color: style.color,
            });
        }
        start = end + 1;
    }
}

/// Emit a check indicator (checkbox or radio): filled inner rect when checked.
///
/// `inset_factor` controls the inset size relative to the content width
/// (0.25 for checkbox, 0.3 for radio).
fn emit_check_indicator(
    lb: &LayoutBox,
    fcs: &FormControlState,
    dl: &mut DisplayList,
    inset_factor: f32,
) {
    if fcs.checked {
        let inset = (lb.content.size.width * inset_factor).max(2.0);
        let inner = lb.content.inset(inset);
        dl.push(DisplayItem::SolidRect {
            rect: inner,
            color: CHECKMARK_COLOR,
        });
    }
}

/// Emit a button: centered label text.
fn emit_button(
    lb: &LayoutBox,
    label: &str,
    style: &ComputedStyle,
    font_db: &FontDatabase,
    dl: &mut DisplayList,
) {
    if label.is_empty() {
        return;
    }

    let Some(shaped) = shape_label(font_db, style, label) else {
        return;
    };
    let x = lb.content.origin.x + (lb.content.size.width - shaped.total_advance) / 2.0;
    let y = lb.content.origin.y + f32::midpoint(lb.content.size.height, shaped.metrics.ascent);
    emit_horizontal(
        &shaped,
        Point::new(x, y),
        style.font_size,
        style.color,
        font_db,
        dl,
    );
}

/// Emit a select element: selected option text + dropdown arrow.
fn emit_select(
    lb: &LayoutBox,
    fcs: &FormControlState,
    style: &ComputedStyle,
    font_db: &FontDatabase,
    dl: &mut DisplayList,
) {
    let content = &lb.content;
    // HTML §15.5.16: the closed drop-down typically shows the selected
    // option's label. Group headings belong to the option list, where an
    // optgroup with a nearest ancestor select and without base appearance
    // displays its group name and children. This path draws no headings
    // (#11-optgroup-display-label).
    #[allow(clippy::cast_sign_loss)]
    let selected_text = if fcs.selected_index >= 0 {
        fcs.options
            .get(fcs.selected_index as usize)
            .map_or("", |o| o.text.as_str())
    } else {
        ""
    };

    for (text, x) in [
        (selected_text, content.origin.x),
        (DROPDOWN_ARROW, content.right() - DROPDOWN_ARROW_OFFSET),
    ] {
        if text.is_empty() {
            continue;
        }
        if let Some(shaped) = shape_label(font_db, style, text) {
            let origin = Point::new(x, content.origin.y + shaped.metrics.ascent);
            emit_horizontal(&shaped, origin, style.font_size, style.color, font_db, dl);
        }
    }
}

#[cfg(test)]
mod tests;
