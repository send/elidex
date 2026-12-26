use super::*;
use elidex_ecs::{Entity, MutationDispatcher, MutationEvent};
use elidex_form::{FormControlReconciler, FormControlState};
use elidex_plugin::{ComputedStyle, Display, LayoutBox};

struct FormDispatcher;

impl MutationDispatcher for FormDispatcher {
    fn dispatch(&mut self, event: &MutationEvent<'_>, dom: &mut EcsDom) {
        FormControlReconciler.handle(event, dom);
    }
}

fn form_with_input(input_type: &str) -> (EcsDom, Entity, Entity) {
    let mut dom = EcsDom::new();
    let _ = dom.set_mutation_dispatcher(Box::new(FormDispatcher));
    let root = dom.create_document_root();
    let form = dom.create_element_ownerless_fixture("form", Attributes::default());
    assert!(dom.append_child(root, form));
    let mut attrs = Attributes::default();
    attrs.set("type", input_type);
    let input = dom.create_element_ownerless_fixture("input", attrs);
    assert!(dom.append_child(form, input));
    for element in [form, input] {
        dom.world_mut()
            .insert(
                element,
                (
                    ComputedStyle {
                        display: Display::Block,
                        font_family: test_font_family_strings(),
                        ..Default::default()
                    },
                    LayoutBox {
                        content: Rect::new(0.0, 0.0, 100.0, 24.0),
                        ..Default::default()
                    },
                ),
            )
            .unwrap();
    }
    (dom, form, input)
}

fn assert_painted_label(dom: &EcsDom, fonts: &FontDatabase, label: &str) {
    let dl = build_display_list(dom, fonts);
    let actual: Vec<_> =
        dl.0.iter()
            .filter_map(|item| match item {
                DisplayItem::Text { glyphs, .. } => Some(glyphs.iter().map(|g| g.glyph_id)),
                _ => None,
            })
            .flatten()
            .collect();
    let font = fonts
        .query(TEST_FONT_FAMILIES, 400, fontdb::Style::Normal)
        .unwrap();
    let expected: Vec<_> = elidex_text::shape_text(fonts, font, 16.0, label)
        .into_iter()
        .flat_map(|run| run.glyphs.into_iter().map(|g| u32::from(g.glyph_id)))
        .collect();
    assert_eq!(actual, expected, "painted label should be {label:?}");
}

#[test]
fn dirty_input_button_paints_current_attribute() {
    let fonts = FontDatabase::new();
    for (kind, default) in [("submit", "Submit"), ("reset", "Reset")] {
        let (mut dom, _, input) = form_with_input("text");
        dom.world()
            .get::<&mut FormControlState>(input)
            .unwrap()
            .set_value("Go".into());
        assert!(dom.set_attribute(input, "type", kind).did_set);
        assert_painted_label(&dom, &fonts, "Go");
        assert!(dom.set_attribute(input, "value", "").did_set);
        assert_painted_label(&dom, &fonts, "");
        dom.remove_attribute(input, "value");
        assert_painted_label(&dom, &fonts, default);
        let state = dom.world().get::<&FormControlState>(input).unwrap();
        assert_eq!(state.value(), "Go");
        assert!(state.dirty_value);
    }
}

#[test]
fn input_button_type_change_updates_painted_label() {
    let fonts = FontDatabase::new();
    let (mut dom, _, input) = form_with_input("submit");
    assert!(dom.set_attribute(input, "type", "reset").did_set);
    assert_painted_label(&dom, &fonts, "Reset");
    assert!(dom.set_attribute(input, "type", "submit").did_set);
    assert_painted_label(&dom, &fonts, "Submit");
}

#[test]
fn form_reset_preserves_painted_input_button_label() {
    let fonts = FontDatabase::new();
    for (kind, default) in [("submit", "Submit"), ("reset", "Reset")] {
        let (mut dom, form, _) = form_with_input(kind);
        assert_painted_label(&dom, &fonts, default);
        assert!(elidex_form::reset_form(&mut dom, form).is_empty());
        assert_painted_label(&dom, &fonts, default);
    }
}
