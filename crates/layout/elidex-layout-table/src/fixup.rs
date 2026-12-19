//! Anonymous table object generation (CSS Tables 3 §2.2.1).
//!
//! One rule serves every container. Its children are read with the existing anonymous
//! wrappers looked through, so they are the author's nodes in source order; the runs to
//! wrap are computed from them; and the tree is written only where it differs from the
//! result, so laying out an unchanged page again writes nothing.
//!
//! A wrapper is an element in the author's tree until `#11-render-constructs-in-dom-tree`
//! (BX-4) takes it out. So it is made only where it changes nothing an author can
//! observe about the nodes it wraps beyond the wrapper itself: around siblings, and not
//! among the children of a shadow host, which are what slots are assigned from.
//! [`Run::foreign`] is the one exception.

use std::ops::Range;

use elidex_ecs::{AnonymousTableMarker, Attributes, EcsDom, Entity, TagType};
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

/// An author node among the children of a container.
struct Source {
    node: Entity,
    /// The author's parent of the node: its parent, with anonymous wrappers looked
    /// through. For an assigned node it is the shadow host.
    home: Option<Entity>,
    /// The index in `Sources::wrappers` of the outermost wrapper between `home` and it.
    within: Option<usize>,
    /// A `contents` element whose children follow as sources of their own.
    contents: bool,
}

/// An anonymous wrapper found among the children of a container.
struct Wrapper {
    entity: Entity,
    home: Option<Entity>,
    /// Generated for this kind of container, so a run may keep it.
    reusable: bool,
    /// The sources found in it. Those with `within` set to it are its own; the others
    /// are below a `contents` element in it.
    range: Range<usize>,
}

/// The children of a container with anonymous wrappers looked through.
#[derive(Default)]
struct Sources {
    nodes: Vec<Source>,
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
            let home = match within {
                Some(w) => self.wrappers[w].home,
                None => dom.get_parent(child),
            };
            if let Some(tag) = anonymous_tag(dom, child) {
                let start = self.nodes.len();
                let w = within.unwrap_or_else(|| {
                    self.wrappers.push(Wrapper {
                        entity: child,
                        home,
                        reusable: tag == container.wrapper().0,
                        range: start..start,
                    });
                    self.wrappers.len() - 1
                });
                // Only `contents` elements count, as in the readers' own flattening.
                self.collect(
                    dom,
                    container,
                    &dom.composed_children(child),
                    Some(w),
                    depth,
                );
                self.wrappers[w].range.end = self.nodes.len();
                continue;
            }
            let contents = container.flattens_contents()
                && try_get_style(dom, child).is_some_and(|s| s.display == Display::Contents);
            self.nodes.push(Source {
                node: child,
                home,
                within,
                contents,
            });
            if contents {
                self.collect(
                    dom,
                    container,
                    &dom.composed_children(child),
                    None,
                    depth + 1,
                );
            }
        }
    }
}

/// The tag of an anonymous wrapper. It names the kind of the wrapper also after a
/// restyle, which gives the wrapper the author's `display` for that tag.
fn anonymous_tag(dom: &EcsDom, node: Entity) -> Option<String> {
    dom.world().get::<&AnonymousTableMarker>(node).ok()?;
    Some(dom.world().get::<&TagType>(node).ok()?.0.clone())
}

/// Sources that go into one wrapper.
struct Run {
    range: Range<usize>,
    /// The parent of the wrapper.
    home: Entity,
    /// The members do not share `home` as their author's parent: they cross a `contents`
    /// element, or are assigned to a slot. Only inside a table, where a loose child
    /// without a wrapper gets no box at all. The members are moved into the table, so
    /// they leave their `contents` element or their slot; that is what layout has always
    /// done here, and it ends with `#11-render-constructs-in-dom-tree` (BX-4).
    foreign: bool,
}

/// Generate the anonymous wrappers that `parent`'s children need, and return them in
/// order.
pub(crate) fn fixup(dom: &mut EcsDom, parent: Entity, container: Container) -> Vec<Entity> {
    let mut sources = Sources::default();
    let children = dom.composed_children(parent);
    sources.collect(dom, container, &children, None, 0);
    let runs = runs(dom, parent, container, &sources.nodes);
    if runs.is_empty() && sources.wrappers.is_empty() {
        return Vec::new();
    }

    // Each run keeps the first wrapper that already holds one of its nodes.
    let mut holder: Vec<Option<usize>> = vec![None; sources.nodes.len()];
    let mut kept = vec![false; sources.wrappers.len()];
    let targets: Vec<Option<usize>> = runs
        .iter()
        .map(|run| {
            let target = sources.nodes[run.range.clone()]
                .iter()
                .filter_map(|source| source.within)
                .find(|&w| {
                    let wrapper = &sources.wrappers[w];
                    wrapper.reusable && wrapper.home == Some(run.home) && !kept[w]
                });
            if let Some(w) = target {
                kept[w] = true;
                for index in run.range.clone() {
                    let source = &sources.nodes[index];
                    if source.within == target && !source.contents {
                        holder[index] = target;
                    }
                }
            }
            target
        })
        .collect();

    let mut written = release(dom, &sources, &holder);
    let parent_style = get_style(dom, parent);
    let (tag, display) = container.wrapper();
    let mut wrappers = Vec::with_capacity(runs.len());
    for (run, target) in runs.into_iter().zip(targets) {
        let (nodes, held): (Vec<Entity>, Vec<bool>) = run
            .range
            .clone()
            .filter(|&index| !sources.nodes[index].contents)
            .map(|index| (sources.nodes[index].node, holder[index].is_some()))
            .unzip();
        let wrapper = if let Some(w) = target {
            sources.wrappers[w].entity
        } else {
            let Some(wrapper) = create_wrapper(dom, parent, &run, tag, nodes[0]) else {
                continue;
            };
            wrapper
        };
        // What the wrapper holds stays, up to the first node that is missing in it.
        let first = held.iter().position(|&held| held).unwrap_or(0);
        let end = first + held[first..].iter().take_while(|&&held| held).count();
        let front = dom.get_first_child(wrapper);
        written |= insert(dom, wrapper, &nodes[..first], front);
        written |= insert(dom, wrapper, &nodes[end..], None);
        // A restyle matched the wrapper's tag against the author's rules; an anonymous
        // box takes no styling but inheritance (§2.2.2).
        let style = inherit_for_anonymous(&parent_style, display);
        let _ = dom.world_mut().insert_one(wrapper, style);
        wrappers.push(wrapper);
    }
    if written {
        dom.prepare_slot_projections();
    }
    wrappers
}

/// Create the wrapper of `run` at the place of its first node.
fn create_wrapper(
    dom: &mut EcsDom,
    parent: Entity,
    run: &Run,
    tag: &str,
    first: Entity,
) -> Option<Entity> {
    let mut place = first;
    if run.foreign {
        // The child of the table that the node is in.
        while let Some(outer) = dom.flat_tree_parent(place).filter(|&outer| outer != parent) {
            place = outer;
        }
    }
    let reference = (dom.get_parent(place) == Some(run.home)).then_some(place);
    let owner = dom.node_document_for_new_nodes(run.home);
    let wrapper = dom.create_element_with_owner(tag, Attributes::default(), owner);
    if !dom.insert_children_before(run.home, &[wrapper], reference) {
        let _ = dom.destroy_entity(wrapper);
        return None;
    }
    let _ = dom.world_mut().insert_one(wrapper, AnonymousTableMarker);
    Some(wrapper)
}

/// The runs to wrap: each sequence of consecutive children that belong in a wrapper. A
/// child without a box does not end a sequence; between two members it goes with them,
/// so that the source order is kept.
fn runs(dom: &EcsDom, parent: Entity, container: Container, sources: &[Source]) -> Vec<Run> {
    let nodes: Vec<Entity> = sources
        .iter()
        .filter(|source| !source.contents)
        .map(|source| source.node)
        .collect();
    let mut displays = table_part_boxes(dom, &nodes, container != Container::Other).into_iter();
    let boxes: Vec<Option<Display>> = sources
        .iter()
        .map(|source| {
            (!source.contents)
                .then(|| displays.next().flatten())
                .flatten()
        })
        .collect();

    let mut sequences: Vec<Range<usize>> = Vec::new();
    let mut open = false;
    for (index, &display) in boxes.iter().enumerate() {
        let Some(display) = display else { continue };
        if !container.wraps(display) {
            open = false;
        } else if open {
            sequences.last_mut().expect("an open sequence").end = index + 1;
        } else {
            sequences.push(index..index + 1);
            open = true;
        }
    }

    let mut runs = Vec::new();
    for sequence in sequences {
        let start = sequence.start;
        // The parts of the sequence whose members are siblings.
        let siblings: Vec<(Range<usize>, Option<Entity>)> = sources[sequence.clone()]
            .chunk_by(|a, b| a.home == b.home && !a.contents && !b.contents)
            .scan(start, |at, part| {
                let range = *at..*at + part.len();
                *at = range.end;
                Some((range, part[0].home))
            })
            .collect();
        let in_place = |home: Option<Entity>| home.filter(|&h| dom.get_shadow_root(h).is_none());
        if container != Container::Other
            && (siblings.len() > 1 || in_place(siblings[0].1).is_none())
        {
            runs.push(Run {
                range: sequence,
                home: dom.get_shadow_root(parent).unwrap_or(parent),
                foreign: true,
            });
            continue;
        }
        for (range, home) in siblings {
            let has_box = |&index: &usize| boxes[index].is_some();
            let (Some(home), Some(first), Some(last)) = (
                in_place(home),
                range.clone().find(has_box),
                range.clone().rev().find(has_box),
            ) else {
                continue;
            };
            runs.push(Run {
                range: first..last + 1,
                home,
                foreign: false,
            });
        }
    }
    runs
}

/// Move the nodes that do not stay in their wrapper out of it, to its place among its
/// siblings, and remove a wrapper that keeps none. A `contents` element moves with what
/// is in it. Returns whether the tree was written.
fn release(dom: &mut EcsDom, sources: &Sources, holder: &[Option<usize>]) -> bool {
    let mut written = false;
    for (w, wrapper) in sources.wrappers.iter().enumerate() {
        let Some(parent) = dom.get_parent(wrapper.entity) else {
            continue;
        };
        let (mut before, mut after) = (Vec::new(), Vec::new());
        let mut kept = false;
        for index in wrapper.range.clone() {
            let source = &sources.nodes[index];
            if source.within != Some(w) {
                continue;
            }
            if holder[index] == Some(w) {
                kept = true;
            } else if kept {
                after.push(source.node);
            } else {
                before.push(source.node);
            }
        }
        written |= insert(dom, parent, &before, Some(wrapper.entity));
        let next = dom.get_next_sibling(wrapper.entity);
        written |= insert(dom, parent, &after, next);
        if !kept {
            written |= remove_empty(dom, wrapper.entity);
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
