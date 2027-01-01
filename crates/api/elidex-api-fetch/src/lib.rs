//! Engine-independent Fetch API protocol types and utilities.
//!
//! This crate provides the WHATWG Fetch spec logic that is shared across
//! script engine bindings (boa, future elidex-js bytecode VM, etc.).
//! It does NOT depend on any JS engine crate.

mod cors;
mod header_list;
mod headers;
pub use header_list::{combine_header_values, header_groups};
mod length;
mod response;

pub use cors::{filter_headers_for_cors_response, is_forbidden_response_header};
pub use headers::{
    is_forbidden_method, is_forbidden_request_header, is_javascript_mime_essence,
    is_valid_header_name, is_valid_header_value, normalize_method, normalized_header_range,
    script_mime_essence, split_header_value, HeaderGuard, FORBIDDEN_REQUEST_HEADERS, JS_MIME_TYPES,
};
pub use length::{extract_length, LengthError};
pub use response::{is_valid_status_text, status_text_for, ResponseParts, REDIRECT_STATUSES};
