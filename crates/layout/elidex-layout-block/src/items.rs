//! CSS Flexbox 1 §4 and CSS Grid 2 §6: runs of text form anonymous items.

mod text;
pub use text::{layout_children, layout_item, next_in_flow, TextItem};

use std::borrow::Cow;

use elidex_ecs::{EcsDom, Entity};
use elidex_plugin::{ComputedStyle, Display};

use crate::helpers::{is_text_node, text_sequence_has_content};

/// Whether children are grouped into flex or grid items.
#[must_use]
pub fn is_item_container(display: Display) -> bool {
    matches!(
        display,
        Display::Flex | Display::InlineFlex | Display::Grid | Display::InlineGrid
    )
}

/// Box children for flex/grid item grouping and stacking contexts. Preserve the generated pair
/// around projected content, including when a contents slot is transparent.
#[must_use]
pub fn item_children(dom: &EcsDom, parent: Entity) -> Vec<Entity> {
    fn direct(dom: &EcsDom, parent: Entity) -> Vec<Entity> {
        if elidex_form::is_drop_down_select(dom, parent) {
            Vec::new()
        } else {
            crate::positioned::children_with_generated(dom, parent, |child| {
                crate::paint_order::is_positioned(dom, child)
            })
            .collect()
        }
    }
    let raw = direct(dom, parent);
    crate::helpers::flatten_with(dom, &raw, 0, direct)
}

/// An element boundary or an anonymous text item. Even elements that
/// generate no in-flow box separate runs (CSS Display 3 §1).
#[derive(Debug, PartialEq)]
pub enum Item<'a> {
    Element(Entity),
    Text(Cow<'a, [Entity]>),
}

/// Consume one group without borrowing the DOM across child layout.
/// Comments are transparent and never become a text run's first node.
pub fn next_item<'a>(dom: &EcsDom, children: &mut &'a [Entity]) -> Option<Item<'a>> {
    let element = |node| dom.world().satisfies::<&ComputedStyle>(node) || dom.is_element(node);
    while let Some((&first, rest)) = children.split_first() {
        if element(first) {
            *children = rest;
            return Some(Item::Element(first));
        }
        if !is_text_node(dom, first) {
            *children = rest;
            continue;
        }
        let mut end = 1;
        let mut has_other = false;
        for &node in rest {
            if element(node) {
                break;
            }
            has_other |= !is_text_node(dom, node);
            end += 1;
        }
        let (run, tail) = children.split_at(end);
        *children = tail;
        if text_sequence_has_content(dom, run) {
            let text = if has_other {
                Cow::Owned(
                    run.iter()
                        .copied()
                        .filter(|&node| is_text_node(dom, node))
                        .collect(),
                )
            } else {
                Cow::Borrowed(run)
            };
            return Some(Item::Text(text));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use elidex_ecs::Attributes;
    use elidex_plugin::{Display, Position};

    #[test]
    fn comments_do_not_split_text_but_non_participating_elements_do() {
        let mut dom = EcsDom::new();
        let comment = dom.create_comment_ownerless_fixture("ignored");
        let space = dom.create_text_ownerless_fixture(" ");
        let a = dom.create_text_ownerless_fixture("A");
        let b = dom.create_text_ownerless_fixture("B");
        for (display, position) in [
            (Display::None, Position::Static),
            (Display::Block, Position::Absolute),
            (Display::Block, Position::Relative),
        ] {
            let boundary = dom.create_element_ownerless_fixture("i", Attributes::default());
            dom.world_mut()
                .insert_one(
                    boundary,
                    ComputedStyle {
                        display,
                        position,
                        ..Default::default()
                    },
                )
                .unwrap();
            let tail = dom.create_text_ownerless_fixture("C");
            let mut input = &[comment, space, a, comment, b, boundary, tail][..];
            assert_eq!(
                next_item(&dom, &mut input),
                Some(Item::Text(Cow::Borrowed(&[space, a, b])))
            );
            assert_eq!(next_item(&dom, &mut input), Some(Item::Element(boundary)));
            assert_eq!(
                next_item(&dom, &mut input),
                Some(Item::Text(Cow::Borrowed(&[tail])))
            );
            assert_eq!(next_item(&dom, &mut input), None);
            let mut blank = &[space, comment, boundary, space][..];
            assert_eq!(next_item(&dom, &mut blank), Some(Item::Element(boundary)));
            assert_eq!(next_item(&dom, &mut blank), None);
        }
    }
}
