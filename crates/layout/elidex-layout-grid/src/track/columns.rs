//! CSS Grid 2 §12.5 steps 2–3 and §12.5.1 for columns. Flexible spans
//! take part only in step 4, after these steps.
use super::{
    grow_bases, is_intrinsic_breadth, total_gutters, Constraint, ResolvedTrack, TrackContribution,
};
use elidex_plugin::TrackBreadth;

pub(super) fn resolve(
    tracks: &mut [ResolvedTrack],
    items: &mut [&TrackContribution],
    constraint: Constraint,
    gap: f32,
) {
    initialize(tracks);
    items.sort_unstable_by_key(|item| item.span);
    for group in items.chunk_by(|a, b| a.span == b.span) {
        if group[0].span == 1 {
            for item in group {
                if let Some(track) = tracks.get_mut(item.start) {
                    single(track, item, constraint);
                }
            }
            continue;
        }
        let mut growable = vec![false; tracks.len()];
        let mut planned = vec![0.; tracks.len()];
        for step in [
            Step::Minimum,
            Step::MinContent,
            Step::MaxContent,
            Step::MinLimit,
            Step::MaxLimit,
        ] {
            planned.fill(0.);
            for item in group {
                let span = item.spanned(tracks);
                if span.is_empty() {
                    continue;
                }
                let gutters = total_gutters(span, gap);
                let wanted = step.contribution(item, span, constraint, gutters);
                let mut scratch = span.to_vec();
                for (i, t) in scratch.iter_mut().enumerate() {
                    let eligible = step.affects(t, constraint);
                    if step.limit() {
                        let can_grow = t.limit.is_infinite() || growable[item.start + i];
                        t.base = t.effective_non_fr_size();
                        t.limit = if can_grow && eligible {
                            fit_cap(t).max(t.base)
                        } else {
                            t.base
                        };
                    } else if !eligible {
                        t.limit = t.base;
                    }
                }
                let free = wanted - gutters - scratch.iter().map(|t| t.base).sum::<f32>();
                if free <= 0. {
                    continue;
                }
                let rest = grow_bases(&mut scratch, free, |_| true);
                if rest > 0. && !step.limit() {
                    // §12.5.1. Grow beyond limits only for the affected minima.
                    let preferred = |t: &ResolvedTrack| {
                        step.affects(t, constraint)
                            && if step == Step::MaxContent {
                                max_content(&t.max_fn)
                            } else {
                                is_intrinsic_breadth(&t.max_fn)
                            }
                    };
                    let any = scratch.iter().any(preferred);
                    for t in &mut scratch {
                        if preferred(t) || (!any && step.affects(t, constraint)) {
                            t.limit = f32::INFINITY;
                        }
                    }
                    grow_bases(&mut scratch, rest, |_| true);
                }
                for (i, (old, new)) in span.iter().zip(scratch).enumerate() {
                    let start = if step.limit() {
                        old.effective_non_fr_size()
                    } else {
                        old.base
                    };
                    let change = &mut planned[item.start + i];
                    *change = f32::max(*change, new.base - start);
                }
            }
            for (i, t) in tracks.iter_mut().enumerate() {
                if !step.affects(t, constraint) {
                    continue;
                }
                if step.limit() {
                    if step == Step::MinLimit && t.limit.is_infinite() && planned[i] > 0. {
                        growable[i] = true;
                    }
                    if planned[i] > 0. {
                        t.limit = t.effective_non_fr_size() + planned[i];
                    }
                } else {
                    t.base += planned[i];
                    t.limit = t.limit.max(t.base);
                }
            }
        }
    }
    for track in tracks {
        if !track.is_flexible() && track.limit.is_infinite() {
            track.limit = track.base;
        }
    }
}

fn initialize(tracks: &mut [ResolvedTrack]) {
    // §12.4. Even an intrinsic maximum written inside minmax() starts
    // unbounded. A fixed maximum cannot be smaller than the initial base.
    for t in tracks.iter_mut() {
        t.limit = if is_intrinsic_breadth(&t.max_fn) {
            f32::INFINITY
        } else {
            t.limit.max(t.base)
        };
    }
}

fn max_content(max: &TrackBreadth) -> bool {
    matches!(
        max,
        TrackBreadth::MaxContent | TrackBreadth::Auto | TrackBreadth::FitContent(_)
    )
}

fn fit_cap(track: &ResolvedTrack) -> f32 {
    if let TrackBreadth::FitContent(px) = track.max_fn {
        px
    } else {
        f32::INFINITY
    }
}

fn single(track: &mut ResolvedTrack, item: &TrackContribution, constraint: Constraint) {
    let minimum = item.minimum.unwrap_or(item.min_content);
    let cap = fit_cap(track);
    let limited = if is_intrinsic_breadth(&track.max_fn) {
        cap
    } else {
        track.limit
    };
    let base = match track.min_fn {
        TrackBreadth::Auto if constraint == Constraint::Columns => minimum,
        TrackBreadth::Auto => item.min_content.min(limited).max(minimum),
        TrackBreadth::MinContent => item.min_content,
        TrackBreadth::MaxContent => item.max_content,
        _ => track.base,
    };
    track.base = track.base.max(base);
    if is_intrinsic_breadth(&track.max_fn) {
        let limit = if max_content(&track.max_fn) {
            item.max_content.min(cap)
        } else {
            item.min_content
        };
        track.limit = track.effective_non_fr_size().max(limit);
    }
    track.limit = track.limit.max(track.base);
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Step {
    Minimum,
    MinContent,
    MaxContent,
    MinLimit,
    MaxLimit,
}

impl Step {
    fn limit(self) -> bool {
        matches!(self, Self::MinLimit | Self::MaxLimit)
    }
    fn affects(self, t: &ResolvedTrack, constraint: Constraint) -> bool {
        match self {
            Self::Minimum => is_intrinsic_breadth(&t.min_fn),
            Self::MinContent => matches!(
                t.min_fn,
                TrackBreadth::MinContent | TrackBreadth::MaxContent
            ),
            Self::MaxContent => {
                t.min_fn == TrackBreadth::MaxContent
                    || (constraint == Constraint::MaxContent && t.min_fn == TrackBreadth::Auto)
            }
            Self::MinLimit => is_intrinsic_breadth(&t.max_fn),
            Self::MaxLimit => max_content(&t.max_fn),
        }
    }

    fn contribution(
        self,
        item: &TrackContribution,
        span: &[ResolvedTrack],
        constraint: Constraint,
        gutters: f32,
    ) -> f32 {
        match self {
            Self::Minimum => {
                let minimum = item.minimum.unwrap_or(item.min_content);
                if constraint == Constraint::Columns {
                    return minimum;
                }
                let cap = span
                    .iter()
                    .map(|t| {
                        if is_intrinsic_breadth(&t.max_fn) {
                            fit_cap(t)
                        } else {
                            t.limit
                        }
                    })
                    .sum::<f32>()
                    + gutters;
                item.min_content.min(cap).max(minimum)
            }
            Self::MinContent | Self::MinLimit => item.min_content,
            Self::MaxContent | Self::MaxLimit => item.max_content,
        }
    }
}
