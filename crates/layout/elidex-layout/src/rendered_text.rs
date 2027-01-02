//! HTML §3.2.7 rendered text collection, after the screen layout read.
//!
//! The box tree supplies text and separators. The node tree determines
//! their order. In particular, a slot or a generated box cannot insert
//! unrelated text into a read of a light-tree subtree.

use std::collections::{HashMap, HashSet};

use elidex_ecs::{EcsDom, Entity};
use elidex_layout_block::block::{flow_child, is_block_level, FlowPiece, FlowPieces};
use elidex_layout_block::helpers::is_replaced;
use elidex_layout_block::inline::rendered_text::{rendered_inline_items, RenderedInline};
use elidex_layout_block::inline::{inline_child, InlineChild};
use elidex_layout_block::items::{next_item, Item};
use elidex_layout_block::{flatten_contents, try_get_style};
use elidex_plugin::{ComputedStyle, Display, Visibility};

pub use elidex_plugin::RenderedTextItem;
use RenderedTextItem::{LineFeed, Required, Tab, Text};

/// Collect the rendered contributions of the children of `root` in DOM
/// order. A screen pass for the current content (including table fixup)
/// must have completed before this call. None means the root
/// itself is not rendered and the caller needs descendant text content.
/// A rendered root with no contributions yields an empty list.
#[must_use]
pub fn rendered_text_items(dom: &mut EcsDom, root: Entity) -> Option<Vec<RenderedTextItem>> {
    let context = read_context(dom, root)?;
    let mut scope = HashSet::from([root]);
    let mut pending = vec![root];
    while let Some(node) = pending.pop() {
        dom.visit_authored_children(node, |child| {
            if scope.insert(child) {
                pending.push(child);
            }
        });
    }
    let mut boxes = Contributions::default();
    if context != root {
        // Read only the surrounding IFC or enclosing table. Sibling
        // formatting contexts do not contribute to this subtree.
        let display = elidex_layout_block::get_style(dom, context).display;
        if matches!(display, Display::Table | Display::InlineTable) {
            boxes.table(dom, context);
        } else if hosts_inline_runs(display) {
            boxes.enclosing_runs(dom, context, display, &scope);
        }
    }
    boxes.collect(dom, root, &scope);
    Some(boxes.in_tree_order(dom, root))
}

// HTML §3.2.7 innerText includes option text even when the drop-down
// generates no child boxes. Flatten the composed DOM before filtering it.
fn text_children(dom: &EcsDom, node: Entity) -> Vec<Entity> {
    flatten_contents(dom, &dom.composed_children(node))
}

fn html(dom: &EcsDom, node: Entity, tag: &str) -> bool {
    dom.matches_element_name(node, elidex_ecs::ElementNameQuery::Html(tag))
}

// After table fixup, residual text outside cells and captions has no CSS text box.
fn hosts_inline_runs(display: Display) -> bool {
    !display.is_table_internal() && !matches!(display, Display::Table | Display::InlineTable)
}

fn is_column(display: Display) -> bool {
    matches!(display, Display::TableColumn | Display::TableColumnGroup)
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
            || (node != root && (is_column(style.display) || substitutes(dom, node)))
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

// The surrounding context is shared by reads of sibling inline elements.
// Keep just one generation on its owner. Sorted, tightly sized entries
// allow subtree lookups without retaining the collector or its spare capacity.
struct InlineText {
    generation: u64,
    entries: Box<[(Entity, usize)]>,
    text: Box<str>,
}

impl InlineText {
    fn select(&self, scope: &HashSet<Entity>, output: &mut Contributions) {
        for &source in scope {
            if let Ok(i) = self.entries.binary_search_by_key(&source, |entry| entry.0) {
                let start = self.entries[i].1;
                let end = self
                    .entries
                    .get(i + 1)
                    .map_or(self.text.len(), |entry| entry.1);
                output
                    .strings
                    .insert(source, Text(self.text[start..end].into()));
            }
        }
    }
}

impl Contributions {
    fn enclosing_runs(
        &mut self,
        dom: &mut EcsDom,
        parent: Entity,
        display: Display,
        scope: &HashSet<Entity>,
    ) {
        let Some(generation) = dom.published_screen_generation() else {
            let children = text_children(dom, parent);
            self.inline_runs(dom, parent, display, &children, scope);
            return;
        };
        if let Ok(index) = dom.world().get::<&InlineText>(parent) {
            if index.generation == generation {
                index.select(scope, self);
                return;
            }
        }
        let stops = elidex_layout_block::limit::Stops::now();
        let children = text_children(dom, parent);
        let mut entries = Vec::new();
        Self::visit_runs(
            dom,
            parent,
            display,
            &children,
            |_| true,
            |source, value| {
                entries.push((source, value));
            },
        );
        entries.sort_unstable_by_key(|entry| entry.0);
        let mut text = String::new();
        let entries = entries
            .into_iter()
            .map(|(source, value)| {
                let start = text.len();
                text.push_str(&value);
                (source, start)
            })
            .collect();
        let index = InlineText {
            generation,
            entries,
            text: text.into_boxed_str(),
        };
        index.select(scope, self);
        if !stops.interrupted() {
            let _ = dom.world_mut().insert_one(parent, index);
        }
    }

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
            let Some(style) = try_get_style(dom, node) else {
                continue;
            };
            if style.display == Display::None || is_column(style.display) {
                continue;
            }
            let children = text_children(dom, node);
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
            if !select
                && !group
                && hosts_inline_runs(style.display)
                && starts_context(dom, node, &style)
            {
                self.inline_runs(dom, node, style.display, &children, scope);
            }
            pending.extend(children.into_iter().map(|child| (child, select || group)));
        }
    }

    fn inline_runs(
        &mut self,
        dom: &EcsDom,
        parent: Entity,
        display: Display,
        children: &[Entity],
        scope: &HashSet<Entity>,
    ) {
        Self::visit_runs(
            dom,
            parent,
            display,
            children,
            |source| scope.contains(&source),
            |source, value| {
                self.strings.insert(source, Text(value.into()));
            },
        );
    }

    fn visit_runs(
        dom: &EcsDom,
        parent: Entity,
        display: Display,
        children: &[Entity],
        includes: impl Fn(Entity) -> bool,
        mut emit: impl FnMut(Entity, String),
    ) {
        let mut visit = |sequence: &[Entity]| {
            for item in rendered_inline_items(dom, parent, sequence, &includes) {
                // The box walk handles br and separate boxes at their source positions.
                if let RenderedInline::Text(source, value) = item {
                    emit(source, value);
                }
            }
        };
        let ends_run = |child| flow_child(try_get_style(dom, child).as_ref()).ends_inline_run();
        if matches!(
            display,
            Display::Flex | Display::InlineFlex | Display::Grid | Display::InlineGrid
        ) {
            let mut remaining = children;
            while let Some(item) = next_item(dom, &mut remaining) {
                match item {
                    Item::Text(text) => visit(&text),
                    Item::Element(child) if !ends_run(child) => visit(&[child]),
                    Item::Element(_) => {}
                }
            }
        } else {
            let mut pieces = FlowPieces::default();
            while let Some(piece) = pieces.next(dom, children) {
                if let FlowPiece::Run(run) = piece {
                    visit(run.members);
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
        let mut stack = Vec::new();
        let push_children = |node, stack: &mut Vec<(Entity, bool)>| {
            let start = stack.len();
            dom.visit_authored_children(node, |child| stack.push((child, false)));
            stack[start..].reverse();
        };
        push_children(root, &mut stack);
        while let Some((node, exiting)) = stack.pop() {
            if exiting {
                if let Some(value) = self.strings.remove(&node) {
                    result.push(value);
                }
            } else {
                stack.push((node, true));
                push_children(node, &mut stack);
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
