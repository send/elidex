use super::{
    rendered_inline_items,
    RenderedInline::{Box, Break, Text},
};
use elidex_ecs::{Attributes, EcsDom, Entity, PseudoElementMarker, TextContent};
use elidex_plugin::{ComputedStyle, Display, Position, TextTransform, Visibility, WhiteSpace};

fn parent(dom: &mut EcsDom) -> Entity {
    dom.create_element_ownerless_fixture("p", Attributes::default())
}

fn element(dom: &mut EcsDom, parent: Entity, name: &str, style: ComputedStyle) -> Entity {
    let node = dom.create_element_ownerless_fixture(name, Attributes::default());
    assert!(dom.append_child(parent, node));
    dom.world_mut().insert_one(node, style).unwrap();
    node
}

fn text(dom: &mut EcsDom, parent: Entity, data: &str) -> Entity {
    let node = dom.create_text_ownerless_fixture(data);
    assert!(dom.append_child(parent, node));
    node
}

#[test]
fn select_source_after_collapse_and_expansion_in_the_surrounding_context() {
    let mut dom = EcsDom::new();
    let p = parent(&mut dom);
    let before = text(&mut dom, p, "a");
    let span = element(
        &mut dom,
        p,
        "span",
        ComputedStyle {
            display: Display::Inline,
            text_transform: TextTransform::Uppercase,
            ..Default::default()
        },
    );
    let source = text(&mut dom, span, "  ß  ");
    let after = text(&mut dom, p, "  c ");
    let children = [before, span, after];
    assert_eq!(
        rendered_inline_items(&dom, p, &children, |node| node == source),
        [Text(source, " SS ".into())]
    );
    assert_eq!(
        rendered_inline_items(&dom, p, &children, |_| true),
        [
            Text(before, "a".into()),
            Text(source, " SS ".into()),
            Text(after, "c".into())
        ]
    );
}

#[test]
fn br_and_block_end_remove_collapsible_spaces_but_keep_soft_hyphens() {
    let mut dom = EcsDom::new();
    let p = parent(&mut dom);
    let a = text(&mut dom, p, " a\u{ad}b ");
    let br = element(
        &mut dom,
        p,
        "br",
        ComputedStyle {
            display: Display::Inline,
            ..Default::default()
        },
    );
    let b = text(&mut dom, p, " c   d ");
    let empty = text(&mut dom, p, " ");
    assert_eq!(
        rendered_inline_items(&dom, p, &[a, br, b, empty], |_| true),
        [Text(a, "a\u{ad}b".into()), Break(br), Text(b, "c d".into())]
    );
}

#[test]
fn preserve_spaces_and_distinguish_a_literal_newline_from_br() {
    for white_space in [WhiteSpace::Pre, WhiteSpace::PreWrap] {
        let mut dom = EcsDom::new();
        let p = parent(&mut dom);
        dom.world_mut()
            .insert_one(
                p,
                ComputedStyle {
                    white_space,
                    ..Default::default()
                },
            )
            .unwrap();
        let source = text(&mut dom, p, " x\n  ");
        assert_eq!(
            rendered_inline_items(&dom, p, &[source], |_| true),
            [Text(source, " x\n  ".into())]
        );
    }
}

#[test]
fn atomic_boxes_interrupt_collapse_but_absolute_placeholders_do_not() {
    let mut dom = EcsDom::new();
    let p = parent(&mut dom);
    let a = text(&mut dom, p, "a ");
    let atomic = element(
        &mut dom,
        p,
        "span",
        ComputedStyle {
            display: Display::InlineBlock,
            ..Default::default()
        },
    );
    let b = text(&mut dom, p, " b ");
    let abs = element(
        &mut dom,
        p,
        "span",
        ComputedStyle {
            position: Position::Absolute,
            ..Default::default()
        },
    );
    assert_eq!(
        rendered_inline_items(&dom, p, &[a, atomic, b, abs], |_| true),
        [
            Text(a, "a ".into()),
            Box(atomic),
            Text(b, " b".into()),
            Box(abs)
        ]
    );
}

#[test]
fn omit_generated_text_and_keep_visible_descendants_of_hidden_inline_boxes() {
    let mut dom = EcsDom::new();
    let p = parent(&mut dom);
    let inline = ComputedStyle {
        display: Display::Inline,
        ..Default::default()
    };
    let pseudo = element(&mut dom, p, "span", inline.clone());
    dom.world_mut()
        .insert(
            pseudo,
            (PseudoElementMarker, TextContent("generated".into())),
        )
        .unwrap();
    let hidden = element(
        &mut dom,
        p,
        "span",
        ComputedStyle {
            visibility: Visibility::Hidden,
            ..inline.clone()
        },
    );
    text(&mut dom, hidden, "hidden");
    let visible = element(&mut dom, hidden, "span", inline);
    let source = text(&mut dom, visible, "visible");
    assert_eq!(
        rendered_inline_items(&dom, p, &[pseudo, hidden], |_| true),
        [Text(source, "visible".into())]
    );
}
