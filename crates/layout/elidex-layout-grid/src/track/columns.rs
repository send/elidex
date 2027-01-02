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
        for step in [
            Step::Minimum,
            Step::MinContent,
            Step::LimitedMaxContent,
            Step::MaxContent,
            Step::MinLimit,
            Step::MaxLimit,
        ] {
            if step != Step::LimitedMaxContent || constraint == Constraint::MaxContent {
                distribute(tracks, group, step, constraint, gap, &mut growable);
            }
        }
    }
    for track in tracks {
        if !track.is_flexible() && track.limit.is_infinite() {
            track.limit = track.base;
        }
    }
}

/// CSS Grid 2 §12.5.1. Each item sees the same sizes within this round.
fn distribute(
    tracks: &mut [ResolvedTrack],
    group: &[&TrackContribution],
    step: Step,
    constraint: Constraint,
    gap: f32,
    growable: &mut [bool],
) {
    // 1. A zero increase still makes an infinite growth limit finite.
    let mut planned = vec![None; tracks.len()];
    let size = |t: &ResolvedTrack| {
        if step.limit() {
            t.effective_non_fr_size()
        } else {
            t.base
        }
    };
    let affected = |t: &ResolvedTrack| step.affects(t);
    for item in group {
        let span = item.spanned(tracks);
        if !span.iter().any(affected) {
            continue;
        }
        // 2.1. Include gutters and every spanned track, even the frozen ones.
        let gutters = total_gutters(span, gap);
        let wanted = step.contribution(item, span, constraint, gutters);
        let free = (wanted - gutters - span.iter().map(size).sum::<f32>()).max(0.);
        let mut scratch = span.to_vec();
        for (i, t) in scratch.iter_mut().enumerate() {
            t.base = size(t);
            t.limit = if !step.limit() {
                t.limit.min(fit_cap(t)).max(t.base)
            } else if t.limit.is_infinite() || growable[item.start + i] {
                fit_cap(t).max(t.base)
            } else {
                t.base
            };
        }
        // 2.2–3. Use room in other tracks before exceeding any limit.
        let rest = grow_bases(&mut scratch, free, affected);
        let rest = grow_bases(&mut scratch, rest, |t| !affected(t));
        if rest > 0. {
            // 2.4. At its argument fit-content becomes fixed. If all
            // preferred tracks freeze, base sizes can use all affected tracks.
            for t in scratch.iter_mut().filter(|t| affected(t)) {
                let preferred = match step {
                    Step::LimitedMaxContent | Step::MaxContent => max_content(&t.max_fn),
                    _ => is_intrinsic_breadth(&t.max_fn),
                };
                if preferred {
                    t.limit = fit_cap(t).max(t.base);
                }
            }
            let rest = grow_bases(&mut scratch, rest, affected);
            if rest > 0. && !step.limit() {
                for t in &mut scratch {
                    t.limit = f32::INFINITY;
                }
                grow_bases(&mut scratch, rest, affected);
            }
        }
        // 2.5. Only affected tracks participate in the plan.
        for (i, (old, new)) in span.iter().zip(scratch).enumerate() {
            if affected(old) {
                let delta = planned[item.start + i].get_or_insert(0_f32);
                *delta = delta.max(new.base - size(old));
            }
        }
    }
    // 3. Only §12.5 step 3.6 can reuse the flag set in 3.5.
    for (i, (t, delta)) in tracks.iter_mut().zip(planned).enumerate() {
        let Some(delta) = delta else { continue };
        if step.limit() {
            growable[i] = step == Step::MinLimit && t.limit.is_infinite();
            t.limit = size(t) + delta;
        } else {
            t.base += delta;
            t.limit = t.limit.max(t.base);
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
    LimitedMaxContent,
    MaxContent,
    MinLimit,
    MaxLimit,
}

impl Step {
    fn limit(self) -> bool {
        matches!(self, Self::MinLimit | Self::MaxLimit)
    }
    fn affects(self, t: &ResolvedTrack) -> bool {
        match self {
            Self::Minimum => is_intrinsic_breadth(&t.min_fn),
            Self::MinContent => matches!(
                t.min_fn,
                TrackBreadth::MinContent | TrackBreadth::MaxContent
            ),
            Self::LimitedMaxContent => {
                matches!(t.min_fn, TrackBreadth::Auto | TrackBreadth::MaxContent)
            }
            Self::MaxContent => t.min_fn == TrackBreadth::MaxContent,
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
            Self::Minimum | Self::LimitedMaxContent => {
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
                let wanted = if self == Self::Minimum {
                    item.min_content
                } else {
                    item.max_content
                };
                wanted.min(cap).max(minimum)
            }
            Self::MinContent | Self::MinLimit => item.min_content,
            Self::MaxContent | Self::MaxLimit => item.max_content,
        }
    }
}
