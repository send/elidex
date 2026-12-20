//! CSS Transforms 1 §9: pair functions until the first incompatible pair.
use super::{discrete, interpolate_function, rotation};
use elidex_plugin::transform_math::{function_list_product, MatrixPair, IDENTITY, IDENTITY_4X4};
use elidex_plugin::{CssValue, LengthUnit, Size, TransformFunction as F};

fn list(value: &CssValue) -> Option<&[F]> {
    match value {
        CssValue::TransformList(items) => Some(items),
        CssValue::Keyword(k) if k == "none" => Some(&[]),
        _ => None,
    }
}

pub(super) fn sample(a: &CssValue, b: &CssValue, t: f64) -> CssValue {
    // Preserve authored coefficients and unresolved percentages at an exact
    // endpoint. An empty endpoint still needs its active identity functions.
    let endpoint = if t == 0. {
        Some(a)
    } else if t == 1. {
        Some(b)
    } else {
        None
    };
    if let Some(value) = endpoint.filter(|v| list(v).is_some_and(|items| !items.is_empty())) {
        return value.clone();
    }
    let mut result = Vec::new();
    if visit_pairs(a, b, |pair| result.push(pair.sample(t))) {
        CssValue::TransformList(result)
    } else {
        discrete(a, b, t)
    }
}

pub(crate) fn transform_transitionable(a: &CssValue, b: &CssValue) -> bool {
    visit_pairs(a, b, |_| {})
}

enum Pair<'a> {
    Functions(&'a F, &'a F),
    Matrix(&'a F, &'a F, &'a MatrixPair),
}

impl Pair<'_> {
    fn sample(&self, t: f64) -> F {
        match self {
            Self::Functions(a, b) => interpolate_function(a, b, t),
            Self::Matrix(a, _, _) if t == 0. => (*a).clone(),
            Self::Matrix(_, b, _) if t == 1. => (*b).clone(),
            Self::Matrix(_, _, pair) => pair.sample(t),
        }
    }
}

fn visit_pairs(a: &CssValue, b: &CssValue, mut visit: impl FnMut(Pair<'_>)) -> bool {
    let (Some(left), Some(right)) = (list(a), list(b)) else {
        return false;
    };
    for i in 0..left.len().max(right.len()) {
        let padding;
        let (a, b) = match (left.get(i), right.get(i)) {
            (Some(a), Some(b)) => (a, b),
            (Some(a), None) => {
                padding = identity(a);
                (a, &padding)
            }
            (None, Some(b)) => {
                padding = identity(b);
                (&padding, b)
            }
            (None, None) => unreachable!(),
        };
        // perspective(none) is the identity projection. Pair it locally so
        // a later padded rotation still interpolates through its full angle.
        let converted;
        let other;
        let (a, b) = match (a, b) {
            (F::PerspectiveFunc(_), F::PerspectiveFunc(_)) => {
                converted = suffix(std::slice::from_ref(a));
                other = suffix(std::slice::from_ref(b));
                (&converted, &other)
            }
            (F::PerspectiveFunc(_), F::Matrix3d(_)) if i >= right.len() => {
                converted = suffix(std::slice::from_ref(a));
                (&converted, b)
            }
            (F::Matrix3d(_), F::PerspectiveFunc(_)) if i >= left.len() => {
                converted = suffix(std::slice::from_ref(b));
                (a, &converted)
            }
            pair => pair,
        };
        if is_matrix(a) && is_matrix(b) {
            let Some(pair) = MatrixPair::new(a, b) else {
                return false;
            };
            visit(Pair::Matrix(a, b, &pair));
        } else if std::mem::discriminant(a) == std::mem::discriminant(b)
            || rotation(a).is_some() && rotation(b).is_some()
        {
            visit(Pair::Functions(a, b));
        } else if let Some((a, b)) = common_derivatives(a, b) {
            visit(Pair::Functions(&a, &b));
        } else {
            // Geometry-dependent suffixes use the reference-box plan's handoff.
            let a = suffix(&left[i.min(left.len())..]);
            let b = suffix(&right[i.min(right.len())..]);
            let Some(pair) = MatrixPair::new(&a, &b) else {
                return false;
            };
            visit(Pair::Matrix(&a, &b, &pair));
            break;
        }
    }
    true
}

fn suffix(items: &[F]) -> F {
    let m = function_list_product(items, Size::ZERO);
    elidex_plugin::transform_math::mat4::as_affine_2d(&m).map_or_else(|| F::Matrix3d(m), F::Matrix)
}

fn is_matrix(f: &F) -> bool {
    matches!(f, F::Matrix(_) | F::Matrix3d(_))
}

fn zero(value: &CssValue) -> CssValue {
    match value {
        CssValue::Percentage(_) => CssValue::Percentage(0.),
        CssValue::Length(_, unit) => CssValue::Length(0., *unit),
        _ => CssValue::Length(0., LengthUnit::Px),
    }
}

fn identity(f: &F) -> F {
    match f {
        F::Translate(x, y) => F::Translate(zero(x), zero(y)),
        F::TranslateX(x) => F::TranslateX(zero(x)),
        F::TranslateY(y) => F::TranslateY(zero(y)),
        F::TranslateZ(z) => F::TranslateZ(zero(z)),
        F::Translate3d(x, y, z) => F::Translate3d(zero(x), zero(y), zero(z)),
        F::Scale(..) => F::Scale(1., 1.),
        F::ScaleX(_) => F::ScaleX(1.),
        F::ScaleY(_) => F::ScaleY(1.),
        F::ScaleZ(_) => F::ScaleZ(1.),
        F::Scale3d(..) => F::Scale3d(1., 1., 1.),
        F::Rotate(_) => F::Rotate(0.),
        F::RotateX(_) => F::RotateX(0.),
        F::RotateY(_) => F::RotateY(0.),
        F::RotateZ(_) => F::RotateZ(0.),
        F::Rotate3d(x, y, z, _) => F::Rotate3d(*x, *y, *z, 0.),
        F::Skew(..) => F::Skew(0., 0.),
        F::SkewX(_) => F::SkewX(0.),
        F::SkewY(_) => F::SkewY(0.),
        F::Matrix(_) => F::Matrix(IDENTITY),
        F::Matrix3d(_) | F::PerspectiveFunc(_) => F::Matrix3d(IDENTITY_4X4),
    }
}

fn translations(f: &F) -> Option<([Option<&CssValue>; 3], bool)> {
    Some(match f {
        F::Translate(x, y) => ([Some(x), Some(y), None], false),
        F::TranslateX(x) => ([Some(x), None, None], false),
        F::TranslateY(y) => ([None, Some(y), None], false),
        F::TranslateZ(z) => ([None, None, Some(z)], true),
        F::Translate3d(x, y, z) => ([Some(x), Some(y), Some(z)], true),
        _ => return None,
    })
}

fn scales(f: &F) -> Option<([f32; 3], bool)> {
    Some(match *f {
        F::Scale(x, y) => ([x, y, 1.], false),
        F::ScaleX(x) => ([x, 1., 1.], false),
        F::ScaleY(y) => ([1., y, 1.], false),
        F::ScaleZ(z) => ([1., 1., z], true),
        F::Scale3d(x, y, z) => ([x, y, z], true),
        _ => return None,
    })
}

fn common_derivatives(from: &F, to: &F) -> Option<(F, F)> {
    if let (Some((left, left_3d)), Some((right, right_3d))) = (translations(from), translations(to))
    {
        let convert = |values: [Option<&CssValue>; 3], peers: [Option<&CssValue>; 3]| {
            let [x, y, z] = std::array::from_fn(|i| {
                values[i]
                    .cloned()
                    .unwrap_or_else(|| peers[i].map_or(CssValue::Length(0., LengthUnit::Px), zero))
            });
            if left_3d || right_3d {
                F::Translate3d(x, y, z)
            } else {
                F::Translate(x, y)
            }
        };
        return Some((convert(left, right), convert(right, left)));
    }
    let ((left, left_3d), (right, right_3d)) = (scales(from)?, scales(to)?);
    let convert = |[x, y, z]: [f32; 3]| {
        if left_3d || right_3d {
            F::Scale3d(x, y, z)
        } else {
            F::Scale(x, y)
        }
    };
    Some((convert(left), convert(right)))
}
