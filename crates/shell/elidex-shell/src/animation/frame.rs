//! Document-scoped sampling and pending animation event delivery.
//!
//! Sample connected effects and deliver events → run rAF → cascade the frame
//! → mark unrendered targets and retire old effects → start and publish effects.
//! Synchronous reads during script freeze the baseline once, then cascade and
//! sample current rules at the existing time without retiring or starting effects.
use super::{
    anim_event_to_payload, eligible_for_effects, sync_css_animations, ActiveAnimations,
    AnimationEvent, DispatchEvent, Entity, PipelineResult, RestartCssEffects,
};

#[derive(Default)]
pub(crate) struct PendingAnimationEvents {
    pending: Vec<QueuedEvent>,
    #[cfg(test)]
    pub(super) received: Vec<(u64, AnimationEvent)>,
    #[cfg(test)]
    pub(super) after_production: Option<fn(&mut PipelineResult)>,
}

#[derive(Debug, Eq, Ord, PartialEq, PartialOrd)]
struct OwnerPosition {
    root: u64,
    path: Vec<usize>,
}

impl OwnerPosition {
    fn capture(dom: &elidex_ecs::EcsDom, mut entity: Entity) -> Self {
        let mut path = Vec::new();
        let mut remaining = dom.world().len();
        // A shadow root whose physical link is gone still belongs to its host.
        while let Some(parent) = dom.get_parent(entity).or_else(|| dom.shadow_host(entity)) {
            let Some(count) = remaining.checked_sub(1) else {
                break;
            };
            remaining = count;
            // The attached shadow root precedes the host's light children.
            let index = if dom.is_shadow_root(entity) {
                0
            } else {
                1 + dom.index_in_parent(entity).unwrap_or_default()
            };
            path.push(index);
            entity = parent;
        }
        path.reverse();
        Self {
            root: entity.to_bits().get(),
            path,
        }
    }
}

/// Capture the selected document's event-order key while the container is connected.
pub(crate) fn document_order_key(
    dom: &elidex_ecs::EcsDom,
    document: Entity,
    entity: Entity,
) -> Option<Vec<usize>> {
    let position = OwnerPosition::capture(dom, entity);
    (position.root == document.to_bits().get()).then_some(position.path)
}

struct QueuedEvent {
    target: Entity,
    position: OwnerPosition,
    event: AnimationEvent,
}

pub(super) fn enqueue_events(
    dom: &elidex_ecs::EcsDom,
    document: Entity,
    events: Vec<(u64, AnimationEvent)>,
) {
    enqueue_with_position(dom, document, events, |entity| {
        OwnerPosition::capture(dom, entity)
    });
}

fn enqueue_with_position(
    dom: &elidex_ecs::EcsDom,
    document: Entity,
    mut events: Vec<(u64, AnimationEvent)>,
    position: impl Fn(Entity) -> OwnerPosition,
) {
    if events.is_empty() {
        return;
    }
    let time = dom
        .world()
        .get::<&elidex_css_anim::timeline::DocumentTimeline>(document)
        .ok()
        .and_then(|timeline| timeline.current_time());
    for (_, event) in &mut events {
        let scheduled = match event {
            AnimationEvent::Transition(t) => &mut t.scheduled,
            AnimationEvent::Animation(a) => &mut a.scheduled,
        };
        if scheduled.is_none() {
            *scheduled = time;
        }
    }
    if let Ok(mut pending) = dom.world().get::<&mut PendingAnimationEvents>(document) {
        pending
            .pending
            .extend(events.into_iter().map(|(bits, event)| {
                let target = Entity::from_bits(bits).expect("event originated on a live target");
                QueuedEvent {
                    target,
                    position: position(target),
                    event,
                }
            }));
    }
}

fn sort_events(dom: &elidex_ecs::EcsDom, document: Entity, events: &mut [QueuedEvent]) {
    use elidex_css_anim::engine::AnimationEventKind;
    let time = |event: &AnimationEvent| match event {
        AnimationEvent::Transition(t) => t.scheduled,
        AnimationEvent::Animation(a) => a.scheduled,
    };
    for record in &mut *events {
        if let AnimationEvent::Animation(event) = &mut record.event {
            if event.kind != AnimationEventKind::Cancel {
                if let Ok(active) = dom.world().get::<&ActiveAnimations>(record.target) {
                    if let Some(effect) = active
                        .active_animations()
                        .iter()
                        .find(|a| a.id == event.instance)
                    {
                        event.list_position = effect.list_position;
                    }
                }
            }
        }
        if dom.node_document(record.target) == Some(document) && dom.is_connected(record.target) {
            record.position = OwnerPosition::capture(dom, record.target);
        }
    }
    events.sort_by(|left, right| {
        let (a, b) = (&left.event, &right.event);
        time(a)
            .partial_cmp(&time(b))
            .expect("finite document times")
            .then_with(|| {
                matches!(a, AnimationEvent::Animation(_))
                    .cmp(&matches!(b, AnimationEvent::Animation(_)))
            })
            .then_with(|| left.position.cmp(&right.position))
            .then_with(|| match (a, b) {
                (AnimationEvent::Transition(x), AnimationEvent::Transition(y)) => {
                    (x.generation, &x.property).cmp(&(y.generation, &y.property))
                }
                (AnimationEvent::Animation(x), AnimationEvent::Animation(y)) => {
                    (x.kind != AnimationEventKind::Cancel, x.list_position)
                        .cmp(&(y.kind != AnimationEventKind::Cancel, y.list_position))
                }
                _ => std::cmp::Ordering::Equal,
            })
    });
}

pub(crate) fn prepare_effect_destruction(
    dom: &elidex_ecs::EcsDom,
    entity: Entity,
) -> Option<elidex_ecs::DespawnCapture> {
    dom.world().get::<&ActiveAnimations>(entity).ok()?;
    let position = OwnerPosition::capture(dom, entity);
    Some(Box::new(move |dom| {
        let Ok(mut effects) = dom.world().get::<&mut ActiveAnimations>(entity) else {
            return;
        };
        let document = Entity::from_bits(effects.document).expect("effect timeline has a document");
        let events = effects.cancel_all(entity.to_bits().get());
        enqueue_with_position(dom, document, events, |_| OwnerPosition {
            root: position.root,
            path: position.path.clone(),
        });
    }))
}

impl PipelineResult {
    #[cfg(test)]
    pub(crate) fn pending_animation_events(&self) -> usize {
        self.dom
            .world()
            .get::<&PendingAnimationEvents>(self.document)
            .map_or(0, |queue| queue.pending.len())
    }

    #[cfg(test)]
    pub(crate) fn after_animation_production(&mut self, hook: fn(&mut Self)) {
        self.dom
            .world()
            .get::<&mut PendingAnimationEvents>(self.document)
            .unwrap()
            .after_production = Some(hook);
    }

    pub(super) fn reconcile_animation_targets(&mut self) {
        super::record_rendered_targets(&mut self.dom, self.document);
        let document = self.document;
        let ended: Vec<_> = self
            .dom
            .world()
            .query::<(Entity, &ActiveAnimations)>()
            .iter()
            .filter(|(entity, target)| {
                let owner = self.dom.node_document(*entity);
                (target.document == document.to_bits().get() || owner == Some(document))
                    && (owner.map(|e| e.to_bits().get()) != Some(target.document)
                        || !eligible_for_effects(&self.dom, *entity, document))
            })
            .map(|(e, _)| e)
            .collect();
        for entity in ended {
            if let Some(capture) = prepare_effect_destruction(&self.dom, entity) {
                capture(&self.dom);
            }
            let _ = self.dom.world_mut().remove_one::<ActiveAnimations>(entity);
            // The frame walk handles targets in this document. An adopted
            // target outside it must also lose the old document's baseline.
            if self.dom.node_document(entity) != Some(document)
                && self.dom.world().get::<&RestartCssEffects>(entity).is_err()
            {
                let _ = self.dom.world_mut().insert_one(entity, RestartCssEffects);
            }
        }
    }

    pub(crate) fn clear_document_animations(&mut self) {
        let targets: Vec<_> = self
            .dom
            .world()
            .query::<(Entity, &ActiveAnimations)>()
            .iter()
            .filter(|(_, t)| t.document == self.document.to_bits().get())
            .map(|(e, _)| e)
            .collect();
        for entity in targets {
            let _ = self.dom.world_mut().remove_one::<ActiveAnimations>(entity);
        }
        let _ = self.dom.world_mut().remove::<(
            PendingAnimationEvents,
            elidex_css_anim::timeline::DocumentTimeline,
        )>(self.document);
        self.prune_unused_keyframes();
    }

    pub(crate) fn has_running_animations(&self) -> bool {
        self.dom
            .world()
            .query::<&ActiveAnimations>()
            .iter()
            .any(|t| t.document == self.document.to_bits().get() && t.has_running())
    }

    pub(crate) fn needs_animation_frame(&self) -> bool {
        // HTML update the rendering, step 3 excludes hidden documents before step 11.
        if !self.is_visible() {
            return false;
        }
        self.dom
            .world()
            .query::<&ActiveAnimations>()
            .iter()
            .any(|t| t.document == self.document.to_bits().get() && t.needs_frame_sample())
            || self
                .dom
                .world()
                .get::<&PendingAnimationEvents>(self.document)
                .is_ok_and(|queue| !queue.pending.is_empty())
    }

    /// Move the timeline of this document to `now` and send the animation events that are
    /// due. `None`: the timeline took no sample, because the document is hidden or was never
    /// rendered, or `now` is not later than its last sample. `Some`: it took one, and
    /// whether the document has to be painted for it.
    pub(crate) fn advance_animation_frame(&mut self, now: std::time::Instant) -> Option<bool> {
        // HTML update the rendering, step 3 excludes hidden documents before step 11.
        if !self.is_visible() {
            return None;
        }
        let time = self
            .dom
            .world()
            .get::<&mut elidex_css_anim::timeline::DocumentTimeline>(self.document)
            .ok()
            .and_then(|mut timeline| {
                timeline.sample_frame(now)?;
                timeline.current_time()
            })?;
        let running = self.has_running_animations();
        self.produce_animation_events(time);
        #[cfg(test)]
        {
            let hook = self
                .dom
                .world()
                .get::<&mut PendingAnimationEvents>(self.document)
                .ok()
                .and_then(|mut queue| queue.after_production.take());
            if let Some(hook) = hook {
                hook(self);
            }
        }
        self.animation_microtask_checkpoint();
        let mut events = self
            .dom
            .world()
            .get::<&mut PendingAnimationEvents>(self.document)
            .map(|mut queue| std::mem::take(&mut queue.pending))
            .unwrap_or_default();
        sort_events(&self.dom, self.document, &mut events);
        #[cfg(test)]
        if let Ok(mut queue) = self
            .dom
            .world()
            .get::<&mut PendingAnimationEvents>(self.document)
        {
            queue.received = events
                .iter()
                .map(|r| (r.target.to_bits().get(), r.event.clone()))
                .collect();
        }
        for record in &events {
            dispatch_anim_event(record.target, &record.event, self);
        }
        Some(running || !events.is_empty())
    }

    pub(super) fn produce_animation_events(&mut self, time: f64) {
        let events =
            self.sample_targets(|target, entity, events| target.sample_at(entity, time, events));
        enqueue_events(&self.dom, self.document, events);
    }

    #[cfg(test)]
    pub(crate) fn tick_animations(&mut self, dt: f64) -> Vec<(u64, AnimationEvent)> {
        self.sample_targets(|t, entity, events| t.tick(entity, dt, events))
    }

    fn sample_targets(
        &mut self,
        mut sample: impl FnMut(&mut ActiveAnimations, u64, &mut Vec<(u64, AnimationEvent)>),
    ) -> Vec<(u64, AnimationEvent)> {
        let mut events = Vec::new();
        let mut empty = Vec::new();
        let mut last_sample = false;
        for (entity, target) in &mut self.dom.world().query::<(Entity, &mut ActiveAnimations)>() {
            if !super::can_sample(&self.dom, entity, self.document, target) {
                continue;
            }
            #[cfg(test)]
            super::frame_tests::visit(entity, "tick");
            let moving = target.needs_frame_sample();
            sample(target, entity.to_bits().get(), &mut events);
            last_sample |= moving && !target.needs_frame_sample();
            if !target.has_active() && !target.has_transition_history() {
                empty.push(entity);
            }
        }
        for entity in empty {
            let _ = self.dom.world_mut().remove_one::<ActiveAnimations>(entity);
        }
        // While an effect moves, no pass is reused. A pass published before the sample at which
        // it stops does not hold that sample. The effects of a new document start after its
        // first pass, and one can be past its end at once.
        if last_sample {
            crate::screen::unpublish(&mut self.dom);
        }
        events
    }
}

/// Deliver the consumed record only to its original full entity generation.
fn dispatch_anim_event(target: Entity, event: &AnimationEvent, result: &mut PipelineResult) {
    if !result.dom.contains(target) {
        return;
    }
    let (name, payload) = anim_event_to_payload(event);
    let mut dispatch = DispatchEvent::new_composed(name, target);
    dispatch.cancelable = false;
    dispatch.payload = payload;
    result.dispatch_during_turn(&mut dispatch);
}

/// Establish the active default timeline at this document's initial render.
pub(crate) fn initialize_document_animations(result: &mut PipelineResult) {
    if result
        .dom
        .world()
        .get::<&elidex_css_anim::timeline::DocumentTimeline>(result.document)
        .is_ok()
    {
        return;
    }
    result.dom.set_before_despawn(prepare_effect_destruction);
    let mut timeline =
        elidex_css_anim::timeline::DocumentTimeline::new(result.runtime.time_origin());
    timeline.sample_frame(crate::content::frame_clock::now());
    result
        .dom
        .world_mut()
        .insert(
            result.document,
            (timeline, PendingAnimationEvents::default()),
        )
        .expect("pipeline document exists at initial render");
    super::record_rendered_targets(&mut result.dom, result.document);
    sync_css_animations(result, &[]);
}
