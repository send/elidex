//! Element-level DOM API handlers: appendChild, insertBefore, removeChild,
//! getAttribute/setAttribute/removeAttribute, textContent, and HTML serialization.

mod attrs;
pub mod details_exclusion;
pub mod document_base;
pub mod enumerated_reflect;
pub mod href_accessor;
mod inheritance;
mod input_checkedness;
pub(crate) mod layout_query;
mod markup;
pub mod numeric_reflect;
pub mod parser_bases;
mod props;
pub(crate) mod rendered_text;
pub(crate) mod select;
mod select_selection;
pub mod svg_string;
pub mod table_mutation;
pub(crate) mod tree;
pub mod url_components;

pub use attrs::{camel_to_data_attr, data_attr_to_camel, decode_dataset_keys};
pub use attrs::{
    DatasetDelete, DatasetGet, DatasetKeys, DatasetSet, GetAttributeNames, GetClassName, GetId,
    HasAttribute, HasAttributes, SetClassName, SetId, ToggleAttribute,
};
pub use inheritance::is_content_editable;
pub use input_checkedness::{InputSetChecked, InputSetIndeterminate};
pub use layout_query::{
    bounding_client_rect, element_scroll_offset, GetBoundingClientRect, GetClientHeight,
    GetClientLeft, GetClientRects, GetClientTop, GetClientWidth, GetOffsetHeight, GetOffsetLeft,
    GetOffsetParent, GetOffsetTop, GetOffsetWidth, GetScrollHeight, GetScrollLeft, GetScrollTop,
    GetScrollWidth, ScrollAxis, ScrollIntoView,
};
pub use markup::{
    serialize_html_utf8, serialize_inner_html, serialize_inner_html_with_options,
    serialize_node_to_string, serialize_outer_html, serialize_outer_html_with_options,
    SerializeOptions,
};
pub use props::{GetAttribute, RemoveAttribute, SetAttribute};
pub use select::{OptionsAdd, OptionsRemove, OptionsSetIndex, OptionsSetLength};
pub use select_selection::{OptionSetSelected, SelectSetSelectedIndex, SelectSetValue};
pub use tree::{
    collect_text_content, validate_attribute_name, AppendChild, InsertAdjacentElement,
    InsertAdjacentText, InsertBefore, RemoveChild, ReplaceChild,
};

// Tests are split by category to keep each file under the 1000-line
// convention.  `unused_must_use` is allowed because individual test
// bodies invoke mutation handlers (append_child / set_attribute /
// dataset.set / etc.) without binding the `Result` they return —
// the assertion target is always observed dom state, not the handler
// return value.
#[cfg(test)]
mod href_encoding_tests;
#[cfg(test)]
#[allow(unused_must_use)]
mod tests_attrs;
#[cfg(test)]
#[allow(unused_must_use)]
mod tests_insert_adjacent;
#[cfg(test)]
#[allow(unused_must_use)]
mod tests_markup;
#[cfg(test)]
#[allow(unused_must_use)]
mod tests_select;
#[cfg(test)]
#[allow(unused_must_use)]
mod tests_tree;
