//! Animation engine — manages running animations and transitions.

use std::collections::HashMap;

use crate::instance::{AnimationInstance, TransitionInstance};
use crate::parse::KeyframesRule;

use crate::EntityId;

/// Maximum number of concurrent animations per entity to prevent unbounded memory growth.
const MAX_ANIMATIONS_PER_ENTITY: usize = 256;

/// Maximum number of concurrent transitions per entity to prevent unbounded memory growth.
const MAX_TRANSITIONS_PER_ENTITY: usize = 256;

/// Maximum total events emitted per `tick()` call across all entities.
const MAX_EVENTS_PER_TICK: usize = 10_000;

/// Cap iteration events per tick to prevent billions of events when dt is
/// very large relative to duration.
const MAX_ITERATION_EVENTS_PER_TICK: u32 = 1000;

mod keyframe_index;
mod stylesheets;
use keyframe_index::IndexedRule;
use std::sync::Arc;

/// Inputs captured for one target before this frame's animation publication.
pub struct KeyframeTarget<'a> {
    /// Computed values supplying implicit boundary keyframes.
    pub underlying: Option<&'a HashMap<String, elidex_plugin::CssValue>>,
    /// References for ordinary length endpoints.
    pub lengths: &'a elidex_plugin::ResolveContext,
    /// References for font-size endpoints, including the flat-tree parent's font.
    pub font_lengths: &'a elidex_plugin::ResolveContext,
    /// Resolve an explicit initial, inherit or unset marker to a computed value.
    pub defaulted: &'a dyn Fn(&str, &elidex_plugin::CssValue) -> elidex_plugin::CssValue,
}

/// Document stylesheet and standalone keyframe definitions.
#[derive(Debug)]
pub struct AnimationEngine {
    /// Registered `@keyframes` rules by name.
    standalone: HashMap<String, IndexedRule>,
    stylesheet_rules: HashMap<String, Arc<IndexedRule>>,
    sheets: Vec<stylesheets::SheetCapture>,
}

impl AnimationEngine {
    /// Create a new animation engine.
    #[must_use]
    pub fn new() -> Self {
        Self {
            standalone: HashMap::new(),
            stylesheet_rules: HashMap::new(),
            sheets: Vec::new(),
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
        self.standalone
            .insert(rule.name.clone(), IndexedRule::new(rule, registry));
    }

    /// Look up a `@keyframes` rule by name.
    #[must_use]
    pub fn get_keyframes(&self, name: &str) -> Option<&KeyframesRule> {
        self.indexed_rule(name).map(|entry| &entry.rule)
    }

    fn indexed_rule(&self, name: &str) -> Option<&IndexedRule> {
        self.standalone
            .get(name)
            .or_else(|| self.stylesheet_rules.get(name).map(Arc::as_ref))
    }

    /// Sample only the surrounding declarations of each longhand for this target.
    pub fn keyframe_values_for_target(
        &self,
        name: &str,
        progress: f64,
        anim_timing: Option<&crate::timing::TimingFunction>,
        target: &KeyframeTarget<'_>,
    ) -> Vec<(String, elidex_plugin::CssValue)> {
        #[allow(clippy::cast_possible_truncation)]
        let progress = progress.clamp(0.0, 1.0) as f32;
        self.indexed_rule(name)
            .map_or_else(Vec::new, |rule| rule.sample(progress, anim_timing, target))
    }

    /// Retain standalone rules referenced by any live target.
    pub fn prune_unused_keyframes(&mut self, referenced: &std::collections::HashSet<&str>) {
        self.standalone
            .retain(|name, _| referenced.contains(name.as_str()));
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
            if !t.finished {
                push_transition_cancellation(&mut cancel_events, entity, t);
            }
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
        Self::tick_transitions(entity, &mut self.transitions, dt, events);
        Self::tick_animations(entity, &mut self.animations, dt, events);
        self.finish_sample();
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
        for trans in &mut self.transitions {
            let delta = (time - trans.start_time - trans.elapsed).max(0.0);
            Self::tick_transitions(entity, std::slice::from_mut(trans), delta, events);
        }
        for anim in &mut self.animations {
            let start = *anim.start_time.get_or_insert(time);
            let delta = (time - start - anim.elapsed).max(0.0);
            Self::tick_animations(entity, std::slice::from_mut(anim), delta, events);
        }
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
        properties: &[crate::style::TransitionProperty],
        events: &mut Vec<(EntityId, AnimationEvent)>,
    ) -> Option<elidex_plugin::CssValue> {
        let matches = crate::detection::find_transition_index(properties, property).is_some();
        if matches && self.completed_transitions.get(property) == Some(after) {
            return None;
        }
        let before = self
            .completed_transitions
            .remove(property)
            .unwrap_or(before);
        let Some(index) = self.transitions.iter().position(|t| t.property == property) else {
            return matches.then_some(before);
        };
        let transition = &self.transitions[index];
        if matches && transition.end_value() == after {
            return None;
        }
        let current = transition.current_value().unwrap_or(before);
        if matches && &current != after {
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
        dt: f64,
        events: &mut Vec<(EntityId, AnimationEvent)>,
    ) {
        for trans in transitions {
            if events.len() >= MAX_EVENTS_PER_TICK {
                break;
            }
            if trans.finished {
                continue;
            }
            trans.elapsed += dt;

            // CSS Transitions L2 §6.1: elapsedTime = max(min(-delay, duration), 0).
            let delay_elapsed = f64::from(-trans.delay)
                .min(f64::from(trans.duration))
                .max(0.0);

            // Dispatch transitionrun once — fired when the transition is
            // first ticked (CSS Transitions §6.1).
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

            if active_time >= f64::from(trans.duration) {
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
        dt: f64,
        events: &mut Vec<(EntityId, AnimationEvent)>,
    ) {
        for anim in animations {
            if events.len() >= MAX_EVENTS_PER_TICK {
                break;
            }
            if anim.start_time.is_none()
                || anim.finished
                || anim.play_state == crate::style::PlayState::Paused
            {
                continue;
            }
            anim.elapsed += dt;
            let active_time = anim.elapsed - f64::from(anim.delay());
            if active_time < 0.0 {
                continue;
            }

            Self::emit_animation_start(entity, anim, events);

            let total = Self::total_active_duration(anim);

            Self::emit_iteration_events(entity, anim, active_time, total, events);

            Self::check_animation_end(entity, anim, active_time, total, events);
        }
    }

    /// Emit `animationstart` when the delay phase ends.
    /// For negative delays, the animation starts partway into the active phase,
    /// so `elapsedTime = min(|delay|, active_duration)`. Per CSS Animations L1 §4.3.2.
    fn emit_animation_start(
        entity: EntityId,
        anim: &mut AnimationInstance,
        events: &mut Vec<(EntityId, AnimationEvent)>,
    ) {
        if anim.start_event_dispatched {
            return;
        }
        anim.start_event_dispatched = true;
        // CSS Animations L1 §4.2: elapsedTime = max(min(-delay, active_duration), 0).
        let active_duration = Self::total_active_duration(anim);
        let start_elapsed = f64::from(-anim.delay()).min(active_duration).max(0.0);
        events.push((
            entity,
            AnimationEvent::Animation(AnimationEventData {
                kind: AnimationEventKind::Start,
                list_position: anim.list_position,
                instance: anim.id,
                scheduled: anim
                    .start_time
                    .map(|start| start + (f64::from(anim.delay()) + start_elapsed).max(0.0)),
                name: anim.name().to_string(),
                elapsed_time: start_elapsed,
            }),
        ));
    }

    /// Detect iteration changes and emit `animationiteration` events.
    fn emit_iteration_events(
        entity: EntityId,
        anim: &mut AnimationInstance,
        active_time: f64,
        total: f64,
        events: &mut Vec<(EntityId, AnimationEvent)>,
    ) {
        let dur = f64::from(anim.duration());
        if dur <= 0.0 || total <= 0.0 {
            return;
        }
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let new_iteration = if active_time >= total {
            // Completion emits end at the last boundary, once.
            (total / dur).ceil() - 1.0
        } else {
            (active_time / dur).floor()
        }
        .min(f64::from(u32::MAX)) as u32;
        if new_iteration <= anim.current_iteration {
            return;
        }
        // Cap iteration events per tick to prevent DoS from large dt values.
        // Per CSS Animations L1 §4.6, all iterations should fire events;
        // this is a pragmatic limit for safety.
        let emit_start = new_iteration
            .saturating_sub(MAX_ITERATION_EVENTS_PER_TICK - 1)
            .max(anim.current_iteration + 1);
        let emit_end = new_iteration.min(emit_start.saturating_add(MAX_ITERATION_EVENTS_PER_TICK));
        if emit_start > emit_end {
            return;
        }
        for iter in emit_start..=emit_end {
            if events.len() >= MAX_EVENTS_PER_TICK {
                break;
            }
            let elapsed = f64::from(iter) * f64::from(anim.duration());
            let elapsed_time = if elapsed.is_finite() {
                elapsed
            } else {
                f64::MAX
            };
            events.push((
                entity,
                AnimationEvent::Animation(AnimationEventData {
                    kind: AnimationEventKind::Iteration,
                    list_position: anim.list_position,
                    instance: anim.id,
                    scheduled: anim
                        .start_time
                        .map(|start| start + (f64::from(anim.delay()) + elapsed_time).max(0.0)),
                    name: anim.name().to_string(),
                    elapsed_time,
                }),
            ));
        }
        anim.current_iteration = new_iteration;
    }

    /// Check if the animation has ended and emit `animationend` if so.
    fn check_animation_end(
        entity: EntityId,
        anim: &mut AnimationInstance,
        active_time: f64,
        total: f64,
        events: &mut Vec<(EntityId, AnimationEvent)>,
    ) {
        if active_time < total || !total.is_finite() {
            return;
        }
        anim.finished = true;
        if anim.end_event_dispatched {
            return;
        }
        anim.end_event_dispatched = true;
        events.push((
            entity,
            AnimationEvent::Animation(AnimationEventData {
                kind: AnimationEventKind::End,
                list_position: anim.list_position,
                instance: anim.id,
                scheduled: anim
                    .start_time
                    .map(|start| start + (f64::from(anim.delay()) + total).max(0.0)),
                name: anim.name().to_string(),
                elapsed_time: total.max(0.0),
            }),
        ));
    }

    /// Compute the total active duration for an animation.
    fn total_active_duration(anim: &AnimationInstance) -> f64 {
        if anim.duration() == 0.0 {
            return 0.0;
        }
        match anim.iteration_count() {
            crate::style::IterationCount::Number(n) => f64::from(n) * f64::from(anim.duration()),
            crate::style::IterationCount::Infinite => f64::INFINITY,
        }
    }

    /// Update retained CSS animation list positions and pause/resume at the frozen time.
    pub fn update_animation_positions(
        &mut self,
        names: &[String],
        states: &[crate::style::PlayState],
        time: Option<f64>,
    ) {
        let mut available = names.iter().enumerate().collect::<Vec<_>>();
        for anim in &mut self.animations {
            if let Some(index) = available
                .iter()
                .position(|(_, name)| name.as_str() == anim.name())
            {
                let (position, _) = available.remove(index);
                anim.list_position = position;
                let state = states
                    .get(position % states.len().max(1))
                    .copied()
                    .unwrap_or_default();
                if anim.play_state == crate::style::PlayState::Paused && state != anim.play_state {
                    anim.start_time = time.map(|now| now - anim.elapsed);
                }
                anim.play_state = state;
            }
        }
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

    /// Whether advancing the clock can change this target.
    pub fn has_running(&self) -> bool {
        self.transitions.iter().any(|t| !t.finished)
            || self
                .animations
                .iter()
                .any(|a| !a.finished && a.play_state != crate::style::PlayState::Paused)
    }

    /// Cancel all running animations for an entity, emitting `animationcancel` events.
    ///
    /// Returns cancel events for all non-finished animations. Used when
    /// `display: none` is set or `animation-name` changes.
    #[must_use]
    pub fn cancel_animations(&mut self, entity: EntityId) -> Vec<(EntityId, AnimationEvent)> {
        self.cancel_matching(entity, |_| true)
    }

    /// Capture cancellation before the target is removed or stops generating CSS effects.
    pub fn cancel_all(&mut self, entity: EntityId) -> Vec<(EntityId, AnimationEvent)> {
        self.completed_transitions.clear();
        let mut events = self.cancel_animations(entity);
        for trans in self.transitions.drain(..).filter(|t| !t.finished) {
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
            if !anim.finished {
                let elapsed_time = (anim.elapsed - f64::from(anim.delay()))
                    .clamp(0.0, Self::total_active_duration(anim));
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
    let delay = f64::from(transition.delay);
    let duration = f64::from(transition.duration);
    if !transition.run_event_dispatched {
        let initial = (-delay).clamp(0.0, duration);
        push_transition_event(
            events,
            entity,
            TransitionEventKind::Run,
            transition,
            initial,
        );
    }
    let elapsed = (transition.elapsed - delay).clamp(0.0, duration);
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
    if !a.finished {
        return true;
    }
    if !a.end_event_dispatched {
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
