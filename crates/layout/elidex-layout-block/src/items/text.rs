//! Anonymous flex and grid items have lines, but no element or persistent box.
use elidex_ecs::{EcsDom, Entity, InlineFlow, Placement};
use elidex_plugin::{ComputedStyle, Display, LayoutBox, Rect, Size};

use super::{is_text_node, next_item, Item};
use crate::{FormattingDispatch, IntrinsicSizes, LayoutEnv, LayoutInput, LayoutOutcome};

/// The key of a text item is its first Text node. Only its lines live on the key.
pub struct TextItem<'a> {
    parent_style: &'a ComputedStyle,
    parent: Entity,
    nodes: Box<[Entity]>,
    pub sizes: IntrinsicSizes,
}

impl TextItem<'_> {
    /// In particular, visibility:collapse removes the item from
    /// main-axis layout in the second flex round (Flexbox 1 §4.4).
    #[must_use]
    pub fn style(&self) -> ComputedStyle {
        crate::helpers::inherit_for_anonymous(self.parent_style, Display::Block)
    }

    fn layout(
        &self,
        dom: &mut EcsDom,
        input: &LayoutInput<'_>,
        dispatch: FormattingDispatch,
    ) -> LayoutOutcome {
        let input = input.resolve_item(&self.style());
        let horizontal = self.parent_style.writing_mode.is_horizontal();
        let available = if horizontal {
            input.containing.width
        } else {
            input.available_height().unwrap_or(self.sizes.max_content)
        };
        let inline = input
            .assigned
            .axis(horizontal)
            .used
            .unwrap_or_else(|| crate::intrinsic::shrink_to_fit_width(&self.sizes, available));
        let lines = crate::inline::layout_styled_context(
            dom,
            &self.nodes,
            inline,
            Some(inline),
            self.parent,
            None,
            None,
            input.offset,
            &LayoutEnv::from_input(&input, dispatch),
            None,
            self.parent_style,
            None,
            &mut crate::inline::IndentLine::First,
        );
        let block = input
            .assigned
            .axis(!horizontal)
            .used
            .unwrap_or(lines.height);
        let size = if horizontal {
            Size::new(inline, block)
        } else {
            Size::new(block, inline)
        };
        let layout_box = LayoutBox {
            content: Rect::from_origin_size(input.offset, size),
            first_baseline: lines.first_baseline,
            layout_generation: input.layout_generation,
            ..Default::default()
        };
        LayoutOutcome {
            natural_block_size: Some(lines.height),
            ..layout_box.into()
        }
    }
}

/// Clear old keys even for runs that are now all white space. A probe must
/// leave the result of the preceding definitive layout intact.
pub fn layout_children(dom: &mut EcsDom, parent: Entity, placement: Placement) -> Vec<Entity> {
    let children = super::item_children(dom, parent);
    if placement == Placement::Definitive {
        for &child in &children {
            if is_text_node(dom, child) {
                dom.take_output::<InlineFlow>(child, placement);
            }
        }
    }
    children
}

/// CSS Flexbox 1 §4 / Grid 2 §6. Only filter out-of-flow elements once
/// they have separated the text on either side.
pub fn next_in_flow<'a>(
    dom: &mut EcsDom,
    parent: Entity,
    style: &'a ComputedStyle,
    children: &mut &[Entity],
    env: &LayoutEnv<'_>,
) -> Option<(Entity, ComputedStyle, Option<Box<TextItem<'a>>>)> {
    while let Some(item) = next_item(dom, children) {
        match item {
            Item::Element(child) => {
                if let Some(style) = crate::try_get_style(dom, child)
                    .filter(|s| crate::helpers::is_container_item(Some(s)))
                {
                    return Some((child, style, None));
                }
            }
            Item::Text(nodes) => {
                let key = nodes[0];
                let sizes = crate::intrinsic::text_sizes(dom, &nodes, style, parent, env);
                let text = Box::new(TextItem {
                    parent_style: style,
                    parent,
                    nodes: nodes.into_owned().into_boxed_slice(),
                    sizes,
                });
                return Some((key, text.style(), Some(text)));
            }
        }
    }
    None
}

/// Use the same assignment, placement and generation for both kinds of item.
#[track_caller]
pub fn layout_item(
    dom: &mut EcsDom,
    entity: Entity,
    text: Option<&TextItem>,
    input: &LayoutInput<'_>,
    dispatch: FormattingDispatch,
) -> LayoutOutcome {
    if let Some(text) = text {
        text.layout(dom, input, dispatch)
    } else {
        dispatch.layout(dom, entity, input)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn anonymous_item_inherits_indent_used_by_its_lines() {
        use elidex_plugin::{Dimension, TextIndent};
        let mut dom = EcsDom::new();
        for display in [Display::Grid, Display::Flex] {
            let style = ComputedStyle {
                display,
                text_indent: TextIndent {
                    amount: Dimension::Percentage(20.),
                    each_line: true,
                    hanging: true,
                },
                ..Default::default()
            };
            let item = TextItem {
                parent_style: &style,
                parent: dom
                    .create_element_ownerless_fixture("div", elidex_ecs::Attributes::default()),
                nodes: Box::new([dom.create_text_ownerless_fixture("text")]),
                sizes: IntrinsicSizes::default(),
            };
            assert_eq!(item.style().text_indent, item.parent_style.text_indent);
        }
    }
}
