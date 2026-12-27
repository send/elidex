//! CSS Values 4 §§10.2, 10.10–13. One reduction for specified, computed and used math.
use super::{css_decimal, resolve_length_wide};
use crate::{CalcExpr, Comparison, LengthUnit, ResolveContext};

#[derive(Clone, Copy, Debug, PartialEq)]
enum Op {
    Add,
    Sub,
    Mul,
    Div,
    Compare(Comparison),
}

fn extreme(a: f64, b: f64, min: bool) -> f64 {
    if a.is_nan() || b.is_nan() {
        return f64::NAN;
    }
    let order = a.total_cmp(&b);
    if order.is_lt() == min {
        a
    } else {
        b
    }
}

impl Op {
    fn eval(self, mut args: impl Iterator<Item = f64>) -> f64 {
        let a = args.next().unwrap_or(f64::NAN);
        match self {
            Self::Compare(Comparison::Min) => args.fold(a, |x, y| extreme(x, y, true)),
            Self::Compare(Comparison::Max) => args.fold(a, |x, y| extreme(x, y, false)),
            Self::Compare(Comparison::Clamp { lower, upper }) => {
                let center = if lower {
                    args.next().unwrap_or(f64::NAN)
                } else {
                    a
                };
                let capped = if upper {
                    extreme(center, args.next().unwrap_or(f64::NAN), true)
                } else {
                    center
                };
                if lower {
                    extreme(a, capped, false)
                } else {
                    capped
                }
            }
            Self::Add => a + args.next().unwrap_or(f64::NAN),
            Self::Sub => a - args.next().unwrap_or(f64::NAN),
            Self::Mul => a * args.next().unwrap_or(f64::NAN),
            Self::Div => a / args.next().unwrap_or(f64::NAN),
        }
    }
    fn binary(self, a: f64, b: f64) -> f64 {
        self.eval([a, b].into_iter())
    }
}

#[derive(Clone, Debug)]
pub(super) enum CalcResolved {
    Length(Option<f64>, Option<f64>),
    Scalar(f64),
    // Relative units survive only during specified-value serialization.
    Unit(f64, LengthUnit),
    Pending(Box<Deferred>),
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Deferred(Op, Vec<CalcResolved>);

// CSS Values 4 §10.9.2: opposite zeros in an operand can yield opposite
// infinities. Compare the stored operands before outer zero censorship.
impl PartialEq for CalcResolved {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Length(a, b), Self::Length(x, y)) => {
                a.map(f64::to_bits) == x.map(f64::to_bits)
                    && b.map(f64::to_bits) == y.map(f64::to_bits)
            }
            (Self::Scalar(a), Self::Scalar(b)) => a.to_bits() == b.to_bits(),
            (Self::Unit(a, u), Self::Unit(b, v)) => u == v && a.to_bits() == b.to_bits(),
            (Self::Pending(a), Self::Pending(b)) => a == b,
            _ => false,
        }
    }
}

impl CalcResolved {
    pub(super) fn has_nonzero_length(&self) -> bool {
        match self {
            Self::Length(px, _) => px.is_some_and(|n| n != 0.),
            Self::Pending(expr) => expr.1.iter().any(Self::has_nonzero_length),
            Self::Unit(n, _) => *n != 0.,
            Self::Scalar(_) => false,
        }
    }

    fn binary(op: Op, left: Self, right: Self) -> Self {
        use CalcResolved::{Length, Scalar};
        let combine = |a: Option<f64>, b: Option<f64>| match (a, b) {
            (Some(x), Some(y)) => Some(op.binary(x, y)),
            (None, Some(y)) if op == Op::Sub => Some(-y),
            _ => a.or(b),
        };
        match (op, left, right) {
            (_, Scalar(a), Scalar(b)) => Scalar(op.binary(a, b)),
            (Op::Add | Op::Sub, Length(x, p), Length(y, q)) => Length(combine(x, y), combine(p, q)),
            (Op::Mul | Op::Div, Length(x, p), Scalar(s)) => {
                Length(x.map(|v| op.binary(v, s)), p.map(|v| op.binary(v, s)))
            }
            (Op::Mul, Scalar(s), Length(x, p)) => Length(x.map(|v| v * s), p.map(|v| v * s)),
            // CSS Values 4 §10.10.1 steps 8–9. Combine a sequence of
            // like terms without rebuilding or distributing the prefix.
            (Op::Add | Op::Sub, Self::Pending(mut expr), rhs @ Length(..))
                if matches!(expr.0, Op::Add | Op::Sub) && matches!(expr.1[1], Length(..)) =>
            {
                let tail = expr.1.pop().unwrap();
                let join = if op == expr.0 { Op::Add } else { Op::Sub };
                expr.1.push(Self::binary(join, tail, rhs));
                Self::Pending(expr)
            }
            (Op::Mul, Self::Pending(mut expr), Scalar(n))
                if expr.0 == Op::Mul && matches!(expr.1[1], Scalar(_)) =>
            {
                if let Scalar(factor) = &mut expr.1[1] {
                    *factor *= n;
                }
                Self::Pending(expr)
            }
            (_, a, b) => Self::Pending(Box::new(Deferred(op, vec![a, b]))),
        }
    }

    fn compare(c: Comparison, mut args: Vec<Self>) -> Self {
        let op = Op::Compare(c);
        // §10.10.1 step 5. Reduce comparable arguments at their first
        // position. A percentage basis can be negative, so leave % intact.
        if matches!(c, Comparison::Min | Comparison::Max) {
            let mut best = args
                .iter()
                .filter_map(|v| match v {
                    Self::Length(Some(n), None) => Some(*n),
                    _ => None,
                })
                .reduce(|a, b| op.binary(a, b));
            args.retain_mut(|v| match v {
                Self::Length(Some(n), None) => {
                    let Some(value) = best.take() else {
                        return false;
                    };
                    *n = value;
                    true
                }
                _ => true,
            });
        }
        if args.len() == 1 {
            return args.remove(0);
        }

        if args
            .iter()
            .all(|v| matches!(v, Self::Length(Some(_), None) | Self::Scalar(_)))
        {
            let n = op.eval(args.iter().map(|v| v.used(0.)));
            if matches!(args.first(), Some(Self::Scalar(_))) {
                Self::Scalar(n)
            } else {
                Self::Length(Some(n), None)
            }
        } else {
            Self::Pending(Box::new(Deferred(op, args)))
        }
    }

    pub(super) fn used(&self, basis: f64) -> f64 {
        match self {
            Self::Scalar(n) | Self::Length(Some(n), None) => *n,
            Self::Length(px, Some(p)) => px.map_or(basis * p / 100., |v| v + basis * p / 100.),
            Self::Pending(expr) => expr.0.eval(expr.1.iter().map(|a| a.used(basis))),
            Self::Unit(..) | Self::Length(None, None) => f64::NAN,
        }
    }

    fn text(&self) -> String {
        // CSS Values 4 §10.13: non-finite dimensions are products, never
        // identifiers such as NaNpx.
        let term = |n: f64, unit: &str| {
            if n == 0. && n.is_sign_negative() {
                return format!("-1 * 0{unit}");
            }
            if n.is_finite() {
                return format!("{}{unit}", css_decimal(n));
            }
            let keyword = if n.is_nan() {
                "NaN"
            } else if n.is_sign_negative() {
                "-infinity"
            } else {
                "infinity"
            };
            if unit.is_empty() {
                keyword.to_owned()
            } else {
                format!("{keyword} * 1{unit}")
            }
        };
        match self {
            Self::Length(Some(px), Some(p)) => {
                let px = term(*px, "px");
                let (sign, magnitude) = px
                    .strip_prefix('-')
                    .map_or(("+", px.as_str()), |n| ("-", n));
                format!("{} {sign} {magnitude}", term(*p, "%"))
            }
            Self::Length(Some(px), None) => term(*px, "px"),
            Self::Length(None, p) => term(p.unwrap_or_default(), "%"),
            Self::Scalar(n) => term(*n, ""),
            Self::Unit(n, unit) => format!("{}{}", css_decimal(*n), unit.as_str()),
            Self::Pending(expr) => {
                let sign = match expr.0 {
                    Op::Compare(c) => return c.text(expr.1.iter().map(Self::text)),
                    Op::Add => "+",
                    Op::Sub => "-",
                    Op::Mul => "*",
                    Op::Div => "/",
                };
                let operand = |a: &Self, right: bool| {
                    let s = a.text();
                    let group = match a {
                        Self::Length(Some(_), Some(_)) => {
                            right || matches!(expr.0, Op::Mul | Op::Div)
                        }
                        Self::Pending(inner) => match inner.0 {
                            Op::Compare(_) => false,
                            Op::Add | Op::Sub => right || matches!(expr.0, Op::Mul | Op::Div),
                            Op::Mul | Op::Div => right && matches!(expr.0, Op::Mul | Op::Div),
                        },
                        Self::Scalar(n) => {
                            right && expr.0 == Op::Div && *n == 0. && n.is_sign_negative()
                        }
                        _ => false,
                    };
                    if group {
                        format!("({s})")
                    } else {
                        s
                    }
                };
                format!(
                    "{} {sign} {}",
                    operand(&expr.1[0], false),
                    operand(&expr.1[1], true)
                )
            }
        }
    }
    pub(super) fn root_text(&self) -> String {
        let body = self.text();
        if matches!(self,Self::Pending(expr) if matches!(expr.0,Op::Compare(_))) {
            body
        } else {
            format!("calc({body})")
        }
    }
}

fn fold(
    expr: &CalcExpr,
    length: &impl Fn(f32, LengthUnit) -> CalcResolved,
    basis: Option<f32>,
) -> CalcResolved {
    let visit = |a: &CalcExpr| fold(a, length, basis);
    match expr {
        CalcExpr::Length(v, u) => length(*v, *u),
        CalcExpr::Percentage(p) => match basis {
            Some(base) => CalcResolved::Length(Some(super::percentage_wide(base, *p)), None),
            None => CalcResolved::Length(None, Some(f64::from(*p))),
        },
        CalcExpr::Number(n) => CalcResolved::Scalar(f64::from(*n)),
        CalcExpr::Compare(c, args) => CalcResolved::compare(*c, args.iter().map(visit).collect()),
        CalcExpr::Add(a, b) => CalcResolved::binary(Op::Add, visit(a), visit(b)),
        CalcExpr::Sub(a, b) => CalcResolved::binary(Op::Sub, visit(a), visit(b)),
        CalcExpr::Mul(a, b) => CalcResolved::binary(Op::Mul, visit(a), visit(b)),
        CalcExpr::Div(a, b) => CalcResolved::binary(Op::Div, visit(a), visit(b)),
    }
}

pub(super) fn resolve_calc_typed(
    expr: &CalcExpr,
    ctx: &ResolveContext,
    basis: Option<f32>,
) -> CalcResolved {
    fold(
        expr,
        &|n, u| CalcResolved::Length(Some(resolve_length_wide(n, u, ctx)), None),
        basis,
    )
}

impl CalcExpr {
    /// Evaluate a percentage-free math expression with the calling environment's units.
    pub fn evaluate_length(&self, convert: impl Fn(f64, LengthUnit) -> f64) -> f64 {
        fold(
            self,
            &|v, u| CalcResolved::Length(Some(convert(f64::from(v), u)), None),
            None,
        )
        .used(f64::NAN)
    }

    /// Whether the tree contains an ordering operation.
    #[must_use]
    pub fn has_comparison(&self) -> bool {
        match self {
            Self::Compare(..) => true,
            Self::Add(a, b) | Self::Sub(a, b) | Self::Mul(a, b) | Self::Div(a, b) => {
                a.has_comparison() || b.has_comparison()
            }
            _ => false,
        }
    }

    /// Serialize the specified root after simplifying comparable branches.
    #[must_use]
    pub fn math_css(&self) -> String {
        if !self.has_comparison() {
            return format!("calc({})", self.to_css_string());
        }
        let result = fold(
            self,
            &|v, u| {
                if u == LengthUnit::Px || u.physical_px_ratio().is_some() {
                    CalcResolved::Length(
                        Some(f64::from(v) * u.physical_px_ratio().unwrap_or(1.)),
                        None,
                    )
                } else {
                    CalcResolved::Unit(f64::from(v), u)
                }
            },
            None,
        );
        result.root_text()
    }
}

impl crate::Dimension {
    /// CSS Values 4 §10.14. Retain comparison functions when a percentage
    /// basis will only be known at paint time.
    #[must_use]
    pub fn interpolate_with_comparisons(
        &self,
        other: &Self,
        t: f64,
        range: super::LengthRange,
    ) -> Option<Self> {
        use super::{MixedLength, MixedValue};
        if let Some(value) = self.interpolate(other, t, range) {
            return Some(value);
        }
        let expression = |d: &Self| {
            Some(match d {
                Self::Auto => return None,
                Self::Length(px) => CalcResolved::Length(Some(*px), None),
                Self::Percentage(p) => CalcResolved::Length(None, Some(*p)),
                Self::Calc(v) => match &*v.0 {
                    MixedValue::Linear(terms) => {
                        CalcResolved::Length(terms.pixels(), terms.percentage())
                    }
                    MixedValue::Deferred(expr, _) => expr.clone(),
                },
            })
        };
        let left = CalcResolved::binary(Op::Mul, expression(self)?, CalcResolved::Scalar(1. - t));
        let right = CalcResolved::binary(Op::Mul, expression(other)?, CalcResolved::Scalar(t));
        let sum = CalcResolved::binary(Op::Add, left, right);
        // Retargeting can reuse a previous sample. Keep the same expression
        // budget as parsed calc() rather than growing an unbounded tree.
        let mut remaining = super::strict::MAX_CALC_NODES;
        if !sum.within_budget(&mut remaining, super::strict::MAX_CALC_DEPTH) {
            return None;
        }
        Some(Self::Calc(MixedLength(std::sync::Arc::new(
            MixedValue::Deferred(sum, range),
        ))))
    }
}

impl CalcResolved {
    fn within_budget(&self, remaining: &mut u32, depth: u32) -> bool {
        if *remaining == 0 || depth == 0 {
            return false;
        }
        *remaining -= 1;
        match self {
            Self::Pending(expr) => expr
                .1
                .iter()
                .all(|arg| arg.within_budget(remaining, depth - 1)),
            _ => true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn extrema_preserve_signed_zero_and_nan() {
        for (c, expected) in [
            (Comparison::Min, f64::NEG_INFINITY),
            (Comparison::Max, f64::INFINITY),
        ] {
            let op = Op::Compare(c);
            for args in [[0., -0.], [-0., 0.]] {
                assert_eq!(op.eval(args.into_iter()).recip(), expected);
            }
            assert!(op.binary(1., f64::NAN).is_nan());
        }
    }
}
