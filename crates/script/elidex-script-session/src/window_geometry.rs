//! Where the client window is, how big it is and how big its monitor is.

/// The geometry a host gives a document's Window, in CSS px (CSSOM View
/// "Extensions to the Window Interface"). The default is the answer of a host
/// without a window: every one of the client window's attributes is zero "if
/// there is no such thing".
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WindowGeometry {
    /// The left of the client window from the origin of the screen
    /// (`screenX` / `screenLeft`).
    pub x: f64,
    /// The top of the client window from the origin of the screen
    /// (`screenY` / `screenTop`).
    pub y: f64,
    /// The width of the client window (`outerWidth`).
    pub outer_width: f64,
    /// The height of the client window (`outerHeight`).
    pub outer_height: f64,
    /// The monitor's width and height (`screen.width` / `screen.height`);
    /// `None` when the host does not know them, and then the engine keeps what
    /// it has.
    pub screen: Option<(f64, f64)>,
}
