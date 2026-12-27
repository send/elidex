//! CSS Backgrounds 3 §§2.6, 2.9. Keep percentages until image layout.
use super::{BgPosition, BgPositionAxis, BgSize};
use crate::{css_resolve::position::position_offset, CssValue, LengthUnit, ResolveContext};

/// Convert a `CssValue` to a `BgPosition`.
#[must_use]
pub fn resolve_bg_position(value: &CssValue, ctx: &ResolveContext) -> BgPosition {
    if let CssValue::SpaceList(items) = value {
        return resolve_pair(items, ctx);
    }
    BgPosition {
        x: axis(&position_offset(value), ctx),
        y: BgPositionAxis::Percentage(50.),
    }
}

/// Resolve the two axes of a gradient center or background position.
#[must_use]
pub fn resolve_pair(items: &[CssValue], ctx: &ResolveContext) -> BgPosition {
    let [x, y] = items else {
        return BgPosition::CENTER;
    };
    BgPosition {
        x: axis(&position_offset(x), ctx),
        y: axis(&position_offset(y), ctx),
    }
}

fn axis(value: &CssValue, ctx: &ResolveContext) -> BgPositionAxis {
    use crate::css_resolve::{calc_length_percentage, calc_result, resolve_length};
    match value {
        CssValue::Length(v, u) => BgPositionAxis::Length(resolve_length(*v, *u, ctx)),
        CssValue::Percentage(p) => BgPositionAxis::Percentage(*p),
        CssValue::Calc(expr) if !expr.has_comparison() => match calc_length_percentage(expr, ctx) {
            (px, None) => BgPositionAxis::Length(px.unwrap_or_default()),
            (None, Some(p)) => BgPositionAxis::Percentage(p),
            (Some(px), Some(percent)) => BgPositionAxis::Mixed { percent, px },
        },
        CssValue::Calc(_) | CssValue::ComputedLength(_) => {
            match crate::css_resolve::resolve_dimension(value, ctx) {
                crate::Dimension::Calc(v) => match v.terms() {
                    Some(terms) => BgPositionAxis::Mixed {
                        percent: calc_result(terms.percentage().unwrap_or_default()),
                        px: calc_result(terms.pixels().unwrap_or_default()),
                    },
                    None => BgPositionAxis::Deferred(v),
                },
                crate::Dimension::Percentage(p) => BgPositionAxis::Percentage(calc_result(p)),
                d => BgPositionAxis::Length(d.used_value(None).unwrap_or_default()),
            }
        }
        _ => BgPositionAxis::Percentage(0.),
    }
}

/// Resolve a size without choosing the positioning area's percentage basis.
#[must_use]
pub fn resolve_bg_size(value: &CssValue, ctx: &ResolveContext) -> BgSize {
    let dim = |v: &CssValue| match v {
        CssValue::Auto => None,
        _ => Some(match axis(v, ctx) {
            BgPositionAxis::Length(px) => BgPositionAxis::Length(px.max(0.)),
            BgPositionAxis::Percentage(p) => BgPositionAxis::Percentage(p.max(0.)),
            mixed @ (BgPositionAxis::Mixed { .. } | BgPositionAxis::Deferred(_)) => mixed,
        }),
    };
    match value {
        CssValue::Keyword(k) if k == "cover" => BgSize::Cover,
        CssValue::Keyword(k) if k == "contain" => BgSize::Contain,
        CssValue::SpaceList(items) if items.len() == 2 => {
            BgSize::Explicit(dim(&items[0]), dim(&items[1]))
        }
        CssValue::Length(..) | CssValue::Percentage(_) | CssValue::Calc(_) => {
            BgSize::Explicit(dim(value), None)
        }
        _ => BgSize::default(),
    }
}

fn axis_to_css(axis: &crate::background::BgPositionAxis) -> CssValue {
    use crate::CalcExpr;
    match *axis {
        BgPositionAxis::Length(v) => CssValue::Length(v, LengthUnit::Px),
        BgPositionAxis::Percentage(p) => CssValue::Percentage(p),
        BgPositionAxis::Deferred(ref v) => crate::Dimension::Calc(v.clone()).to_css_value(),
        BgPositionAxis::Mixed { percent, px } => {
            let a = Box::new(CalcExpr::Percentage(percent));
            let b = Box::new(CalcExpr::Length(px.abs(), LengthUnit::Px));
            CssValue::Calc(Box::new(if px < 0. {
                CalcExpr::Sub(a, b)
            } else {
                CalcExpr::Add(a, b)
            }))
        }
    }
}

/// CSS Backgrounds 3 §2.6.1. Serialize both offsets from the top left.
#[must_use]
pub fn position_to_css(pos: &BgPosition) -> CssValue {
    CssValue::SpaceList(vec![axis_to_css(&pos.x), axis_to_css(&pos.y)])
}

/// CSS Backgrounds 3 §2.9.1. Keep both axes of explicit sizes.
#[must_use]
pub fn size_to_css(size: &BgSize) -> CssValue {
    match size {
        BgSize::Cover => CssValue::Keyword("cover".into()),
        BgSize::Contain => CssValue::Keyword("contain".into()),
        BgSize::Explicit(w, h) => CssValue::SpaceList(vec![
            w.as_ref().map_or(CssValue::Auto, axis_to_css),
            h.as_ref().map_or(CssValue::Auto, axis_to_css),
        ]),
    }
}
