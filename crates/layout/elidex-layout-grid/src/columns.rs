//! Grid column contributions and the first estimate of row sizes (CSS Grid 2 §12.1).
use crate::helpers::{distribute_tracks, fixed_maximum};
use crate::track::{is_flexible_definition, ResolvedTrack, TrackContribution};
use crate::GridItem;
use elidex_ecs::EcsDom;
use elidex_layout_block::{
    block::AxisSizing,
    content_alignment::ContentAlignment,
    intrinsic::{grid_contribution, OwnSizing, SizingInput, Stated},
    sanitize_border, sanitize_padding, total_gap, LayoutEnv, SizeOrigin, SubgridContext,
};
use elidex_plugin::{
    ComputedStyle, GridTrackList, Size, TrackBreadth, TrackRepeat, TrackSection, TrackSize,
    WritingModeContext,
};

/// CSS Grid 2 §9. Placement needs inherited line names and track counts
/// even when the sizes are still being determined.
pub(super) fn section(
    list: &GridTrackList,
    repeat: TrackRepeat,
    gap: f32,
    parent: Option<&SubgridContext>,
    columns: bool,
) -> TrackSection {
    let Some(parent) = parent.filter(|_| list.is_subgrid()) else {
        return list.expand_with_names(repeat, gap);
    };
    let (sizes, names) = if columns {
        (&parent.col_sizes, &parent.col_line_names)
    } else {
        (&parent.row_sizes, &parent.row_line_names)
    };
    let count = sizes
        .as_ref()
        .map_or_else(|| names.len().saturating_sub(1), Vec::len);
    TrackSection {
        tracks: vec![TrackSize::Auto; count],
        line_names: names.clone(),
    }
}

pub(super) struct Columns<'a> {
    pub definitions: &'a [TrackSize],
    pub collapsed: &'a [bool],
    pub gap: f32,
    pub inline: Option<f32>,
    pub rows: &'a [TrackSize],
    pub collapsed_rows: &'a [bool],
    pub row_gap: f32,
    pub block: Option<f32>,
    pub parent: Option<&'a SubgridContext>,
    pub style: &'a ComputedStyle,
    pub flow: WritingModeContext,
    pub col_names: &'a [Vec<String>],
    pub row_names: &'a [Vec<String>],
    pub available: Option<f32>,
    pub set: Option<(f32, SizeOrigin)>,
}

impl Columns<'_> {
    pub fn contributions(
        &self,
        dom: &mut EcsDom,
        items: &[GridItem],
        env: &LayoutEnv<'_>,
    ) -> Vec<TrackContribution> {
        let inherited = self
            .parent
            .filter(|_| self.style.grid_template_rows.is_subgrid())
            .and_then(|p| p.row_sizes.as_deref());
        let rows: Vec<_> = self
            .rows
            .iter()
            .enumerate()
            .map(|(i, row)| {
                inherited.map_or_else(
                    || fixed_maximum(row, self.block),
                    |sizes| sizes.get(i).copied(),
                )
            })
            .collect();
        let gap = if inherited.is_some() {
            self.row_gap
        } else {
            self.distributed_gap(&rows)
        };
        let parent = items
            .iter()
            .any(|i| i.is_subgrid_rows || i.is_subgrid_cols)
            .then(|| SubgridContext {
                col_sizes: None,
                row_sizes: None,
                col_line_names: self.col_names.to_vec(),
                row_line_names: self.row_names.to_vec(),
                col_gap: Some(self.gap),
                row_gap: Some(gap),
            });
        items
            .iter()
            .map(|item| {
                #[cfg(test)]
                crate::tests::count_call(crate::tests::Call::ColumnItem);
                let span = &rows[item.row_start..item.row_start + item.row_span];
                let basis = span
                    .iter()
                    .copied()
                    .sum::<Option<f32>>()
                    .map(|n| n + total_gap(span.len(), gap));
                let style = item.style(dom);
                let horizontal = self.flow.is_horizontal();
                let mut child =
                    crate::position::child_subgrid(parent.as_ref(), horizontal, item, &style);
                if item.is_subgrid_rows {
                    if let Some(child) = &mut child {
                        let sizes = span.iter().copied().collect::<Option<Vec<_>>>();
                        if horizontal == style.writing_mode.is_horizontal() {
                            child.row_sizes = sizes;
                        } else {
                            child.col_sizes = sizes;
                        }
                    }
                }
                let mut input = SizingInput::new(if horizontal {
                    Size {
                        width: None,
                        height: basis,
                    }
                } else {
                    Size {
                        width: basis,
                        height: None,
                    }
                });
                input.available_block = basis.or(self.available);
                input.available_height_if_indefinite = self.set;
                input.subgrid = child.as_ref();
                input.subgridded = item.subgridded(horizontal);
                self.intrinsic_track_contribution(dom, item, &style, input, basis, env)
            })
            .collect()
    }

    fn distributed_gap(&self, rows: &[Option<f32>]) -> f32 {
        let Some(space) = self.block else {
            return self.row_gap;
        };
        let visible = || {
            rows.iter()
                .zip(self.collapsed_rows)
                .filter_map(|(row, hidden)| (!hidden).then_some(*row))
        };
        if visible().count() < 2 || visible().any(|row| row.is_none()) {
            return self.row_gap;
        }
        let tracks: Vec<_> = visible()
            .flatten()
            .map(ResolvedTrack::from_fixed_size)
            .collect();
        let mut positions = crate::track::compute_track_positions(&tracks, self.row_gap);
        distribute_tracks(
            &mut positions,
            &tracks,
            self.row_gap,
            space,
            ContentAlignment::Align(self.style.align_content),
            self.style.align_content_safety.unwrap_or_default(),
        );
        (positions[1] - positions[0] - tracks[0].size).max(self.row_gap)
    }

    fn intrinsic_track_contribution(
        &self,
        dom: &mut EcsDom,
        item: &GridItem,
        style: &ComputedStyle,
        input: SizingInput<'_>,
        basis: Option<f32>,
        env: &LayoutEnv<'_>,
    ) -> TrackContribution {
        let range = item.col_start..item.col_start + item.col_span;
        let defs = &self.definitions[range.clone()];
        let collapsed = &self.collapsed[range];
        let horizontal = self.flow.is_horizontal();
        let automatic = defs.iter().zip(collapsed).any(|(def, &hidden)| {
            !hidden
                && match def {
                    TrackSize::Auto | TrackSize::Fr(_) | TrackSize::FitContent(_) => true,
                    TrackSize::MinMax(min, _) => **min == TrackBreadth::Auto,
                    _ => false,
                }
        }) && (defs.len() == 1 || !defs.iter().any(is_flexible_definition));
        // CSS Grid 2 §6.6. Collapsed tracks have neither size nor adjacent gutters.
        let fixed_cap = || {
            let mut sum = 0.;
            let mut previous = false;
            for (def, &hidden) in defs.iter().zip(collapsed) {
                if !hidden {
                    let Some(size) = fixed_maximum(def, self.inline) else {
                        return f32::INFINITY;
                    };
                    sum += size;
                    if previous {
                        sum += self.gap;
                    }
                }
                previous = !hidden;
            }
            sum
        };
        let (sizes, minimum) = if let Some(text) = &item.text {
            (
                text.sizes,
                if automatic {
                    text.sizes.min_content.min(fixed_cap())
                } else {
                    0.
                },
            )
        } else {
            let (sizes, own, ratio) =
                grid_contribution(dom, item.entity, style, self.flow, input, env);
            let [_, min, _] = AxisSizing::dimensions(style, input.subgridded, horizontal);
            let auto = min.is_auto();
            let scroll =
                style.overflow_x.is_scroll_container() || style.overflow_y.is_scroll_container();
            let minimum = if matches!(own.preferred, Stated::Length(_)) || own.table {
                sizes.min_content
            } else if !auto || !automatic || scroll || item.is_subgrid_cols {
                own.min + own.edges + own.margins
            } else {
                automatic_minimum(
                    style,
                    horizontal,
                    own,
                    sizes.min_content,
                    ratio.filter(|_| !item.is_subgrid_rows).map(|r| {
                        (
                            r,
                            AxisSizing::for_grid(style, input.subgridded, !horizontal),
                        )
                    }),
                    fixed_cap(),
                    basis,
                )
            };
            (sizes, minimum)
        };
        TrackContribution {
            start: item.col_start,
            span: item.col_span,
            min_content: sizes.min_content,
            max_content: sizes.max_content,
            minimum: Some(minimum),
        }
    }
}

/// CSS Grid 2 §6.6. A definite transferred suggestion is limited on
/// the opposite axis before conversion, not by the column after conversion.
fn automatic_minimum(
    style: &ComputedStyle,
    horizontal: bool,
    own: OwnSizing,
    outer: f32,
    transfer: Option<(f32, AxisSizing<'_>)>,
    cap: f32,
    basis: Option<f32>,
) -> f32 {
    let edges = own.edges + own.margins;
    let limit = (cap - edges).max(0.);
    let mut content = (outer - edges).max(0.);
    // CSS Sizing 3 §5.2.1 rule 3: a compressible cyclic preferred
    // size supplies the specified suggestion before ratio transfer (§6.6).
    if own.compressible && matches!(own.preferred, Stated::Cyclic(_)) {
        return content
            .min(limit)
            .min(own.maximum().unwrap_or(f32::INFINITY))
            + edges;
    }
    if let Some((ratio, opposite)) = transfer.filter(|(r, _)| *r > 0.) {
        let padding = sanitize_padding(style);
        let border = sanitize_border(style);
        let pb = if horizontal {
            padding.vertical() + border.vertical()
        } else {
            padding.horizontal() + border.horizontal()
        };
        let convert = |value: f32| {
            if horizontal {
                value * ratio
            } else {
                value / ratio
            }
        };
        let (min, max) = opposite.limits(basis, pb);
        content = content.min(convert(max)).max(convert(min));
        if let Some(size) = opposite.definite_content_size(basis, pb) {
            content = convert(size).min(own.maximum().unwrap_or(f32::INFINITY));
            if own.compressible {
                for stated in [own.preferred, own.max] {
                    if let Stated::Cyclic(limit) = stated {
                        content = content.min(limit).max(convert(min));
                    }
                }
            }
            return content + edges;
        }
    }
    content
        .min(limit)
        .min(own.maximum().unwrap_or(f32::INFINITY))
        + edges
}
