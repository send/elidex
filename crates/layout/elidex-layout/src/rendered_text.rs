//! HTML §3.2.7 rendered text collection, after the screen layout read.
//!
//! The box tree supplies text and separators. The node tree determines
//! their order. In particular, a slot or a generated box cannot insert
//! unrelated text into a read of a light-tree subtree.

use std::collections::{HashMap, HashSet};

use elidex_ecs::{EcsDom, Entity, PseudoElementMarker};
use elidex_layout_block::block::{flow_child, is_block_level};
use elidex_layout_block::helpers::is_replaced;
use elidex_layout_block::inline::rendered_text::{rendered_inline_items, RenderedInline};
use elidex_layout_block::inline::{inline_child, InlineChild};
use elidex_layout_block::{composed_children_flat, try_get_style};
use elidex_plugin::{ComputedStyle, Display, DomString, Visibility};

/// A string contribution or a required break count. Only counts coalesce
/// in HTML §3.2.7 get the text steps 4–7.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RenderedTextItem {
    /// Text from a CSS text box.
    Text(DomString),
    /// Literal line feed from br or between rows.
    LineFeed,
    /// Literal tab between cells.
    Tab,
    /// One for a block, two for an HTML paragraph.
    Required(u8),
}

use RenderedTextItem::{LineFeed, Required, Tab, Text};

/// Collect the rendered contributions of the children of `root` in DOM
/// order. Call after layout (including table fixup). None means the root
/// itself is not rendered and the caller needs descendant text content.
/// A rendered root with no contributions yields an empty list.
#[must_use]
pub fn rendered_text_items(dom: &EcsDom, root: Entity) -> Option<Vec<RenderedTextItem>> {
    let context = read_context(dom, root)?;
    let mut scope = HashSet::from([root]);
    dom.traverse_descendants(root, |node| scope.insert(node));
    let mut boxes = Contributions::default();
    if context != root {
        // Read only the surrounding IFC or enclosing table. Sibling
        // formatting contexts do not contribute to this subtree.
        let children = composed_children_flat(dom, context);
        if try_get_style(dom, context)
            .is_some_and(|s| matches!(s.display, Display::Table | Display::InlineTable))
        {
            boxes.table(dom, context);
        } else {
            boxes.inline_runs(dom, context, &children, &scope);
        }
    }
    boxes.collect(dom, root, &scope);
    Some(boxes.in_tree_order(dom, root))
}

fn html(dom: &EcsDom, node: Entity, tag: &str) -> bool {
    dom.has_tag(node, tag) && dom.is_html_namespace(node)
}

fn substitutes(dom: &EcsDom, node: Entity) -> bool {
    !html(dom, node, "select") && (is_replaced(dom, node) || html(dom, node, "textarea"))
}

/// Find the enclosing formatting context for a read of an inline element.
/// Continue checking ancestors beyond it: a detached tree or display:none
/// ancestor suppresses every box below it, even if old geometry remains.
fn read_context(dom: &EcsDom, root: Entity) -> Option<Entity> {
    let mut node = root;
    let mut context = None;
    let mut needs_table = false;
    let mut seen = HashSet::new();
    while !dom.is_document_root(node) {
        if !seen.insert(node) {
            return None;
        }
        let style = dom.world().get::<&ComputedStyle>(node).ok()?;
        if style.display == Display::None
            || (node == root && style.display == Display::Contents)
            || (node != root && substitutes(dom, node))
        {
            return None;
        }
        if node == root {
            // Reading a row or a group still needs the enclosing grid to
            // identify the last cell of a row or the last row of the table.
            needs_table = matches!(
                style.display,
                Display::TableRow
                    | Display::TableRowGroup
                    | Display::TableHeaderGroup
                    | Display::TableFooterGroup
            );
        }
        if needs_table && matches!(style.display, Display::Table | Display::InlineTable) {
            context = Some(node);
            needs_table = false;
        }
        if style.display != Display::Contents && starts_context(dom, node, &style) {
            context.get_or_insert(node);
        }
        node = dom.flat_tree_parent(node)?;
    }
    Some(context.unwrap_or(node))
}

fn starts_context(dom: &EcsDom, node: Entity, style: &ComputedStyle) -> bool {
    style.display != Display::Inline
        || inline_child(dom, node, style) != InlineChild::Inline
        || html(dom, node, "option")
}

#[derive(Default)]
struct Contributions {
    strings: HashMap<Entity, RenderedTextItem>,
    breaks: HashMap<Entity, u8>,
    following: HashSet<Entity>,
}

impl Contributions {
    fn table(&mut self, dom: &EcsDom, node: Entity) {
        elidex_layout_table::visit_table_text_boxes(dom, node, |part, following| {
            if following {
                self.following.insert(part);
            }
        });
    }

    fn collect(&mut self, dom: &EcsDom, root: Entity, scope: &HashSet<Entity>) {
        let mut pending = vec![(root, false)];
        while let Some((node, options_only)) = pending.pop() {
            if dom.world().get::<&PseudoElementMarker>(node).is_ok() {
                continue;
            }
            let Some(style) = try_get_style(dom, node) else {
                continue;
            };
            if style.display == Display::None {
                continue;
            }
            let children = composed_children_flat(dom, node);
            let option = html(dom, node, "option");
            let group = html(dom, node, "optgroup");
            let select = html(dom, node, "select");
            // Step 3: only optgroup and option descendants contribute
            // under select. The children of an option lay out normally.
            if options_only && !option && !group {
                pending.extend(children.into_iter().map(|child| (child, true)));
                continue;
            }
            if matches!(style.display, Display::Table | Display::InlineTable) {
                self.table(dom, node);
            }
            if style.visibility == Visibility::Visible {
                self.separators(dom, node, style.display);
            }
            if substitutes(dom, node) || html(dom, node, "br") {
                continue;
            }
            if !select && !group && starts_context(dom, node, &style) {
                self.inline_runs(dom, node, &children, scope);
            }
            pending.extend(children.into_iter().map(|child| (child, select || group)));
        }
    }

    fn inline_runs(
        &mut self,
        dom: &EcsDom,
        parent: Entity,
        children: &[Entity],
        scope: &HashSet<Entity>,
    ) {
        // Use the block stack's boundaries. The inline collector skips
        // hidden nodes and keeps absolute placeholders out of collapsing.
        for run in children
            .split(|&child| flow_child(try_get_style(dom, child).as_ref()).ends_inline_run())
        {
            if run.is_empty() {
                continue;
            }
            for item in rendered_inline_items(dom, parent, run, |source| scope.contains(&source)) {
                // The box walk handles br and separate boxes at their
                // source positions, including a br styled as a block.
                if let RenderedInline::Text(source, value) = item {
                    self.strings.insert(source, Text(value.into()));
                }
            }
        }
    }

    fn separators(&mut self, dom: &EcsDom, node: Entity, display: Display) {
        // Steps 5–7 refer to the enclosing boxes, not DOM siblings.
        if html(dom, node, "br") {
            self.strings.insert(node, LineFeed);
        } else if self.following.contains(&node) {
            self.strings.insert(
                node,
                if display == Display::TableCell {
                    Tab
                } else {
                    LineFeed
                },
            );
        }
        // Steps 8–9. Internal table roles participate in block stacking
        // but are not block-level boxes for this rule.
        if html(dom, node, "p") {
            self.breaks.insert(node, 2);
        } else if html(dom, node, "option")
            || html(dom, node, "optgroup")
            || (is_block_level(display)
                && !display.is_table_internal()
                && display != Display::TableCell)
        {
            self.breaks.insert(node, 1);
        }
    }

    fn in_tree_order(mut self, dom: &EcsDom, root: Entity) -> Vec<RenderedTextItem> {
        // Step 1, with an explicit exit visit for the post-order suffix.
        let mut result = Vec::new();
        let mut stack: Vec<_> = dom
            .children_iter_rev(root)
            .map(|child| (child, false))
            .collect();
        while let Some((node, exiting)) = stack.pop() {
            if exiting {
                if let Some(value) = self.strings.remove(&node) {
                    result.push(value);
                }
            } else {
                stack.push((node, true));
                stack.extend(dom.children_iter_rev(node).map(|child| (child, false)));
            }
            if let Some(&count) = self.breaks.get(&node) {
                result.push(Required(count));
            }
        }
        result
    }
}

#[cfg(test)]
mod tests;
