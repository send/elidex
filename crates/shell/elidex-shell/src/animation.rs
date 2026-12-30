//! Animation and transition detection, synchronization, and application.

use std::collections::HashMap;

use elidex_css_anim::engine::{ActiveAnimations, AnimationEvent};
use elidex_css_anim::style::AnimStyle;
use elidex_ecs::Entity;
use elidex_plugin::{AnimationEventInit, ComputedStyle, EventPayload, TransitionEventInit};
use elidex_script_session::DispatchEvent;

use crate::PipelineResult;
mod frame;
use frame::enqueue_events;
#[cfg(test)]
use frame::PendingAnimationEvents;
pub(crate) use frame::{document_order_key, initialize_document_animations};

/// CSS Transitions 1 §3, Level 2 §3.3 and CSS Animations §2. A target
/// absent from the last rendered frame has neither a transition baseline
/// nor an old animation-name list. Synchronous reads never update this mark.
struct RestartCssEffects;

fn eligible_for_effects(dom: &elidex_ecs::EcsDom, entity: Entity, document: Entity) -> bool {
    dom.node_document(entity) == Some(document)
        && dom.world().get::<&RestartCssEffects>(entity).is_err()
}

/// Sampling can precede reattachment in the same frame. Leave cancellation
/// to the style change event and skip both ticking and applying while detached.
fn can_sample(
    dom: &elidex_ecs::EcsDom,
    entity: Entity,
    document: Entity,
    effects: &ActiveAnimations,
) -> bool {
    effects.document == document.to_bits().get()
        && dom.node_document(entity) == Some(document)
        && dom.is_connected(entity)
}

/// Run once after the frame cascade. Shadow children precede the host's
/// light children, so the assigned slot's visibility is known at each child.
/// Connected unassigned children still inherit eligibility from their host.
fn record_rendered_targets(dom: &mut elidex_ecs::EcsDom, document: Entity) {
    let mut rendered = std::collections::HashSet::from([document]);
    dom.for_each_uncapped_shadow_inclusive(
        document,
        elidex_ecs::TemplateContentsWalk::Exclude,
        &mut |entity| {
            if inheritance_parent(dom, entity).is_some_and(|parent| rendered.contains(&parent))
                && !dom
                    .world()
                    .get::<&ComputedStyle>(entity)
                    .is_ok_and(|style| style.display == elidex_plugin::Display::None)
            {
                rendered.insert(entity);
            }
        },
    );
    // Include detached targets, which retain a node document and old style
    // but are absent from the walk. Change archetype only on a state change.
    let changes: Vec<_> = dom
        .world()
        .query::<(Entity, &ComputedStyle, Option<&RestartCssEffects>)>()
        .iter()
        .filter_map(|(entity, _, mark)| {
            let visible = rendered.contains(&entity);
            (visible == mark.is_some() && dom.node_document(entity) == Some(document))
                .then_some((entity, visible))
        })
        .collect();
    for (entity, visible) in changes {
        if visible {
            let _ = dom.world_mut().remove_one::<RestartCssEffects>(entity);
        } else {
            dom.world_mut()
                .insert_one(entity, RestartCssEffects)
                .expect("live target");
        }
    }
}

/// Whether a pass writes a sample over the published style of `entity` ([`apply_samples`]):
/// a transition or an animation, also a paused or filled one.
pub(crate) fn has_effect(dom: &elidex_ecs::EcsDom, entity: Entity) -> bool {
    dom.world()
        .get::<&ActiveAnimations>(entity)
        .is_ok_and(|effects| effects.has_active())
}

/// One baseline per target, shared by synchronous reads and the next frame.
#[derive(Debug)]
pub(crate) struct BeforeChange {
    document: Entity,
    animation: Option<AnimStyle>,
    computed: ComputedStyle,
}

/// Freeze the set of targets too. A newly styled node after a read has no
/// before-change style in this frame (CSS Transitions 1 §3).
struct BaselineCaptured;

pub(crate) fn capture_before_change(dom: &mut elidex_ecs::EcsDom, document: Entity) {
    if dom.world().get::<&BaselineCaptured>(document).is_ok() {
        return;
    }
    let snapshots: Vec<_> = dom
        .world()
        .query::<(Entity, &ComputedStyle, Option<&AnimStyle>)>()
        .iter()
        .filter(|(entity, _, _)| {
            eligible_for_effects(dom, *entity, document)
                && !dom
                    .world()
                    .get::<&ActiveAnimations>(*entity)
                    .is_ok_and(|effects| effects.document != document.to_bits().get())
        })
        .map(|(entity, computed, anim)| {
            (
                entity,
                BeforeChange {
                    document,
                    animation: anim.cloned(),
                    computed: computed.clone(),
                },
            )
        })
        .collect();
    for (entity, snapshot) in snapshots {
        dom.world_mut()
            .insert_one(entity, snapshot)
            .expect("live target");
    }
    dom.world_mut()
        .insert_one(document, BaselineCaptured)
        .expect("live document");
}

/// Consume only the selected document's snapshots, even for detached targets.
pub(crate) fn take_before_change(
    dom: &mut elidex_ecs::EcsDom,
    document: Entity,
) -> Vec<(Entity, BeforeChange)> {
    let _ = dom.world_mut().remove_one::<BaselineCaptured>(document);
    let targets: Vec<_> = dom
        .world()
        .query::<(Entity, &BeforeChange)>()
        .iter()
        .filter(|(_, old)| old.document == document)
        .map(|(entity, _)| entity)
        .collect();
    targets
        .into_iter()
        .filter_map(|entity| {
            dom.world_mut()
                .remove_one::<BeforeChange>(entity)
                .ok()
                .map(|old| (entity, old))
        })
        .collect()
}

/// Compare old and new computed values and attach new transitions to their target.
///
/// Only compares properties listed in the entity's `transition-property` (or all
/// animatable properties when `transition-property: all`).
pub(crate) fn detect_and_start_transitions(
    result: &mut PipelineResult,
    old_styles: &[(Entity, BeforeChange)],
) {
    use elidex_css_anim::style::TransitionProperty;

    result.reconcile_animation_targets();
    let generation = result
        .transition_generation
        .fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        + 1;
    let Some(start_time) = result
        .dom
        .world()
        .get::<&elidex_css_anim::timeline::DocumentTimeline>(result.document)
        .ok()
        .and_then(|timeline| timeline.current_time())
    else {
        return;
    };
    let registry = &result.registry;
    let mut cancel_dispatches = Vec::new();

    for &(entity, ref old) in old_styles {
        let entity_bits = entity.to_bits().get();
        if old.animation.is_none()
            && !result
                .dom
                .world()
                .get::<&AnimStyle>(entity)
                .is_ok_and(|style| !style.transition_property.is_empty())
        {
            continue;
        }
        if !eligible_for_effects(&result.dom, entity, result.document) {
            continue;
        }
        let new_computed = {
            let Ok(r) = result.dom.world().get::<&ComputedStyle>(entity) else {
                continue;
            };
            ComputedStyle::clone(&r)
        };

        let new_anim_style = result
            .dom
            .world()
            .get::<&AnimStyle>(entity)
            .ok()
            .map(|a| AnimStyle::clone(&a))
            .unwrap_or_default();

        // Union of old and new transition-property lists for change detection.
        let prop_sources: &[&[TransitionProperty]] = &[
            old.animation
                .as_ref()
                .map_or(&[], |anim| anim.transition_property.as_slice()),
            &new_anim_style.transition_property,
        ];

        detect_changed_and_add(
            entity_bits,
            &old.computed,
            &new_computed,
            prop_sources,
            &new_anim_style,
            registry,
            &mut result.dom,
            result.document,
            generation,
            start_time,
            &mut cancel_dispatches,
        );
    }

    enqueue_events(&result.dom, result.document, cancel_dispatches);
}

/// Synchronize target-owned effects with the computed animation-name list.
///
/// CSS Animations Level 1 §4.1: when `animation-name` on an element changes,
/// animations for removed names are cancelled (emitting `animationcancel`) and
/// animations for new names are started.
///
/// `old_styles` contains the pre-re-resolve `AnimStyle` snapshot. For the initial
/// render pass an empty slice (all names are considered new).
pub(crate) fn sync_css_animations(
    result: &mut PipelineResult,
    old_styles: &[(Entity, BeforeChange)],
) {
    use elidex_css_anim::instance::AnimationInstance;

    let previous_styles: HashMap<u64, &AnimStyle> = old_styles
        .iter()
        .filter_map(|(entity, old)| Some((entity.to_bits().get(), old.animation.as_ref()?)))
        .collect();

    // Collect current AnimStyle data for all entities.
    let current: Vec<(u64, AnimStyle)> = result
        .dom
        .world()
        .query::<(Entity, &AnimStyle)>()
        .iter()
        .filter(|(entity, anim_style)| {
            !anim_style.animation_name.is_empty()
                && eligible_for_effects(&result.dom, *entity, result.document)
        })
        .map(|(entity, anim_style)| (entity.to_bits().get(), anim_style.clone()))
        .collect();

    let mut cancel_events = Vec::new();
    let timeline_time = result
        .dom
        .world()
        .get::<&elidex_css_anim::timeline::DocumentTimeline>(result.document)
        .ok()
        .and_then(|timeline| timeline.current_time());

    for (entity_bits, anim_style) in &current {
        let entity = Entity::from_bits(*entity_bits).expect("query yielded a live entity");
        #[cfg(test)]
        frame_tests::visit(entity, "sync");
        let previous = previous_styles.get(entity_bits).copied();
        if previous == Some(anim_style) {
            continue;
        }
        let old_names_vec: Vec<&str> = previous.map_or_else(Vec::new, |style| {
            style
                .animation_name
                .iter()
                .filter_map(Option::as_deref)
                .collect()
        });
        let new_names_vec: Vec<&str> = anim_style
            .animation_name
            .iter()
            .filter_map(Option::as_deref)
            .collect();

        // A moved inactive slot changes the indices of repeated names.
        if previous.map_or(&[][..], |style| style.animation_name.as_slice())
            != anim_style.animation_name
        {
            let repeated = has_repeated_names(&new_names_vec) || has_repeated_names(&old_names_vec);
            if let Ok(mut target) = result.dom.world().get::<&mut ActiveAnimations>(entity) {
                if repeated {
                    cancel_events.extend(target.cancel_animations(*entity_bits));
                } else {
                    let removed = old_names_vec
                        .iter()
                        .copied()
                        .filter(|n| !new_names_vec.contains(n))
                        .collect();
                    cancel_events.extend(target.cancel_animations_by_name(*entity_bits, &removed));
                }
            }
            // Start all new animations.
            for (i, name) in anim_style.animation_name.iter().enumerate() {
                let Some(name) = name else {
                    continue;
                };
                if !repeated && old_names_vec.contains(&name.as_str()) {
                    continue;
                }
                if result.animation_engine.get_keyframes(name).is_none() {
                    continue;
                }
                let Some(spec) = anim_style.animation_spec(i) else {
                    continue;
                };
                let mut instance = AnimationInstance::on_timeline(&spec, timeline_time);
                instance.list_position = i;
                ensure_target(&mut result.dom, entity, result.document);
                result
                    .dom
                    .world()
                    .get::<&mut ActiveAnimations>(entity)
                    .expect("installed target")
                    .add_animation(*entity_bits, instance);
            }
        }
        if let Ok(mut effects) = result.dom.world().get::<&mut ActiveAnimations>(entity) {
            effects.update_animation_properties(anim_style, timeline_time);
        }
    }

    // Cancel animations for entities whose animation-name was cleared entirely
    // (no longer in `current` because filter requires non-empty animation_name).
    let current_set: std::collections::HashSet<u64> =
        current.iter().map(|(bits, _)| *bits).collect();
    for (entity_bits, previous) in &previous_styles {
        if !previous.animation_name.is_empty() && !current_set.contains(entity_bits) {
            let events = cancel_target_animations(&result.dom, *entity_bits);
            cancel_events.extend(events);
        }
    }

    enqueue_events(&result.dom, result.document, cancel_events);
}

fn has_repeated_names(names: &[&str]) -> bool {
    let mut seen = std::collections::HashSet::new();
    names.iter().any(|name| !seen.insert(*name))
}

/// Compare old vs new computed values for the given transition-property lists,
/// detect transitions, and add them to the target.
#[allow(clippy::too_many_arguments)]
fn detect_changed_and_add(
    entity_bits: u64,
    old_computed: &ComputedStyle,
    new_computed: &ComputedStyle,
    prop_sources: &[&[elidex_css_anim::style::TransitionProperty]],
    params_style: &AnimStyle,
    registry: &elidex_plugin::CssPropertyRegistry,
    dom: &mut elidex_ecs::EcsDom,
    document: Entity,
    generation: u64,
    start_time: f64,
    cancel_dispatches: &mut Vec<(u64, AnimationEvent)>,
) {
    use elidex_css_anim::detection::detect_transitions;
    use elidex_css_anim::instance::TransitionInstance;
    use elidex_css_anim::style::TransitionProperty;

    let has_all = prop_sources
        .iter()
        .flat_map(|s| s.iter())
        .any(|p| matches!(p, TransitionProperty::All));

    let named_props: std::collections::HashSet<&str> = if has_all {
        std::collections::HashSet::new()
    } else {
        prop_sources
            .iter()
            .flat_map(|s| s.iter())
            .filter_map(|p| match p {
                TransitionProperty::Property(name) => Some(name.as_str()),
                _ => None,
            })
            .collect()
    };

    let entity = Entity::from_bits(entity_bits).expect("style snapshot has a valid entity");
    let mut previous = dom.world().get::<&mut ActiveAnimations>(entity).ok();
    let mut changed = Vec::new();
    for prop_name in elidex_css_anim::interpolate::ANIMATABLE_PROPERTIES {
        if !has_all && !named_props.contains(prop_name) {
            continue;
        }
        let old_val = elidex_style::get_computed_with_registry(prop_name, old_computed, registry);
        let new_val = elidex_style::get_computed_with_registry(prop_name, new_computed, registry);
        let old_val = if let Some(target) = previous.as_mut() {
            let Some(before) = target.transition_before_change(
                entity_bits,
                prop_name,
                old_val,
                &new_val,
                params_style,
                cancel_dispatches,
            ) else {
                continue;
            };
            before
        } else {
            old_val
        };
        if old_val != new_val {
            changed.push((prop_name.to_string(), old_val, new_val));
        }
    }

    drop(previous);
    if changed.is_empty() {
        return;
    }

    let detected = detect_transitions(params_style, &changed);
    for dt in detected {
        let mut trans = TransitionInstance::new(
            dt.property,
            dt.from,
            dt.to,
            dt.duration,
            dt.delay,
            dt.timing_function,
        );
        trans.generation = generation;
        trans.start_time = start_time;
        ensure_target(dom, entity, document);
        let events = dom
            .world()
            .get::<&mut ActiveAnimations>(entity)
            .expect("installed target")
            .add_transition(entity_bits, trans);
        cancel_dispatches.extend(events);
    }
}

fn ensure_target(dom: &mut elidex_ecs::EcsDom, entity: Entity, document: Entity) {
    if dom.world().get::<&ActiveAnimations>(entity).is_err() {
        dom.world_mut()
            .insert_one(entity, ActiveAnimations::new(document.to_bits().get()))
            .expect("animation target exists during synchronization");
    }
}

fn cancel_target_animations(dom: &elidex_ecs::EcsDom, bits: u64) -> Vec<(u64, AnimationEvent)> {
    Entity::from_bits(bits)
        .and_then(|e| dom.world().get::<&mut ActiveAnimations>(e).ok())
        .map_or_else(Vec::new, |mut effects| effects.cancel_animations(bits))
}

/// Convert an `AnimationEvent` to its DOM event type string and payload.
pub(crate) fn anim_event_to_payload(event: &AnimationEvent) -> (&'static str, EventPayload) {
    use elidex_css_anim::engine::{
        AnimationEventData, AnimationEventKind, TransitionEventData, TransitionEventKind,
    };

    match event {
        AnimationEvent::Transition(TransitionEventData {
            kind,
            ref property,
            elapsed_time,
            ..
        }) => {
            let name = match kind {
                TransitionEventKind::Run => "transitionrun",
                TransitionEventKind::Start => "transitionstart",
                TransitionEventKind::End => "transitionend",
                TransitionEventKind::Cancel => "transitioncancel",
            };
            (
                name,
                EventPayload::Transition(TransitionEventInit {
                    property_name: property.clone(),
                    elapsed_time: *elapsed_time,
                    pseudo_element: String::new(),
                }),
            )
        }
        AnimationEvent::Animation(AnimationEventData {
            kind,
            ref name,
            elapsed_time,
            ..
        }) => {
            let event_name = match kind {
                AnimationEventKind::Start => "animationstart",
                AnimationEventKind::End => "animationend",
                AnimationEventKind::Iteration => "animationiteration",
                AnimationEventKind::Cancel => "animationcancel",
            };
            (
                event_name,
                EventPayload::Animation(AnimationEventInit {
                    animation_name: name.clone(),
                    elapsed_time: *elapsed_time,
                    pseudo_element: String::new(),
                }),
            )
        }
    }
}

/// CSS Shadow 1 §4.1: slotted nodes inherit from their slot and top-level
/// shadow children inherit from their host. Use this frame's slot distribution.
fn inheritance_parent(dom: &elidex_ecs::EcsDom, entity: Entity) -> Option<Entity> {
    let parent = dom.get_parent(entity)?;
    if let Some(slot) = dom.current_assigned_slot(entity, false) {
        return Some(slot);
    }
    Some(dom.shadow_host(parent).unwrap_or(parent))
}

/// CSS Cascade §7.3: compute explicit defaulting before interpolating endpoints.
fn defaulted_endpoint(
    name: &str,
    keyword: &elidex_plugin::CssValue,
    parent: &ComputedStyle,
    initial: &ComputedStyle,
    target: &ComputedStyle,
    ctx: &elidex_plugin::ResolveContext,
    registry: &elidex_plugin::CssPropertyRegistry,
) -> elidex_plugin::CssValue {
    use elidex_plugin::CssValue;
    let inherits = matches!(keyword, CssValue::Inherit)
        || (matches!(keyword, CssValue::Unset)
            && registry
                .resolve(name)
                .is_some_and(|handler| handler.is_inherited(name)));
    if inherits {
        elidex_style::get_computed_with_registry(name, parent, registry)
    } else {
        elidex_style::get_computed_initial(name, target, initial, registry, ctx)
    }
}

/// Apply animated values from active transitions and animations to `ComputedStyle`.
///
/// Iterates over all entities with active transitions and animations in the engine,
/// reads the current interpolated values, and overwrites the corresponding
/// `ComputedStyle` fields.
pub(crate) fn apply_active_animations(result: &mut PipelineResult) {
    apply_samples(
        &mut result.dom,
        result.document,
        &result.registry,
        result.viewport,
        result.device_facts.dppx,
        &result.animation_engine,
    );
}

type SampleHashes = HashMap<(Entity, Entity), HashMap<String, u64>>;

thread_local! {
    static LAST_SAMPLES: std::cell::RefCell<SampleHashes> = std::cell::RefCell::default();
}

fn measured_property(name: &str) -> &str {
    if name.starts_with("--") {
        "--*"
    } else {
        name
    }
}

/// Says which effects there are and which samples moved since the last pass, by element
/// name and property name, for measurement. Values are kept as hashes only.
fn say_effects(
    dom: &elidex_ecs::EcsDom,
    document: Entity,
    engine: &elidex_css_anim::engine::AnimationEngine,
    samples: &[(Entity, Vec<(String, elidex_plugin::CssValue)>)],
) {
    use std::collections::{BTreeMap, BTreeSet};
    use std::hash::{Hash, Hasher};

    let (mut elements, mut need_sample) = (0_u32, 0_u32);
    let mut kinds = BTreeMap::<String, u32>::new();
    for (entity, effects) in &mut dom.world().query::<(Entity, &ActiveAnimations)>() {
        if !effects.has_active() {
            continue;
        }
        elements += 1;
        need_sample += u32::from(effects.needs_frame_sample());
        let tag = dom.get_tag_name(entity).unwrap_or_default();
        let tag = if tag.contains('-') { "custom" } else { &tag };
        for animation in effects.active_animations() {
            let properties: BTreeSet<&str> = engine
                .get_keyframes(animation.name())
                .into_iter()
                .flat_map(|rule| &rule.keyframes)
                .flat_map(|keyframe| &keyframe.declarations)
                .map(|declaration| measured_property(&declaration.property))
                .collect();
            let properties: Vec<_> = properties.into_iter().collect();
            let state = animation.state_name();
            let kind = format!("{tag} animation {state} {}", properties.join("+"));
            *kinds.entry(kind).or_default() += 1;
        }
        for transition in effects.active_transitions() {
            let state = transition.state_name();
            let property = measured_property(&transition.property);
            *kinds
                .entry(format!("{tag} transition {state} {property}"))
                .or_default() += 1;
        }
    }
    let (mut new, mut moved) = (0_u32, 0_u32);
    let mut moved_properties = BTreeSet::new();
    LAST_SAMPLES.with_borrow_mut(|last| {
        let mut now = SampleHashes::new();
        for (entity, values) in samples {
            let hashes: HashMap<String, u64> = values
                .iter()
                .map(|(property, value)| {
                    let mut hasher = std::collections::hash_map::DefaultHasher::new();
                    format!("{value:?}").hash(&mut hasher);
                    (property.clone(), hasher.finish())
                })
                .collect();
            match last.get(&(document, *entity)) {
                None => new += 1,
                Some(before) if *before != hashes => {
                    moved += 1;
                    moved_properties.extend(
                        hashes
                            .iter()
                            .filter(|(property, hash)| before.get(*property) != Some(*hash))
                            .map(|(property, _)| measured_property(property).to_owned()),
                    );
                }
                Some(_) => {}
            }
            now.insert((document, *entity), hashes);
        }
        last.retain(|(owner, _), _| *owner != document);
        last.extend(now);
    });
    if elements == 0 {
        return;
    }
    let kinds: Vec<_> = kinds
        .iter()
        .take(24)
        .map(|(kind, n)| format!("{kind} {n}"))
        .collect();
    elidex_plugin::tally::stage(&format!(
        "effects: {elements} elements, {need_sample} need a sample, {} sampled, {new} new, \
         {moved} moved {moved_properties:?}: {}",
        samples.len(),
        kinds.join("; ")
    ));
}

// One line over the limit by the measuring call, on this branch only.
#[allow(clippy::too_many_lines)]
pub(crate) fn apply_samples(
    dom: &mut elidex_ecs::EcsDom,
    document: Entity,
    registry: &elidex_plugin::CssPropertyRegistry,
    viewport: elidex_plugin::Size,
    resolution_dppx: f64,
    engine: &elidex_css_anim::engine::AnimationEngine,
) {
    use elidex_css_anim::apply::apply_animated_value;

    let root = dom.first_element_child(document);
    let font_size = |dom: &elidex_ecs::EcsDom, entity| {
        dom.world()
            .get::<&ComputedStyle>(entity)
            .ok()
            .map(|style| style.font_size)
    };
    let initial_style = elidex_plugin::ResolveContext {
        resolution_dppx,
        ..Default::default()
    }
    .initial_style();
    let initial_font = elidex_plugin::ResolveContext::default().root_font_size;
    let root_font_size = root.and_then(|e| font_size(dom, e)).unwrap_or(initial_font);

    let mut samples = Vec::new();
    for (entity, effects) in &mut dom.world().query::<(Entity, &ActiveAnimations)>() {
        if !effects.has_active() || !can_sample(dom, entity, document, effects) {
            continue;
        }
        #[cfg(test)]
        frame_tests::visit(entity, "publish");
        let transitions = effects.active_transitions();
        let mut animated_values: Vec<(String, elidex_plugin::CssValue)> = transitions
            .iter()
            .filter_map(|t| t.current_value().map(|v| (t.property.clone(), v)))
            .collect();

        // Collect animated values from keyframe animations.
        // CSS Animations L1 5: read underlying computed values before applying
        // animation, so before-only keyframe properties interpolate correctly.
        let target = dom.world().get::<&ComputedStyle>(entity).ok();
        let underlying_values = target.as_deref().map(|style| {
            let mut map = HashMap::new();
            for prop in elidex_css_anim::interpolate::ANIMATABLE_PROPERTIES {
                let v = elidex_style::get_computed_with_registry(prop, style, registry);
                if !matches!(v, elidex_plugin::CssValue::Keyword(ref k) if k == "initial") {
                    map.insert((*prop).to_string(), v);
                }
            }
            map
        });

        let parent_style =
            inheritance_parent(dom, entity).and_then(|e| dom.world().get::<&ComputedStyle>(e).ok());
        let parent_style = parent_style.as_deref().unwrap_or(&initial_style);
        let parent_font = parent_style.font_size;
        let ctx = elidex_plugin::ResolveContext {
            em_base: font_size(dom, entity).unwrap_or(parent_font),
            root_font_size,
            viewport,
            resolution_dppx,
        };
        let font_ctx = elidex_plugin::ResolveContext {
            em_base: parent_font,
            root_font_size: if Some(entity) == root {
                initial_font
            } else {
                root_font_size
            },
            ..ctx
        };
        let animations = effects.active_animations();
        for anim in animations {
            if let Some(sample) = anim.keyframe_sample() {
                let kf_values = engine.keyframe_values_for_target(
                    anim.name(),
                    sample,
                    Some(anim.timing_function()),
                    &elidex_css_anim::engine::KeyframeTarget {
                        line_height: target
                            .as_deref()
                            .unwrap_or(&initial_style)
                            .line_height
                            .resolve_px(ctx.em_base),
                        underlying: underlying_values.as_ref(),
                        lengths: &ctx,
                        font_lengths: &font_ctx,
                        defaulted: &|name, keyword| {
                            defaulted_endpoint(
                                name,
                                keyword,
                                parent_style,
                                &initial_style,
                                target.as_deref().unwrap_or(&initial_style),
                                &ctx,
                                registry,
                            )
                        },
                    },
                );
                animated_values.extend(kf_values);
            }
        }

        if !animated_values.is_empty() {
            samples.push((entity, animated_values));
        }
    }
    say_effects(dom, document, engine, &samples);
    // All reference fonts and underlying endpoints come from this frame's cascade.
    for (entity, animated_values) in samples {
        dom.edit_style_output(entity, |style: &mut ComputedStyle| {
            for (property, value) in &animated_values {
                apply_animated_value(style, property, value);
            }
        });
    }
}

#[cfg(test)]
mod grammar_tests;

#[cfg(test)]
mod frame_tests;
#[cfg(test)]
mod list_tests;
#[cfg(test)]
mod style_output_tests;
