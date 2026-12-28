//! `IntersectionObserver` API (Intersection Observer §3).
//!
//! Observes visibility changes of elements relative to a root element or viewport.
//!
//! ECS-native model: each observation lives as an `IntersectionObservedBy`
//! component on the observed target entity (carrying, for each observer, what
//! the last update found), so a despawned entity
//! drops its observations automatically. The registry holds the id counter plus
//! the per-observer `IntersectionObserverInit` configuration.

use elidex_ecs::{EcsDom, Entity};
use elidex_plugin::Rect;

/// Geometry source for `gather_observations`: returns the current bounding rect
/// for an entity. Takes `&EcsDom` so it can read layout without aliasing the
/// `&mut EcsDom` write-back borrow.
type RectProvider<'a> = dyn Fn(&EcsDom, Entity) -> Option<Rect> + 'a;

/// A unique identifier for an intersection observer registration.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct IntersectionObserverId(u64);

impl IntersectionObserverId {
    /// Create an ID from a raw u64 value.
    #[must_use]
    pub fn from_raw(id: u64) -> Self {
        Self(id)
    }

    /// Get the raw u64 value.
    #[must_use]
    pub fn raw(self) -> u64 {
        self.0
    }
}

/// Options for creating an `IntersectionObserver`.
#[derive(Debug, Clone, Default)]
pub struct IntersectionObserverInit {
    /// The root element (None = viewport).
    pub root: Option<Entity>,
    /// Root margin (CSS margin syntax, e.g. "10px 20px").
    pub root_margin: String,
    /// Thresholds at which to trigger (0.0 to 1.0), in any order.
    pub threshold: Vec<f64>,
}

/// An intersection observation entry (Intersection Observer §2.3 `IntersectionObserverEntry`).
#[derive(Debug, Clone)]
pub struct IntersectionObserverEntry {
    /// The observed element.
    pub target: Entity,
    /// The intersection ratio (0.0 to 1.0).
    pub intersection_ratio: f64,
    /// Whether the target is intersecting.
    pub is_intersecting: bool,
    /// `boundingClientRect`: the target's bounding rect (zero-size for a
    /// box-less / unrendered target).
    pub bounding_client_rect: Rect,
    /// `intersectionRect`: target ∩ root-with-margin (zero when disjoint).
    pub intersection_rect: Rect,
    /// `rootBounds`: the root intersection rect with `rootMargin` applied.
    /// `None` only for the cross-origin implicit-root case (deferred slot
    /// `#11-intersection-observer-cross-origin-rootbounds`); same-origin
    /// always reports the rect.
    pub root_bounds: Option<Rect>,
}

/// A single observation on a node (one per observer watching this entity).
#[derive(Debug, Clone)]
struct IntersectionObservation {
    observer: IntersectionObserverId,
    /// What the last update found, `None` before the first one. The specification
    /// starts with the index -1, which no update finds, so the first update
    /// always differs.
    previous: Option<Crossing>,
}

/// What an update compares with the previous one to decide if it queues an entry:
/// `previousThresholdIndex` and `previousIsIntersecting` of an
/// `IntersectionObserverRegistration` (Intersection Observer §3.1.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Crossing {
    threshold_index: usize,
    is_intersecting: bool,
}

impl Crossing {
    /// Intersection Observer §3.2.10 step 13: the index of the first threshold
    /// greater than the ratio, or the length of the list.
    /// [`IntersectionObserverRegistry::register`] has sorted `thresholds`.
    fn new(ratio: f64, is_intersecting: bool, thresholds: &[f64]) -> Self {
        Self {
            threshold_index: thresholds
                .iter()
                .position(|&t| t > ratio)
                .unwrap_or(thresholds.len()),
            is_intersecting,
        }
    }
}

/// Per-node component listing the intersection observers watching this entity.
/// Dropped automatically when the entity is despawned.
#[derive(Debug, Default)]
struct IntersectionObservedBy(Vec<IntersectionObservation>);

/// Internal per-observer config — pairs the user-supplied
/// [`IntersectionObserverInit`] with its pre-parsed `rootMargin`
/// shorthand.  `rootMargin` is parsed once at `register` time so
/// `gather_observations` (a per-frame hot path) does not re-split +
/// re-parse the string for every observed target.
#[derive(Debug)]
struct RegisteredObserver {
    init: IntersectionObserverInit,
    parsed_root_margin: [MarginComponent; 4],
}

/// Registry for active intersection observers.
#[derive(Debug, Default)]
pub struct IntersectionObserverRegistry {
    next_id: u64,
    observers: std::collections::HashMap<IntersectionObserverId, RegisteredObserver>,
}

impl IntersectionObserverRegistry {
    /// Create a new empty registry.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Register a new intersection observer, returning its ID.
    ///
    /// Cache the parsed root margin for subsequent observations. Intersection
    /// Observer §3.2.1 step 3 requires a SyntaxError if parsing fails.
    ///
    /// # Errors
    ///
    /// Returns `Err(RootMarginParseError)` if `init.root_margin`
    /// contains an unrecognised unit (`em` / `vh` / etc.), a
    /// non-finite numeric, or more than 4 whitespace-split components.
    /// The host wraps this in an interface-scoped `SyntaxError`
    /// thrown from the JS constructor.
    pub fn register(
        &mut self,
        mut init: IntersectionObserverInit,
    ) -> Result<IntersectionObserverId, RootMarginParseError> {
        let parsed_root_margin = parse_root_margin(&init.root_margin)?;
        // Intersection Observer §3.2.1 steps 7 and 8: sort the thresholds, and
        // append zero to an empty list.
        init.threshold.sort_by(f64::total_cmp);
        if init.threshold.is_empty() {
            init.threshold = vec![0.0];
        }
        let id = IntersectionObserverId(self.next_id);
        self.next_id += 1;
        self.observers.insert(
            id,
            RegisteredObserver {
                init,
                parsed_root_margin,
            },
        );
        Ok(id)
    }

    /// Start observing a target (Intersection Observer §2.2 `observe(target)`).
    /// Re-observing the same target is a no-op.
    pub fn observe(&mut self, dom: &mut EcsDom, id: IntersectionObserverId, target: Entity) {
        // Ignore observe for an id with no init config (e.g. unregistered):
        // a stale `IntersectionObservedBy` would be scanned each gather but
        // never delivered (gather skips missing init). Restores the
        // pre-refactor registry-lookup guard.
        if !self.observers.contains_key(&id) {
            return;
        }
        if let Ok(mut comp) = dom.world_mut().get::<&mut IntersectionObservedBy>(target) {
            if !comp.0.iter().any(|o| o.observer == id) {
                comp.0.push(IntersectionObservation {
                    observer: id,
                    previous: None,
                });
            }
            return;
        }
        let _ = dom.world_mut().insert_one(
            target,
            IntersectionObservedBy(vec![IntersectionObservation {
                observer: id,
                previous: None,
            }]),
        );
    }

    /// Stop observing a specific target (Intersection Observer §2.2 `unobserve(target)`).
    pub fn unobserve(&mut self, dom: &mut EcsDom, id: IntersectionObserverId, target: Entity) {
        let mut now_empty = false;
        if let Ok(mut comp) = dom.world_mut().get::<&mut IntersectionObservedBy>(target) {
            comp.0.retain(|o| o.observer != id);
            now_empty = comp.0.is_empty();
        }
        if now_empty {
            let _ = dom.world_mut().remove_one::<IntersectionObservedBy>(target);
        }
    }

    /// Stop observing all targets for this observer (Intersection Observer §2.2 `disconnect()`).
    pub fn disconnect(&mut self, dom: &mut EcsDom, id: IntersectionObserverId) {
        let mut emptied: Vec<Entity> = Vec::new();
        for (entity, comp) in &mut dom
            .world_mut()
            .query::<(Entity, &mut IntersectionObservedBy)>()
        {
            comp.0.retain(|o| o.observer != id);
            if comp.0.is_empty() {
                emptied.push(entity);
            }
        }
        for entity in emptied {
            let _ = dom.world_mut().remove_one::<IntersectionObservedBy>(entity);
        }
    }

    /// Remove the observer entirely (drops its registrations and config).
    pub fn unregister(&mut self, dom: &mut EcsDom, id: IntersectionObserverId) {
        self.disconnect(dom, id);
        self.observers.remove(&id);
    }

    /// Drop the registry-internal bookkeeping for an observer whose JS wrapper
    /// was GC-collected (binding row swept). Dom-free: a GC-collected observer is
    /// guaranteed non-observing (its observation components are already gone), so
    /// no target-list scrub is needed — mirrors the mutation registry's
    /// `clear_pending_records` rationale. Called only from the `gc/prune.rs`
    /// binding-row sweep. Drops the `RegisteredObserver` config
    /// (`IntersectionObserverInit` + parsed rootMargin — the only per-observer
    /// state; observations live on the `IntersectionObservedBy` components,
    /// already gone); `next_id` stays monotonic.
    ///
    /// **Internal VM-integration helper — not a supported public API** (hence
    /// `#[doc(hidden)]`). The GC-only precondition — the observer is already
    /// proven collected (non-observing + non-pending) — is the caller's
    /// obligation; call only from the `gc/prune.rs` binding-row sweep.
    #[doc(hidden)]
    pub fn retire_collected(&mut self, id: IntersectionObserverId) {
        self.observers.remove(&id);
    }

    /// Number of retained per-observer configs. VM-integration + test oracle for
    /// the GC-sweep [`Self::retire_collected`] retirement — `observers` has no
    /// public reader. `#[doc(hidden)]` (not part of the supported API surface),
    /// mirroring the mutation registry's `clear_pending_records` VM-integration
    /// marking.
    #[doc(hidden)]
    #[must_use]
    pub fn observers_len(&self) -> usize {
        self.observers.len()
    }

    /// Scrub retained explicit-root `Entity` references in every
    /// registered observer's [`IntersectionObserverInit::root`], reverting
    /// them to `None` (implicit viewport).  Called by the embedder at
    /// `Vm::unbind` time so a retained `IntersectionObserver` from the
    /// previous DOM does not alias an unrelated entity in the rebound
    /// `EcsDom`'s recycled index space (entity index spaces are shared
    /// across `EcsDom::new()` worlds — see `Vm::unbind`'s wrapper-store
    /// retain).  The slot eventually subsumed by the world_id
    /// discriminator (`#11-wrapper-cache-cross-dom-discriminator`);
    /// until then this scrub mirrors the per-site pattern used by
    /// `MutationObserverRegistry::clear_pending_records` and the
    /// listener-store retain in `HostData`.
    /// ⚠ SUPERSEDED 2026-06-30: world_id retracted → agent-scoped EcsDom World
    /// (PR #434 `docs/plans/2026-06-agent-scoped-ecsdom-world.md` §6); interim
    /// form unchanged until B1.
    pub fn clear_root_entities(&mut self) {
        for reg in self.observers.values_mut() {
            reg.init.root = None;
        }
    }

    /// Gather intersection observations by computing intersection ratios
    /// (Intersection Observer §3.2.10 "Run the Update Intersection Observations
    /// Steps").
    ///
    /// `rect_fn` provides the current bounding rect for an entity, taking
    /// `&EcsDom` so it can read layout without aliasing the `&mut EcsDom`
    /// write-back borrow. `viewport` is the root viewport rect. Returns
    /// `(observer_id, entries)` pairs for the observers with a target whose
    /// threshold index or `isIntersecting` changed.
    pub fn gather_observations(
        &mut self,
        dom: &mut EcsDom,
        rect_fn: &RectProvider<'_>,
        viewport: Rect,
    ) -> Vec<(IntersectionObserverId, Vec<IntersectionObserverEntry>)> {
        // BTreeMap keyed by the monotonic observer id → iteration (and the
        // returned Vec) is in registration order by construction.
        let mut grouped: std::collections::BTreeMap<
            IntersectionObserverId,
            Vec<IntersectionObserverEntry>,
        > = std::collections::BTreeMap::new();
        let mut changes: Vec<(Entity, IntersectionObserverId, Crossing)> = Vec::new();

        // Memoised per-observer (post-rootMargin) root rect.  The
        // root rect + parsed margin vary by observer, not by target,
        // so walking N targets × M observers would otherwise call
        // `apply_root_margin` (and `rect_fn` for the explicit-root
        // case) N×M times per frame.  Lazy-fill so a registry holding
        // M observers with only K actually observing anything pays
        // K × resolve cost, not M.
        let mut resolved_roots: std::collections::HashMap<IntersectionObserverId, Rect> =
            std::collections::HashMap::new();

        // Phase A: read observations + compute ratios (shared borrows only —
        // the `&IntersectionObservedBy` query and `rect_fn`'s layout reads
        // touch disjoint components, so they coexist).
        //
        // A target without a layout box has ratio 0, its boundingClientRect and
        // intersectionRect are zero and isIntersecting is false.
        for (entity, comp) in &mut dom.world().query::<(Entity, &IntersectionObservedBy)>() {
            let maybe_rect = rect_fn(&*dom, entity);
            for obs in &comp.0 {
                let Some(reg) = self.observers.get(&obs.observer) else {
                    continue;
                };
                let root_rect = *resolved_roots.entry(obs.observer).or_insert_with(|| {
                    apply_root_margin(
                        reg.init
                            .root
                            .and_then(|r| rect_fn(&*dom, r))
                            .unwrap_or(viewport),
                        &reg.parsed_root_margin,
                    )
                });
                // `threshold` is canonicalised to `[0.0]` at register time
                // (constructor — see `parse_intersection_observer_init`),
                // so the per-target slice access here is unconditional.
                let thresholds = reg.init.threshold.as_slice();
                // Compute the overlap rect ONCE and derive both the
                // ratio and the spec-mandated `intersectionRect` from
                // it — previously the intersection was computed twice
                // (once for the ratio, once for the entry's
                // `intersectionRect`).  IO §3.2.10 step 11: `isIntersecting`
                // is driven by whether intersection is non-null (edge-
                // adjacent / zero-area overlaps still count), NOT by
                // `ratio > 0`; step 12: a zero-area target reports
                // ratio = 1 when intersecting.
                let (ratio, is_intersecting, bounding_client_rect, intersection_rect) =
                    match maybe_rect {
                        Some(target_rect) => {
                            let inter_opt = target_rect.intersection_inclusive(&root_rect);
                            let is_intersecting = inter_opt.is_some();
                            let inter = inter_opt.unwrap_or_default();
                            let ratio = ratio_from_overlap(
                                target_rect.size.area_f64(),
                                &inter,
                                is_intersecting,
                            );
                            (ratio, is_intersecting, target_rect, inter)
                        }
                        None => (0.0, false, Rect::default(), Rect::default()),
                    };
                // Intersection Observer §3.2.10 step 18: an entry if the index or
                // isIntersecting is not the previous one.
                let crossing = Crossing::new(ratio, is_intersecting, thresholds);
                if obs.previous != Some(crossing) {
                    changes.push((entity, obs.observer, crossing));
                    grouped
                        .entry(obs.observer)
                        .or_default()
                        .push(IntersectionObserverEntry {
                            target: entity,
                            intersection_ratio: ratio,
                            is_intersecting,
                            bounding_client_rect,
                            intersection_rect,
                            root_bounds: Some(root_rect),
                        });
                }
            }
        }

        // Phase B: write back what changed (exclusive borrow; §3.2.10 steps 19 and 20).
        for (entity, observer, crossing) in changes {
            if let Ok(mut comp) = dom.world_mut().get::<&mut IntersectionObservedBy>(entity) {
                if let Some(obs) = comp.0.iter_mut().find(|o| o.observer == observer) {
                    obs.previous = Some(crossing);
                }
            }
        }

        grouped.into_iter().collect()
    }
}

/// Whether `wanted` holds for one of the observed targets. It is given whether an update
/// has queued the first entry of the target.
pub(crate) fn any_target(dom: &EcsDom, wanted: impl Fn(bool) -> bool) -> bool {
    dom.world()
        .query::<&IntersectionObservedBy>()
        .iter()
        .any(|by| by.0.iter().any(|o| wanted(o.previous.is_some())))
}

/// Collect the ids of observers with active targets. Intersection Observer §3.3
/// keeps an observer alive while it has scripting references or observed targets.
/// This query covers the target condition using the per-entity registrations
/// that represent `[[ObservationTargets]]` (§3.1.3).
///
/// This is the GC-keepalive predicate `elidex-js` marshals (S5-3c): an
/// `IntersectionObserver` wrapper stays rooted iff its id is in this set.
/// **Despawn-safe by construction** — a despawned entity's `IntersectionObservedBy`
/// is gone with the entity, so its (observer, target) pair is never scanned.
///
/// Unlike `MutationObserver`, IntersectionObserver has NO second "pending
/// undelivered entries" keepalive clause: its delivery is **synchronous** within
/// `deliver_intersection_observations` (`gather_observations` computes the
/// entries and delivers them in the SAME call), and this
/// registry keeps NO persistent per-observer entry queue that survives a GC-able
/// window between "entry queued" and "delivered". (`takeRecords()` correspondingly
/// returns an empty array — the VM buffers no entries between frames.) Entries
/// are recomputed each frame from the live `IntersectionObservedBy`
/// components, so there is no cross-checkpoint pending state to root.
/// Active-observation membership is the sole keepalive signal.
#[must_use]
pub fn observing_observer_ids(dom: &EcsDom) -> std::collections::HashSet<u64> {
    let mut ids = std::collections::HashSet::new();
    for (_entity, comp) in &mut dom.world().query::<(Entity, &IntersectionObservedBy)>() {
        for obs in &comp.0 {
            ids.insert(obs.observer.raw());
        }
    }
    ids
}

/// Compute the intersection ratio from a pre-resolved target area and
/// overlap rect.  Single canonical formula shared by
/// `gather_observations` (production hot path) and the
/// `#[cfg(test)]` wrapper `compute_intersection_ratio`, so unit
/// tests and production can never diverge.
///
/// IO §3.2.10 step 12: when `target_area == 0` the area-ratio is undefined (0/0);
/// the spec collapses it to `1.0` if the target is intersecting (a
/// zero-area point inside the root is fully visible) and `0.0`
/// otherwise.
fn ratio_from_overlap(target_area: f64, overlap: &Rect, is_intersecting: bool) -> f64 {
    if target_area <= 0.0 {
        return if is_intersecting { 1.0 } else { 0.0 };
    }
    (overlap.size.area_f64() / target_area).clamp(0.0, 1.0)
}

/// Convenience wrapper for unit tests that exercise the ratio formula
/// directly without the surrounding gather machinery.  Delegates to
/// the shared [`ratio_from_overlap`] used by production.
#[cfg(test)]
fn compute_intersection_ratio(target: Rect, root: Rect) -> f64 {
    let inter_opt = target.intersection_inclusive(&root);
    let is_intersecting = inter_opt.is_some();
    let overlap = inter_opt.unwrap_or_default();
    ratio_from_overlap(target.size.area_f64(), &overlap, is_intersecting)
}

/// One component of the parsed root margin. See `apply_root_margin` for its basis.
#[derive(Debug, Clone, Copy)]
enum MarginComponent {
    Px(f32),
    Pct(f32),
}

impl MarginComponent {
    /// Resolve to px against `basis` (root width for left/right, root height
    /// for top/bottom).
    fn resolve(self, basis: f32) -> f32 {
        match self {
            Self::Px(v) => v,
            Self::Pct(p) => basis * p / 100.0,
        }
    }
}

/// Margin parsing failed. Initialization translates this into a SyntaxError
/// (Intersection Observer §3.2.1 step 3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RootMarginParseError {
    /// The offending whitespace-split token (`em`-suffixed value,
    /// numeric `NaN`, unrecognised unit, etc).  Empty string if the
    /// shorthand had too many components.
    pub token: String,
}

impl std::fmt::Display for RootMarginParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.token.is_empty() {
            write!(f, "rootMargin shorthand has too many components (>4)")
        } else {
            write!(
                f,
                "rootMargin token '{}' is not a valid <length-percentage>",
                self.token
            )
        }
    }
}

impl std::error::Error for RootMarginParseError {}

/// Intersection Observer §2.2 accepts percentages and absolute lengths,
/// converting lengths to pixels. This parser accepts only percentages and px.
fn parse_root_margin(raw: &str) -> Result<[MarginComponent; 4], RootMarginParseError> {
    let parse_one = |tok: &str| -> Result<MarginComponent, RootMarginParseError> {
        let invalid = || RootMarginParseError {
            token: tok.to_owned(),
        };
        let parse_finite = |s: &str| -> Result<f32, RootMarginParseError> {
            let n: f32 = s.trim().parse().map_err(|_| invalid())?;
            // Reject NaN / ±Infinity per spec — a margin must be a
            // finite `<length-percentage>`.
            if n.is_finite() {
                Ok(n)
            } else {
                Err(invalid())
            }
        };
        if let Some(num) = tok.strip_suffix('%') {
            Ok(MarginComponent::Pct(parse_finite(num)?))
        } else if let Some(num) = tok.strip_suffix("px") {
            Ok(MarginComponent::Px(parse_finite(num)?))
        } else {
            // The empty token is the empty-string default for an
            // omitted rootMargin — already filtered by
            // `split_whitespace`; any non-empty token without
            // `px` / `%` is an unrecognised unit.
            Err(invalid())
        }
    };
    let toks: Vec<MarginComponent> = raw
        .split_whitespace()
        .map(parse_one)
        .collect::<Result<_, _>>()?;
    // CSS shorthand directions (t/r/b/l = top/right/bottom/left) shadow
    // the function param `raw` plus the per-arm helper bindings; clippy
    // tallies them as five single-char names across the match, but the
    // direction names are the conventional CSS spelling.
    #[allow(clippy::many_single_char_names)]
    let arr = match toks.as_slice() {
        [] => [MarginComponent::Px(0.0); 4],
        [all] => [*all; 4],
        [v, h] => [*v, *h, *v, *h],
        [t, h, b] => [*t, *h, *b, *h],
        [t, r, b, l] => [*t, *r, *b, *l],
        // 5+ tokens is a syntax error (CSS margin shorthand caps at 4).
        _ => {
            return Err(RootMarginParseError {
                token: String::new(),
            });
        }
    };
    Ok(arr)
}

/// Expand `root` outward by the resolved `rootMargin` (top/right/bottom/left)
/// before computing intersections. Intersection Observer §2.2 resolves every
/// percentage against the original width. Here vertical percentages use height.
fn apply_root_margin(root: Rect, margin: &[MarginComponent; 4]) -> Rect {
    let top = margin[0].resolve(root.size.height);
    let right = margin[1].resolve(root.size.width);
    let bottom = margin[2].resolve(root.size.height);
    let left = margin[3].resolve(root.size.width);
    // Negative `rootMargin` is spec-allowed (shrinks the root rect);
    // when the shrink exceeds the root dimension (e.g. `rootMargin:
    // '-100px'` on a 50px root) the naive expansion would yield a
    // negative width/height.  Clamp to 0 — downstream
    // `Rect::intersection_inclusive` assumes `right() = origin.x +
    // width` with non-negative width, and a negative-sized rect
    // would yield incorrect intersection geometry.  A fully
    // shrunk-away root reduces to an empty rect at the shrunk
    // origin, which then never intersects any positive-area target.
    Rect::new(
        root.origin.x - left,
        root.origin.y - top,
        (root.size.width + left + right).max(0.0),
        (root.size.height + top + bottom).max(0.0),
    )
}

#[cfg(test)]
mod tests_core;

#[cfg(test)]
mod tests_keepalive;
