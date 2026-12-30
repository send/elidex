//! Column selection for painting, hit testing and geometry after layout.

use crate::containing_box::containing_box_of;
use crate::{EcsDom, Entity, InColumn, PseudoElementMarker, MAX_ANCESTOR_DEPTH};
use elidex_plugin::{ComputedStyle, Display, Position};

/// What is painted or hit as one piece.
#[derive(Clone, Copy, Debug)]
pub enum ColumnPart {
    /// A box, or a text that is in no recorded line.
    Node(Entity),
    /// A line, by the first node of its run and the `column` of its
    /// [`InlineFragment`](crate::InlineFragment).
    Line(Entity, Option<u32>),
}

/// What [`ColumnSelection::column_of`] answers.
#[derive(Clone, Copy, Debug)]
pub struct ColumnPlace {
    /// The innermost broken block box that contains the part.
    pub block: Entity,
    /// The column in which the part lies: the one that layout recorded, or the last one of
    /// `block` if there is no record. `block` has a fragment there.
    pub column: u32,
    /// Whether the part is a box whose content can be in other columns than the box: an
    /// inline box in a run, or an element with `display: contents`.
    pub is_open: bool,
}

fn is_absolute(dom: &EcsDom, node: Entity) -> bool {
    let style = dom.world().get::<&ComputedStyle>(node);
    style.is_ok_and(|style| is_absolutely_positioned(&style))
}

/// Whether the columns of `container` break this box, and it is a block container. A flex,
/// grid or table container that breaks is painted as one box.
fn is_broken_block(dom: &EcsDom, node: Entity, container: Entity) -> bool {
    let last = dom.fragment_tree().fragment_or_last(node, container, None);
    last.is_some_and(|fragment| fragment.consumable)
}

/// The place in `broken` in this column if it has a fragment there, else in its last one.
fn place_in(
    dom: &EcsDom,
    broken: Entity,
    container: Entity,
    column: Option<u32>,
) -> Option<ColumnPlace> {
    let tree = dom.fragment_tree();
    let found = tree.fragment_or_last(broken, container, column)?;
    Some(ColumnPlace {
        block: broken,
        column: found.fragmentainer,
        is_open: false,
    })
}

/// Returns `true` if the display value establishes a block-level box.
///
/// Atomic inline-level boxes (`inline-block`, `inline-flex`, `inline-grid`,
/// `inline-table`) are NOT block-level — they participate in inline
/// formatting context (CSS 2.1 §9.2.2) and are laid out as atomic units
/// within inline flow.
#[must_use]
pub fn is_block_level(display: Display) -> bool {
    matches!(
        display,
        Display::Block
            | Display::FlowRoot
            | Display::Flex
            | Display::Grid
            | Display::ListItem
            | Display::Table
            | Display::TableCaption
            | Display::TableRowGroup
            | Display::TableHeaderGroup
            | Display::TableFooterGroup
            | Display::TableRow
            | Display::TableCell
            | Display::TableColumn
            | Display::TableColumnGroup
    )
}

/// Returns `true` if the element is absolutely positioned (absolute or fixed).
#[must_use]
pub fn is_absolutely_positioned(style: &ComputedStyle) -> bool {
    matches!(style.position, Position::Absolute | Position::Fixed)
}

/// Returns true if `display` is an atomic inline-level box that establishes
/// its own formatting context (e.g. `inline-block`, `inline-flex`).
fn is_atomic_inline(display: Display) -> bool {
    matches!(
        display,
        Display::InlineBlock | Display::InlineFlex | Display::InlineGrid | Display::InlineTable
    )
}

/// What an element child of an inline run is to the run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InlineChild {
    /// `display: none`: no box.
    Hidden,
    /// Absolutely positioned: a placeholder for its static position.
    OutOfFlow,
    /// An atomic inline-level box, laid out by the dispatcher: an `inline-*` display, or an
    /// element with `display: inline` that `is_atomic_inline_element` names.
    Atomic,
    /// A pseudo-element: its generated text, no children.
    Generated,
    /// A `br` element: a forced line break, no children.
    Break,
    /// An inline element: its composed children continue the run.
    Inline,
}

/// The form component determines which widgets occupy an atomic inline box.
/// This keeps the ECS independent of the form implementation.
pub trait InlineControl: hecs::Component {
    /// Whether this control participates as an atomic item on its line.
    fn is_atomic_inline(&self) -> bool;
}

/// Pick a fragment from a nonempty run of consecutive columns (CSS Break 3 §5.5).
/// An unrecorded or absent column uses the last fragment.
///
/// # Panics
/// Panics if `fragments` is empty.
#[must_use]
pub fn fragment_in_column_or_last<T>(
    fragments: &[T],
    first_column: u32,
    column: Option<u32>,
) -> &T {
    let index = column.and_then(|column| column.checked_sub(first_column));
    let fragment = index.and_then(|index| fragments.get(index as usize));
    fragment.unwrap_or_else(|| &fragments[fragments.len() - 1])
}

/// Column lookup and inline classification with a single choice of control component.
pub struct ColumnSelection<C>(std::marker::PhantomData<C>);

impl<C: InlineControl> ColumnSelection<C> {
    /// The innermost broken block box of the multicol `container` that contains `part`, and the
    /// column in which the part lies. `None` if no such box contains it: then no effect of a
    /// fragment reaches it.
    ///
    /// The records in the tree can be older than the last layout.
    #[must_use]
    pub fn column_of(dom: &EcsDom, mut part: ColumnPart, container: Entity) -> Option<ColumnPlace> {
        let (ColumnPart::Node(node) | ColumnPart::Line(node, _)) = part;
        // The part and the boxes around it.
        let mut way = vec![node];
        for _ in 0..MAX_ANCESTOR_DEPTH {
            let current = *way.last()?;
            if is_absolute(dom, current) {
                let block = containing_box_of(dom, current)?;
                if is_broken_block(dom, block, container) {
                    return place_in(dom, block, container, None);
                }
                // The part is where the box is that contains it.
                part = ColumnPart::Node(block);
                way = vec![block];
                continue;
            }
            let parent = dom.flat_tree_parent(current)?;
            if is_broken_block(dom, parent, container) {
                let (column, is_open) = Self::recorded(dom, &way, part);
                let mut place = place_in(dom, parent, container, column)?;
                // Not if the part is an absolute box in the box that this says it of.
                place.is_open = is_open && way[0] == node;
                return Some(place);
            }
            way.push(parent);
        }
        None
    }

    /// The column that layout recorded for `part`, the first node of `way`, and whether that node
    /// is an open box ([`ColumnPlace::is_open`]). The last node is a child of the broken box.
    fn recorded(dom: &EcsDom, way: &[Entity], part: ColumnPart) -> (Option<u32>, bool) {
        let world = dom.world();
        let record = |node| world.get::<&InColumn>(node).ok().map(|column| column.0);
        let style = |node| world.get::<&ComputedStyle>(node).ok();
        let is_contents =
            |node| style(node).is_some_and(|style| style.display == Display::Contents);
        let is_open = is_contents(way[0]);
        // A box with `display: contents` is no box, so what is in it counts as a child.
        let mut boxes = way.iter().rev().copied().filter(|&node| !is_contents(node));
        let Some(child) = boxes.next() else {
            return (None, is_open);
        };
        if style(child).is_some_and(|style| is_block_level(style.display)) {
            return (record(child), is_open);
        }
        // The part is in a run of inline content.
        let mut inline = None;
        for node in std::iter::once(child).chain(boxes) {
            let Some(style) = style(node) else { continue };
            match Self::inline_child(dom, node, &style) {
                // A line is not in the atomic with which its run begins.
                InlineChild::Atomic if matches!(part, ColumnPart::Line(first, _) if first == node) =>
                    {}
                InlineChild::Atomic => return (record(node).or_else(|| record(child)), is_open),
                InlineChild::Inline => inline = Some(node),
                _ => {}
            }
        }
        let own = match part {
            ColumnPart::Line(_, column) => column,
            ColumnPart::Node(_) => inline.and_then(record),
        };
        let is_open = is_open || inline == Some(way[0]);
        (own.or_else(|| record(child)), is_open)
    }

    /// How the inline item collection treats the element `child` with `style`. An
    /// [`InlineChild::Inline`] element's `composed_children` are collected in turn, down to
    /// `MAX_LAYOUT_DEPTH` levels below the run.
    #[must_use]
    pub fn inline_child(dom: &EcsDom, child: Entity, style: &ComputedStyle) -> InlineChild {
        if style.display == Display::None {
            InlineChild::Hidden
        } else if style.display != Display::Contents && is_absolutely_positioned(style) {
            InlineChild::OutOfFlow
        } else if is_atomic_inline(style.display)
            || (style.display == Display::Inline && Self::is_atomic_inline_element(dom, child))
        {
            // An atomic inline is an inline-level box that establishes a formatting context or
            // is replaced (CSS Display 3 §A, *atomic inline*): an `inline-*` display, or an
            // element with `display: inline` that is replaced or a widget HTML §15.5 renders as
            // `inline-block` (`is_atomic_inline_element`).
            InlineChild::Atomic
        } else if dom.world().get::<&PseudoElementMarker>(child).is_ok() {
            InlineChild::Generated
        } else if style.display == Display::Inline
            && dom.has_tag(child, "br")
            && dom.is_html_namespace(child)
        {
            InlineChild::Break
        } else {
            InlineChild::Inline
        }
    }

    /// Whether an element with `display: inline` is one atomic item on its line (CSS Display 3
    /// §A, *atomic inline*): a replaced element (an image, canvas or iframe), or a widget HTML §15.5
    /// renders as an `inline-block` box — an `<input>` of any type but hidden (§15.5.6–12), a
    /// `<button>` (§15.5.3–4, button layout), a `<meter>` (§15.5.14), a `<progress>` (§15.5.15),
    /// a `<select>` (§15.5.16) and a `<textarea>` (§15.5.17). A widget whose content is not
    /// substituted lays out its children inside the atomic box. `<output>` (HTML §4.10.12) and a
    /// hidden `<input>` are ordinary inline elements: a hidden `<input>` is sized as a replaced
    /// box of natural size zero where it is laid out as a box, but takes no room on a line.
    #[must_use]
    pub fn is_atomic_inline_element(dom: &EcsDom, entity: Entity) -> bool {
        match dom.world().get::<&C>(entity) {
            Ok(control) => control.is_atomic_inline(),
            Err(_) => {
                dom.image_dimensions(entity).is_some()
                    || dom.world().get::<&crate::IframeData>(entity).is_ok()
            }
        }
    }
}
