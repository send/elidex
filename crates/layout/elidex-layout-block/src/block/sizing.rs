//! Box sizing shared by normal flow and grid item layout.

use elidex_ecs::{EcsDom, Entity};
use elidex_plugin::{BoxSizing, ComputedStyle, Dimension, Display, EdgeSizes, Overflow, Size};

use crate::{
    adjust_min_max_for_border_box, clamp_min_max, resolve_min_max, LayoutInput, UsedAssignment,
};

/// Preferred size and limits of one physical axis, in content-box units.
pub struct AxisSizing<'a> {
    preferred: &'a Dimension,
    min: &'a Dimension,
    max: &'a Dimension,
    border_box: bool,
    /// The parent applies the limits ([`UsedAssignment::limits_by_parent`]).
    without_limits: bool,
}

impl<'a> AxisSizing<'a> {
    pub fn new(style: &'a ComputedStyle, width: bool) -> Self {
        Self::for_grid(
            style,
            Size {
                width: false,
                height: false,
            },
            width,
        )
    }

    /// CSS Grid 2 §9. An inherited axis ignores all three sizing properties,
    /// even before its parent resolves the tracks.
    pub fn dimensions(
        style: &'a ComputedStyle,
        subgridded: Size<bool>,
        width: bool,
    ) -> [&'a Dimension; 3] {
        let inherited = if width {
            subgridded.width
        } else {
            subgridded.height
        };
        if inherited {
            [&Dimension::Auto; 3]
        } else if width {
            [&style.width, &style.min_width, &style.max_width]
        } else {
            [&style.height, &style.min_height, &style.max_height]
        }
    }

    /// The box's own sizing, before any parent-applied limits.
    pub fn for_grid(style: &'a ComputedStyle, subgridded: Size<bool>, width: bool) -> Self {
        let [preferred, min, max] = Self::dimensions(style, subgridded, width);
        // CSS Values 4 §10.11: a mixed width or height on a table
        // internal box behaves as auto without changing its computed field.
        let preferred = if preferred.is_mixed()
            && (style.display.is_table_internal()
                || style.display == elidex_plugin::Display::TableCell)
        {
            &Dimension::Auto
        } else {
            preferred
        };
        Self {
            preferred,
            min,
            max,
            border_box: style.box_sizing == BoxSizing::BorderBox,
            without_limits: false,
        }
    }

    /// The axis as the box itself is sized with `assigned`: without limits where the parent
    /// applies them, and `auto` without limits where the axis is subgridded.
    #[must_use]
    pub fn for_box(style: &'a ComputedStyle, assigned: UsedAssignment, width: bool) -> Self {
        let limits = assigned.limits_by_parent;
        Self {
            without_limits: if width { limits.width } else { limits.height },
            ..Self::for_grid(style, assigned.subgridded, width)
        }
    }

    pub fn preferred(&self, reference: Option<f32>, auto: f32, pb: f32) -> f32 {
        self.specified(reference, pb).unwrap_or(auto)
    }

    /// The preferred size as a content-box length. `None` is `auto`, or a percentage of an
    /// indefinite size, which behaves as `auto`.
    pub fn specified(&self, reference: Option<f32>, pb: f32) -> Option<f32> {
        self.specified_without_floor(reference, pb)
            .map(|size| size.max(0.0))
    }

    /// `specified`, but negative where `border-box` edges are larger than the size: a flex
    /// base size is not floored at zero (CSS Flexbox 1 §9.2 step 3).
    pub fn specified_without_floor(&self, reference: Option<f32>, pb: f32) -> Option<f32> {
        let specified = self
            .preferred
            .used_value(reference)
            .filter(|px| px.is_finite());
        specified.map(|size| if self.border_box { size - pb } else { size })
    }

    /// The box's content-box size on this physical axis where its own style makes it definite:
    /// a finite length, or a percentage of a definite `reference`, under `box-sizing` and clamped
    /// by the box's limits (CSS 2 §10.4, §10.7). `None` otherwise. It is the percentage reference
    /// the box gives its children on this axis when no caller assigns one.
    pub fn definite_content_size(&self, reference: Option<f32>, pb: f32) -> Option<f32> {
        self.specified(reference, pb)
            .map(|size| self.constrained(size, reference, pb))
    }

    pub fn constrained(&self, value: f32, reference: Option<f32>, pb: f32) -> f32 {
        let (min, max) = self.limits(reference, pb);
        clamp_min_max(value, min, max)
    }

    /// Whether the minimum or the maximum depends on the containing block.
    pub fn has_percentage_limit(&self) -> bool {
        self.min.depends_on_percentage() || self.max.depends_on_percentage()
    }

    /// The minimum and maximum size as content-box lengths. A percentage of an indefinite
    /// size is no limit; a percentage of a definite zero is zero (CSS 2 §10.4, §10.7).
    pub fn limits(&self, reference: Option<f32>, pb: f32) -> (f32, f32) {
        if self.without_limits {
            return (0., f32::INFINITY);
        }
        let mut min = resolve_min_max(self.min, reference, 0.);
        let mut max = resolve_min_max(self.max, reference, f32::INFINITY);
        if self.border_box {
            adjust_min_max_for_border_box(&mut min, &mut max, pb);
        }
        (min, max)
    }
}

// CSS Tables 3 §3.10.2. Hidden behaves like visible for cell measurement.
fn zero_percentage_during_cell_measurement(overflow: Overflow) -> bool {
    matches!(overflow, Overflow::Scroll | Overflow::Auto)
}

/// Measure a non-replaced child with a percentage height as auto or zero,
/// subject to its own limits (CSS Tables 3 §3.10.2).
pub fn size_child_of_measured_cell(
    dom: &EcsDom,
    child: Entity,
    style: &ComputedStyle,
    input: &mut LayoutInput<'_>,
) {
    if !(zero_percentage_during_cell_measurement(style.overflow_x)
        || zero_percentage_during_cell_measurement(style.overflow_y))
        || matches!(style.display, Display::Table | Display::InlineTable)
        || crate::helpers::sizing_natural_size(dom, child, style, None).is_some()
    {
        return;
    }
    let padding = crate::resolve_padding(style, input.basis.inline().unwrap_or(0.0));
    let border = crate::sanitize_border(style);
    let basis = input.basis.size;
    let collapsed = |width, basis: Option<f32>, pb| {
        let axis = AxisSizing::new(style, width);
        (basis.is_none() && axis.preferred.depends_on_percentage())
            .then(|| axis.constrained(0.0, None, pb))
    };
    let content = &mut input.assigned.content;
    let pb = padding.horizontal() + border.horizontal();
    content.width = collapsed(true, basis.width, pb).or(content.width);
    let pb = padding.vertical() + border.vertical();
    content.height = collapsed(false, basis.height, pb).or(content.height);
}

/// Fit an auto inline content box within the available margin-box space
/// (CSS Sizing 3 §2). Percentage edges keep their containing-block reference.
pub fn fit_inline_content(
    style: &ComputedStyle,
    input: &LayoutInput<'_>,
    available: f32,
    inner: &crate::IntrinsicSizes,
) -> f32 {
    let horizontal = style.writing_mode.is_horizontal();
    let padding = crate::resolve_padding(style, input.basis.inline().unwrap_or(0.0));
    let border = crate::sanitize_border(style);
    let margin = input
        .assigned
        .resolved_margins(style, input.basis.inline().unwrap_or(0.0));
    let (pb, margins) = if horizontal {
        (
            padding.horizontal() + border.horizontal(),
            margin.horizontal(),
        )
    } else {
        (padding.vertical() + border.vertical(), margin.vertical())
    };
    let room = (available - pb - margins).max(0.);
    let fitted = crate::intrinsic::shrink_to_fit_width(inner, room);
    let reference = if horizontal {
        input.basis.size.width
    } else {
        input.basis.size.height
    };
    AxisSizing::for_box(style, input.assigned, horizontal).constrained(fitted, reference, pb)
}

/// CSS Grid 2 §6.2. The grid supplies stretch intent and intrinsic measurements.
/// The item's formatter resolves these against the definite grid area.
#[derive(Debug, Clone, Copy)]
pub struct GridItemSizing {
    pub stretch: Size<bool>,
    pub subgridded: Size<bool>,
    /// Intrinsic content-box range on the child's own inline axis.
    pub inner_inline: crate::IntrinsicSizes,
    /// Replaced auto axes defer to the formatter's natural size and aspect-ratio rules.
    pub replaced: bool,
    /// Measured content box for distributing auto margins after formatter reconciliation.
    pub measured: Size<Option<f32>>,
}

impl GridItemSizing {
    /// Whether `Self::resolve` reads `inner_inline` for an item with `style` in an area
    /// whose percentage basis is `basis`: only on the item's own inline axis, only for an item
    /// that is not replaced, and then by whether the area is definite on that axis. Where it
    /// is indefinite (an orthogonal item whose inline axis runs along rows not yet sized),
    /// when the axis is subgridded or the preferred size is not a finite length; where it is
    /// definite, when the axis is not subgridded, the item is not stretched with neither margin
    /// auto, and the preferred size does not resolve against the area. The caller measures the
    /// content only then.
    #[must_use]
    pub fn uses_inner_inline(&self, style: &ComputedStyle, basis: &crate::PercentageBasis) -> bool {
        if self.replaced {
            return false;
        }
        let width = style.writing_mode.is_horizontal();
        let inline = basis.inline().unwrap_or(0.0);
        let padding = crate::resolve_padding(style, inline);
        let border = crate::sanitize_border(style);
        let (available, pb, stretch, subgridded, start, end) = if width {
            (
                basis.size.width,
                padding.horizontal() + border.horizontal(),
                self.stretch.width,
                self.subgridded.width,
                &style.margin_left,
                &style.margin_right,
            )
        } else {
            (
                basis.size.height,
                padding.vertical() + border.vertical(),
                self.stretch.height,
                self.subgridded.height,
                &style.margin_top,
                &style.margin_bottom,
            )
        };
        let sizing = AxisSizing::for_box(style, self.assignment(), width);
        match available {
            None => sizing.specified(None, pb).is_none(),
            Some(available) => {
                let stretched = stretch && !start.is_auto() && !end.is_auto();
                !subgridded && !stretched && sizing.specified(Some(available), pb).is_none()
            }
        }
    }

    /// What the item is told beside its sizes and margins.
    fn assignment(&self) -> UsedAssignment {
        UsedAssignment {
            subgridded: self.subgridded,
            ..Default::default()
        }
    }

    pub(crate) fn resolve(self, style: &ComputedStyle, input: &LayoutInput<'_>) -> UsedAssignment {
        let reads_inner = self.uses_inner_inline(style, &input.basis);
        let area = input.basis.size;
        let inline = input.basis.inline().unwrap_or(0.0);
        let padding = crate::resolve_padding(style, inline);
        let border = crate::sanitize_border(style);
        let margin = crate::resolve_margins(style, inline);
        let axis = |width,
                    available: Option<f32>,
                    pb: f32,
                    stretch: bool,
                    measured: Option<f32>,
                    start_dim: &Dimension,
                    end_dim: &Dimension,
                    start: f32,
                    end: f32| {
            // CSS Grid 2 §12.1: a row contribution has a definite column
            // span, but no row extent to stretch into or resolve percentages.
            let sizing = AxisSizing::for_box(style, self.assignment(), width);
            let child_inline = width == style.writing_mode.is_horizontal();
            let Some(available) = available else {
                // An orthogonal item's inline axis runs along the rows.
                // Fit its content without making the row a percentage basis.
                // `inner_inline` is read only where `reads_inner` holds.
                let fit = (child_inline && !self.replaced).then(|| {
                    let size = sizing.preferred(None, self.inner_inline.max_content, pb);
                    sizing.constrained(size, None, pb)
                });
                return (fit, Some(start), Some(end));
            };
            let start_auto = start_dim.is_auto();
            let end_auto = end_dim.is_auto();
            let room = (available - pb - start - end).max(0.0_f32);
            let auto = if stretch && !start_auto && !end_auto {
                Some(room)
            } else if child_inline && reads_inner {
                Some(crate::intrinsic::shrink_to_fit_width(
                    &self.inner_inline,
                    room,
                ))
            } else {
                None
            };
            let subgridded = if width {
                self.subgridded.width
            } else {
                self.subgridded.height
            };
            let content = if subgridded {
                Some(room)
            } else if sizing.preferred.is_auto() && auto.is_none() {
                None
            } else {
                let size = sizing.preferred(Some(available), auto.unwrap_or(0.0), pb);
                Some(sizing.constrained(size, Some(available), pb))
            };
            // CSS Grid 2 §11.2: auto margins absorb positive space before self-alignment.
            let free = measured
                .or(content)
                .map_or(0.0, |size| (available - pb - start - end - size).max(0.0));
            let share = if start_auto && end_auto {
                free / 2.0
            } else {
                free
            };
            (
                content,
                Some(if start_auto { share } else { start }),
                Some(if end_auto { share } else { end }),
            )
        };
        let (width, left, right) = axis(
            true,
            area.width,
            padding.horizontal() + border.horizontal(),
            self.stretch.width,
            self.measured.width,
            &style.margin_left,
            &style.margin_right,
            margin.left,
            margin.right,
        );
        let (height, top, bottom) = axis(
            false,
            area.height,
            padding.vertical() + border.vertical(),
            self.stretch.height,
            self.measured.height,
            &style.margin_top,
            &style.margin_bottom,
            margin.top,
            margin.bottom,
        );
        UsedAssignment {
            fit: crate::FitTarget::GridArea(Size { width, height }),
            margin: EdgeSizes {
                top,
                right,
                bottom,
                left,
            },
            ..self.assignment()
        }
    }
}
