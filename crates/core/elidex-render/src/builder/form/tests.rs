use super::*;
use elidex_ecs::{Attributes, EcsDom};
use elidex_form::{SelectOption, SelectionDirection};
use elidex_plugin::ListStyleType;

const LATIN: &[u8] = include_bytes!("../../../../../text/elidex-shaping/tests/fixtures/latin.ttf");
const KANA: &[u8] = include_bytes!("../../../../../text/elidex-shaping/tests/fixtures/kana.ttf");

fn fixture() -> (FontDatabase, ComputedStyle, LayoutBox) {
    let db = FontDatabase::from_fixtures(&[LATIN, KANA], "Straße Å");
    let style = ComputedStyle {
        font_family: vec!["serif".into(), "Kana".into()],
        font_size: 10.,
        list_style_type: ListStyleType::Decimal,
        ..Default::default()
    };
    let lb = LayoutBox {
        content: Rect::new(0., 0., 100., 30.),
        ..Default::default()
    };
    (db, style, lb)
}

fn kana_x(dl: &DisplayList) -> f32 {
    dl.iter()
        .find_map(|item| match item {
            DisplayItem::Text { glyphs, font, .. } if font.data.data() == KANA => {
                assert_eq!(glyphs[0].glyph_id, 2);
                Some(glyphs[0].position.x)
            }
            _ => None,
        })
        .expect("あ must use Kana")
}

#[test]
fn fallback_value_and_caret() {
    let (db, style, lb) = fixture();
    let mut state = FormControlState::from_element("input", &Attributes::default()).unwrap();
    state.set_value("Aあ漢B".into());
    state.set_selection_range(1, "Aあ漢".len(), SelectionDirection::None);
    let mut dl = DisplayList::default();
    emit_text_input(&lb, &state, &style, &db, &mut dl, true, true);
    let x = kana_x(&dl);
    assert!(dl
        .iter()
        .any(|item| matches!(item, DisplayItem::SolidRect{rect,color}
        if *color == SELECTION_COLOR && rect.origin.x == x && rect.size.width == 16.)));
    state.set_cursor("Aあ漢B".len());
    let mut dl = DisplayList::default();
    emit_text_input(&lb, &state, &style, &db, &mut dl, true, true);
    assert!(dl
        .iter()
        .any(|item| matches!(item, DisplayItem::SolidRect{rect,..}
        if rect.origin.x == 26. && rect.size.width == CARET_WIDTH)));
}

#[test]
fn fallback_button() {
    let (db, style, lb) = fixture();
    let mut dl = DisplayList::default();
    emit_button(&lb, "あ", &style, &db, &mut dl);
    assert_eq!(kana_x(&dl), 46.);
}

#[test]
fn fallback_select() {
    let (db, style, lb) = fixture();
    let mut state = FormControlState::from_element("select", &Attributes::default()).unwrap();
    let mut dom = EcsDom::new();
    state.options.push(SelectOption {
        entity: dom.create_element_ownerless_fixture("option", Attributes::default()),
        text: "あ".into(),
        value: "a".into(),
        disabled: false,
        group: None,
        selected: true,
    });
    state.selected_index = 0;
    let mut dl = DisplayList::default();
    emit_select(&lb, &state, &style, &db, &mut dl);
    assert_eq!(kana_x(&dl), 0.);
}

#[test]
fn fallback_marker() {
    let (db, style, lb) = fixture();
    let mut dl = DisplayList::default();
    super::super::paint::emit_list_marker_with_counter(lb.content, &style, "あ", &db, &mut dl);
    assert!(kana_x(&dl) < -8.);
}

#[test]
fn fallback_textarea_composition_uses_kerned_pen_on_second_line() {
    let (db, style, lb) = fixture();
    let mut state = FormControlState::from_element("textarea", &Attributes::default()).unwrap();
    state.set_value("A\nい".into());
    state.set_cursor("A\nい".len());
    state.scroll_offset_x = 1.;
    state.composition_text = Some("あ".into());
    let mut dl = DisplayList::default();
    emit_text_input(&lb, &state, &style, &db, &mut dl, true, true);
    // In the fixture, い before あ advances 6px instead of 8px.
    let rects: Vec<_> = dl
        .iter()
        .filter_map(|item| match item {
            DisplayItem::SolidRect { rect, .. } => Some(*rect),
            _ => None,
        })
        .collect();
    assert_eq!(
        rects,
        [Rect::new(5., 22., 8., 1.), Rect::new(5., 12., 1., 12.)]
    );
}

#[test]
fn fallback_password_masks_value_and_scrolls_caret() {
    let (db, style, lb) = fixture();
    let mut attrs = Attributes::default();
    attrs.set("type", "password");
    let mut state = FormControlState::from_element("input", &attrs).unwrap();
    state.placeholder = "あ".into();
    let mut dl = DisplayList::default();
    emit_text_input(&lb, &state, &style, &db, &mut dl, false, false);
    assert_eq!(kana_x(&dl), 0.);
    state.set_value("あB".into());
    state.set_cursor("あ".len());
    state.scroll_offset_x = 2.;
    let mut dl = DisplayList::default();
    emit_text_input(&lb, &state, &style, &db, &mut dl, true, true);
    // Both fixtures lack the bullet. Only masked .notdef glyphs may appear.
    assert!(dl
        .iter()
        .any(|item| matches!(item, DisplayItem::Text{glyphs,..}
        if glyphs.len() == 2 && glyphs.iter().all(|g| g.glyph_id == 0))));
    assert!(dl
        .iter()
        .any(|item| matches!(item, DisplayItem::SolidRect{rect,..}
        if rect.origin.x == 5. && rect.size.width == CARET_WIDTH)));
}

#[test]
fn fallback_rtl_caret_uses_visual_face_order() {
    let (db, style, lb) = fixture();
    let mut state = FormControlState::from_element("input", &Attributes::default()).unwrap();
    state.set_value("אבג".into());
    state.set_cursor("א".len());
    let mut dl = DisplayList::default();
    emit_text_input(&lb, &state, &style, &db, &mut dl, true, true);
    assert!(dl
        .iter()
        .any(|item| matches!(item, DisplayItem::SolidRect{rect,..}
        if rect.origin.x == 13. && rect.size.width == CARET_WIDTH)));
}

#[test]
fn empty_focused_input_has_a_caret() {
    let (db, style, lb) = fixture();
    let state = FormControlState::from_element("input", &Attributes::default()).unwrap();
    let mut dl = DisplayList::default();
    emit_text_input(&lb, &state, &style, &db, &mut dl, true, true);
    assert!(
        matches!(dl.0.as_slice(), [DisplayItem::SolidRect { rect, .. }]
        if *rect == Rect::new(0.,0.,CARET_WIDTH,30.))
    );
}

#[test]
fn empty_focused_input_has_a_caret_over_its_placeholder() {
    let (db, style, lb) = fixture();
    let mut state = FormControlState::from_element("input", &Attributes::default()).unwrap();
    state.placeholder = "あ".into();
    let mut dl = DisplayList::default();
    emit_text_input(&lb, &state, &style, &db, &mut dl, true, true);
    assert_eq!(kana_x(&dl), 0.);
    assert!(
        matches!(dl.0.as_slice(), [DisplayItem::Text { .. }, DisplayItem::SolidRect { rect, .. }]
        if *rect == Rect::new(0.,0.,CARET_WIDTH,30.))
    );
    for (is_focused, caret_visible) in [(true, false), (false, true)] {
        let mut dl = DisplayList::default();
        emit_text_input(&lb, &state, &style, &db, &mut dl, is_focused, caret_visible);
        assert!(matches!(dl.0.as_slice(), [DisplayItem::Text { .. }]));
    }
}

#[test]
fn empty_middle_line_has_a_caret() {
    let (db, style, mut lb) = fixture();
    lb.content.size.height = 40.;
    let mut state = FormControlState::from_element("textarea", &Attributes::default()).unwrap();
    state.set_value("a\n\nb".into());
    state.set_cursor(2);
    let mut dl = DisplayList::default();
    emit_text_input(&lb, &state, &style, &db, &mut dl, true, true);
    assert!(
        matches!(dl.0.as_slice(), [DisplayItem::Text {..}, DisplayItem::SolidRect { rect, .. }, DisplayItem::Text {..}]
        if *rect == Rect::new(0.,12.,CARET_WIDTH,12.))
    );
}

#[test]
fn selection_and_caret_inside_one_ligature() {
    let (db, style, lb) = fixture();
    let mut state = FormControlState::from_element("input", &Attributes::default()).unwrap();
    state.set_value("あいう".into());
    state.set_cursor(6);
    state.set_selection_range(3, 6, SelectionDirection::None);
    let mut dl = DisplayList::default();
    emit_text_input(&lb, &state, &style, &db, &mut dl, true, true);
    // The Kana fixture replaces three graphemes with one 8px glyph.
    assert!(matches!(dl.0.as_slice(), [
        DisplayItem::SolidRect {rect: selection, color: SELECTION_COLOR},
        DisplayItem::Text {glyphs, ..},
        DisplayItem::SolidRect {rect: caret, ..},
    ] if glyphs.len() == 1
        && (selection.origin.x - 8. / 3.).abs() < 0.001
        && (selection.size.width - 8. / 3.).abs() < 0.001
        && (caret.origin.x - 16. / 3.).abs() < 0.001));
}

#[test]
fn textarea_only_passes_visible_lines_to_shaping() {
    let text = format!("A\n{}", "A".repeat(4096));
    let content = Rect::new(0., 5., 100., 12.);
    assert!(field_lines(&text, true, &content, 12.).eq([(5., "A")]));
}

fn field(kind: FormControlKind, value: &str) -> FormControlState {
    let mut state = FormControlState::default();
    state.kind = kind;
    state.set_value(value.into());
    state
}

fn boundaries(value: &str) -> Vec<usize> {
    let starts = value.grapheme_indices(true).map(|(index, _)| index);
    starts.chain([value.len()]).collect()
}

/// The point at which each cluster boundary is painted gives that boundary, and points from
/// left to right give the boundaries of the line in order and nothing else.
fn check_positions(state: &FormControlState, is_rtl: bool) {
    let (db, style, _) = fixture();
    let content = Rect::new(7., 3., 100., 60.);
    let layout = FieldLayout::new(&content, state, &style, &db);
    let value = state.value();
    let composition = layout.field.composition.as_ref();
    let mut all = Vec::new();
    for line in &layout.lines {
        let y = line.rect.origin.y + 1.;
        let mut in_line: Vec<usize> = Vec::new();
        for byte in boundaries(&value) {
            let at = painted(&value, composition, byte);
            if at.end < line.bytes.start || at.start > line.bytes.end {
                continue;
            }
            for at in [at.start, at.end] {
                let point = Point::new(layout.x(line, at), y);
                assert_eq!(layout.position_at(state, point), Some(byte), "{value}");
            }
            in_line.push(byte);
        }
        let mut seen: Vec<usize> = (-200_i16..1000)
            .map(|x| Point::new(f32::from(x) / 4., y))
            .map(|point| layout.position_at(state, point).unwrap())
            .collect();
        seen.dedup();
        if is_rtl {
            seen.reverse();
        }
        assert_eq!(seen, in_line, "{value}");
        all.extend(in_line);
    }
    assert_eq!(all, boundaries(&value));
}

#[test]
fn points_and_positions_agree() {
    use FormControlKind::{Password, TextArea, TextInput};
    for (kind, value) in [
        (TextInput, ""),
        (TextInput, "Straße Å"),
        (TextInput, "Aあ漢B"),
        // One glyph for three clusters.
        (TextInput, "あいうA"),
        (TextInput, "e\u{301}x"),
        (TextInput, "a👨\u{200d}👩\u{200d}👧b"),
        (Password, "aあe\u{301}👨\u{200d}👩b"),
        (TextArea, "A\nいあ\n\nStr"),
    ] {
        let mut state = field(kind, value);
        check_positions(&state, false);
        state.scroll_offset_x = 5.;
        check_positions(&state, false);
    }
    check_positions(&field(TextInput, "אבג"), true);
}

/// The x of the boundaries goes forward and back, so none of them is found by halving.
#[test]
fn negative_spacing_finds_the_nearest_boundary() {
    let (db, style, lb) = fixture();
    for (value, word_spacing, letter_spacing) in
        [("A A", Some(-16.), None), ("AAA", None, Some(-12.))]
    {
        let style = ComputedStyle {
            word_spacing,
            letter_spacing,
            ..style.clone()
        };
        let state = field(FormControlKind::TextInput, value);
        let layout = FieldLayout::new(&lb.content, &state, &style, &db);
        let xs: Vec<f32> = (0..=3).map(|at| layout.x(&layout.lines[0], at)).collect();
        assert!(!xs.is_sorted(), "{xs:?}");
        assert!(!xs.iter().rev().is_sorted(), "{xs:?}");
        for (at, &x) in xs.iter().enumerate() {
            let found = layout.position_at(&state, Point::new(x, 1.));
            assert_eq!(found, Some(at), "{value} {xs:?}");
        }
    }
    let value = "A".repeat(30_000);
    let style = ComputedStyle {
        letter_spacing: Some(-0.1),
        ..style
    };
    let state = field(FormControlKind::TextInput, &value);
    let layout = FieldLayout::new(&lb.content, &state, &style, &db);
    for at in [0, value.len() / 2, value.len()] {
        let point = Point::new(layout.x(&layout.lines[0], at), 1.);
        assert_eq!(layout.position_at(&state, point), Some(at));
    }
}

/// A password has no spacing behind its last mask, so with a negative spacing only the
/// boundaries before that are in the order of x.
#[test]
fn a_password_with_negative_spacing_looks_at_its_last_boundary_apart() {
    let (db, style, lb) = fixture();
    let mask = shape_label(&db, &style, PASSWORD_MASK_STR).unwrap();
    let mask = mask.total_advance;
    let long = "a".repeat(MAX_MASK_RENDER_CHARS + 10);
    for value in ["", "a b漢cd", &long] {
        let state = field(FormControlKind::Password, value);
        let ends = boundaries(value);
        let end = painted(value, None, value.len());
        let before = ends.partition_point(|&byte| painted(value, None, byte) != end);
        // Less than a mask, more than a mask, and exactly a mask.
        for letter_spacing in [-mask / 4., -mask * 2., -mask] {
            let style = ComputedStyle {
                letter_spacing: Some(letter_spacing),
                ..style.clone()
            };
            let layout = FieldLayout::new(&lb.content, &state, &style, &db);
            let x = |byte| layout.x(&layout.lines[0], painted(value, None, byte).start);
            let xs: Vec<f32> = ends[..before].iter().map(|&byte| x(byte)).collect();
            let in_order = xs.windows(2).all(|w| {
                if letter_spacing == -mask {
                    w[0] == w[1]
                } else {
                    w[0] != w[1] && (w[1] < w[0]) == (letter_spacing < -mask)
                }
            });
            assert!(in_order, "{letter_spacing} {xs:?}");
            // Every boundary of a short value, the ends of a long one.
            let step = (value.len() / 16).max(1);
            for &byte in ends.iter().step_by(step).chain(ends.last()) {
                let at = x(byte);
                let found = layout.position_at(&state, Point::new(at, 1.)).unwrap();
                assert_eq!(x(found), at, "{letter_spacing} {byte} {found}");
                let alone = ends.iter().filter(|&&other| x(other) == at).count() == 1;
                assert!(!alone || found == byte, "{letter_spacing} {byte} {found}");
            }
            if letter_spacing > -mask {
                let far = Point::new(1e6, 1.);
                assert_eq!(layout.position_at(&state, far), Some(value.len()));
            }
        }
    }
}

#[test]
fn a_point_on_ime_text_gives_the_insertion_point() {
    for (kind, value, cursor, ime) in [
        (FormControlKind::TextInput, "Aい", 1, "ああS"),
        (FormControlKind::TextInput, "Aい", 0, "S"),
        (FormControlKind::TextInput, "Aい", 4, "ああS"),
        (FormControlKind::TextArea, "A\nいB", 5, "あ"),
        (FormControlKind::Password, "Aい", 1, "ああS"),
    ] {
        let mut state = field(kind, value);
        state.set_cursor(cursor);
        state.composition_text = Some(ime.into());
        check_positions(&state, false);
    }
}

#[test]
fn points_outside_the_lines_take_the_nearest_visible_line() {
    let (db, style, _) = fixture();
    let state = field(FormControlKind::TextArea, "A\nB\nAB\nA");
    // Room for two lines and the top of a third.
    let content = Rect::new(0., 20., 100., 27.);
    let layout = FieldLayout::new(&content, &state, &style, &db);
    assert_eq!(layout.lines.len(), 2);
    let at = |y| layout.position_at(&state, Point::new(99., y));
    assert_eq!(at(0.), Some(1));
    assert_eq!(at(31.), Some(1));
    assert_eq!(at(33.), Some(3));
    assert_eq!(at(500.), Some(3));
}

#[test]
fn a_masked_value_longer_than_the_painted_masks_ends_behind_them() {
    let (db, style, lb) = fixture();
    let value = "a".repeat(MAX_MASK_RENDER_CHARS + 10);
    let state = field(FormControlKind::Password, &value);
    for letter_spacing in [None, Some(-0.5)] {
        let style = ComputedStyle {
            letter_spacing,
            ..style.clone()
        };
        let layout = FieldLayout::new(&lb.content, &state, &style, &db);
        let far = Point::new(1e6, 1.);
        assert_eq!(layout.position_at(&state, far), Some(value.len()));
    }
}

/// A press does work in proportion to the clusters of the line.
#[test]
fn a_press_with_negative_spacing_is_linear_in_the_line() {
    use FormControlKind::{Password, TextInput};
    let (db, style, lb) = fixture();
    for (kind, unit, repeats, word_spacing, letter_spacing) in [
        (TextInput, "A A ", 200, Some(-1.), None),
        // One glyph for three clusters.
        (TextInput, "あいうA", 200, None, Some(-0.1)),
        // More characters than are painted as masks.
        (Password, "a", 5000, None, Some(-0.1)),
    ] {
        let style = ComputedStyle {
            word_spacing,
            letter_spacing,
            ..style.clone()
        };
        let work = |repeats| {
            let value = unit.repeat(repeats);
            let state = field(kind, &value);
            let before = PRESS_WORK.get();
            let layout = FieldLayout::new(&lb.content, &state, &style, &db);
            assert!(layout.has_negative_spacing);
            assert!(layout.position_at(&state, Point::new(50., 1.)).is_some());
            (PRESS_WORK.get() - before, boundaries(&value).len() - 1)
        };
        let (short, long) = (work(repeats), work(repeats * 4));
        for (done, clusters) in [short, long] {
            assert!(done <= 16 * clusters, "{unit}: {done} for {clusters}");
        }
        assert!(long.0 <= 5 * short.0, "{unit}: {short:?} {long:?}");
    }
}

#[test]
fn field_functions_read_the_components_of_the_control() {
    let (db, style, lb) = fixture();
    let mut dom = EcsDom::new();
    let input = dom.create_element_ownerless_fixture("input", Attributes::default());
    let mut state = field(FormControlKind::TextInput, "Aあ");
    state.scroll_offset_x = 3.;
    let position = |dom: &EcsDom, x| text_field_position_at(dom, &db, input, Point::new(x, 1.));
    assert_eq!(position(&dom, 1.), None);
    dom.world_mut().insert(input, (state, style, lb)).unwrap();
    assert_eq!(position(&dom, 90.), Some(4));
    assert_eq!(position(&dom, -9.), Some(0));
    let caret = text_field_caret(&dom, &db, input).unwrap();
    assert!(caret.left > 8.);
    assert_eq!(caret.right, caret.left + CARET_WIDTH);
    assert_eq!(caret.line_right, caret.right);
    dom.world_mut()
        .get::<&mut FormControlState>(input)
        .unwrap()
        .kind = FormControlKind::Checkbox;
    assert_eq!(position(&dom, 90.), None);
}
