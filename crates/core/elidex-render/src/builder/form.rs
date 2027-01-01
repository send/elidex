//! Form control rendering: text inputs, passwords, checkboxes, radios, buttons,
//! textareas, selects.

use std::borrow::Cow;
use std::cmp::Ordering;
use std::ops::Range;

use elidex_ecs::{EcsDom, Entity};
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
    let font_db = ctx.output.font_db;
    let caret_visible = ctx.output.caret_visible;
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
            if ctx
                .dom
                .matches_element_name(entity, elidex_ecs::ElementNameQuery::Html("input"))
            {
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
            let label = elidex_form::selected_option(ctx.dom, entity)
                .map_or_else(String::new, |o| {
                    elidex_form::with_option_label(ctx.dom, o, str::to_owned)
                });
            emit_select(lb, &label, style, font_db, dl);
        }
        // Hidden/Output/Meter/Progress: no visual representation yet.
        FormControlKind::Hidden
        | FormControlKind::Output
        | FormControlKind::Meter
        | FormControlKind::Progress => {}
    }
}

/// The text of a field as it is painted, with the IME text at the caret. Passwords
/// only expose the masked clusters to font selection, placement and cursor measurement.
struct FieldText<'a> {
    text: Cow<'a, str>,
    caret: usize,
    selection: Range<usize>,
    /// `None` for a password, whose IME text is not painted.
    composition: Option<Range<usize>>,
}

/// Where the painted text has a byte position of the value. The caret has the whole of
/// the IME text (`composition`, see [`FieldText`]); every other range is empty.
fn painted(value: &str, composition: Option<&Range<usize>>, byte: usize) -> Range<usize> {
    let Some(composition) = composition else {
        let chars = value[..byte].chars().take(MAX_MASK_RENDER_CHARS);
        let masks = chars.inspect(|_| count_press_work()).count();
        let at = masks * PASSWORD_MASK_STR.len();
        return at..at;
    };
    let after = byte + composition.len();
    match byte.cmp(&composition.start) {
        Ordering::Less => byte..byte,
        Ordering::Equal => byte..after,
        Ordering::Greater => after..after,
    }
}

impl<'a> FieldText<'a> {
    fn new(fcs: &'a FormControlState) -> Self {
        let mut text = fcs.value();
        let caret = fcs.safe_cursor_pos();
        let ime = fcs.composition_text.as_deref().unwrap_or_default();
        let composition = (fcs.kind != FormControlKind::Password).then(|| caret..caret + ime.len());
        let painted = |byte| painted(&text, composition.as_ref(), byte);
        let (start, end) = fcs.safe_selection_range();
        let selection = painted(start).end..painted(end).start;
        let painted_caret = painted(caret).start;
        if composition.is_none() {
            text = PASSWORD_MASK_STR
                .repeat(text.chars().take(MAX_MASK_RENDER_CHARS).count())
                .into();
        } else if !ime.is_empty() {
            text.to_mut().insert_str(caret, ime);
        }
        Self {
            text,
            caret: painted_caret,
            selection,
            composition,
        }
    }
}

#[cfg(test)]
thread_local! {
    /// The work of a press on this thread: glyphs and masked characters read, positions
    /// looked up and graphemes seen.
    static PRESS_WORK: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

fn count_press_work() {
    #[cfg(test)]
    PRESS_WORK.set(PRESS_WORK.get() + 1);
}

/// The advances of a line, summed up once for the x of its byte positions.
struct LineOffsets {
    rtl: bool,
    /// The glyph clusters by ascending byte.
    clusters: Vec<Cluster>,
}

struct Cluster {
    /// Where it starts in the line.
    byte: usize,
    advance: f32,
    /// The advances of this cluster and of those before it, or for RTL after it.
    sum: f32,
}

impl LineOffsets {
    /// Glyph clusters use absolute byte indices within this line, even after
    /// a face change. Never reshape a prefix: it can change kerning and ligatures.
    fn new(shaped: &ShapedTextWithFonts, line: &str) -> Self {
        let mut glyphs: Vec<(usize, f32)> = shaped
            .runs
            .iter()
            .flat_map(|r| &r.glyphs)
            .inspect(|_| count_press_work())
            .map(|glyph| (glyph.cluster as usize, glyph.x_advance))
            .collect();
        let rtl = match (glyphs.first(), glyphs.last()) {
            (Some(a), Some(b)) if a.0 != b.0 => a.0 > b.0,
            _ => matches!(
                elidex_text::first_strong_direction(line),
                elidex_text::ParagraphLevel::Rtl
            ),
        };
        // In the order of the sums. A stable sort keeps the glyphs of a cluster in order.
        glyphs.sort_by(|a, b| if rtl { b.0.cmp(&a.0) } else { a.0.cmp(&b.0) });
        let mut sum = 0.0;
        let mut clusters: Vec<Cluster> = glyphs
            .chunk_by(|a, b| a.0 == b.0)
            .map(|cluster| {
                let mut advance = 0.0;
                for &(_, x_advance) in cluster {
                    advance += x_advance;
                    sum += x_advance;
                }
                let byte = cluster[0].0;
                Cluster { byte, advance, sum }
            })
            .collect();
        if rtl {
            clusters.reverse();
        }
        Self { rtl, clusters }
    }

    /// The x of `byte` from the start of `line`.
    fn at(&self, line: &str, byte: usize) -> f32 {
        count_press_work();
        let next = self.clusters.partition_point(|c| c.byte < byte);
        let before = self.clusters[..next].last();
        let after = self.clusters.get(next);
        let x = if self.rtl { after } else { before }.map_or(0.0, |c| c.sum);
        // A ligature can span several editing boundaries.
        let start = before.map_or(0, |c| c.byte);
        let end = after.map_or(line.len(), |c| c.byte);
        if byte == end || byte == 0 {
            return x;
        }
        // The sum above includes the whole cluster for LTR and none for RTL.
        // Move back by the share following the caret in logical order.
        let mut remaining = 0.0;
        let mut total = 0.0;
        for (index, grapheme) in line[start..end].grapheme_indices(true) {
            count_press_work();
            total += 1.0;
            if start + index + grapheme.len() > byte {
                remaining += 1.0;
            }
        }
        let correction = before.map_or(0.0, |c| c.advance) * (remaining / total);
        if self.rtl {
            x + correction
        } else {
            x - correction
        }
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

/// A visible line of a field.
struct FieldLine {
    /// Its part of [`FieldText::text`], without the newline.
    bytes: Range<usize>,
    shaped: ShapedTextWithFonts,
    offsets: LineOffsets,
    /// Where its text starts on the baseline, with the scroll of the field.
    origin: Point,
    /// The width of the field, and the height for the caret and the selection.
    rect: Rect,
}

/// The visible lines of a field, for its painting and for the positions in it.
struct FieldLayout<'a> {
    field: FieldText<'a>,
    lines: Vec<FieldLine>,
    /// Whether `word-spacing` or `letter-spacing` is negative. An advance can then be
    /// negative too, so x can go back and forth in a line.
    has_negative_spacing: bool,
}

impl<'a> FieldLayout<'a> {
    /// Shape each visible line once.
    fn new(
        content: &Rect,
        fcs: &'a FormControlState,
        style: &ComputedStyle,
        font_db: &FontDatabase,
    ) -> Self {
        let field = FieldText::new(fcs);
        let multiline = fcs.kind == FormControlKind::TextArea;
        let height = if multiline {
            style.font_size * 1.2
        } else {
            content.size.height
        };
        let mut lines = Vec::new();
        let mut start = 0;
        for (top, line) in field_lines(&field.text, multiline, content, height) {
            let Some(shaped) = shape_label(font_db, style, line) else {
                break;
            };
            let rect = Rect::new(
                content.origin.x,
                top,
                content.size.width,
                height.min(content.bottom() - top),
            );
            let origin = text_origin(&rect, fcs, shaped.metrics.ascent);
            if multiline && origin.y > content.bottom() {
                break;
            }
            let bytes = start..start + line.len();
            start = bytes.end + 1;
            let offsets = LineOffsets::new(&shaped, line);
            lines.push(FieldLine {
                bytes,
                shaped,
                offsets,
                origin,
                rect,
            });
        }
        let is_negative = |spacing: Option<f32>| spacing.is_some_and(|spacing| spacing < 0.);
        Self {
            field,
            lines,
            has_negative_spacing: is_negative(style.word_spacing)
                || is_negative(style.letter_spacing),
        }
    }

    /// The x of a byte position of the painted text, or of the end of the line next to it.
    fn x(&self, line: &FieldLine, byte: usize) -> f32 {
        let Range { start, end } = line.bytes;
        let text = &self.field.text[start..end];
        line.origin.x + line.offsets.at(text, byte.clamp(start, end) - start)
    }

    /// The left edge and the width of the part of `range` in the line.
    fn span(&self, line: &FieldLine, range: &Range<usize>) -> Option<(f32, f32)> {
        if range.is_empty() || range.end <= line.bytes.start || range.start >= line.bytes.end {
            return None;
        }
        let (a, b) = (self.x(line, range.start), self.x(line, range.end));
        Some((a.min(b), (b - a).abs()))
    }

    /// The x of the caret if it is in this line.
    fn caret_x(&self, line: &FieldLine) -> Option<f32> {
        let caret = self.field.caret;
        (line.bytes.start..=line.bytes.end)
            .contains(&caret)
            .then(|| self.x(line, caret))
    }

    /// The grapheme cluster boundary of the value that is painted nearest to `point`, in the
    /// line at its height or else the nearest visible one. `None` without a visible line.
    fn position_at(&self, fcs: &FormControlState, point: Point) -> Option<usize> {
        let above = |line: &&FieldLine| line.rect.origin.y <= point.y;
        let line = self.lines.iter().rfind(above).or(self.lines.first())?;
        let value = fcs.value();
        let composition = self.field.composition.as_ref();
        let part = match composition {
            Some(ime) => {
                let unpainted = |byte: usize| byte - ime.len().min(byte.saturating_sub(ime.start));
                unpainted(line.bytes.start)..unpainted(line.bytes.end)
            }
            None => 0..value.len(),
        };
        let clusters = value[part.clone()].grapheme_indices(true);
        let ends = clusters.map(|(index, cluster)| part.start + index + cluster.len());
        let boundaries: Vec<usize> = std::iter::once(part.start).chain(ends).collect();
        let xs = |byte| {
            let painted = painted(&value, composition, byte);
            (self.x(line, painted.start), self.x(line, painted.end))
        };
        // Without a negative spacing, x only grows with the position in a line or only
        // shrinks, so the nearest is next to where x passes the point. A password has no
        // spacing behind its last mask, so its last boundary is looked at apart.
        let mut ordered = &boundaries[..];
        let candidates = if self.has_negative_spacing && composition.is_some() {
            0..boundaries.len()
        } else {
            if self.has_negative_spacing {
                let start = |byte| painted(&value, composition, byte).start;
                let end = start(part.end);
                ordered = &boundaries[..boundaries.partition_point(|&byte| start(byte) < end)];
            }
            let last = ordered.last();
            let goes_left = last.is_some_and(|&byte| xs(byte).1 < xs(part.start).0);
            let next = ordered.partition_point(|&byte| {
                let (x, _) = xs(byte);
                if goes_left {
                    x > point.x
                } else {
                    x < point.x
                }
            });
            next.saturating_sub(1)..ordered.len().min(next + 1)
        };
        let distance = |byte| {
            let (a, b) = xs(byte);
            (a.min(b) - point.x).max(point.x - a.max(b)).max(0.)
        };
        boundaries[candidates]
            .iter()
            .chain(boundaries.last())
            .copied()
            .min_by(|&a, &b| distance(a).total_cmp(&distance(b)))
    }
}

/// Run `read` with the layout of a text field, as it is painted. `None` for another entity.
fn with_field_layout<R>(
    dom: &EcsDom,
    font_db: &FontDatabase,
    entity: Entity,
    read: impl FnOnce(&FieldLayout<'_>, &FormControlState) -> R,
) -> Option<R> {
    let world = dom.world();
    let fcs = world.get::<&FormControlState>(entity).ok()?;
    if !fcs.kind.has_selectable_text() {
        return None;
    }
    let lb = world.get::<&LayoutBox>(entity).ok()?;
    let style = world.get::<&ComputedStyle>(entity).ok()?;
    let layout = FieldLayout::new(&lb.content, &fcs, &style, font_db);
    Some(read(&layout, &fcs))
}

/// The byte position in the value of a text field that is painted nearest to `point`, in the
/// coordinates of its `LayoutBox`: always a grapheme cluster boundary.
#[must_use]
pub fn text_field_position_at(
    dom: &EcsDom,
    font_db: &FontDatabase,
    entity: Entity,
    point: Point,
) -> Option<usize> {
    with_field_layout(dom, font_db, entity, |layout, fcs| {
        layout.position_at(fcs, point)
    })?
}

/// The caret of a text field in its line, measured from the start of the line without the
/// scroll of the field.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FieldCaret {
    pub left: f32,
    pub right: f32,
    /// The right edge of the line, with room for a caret behind its text.
    pub line_right: f32,
}

/// Where the caret of a text field is. `None` if its line is not visible.
#[must_use]
pub fn text_field_caret(
    dom: &EcsDom,
    font_db: &FontDatabase,
    entity: Entity,
) -> Option<FieldCaret> {
    with_field_layout(dom, font_db, entity, |layout, _| {
        layout.lines.iter().find_map(|line| {
            let left = layout.caret_x(line)? - line.origin.x;
            Some(FieldCaret {
                left,
                right: left + CARET_WIDTH,
                line_right: line.shaped.total_advance + CARET_WIDTH,
            })
        })
    })?
}

/// Emit text input, password or textarea.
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
    let layout = FieldLayout::new(content, fcs, style, font_db);
    let field = &layout.field;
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
    }
    for line in &layout.lines {
        if let Some((left, width)) = layout.span(line, &field.selection) {
            dl.push(DisplayItem::SolidRect {
                rect: content_vspan_rect(&line.rect, left, width),
                color: SELECTION_COLOR,
            });
        }
        let origin = line.origin;
        emit_horizontal(
            &line.shaped,
            origin,
            style.font_size,
            style.color,
            font_db,
            dl,
        );
        let composition = field.composition.as_ref();
        if let Some((left, width)) = composition.and_then(|range| layout.span(line, range)) {
            dl.push(DisplayItem::SolidRect {
                rect: Rect::new(left, origin.y + 2., width, 1.),
                color: style.color,
            });
        }
        if let Some(x) = layout.caret_x(line).filter(|_| is_focused && caret_visible) {
            dl.push(DisplayItem::SolidRect {
                rect: content_vspan_rect(&line.rect, x, CARET_WIDTH),
                color: style.color,
            });
        }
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

/// Emit a select element: the label of the selected option + dropdown arrow.
fn emit_select(
    lb: &LayoutBox,
    selected_text: &str,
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
