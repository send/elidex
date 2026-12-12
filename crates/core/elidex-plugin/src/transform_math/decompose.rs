//! CSS Transforms 1 §11.2 affine decomposition in CSS column order.

/// Factors of an affine transform, with the residual linear map in column order.
#[derive(Clone, Copy, Debug)]
pub struct Decomposed2d {
    pub translate_x: f64,
    pub translate_y: f64,
    pub rotate: f64,
    pub scale_x: f64,
    pub scale_y: f64,
    pub residual: [f64; 4],
}

#[must_use]
pub fn decompose_2d([a, b, c, d, translate_x, translate_y]: [f64; 6]) -> Option<Decomposed2d> {
    let mut sx = a.hypot(b);
    let mut sy = c.hypot(d);
    if sx == 0.0 || sy == 0.0 {
        return None;
    }
    let orientation = super::rank::affine_sign([[a, b], [c, d]]);
    if orientation.is_eq() {
        return None;
    }
    if orientation.is_lt() {
        if a < d {
            sx = -sx;
        } else {
            sy = -sy;
        }
    }
    let (cos, sin) = (a / sx, b / sx);
    let (cx, cy) = (c / sy, d / sy);
    Some(Decomposed2d {
        translate_x,
        translate_y,
        rotate: sin.atan2(cos),
        scale_x: sx,
        scale_y: sy,
        residual: [
            cos * cos - sin * cx,
            cos * sin - sin * cy,
            sin * cos + cos * cx,
            sin * sin + cos * cy,
        ],
    })
}

#[must_use]
pub fn interpolate_decomposed(a: &Decomposed2d, b: &Decomposed2d, t: f64) -> Decomposed2d {
    use std::f64::consts::{PI, TAU};
    let mut a = *a;
    let mut end = b.rotate;
    if (a.scale_x < 0.0 && b.scale_y < 0.0) || (a.scale_y < 0.0 && b.scale_x < 0.0) {
        a.scale_x = -a.scale_x;
        a.scale_y = -a.scale_y;
        a.rotate += if a.rotate < 0.0 { PI } else { -PI };
    }
    if a.rotate == 0.0 {
        a.rotate = TAU;
    }
    if end == 0.0 {
        end = TAU;
    }
    if a.rotate - end > PI {
        a.rotate -= TAU;
    } else if end - a.rotate > PI {
        end -= TAU;
    }
    let mix = |x, y| crate::weighted_sum(x, y, t);
    Decomposed2d {
        translate_x: mix(a.translate_x, b.translate_x),
        translate_y: mix(a.translate_y, b.translate_y),
        scale_x: mix(a.scale_x, b.scale_x),
        scale_y: mix(a.scale_y, b.scale_y),
        rotate: mix(a.rotate, end),
        residual: std::array::from_fn(|i| mix(a.residual[i], b.residual[i])),
    }
}

#[must_use]
pub fn recompose_2d(factors: &Decomposed2d) -> [f64; 6] {
    let (sin, cos) = (factors.rotate % std::f64::consts::TAU).sin_cos();
    let [xx, yx, xy, yy] = factors.residual;
    [
        (xx * cos + xy * sin) * factors.scale_x,
        (yx * cos + yy * sin) * factors.scale_x,
        (xy * cos - xx * sin) * factors.scale_y,
        (yy * cos - yx * sin) * factors.scale_y,
        xx * factors.translate_x + xy * factors.translate_y,
        yx * factors.translate_x + yy * factors.translate_y,
    ]
}
