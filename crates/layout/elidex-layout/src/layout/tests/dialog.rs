use super::*;

#[test]
fn ua_dialog_only_open_has_a_box_and_short_text_stays_narrow() {
    let (mut dom, _, _, body) = build_styled_dom();
    let dialog = dom.create_element_ownerless_fixture("dialog", Attributes::default());
    let child = dom.create_element_ownerless_fixture("div", Attributes::default());
    let text = dom.create_text_ownerless_fixture("123");
    dom.append_child(body, dialog);
    dom.append_child(dialog, child);
    dom.append_child(child, text);
    let fonts = FontDatabase::from_fixture(include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../core/elidex-render/tests/fixtures/digits.ttf"
    )));
    let viewport = Size::new(800.0, 600.0);
    let layout = |dom: &mut EcsDom| {
        elidex_style::resolve_styles(dom, &[], viewport);
        layout_tree(dom, viewport, &fonts);
    };
    layout(&mut dom);
    let closed = screen_content_extent(&dom);
    for node in [dialog, child] {
        assert!(dom.world().get::<&LayoutBox>(node).is_err());
    }

    dom.set_attribute(dialog, "open", "");
    layout(&mut dom);
    let width = get_layout(&dom, dialog).content.size.width;
    assert!(width > 0.0 && width < 200.0, "short dialog width {width}");
    assert!(get_layout(&dom, child).content.size.height > 0.0);
    assert!(get_layout(&dom, body).content.size.height.abs() < f32::EPSILON);

    assert!(screen_content_extent(&dom).height > closed.height);

    dom.remove_attribute(dialog, "open");
    layout(&mut dom);
    assert_eq!(
        dom.world().get::<&ComputedStyle>(dialog).unwrap().display,
        Display::None
    );
    for node in [dialog, child] {
        assert!(dom.world().get::<&LayoutBox>(node).is_err());
    }
    assert_eq!(screen_content_extent(&dom), closed);
}
