//! Style starts from the Document root and from nothing else.

use super::*;
use elidex_ecs::ListItemMarker;

/// A World with trees that are not rendered, and with a rendered Document or without.
fn world(rendered: bool) -> (EcsDom, [Entity; 4]) {
    let mut dom = EcsDom::new();
    let unrendered = dom.create_unrendered_trees_fixture();
    if rendered {
        let document = dom.create_document_root();
        let div = dom.create_element_ownerless_fixture("div", Attributes::default());
        assert!(dom.append_child(document, div));
    }
    (dom, unrendered)
}

#[test]
fn only_the_document_root_is_styled() {
    let css = parse_stylesheet(
        "html { overflow: hidden } li { display: list-item } li::before { content: 'x' }",
        Origin::Author,
    );
    for rendered in [true, false] {
        let (mut dom, unrendered) = world(rendered);
        let children = unrendered.map(|e| dom.children(e));
        let overflow = resolve_styles(&mut dom, &[&css], Size::new(800.0, 600.0));
        assert_eq!(overflow, ViewportOverflow::default(), "{rendered}");
        for (e, before) in unrendered.into_iter().zip(children) {
            assert!(dom.world().get::<&ComputedStyle>(e).is_err(), "{rendered}");
            assert_eq!(dom.children(e), before, "no pseudo-element, {rendered}");
        }
    }
}

#[test]
fn only_the_document_root_gets_generated_content() {
    for rendered in [true, false] {
        let (mut dom, unrendered) = world(rendered);
        for e in unrendered {
            let style = ComputedStyle {
                display: Display::ListItem,
                ..Default::default()
            };
            dom.world_mut().insert_one(e, style).unwrap();
        }
        crate::resolve_generated_content(&mut dom);
        for e in unrendered {
            assert!(dom.world().get::<&ListItemMarker>(e).is_err(), "{rendered}");
        }
    }
}

#[test]
fn only_the_document_root_gives_its_overflow_to_the_viewport() {
    let (mut dom, [html, ..]) = world(true);
    let style = ComputedStyle {
        overflow_x: elidex_plugin::Overflow::Hidden,
        overflow_y: elidex_plugin::Overflow::Hidden,
        ..Default::default()
    };
    dom.world_mut().insert_one(html, style).unwrap();
    let overflow = resolve_styles(&mut dom, &[], Size::new(800.0, 600.0));
    assert_eq!(overflow, ViewportOverflow::default());
}
