//! Anonymous flex and grid items have lines, but no element or persistent box.
use elidex_ecs::{EcsDom, Entity, InlineFlow, Placement};
use elidex_plugin::{ComputedStyle, Display, LayoutBox, Rect, Size, WritingModeContext};

use super::{is_text_node, next_item, Item};
use crate::{FormattingDispatch, IntrinsicSizes, LayoutEnv, LayoutInput, LayoutOutcome};

/// The key of a text item is its first Text node. Only its lines live on the key.
pub struct TextItem {
    parent: Entity,
    nodes: Box<[Entity]>,
    flow: WritingModeContext,
    pub sizes: IntrinsicSizes,
}

impl TextItem {
    /// CSS Display 3 §1 (anonymous boxes): initial box properties, inherited writing direction.
    #[must_use]
    pub fn style(&self) -> ComputedStyle {
        ComputedStyle {
            display: Display::Block,
            writing_mode: self.flow.writing_mode,
            direction: self.flow.direction,
            ..Default::default()
        }
    }

    fn layout(
        &self,
        dom: &mut EcsDom,
        input: &LayoutInput<'_>,
        dispatch: FormattingDispatch,
    ) -> LayoutOutcome {
        let input = input.resolve_item(&self.style());
        let horizontal = self.flow.is_horizontal();
        let available = if horizontal {
            input.containing.width
        } else {
            input.containing.height.unwrap_or(self.sizes.max_content)
        };
        let inline = input
            .assigned
            .axis(horizontal)
            .used
            .unwrap_or_else(|| crate::intrinsic::shrink_to_fit_width(&self.sizes, available));
        let lines = crate::inline::layout_inline_context(
            dom,
            &self.nodes,
            inline,
            self.parent,
            input.offset,
            &LayoutEnv::from_input(&input, dispatch),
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
            if is_text_node(dom, child) && dom.world().satisfies::<&InlineFlow>(child) {
                dom.take_output::<InlineFlow>(child, placement);
            }
        }
    }
    children
}

/// CSS Flexbox 1 §4 / Grid 2 §6. Only filter out-of-flow elements once
/// they have separated the text on either side.
pub fn next_in_flow(
    dom: &mut EcsDom,
    parent: Entity,
    style: &ComputedStyle,
    children: &mut &[Entity],
    env: &LayoutEnv<'_>,
) -> Option<(Entity, ComputedStyle, Option<Box<TextItem>>)> {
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
                    parent,
                    nodes: nodes.into_owned().into_boxed_slice(),
                    sizes,
                    flow: WritingModeContext::new(style.writing_mode, style.direction),
                });
                return Some((key, text.style(), Some(text)));
            }
        }
    }
    None
}

/// Use the same assignment, placement and generation for both kinds of item.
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
