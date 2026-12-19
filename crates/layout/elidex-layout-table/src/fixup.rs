//! Anonymous table object generation (CSS Tables 3 §2.2.1).
//!
//! One rule serves every container. Its children are read with the existing anonymous
//! wrappers looked through, so they are the author's nodes in source order; the runs to
//! wrap are computed from them; and the tree is written only where it differs from the
//! result. An author node therefore stays in the flat tree, once and in order, and
//! laying out an unchanged page again writes nothing.

use elidex_ecs::{AnonymousTableMarker, EcsDom, Entity, TagType};
use elidex_layout_block::table_parts::{
    is_proper_table_child, is_table_non_root, table_part_boxes,
};
use elidex_layout_block::{get_style, try_get_style, MAX_LAYOUT_DEPTH};
use elidex_plugin::{ComputedStyle, Display};

/// What the parent of the children is.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Container {
    /// Not a table part: its table-internal children are misparented (stage 3).
    Other,
    Table,
    RowGroup,
    Row,
}

impl Container {
    /// The tag and box type of the wrapper this container generates.
    fn wrapper(self) -> (&'static str, Display) {
        match self {
            Self::Other => ("table", Display::Table),
            Self::Table | Self::RowGroup => ("tr", Display::TableRow),
            Self::Row => ("td", Display::TableCell),
        }
    }

    /// Whether a child with this box type goes into a wrapper.
    fn wraps(self, display: Display) -> bool {
        match self {
            Self::Other => is_table_non_root(display),
            Self::Table => !is_proper_table_child(display),
            Self::RowGroup => display != Display::TableRow,
            Self::Row => display != Display::TableCell,
        }
    }

    /// Whether the readers of this container's children look through `contents`.
    fn flattens_contents(self) -> bool {
        matches!(self, Self::Other | Self::Table)
    }
}

/// Wrap misparented table-internal children of `parent` in anonymous tables, and the
/// loose children of each of those tables in anonymous rows.
pub fn wrap_misparented_table_parts(dom: &mut EcsDom, parent: Entity) {
    for table in fixup(dom, parent, Container::Other) {
        fixup(dom, table, Container::Table);
    }
}

/// An anonymous wrapper found among the children of a container.
struct Wrapper {
    entity: Entity,
    /// Generated for this kind of container, so a run may keep it.
    reusable: bool,
}

/// The children of a container with anonymous wrappers looked through.
#[derive(Default)]
struct Sources {
    nodes: Vec<Entity>,
    /// For each node, the index in `wrappers` of the outermost wrapper around it. The
    /// nodes of one wrapper are contiguous.
    within: Vec<Option<usize>>,
    wrappers: Vec<Wrapper>,
}

impl Sources {
    fn collect(
        &mut self,
        dom: &EcsDom,
        container: Container,
        children: &[Entity],
        within: Option<usize>,
        depth: u32,
    ) {
        if depth >= MAX_LAYOUT_DEPTH {
            return;
        }
        for &child in children {
            // Only `contents` elements count, as in the readers' own flattening.
            let mut depth = depth;
            let inside = if let Some(tag) = anonymous_tag(dom, child) {
                Some(within.unwrap_or_else(|| {
                    self.wrappers.push(Wrapper {
                        entity: child,
                        reusable: tag == container.wrapper().0,
                    });
                    self.wrappers.len() - 1
                }))
            } else if container.flattens_contents()
                && try_get_style(dom, child).is_some_and(|s| s.display == Display::Contents)
            {
                depth += 1;
                within
            } else {
                self.nodes.push(child);
                self.within.push(within);
                continue;
            };
            let children = dom.composed_children(child);
            self.collect(dom, container, &children, inside, depth);
        }
    }
}

/// The tag of an anonymous wrapper. It names the kind of the wrapper also after a
/// restyle, which gives the wrapper the author's `display` for that tag.
fn anonymous_tag(dom: &EcsDom, node: Entity) -> Option<String> {
    dom.world().get::<&AnonymousTableMarker>(node).ok()?;
    Some(dom.world().get::<&TagType>(node).ok()?.0.clone())
}

/// Generate the anonymous wrappers that `parent`'s children need, and return them in
/// order.
pub(crate) fn fixup(dom: &mut EcsDom, parent: Entity, container: Container) -> Vec<Entity> {
    let mut sources = Sources::default();
    let children = dom.composed_children(parent);
    sources.collect(dom, container, &children, None, 0);
    let runs = runs(dom, container, &sources.nodes);
    if runs.is_empty() && sources.wrappers.is_empty() {
        return Vec::new();
    }

    // Each run keeps the first wrapper that already holds one of its nodes.
    let mut holder: Vec<Option<usize>> = vec![None; sources.nodes.len()];
    let mut kept = vec![false; sources.wrappers.len()];
    let targets: Vec<Option<usize>> = runs
        .iter()
        .map(|run| {
            let target = sources.within[run.clone()]
                .iter()
                .flatten()
                .copied()
                .find(|&w| sources.wrappers[w].reusable && !kept[w]);
            if let Some(w) = target {
                kept[w] = true;
                holder[run.clone()].fill(Some(w));
            }
            target
        })
        .collect();

    let mut written = release(dom, &sources, &holder);
    let mut hosts: Vec<Entity> = Vec::new();
    let parent_style = get_style(dom, parent);
    let (tag, display) = container.wrapper();
    let mut wrappers = Vec::with_capacity(runs.len());
    for (run, target) in runs.into_iter().zip(targets) {
        let nodes = &sources.nodes[run.clone()];
        let wrapper = if let Some(w) = target {
            let wrapper = sources.wrappers[w].entity;
            let held = |&within: &Option<usize>| within == Some(w);
            let within = &sources.within[run];
            let first = within.iter().position(held).unwrap_or(0);
            let end = within.iter().rposition(held).map_or(0, |last| last + 1);
            let front = dom.get_first_child(wrapper);
            written |= insert(dom, wrapper, &nodes[..first], front);
            written |= insert(dom, wrapper, &nodes[end..], None);
            wrapper
        } else {
            let Some(wrapper) = dom.create_element_in_place_before(tag, nodes[0]) else {
                continue;
            };
            let _ = dom.world_mut().insert_one(wrapper, AnonymousTableMarker);
            written |= insert(dom, wrapper, nodes, None);
            wrapper
        };
        hosts.extend(dom.get_parent(wrapper));
        // A restyle matched the wrapper's tag against the author's rules; an anonymous
        // box takes no styling but inheritance (§2.2.2).
        let style = inherit_for_anonymous(&parent_style, display);
        let _ = dom.world_mut().insert_one(wrapper, style);
        wrappers.push(wrapper);
    }
    if written {
        hosts.sort_unstable();
        hosts.dedup();
        for host in hosts {
            dom.republish_slots_after_table_fixup(host);
        }
        dom.prepare_slot_projections();
    }
    wrappers
}

/// The ranges of `nodes` to wrap: each sequence of consecutive children that belong in
/// a wrapper. A child without a box does not end a sequence; between two members it
/// goes with them, so that the source order is kept.
fn runs(dom: &EcsDom, container: Container, nodes: &[Entity]) -> Vec<std::ops::Range<usize>> {
    let boxes = table_part_boxes(dom, nodes, container != Container::Other);
    let mut runs: Vec<std::ops::Range<usize>> = Vec::new();
    let mut open = false;
    for (index, display) in boxes.into_iter().enumerate() {
        let Some(display) = display else { continue };
        if !container.wraps(display) {
            open = false;
        } else if open {
            runs.last_mut().expect("an open run").end = index + 1;
        } else {
            runs.push(index..index + 1);
            open = true;
        }
    }
    runs
}

/// Move the nodes that do not stay in their wrapper out of it, to its place among its
/// siblings, and remove a wrapper that keeps none. Returns whether the tree was written.
fn release(dom: &mut EcsDom, sources: &Sources, holder: &[Option<usize>]) -> bool {
    let mut written = false;
    for (w, wrapper) in sources.wrappers.iter().enumerate() {
        let Some(parent) = dom.get_parent(wrapper.entity) else {
            continue;
        };
        let (mut before, mut after) = (Vec::new(), Vec::new());
        let mut kept = false;
        for (index, &node) in sources.nodes.iter().enumerate() {
            if sources.within[index] != Some(w) {
                continue;
            }
            if holder[index] == Some(w) {
                kept = true;
            } else if kept {
                after.push(node);
            } else {
                before.push(node);
            }
        }
        written |= insert(dom, parent, &before, Some(wrapper.entity));
        let next = dom.get_next_sibling(wrapper.entity);
        written |= insert(dom, parent, &after, next);
        if !kept && remove_empty(dom, wrapper.entity) {
            written = true;
            dom.republish_slots_after_table_fixup(parent);
        }
    }
    written
}

/// Destroy an anonymous wrapper and the anonymous wrappers in it, innermost first. One
/// that still has a child stays, so no author node can go with it.
fn remove_empty(dom: &mut EcsDom, wrapper: Entity) -> bool {
    for child in dom.children(wrapper) {
        if anonymous_tag(dom, child).is_some() {
            remove_empty(dom, child);
        }
    }
    dom.get_first_child(wrapper).is_none() && dom.destroy_entity(wrapper)
}

fn insert(dom: &mut EcsDom, parent: Entity, nodes: &[Entity], reference: Option<Entity>) -> bool {
    if nodes.is_empty() {
        return false;
    }
    let inserted = dom.insert_children_before(parent, nodes, reference);
    debug_assert!(inserted, "fixup moves nodes within one tree");
    true
}

/// Create a `ComputedStyle` for an anonymous table entity by inheriting
/// inheritable properties from the parent (CSS 2.1 §17.2.1).
///
/// Non-inherited properties use initial values. This is called when creating
/// or reusing anonymous rows, cells, and table wrappers.
#[must_use]
pub fn inherit_for_anonymous(parent_style: &ComputedStyle, display: Display) -> ComputedStyle {
    ComputedStyle {
        display,
        // Inherited text properties
        color: parent_style.color,
        font_size: parent_style.font_size,
        font_weight: parent_style.font_weight,
        font_style: parent_style.font_style,
        font_family: parent_style.font_family.clone(),
        line_height: parent_style.line_height,
        text_transform: parent_style.text_transform,
        text_align: parent_style.text_align,
        white_space: parent_style.white_space,
        list_style_type: parent_style.list_style_type,
        writing_mode: parent_style.writing_mode,
        text_orientation: parent_style.text_orientation,
        direction: parent_style.direction,
        visibility: parent_style.visibility,
        letter_spacing: parent_style.letter_spacing,
        word_spacing: parent_style.word_spacing,
        // Inherited table properties
        empty_cells: parent_style.empty_cells,
        border_collapse: parent_style.border_collapse,
        border_spacing_h: parent_style.border_spacing_h,
        border_spacing_v: parent_style.border_spacing_v,
        caption_side: parent_style.caption_side,
        // Inherited fragmentation properties
        orphans: parent_style.orphans,
        widows: parent_style.widows,
        // Inherited custom properties
        custom_properties: parent_style.custom_properties.clone(),
        ..Default::default()
    }
}
