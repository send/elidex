//! Used size of replaced elements (e.g. `<img>`): CSS 2 §10.3.2, §10.4, §10.6.2, §10.7.

use elidex_plugin::{ComputedStyle, EdgeSizes, Size};

use super::sizing::AxisSizing;
use crate::helpers::NaturalSize;
use crate::{clamp_min_max, horizontal_pb, vertical_pb};

#[cfg(test)]
thread_local! { pub(super) static SOLVE_COUNT: std::cell::Cell<usize> = const { std::cell::Cell::new(0) }; }

/// A physical axis the measure asks the solver about as content (CSS Sizing 3 §5.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ContentAxis {
    Width,
    Height,
}

/// Used content-box width and height of a replaced element.
///
/// The axes are solved together, because through the natural ratio a limit on one changes
/// the other. `assigned` are used sizes the container has set: they are taken as they are.
/// `reference` is what percentages resolve against, `None` if it is indefinite.
///
/// `content_axis` is the axis whose content size the intrinsic measure asks for: that axis
/// is solved as if its preferred size were `auto` and it had no minimum or maximum (CSS
/// Sizing 3 §5.1, the box "as if its preferred size were auto"), while the other axis keeps
/// its stated size and limits, which reach the asked axis through the ratio (CSS 2 §10.4).
/// The box rule then applies the asked axis's own properties (`OwnSizing::contribution`).
/// Layout passes `None` and solves both axes from the style.
pub(crate) fn used_replaced_size(
    style: &ComputedStyle,
    natural: NaturalSize,
    assigned: crate::UsedAssignment,
    reference: Size<Option<f32>>,
    padding: &EdgeSizes,
    border: &EdgeSizes,
    content_axis: Option<ContentAxis>,
) -> Size {
    #[cfg(test)]
    SOLVE_COUNT.set(SOLVE_COUNT.get() + 1);
    let width_pb = horizontal_pb(padding, border);
    let height_pb = vertical_pb(padding, border);
    let width = AxisSizing::for_box(style, assigned, true);
    let height = AxisSizing::for_box(style, assigned, false);
    let width_open = content_axis == Some(ContentAxis::Width);
    let height_open = content_axis == Some(ContentAxis::Height);
    let no_limits = (0.0, f32::INFINITY);
    let width_limits = if width_open {
        no_limits
    } else {
        width.limits(reference.width, width_pb)
    };
    let height_limits = if height_open {
        no_limits
    } else {
        height.limits(reference.height, height_pb)
    };
    let clamp_width = |value| clamp_min_max(value, width_limits.0, width_limits.1);
    let clamp_height = |value| clamp_min_max(value, height_limits.0, height_limits.1);

    let used_width = assigned.axis(true).used.or_else(|| {
        (!width_open)
            .then(|| width.specified(reference.width, width_pb))
            .flatten()
            .map(clamp_width)
    });
    let used_height = assigned.axis(false).used.or_else(|| {
        (!height_open)
            .then(|| height.specified(reference.height, height_pb))
            .flatten()
            .map(clamp_height)
    });
    let used = match (used_width, used_height, natural.ratio) {
        (Some(width), Some(height), _) => Size::new(width, height),
        (Some(width), None, Some(ratio)) => Size::new(width, clamp_height(width / ratio)),
        (Some(width), None, None) => Size::new(width, clamp_height(natural.size.height)),
        (None, Some(height), Some(ratio)) => Size::new(clamp_width(height * ratio), height),
        (None, Some(height), None) => Size::new(clamp_width(natural.size.width), height),
        (None, None, Some(ratio)) => {
            constrain_with_ratio(natural.size, ratio, width_limits, height_limits)
        }
        (None, None, None) => Size::new(
            clamp_width(natural.size.width),
            clamp_height(natural.size.height),
        ),
    };
    // A huge length or percentage can overflow, also through the ratio.
    Size::new(used.width.min(f32::MAX), used.height.min(f32::MAX))
}

/// The table of CSS 2 §10.4, for `width` and `height` both `auto` and a natural ratio.
fn constrain_with_ratio(natural: Size, ratio: f32, width: (f32, f32), height: (f32, f32)) -> Size {
    let Size {
        width: w,
        height: h,
    } = natural;
    let (min_w, max_w) = (width.0, width.1.max(width.0));
    let (min_h, max_h) = (height.0, height.1.max(height.0));
    // The limit that asks for the larger change of scale sets its axis. The other axis
    // follows by the ratio, as far as its own limits let it.
    let by_width = |limit: f32| Size::new(limit, (limit / ratio).clamp(min_h, max_h));
    let by_height = |limit: f32| Size::new((limit * ratio).clamp(min_w, max_w), limit);
    match (w > max_w, w < min_w, h > max_h, h < min_h) {
        (true, _, true, _) if max_w / w <= max_h / h => by_width(max_w),
        (true, _, true, _) => by_height(max_h),
        (_, true, _, true) if min_w / w <= min_h / h => by_height(min_h),
        (_, true, _, true) => by_width(min_w),
        (_, true, true, _) => Size::new(min_w, max_h),
        (true, _, _, true) => Size::new(max_w, min_h),
        (true, ..) => by_width(max_w),
        (_, true, ..) => by_width(min_w),
        (_, _, true, _) => by_height(max_h),
        (_, _, _, true) => by_height(min_h),
        _ => natural,
    }
}
