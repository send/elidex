//! Explicit matrix interpolation (CSS Transforms 1 §11 and Transforms 2 §13).
use super::mat4::lift;
use super::{
    decompose_2d, interpolate_decomposed, mul_4x4, recompose_2d, Decomposed2d, IDENTITY_4X4,
};
use crate::{weighted_sum, TransformFunction};

/// Decomposed endpoints of a continuously interpolable matrix pair.
pub struct MatrixPair(Factors);

enum Factors {
    Affine(Decomposed2d, Decomposed2d, bool),
    Spatial(Spatial, Spatial),
}

impl MatrixPair {
    /// Both arguments must be explicit matrix functions.
    #[must_use]
    pub fn new(a: &TransformFunction, b: &TransformFunction) -> Option<Self> {
        let ma = matrix(a)?;
        let mb = matrix(b)?;
        let affine = |m: &[f64; 16]| {
            let v = [m[0], m[1], m[4], m[5], m[12], m[13]];
            (lift(v) == *m).then_some(v)
        };
        if let (Some(x), Some(y)) = (affine(&ma), affine(&mb)) {
            let output_3d = matches!(a, TransformFunction::Matrix3d(_))
                || matches!(b, TransformFunction::Matrix3d(_));
            return Some(Self(Factors::Affine(
                decompose_2d(x)?,
                decompose_2d(y)?,
                output_3d,
            )));
        }
        Some(Self(Factors::Spatial(Spatial::new(ma)?, Spatial::new(mb)?)))
    }

    #[must_use]
    pub fn sample(&self, t: f64) -> TransformFunction {
        match &self.0 {
            Factors::Affine(a, b, output_3d) => {
                let m = recompose_2d(&interpolate_decomposed(a, b, t));
                if *output_3d {
                    TransformFunction::Matrix3d(lift(m))
                } else {
                    TransformFunction::Matrix(m)
                }
            }
            Factors::Spatial(a, b) => TransformFunction::Matrix3d(a.interpolate(b, t).compose()),
        }
    }
}

fn matrix(f: &TransformFunction) -> Option<[f64; 16]> {
    match f {
        TransformFunction::Matrix(v) => Some(lift(*v)),
        TransformFunction::Matrix3d(v) => Some(*v),
        _ => None,
    }
}

// Solve the transposed perspective equation using pivoted elimination.
fn solve(m: [f64; 16], mut rhs: [f64; 4]) -> Option<[f64; 4]> {
    let mut rows: [[f64; 4]; 4] = std::array::from_fn(|i| std::array::from_fn(|j| m[4 * i + j]));
    for col in 0..4 {
        let pivot = (col..4).max_by(|&i, &j| rows[i][col].abs().total_cmp(&rows[j][col].abs()))?;
        rows.swap(col, pivot);
        rhs.swap(col, pivot);
        let diag = rows[col][col];
        if diag == 0. || !diag.is_finite() {
            return None;
        }
        for i in col + 1..4 {
            let factor = rows[i][col] / diag;
            let pivot_row = rows[col];
            for (value, pivot_value) in rows[i][col + 1..].iter_mut().zip(&pivot_row[col + 1..]) {
                *value -= factor * pivot_value;
            }
            rhs[i] -= factor * rhs[col];
        }
    }
    for i in (0..4).rev() {
        let sum: f64 = (i + 1..4).map(|j| rows[i][j] * rhs[j]).sum();
        rhs[i] = (rhs[i] - sum) / rows[i][i];
    }
    rhs.iter().all(|v| v.is_finite()).then_some(rhs)
}

#[derive(Clone, Copy)]
struct Spatial {
    translation: [f64; 3],
    scale: [f64; 3],
    shear: [f64; 3],
    perspective: [f64; 4],
    quaternion: [f64; 4],
}

fn dot<const N: usize>(a: [f64; N], b: [f64; N]) -> f64 {
    a.into_iter().zip(b).map(|(x, y)| x * y).sum()
}
fn normalize(v: &mut [f64; 3]) -> Option<f64> {
    let length = v[0].hypot(v[1]).hypot(v[2]);
    if length == 0. || !length.is_finite() {
        return None;
    }
    for x in v {
        *x /= length;
    }
    Some(length)
}
fn subtract_projection(v: &mut [f64; 3], axis: [f64; 3]) -> f64 {
    let n = dot(*v, axis);
    for (x, y) in v.iter_mut().zip(axis) {
        *x -= n * y;
    }
    n
}

impl Spatial {
    fn new(mut matrix: [f64; 16]) -> Option<Self> {
        if super::rank::spatial_sign(&matrix).is_eq() {
            return None;
        }
        let homogeneous = matrix[15];
        if homogeneous == 0. {
            return None;
        }
        let rhs = [
            matrix[3] / homogeneous,
            matrix[7] / homogeneous,
            matrix[11] / homogeneous,
            1.,
        ];
        matrix[3] = 0.;
        matrix[7] = 0.;
        matrix[11] = 0.;
        // CSS Transforms 2 §13.1.1 requires the perspective-cleared matrix
        // to be invertible too. Test before normalization rounds its columns.
        if super::rank::spatial_sign(&matrix).is_eq() {
            return None;
        }
        matrix = matrix.map(|x| x / homogeneous);
        let perspective = solve(matrix, rhs)?;
        let mut x = [matrix[0], matrix[1], matrix[2]];
        let mut y = [matrix[4], matrix[5], matrix[6]];
        let mut z = [matrix[8], matrix[9], matrix[10]];
        let sx = normalize(&mut x)?;
        let xy = subtract_projection(&mut y, x);
        let sy = normalize(&mut y)?;
        let xz = subtract_projection(&mut z, x);
        let yz = subtract_projection(&mut z, y);
        let sz = normalize(&mut z)?;
        let mut scale = [sx, sy, sz];
        let cross = [
            y[1] * z[2] - y[2] * z[1],
            y[2] * z[0] - y[0] * z[2],
            y[0] * z[1] - y[1] * z[0],
        ];
        if dot(x, cross) < 0. {
            for v in [&mut x, &mut y, &mut z, &mut scale] {
                for i in v {
                    *i = -*i;
                }
            }
        }
        let quaternion = rotation_quaternion([x, y, z]);
        Some(Self {
            translation: [matrix[12], matrix[13], matrix[14]],
            scale,
            shear: [xy / sy, xz / sz, yz / sz],
            perspective,
            quaternion,
        })
    }

    fn interpolate(&self, b: &Self, t: f64) -> Self {
        fn mix<const N: usize>(a: [f64; N], b: [f64; N], t: f64) -> [f64; N] {
            std::array::from_fn(|i| weighted_sum(a[i], b[i], t))
        }
        let p = dot(self.quaternion, b.quaternion).clamp(-1., 1.);
        let quaternion = if p.abs() == 1. {
            self.quaternion
        } else {
            let angle = p.acos();
            let w = (t * angle).sin() / (1. - p * p).sqrt();
            std::array::from_fn(|i| {
                self.quaternion[i] * ((t * angle).cos() - p * w) + b.quaternion[i] * w
            })
        };
        Self {
            translation: mix(self.translation, b.translation, t),
            scale: mix(self.scale, b.scale, t),
            shear: mix(self.shear, b.shear, t),
            perspective: mix(self.perspective, b.perspective, t),
            quaternion,
        }
    }

    fn compose(self) -> [f64; 16] {
        let mut product = IDENTITY_4X4;
        for (i, x) in self.perspective.into_iter().enumerate() {
            product[4 * i + 3] = x;
        }
        let mut translation = IDENTITY_4X4;
        translation[12..15].copy_from_slice(&self.translation);
        product = mul_4x4(&translation, &product);
        let [x, y, z, w] = self.quaternion;
        let rotation = [
            1. - 2. * (y * y + z * z),
            2. * (x * y + z * w),
            2. * (x * z - y * w),
            0.,
            2. * (x * y - z * w),
            1. - 2. * (x * x + z * z),
            2. * (y * z + x * w),
            0.,
            2. * (x * z + y * w),
            2. * (y * z - x * w),
            1. - 2. * (x * x + y * y),
            0.,
            0.,
            0.,
            0.,
            1.,
        ];
        product = mul_4x4(&rotation, &product);
        for (idx, k) in [(9, self.shear[2]), (8, self.shear[1]), (4, self.shear[0])] {
            let mut shear = IDENTITY_4X4;
            shear[idx] = k;
            product = mul_4x4(&shear, &product);
        }
        for (column, scale) in product.as_chunks_mut::<4>().0.iter_mut().zip(self.scale) {
            for v in column {
                *v *= scale;
            }
        }
        product
    }
}

// Recover the largest component first. At an exact half-turn the diagonal
// gives axis magnitudes, but only the off-diagonal sums retain relative signs.
fn rotation_quaternion(cols: [[f64; 3]; 3]) -> [f64; 4] {
    let [first, second, third] = cols;
    let trace = first[0] + second[1] + third[2];
    let mut rotation = [0.; 4];
    if trace > 0. {
        rotation[3] = 0.5 * (1. + trace).sqrt();
        let divisor = 4. * rotation[3];
        rotation[0] = (second[2] - third[1]) / divisor;
        rotation[1] = (third[0] - first[2]) / divisor;
        rotation[2] = (first[1] - second[0]) / divisor;
    } else {
        let largest = if first[0] >= second[1] && first[0] >= third[2] {
            0
        } else if second[1] >= third[2] {
            1
        } else {
            2
        };
        let next = (largest + 1) % 3;
        let last = (largest + 2) % 3;
        rotation[largest] =
            0.5 * (1. + cols[largest][largest] - cols[next][next] - cols[last][last]).sqrt();
        let divisor = 4. * rotation[largest];
        rotation[next] = (cols[largest][next] + cols[next][largest]) / divisor;
        rotation[last] = (cols[last][largest] + cols[largest][last]) / divisor;
        rotation[3] = (cols[next][last] - cols[last][next]) / divisor;
    }
    if rotation[3] < 0. {
        rotation.map(|v| -v)
    } else {
        rotation
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(a: [f64; 16], b: [f64; 16], t: f64) -> [f64; 16] {
        let pair = MatrixPair::new(
            &TransformFunction::Matrix3d(a),
            &TransformFunction::Matrix3d(b),
        )
        .unwrap();
        matrix(&pair.sample(t)).unwrap()
    }

    fn near(x: f64, y: f64) {
        assert!((x - y).abs() < 1e-12, "{x} vs {y}");
    }

    #[test]
    fn half_turn_preserves_mixed_axis_signs() {
        let mut end = IDENTITY_4X4;
        end[0] = 0.;
        end[1] = -1.;
        end[4] = -1.;
        end[5] = 0.;
        end[10] = -1.;
        let mid = sample(IDENTITY_4X4, end, 0.5);
        near(mid[8], -std::f64::consts::FRAC_1_SQRT_2);
        near(mid[9], -std::f64::consts::FRAC_1_SQRT_2);
        near(mid[10], 0.);
    }

    #[test]
    fn spatial_rotation_and_extrapolation() {
        let mut x = IDENTITY_4X4;
        x[5] = 0.;
        x[6] = 1.;
        x[9] = -1.;
        x[10] = 0.;
        for t in [0.25, 0.5, 1.5] {
            let (s, c) = (t * std::f64::consts::FRAC_PI_2).sin_cos();
            for m in [sample(IDENTITY_4X4, x, t), sample(x, IDENTITY_4X4, 1. - t)] {
                near(m[5], c);
                near(m[6], s);
                near(m[9], -s);
                near(m[10], c);
            }
        }
    }

    #[test]
    fn spatial_translation_scale_shear_and_perspective() {
        let mut a = IDENTITY_4X4;
        a[14] = 8.;
        a[10] = 2.;
        let m = sample(a, IDENTITY_4X4, 0.5);
        near(m[14], 4.);
        near(2. * m[10] + m[14], 7.);
        let mut shear = IDENTITY_4X4;
        shear[8] = 0.5;
        near(sample(shear, IDENTITY_4X4, 0.5)[8], 0.25);
        let mut perspective = IDENTITY_4X4;
        perspective[11] = -0.125;
        near(sample(IDENTITY_4X4, perspective, 0.5)[11], -0.0625);
    }

    #[test]
    fn tiny_invertible_scale_and_singular_interior() {
        let mut small = IDENTITY_4X4;
        small[10] = 1e-14;
        near(sample(small, IDENTITY_4X4, 0.5)[10], 0.5 + 0.5e-14);
        let mut reflect = IDENTITY_4X4;
        reflect[0] = -1.;
        let mid = sample(reflect, IDENTITY_4X4, 0.5);
        assert_eq!(&mid[..4], &[0.; 4]);
        assert_eq!(&mid[4..8], &[0., 1., 0., 0.]);
    }

    #[test]
    fn affine_shear_interpolates_normalized_residual_and_scale() {
        let mut end = IDENTITY_4X4;
        end[4] = 3.;
        end[5] = 4.;
        end[13] = 8.;
        // The second column has magnitude 5 and unit direction (0.6,0.8).
        // At halfway its scale is 3 and its residual column is (0.3,0.9).
        let mid = sample(IDENTITY_4X4, end, 0.5);
        near(mid[4], 0.9);
        near(mid[5], 2.7);
        near(mid[12], 1.2);
        near(mid[13], 3.6);
    }
}
