//! 4x4 matrix operations (row-major: `m[row * 4 + col]`).

use super::affine::IDENTITY;
use super::resolve_translate_value;
use super::ZERO_EPSILON;
use crate::{CssValue, LengthUnit, TransformFunction};

/// A 3D vector for transform-origin and translation.
///
/// Internal to `transform_math` — the public API uses `Point<f64>` for 2D
/// and this type for the rare 3D cases (CSS `transform-origin` z-component,
/// `translate3d()`, perspective origin translation).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Vec3 {
    pub(crate) x: f64,
    pub(crate) y: f64,
    pub(crate) z: f64,
}

impl Vec3 {
    pub(super) fn new(x: f64, y: f64, z: f64) -> Self {
        Self { x, y, z }
    }

    /// Negate all components.
    pub(super) fn neg(self) -> Self {
        Self {
            x: -self.x,
            y: -self.y,
            z: -self.z,
        }
    }
}

/// Convert degrees to radians.
fn deg_to_rad(deg: f32) -> f64 {
    f64::from(deg) * std::f64::consts::PI / 180.0
}

/// Maximum absolute value for `tan()` results to prevent Infinity propagation.
/// CSS skew(90deg) produces tan(π/2) = ∞; we clamp to a large finite value
/// so downstream matrix operations remain well-defined.
const TAN_CLAMP: f64 = 1e10;

/// Clamp a value to `[-TAN_CLAMP, TAN_CLAMP]`.
fn clamp_finite(v: f64) -> f64 {
    if v.is_finite() {
        v.clamp(-TAN_CLAMP, TAN_CLAMP)
    } else {
        v.signum() * TAN_CLAMP
    }
}

/// 4x4 identity matrix.
pub const IDENTITY_4X4: [f64; 16] = [
    1.0, 0.0, 0.0, 0.0, //
    0.0, 1.0, 0.0, 0.0, //
    0.0, 0.0, 1.0, 0.0, //
    0.0, 0.0, 0.0, 1.0,
];

/// 4x4 matrix multiplication (row-major).
#[must_use]
pub fn mul_4x4(a: &[f64; 16], b: &[f64; 16]) -> [f64; 16] {
    debug_assert!(
        a.iter().all(|v| v.is_finite()) && b.iter().all(|v| v.is_finite()),
        "mul_4x4: non-finite input"
    );
    let mut out = [0.0; 16];
    for row in 0..4 {
        for col in 0..4 {
            let mut sum = 0.0;
            for k in 0..4 {
                sum += a[row * 4 + k] * b[k * 4 + col];
            }
            out[row * 4 + col] = sum;
        }
    }
    out
}

/// Project a 4x4 matrix to a 2D affine `[a, b, c, d, e, f]`.
///
/// For pure 2D transforms (m\[3\]==0, m\[7\]==0) this is exact.
/// For 3D/perspective transforms, uses a first-order Taylor (Jacobian)
/// linearization of the rational perspective projection at the origin.
/// This correctly captures foreshortening near the transform-origin and
/// is exact for affine transforms. The approximation degrades for strong
/// perspective (small d) or large displacements from the origin.
#[must_use]
pub fn project_to_2d(m: &[f64; 16]) -> [f64; 6] {
    let w = m[15];
    if !w.is_finite() || w.abs() < ZERO_EPSILON {
        return IDENTITY;
    }
    // Jacobian linearization of (X/W, Y/W) at origin (0,0):
    //   X = m[0]*x + m[4]*y + m[12]
    //   Y = m[1]*x + m[5]*y + m[13]
    //   W = m[3]*x + m[7]*y + m[15]
    //
    // d(X/W)/dx = (m[0]*W - X*m[3]) / W^2 evaluated at (0,0)
    //            = (m[0]*m[15] - m[12]*m[3]) / m[15]^2
    let w2 = w * w;
    let result = [
        (m[0] * w - m[12] * m[3]) / w2, // a = dx'/dx
        (m[1] * w - m[13] * m[3]) / w2, // b = dy'/dx
        (m[4] * w - m[12] * m[7]) / w2, // c = dx'/dy
        (m[5] * w - m[13] * m[7]) / w2, // d = dy'/dy
        m[12] / w,                      // e = x'(0,0)
        m[13] / w,                      // f = y'(0,0)
    ];
    // Guard against non-finite results from extreme perspective (w ≈ ZERO_EPSILON).
    if result.iter().any(|v| !v.is_finite()) {
        return IDENTITY;
    }
    result
}

/// Determinant of a 4x4 matrix.
#[allow(clippy::many_single_char_names)]
#[must_use]
pub fn determinant_4x4(m: &[f64; 16]) -> f64 {
    let (a, b, c, d) = (m[0], m[1], m[2], m[3]);
    let (e, f, g, h) = (m[4], m[5], m[6], m[7]);
    let (i, j, k, l) = (m[8], m[9], m[10], m[11]);
    let (mn, n, o, p) = (m[12], m[13], m[14], m[15]);

    a * (f * (k * p - l * o) - g * (j * p - l * n) + h * (j * o - k * n))
        - b * (e * (k * p - l * o) - g * (i * p - l * mn) + h * (i * o - k * mn))
        + c * (e * (j * p - l * n) - f * (i * p - l * mn) + h * (i * n - j * mn))
        - d * (e * (j * o - k * n) - f * (i * o - k * mn) + g * (i * n - j * mn))
}

pub(super) fn lift([a, b, c, d, tx, ty]: [f64; 6]) -> [f64; 16] {
    [a, b, 0., 0., c, d, 0., 0., 0., 0., 1., 0., tx, ty, 0., 1.]
}

/// Extract the six affine coefficients only when they represent the full matrix.
#[must_use]
pub fn as_affine_2d(m: &[f64; 16]) -> Option<[f64; 6]> {
    let affine = [m[0], m[1], m[4], m[5], m[12], m[13]];
    (lift(affine) == *m).then_some(affine)
}

/// Convert a single `TransformFunction` to a 4x4 matrix.
#[allow(clippy::many_single_char_names)]
pub(super) fn function_to_4x4(
    func: &TransformFunction,
    ref_width: f32,
    ref_height: f32,
) -> [f64; 16] {
    match func {
        TransformFunction::Translate(x, y) => {
            let tx = resolve_translate_value(x, ref_width);
            let ty = resolve_translate_value(y, ref_height);
            translate_4x4(Vec3::new(tx, ty, 0.0))
        }
        TransformFunction::TranslateX(x) => {
            let tx = resolve_translate_value(x, ref_width);
            translate_4x4(Vec3::new(tx, 0.0, 0.0))
        }
        TransformFunction::TranslateY(y) => {
            let ty = resolve_translate_value(y, ref_height);
            translate_4x4(Vec3::new(0.0, ty, 0.0))
        }
        TransformFunction::Translate3d(x, y, z) => {
            let tx = resolve_translate_value(x, ref_width);
            let ty = resolve_translate_value(y, ref_height);
            let tz = resolve_translate_value(z, 0.0);
            translate_4x4(Vec3::new(tx, ty, tz))
        }
        TransformFunction::TranslateZ(z) => {
            let tz = resolve_translate_value(z, 0.0);
            translate_4x4(Vec3::new(0.0, 0.0, tz))
        }
        TransformFunction::Rotate(deg) | TransformFunction::RotateZ(deg) => rotate_z_4x4(*deg),
        TransformFunction::RotateX(deg) => rotate_x_4x4(*deg),
        TransformFunction::RotateY(deg) => rotate_y_4x4(*deg),
        TransformFunction::Rotate3d(x, y, z, deg) => rotate_3d_4x4(*x, *y, *z, *deg),
        TransformFunction::Scale(sx, sy) => scale_4x4(f64::from(*sx), f64::from(*sy), 1.0),
        TransformFunction::ScaleX(sx) => scale_4x4(f64::from(*sx), 1.0, 1.0),
        TransformFunction::ScaleY(sy) => scale_4x4(1.0, f64::from(*sy), 1.0),
        TransformFunction::Scale3d(sx, sy, sz) => {
            scale_4x4(f64::from(*sx), f64::from(*sy), f64::from(*sz))
        }
        TransformFunction::ScaleZ(sz) => scale_4x4(1.0, 1.0, f64::from(*sz)),
        TransformFunction::Skew(ax, ay) => skew_4x4(*ax, *ay),
        TransformFunction::SkewX(ax) => skew_4x4(*ax, 0.0),
        TransformFunction::SkewY(ay) => skew_4x4(0.0, *ay),
        TransformFunction::Matrix(m) => lift(*m),
        TransformFunction::Matrix3d(m) => *m,
        // CSS Transforms 2 §12.2: none is the identity projection.
        TransformFunction::PerspectiveFunc(CssValue::Length(depth, LengthUnit::Px)) => {
            perspective_4x4(f64::from(*depth))
        }
        TransformFunction::PerspectiveFunc(_) => IDENTITY_4X4,
    }
}

/// Apply a sequence of 4x4 multiplications bracketed by translate-to / translate-back.
///
/// This encodes the common CSS pattern:
/// 1. Translate to origin
/// 2. Apply inner transforms
/// 3. Translate back from origin
pub(super) fn apply_around_origin(
    mat: &mut [f64; 16],
    origin: Vec3,
    inner: impl FnOnce(&mut [f64; 16]),
) {
    *mat = mul_4x4(&translate_4x4(origin), mat);
    inner(mat);
    *mat = mul_4x4(&translate_4x4(origin.neg()), mat);
}

#[must_use]
pub(super) fn translate_4x4(v: Vec3) -> [f64; 16] {
    [
        1.0, 0.0, 0.0, 0.0, //
        0.0, 1.0, 0.0, 0.0, //
        0.0, 0.0, 1.0, 0.0, //
        v.x, v.y, v.z, 1.0,
    ]
}

#[must_use]
pub(super) fn scale_4x4(sx: f64, sy: f64, sz: f64) -> [f64; 16] {
    [
        sx, 0.0, 0.0, 0.0, //
        0.0, sy, 0.0, 0.0, //
        0.0, 0.0, sz, 0.0, //
        0.0, 0.0, 0.0, 1.0,
    ]
}

#[must_use]
pub(super) fn rotate_z_4x4(deg: f32) -> [f64; 16] {
    let (sin, cos) = deg_to_rad(deg).sin_cos();
    [
        cos, sin, 0.0, 0.0, //
        -sin, cos, 0.0, 0.0, //
        0.0, 0.0, 1.0, 0.0, //
        0.0, 0.0, 0.0, 1.0,
    ]
}

#[must_use]
pub(super) fn rotate_x_4x4(deg: f32) -> [f64; 16] {
    let (sin, cos) = deg_to_rad(deg).sin_cos();
    [
        1.0, 0.0, 0.0, 0.0, //
        0.0, cos, sin, 0.0, //
        0.0, -sin, cos, 0.0, //
        0.0, 0.0, 0.0, 1.0,
    ]
}

#[must_use]
pub(super) fn rotate_y_4x4(deg: f32) -> [f64; 16] {
    let (sin, cos) = deg_to_rad(deg).sin_cos();
    [
        cos, 0.0, -sin, 0.0, //
        0.0, 1.0, 0.0, 0.0, //
        sin, 0.0, cos, 0.0, //
        0.0, 0.0, 0.0, 1.0,
    ]
}

/// Preserve the direction of a CSS Transforms 2 §12.2 rotate3d() axis
/// across sampling and retargeting. A coordinate axis has an exact unit
/// representation; retain the original component ratios for other axes.
#[must_use]
pub fn rotation_axis(axis: [f64; 3]) -> Option<[f64; 3]> {
    if !axis.iter().all(|v| v.is_finite()) {
        return None;
    }
    let mut nonzero = axis.iter().enumerate().filter(|(_, v)| **v != 0.);
    let (index, component) = nonzero.next()?;
    if nonzero.next().is_none() {
        let mut unit = [0.; 3];
        unit[index] = component.signum();
        return Some(unit);
    }
    Some(axis)
}

/// CSS Transforms 2 §14 compares oriented directions. For finite, nonzero
/// axes the pivot components must agree in sign and all pivot minors vanish.
#[must_use]
pub fn same_rotation_direction(a: [f64; 3], b: [f64; 3]) -> bool {
    if !a.iter().chain(&b).all(|v| v.is_finite()) {
        return false;
    }
    let Some(pivot) = a.iter().position(|v| *v != 0.) else {
        return false;
    };
    if a == b {
        return true;
    }
    b[pivot] != 0.
        && a[pivot].is_sign_negative() == b[pivot].is_sign_negative()
        && (0..3).all(|i| {
            i == pivot || super::rank::affine_sign([[a[pivot], a[i]], [b[pivot], b[i]]]).is_eq()
        })
}

/// Rodrigues' rotation formula for arbitrary axis.
#[must_use]
pub(super) fn rotate_3d_4x4(x: f64, y: f64, z: f64, deg: f32) -> [f64; 16] {
    let Some(axis) = rotation_axis([x, y, z]) else {
        return IDENTITY_4X4;
    };
    if x == 0. && y == 0. {
        // Keep the planar matrix's fixed entries exact for §11.2 decomposition.
        return rotate_z_4x4(if z < 0. { -deg } else { deg });
    }
    let scale = axis.into_iter().map(f64::abs).fold(0., f64::max);
    let scaled = axis.map(|v| v / scale);
    let length = scaled.iter().map(|v| v * v).sum::<f64>().sqrt();
    let [x, y, z] = scaled.map(|v| v / length);
    let (sin, cos) = deg_to_rad(deg).sin_cos();
    let t = 1.0 - cos;
    [
        t * x * x + cos,
        t * x * y + sin * z,
        t * x * z - sin * y,
        0.0,
        t * x * y - sin * z,
        t * y * y + cos,
        t * y * z + sin * x,
        0.0,
        t * x * z + sin * y,
        t * y * z - sin * x,
        t * z * z + cos,
        0.0,
        0.0,
        0.0,
        0.0,
        1.0,
    ]
}

#[allow(clippy::similar_names)]
fn skew_4x4(ax_deg: f32, ay_deg: f32) -> [f64; 16] {
    let tan_x = clamp_finite(deg_to_rad(ax_deg).tan());
    let tan_y = clamp_finite(deg_to_rad(ay_deg).tan());
    [
        1.0, tan_y, 0.0, 0.0, //
        tan_x, 1.0, 0.0, 0.0, //
        0.0, 0.0, 1.0, 0.0, //
        0.0, 0.0, 0.0, 1.0,
    ]
}

#[must_use]
pub(super) fn perspective_4x4(d: f64) -> [f64; 16] {
    if !d.is_finite() || d < 0. {
        return IDENTITY_4X4;
    }
    [
        1.0,
        0.0,
        0.0,
        0.0, //
        0.0,
        1.0,
        0.0,
        0.0, //
        0.0,
        0.0,
        1.0,
        // CSS Transforms 2 §§8, 12.2: clamp at matrix construction only.
        -1.0 / d.max(1.), //
        0.0,
        0.0,
        0.0,
        1.0,
    ]
}
