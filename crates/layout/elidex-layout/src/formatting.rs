//! The value that hands a box to the formatters.

use crate::intrinsic::content_sizes_by_context;
use crate::layout::dispatch_layout_child;
use elidex_layout_block::FormattingDispatch;

/// The value every formatter gets: each box is laid out and measured by the formatting context
/// that [`formatting_context`] names.
///
/// [`formatting_context`]: elidex_layout_block::formatting::formatting_context
pub(crate) const DISPATCH: FormattingDispatch =
    FormattingDispatch::new(dispatch_layout_child, content_sizes_by_context);
