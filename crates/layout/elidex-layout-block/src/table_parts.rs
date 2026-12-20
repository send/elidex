//! Which children of a table part generate a box (CSS Tables 3 §2.2.1, stage 1).

use elidex_ecs::{EcsDom, Entity, NodeKind, PseudoElementMarker, TextContent};
use elidex_plugin::Display;

/// Whether a box of this type is a *table-non-root* box (CSS Tables 3 §2.1.1).
#[must_use]
pub fn is_table_non_root(display: Display) -> bool {
    display == Display::TableCell || is_proper_table_child(display)
}

/// Whether a box of this type is a *proper table child* (CSS Tables 3 §2.1.1).
#[must_use]
pub fn is_proper_table_child(display: Display) -> bool {
    matches!(
        display,
        Display::TableRow
            | Display::TableRowGroup
            | Display::TableHeaderGroup
            | Display::TableFooterGroup
            | Display::TableCaption
            | Display::TableColumn
            | Display::TableColumnGroup
    )
}

/// Whether a box of this type is a row group (CSS Tables 3 §2.1).
#[must_use]
pub fn is_table_row_group(display: Display) -> bool {
    matches!(
        display,
        Display::TableRowGroup | Display::TableHeaderGroup | Display::TableFooterGroup
    )
}

/// Whether a box of this type is a row or a row group. Its cells draw its background
/// (CSS Tables 3 §5.3.2), and it draws nothing itself.
#[must_use]
pub fn is_table_row_track(display: Display) -> bool {
    display == Display::TableRow || is_table_row_group(display)
}

/// The row groups and rows that the cell is in, in the order in which the cell draws
/// their backgrounds (CSS Tables 3 §5.3.2, layers 4 and 5).
#[must_use]
pub fn row_tracks_of_cell(dom: &EcsDom, cell: Entity) -> [Option<Entity>; 2] {
    // The nearest ancestor box, if it is a track.
    let track = |entity: Entity| {
        let mut entity = entity;
        loop {
            entity = dom.flat_tree_parent(entity)?;
            match crate::try_get_style(dom, entity)?.display {
                Display::Contents => {}
                display => return is_table_row_track(display).then_some((entity, display)),
            }
        }
    };
    match track(cell) {
        Some((row, Display::TableRow)) => {
            let group = track(row).filter(|&(_, display)| is_table_row_group(display));
            [group.map(|(group, _)| group), Some(row)]
        }
        _ => [None, None],
    }
}

/// The box type of each of `children`, or `None` for one that generates no box:
/// `display: none`, a node that is neither an element nor text, and white space
/// that §2.2.1 steps 1.3 and 1.4 discard.
///
/// `tabular` says whether the parent is a *tabular container* (a table, a row group
/// or a row), which is what step 1.4 asks.
#[must_use]
pub fn table_part_boxes(dom: &EcsDom, children: &[Entity], tabular: bool) -> Vec<Option<Display>> {
    enum Child {
        Boxless,
        Space,
        Box(Display),
    }
    let kinds: Vec<Child> = children
        .iter()
        .map(|&child| {
            // A `::before` or `::after` holds its text itself, but is a box of its own type.
            let generated = dom.world().get::<&PseudoElementMarker>(child).is_ok();
            if let (false, Ok(text)) = (generated, dom.world().get::<&TextContent>(child)) {
                return if text.0.units().all(is_white_space) {
                    Child::Space
                } else {
                    Child::Box(Display::Inline)
                };
            }
            match crate::try_get_style(dom, child).map(|style| style.display) {
                Some(Display::None) => Child::Boxless,
                Some(display) => Child::Box(display),
                None if dom
                    .node_kind(child)
                    .is_some_and(|kind| kind != NodeKind::Element) =>
                {
                    Child::Boxless
                }
                None => Child::Box(Display::Inline),
            }
        })
        .collect();

    // For each child, whether the box beside it on that side is a table-non-root
    // box; `None` when there is no box on that side.
    let beside = |kinds: &mut dyn Iterator<Item = &Child>| {
        let mut last = None;
        kinds
            .map(|kind| {
                let seen = last;
                if let Child::Box(display) = kind {
                    last = Some(is_table_non_root(*display));
                }
                seen
            })
            .collect::<Vec<_>>()
    };
    let before = beside(&mut kinds.iter());
    let mut after = beside(&mut kinds.iter().rev());
    after.reverse();

    kinds
        .iter()
        .zip(before.into_iter().zip(after))
        .map(|(kind, sides)| match kind {
            Child::Boxless => None,
            Child::Box(display) => Some(*display),
            Child::Space => {
                let discarded = match sides {
                    (Some(before), Some(after)) => before && after,
                    (Some(only), None) | (None, Some(only)) => tabular && only,
                    (None, None) => tabular,
                };
                (!discarded).then_some(Display::Inline)
            }
        })
        .collect()
}

/// White space of CSS Text 3 §4: spaces, tabs and segment breaks (LF in the DOM), and
/// the carriage return, which §4.1 treats like a space.
fn is_white_space(unit: u16) -> bool {
    matches!(unit, 0x20 | 0x09 | 0x0A | 0x0D)
}
