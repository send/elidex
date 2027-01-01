//! Layout orchestrator for elidex.
//!
//! Routes layout to the appropriate algorithm crate (block, flex, grid)
//! based on each element's `display` value. Re-exports shared types
//! from `elidex-layout-block`.

mod formatting;
pub mod hit_test;
mod intrinsic;
mod layout;
mod rendered_text;

pub use rendered_text::{rendered_text_items, RenderedTextItem};

// Re-export shared types and utilities from subcrates.
pub use elidex_layout_block::helpers::geometry_applies;
pub use elidex_layout_block::{
    block, inline, resolve_padding, sanitize, sanitize_border, sanitize_padding, BreakToken,
    BreakTokenData, FragmentainerContext, FragmentationType, IntrinsicSizes, LayoutInput,
    LayoutOutcome, MAX_LAYOUT_DEPTH,
};
pub use hit_test::{hit_test, hit_test_with_scroll, HitTestQuery, HitTestResult};
pub use layout::{
    dispatch_layout_child, document_to_print, element_scroll_axes, layout_fragmented,
    layout_fragmented_with_tokens, layout_page_entry, layout_paged, layout_pages_with_tokens,
    layout_tree, partial_layout, principal_flow, screen_content_extent, LayoutEntry, PageFragment,
    ScreenViewport, MAX_FRAGMENTS,
};
