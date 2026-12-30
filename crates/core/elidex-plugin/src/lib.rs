//! Plugin system traits and registry for elidex.
//!
//! This crate defines the core plugin traits, spec-level enums, and the
//! generic `PluginRegistry` used throughout the elidex browser engine.
//!
//! # Synchronous callback contract
//!
//! Every synchronous plugin callback, including metadata queries, must return
//! in finite time for every permitted input. Its return must never depend,
//! directly or indirectly, on work that can proceed only after this invocation
//! releases a thread, capacity slot, or lock.

pub mod background;
mod channel;
mod closing_flag;
mod color;
pub mod component_values;
mod computed_style;
mod csp;
mod css_keywords;
pub mod css_resolve;
pub mod css_serialization;
mod dom_string;
mod error;
mod event_types;
mod forgiving_base64;
pub mod handlers;
pub mod html_integer;
pub mod ipc_channel;
mod js_value;
mod layout_types;
mod logical;
mod mime;
mod navigable;
mod numeric_interpolation;
pub mod origin;
mod platform_interface;
pub mod process_sandbox;
mod registry;
pub mod sandbox;
mod script_thread;
mod shorthand;
mod spec_level;
mod traits;
pub mod transform_math;
pub mod url_security;
mod values;

pub use channel::{channel_pair, LocalChannel};
pub use closing_flag::ClosingFlag;
/// CSS `<color>` grammar, co-located with the [`CssColor`] type it produces so
/// CSS (`elidex-css`) and form (`elidex-form`) share one parse home.
pub use color::{named_color, parse_color};
pub use computed_style::{
    is_multicol, validate_area_rectangles, AlignContent, AlignItems, AlignSelf, AlignmentSafety,
    AutoRepeatMode, AutoRepeatTracks, BorderCollapse, BorderSide, BorderStyle, BoxDecorationBreak,
    BoxSizing, BreakInsideValue, BreakValue, CaptionSide, Clear, ColumnFill, ColumnSpan,
    ComputedStyle, ContentItem, ContentValue, CounterResetEntry, CounterResetKind, Dimension,
    Direction, Display, EmptyCells, FlexBasis, FlexDirection, FlexWrap, Float, FontStyle, Gap,
    GridAutoFlow, GridLine, GridTemplateAreas, GridTrackList, JustifyContent, JustifyItems,
    JustifySelf, LineHeight, ListStylePosition, ListStyleType, MarginBoxContent, MulticolInfo,
    NamedPageSize, Overflow, PageGeometry, PageSelector, PointerEvents, Position, PreparedPage,
    PreparedPages, TableLayout, TextAlign, TextDecorationLine, TextDecorationStyle, TextIndent,
    TextOrientation, TextTransform, TrackBreadth, TrackRepeat, TrackSection, TrackSize,
    UnicodeBidi, VerticalAlign, ViewportOverflow, Visibility, WhiteSpace, WritingMode,
};
pub use csp::{
    is_framing_allowed, parse_frame_ancestors, FrameAncestorSource, FrameAncestorsPolicy,
};
pub use css_keywords::{is_css_wide_keyword, is_excluded_custom_ident};
pub use dom_string::DomString;
pub use error::ParseError;
pub use event_types::{
    AnimationEventData, AnimationEventInit, ClipboardEventInit, CloseEventData, CloseEventInit,
    CompositionEventData, CompositionEventInit, ErrorEventData, EventPayload, EventPhase,
    FocusEventInit, HashChangeEventData, HashChangeEventInit, InputEventData, InputEventInit,
    KeyboardEventData, KeyboardEventInit, MessageEventData, MouseEventInit,
    PageTransitionEventInit, PointerEventData, ProgressEventData, TouchModifiers,
    TransitionEventData, TransitionEventInit, UiEventData, WheelEventInit,
};
pub use forgiving_base64::{forgiving_base64_decode, forgiving_base64_encode};
pub use ipc_channel::{IpcChannel, IpcRecvTimeoutError, IpcSendError, IpcTryRecvError};
pub use js_value::JsValue;
pub use layout_types::{
    BoxModel, CssSize, EdgeSizes, InlineClientRects, LayoutBox, LayoutContext, LayoutResult, Point,
    Rect, RenderedTextItem, Size, Vector,
};
pub use logical::{LogicalEdges, LogicalRect, LogicalSize, WritingModeContext};
pub use mime::{is_http_token, split_header_value, MimeType};
pub use navigable::NavigableId;
pub use numeric_interpolation::weighted_sum;
pub use origin::{
    can_have_url_rewritten, check_x_frame_options, parse_iframe_allow_attribute, AllowList,
    PermissionsPolicy, SecurityOrigin, MAX_IFRAME_DEPTH,
};
pub use platform_interface::PlatformInterface;
pub use process_sandbox::{PlatformSandbox, SandboxError, SandboxPolicy};
pub use registry::PluginRegistry;
pub use sandbox::{parse_sandboxing_directive, SandboxingFlagSet};
pub use script_thread::{spawn_script_thread, try_spawn_script_thread, SCRIPT_THREAD_STACK_SIZE};
/// Shared CSS shorthand-collapse helpers for
/// [`CssPropertyHandler::serialize_shorthand`] implementations. Homed in the base
/// crate so every handler crate can reach them (`elidex-css-flex` depends only on
/// `elidex-plugin`, not `elidex-css`).
pub use shorthand::{
    declaration_wins, serialize_axis_pair, serialize_omit_initial, serialize_rectangular,
};
pub use spec_level::{
    CssSpecLevel, DomSpecLevel, EngineMode, EsSpecLevel, HtmlSpecLevel, SpecLevelPolicy,
    StyleCompatPolicy, WebApiSpecLevel,
};
pub use traits::{
    AccessibilityRole, Attributes, Constraints, CssPropertyHandler, CssPropertyRegistry, CssRule,
    ElementData, HtmlElementHandler, LayoutModel, LayoutNode, NetworkMiddleware, ParseBehavior,
    PropertyDeclaration, ResolveContext,
};
pub use values::{
    escape_css_string, AngleOrDirection, BackfaceVisibility, CalcExpr, Comparison, CssColor,
    CssColorStop, CssValue, GradientValue, LengthUnit, TransformFunction, TransformStyle,
};

// ---------------------------------------------------------------------------
// Process model
// ---------------------------------------------------------------------------

/// Describes how renderer (content) threads are allocated.
///
/// Phase 3.5 implements `SingleProcess` only (all content in one thread).
/// Other variants are defined for future multi-process support.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ProcessModel {
    /// Each site (origin) gets its own renderer.
    SiteIsolation,
    /// Each tab gets its own renderer.
    PerTab,
    /// Renderers are shared across tabs up to a maximum count.
    Shared {
        /// Maximum number of concurrent renderer threads.
        max_renderers: usize,
    },
    /// Everything runs in a single process (current default).
    SingleProcess,
}

// ---------------------------------------------------------------------------
// Network types
// ---------------------------------------------------------------------------

/// An outgoing HTTP request that [`NetworkMiddleware`] may inspect or modify.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct HttpRequest {
    /// HTTP method (e.g. `"GET"`, `"POST"`).
    pub method: String,
    /// Request URL.
    pub url: String,
    /// Header name-value pairs.
    pub headers: Vec<(String, String)>,
}

/// An incoming HTTP response that [`NetworkMiddleware`] may inspect or modify.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct HttpResponse {
    /// HTTP status code.
    pub status: u16,
    /// Header name-value pairs.
    pub headers: Vec<(String, String)>,
}

/// Error returned by network middleware when a request or response is rejected.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NetworkError {
    /// The kind of network error.
    pub kind: NetworkErrorKind,
    /// A human-readable error message.
    pub message: String,
}

impl Default for NetworkError {
    fn default() -> Self {
        Self {
            kind: NetworkErrorKind::Other,
            message: String::new(),
        }
    }
}

impl std::fmt::Display for NetworkError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.message.is_empty() {
            write!(f, "{}", self.kind)
        } else {
            write!(f, "{}: {}", self.kind, self.message)
        }
    }
}

impl std::error::Error for NetworkError {}

/// The kind of network error.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum NetworkErrorKind {
    /// The remote host refused the connection.
    ConnectionRefused,
    /// The operation timed out.
    Timeout,
    /// DNS resolution failed.
    DnsFailure,
    /// TLS handshake or certificate error.
    TlsFailure,
    /// The request was blocked by SSRF protection.
    ///
    /// Emitted for three scenarios:
    /// - Unsupported URL scheme (only `http`/`https` allowed)
    /// - Host resolves to a private/reserved IP address
    /// - URL has no host component
    SsrfBlocked,
    /// An unclassified network error.
    #[default]
    Other,
}

impl std::fmt::Display for NetworkErrorKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ConnectionRefused => f.write_str("connection refused"),
            Self::Timeout => f.write_str("timeout"),
            Self::DnsFailure => f.write_str("DNS failure"),
            Self::TlsFailure => f.write_str("TLS failure"),
            Self::SsrfBlocked => f.write_str("SSRF blocked"),
            Self::Other => f.write_str("network error"),
        }
    }
}

// ---------------------------------------------------------------------------
// CSS parse helpers (shared by CSS property handler crates)
// ---------------------------------------------------------------------------

/// Register a CSS property handler for all its declared property names.
///
/// This is a shared helper to avoid duplicating the identical registration
/// pattern across CSS property handler crates. The handler is cloned once per
/// property name; all handlers are unit structs (zero-sized), so the clone is
/// free.
#[allow(clippy::needless_pass_by_value)] // handler.clone() requires ownership or &H; by-value is idiomatic here
pub fn register_css_handler<H: CssPropertyHandler + Clone + 'static>(
    registry: &mut CssPropertyRegistry,
    handler: H,
) {
    // Collect names first to release the borrow on `handler` before cloning into boxes.
    let names: Vec<String> = handler
        .property_names()
        .iter()
        .map(ToString::to_string)
        .collect();
    for name in names {
        registry.register_dynamic(name, Box::new(handler.clone()));
    }
}

/// Parse one represented list-style-type identifier (CSS Lists 3 §3.4).
/// The caller owns declaration boundaries and priority.
pub fn parse_list_style_type(
    input: &mut cssparser::Parser<'_, '_>,
) -> Result<CssValue, ParseError> {
    parse_decoded_keyword(input, ListStyleType::from_keyword)
}

/// Parse one marker position identifier (CSS Lists 3 §3.5).
pub fn parse_list_style_position(
    input: &mut cssparser::Parser<'_, '_>,
) -> Result<CssValue, ParseError> {
    parse_decoded_keyword(input, ListStylePosition::from_keyword)
}

/// Parse a specified alignment, retaining match-parent until the cascade (CSS Text 3 §6.1).
pub fn parse_text_align(input: &mut cssparser::Parser<'_, '_>) -> Result<CssValue, ParseError> {
    if input
        .try_parse(|i| i.expect_ident_matching("match-parent"))
        .is_ok()
    {
        return Ok(CssValue::Keyword("match-parent".into()));
    }
    parse_decoded_keyword(input, TextAlign::from_keyword)
}

fn parse_decoded_keyword<T: AsRef<str>>(
    input: &mut cssparser::Parser<'_, '_>,
    decode: fn(&str) -> Option<T>,
) -> Result<CssValue, ParseError> {
    let ident = input
        .expect_ident()
        .map_err(|_| ParseError::simple("expected identifier"))?;
    decode(ident)
        .map(|kind| css_resolve::keyword_from(&kind))
        .ok_or_else(|| ParseError {
            property: String::new(),
            input: ident.to_ascii_lowercase(),
            message: "unexpected keyword".into(),
        })
}

/// Parse a CSS keyword from the input, accepting only values in `allowed`.
///
/// Returns `CssValue::Keyword(lowercase)` on success. This is a shared helper
/// to avoid duplicating the same pattern across CSS property plugin crates.
pub fn parse_css_keyword(
    input: &mut cssparser::Parser<'_, '_>,
    allowed: &[&str],
) -> Result<CssValue, ParseError> {
    let ident = input.expect_ident().map_err(|_| ParseError {
        property: String::new(),
        input: String::new(),
        message: "expected identifier".into(),
    })?;
    let lower = ident.to_ascii_lowercase();
    if allowed.contains(&lower.as_str()) {
        Ok(CssValue::Keyword(lower))
    } else {
        Err(ParseError {
            property: String::new(),
            input: lower,
            message: "unexpected keyword".into(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn http_request_default() {
        let req = HttpRequest::default();
        assert!(req.method.is_empty());
        assert!(req.url.is_empty());
        assert!(req.headers.is_empty());
    }

    #[test]
    fn http_request_fields() {
        let req = HttpRequest {
            method: "GET".into(),
            url: "https://example.com".into(),
            headers: vec![("Accept".into(), "text/html".into())],
        };
        assert_eq!(req.method, "GET");
        assert_eq!(req.url, "https://example.com");
        assert_eq!(req.headers.len(), 1);
    }

    #[test]
    fn network_error_display() {
        let err = NetworkError {
            kind: NetworkErrorKind::Timeout,
            message: "request timed out after 30s".into(),
        };
        let s = err.to_string();
        assert!(s.contains("timeout"));
        assert!(s.contains("request timed out after 30s"));
        // Verify it implements std::error::Error
        let _: &dyn std::error::Error = &err;
    }
}
