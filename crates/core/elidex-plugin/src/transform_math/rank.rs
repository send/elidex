//! Determine the sign of the determinant of the original binary64 coefficients.
use num_bigint::BigInt;
use std::cmp::Ordering;

use super::mat4::determinant_4x4;

pub(super) fn affine_sign(columns: [[f64; 2]; 2]) -> Ordering {
    let [[a, b], [c, d]] = columns;
    filtered_sign(columns, a * d - b * c, 8.)
}

pub(super) fn spatial_sign(matrix: &[f64; 16]) -> Ordering {
    filtered_sign(
        *matrix
            .as_chunks::<4>()
            .0
            .first_chunk::<4>()
            .expect("four columns"),
        determinant_4x4(matrix),
        256.,
    )
}

fn filtered_sign<const N: usize>(
    columns: [[f64; N]; N],
    estimate: f64,
    error_factor: f64,
) -> Ordering {
    if columns.iter().flatten().any(|v| !v.is_finite()) {
        return Ordering::Equal;
    }
    let mut scale_product = 1.;
    for col in &columns {
        let scale = col.iter().copied().map(f64::abs).fold(0., f64::max);
        if scale == 0. {
            return Ordering::Equal;
        }
        // Outside this range an intermediate product could over/underflow.
        if col
            .iter()
            .any(|&v| v != 0. && !(1e-60..=1e60).contains(&v.abs()))
        {
            return exact_sign(columns);
        }
        scale_product *= scale;
    }
    // Laplace expansion: at most 24 products with fewer than 10 rounded
    // operations along any term. Each product is bounded by scale_product.
    if estimate.abs() > error_factor * f64::EPSILON * scale_product {
        estimate.total_cmp(&0.)
    } else {
        exact_sign(columns)
    }
}

fn exact_sign<const N: usize>(columns: [[f64; N]; N]) -> Ordering {
    // Each finite binary64 is a signed integer times a power of two.
    // Scale each column independently to integers by a positive factor.
    let integers = columns.map(|column| {
        let parts = column.map(|value| {
            let bits = value.to_bits();
            let exp = (bits >> 52) & 0x7ff;
            let significand = (bits & ((1 << 52) - 1)) | (u64::from(exp != 0) << 52);
            let signed = i64::try_from(significand).expect("53-bit significand");
            (
                if value.is_sign_negative() {
                    -signed
                } else {
                    signed
                },
                exp.saturating_sub(1),
            )
        });
        let unit = parts
            .iter()
            .filter(|(n, _)| *n != 0)
            .map(|(_, exp)| *exp)
            .min()
            .unwrap_or(0);
        parts.map(|(n, exp)| BigInt::from(n) << exp.saturating_sub(unit))
    });
    determinant(&integers, 0, (1 << N) - 1).cmp(&BigInt::ZERO)
}

fn determinant<const N: usize>(columns: &[[BigInt; N]; N], col: usize, rows: usize) -> BigInt {
    if col == N {
        return BigInt::from(1);
    }
    let mut sum = BigInt::ZERO;
    let mut positive = true;
    for (row, value) in columns[col].iter().enumerate() {
        let bit = 1 << row;
        if rows & bit != 0 {
            if value != &BigInt::ZERO {
                let term = value * determinant(columns, col + 1, rows ^ bit);
                if positive {
                    sum += term;
                } else {
                    sum -= term;
                }
            }
            positive = !positive;
        }
    }
    sum
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn proportional_columns_and_their_neighbours() {
        for (last, expected) in [
            (21_f64.next_down(), Ordering::Less),
            (21., Ordering::Equal),
            (21_f64.next_up(), Ordering::Greater),
        ] {
            assert_eq!(affine_sign([[1., 3.], [7., last]]), expected);
        }
        for (last, expected) in [
            (49_f64.next_down(), Ordering::Less),
            (49., Ordering::Equal),
            (49_f64.next_up(), Ordering::Greater),
        ] {
            let mut matrix = super::super::IDENTITY_4X4;
            matrix[3] = 1.;
            matrix[12] = 49.;
            matrix[15] = last;
            assert_eq!(spatial_sign(&matrix), expected);
        }
        let tiny = f64::from_bits(1);
        assert_eq!(affine_sign([[tiny, 0.], [0., tiny]]), Ordering::Greater);
    }
}
