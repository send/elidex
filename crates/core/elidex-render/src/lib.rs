//! Rendering backend for elidex.
//!
//! Converts a laid-out DOM (with [`LayoutBox`](elidex_plugin::LayoutBox) components)
//! into a display list, then renders via Vello + wgpu.

mod builder;
mod display_list;
mod picture;
mod vello_backend;

pub use builder::{
    build_display_list, build_display_list_with_caret, build_display_list_with_scroll,
    build_screen_list, text_field_caret, text_field_position_at, BackgroundSite, BackgroundUse,
    BackgroundUses, FieldCaret,
};
pub use builder::{build_paged_display_lists, build_paged_display_lists_interleaved};
pub use display_list::{DisplayItem, DisplayList, GlyphEntry, PagedDisplayList, TilePattern};
pub use picture::{FrameChange, Picture, PictureUpdate};
pub use vello_backend::{ContentPlacement, VelloRenderer};
