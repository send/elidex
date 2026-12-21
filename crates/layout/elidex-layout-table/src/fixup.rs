//! Anonymous table object generation (CSS Tables 3 §2.2.1).
//!
//! One rule serves every container: each run of consecutive children that belong in a
//! wrapper joins the wrapper beside it, or gets a new one at its place.
//!
//! A wrapper is an element in the author's tree until `#11-render-constructs-in-dom-tree`
//! (BX-4) takes it out, and moving a node has effects a page can observe (focus, ranges,
//! slots). So fixup moves only nodes that must get a wrapper: what is in a wrapper stays
//! there, an empty wrapper stays, and a wrapper is made around siblings, not among the
//! children of a shadow host. [`Run::foreign`] is the one exception. Where that gives
//! another shape than §2.2.1, the shape comes with BX-4.

use std::ops::Range;

use elidex_ecs::{AnonymousTableMarker, Attributes, EcsDom, Entity, ForeignTableWrapper, TagType};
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

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// An anonymous wrapper generated for this kind of container.
    Wrapper,
    /// A `contents` element; its children follow as sources of their own.
    Contents,
    /// `display: none`.
    Hidden,
    Node,
}

/// A child of a container, with `contents` elements looked through where the readers of
/// the container do so.
struct Source {
    node: Entity,
    /// Its parent in the tree. For an assigned node it is the shadow host.
    home: Option<Entity>,
    kind: Kind,
}

fn collect(
    dom: &EcsDom,
    container: Container,
    children: Vec<Entity>,
    depth: u32,
    sources: &mut Vec<Source>,
) {
    if depth >= MAX_LAYOUT_DEPTH {
        return;
    }
    for node in children {
        let display = try_get_style(dom, node).map(|style| style.display);
        let kind = if is_wrapper(dom, node, container.wrapper().0) {
            Kind::Wrapper
        } else if display == Some(Display::None) {
            Kind::Hidden
        } else if display == Some(Display::Contents) && container.flattens_contents() {
            Kind::Contents
        } else {
            Kind::Node
        };
        sources.push(Source {
            node,
            home: dom.get_parent(node),
            kind,
        });
        if kind == Kind::Contents {
            let children = table_part_children(dom, node).nodes;
            collect(dom, container, children, depth + 1, sources);
        }
    }
}

/// Whether `node` is an anonymous wrapper with this tag. The tag names the kind of the
/// wrapper also after a restyle, which gives it the author's `display` for that tag.
fn is_wrapper(dom: &EcsDom, node: Entity, tag: &str) -> bool {
    dom.world().get::<&AnonymousTableMarker>(node).is_ok()
        && dom.world().get::<&TagType>(node).is_ok_and(|t| t.0 == tag)
}

/// Consecutive children that belong in a wrapper. Each field but `range` is an index of a
/// source beside it.
struct Run {
    range: Range<usize>,
    /// The wrapper directly before it.
    left: Option<usize>,
    /// The wrapper directly after it.
    right: Option<usize>,
    /// The last box before it.
    previous: Option<usize>,
}

impl Run {
    /// Whether the members are not siblings (they cross a `contents` element) or are
    /// children of a shadow host (they are assigned to a slot).
    ///
    /// Outside a table such a run gets no wrapper. Inside a table a loose child without a
    /// wrapper has no box at all, so the members move into a wrapper in the table, and
    /// leave their `contents` element or their slot. Layout has always done that; it ends
    /// with `#11-render-constructs-in-dom-tree` (BX-4).
    fn foreign(&self, dom: &EcsDom, sources: &[Source], boxes: &[Option<Display>]) -> bool {
        let home = sources[self.range.start].home;
        home.is_none_or(|home| dom.get_shadow_root(home).is_some())
            || self
                .range
                .clone()
                .any(|index| boxes[index].is_some() && sources[index].home != home)
    }
}

/// Give the children of `parent` the anonymous wrappers they need, and return all its
/// wrappers.
pub(crate) fn fixup(dom: &mut EcsDom, parent: Entity, container: Container) -> Vec<Entity> {
    let PartChildren {
        nodes,
        own_children_out: hidden,
    } = table_part_children(dom, parent);
    let mut sources = Vec::new();
    collect(dom, container, nodes, 0, &mut sources);
    let (tag, display) = container.wrapper();
    let parent_style = get_style(dom, parent);
    let found: Vec<Entity> = sources
        .iter()
        .filter(|s| s.kind == Kind::Wrapper)
        .map(|s| s.node)
        .collect();
    let mut wrappers: Vec<Entity> = Vec::new();
    for node in found {
        // A restyle matched the wrapper's tag against the author's rules; an anonymous
        // box takes no styling but inheritance (§2.2.2).
        let style = inherit_for_anonymous(&parent_style, display);
        let _ = dom.world_mut().insert_one(node, style);
        wrappers.push(node);
    }
    let boxes = boxes(dom, container, &sources);
    let runs = runs(container, &sources, &boxes);

    let mut written = false;
    for mut run in runs {
        let foreign = run.foreign(dom, &sources, &boxes);
        if foreign && container == Container::Other {
            continue;
        }
        let home = if foreign {
            dom.get_shadow_root(parent).unwrap_or(parent)
        } else {
            sources[run.range.start].home.unwrap_or(parent)
        };
        let joins = |&index: &usize| sources[index].home == Some(home);
        let (left, right) = (run.left.filter(joins), run.right.filter(joins));
        // What has no box between the run and its wrapper goes with the run.
        if let Some(left) = left {
            run.range.start = left + 1;
        } else if let Some(right) = right {
            run.range.end = right;
        }
        let members: Vec<Entity> = sources[run.range.clone()]
            .iter()
            .filter(|s| s.kind == Kind::Node && (foreign || s.home == Some(home)))
            .map(|s| s.node)
            .collect();
        let (wrapper, reference) = if let Some(left) = left {
            (sources[left].node, None)
        } else if let Some(right) = right {
            let wrapper = sources[right].node;
            (wrapper, dom.get_first_child(wrapper))
        } else {
            let place = if foreign {
                let previous = run.previous.map(|index| sources[index].node);
                place_in(dom, parent, home, members[0], previous)
            } else {
                Some(members[0])
            };
            let style = inherit_for_anonymous(&parent_style, display);
            let Some(wrapper) = create_wrapper(dom, home, place, tag, style) else {
                continue;
            };
            // A foreign run's wrapper lands among the own children of `parent`; while they
            // are out of the flat tree, the marker is how `table_part_children` finds it.
            if foreign && hidden {
                let _ = dom.world_mut().insert_one(wrapper, ForeignTableWrapper);
            }
            wrappers.push(wrapper);
            (wrapper, None)
        };
        let inserted = dom.insert_children_before(wrapper, &members, reference);
        debug_assert!(inserted, "fixup moves nodes within one tree");
        written = true;
    }
    if written {
        dom.prepare_slot_projections();
    }
    let after_walk = AFTER_WALK.get();
    #[cfg(feature = "fixtures")]
    trace::record(parent, after_walk);
    debug_assert!(
        !(written && after_walk),
        "table fixup inside layout wrote to {parent:?}, a parent the fixup walk did not visit"
    );
    wrappers
}

thread_local! {
    static AFTER_WALK: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Marks, while it lives, the layout that follows the fixup walk of `elidex-layout`. The
/// fixup calls inside layout then find nothing to do, and a debug build asserts that they
/// write nothing. BX-2b (`docs/plans/2026-12-render-constructs-bx2-box-relation.md`)
/// deletes them.
#[must_use = "the mark ends when the guard is dropped"]
pub struct LayoutAfterWalk {
    previous: bool,
}

impl LayoutAfterWalk {
    /// Start the mark. Call after the walk, before layout.
    pub fn begin() -> Self {
        Self {
            previous: AFTER_WALK.replace(true),
        }
    }
}

impl Drop for LayoutAfterWalk {
    fn drop(&mut self) {
        AFTER_WALK.set(self.previous);
    }
}

/// A record of the parents table fixup runs on, for tests that compare the walk before
/// layout with the calls inside layout.
#[cfg(feature = "fixtures")]
pub mod trace {
    use elidex_ecs::Entity;

    thread_local! {
        static CALLS: std::cell::RefCell<Option<Vec<FixupCall>>> =
            const { std::cell::RefCell::new(None) };
    }

    /// One run of table fixup.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct FixupCall {
        /// The parent whose children fixup looked at.
        pub parent: Entity,
        /// Whether it ran inside layout, after the walk ([`super::LayoutAfterWalk`]).
        pub in_layout: bool,
    }

    /// Start recording on this thread, dropping what was recorded before.
    pub fn start() {
        CALLS.set(Some(Vec::new()));
    }

    /// Stop recording and return the calls.
    #[must_use]
    pub fn finish() -> Vec<FixupCall> {
        CALLS.take().unwrap_or_default()
    }

    pub(super) fn record(parent: Entity, in_layout: bool) {
        CALLS.with_borrow_mut(|calls| {
            if let Some(calls) = calls {
                calls.push(FixupCall { parent, in_layout });
            }
        });
    }
}

/// The box type of each source, if it has a box.
fn boxes(dom: &EcsDom, container: Container, sources: &[Source]) -> Vec<Option<Display>> {
    let nodes: Vec<Entity> = sources
        .iter()
        .filter(|source| source.kind != Kind::Contents)
        .map(|source| source.node)
        .collect();
    let mut boxes = table_part_boxes(dom, &nodes, container != Container::Other).into_iter();
    sources
        .iter()
        .map(|source| {
            if source.kind == Kind::Contents {
                None
            } else {
                boxes.next().flatten()
            }
        })
        .collect()
}

fn runs(container: Container, sources: &[Source], boxes: &[Option<Display>]) -> Vec<Run> {
    let mut runs: Vec<Run> = Vec::new();
    let mut open = false;
    let (mut left, mut previous) = (None, None);
    for (index, (source, &display)) in sources.iter().zip(boxes).enumerate() {
        let loose =
            source.kind != Kind::Wrapper && display.is_some_and(|display| container.wraps(display));
        if loose {
            match runs.last_mut().filter(|_| open) {
                Some(run)
                    if container != Container::Other
                        || sources[run.range.start].home == source.home =>
                {
                    run.range.end = index + 1;
                }
                _ => {
                    runs.push(Run {
                        range: index..index + 1,
                        left,
                        right: None,
                        previous,
                    });
                    open = true;
                }
            }
            left = None;
            continue;
        }
        if source.kind == Kind::Wrapper {
            if let Some(run) = runs.last_mut().filter(|_| open) {
                run.right = Some(index);
            }
        }
        // A child without a box lies between two members of one run only where it does
        // not have to move for that. Outside a table, and for `display: none` in a row or
        // a row group, it ends the run.
        let ends = display.is_some()
            || container == Container::Other
            || (source.kind == Kind::Hidden && container != Container::Table);
        if ends {
            open = false;
            left = (source.kind == Kind::Wrapper).then_some(index);
        }
        if display.is_some() {
            previous = Some(index);
        }
    }
    runs
}

/// The children of a table part, as table fixup and the readers of rows and cells see them.
pub(crate) struct PartChildren {
    pub(crate) nodes: Vec<Entity>,
    /// Whether the part is a slot that has had assigned nodes, so that its own children
    /// other than the [`ForeignTableWrapper`]s are out of the flat tree.
    pub(crate) own_children_out: bool,
}

/// The children of `part`, a table, row group or row, or a parent of misparented table
/// parts: its composed children, except for a slot that has a [`ForeignTableWrapper`]
/// among its own children. There they are the nodes still assigned to the slot, then its
/// marked wrappers in their order, and no fallback content.
///
/// The marked wrappers hold nodes that fixup moved out of the slot's assignment (see
/// [`Run::foreign`]). The slot had assigned nodes, so its own children are not in the
/// flat tree (DOM §4.2.2.3 find flattened slottables: fallback only when the slot has no
/// assigned nodes); moving them into the wrapper does not make the fallback appear. The
/// wrappers are the generated rows or cells of the part (CSS Tables 3 §2.2.1 step 2), so a
/// node assigned later joins the one beside it (step 2.1), and a row group's or row's
/// reader finds the rows (step 2.2) and cells (step 2.3) in them.
///
/// Every read of a table part's children in this crate goes through here, so that a slot
/// is read one way. Without slots this is `composed_children` and two component checks.
pub(crate) fn table_part_children(dom: &EcsDom, part: Entity) -> PartChildren {
    let composed = dom.composed_children(part);
    if dom.get_shadow_root(part).is_some() || !dom.is_slot_element(part) {
        return PartChildren {
            nodes: composed,
            own_children_out: false,
        };
    }
    let own = dom.children(part);
    let marked: Vec<Entity> = own
        .iter()
        .copied()
        .filter(|&node| dom.world().get::<&ForeignTableWrapper>(node).is_ok())
        .collect();
    let showing_fallback = composed == own;
    if marked.is_empty() {
        return PartChildren {
            nodes: composed,
            own_children_out: !showing_fallback,
        };
    }
    // With every assigned node moved, `composed_children` falls back to the own children.
    let mut nodes = if showing_fallback {
        Vec::new()
    } else {
        composed
    };
    nodes.extend(marked);
    PartChildren {
        nodes,
        own_children_out: true,
    }
}

/// Before which child of `home` a foreign run that starts with `first` goes: the one that
/// `first` is in or, if the box `previous` before the run is in the same one, the next.
/// `None` is the end.
fn place_in(
    dom: &EcsDom,
    parent: Entity,
    home: Entity,
    first: Entity,
    previous: Option<Entity>,
) -> Option<Entity> {
    let child_of_parent = |node: Entity| {
        let mut node = node;
        while let Some(outer) = dom.flat_tree_parent(node).filter(|&outer| outer != parent) {
            node = outer;
        }
        node
    };
    let place = child_of_parent(first);
    if dom.get_parent(place) != Some(home) {
        None
    } else if previous.map(child_of_parent) == Some(place) {
        dom.get_next_sibling(place)
    } else {
        Some(place)
    }
}

fn create_wrapper(
    dom: &mut EcsDom,
    home: Entity,
    reference: Option<Entity>,
    tag: &str,
    style: ComputedStyle,
) -> Option<Entity> {
    let owner = dom.node_document_for_new_nodes(home);
    let wrapper = dom.create_element_with_owner(tag, Attributes::default(), owner);
    if !dom.insert_children_before(home, &[wrapper], reference) {
        let _ = dom.destroy_entity(wrapper);
        return None;
    }
    let _ = dom
        .world_mut()
        .insert(wrapper, (AnonymousTableMarker, style));
    Some(wrapper)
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
        list_style_position: parent_style.list_style_position,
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
