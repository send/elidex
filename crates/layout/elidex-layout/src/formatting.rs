//! The one classification of a box by the formatting context of its contents, and the value
//! that hands it to the formatters.
//!
//! Layout (`dispatch_inner`), the measure and the fixup walk match on it, each with an arm for
//! every kind. It is a pure function of the box's style, computed when it is asked for.

use crate::intrinsic::content_sizes_by_context;
use crate::layout::dispatch_layout_child;
use elidex_layout_block::FormattingDispatch;
use elidex_plugin::{ComputedStyle, Display};

/// What lays out a box's contents: its formatting context (CSS Display 3 §2.2; Multicol 1 §2
/// for a block container with columns), or `Contents` for a box that is not generated
/// (Display 3 §2.5).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FormattingContext {
    Contents,
    Block,
    Multicol,
    Flex,
    Grid,
    Table,
}

/// The formatting context that `style` gives. Whether the box is replaced is not asked here:
/// the measure and the block formatter ask it, the other formatters do not
/// (`#11-replaced-element-with-table-display`, `#11-button-layout`).
pub(crate) fn formatting_context(style: &ComputedStyle) -> FormattingContext {
    match style.display {
        Display::Contents => FormattingContext::Contents,
        Display::Flex | Display::InlineFlex => FormattingContext::Flex,
        Display::Grid | Display::InlineGrid => FormattingContext::Grid,
        Display::Table | Display::InlineTable => FormattingContext::Table,
        Display::Inline
        | Display::Block
        | Display::FlowRoot
        | Display::InlineBlock
        | Display::None
        | Display::ListItem
        | Display::TableCaption
        | Display::TableRow
        | Display::TableCell
        | Display::TableRowGroup
        | Display::TableHeaderGroup
        | Display::TableFooterGroup
        | Display::TableColumn
        | Display::TableColumnGroup => {
            if elidex_plugin::is_multicol(style) {
                FormattingContext::Multicol
            } else {
                FormattingContext::Block
            }
        }
    }
}

/// The value every formatter gets: each box is laid out and measured by the formatting context
/// that [`formatting_context`] names.
pub(crate) const DISPATCH: FormattingDispatch =
    FormattingDispatch::new(dispatch_layout_child, content_sizes_by_context);

#[cfg(test)]
mod tests {
    use super::FormattingContext::{Block, Contents, Flex, Grid, Multicol, Table};
    use super::*;

    /// Every value, without and with `column-count`
    /// (`docs/plans/2026-12-intrinsic-entry-pr.md` §4.2).
    #[test]
    fn every_display_value_with_and_without_columns() {
        for (display, plain, with_columns) in [
            (Display::Inline, Block, Block),
            (Display::Block, Block, Multicol),
            (Display::FlowRoot, Block, Multicol),
            (Display::InlineBlock, Block, Multicol),
            (Display::None, Block, Block),
            (Display::Flex, Flex, Flex),
            (Display::InlineFlex, Flex, Flex),
            (Display::ListItem, Block, Multicol),
            (Display::Grid, Grid, Grid),
            (Display::InlineGrid, Grid, Grid),
            (Display::Table, Table, Table),
            (Display::InlineTable, Table, Table),
            (Display::TableCaption, Block, Multicol),
            (Display::TableRow, Block, Block),
            (Display::TableCell, Block, Multicol),
            (Display::TableRowGroup, Block, Block),
            (Display::TableHeaderGroup, Block, Block),
            (Display::TableFooterGroup, Block, Block),
            (Display::TableColumn, Block, Block),
            (Display::TableColumnGroup, Block, Block),
            (Display::Contents, Contents, Contents),
        ] {
            for (column_count, expected) in [(None, plain), (Some(2), with_columns)] {
                let style = ComputedStyle {
                    display,
                    column_count,
                    ..Default::default()
                };
                assert_eq!(
                    formatting_context(&style),
                    expected,
                    "{display:?} {column_count:?}"
                );
            }
        }
    }
}
