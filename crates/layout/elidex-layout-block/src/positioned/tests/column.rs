use super::*;
use elidex_form::FormControlState;

#[test]
fn column_selection_and_inline_collection_agree_on_controls() {
    use crate::inline::{inline_child, InlineChild};
    let mut dom = EcsDom::new();
    let container = elem(&mut dom, "div");
    let block = elem(&mut dom, "div");
    assert!(dom.append_child(container, block));
    for column in 0..2 {
        dom.fragment_tree_mut().push_box(
            block,
            container,
            column,
            elidex_ecs::BoxFragment::from(&LayoutBox::default()),
            true,
        );
    }
    for (tag, kind, open) in [
        ("button", InlineChild::Atomic, false),
        ("output", InlineChild::Inline, true),
    ] {
        let child = elem(&mut dom, tag);
        assert!(dom.append_child(block, child));
        let style = ComputedStyle {
            display: Display::Inline,
            ..Default::default()
        };
        let control = FormControlState::from_element(tag, &Attributes::default()).unwrap();
        dom.world_mut()
            .insert(child, (style.clone(), control))
            .unwrap();
        assert_eq!(inline_child(&dom, child, &style), kind);
        let place = column_of(&dom, ColumnPart::Node(child), container).unwrap();
        assert_eq!((place.block, place.column, place.is_open), (block, 1, open));
    }
}
