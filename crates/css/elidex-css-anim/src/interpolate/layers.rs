//! CSS Backgrounds 3 §§2.6, 2.9 and Web Animations 1 #repeatable-list.
use super::pair::compatible_components;
use elidex_plugin::{
    background::{
        geometry::{position_to_css, resolve_bg_position, resolve_bg_size, size_to_css},
        BackgroundList, BackgroundLists,
    },
    css_resolve::{dimension_with_range, LengthRange},
    ComputedStyle, CssValue, ResolveContext,
};
use std::sync::Arc;

fn layers(value: &CssValue) -> &[CssValue] {
    match value {
        CssValue::List(items) => items,
        _ => std::slice::from_ref(value),
    }
}

pub(super) fn compatible_period(from: &CssValue, to: &CssValue) -> Option<usize> {
    let (a, b) = (layers(from), layers(to));
    if a.is_empty() || b.is_empty() {
        return None;
    }
    // Elidex bounds expansion even for otherwise compatible lists. This
    // limit is shared by transition detection, retargeting and sampling.
    let gcd = super::pair::gcd(a.len(), b.len());
    let n = (a.len() / gcd).checked_mul(b.len())?;
    if n > crate::MAX_LIST_ITEMS || !compatible_components(from, to) {
        return None;
    }
    Some(n)
}

fn map_layers(n: usize, mut item: impl FnMut(usize) -> Option<CssValue>) -> Option<CssValue> {
    if n == 1 {
        return item(0);
    }
    (0..n)
        .map(item)
        .collect::<Option<Vec<_>>>()
        .map(CssValue::List)
}

/// Resolve specified keyframes while the target's unit references are available.
pub(crate) fn computed(name: &str, value: &CssValue, ctx: &ResolveContext) -> CssValue {
    let convert = |layer: &CssValue| {
        if name == "background-position" {
            position_to_css(&resolve_bg_position(layer, ctx))
        } else {
            size_to_css(&resolve_bg_size(layer, ctx))
        }
    };
    match value {
        CssValue::List(items) => CssValue::List(items.iter().map(convert).collect()),
        _ => convert(value),
    }
}

pub(super) fn sample(
    name: &str,
    from: &CssValue,
    to: &CssValue,
    period: usize,
    progress: f64,
) -> Option<CssValue> {
    let (start, end) = (layers(from), layers(to));
    let range = if name == "background-size" {
        LengthRange::NonNegative
    } else {
        LengthRange::All
    };
    // Computed endpoints only contain absolute lengths and percentages.
    let ctx = ResolveContext::default();
    let axis = |x: &CssValue, y: &CssValue| {
        if x == y {
            return Some(x.clone());
        }
        let left = dimension_with_range(x, &ctx, LengthRange::All);
        let right = dimension_with_range(y, &ctx, LengthRange::All);
        left.interpolate_with_comparisons(&right, progress, range)
            .map(|d| d.to_css_value())
    };
    map_layers(period, |index| {
        let (x, y) = (&start[index % start.len()], &end[index % end.len()]);
        if x == y {
            return Some(x.clone());
        }
        let (CssValue::SpaceList(x), CssValue::SpaceList(y)) = (x, y) else {
            return None;
        };
        let ([x0, x1], [y0, y1]) = (x.as_slice(), y.as_slice()) else {
            return None;
        };
        Some(CssValue::SpaceList(vec![axis(x0, y0)?, axis(x1, y1)?]))
    })
}

pub(crate) fn apply(style: &mut ComputedStyle, name: &str, value: &CssValue) {
    let items = layers(value);
    if items.is_empty()
        || !items.iter().all(|item| match item {
            CssValue::SpaceList(axes) => axes.len() == 2,
            CssValue::Keyword(k) => {
                name == "background-size" && matches!(k.as_str(), "cover" | "contain")
            }
            _ => false,
        })
    {
        return;
    }
    let ctx = ResolveContext::default();
    let lists = Arc::make_mut(
        style
            .background_lists
            .get_or_insert_with(|| Arc::new(BackgroundLists::initial().clone())),
    );
    // CSS Backgrounds 3 §2.1. Only painting repeats these to the image count.
    if name == "background-position" {
        if let Some(values) =
            BackgroundList::from_values(items.iter().map(|v| resolve_bg_position(v, &ctx)))
        {
            lists.positions = values;
        }
    } else if let Some(values) =
        BackgroundList::from_values(items.iter().map(|v| resolve_bg_size(v, &ctx)))
    {
        lists.sizes = values;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::interpolate::interpolate;
    use elidex_plugin::{CalcExpr, Comparison, LengthUnit};

    #[test]
    fn comparison_keeps_the_signed_basis_until_paint() {
        let position = |x| CssValue::SpaceList(vec![x, CssValue::Percentage(0.)]);
        let left = position(CssValue::Calc(Box::new(CalcExpr::Compare(
            Comparison::Min,
            vec![
                CalcExpr::Length(10., LengthUnit::Px),
                CalcExpr::Percentage(50.),
            ],
        ))));
        let right = position(CssValue::Length(20., LengthUnit::Px));
        let Some(CssValue::SpaceList(axes)) =
            interpolate(&left, &right, 0.5, "background-position")
        else {
            panic!("expected two axes");
        };
        let CssValue::ComputedLength(x) = &axes[0] else {
            panic!("missing computed comparison");
        };
        assert_eq!(x.used_value(Some(100.)), Some(15.));
        assert_eq!(x.used_value(Some(-100.)), Some(-15.));
    }

    #[test]
    fn incompatible_layer_switches_the_whole_list() {
        let size = |v| CssValue::SpaceList(vec![CssValue::Percentage(v), CssValue::Auto]);
        let from = CssValue::List(vec![size(10.), CssValue::Keyword("contain".into())]);
        let to = CssValue::List(vec![size(20.), CssValue::Keyword("cover".into())]);
        assert_eq!(
            interpolate(&from, &to, 0.49, "background-size").as_ref(),
            Some(&from)
        );
        assert_eq!(
            interpolate(&from, &to, 0.5, "background-size").as_ref(),
            Some(&to)
        );
    }

    #[test]
    fn retarget_mixed_offsets_without_a_paint_basis() {
        let position = |x| CssValue::SpaceList(vec![x, CssValue::Percentage(50.)]);
        let start = position(CssValue::Percentage(100.));
        let end = position(CssValue::Length(-10., LengthUnit::Px));
        let property = "background-position";
        let halfway = interpolate(&start, &end, 0.5, property).unwrap();
        assert!(crate::interpolate::transitionable_pair(
            property, &halfway, &end
        ));
        let Some(CssValue::SpaceList(axes)) = interpolate(&halfway, &end, 0.5, property) else {
            panic!("expected two axes")
        };
        let CssValue::ComputedLength(x) = &axes[0] else {
            panic!("mixed offset lost")
        };
        assert_eq!(x.used_value(Some(100.)), Some(17.5));
        assert_eq!(x.used_value(Some(-100.)), Some(-32.5));
    }
}
