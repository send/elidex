//! `display: contents` on an element in an inline run (CSS Display 3 §2.5).

use super::inline_flow::env;
use super::*;
use elidex_plugin::InlineClientRects;

/// `aa <x>bbb bbb bbb</x> cc` in a span, with `x` as an element with `display: contents` or
/// not there at all: the span, and `x`.
fn page(with_element: bool) -> Option<(EcsDom, Entity, Option<Entity>)> {
    let (mut dom, parent, style, font_db) = setup_inline_test("")?;
    let element = |dom: &mut EcsDom, around: Entity, display| {
        let element = dom.create_element_ownerless_fixture("span", Attributes::default());
        let style = ComputedStyle {
            display,
            ..style.clone()
        };
        dom.world_mut().insert_one(element, style).unwrap();
        dom.append_child(around, element);
        element
    };
    let outer = element(&mut dom, parent, Display::Inline);
    let contents = with_element.then(|| {
        let before = dom.create_text_ownerless_fixture("aa ");
        dom.append_child(outer, before);
        element(&mut dom, outer, Display::Contents)
    });
    let texts: &[(&str, Entity)] = &match contents {
        Some(contents) => vec![("bbb bbb bbb", contents), (" cc", outer)],
        None => vec![("aa ", outer), ("bbb bbb bbb", outer), (" cc", outer)],
    };
    for &(text, around) in texts {
        let node = dom.create_text_ownerless_fixture(text);
        dom.append_child(around, node);
    }
    let width = measure_width(&font_db, "aa bbb b");
    let children = dom.composed_children(parent);
    layout_inline_context(
        &mut dom,
        &children,
        width,
        parent,
        Point::ZERO,
        &env(&font_db),
    );
    Some((dom, outer, contents))
}

#[test]
fn text_of_a_contents_element_counts_for_the_box_around_it() {
    let (Some((with, outer, Some(contents))), Some((without, plain, None))) =
        (page(true), page(false))
    else {
        return;
    };
    assert!(with.world().get::<&LayoutBox>(contents).is_err());
    assert!(with.world().get::<&InlineClientRects>(contents).is_err());
    let content = |dom: &EcsDom, node| dom.world().get::<&LayoutBox>(node).unwrap().content;
    let rects = |dom: &EcsDom, node| {
        let rects = dom.world().get::<&InlineClientRects>(node);
        rects.expect("more than one line").0.clone()
    };
    assert_eq!(content(&with, outer), content(&without, plain));
    assert_eq!(rects(&with, outer), rects(&without, plain));
}

#[test]
fn text_of_a_contents_element_keeps_the_element_and_its_style() {
    let mut dom = EcsDom::new();
    let parent = dom.create_element_ownerless_fixture("p", Attributes::default());
    let outer = dom.create_element_ownerless_fixture("span", Attributes::default());
    let contents = dom.create_element_ownerless_fixture("span", Attributes::default());
    let text = dom.create_text_ownerless_fixture("a");
    dom.append_child(parent, outer);
    dom.append_child(outer, contents);
    dom.append_child(contents, text);
    let style = ComputedStyle::default();
    dom.world_mut().insert_one(outer, style.clone()).unwrap();
    dom.world_mut()
        .insert_one(
            contents,
            ComputedStyle {
                display: Display::Contents,
                font_size: 40.0,
                ..style.clone()
            },
        )
        .unwrap();
    let runs = collect_styled_runs(&dom, &[outer], &style, parent);
    assert_eq!(runs.len(), 1);
    assert_eq!(runs[0].entity, contents);
    assert_eq!(runs[0].box_element, outer);
    assert_eq!(runs[0].font_size, 40.0);
}
