//! CSS Grid keyword enums and types.

use std::{fmt, ops::Range};

keyword_enum! {
    /// The CSS `grid-auto-flow` property.
    GridAutoFlow {
        Row => "row",
        Column => "column",
        RowDense => "row dense",
        ColumnDense => "column dense",
    }
}

/// A single track sizing function for CSS Grid.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum TrackSize {
    /// A fixed length in pixels.
    Length(f32),
    /// A percentage of the grid container's size.
    Percentage(f32),
    /// CSS Grid 2 §7.2. Resolve both terms against the same grid axis.
    Calc(crate::css_resolve::MixedLength),
    /// A flexible length (`fr` unit).
    Fr(f32),
    /// `auto` — sized by content.
    #[default]
    Auto,
    /// `minmax(min, max)` function.
    MinMax(Box<TrackBreadth>, Box<TrackBreadth>),
    /// CSS Grid 2 §7.2. The cap can depend on the grid's available space.
    FitContent(crate::Dimension),
}

/// A track breadth value, used inside `minmax()`.
#[derive(Clone, Debug, PartialEq)]
pub enum TrackBreadth {
    /// A fixed length in pixels.
    Length(f32),
    /// A percentage of the grid container's size.
    Percentage(f32),
    /// CSS Grid 2 §7.2. Resolve both terms against the same grid axis.
    Calc(crate::css_resolve::MixedLength),
    /// A flexible length (`fr` unit).
    Fr(f32),
    /// `auto` — sized by content.
    Auto,
    /// `min-content` intrinsic size.
    MinContent,
    /// `max-content` intrinsic size.
    MaxContent,
    /// `fit-content(<length>)` — resolved limit in pixels.
    FitContent(f32),
}

/// How an auto-repeat track should fill (CSS Grid Level 1 §7.2.3.2).
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum AutoRepeatMode {
    /// `auto-fill`: fill as many tracks as fit; empty tracks remain.
    AutoFill,
    /// `auto-fit`: fill as many tracks as fit; empty tracks collapse to 0.
    AutoFit,
}

/// What decides how often an auto-repeat section repeats on one axis (CSS Grid 2 §7.2.3.2).
/// The size is that of the content box.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TrackRepeat {
    /// A definite size: the largest number of repetitions that fits it. Percentages resolve.
    Fits(f32),
    /// Only a definite maximum size: the same number, but a percentage is `auto` (§7.2.1).
    FitsMaximum(f32),
    /// Only a definite minimum size: the smallest number of repetitions that fulfils it.
    Fulfils(f32),
    /// No definite size: one repetition.
    Once,
}

/// A section of tracks paired with their boundary line names.
///
/// `line_names[i]` contains the names for the line *before* `tracks[i]`.
/// `line_names[tracks.len()]` contains the names for the line *after* the last track.
/// Length invariant: `line_names.len() == tracks.len() + 1` (when non-empty).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TrackSection {
    /// Track sizing functions.
    pub tracks: Vec<TrackSize>,
    /// Named lines at each boundary. `line_names[i]` = names before track `i`.
    /// Empty when no named lines are used.
    pub line_names: Vec<Vec<String>>,
}

impl TrackSection {
    /// Create from tracks only (no named lines).
    #[must_use]
    pub fn from_tracks(tracks: Vec<TrackSize>) -> Self {
        let n = tracks.len();
        Self {
            tracks,
            line_names: vec![vec![]; n + 1],
        }
    }
}

/// CSS Grid 1 §7.2.3.2. Only an auto-repeat list needs three sections.
/// Keep this payload out of both default track lists on every element.
#[derive(Clone, Debug, PartialEq)]
pub struct AutoRepeatTracks {
    /// Tracks before the repetition.
    pub before: TrackSection,
    /// Tracks repeated together.
    pub pattern: TrackSection,
    /// Whether empty tracks collapse.
    pub mode: AutoRepeatMode,
    /// Tracks after the repetition.
    pub after: TrackSection,
}

/// A grid track list that may contain an auto-repeat section.
///
/// CSS Grid Level 1 §7.2.3.2 allows at most one `repeat(auto-fill/auto-fit, ...)`
/// per track list. Tracks before/after the auto-repeat are explicit fixed tracks.
#[derive(Clone, Debug, PartialEq)]
pub enum GridTrackList {
    /// All tracks are explicit (no auto-repeat).
    Explicit(TrackSection),
    /// Contains one auto-repeat section.
    AutoRepeat(Box<AutoRepeatTracks>),
    /// CSS Grid Level 2 §2: `subgrid` — inherits track sizing from the parent grid.
    ///
    /// `line_names` contains optional line names declared after the `subgrid` keyword.
    /// The actual track sizes come from the parent grid's resolved tracks.
    Subgrid {
        /// Line names declared after the `subgrid` keyword (e.g. `subgrid [a] [b]`).
        line_names: Vec<Vec<String>>,
    },
}

impl Default for GridTrackList {
    fn default() -> Self {
        Self::Explicit(TrackSection::default())
    }
}

impl GridTrackList {
    /// Returns `true` if the track list is empty (equivalent to `none`).
    #[must_use]
    pub fn is_empty(&self) -> bool {
        matches!(self, Self::Explicit(s) if s.tracks.is_empty())
    }

    /// Returns `true` if this is a `subgrid` track list (CSS Grid Level 2 §2).
    #[must_use]
    pub fn is_subgrid(&self) -> bool {
        matches!(self, Self::Subgrid { .. })
    }

    /// Returns the number of explicit tracks (without auto-repeat expansion).
    ///
    /// For `AutoRepeat`, counts `before.len() + pattern.len() + after.len()`
    /// as a minimum (one repetition).
    #[must_use]
    pub fn len(&self) -> usize {
        match self {
            Self::Explicit(s) => s.tracks.len(),
            Self::AutoRepeat(r) => {
                r.before.tracks.len() + r.pattern.tracks.len() + r.after.tracks.len()
            }
            // Subgrid has no own tracks — actual tracks come from the parent.
            Self::Subgrid { .. } => 0,
        }
    }

    /// Expand the track list into a flat `Vec<TrackSize>`. For `Explicit`, returns the
    /// tracks as-is. For `AutoRepeat`, `space` and `gap` decide the number of repetitions.
    #[must_use]
    pub fn expand(&self, space: TrackRepeat, gap: f32) -> Vec<TrackSize> {
        self.expand_with_names(space, gap).tracks
    }

    /// Expand the track list into a `TrackSection` with both tracks and line names.
    ///
    /// For `AutoRepeat`, repetition boundary line names are merged:
    /// e.g. `repeat(auto-fill, [a] 200px [b])` × 3 → `[a], [b a], [b a], [b]`.
    #[must_use]
    pub fn expand_with_names(&self, space: TrackRepeat, gap: f32) -> TrackSection {
        match self {
            Self::Explicit(s) => s.clone(),
            // Subgrid: no own tracks — return empty section (parent provides tracks).
            Self::Subgrid { .. } => TrackSection::default(),
            Self::AutoRepeat(repeat) => {
                let AutoRepeatTracks {
                    before,
                    pattern,
                    after,
                    ..
                } = repeat.as_ref();
                let repeat_count = compute_auto_repeat_count(
                    &before.tracks,
                    &pattern.tracks,
                    &after.tracks,
                    space,
                    gap,
                );
                let total_tracks =
                    before.tracks.len() + pattern.tracks.len() * repeat_count + after.tracks.len();
                let mut tracks = Vec::with_capacity(total_tracks);
                let mut line_names: Vec<Vec<String>> = Vec::with_capacity(total_tracks + 1);

                // Before section
                append_section_names(&mut tracks, &mut line_names, before);

                // Pattern × repeat_count (merge boundary names)
                for _ in 0..repeat_count {
                    append_section_names(&mut tracks, &mut line_names, pattern);
                }

                // After section
                append_section_names(&mut tracks, &mut line_names, after);

                // Ensure trailing line_names entry
                if line_names.len() == tracks.len() {
                    line_names.push(vec![]);
                }

                TrackSection { tracks, line_names }
            }
        }
    }

    /// Whether this is an `auto-fit` repeat (empty tracks should collapse).
    #[must_use]
    pub fn is_auto_fit(&self) -> bool {
        matches!(self,Self::AutoRepeat(repeat) if repeat.mode==AutoRepeatMode::AutoFit)
    }

    /// Returns the range of track indices that belong to the auto-repeat section
    /// after expansion. `None` for `Explicit` and `Subgrid`.
    #[must_use]
    pub fn auto_repeat_range(&self, space: TrackRepeat, gap: f32) -> Option<Range<usize>> {
        match self {
            Self::Explicit(_) | Self::Subgrid { .. } => None,
            Self::AutoRepeat(repeat) => {
                let AutoRepeatTracks {
                    before,
                    pattern,
                    after,
                    ..
                } = repeat.as_ref();
                let repeat_count = compute_auto_repeat_count(
                    &before.tracks,
                    &pattern.tracks,
                    &after.tracks,
                    space,
                    gap,
                );
                let start = before.tracks.len();
                let end = start + pattern.tracks.len() * repeat_count;
                Some(start..end)
            }
        }
    }
}

/// Append a section's tracks and merge its line names into the running lists.
///
/// When the running `line_names` already has a trailing entry (from a previous
/// section boundary) and the new section has a leading entry, they are merged.
fn append_section_names(
    tracks: &mut Vec<TrackSize>,
    line_names: &mut Vec<Vec<String>>,
    section: &TrackSection,
) {
    if section.tracks.is_empty() && section.line_names.is_empty() {
        return;
    }
    tracks.extend_from_slice(&section.tracks);

    if section.line_names.is_empty() {
        // No line names in section — just pad with empty vecs.
        while line_names.len() < tracks.len() + 1 {
            line_names.push(vec![]);
        }
        return;
    }

    for (i, names) in section.line_names.iter().enumerate() {
        if i == 0 && !line_names.is_empty() {
            // Merge with the trailing entry from previous section.
            let last = line_names.last_mut().expect("non-empty");
            last.extend(names.iter().cloned());
        } else {
            line_names.push(names.clone());
        }
    }
}

/// The number of repetitions of an auto-repeat section (CSS Grid 2 §7.2.3.2), 1 to 10,000.
///
/// `Fits`: the largest N with `the other tracks + N * pattern + the gaps between <= available`;
/// `Fulfils`: the smallest N with `>=`.
///
/// A repeated track counts as at least 1px, the floor that the specification suggests against a
/// division by zero. Its used size is not changed.
fn compute_auto_repeat_count(
    before: &[TrackSize],
    pattern: &[TrackSize],
    after: &[TrackSize],
    space: TrackRepeat,
    gap: f32,
) -> usize {
    let (available, percentages) = match space {
        TrackRepeat::Fits(size) => (size, Some(size)),
        TrackRepeat::FitsMaximum(size) | TrackRepeat::Fulfils(size) => (size, None),
        TrackRepeat::Once => return 1,
    };
    if pattern.is_empty() {
        return 1;
    }
    // Each track with the gap after it; the last one has no gap.
    let (available, gap) = (f64::from(available), f64::from(gap));
    let size = |ts| track_size_fixed_contribution(ts, percentages).map(f64::from);
    let others = before.iter().chain(after);
    let fixed: f64 = others.map(|ts| size(ts).unwrap_or(0.0) + gap).sum();
    let pattern: Option<f64> = pattern
        .iter()
        .map(|ts| size(ts).map(|size| size.max(1.0) + gap))
        .sum();
    let Some(pattern) = pattern else {
        return 1; // A track with neither function definite.
    };

    // N repetitions take `fixed + N * pattern - gap`. The lengths are rounded to `f32`, and an
    // available size that comes from the tracks had padding and border added and taken off.
    let rounding = available * 5e-7;
    let rest = available + gap - fixed;
    let count = if matches!(space, TrackRepeat::Fulfils(_)) {
        ((rest - rounding) / pattern).ceil()
    } else {
        ((rest + rounding) / pattern).floor()
    };
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    (count as usize).clamp(1, 10_000)
}

impl TrackBreadth {
    /// CSS Grid 2 §7.2.3.2 and §12.4 use the same percentage basis.
    #[must_use]
    pub fn fixed_size(&self, available: f32) -> Option<f32> {
        match self {
            Self::Length(px) => Some(*px),
            Self::Percentage(p) => Some(crate::css_resolve::percentage_of(available, *p)),
            Self::Calc(value) => value.used_value(Some(available)),
            _ => None,
        }
    }
}

impl TrackSize {
    /// Resolve a fixed size against the available space of its axis.
    #[must_use]
    pub fn fixed_size(&self, available: f32) -> Option<f32> {
        match self {
            Self::Length(px) => Some(*px),
            Self::Percentage(p) => Some(crate::css_resolve::percentage_of(available, *p)),
            Self::Calc(value) => value.used_value(Some(available)),
            _ => None,
        }
    }
}

/// CSS Grid 2 §7.2.3.2 counts a track with its maximum or minimum, whichever is definite, and
/// with the larger one where both are.
fn track_size_fixed_contribution(ts: &TrackSize, percentages: Option<f32>) -> Option<f32> {
    let fixed = |breadth: &TrackBreadth| match breadth {
        TrackBreadth::Percentage(_) => breadth.fixed_size(percentages?),
        TrackBreadth::Calc(value) => value.used_value(percentages),
        _ => breadth.fixed_size(0.0),
    };
    match ts {
        TrackSize::FitContent(cap) => cap.used_value(percentages),
        TrackSize::MinMax(min, max) => [min, max]
            .into_iter()
            .filter_map(|breadth| fixed(breadth))
            .reduce(f32::max),
        TrackSize::Percentage(_) => ts.fixed_size(percentages?),
        TrackSize::Calc(value) => value.used_value(percentages),
        _ => ts.fixed_size(0.0),
    }
}

/// Parsed `grid-template-areas` value (CSS Grid §8.2).
///
/// Row-major 2D grid of area names. `"."` = null cell token.
/// An empty `areas` vec means `none` (no named areas).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GridTemplateAreas {
    /// Row-major 2D grid of area names.
    pub areas: Vec<Vec<String>>,
}

impl GridTemplateAreas {
    /// Number of rows defined by this template.
    #[must_use]
    pub fn rows(&self) -> usize {
        self.areas.len()
    }

    /// Number of columns defined by this template.
    #[must_use]
    pub fn columns(&self) -> usize {
        self.areas.first().map_or(0, Vec::len)
    }

    /// Whether this is `none` (no areas defined).
    #[must_use]
    pub fn is_none(&self) -> bool {
        self.areas.is_empty()
    }
}

/// Validate that every named area in a grid-template-areas grid forms a
/// contiguous rectangle (CSS Grid §8.2).
///
/// `rows` is the row-major 2D grid of area names. `"."` cells (null) are skipped.
/// Returns `false` if any named area occupies a non-rectangular region.
#[must_use]
pub fn validate_area_rectangles(rows: &[Vec<String>]) -> bool {
    use std::collections::HashMap;

    let mut bounds: HashMap<&str, (usize, usize, usize, usize)> = HashMap::new();
    for (r, row) in rows.iter().enumerate() {
        for (c, name) in row.iter().enumerate() {
            if name == "." {
                continue;
            }
            let e = bounds.entry(name.as_str()).or_insert((r, c, r, c));
            e.0 = e.0.min(r);
            e.1 = e.1.min(c);
            e.2 = e.2.max(r);
            e.3 = e.3.max(c);
        }
    }

    for (name, &(min_r, min_c, max_r, max_c)) in &bounds {
        for row in rows.iter().take(max_r + 1).skip(min_r) {
            for cell in row.iter().take(max_c + 1).skip(min_c) {
                if cell != name {
                    return false;
                }
            }
        }
    }
    true
}

keyword_enum! {
    /// The CSS `justify-items` property (CSS Box Alignment Level 3 §6.1).
    JustifyItems {
        Normal => "normal",
        Stretch => "stretch",
        SelfStart => "self-start",
        SelfEnd => "self-end",
        Start => "start",
        End => "end",
        Center => "center",
        FlowStart => "flow-start",
        FlowEnd => "flow-end",
        FlexStart => "flex-start",
        FlexEnd => "flex-end",
        LastBaseline => "last baseline",
        Baseline => "baseline",
    }
}

keyword_enum! {
    /// The CSS `justify-self` property (CSS Box Alignment Level 3 §6.2).
    JustifySelf {
        Auto => "auto",
        Normal => "normal",
        SelfStart => "self-start",
        SelfEnd => "self-end",
        Start => "start",
        End => "end",
        Center => "center",
        Stretch => "stretch",
        FlowStart => "flow-start",
        FlowEnd => "flow-end",
        FlexStart => "flex-start",
        FlexEnd => "flex-end",
        LastBaseline => "last baseline",
        Baseline => "baseline",
    }
}

/// A grid line placement value (CSS Grid §8.1).
#[derive(Clone, Debug, Default, Eq, Hash, PartialEq)]
pub enum GridLine {
    /// `auto` — automatic placement.
    #[default]
    Auto,
    /// An explicit line number (1-based, can be negative).
    Line(i32),
    /// `span N` — span across N tracks.
    Span(u32),
    /// `<custom-ident>` — named line reference.
    Named(String),
    /// `<custom-ident> <integer>` — nth occurrence of named line.
    NamedWithIndex(String, i32),
    /// `span <custom-ident>` or `span <integer> <custom-ident>` — span to named line.
    SpanNamed(String, u32),
}

#[cfg(test)]
mod tests {
    use super::*;

    // ---------------------------------------------------------------------------
    // GridLine equality tests
    // ---------------------------------------------------------------------------

    #[test]
    fn grid_line_named_eq() {
        assert_eq!(
            GridLine::Named("header".into()),
            GridLine::Named("header".into())
        );
        assert_ne!(
            GridLine::Named("header".into()),
            GridLine::Named("footer".into())
        );
        assert_ne!(GridLine::Named("header".into()), GridLine::Auto);
    }

    #[test]
    fn grid_line_named_with_index_eq() {
        assert_eq!(
            GridLine::NamedWithIndex("a".into(), 2),
            GridLine::NamedWithIndex("a".into(), 2)
        );
        assert_ne!(
            GridLine::NamedWithIndex("a".into(), 1),
            GridLine::NamedWithIndex("a".into(), 2)
        );
        assert_ne!(
            GridLine::NamedWithIndex("a".into(), 1),
            GridLine::NamedWithIndex("b".into(), 1)
        );
    }

    #[test]
    fn grid_line_span_named_eq() {
        assert_eq!(
            GridLine::SpanNamed("sidebar".into(), 1),
            GridLine::SpanNamed("sidebar".into(), 1)
        );
        assert_ne!(
            GridLine::SpanNamed("sidebar".into(), 1),
            GridLine::SpanNamed("sidebar".into(), 2)
        );
        assert_ne!(
            GridLine::SpanNamed("a".into(), 1),
            GridLine::SpanNamed("b".into(), 1)
        );
    }

    // ---------------------------------------------------------------------------
    // TrackSection tests
    // ---------------------------------------------------------------------------

    #[test]
    fn track_section_from_tracks() {
        let tracks = vec![TrackSize::Length(100.0), TrackSize::Fr(1.0)];
        let section = TrackSection::from_tracks(tracks.clone());
        assert_eq!(section.tracks.len(), 2);
        // line_names.len() == tracks.len() + 1
        assert_eq!(
            section.line_names.len(),
            section.tracks.len() + 1,
            "line_names should have tracks.len() + 1 entries"
        );
        // All entries should be empty (no named lines)
        for names in &section.line_names {
            assert!(
                names.is_empty(),
                "line_names should be empty for from_tracks"
            );
        }
    }

    // ---------------------------------------------------------------------------
    // GridTemplateAreas tests
    // ---------------------------------------------------------------------------

    #[test]
    fn grid_template_areas_basic() {
        let areas = GridTemplateAreas {
            areas: vec![
                vec!["header".to_string(), "header".to_string()],
                vec!["main".to_string(), "sidebar".to_string()],
                vec!["footer".to_string(), "footer".to_string()],
            ],
        };
        assert_eq!(areas.rows(), 3, "should have 3 rows");
        assert_eq!(areas.columns(), 2, "should have 2 columns");
        assert!(!areas.is_none(), "should not be none");

        let empty = GridTemplateAreas::default();
        assert!(empty.is_none(), "default should be none");
        assert_eq!(empty.rows(), 0);
        assert_eq!(empty.columns(), 0);
    }

    // ---------------------------------------------------------------------------
    // GridTrackList::expand_with_names tests
    // ---------------------------------------------------------------------------

    #[test]
    fn grid_track_list_expand_with_names() {
        // Explicit track list with named lines
        let section = TrackSection {
            tracks: vec![TrackSize::Length(100.0), TrackSize::Fr(1.0)],
            line_names: vec![
                vec!["start".to_string()],
                vec!["mid".to_string()],
                vec!["end".to_string()],
            ],
        };
        let track_list = GridTrackList::Explicit(section);
        // expand_with_names with a large available space
        let expanded = track_list.expand_with_names(TrackRepeat::Fits(1000.0), 0.0);
        assert_eq!(expanded.tracks.len(), 2, "should have 2 expanded tracks");
        assert_eq!(
            expanded.line_names.len(),
            expanded.tracks.len() + 1,
            "expanded line_names should have tracks + 1 entries"
        );
        assert_eq!(expanded.line_names[0], vec!["start".to_string()]);
        assert_eq!(expanded.line_names[1], vec!["mid".to_string()]);
        assert_eq!(expanded.line_names[2], vec!["end".to_string()]);
    }

    // ---------------------------------------------------------------------------
    // Auto-repeat tests (CSS Grid 2 §7.2.3.2)
    // ---------------------------------------------------------------------------

    use TrackRepeat::{Fits, FitsMaximum, Fulfils, Once};

    fn px(size: f32) -> TrackSize {
        TrackSize::Length(size)
    }

    fn minmax(min: TrackBreadth, max: TrackBreadth) -> TrackSize {
        TrackSize::MinMax(Box::new(min), Box::new(max))
    }

    #[test]
    fn auto_repeat_count_fits_or_fulfils() {
        for (space, gap, count) in [
            // n tracks take 30n - 10.
            (Fits(100.), 10., 3),
            (Fits(110.), 10., 4),
            (Fits(5.), 10., 1),
            (Fits(0.), 10., 1),
            (Fulfils(100.), 10., 4),
            (Fulfils(110.), 10., 4),
            (Fulfils(111.), 10., 5),
            (Fulfils(5.), 10., 1),
            (Once, 10., 1),
            (Fulfils(100.), 0., 5),
            // Near a whole number is not rounding.
            (Fits(1999.99), 0., 99),
            (Fulfils(2000.01), 0., 101),
        ] {
            let got = compute_auto_repeat_count(&[], &[px(20.)], &[], space, gap);
            assert_eq!(got, count, "{space:?}, gap {gap}");
        }
    }

    #[test]
    fn auto_repeat_count_leaves_room_for_the_other_tracks() {
        // 10 and 30 beside n patterns of 20 and 5, gap 10: 50 + 45n.
        let count = |space| {
            compute_auto_repeat_count(&[px(10.)], &[px(20.), px(5.)], &[px(30.)], space, 10.)
        };
        assert_eq!(count(Fits(184.)), 2);
        assert_eq!(count(Fits(185.)), 3);
        assert_eq!(count(Fulfils(185.)), 3);
        assert_eq!(count(Fulfils(186.)), 4);
    }

    #[test]
    fn auto_repeat_count_survives_the_rounding_of_a_sum() {
        for size in [33.3_f32, 20.1, 1.1, 7.7] {
            for n in [1_u16, 3, 7, 50, 100, 500] {
                // The layout adds up in f64.
                let sum = (0..n).map(|_| f64::from(size)).sum::<f64>() as f32;
                // As it is, and after a padding was added and taken off.
                let padded = (sum + 20.2) - 20.2;
                for space in [Fits(sum), Fulfils(sum), Fits(padded), Fulfils(padded)] {
                    let got = compute_auto_repeat_count(&[], &[px(size)], &[], space, 0.);
                    assert_eq!(got, usize::from(n), "{space:?}, tracks of {size}");
                }
            }
        }
    }

    #[test]
    fn auto_repeat_count_is_bounded() {
        // A track below 1px counts as 1px: with a gap of 10, n tracks take 11n - 10.
        for (length, size, gap, count) in [
            (100., 0., 0., 100),
            (100., 0., 10., 10),
            (100., 0.001, 0., 100),
            (20_000., 1., 0., 10_000),
        ] {
            for space in [Fits(length), Fulfils(length)] {
                let got = compute_auto_repeat_count(&[], &[px(size)], &[], space, gap);
                assert_eq!(got, count, "{space:?}, tracks of {size}, gap {gap}");
            }
        }
    }

    #[test]
    fn auto_repeat_count_compares_with_the_floor() {
        // Two tracks take 102px as they count, and 101.8px as they are used.
        let count = |space| compute_auto_repeat_count(&[], &[px(0.9)], &[], space, 100.);
        assert_eq!((count(Fits(101.8)), count(Fits(102.))), (1, 2));
    }

    #[test]
    fn auto_repeat_count_resolves_percentages_against_a_definite_size_only() {
        let tenth = TrackBreadth::Percentage(10.);
        let pattern = [px(35.), minmax(tenth.clone(), TrackBreadth::Fr(1.))];
        let or_length = [px(35.), minmax(tenth, TrackBreadth::Length(5.))];
        for (space, flexible, length) in [
            (Fits(100.), 2, 2),
            (FitsMaximum(100.), 1, 2),
            (Fulfils(100.), 1, 3),
        ] {
            let count = |pattern| compute_auto_repeat_count(&[], pattern, &[], space, 0.);
            assert_eq!(
                (count(&pattern), count(&or_length)),
                (flexible, length),
                "{space:?}"
            );
        }
    }

    #[test]
    fn auto_repeat_counts_minmax_with_the_larger_definite_function() {
        use TrackBreadth::{Auto, Fr, Length, Percentage};
        for (track, count) in [
            (minmax(Length(20.), Length(50.)), 2),
            (minmax(Length(50.), Length(20.)), 2),
            (minmax(Percentage(50.), Length(20.)), 2),
            (minmax(Length(25.), Fr(1.)), 4),
            (minmax(Auto, Length(25.)), 4),
            (minmax(Auto, Fr(1.)), 1),
        ] {
            let got =
                compute_auto_repeat_count(&[], std::slice::from_ref(&track), &[], Fits(100.), 0.);
            assert_eq!(got, count, "{track:?}");
        }
    }

    // ---------------------------------------------------------------------------
    // validate_area_rectangles tests
    // ---------------------------------------------------------------------------

    #[test]
    fn validate_area_rectangles_valid() {
        let rows = vec![vec!["a".into(), "a".into()], vec!["b".into(), "c".into()]];
        assert!(validate_area_rectangles(&rows));
    }

    #[test]
    fn validate_area_rectangles_non_rectangular() {
        // "a" forms an L-shape → invalid
        let rows = vec![vec!["a".into(), "a".into()], vec!["a".into(), "b".into()]];
        assert!(!validate_area_rectangles(&rows));
    }

    #[test]
    fn validate_area_rectangles_null_cells() {
        let rows = vec![vec!["a".into(), ".".into()], vec![".".into(), "b".into()]];
        assert!(validate_area_rectangles(&rows));
    }

    #[test]
    fn validate_area_rectangles_empty() {
        let rows: Vec<Vec<String>> = vec![];
        assert!(validate_area_rectangles(&rows));
    }
}
