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

use std::collections::BTreeSet;
use std::ops::Range;

use crate::structure::climb;
use elidex_ecs::{AnonymousTableMarker, Attributes, EcsDom, Entity, TagType};
use elidex_layout_block::table_parts::{
    is_proper_table_child, is_table_non_root, table_part_boxes,
};
use elidex_layout_block::{get_style, try_get_style};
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
    /// A contents box whose children were omitted. Runs end here.
    Boundary,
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

fn collect(dom: &EcsDom, container: Container, parent: Entity) -> Vec<Source> {
    let children = dom.composed_children(parent);
    let mut sources = Vec::with_capacity(children.len());
    let skipped = elidex_layout_block::helpers::visit_contents(
        dom,
        &children,
        0,
        EcsDom::composed_children,
        |node| {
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
            kind == Kind::Contents
        },
    );
    // The two lists have the same order. Only scan again on omission.
    let mut remaining = sources.iter_mut();
    for node in skipped {
        if let Some(source) = remaining.find(|s| s.node == node) {
            source.kind = Kind::Boundary;
        }
    }
    sources
}

/// The children of `parent` as fixup of it as `container` reads them ([`collect`]):
/// `contents` elements looked through where the readers of the container do so, each
/// listed before its own children.
pub(crate) fn sources_of(dom: &EcsDom, parent: Entity, container: Container) -> Vec<Entity> {
    // Slot detection still needs every visible sibling of a skipped branch.
    let sources = collect(dom, container, parent);
    sources.into_iter().map(|source| source.node).collect()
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

/// Whether [`fixup`] of `parent` would move a child into a wrapper.
pub(crate) fn has_loose_children(dom: &EcsDom, parent: Entity, container: Container) -> bool {
    let sources = collect(dom, container, parent);
    !runs(container, &sources, &boxes(dom, container, &sources)).is_empty()
}

/// Give the children of `parent` the anonymous wrappers they need, and return all its
/// wrappers.
pub(crate) fn fixup(dom: &mut EcsDom, parent: Entity, container: Container) -> Vec<Entity> {
    let sources = collect(dom, container, parent);
    let (tag, display) = container.wrapper();
    let parent_style = get_style(dom, parent);
    let mut wrappers = Vec::new();
    for source in sources.iter().filter(|s| s.kind == Kind::Wrapper) {
        // A restyle matched the wrapper's tag against the author's rules; an anonymous
        // box takes no styling but inheritance (§2.2.2).
        let style = inherit_for_anonymous(&parent_style, display);
        let _ = dom.world_mut().insert_one(source.node, style);
        wrappers.push(source.node);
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
    #[cfg(feature = "fixtures")]
    trace::record(parent, AFTER_WALK.with_borrow(Option::is_some), false);
    debug_assert!(
        !written || fixes_inside_layout(dom, parent),
        "table fixup inside layout wrote to {parent:?}, a parent the fixup walk did not visit"
    );
    wrappers
}

thread_local! {
    /// The tables the fixup walk left out, while layout after it runs.
    static AFTER_WALK: std::cell::RefCell<Option<BTreeSet<Entity>>> =
        const { std::cell::RefCell::new(None) };
}

/// Marks, while it lives, the layout that follows the fixup walk of `elidex-layout`. Table
/// layout then only reads the rows and cells, except where `fixes_inside_layout` says the
/// walk did not fix them, and a debug build asserts that fixup writes nothing anywhere else.
#[must_use = "the mark ends when the guard is dropped"]
pub struct LayoutAfterWalk {
    previous: Option<BTreeSet<Entity>>,
}

impl LayoutAfterWalk {
    /// Start the mark, with the tables the walk left out. Call after the walk, before layout.
    pub fn begin(left_out: BTreeSet<Entity>) -> Self {
        Self {
            previous: AFTER_WALK.replace(Some(left_out)),
        }
    }
}

impl Drop for LayoutAfterWalk {
    fn drop(&mut self) {
        AFTER_WALK.set(self.previous.take());
    }
}

/// Whether layout or the measure has to run fixup on `parent`, a table or a node below one,
/// itself: there was no walk, or the walk left out `parent` or a table above it. The set of the
/// walk answers, not the slots that are there now: fixup of a row moves its slot into a cell.
pub(crate) fn fixes_inside_layout(dom: &EcsDom, parent: Entity) -> bool {
    AFTER_WALK.with_borrow(|mark| match mark {
        None => true,
        Some(left_out) if left_out.is_empty() => false,
        Some(left_out) => climb(dom, parent, None, |node| left_out.contains(&node)).is_some(),
    })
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
        /// Whether table layout only read the parent's children, without running fixup.
        pub read_only: bool,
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

    /// Record that layout read a table, its row groups and its rows without running fixup.
    pub(crate) fn record_read(table: Entity, row_groups: &[Entity], rows: &[crate::RowInfo]) {
        let rows = rows.iter().map(|row| row.entity);
        let groups = row_groups.iter().copied();
        for parent in std::iter::once(table).chain(groups).chain(rows) {
            record(parent, true, true);
        }
    }

    pub(super) fn record(parent: Entity, in_layout: bool, read_only: bool) {
        CALLS.with_borrow_mut(|calls| {
            if let Some(calls) = calls {
                calls.push(FixupCall {
                    parent,
                    in_layout,
                    read_only,
                });
            }
        });
    }
}

/// The box type of each source, if it has a box.
fn boxes(dom: &EcsDom, container: Container, sources: &[Source]) -> Vec<Option<Display>> {
    let nodes: Vec<Entity> = sources
        .iter()
        .filter(|source| !matches!(source.kind, Kind::Contents | Kind::Boundary))
        .map(|source| source.node)
        .collect();
    let mut boxes = table_part_boxes(dom, &nodes, container != Container::Other).into_iter();
    sources
        .iter()
        .map(|source| {
            if matches!(source.kind, Kind::Contents | Kind::Boundary) {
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
            || source.kind == Kind::Boundary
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
        pointer_events: parent_style.pointer_events,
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
