use super::*;
use elidex_ecs::{Attributes, EcsDom};
use elidex_form::SelectOption;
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
    state.set_cursor("Aあ漢B".len());
    state.set_selection(1, "Aあ漢".len());
    let mut dl = DisplayList::default();
    emit_text_input(&lb, &state, &style, &db, &mut dl, true, true);
    let x = kana_x(&dl);
    assert!(dl
        .iter()
        .any(|item| matches!(item, DisplayItem::SolidRect{rect,color}
        if *color == SELECTION_COLOR && rect.origin.x == x && rect.size.width == 16.)));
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
    state.set_selection(3, 6);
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
