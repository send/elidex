//! Animation engine — manages running animations and transitions.

use std::collections::HashMap;

use crate::instance::{AnimationInstance, AnimationPhase, TransitionInstance};
use crate::parse::KeyframesRule;

use crate::EntityId;

/// Maximum number of concurrent animations per entity to prevent unbounded memory growth.
const MAX_ANIMATIONS_PER_ENTITY: usize = 256;

/// Maximum number of concurrent transitions per entity to prevent unbounded memory growth.
const MAX_TRANSITIONS_PER_ENTITY: usize = 256;

/// Maximum total events emitted per `tick()` call across all entities.
const MAX_EVENTS_PER_TICK: usize = 10_000;

#[derive(Clone, Copy)]
enum SampleTime {
    Delta(f64),
    Document(f64),
}

impl SampleTime {
    fn local(self, start: f64, previous: f64) -> f64 {
        match self {
            Self::Delta(delta) => previous + delta,
            Self::Document(now) => (now - start).max(previous),
        }
    }
}

mod keyframe_index;
mod stylesheets;
use keyframe_index::IndexedRule;
use std::sync::Arc;

/// Inputs captured for one target before this frame's animation publication.
pub struct KeyframeTarget<'a> {
    /// Computed values supplying implicit boundary keyframes.
    pub underlying: Option<&'a HashMap<String, elidex_plugin::CssValue>>,
    /// Line-height basis of vertical-align on this target.
    pub line_height: f32,
    /// References for ordinary length endpoints.
    pub lengths: &'a elidex_plugin::ResolveContext,
    /// References for font-size endpoints, including the flat-tree parent's font.
    pub font_lengths: &'a elidex_plugin::ResolveContext,
    /// Resolve an explicit initial, inherit or unset marker to a computed value.
    pub defaulted: &'a dyn Fn(&str, &elidex_plugin::CssValue) -> elidex_plugin::CssValue,
}

/// Document stylesheet and standalone keyframe definitions.
#[derive(Clone, Debug)]
pub struct AnimationEngine {
    /// Registered `@keyframes` rules by name.
    standalone: Arc<HashMap<String, Arc<IndexedRule>>>,
    stylesheet_rules: Arc<HashMap<String, Arc<IndexedRule>>>,
    sheets: Arc<Vec<stylesheets::SheetCapture>>,
}

impl AnimationEngine {
    /// Create a new animation engine.
    #[must_use]
    pub fn new() -> Self {
        Self {
            standalone: Arc::default(),
            stylesheet_rules: Arc::default(),
            sheets: Arc::default(),
        }
    }

    /// Register a `@keyframes` rule.
    pub fn register_keyframes(&mut self, rule: KeyframesRule) {
        self.register_keyframes_with_registry(rule, None);
    }

    /// Index declared shorthand members from the original grammar, including pending members.
    pub fn register_keyframes_with_registry(
        &mut self,
        rule: KeyframesRule,
        registry: Option<&elidex_plugin::CssPropertyRegistry>,
    ) {
        Arc::make_mut(&mut self.standalone).insert(
            rule.name.clone(),
            Arc::new(IndexedRule::new(rule, registry)),
        );
    }

    /// Look up a `@keyframes` rule by name.
    #[must_use]
    pub fn get_keyframes(&self, name: &str) -> Option<&KeyframesRule> {
        self.indexed_rule(name).map(|entry| &entry.rule)
    }

    fn indexed_rule(&self, name: &str) -> Option<&IndexedRule> {
        self.standalone
            .get(name)
            .or_else(|| self.stylesheet_rules.get(name))
            .map(Arc::as_ref)
    }

    /// Sample only the surrounding declarations of each longhand for this target.
    pub fn keyframe_values_for_target(
        &self,
        name: &str,
        sample: impl Into<crate::instance::KeyframeSample>,
        anim_timing: Option<&crate::timing::TimingFunction>,
        target: &KeyframeTarget<'_>,
    ) -> Vec<(String, elidex_plugin::CssValue)> {
        self.indexed_rule(name).map_or_else(Vec::new, |rule| {
            rule.sample(sample.into(), anim_timing, target)
        })
    }

    /// Retain standalone rules referenced by any live target.
    pub fn prune_unused_keyframes(&mut self, referenced: &std::collections::HashSet<&str>) {
        Arc::make_mut(&mut self.standalone).retain(|name, _| referenced.contains(name.as_str()));
    }
}

/// Ordered CSS effects attached to a single ECS target.
#[derive(Debug)]
pub struct ActiveAnimations {
    /// Document timeline against which these effects were created.
    pub document: EntityId,
    transitions: Vec<TransitionInstance>,
    completed_transitions: HashMap<String, elidex_plugin::CssValue>,
    animations: Vec<AnimationInstance>,
}

impl ActiveAnimations {
    /// Create an empty target for this timeline.
    pub fn new(document: EntityId) -> Self {
        Self {
            document,
            transitions: Vec::new(),
            completed_transitions: HashMap::new(),
            animations: Vec::new(),
        }
    }

    /// Add a transition for an entity.
    ///
    /// Returns any `TransitionCancel` events that must be dispatched for
    /// in-progress transitions that are being replaced by this new transition.
    ///
    /// **Important**: Per CSS Transitions §5.3, when replacing an in-progress
    /// transition, the caller should use the **current animated value** (from
    /// `current_value()`) as the `from` value of the new `TransitionInstance`,
    /// not the original computed value. This ensures smooth reversal.
    /// **Caller responsibility**: the returned cancel events contain entity IDs
    /// that must be validated against the live DOM before dispatch (the entity
    /// may have been destroyed between transition start and replacement).
    #[must_use]
    pub fn add_transition(
        &mut self,
        entity: EntityId,
        transition: TransitionInstance,
    ) -> Vec<(EntityId, AnimationEvent)> {
        let transitions = &mut self.transitions;
        if transitions.len() >= MAX_TRANSITIONS_PER_ENTITY {
            return Vec::new();
        }
        let mut cancel_events = Vec::new();
        // Check for an existing in-progress transition for the same property.
        // Per CSS Transitions §5.3, replacing a running transition fires
        // transitioncancel on the old transition.
        transitions.retain(|t| {
            if t.property != transition.property {
                return true;
            }
            push_transition_cancellation(&mut cancel_events, entity, t);
            false
        });
        self.completed_transitions.remove(&transition.property);
        transitions.push(transition);
        cancel_events
    }

    /// Add an animation instance for an entity.
    ///
    /// Drops the animation with a warning if the entity already has
    /// 256 animations, preventing unbounded growth.
    pub fn add_animation(&mut self, entity: EntityId, animation: AnimationInstance) {
        let anims = &mut self.animations;
        if anims.len() >= MAX_ANIMATIONS_PER_ENTITY {
            #[cfg(debug_assertions)]
            eprintln!(
                "elidex-css-anim: animation limit ({MAX_ANIMATIONS_PER_ENTITY}) reached for entity {entity}, dropping new animation"
            );
            return;
        }
        anims.push(animation);
    }

    /// Advance all animations/transitions by `dt` seconds.
    ///
    /// Returns a list of (entity, `event_type`) pairs for events that should
    /// be dispatched (e.g., `transitionend`, `animationend`).
    pub fn tick(
        &mut self,
        entity: EntityId,
        dt: f64,
        events: &mut Vec<(EntityId, AnimationEvent)>,
    ) {
        if !dt.is_finite() || dt < 0.0 {
            return;
        }
        self.sample(entity, SampleTime::Delta(dt), events);
    }

    /// Sample against absolute document time, resolving newly activated effects once.
    pub fn sample_at(
        &mut self,
        entity: EntityId,
        time: f64,
        events: &mut Vec<(EntityId, AnimationEvent)>,
    ) {
        if !time.is_finite() || time < 0.0 {
            return;
        }
        self.sample(entity, SampleTime::Document(time), events);
    }

    fn sample(
        &mut self,
        entity: EntityId,
        time: SampleTime,
        events: &mut Vec<(EntityId, AnimationEvent)>,
    ) {
        Self::tick_transitions(entity, &mut self.transitions, time, events);
        Self::tick_animations(entity, &mut self.animations, time, events);
        self.finish_sample();
    }

    fn finish_sample(&mut self) {
        for completed in self
            .transitions
            .extract_if(.., |t| t.finished && t.end_event_dispatched)
        {
            self.completed_transitions
                .insert(completed.property, completed.to);
        }
        self.animations.retain(should_retain_animation);
    }

    /// CSS Transitions 1 §3: reconcile running and completed endpoints before
    /// deciding whether this style change starts a transition on the property.
    pub fn transition_before_change(
        &mut self,
        entity: EntityId,
        property: &str,
        before: elidex_plugin::CssValue,
        after: &elidex_plugin::CssValue,
        style: &crate::style::AnimStyle,
        events: &mut Vec<(EntityId, AnimationEvent)>,
    ) -> Option<elidex_plugin::CssValue> {
        let matched = crate::detection::find_transition_index(&style.transition_property, property);
        let can_start = matched
            .and_then(|index| crate::detection::positive_timing(style, index))
            .is_some();
        if matched.is_some() && self.completed_transitions.get(property) == Some(after) {
            return None;
        }
        let before = self
            .completed_transitions
            .remove(property)
            .unwrap_or(before);
        let Some(index) = self.transitions.iter().position(|t| t.property == property) else {
            return can_start.then_some(before);
        };
        let transition = &self.transitions[index];
        if matched.is_some() && transition.end_value() == after {
            return None;
        }
        let current = transition.current_value().unwrap_or(before);
        if can_start
            && &current != after
            && crate::interpolate::transitionable_pair(property, &current, after)
        {
            return Some(current);
        }
        let outgoing = self.transitions.remove(index);
        push_transition_cancellation(events, entity, &outgoing);
        None
    }

    /// Completed endpoints participate in the next style change even after
    /// all effects on this target have stopped needing animation frames.
    pub fn has_transition_history(&self) -> bool {
        !self.completed_transitions.is_empty()
    }

    /// Tick all transitions, emitting transition events.
    fn tick_transitions(
        entity: EntityId,
        transitions: &mut [TransitionInstance],
        time: SampleTime,
        events: &mut Vec<(EntityId, AnimationEvent)>,
    ) {
        for trans in transitions {
            if trans.finished {
                continue;
            }
            trans.elapsed = time.local(trans.start_time, trans.elapsed);

            // CSS Transitions 2 §5.1: interval start for a single forward transition.
            let delay_elapsed = f64::from(-trans.delay)
                .min(f64::from(trans.duration))
                .max(0.0);

            // Dispatch transitionrun once — fired when the transition is
            // first ticked (CSS Transitions 2 §5.1, leaving idle).
            if !trans.run_event_dispatched {
                trans.run_event_dispatched = true;
                push_transition_event(
                    events,
                    entity,
                    TransitionEventKind::Run,
                    trans,
                    delay_elapsed,
                );
            }

            let active_time = trans.elapsed - f64::from(trans.delay);

            // Dispatch transitionstart when the delay phase ends
            // (active_time >= 0), i.e., the transition is actually running.
            if active_time >= 0.0 && !trans.start_event_dispatched {
                trans.start_event_dispatched = true;
                push_transition_event(
                    events,
                    entity,
                    TransitionEventKind::Start,
                    trans,
                    delay_elapsed,
                );
            }

            if crate::time::reached_end(
                trans.elapsed,
                trans.delay,
                active_time,
                f64::from(trans.duration),
            ) {
                trans.finished = true;
                if !trans.end_event_dispatched {
                    trans.end_event_dispatched = true;
                    push_transition_event(
                        events,
                        entity,
                        TransitionEventKind::End,
                        trans,
                        f64::from(trans.duration),
                    );
                }
            }
        }
    }

    /// Tick all animations, emitting animation events.
    fn tick_animations(
        entity: EntityId,
        animations: &mut [AnimationInstance],
        time: SampleTime,
        events: &mut Vec<(EntityId, AnimationEvent)>,
    ) {
        use AnimationEventKind::{End, Iteration, Start};
        use AnimationPhase::{Active, After, Before};

        for anim in animations {
            if let SampleTime::Document(now) = time {
                anim.start_time.get_or_insert(now);
            }
            let Some(origin) = anim.start_time else {
                continue;
            };
            let paused = anim.play_state() == crate::style::PlayState::Paused;
            if !paused {
                anim.elapsed = time.local(origin, anim.elapsed);
            }
            let active_time = anim.elapsed - f64::from(anim.delay());
            let total = anim.active_duration();
            let phase = if active_time < 0.0 {
                AnimationPhase::Before
            } else if anim.reached_active_end(active_time, total) {
                AnimationPhase::After
            } else {
                AnimationPhase::Active(anim.current_iteration(active_time))
            };
            let previous = anim.last_frame_phase.as_ref().unwrap_or(&Before);
            let timing_edit = anim.timing_edit.take();
            // CSS Animations 2 §5.1 compares consecutive sampled phases. The
            // elapsed time for a skipped iteration is the last crossed boundary.
            let start = f64::from(-anim.delay()).clamp(0.0, total);
            let mut emit = |kind, elapsed_time: f64, local_boundary: f64| {
                if events.len() >= MAX_EVENTS_PER_TICK {
                    return;
                }
                let boundary = origin + local_boundary.max(0.0);
                // VM-defined scheduling for timing edits. A boundary crossed by
                // the edit occurred at the edit instant. Its payload still uses
                // CSS Animations 2 §5.1 interval time, including on a reverse crossing.
                let scheduled = match timing_edit {
                    Some(edit) if paused || boundary > origin + anim.elapsed => edit,
                    Some(edit) => boundary.max(edit),
                    None => boundary,
                };
                events.push((
                    entity,
                    AnimationEvent::Animation(AnimationEventData {
                        kind,
                        list_position: anim.list_position,
                        instance: anim.id,
                        scheduled: Some(scheduled),
                        name: anim.name().to_string(),
                        elapsed_time,
                    }),
                ));
            };
            let delay = f64::from(anim.delay());
            match (previous, &phase) {
                (Before, Active(_)) => emit(Start, start, delay + start),
                (Before, After) => {
                    emit(Start, start, delay + start);
                    emit(End, total, delay + total);
                }
                (Active(_), After) => emit(End, total, delay + total),
                (Active(_), Before) => emit(End, start, delay + start),
                (After, Active(_)) => emit(Start, total, delay + total),
                (After, Before) => {
                    emit(Start, total, delay + total);
                    emit(End, start, delay + start);
                }
                (Active(old), Active(new)) if old != new => {
                    let (elapsed, local) = new.boundary(anim.duration(), anim.delay(), old > new);
                    emit(Iteration, elapsed, local);
                }
                _ => {}
            }
            anim.last_frame_phase = Some(phase);
        }
    }

    /// Apply current positional longhands to survivors and publish them in CSS composite order.
    pub fn update_animation_properties(
        &mut self,
        style: &crate::style::AnimStyle,
        time: Option<f64>,
    ) {
        for anim in &mut self.animations {
            // An unchanged slot also identifies a particular occurrence of a repeated name.
            let position = if style
                .animation_name
                .get(anim.list_position)
                .is_some_and(|name| name.as_deref() == Some(anim.name()))
            {
                anim.list_position
            } else if let Some(index) = style
                .animation_name
                .iter()
                .position(|name| name.as_deref() == Some(anim.name()))
            {
                index
            } else {
                continue;
            };
            let Some(spec) = style.animation_spec(position) else {
                continue;
            };
            if spec != anim.spec {
                anim.timing_edit = time;
            }
            if anim.play_state() == crate::style::PlayState::Paused
                && spec.play_state != anim.play_state()
            {
                anim.start_time = time.map(|now| now - anim.elapsed);
            }
            anim.list_position = position;
            anim.spec = spec;
        }
        self.animations.sort_by_key(|anim| anim.list_position);
    }

    /// Ordered transitions on the target.
    pub fn active_transitions(&self) -> &[TransitionInstance] {
        &self.transitions
    }

    /// Ordered animations on the target.
    pub fn active_animations(&self) -> &[AnimationInstance] {
        &self.animations
    }

    /// Includes retained fill and paused effects.
    pub fn has_active(&self) -> bool {
        !self.transitions.is_empty() || !self.animations.is_empty()
    }

    /// Whether the sample at a later time can differ from the last one: an effect runs, has
    /// no sample yet, or had its timing edited. A paused or filled effect then needs one more
    /// comparison. While this is false a page may keep the styles that hold the last sample.
    pub fn needs_frame_sample(&self) -> bool {
        self.has_running()
            || self
                .animations
                .iter()
                .any(|a| a.last_frame_phase.is_none() || a.timing_edit.is_some())
    }

    /// Whether one more style pass, with nothing written since the last one, can give this
    /// target other styles or effects: at a later time ([`Self::needs_frame_sample`]), or
    /// because `style`, that of the target, can start a transition beside an animation that
    /// stands still. The start of a transition compares the published style, which holds the
    /// sample of the animation, with the cascaded one, which does not. The answer is per
    /// target, whatever the properties are.
    pub fn next_pass_can_differ(&self, style: Option<&crate::style::AnimStyle>) -> bool {
        self.needs_frame_sample()
            || !self.animations.is_empty()
                && style.is_some_and(|style| {
                    let none = crate::style::TransitionProperty::None;
                    style
                        .transition_property
                        .iter()
                        .enumerate()
                        .any(|(index, property)| {
                            *property != none
                                && crate::detection::positive_timing(style, index).is_some()
                        })
                })
    }

    /// Whether advancing playback time can change this target.
    pub fn has_running(&self) -> bool {
        self.transitions.iter().any(|t| !t.finished)
            || self
                .animations
                .iter()
                .any(|a| !a.is_finished() && a.play_state() != crate::style::PlayState::Paused)
    }

    /// Cancel all running animations for an entity, emitting `animationcancel` events.
    ///
    /// Returns cancel events for animations sampled before or within their active interval. Used when
    /// `display: none` is set or `animation-name` changes.
    #[must_use]
    pub fn cancel_animations(&mut self, entity: EntityId) -> Vec<(EntityId, AnimationEvent)> {
        self.cancel_matching(entity, |_| true)
    }

    /// Capture cancellation before the target is removed or stops generating CSS effects.
    pub fn cancel_all(&mut self, entity: EntityId) -> Vec<(EntityId, AnimationEvent)> {
        self.completed_transitions.clear();
        let mut events = self.cancel_animations(entity);
        for trans in self.transitions.drain(..) {
            push_transition_cancellation(&mut events, entity, &trans);
        }
        events
    }

    /// Cancel animations by name for an entity, emitting `animationcancel` events.
    ///
    /// Only cancels animations whose name is in `names_to_cancel`. Returns cancel
    /// events. Animations not in the set are retained.
    #[must_use]
    pub fn cancel_animations_by_name(
        &mut self,
        entity: EntityId,
        names_to_cancel: &std::collections::HashSet<&str>,
    ) -> Vec<(EntityId, AnimationEvent)> {
        self.cancel_matching(entity, |anim| names_to_cancel.contains(anim.name()))
    }

    fn cancel_matching(
        &mut self,
        entity: EntityId,
        matches: impl Fn(&AnimationInstance) -> bool,
    ) -> Vec<(EntityId, AnimationEvent)> {
        let mut events = Vec::new();
        self.animations.retain(|anim| {
            if !matches(anim) {
                return true;
            }
            if matches!(
                anim.last_frame_phase,
                Some(AnimationPhase::Before | AnimationPhase::Active(_))
            ) {
                let elapsed_time =
                    (anim.elapsed - f64::from(anim.delay())).clamp(0.0, anim.active_duration());
                events.push((
                    entity,
                    AnimationEvent::Animation(AnimationEventData {
                        kind: AnimationEventKind::Cancel,
                        list_position: anim.list_position,
                        instance: anim.id,
                        scheduled: None,
                        name: anim.name().to_owned(),
                        elapsed_time,
                    }),
                ));
            }
            false
        });
        events
    }
}

fn push_transition_cancellation(
    events: &mut Vec<(EntityId, AnimationEvent)>,
    entity: EntityId,
    transition: &TransitionInstance,
) {
    // CSS Transitions 2 §5.1: cancellation requires a sampled non-idle, non-after phase.
    if !transition.run_event_dispatched || transition.finished {
        return;
    }
    let elapsed = (transition.elapsed - f64::from(transition.delay))
        .clamp(0.0, f64::from(transition.duration));
    push_transition_event(
        events,
        entity,
        TransitionEventKind::Cancel,
        transition,
        elapsed,
    );
}

/// Push a transition event to the events list.
fn push_transition_event(
    events: &mut Vec<(EntityId, AnimationEvent)>,
    entity: EntityId,
    kind: TransitionEventKind,
    instance: &TransitionInstance,
    elapsed_time: f64,
) {
    if kind != TransitionEventKind::Cancel && events.len() >= MAX_EVENTS_PER_TICK {
        return;
    }
    events.push((
        entity,
        AnimationEvent::Transition(TransitionEventData {
            kind,
            property: instance.property.clone(),
            generation: instance.generation,
            instance: instance.id,
            scheduled: match kind {
                TransitionEventKind::Run => Some(instance.start_time),
                TransitionEventKind::Cancel => None,
                _ => {
                    Some(instance.start_time + (f64::from(instance.delay) + elapsed_time).max(0.0))
                }
            },
            elapsed_time,
        }),
    ));
}

/// Returns `true` if the animation should be kept in the active list.
fn should_retain_animation(a: &AnimationInstance) -> bool {
    if !a.is_finished() {
        return true;
    }
    // Keep animations that need to hold their fill value.
    matches!(
        a.fill_mode(),
        crate::style::AnimationFillMode::Forwards | crate::style::AnimationFillMode::Both
    )
}

impl Default for AnimationEngine {
    fn default() -> Self {
        Self::new()
    }
}

/// An animation/transition event to be dispatched to the DOM.
#[derive(Clone, Debug, PartialEq)]
pub enum AnimationEvent {
    /// A CSS transition event.
    Transition(TransitionEventData),
    /// A CSS animation event.
    Animation(AnimationEventData),
}

/// Data for a CSS transition event.
#[derive(Clone, Debug, PartialEq)]
pub struct TransitionEventData {
    /// Originating instance.
    pub instance: crate::instance::EffectId,
    /// Creation generation of the originating transition.
    pub generation: u64,
    /// Scheduled time in the originating document.
    pub scheduled: Option<f64>,
    /// The kind of transition event.
    pub kind: TransitionEventKind,
    /// The property being transitioned.
    pub property: String,
    /// Elapsed time in seconds at the point the event fires.
    pub elapsed_time: f64,
}

/// The kind of a CSS transition event.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum TransitionEventKind {
    /// `transitionrun` — fired when a transition is queued (before delay).
    Run,
    /// `transitionstart` — fired when the delay phase ends.
    Start,
    /// `transitionend` — fired when the transition completes.
    End,
    /// `transitioncancel` — fired when a transition is cancelled.
    Cancel,
}

/// Data for a CSS animation event.
#[derive(Clone, Debug, PartialEq)]
pub struct AnimationEventData {
    /// Originating instance.
    pub instance: crate::instance::EffectId,
    /// Position of the originating effect in animation-name.
    pub list_position: usize,
    /// Scheduled time in the originating document.
    pub scheduled: Option<f64>,
    /// The kind of animation event.
    pub kind: AnimationEventKind,
    /// The `@keyframes` name.
    pub name: String,
    /// Elapsed time in seconds at the point the event fires.
    pub elapsed_time: f64,
}

/// The kind of a CSS animation event.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum AnimationEventKind {
    /// `animationstart` — fired when the animation starts (after delay).
    Start,
    /// `animationend` — fired when the animation completes.
    End,
    /// `animationiteration` — fired at iteration boundaries.
    Iteration,
    /// `animationcancel` — fired when an animation is aborted
    /// (e.g., display:none, animation-name change).
    Cancel,
}

#[cfg(test)]
#[path = "engine_tests.rs"]
mod tests;
