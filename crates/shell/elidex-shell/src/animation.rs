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
pub(crate) use frame::initialize_document_animations;
#[cfg(test)]
use frame::PendingAnimationEvents;

/// CSS Animations §2 cancels effects below display:none and on disconnection.
/// A connected light child can continue playback even while unassigned.
fn eligible_for_effects(dom: &elidex_ecs::EcsDom, entity: Entity, document: Entity) -> bool {
    if dom.node_document(entity) != Some(document) {
        return false;
    }
    let mut node = Some(entity);
    let mut visited = std::collections::HashSet::new();
    while let Some(next) = node {
        if next == document {
            return true;
        }
        if !visited.insert(next)
            || dom
                .world()
                .get::<&ComputedStyle>(next)
                .is_ok_and(|style| style.display == elidex_plugin::Display::None)
        {
            return false;
        }
        node = inheritance_parent(dom, next);
    }
    false
}

/// The target left the document/style context that created its last effects.
/// Its next eligible style sync compares against an empty before-change list.
struct RestartCssEffects;

/// Collect old computed styles for entities that have an `AnimStyle` component.
///
/// Returns a list of `(entity_bits, AnimStyle, ComputedStyle)` tuples for
/// entities with transition properties, used by transition detection.
pub(crate) fn collect_old_anim_styles(
    dom: &elidex_ecs::EcsDom,
    document: Entity,
) -> Vec<(u64, AnimStyle, ComputedStyle)> {
    let mut result = Vec::new();
    for (entity, (anim_style, computed)) in &mut dom
        .world()
        .query::<(Entity, (&AnimStyle, &ComputedStyle))>()
    {
        if (!anim_style.transition_property.is_empty() || !anim_style.animation_name.is_empty())
            && eligible_for_effects(dom, entity, document)
        {
            result.push((entity.to_bits().get(), anim_style.clone(), computed.clone()));
        }
    }
    result
}

/// Collect computed styles for entities that have `ComputedStyle` but no `AnimStyle`.
///
/// Used as baseline for entities that gain `AnimStyle` (transition-* properties)
/// during style re-resolution, so their first transition has a correct "from" value.
pub(crate) fn collect_computed_without_anim(
    dom: &elidex_ecs::EcsDom,
    document: Entity,
) -> HashMap<u64, ComputedStyle> {
    let mut result = HashMap::new();
    for (entity, (computed, anim)) in &mut dom
        .world()
        .query::<(Entity, (&ComputedStyle, Option<&AnimStyle>))>()
    {
        if anim.is_none() && dom.node_document(entity) == Some(document) {
            result.insert(entity.to_bits().get(), computed.clone());
        }
    }
    result
}

/// Compare old and new computed values and attach new transitions to their target.
///
/// Only compares properties listed in the entity's `transition-property` (or all
/// animatable properties when `transition-property: all`).
pub(crate) fn detect_and_start_transitions(
    result: &mut PipelineResult,
    old_styles: &[(u64, AnimStyle, ComputedStyle)],
    old_computed_no_anim: &HashMap<u64, ComputedStyle>,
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

    for &(entity_bits, ref old_anim_style, ref old_computed) in old_styles {
        let entity = Entity::from_bits(entity_bits);
        let Some(entity) = entity else { continue };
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
            .map(|a| AnimStyle::clone(&a));

        // Union of old and new transition-property lists for change detection.
        let comparison = new_anim_style.as_ref().unwrap_or(old_anim_style);
        let prop_sources: &[&[TransitionProperty]] = &[
            &old_anim_style.transition_property,
            &comparison.transition_property,
        ];
        let params_style = new_anim_style.as_ref().unwrap_or(old_anim_style);

        detect_changed_and_add(
            entity_bits,
            old_computed,
            &new_computed,
            prop_sources,
            params_style,
            registry,
            &mut result.dom,
            result.document,
            generation,
            start_time,
            &mut cancel_dispatches,
        );
    }

    // Handle entities that newly gained AnimStyle (were not in old_styles).
    let old_bits: std::collections::HashSet<u64> =
        old_styles.iter().map(|&(bits, _, _)| bits).collect();
    let new_styles: Vec<_> = result
        .dom
        .world()
        .query::<(Entity, &AnimStyle)>()
        .iter()
        .filter(|(entity, _)| result.dom.node_document(*entity) == Some(result.document))
        .map(|(entity, style)| (entity, style.clone()))
        .collect();
    for (entity, new_anim_style) in &new_styles {
        let bits = entity.to_bits().get();
        if old_bits.contains(&bits)
            || new_anim_style.transition_property.is_empty()
            || !eligible_for_effects(&result.dom, *entity, result.document)
        {
            continue;
        }
        let Some(old_computed) = old_computed_no_anim.get(&bits) else {
            continue;
        };
        let new_computed = {
            let Ok(c) = result.dom.world().get::<&ComputedStyle>(*entity) else {
                continue;
            };
            ComputedStyle::clone(&c)
        };
        let prop_sources: &[&[TransitionProperty]] = &[&new_anim_style.transition_property];

        detect_changed_and_add(
            bits,
            old_computed,
            &new_computed,
            prop_sources,
            new_anim_style,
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
/// CSS Animations Level 1 4.2: when `animation-name` on an element changes,
/// animations for removed names are cancelled (emitting `animationcancel`) and
/// animations for new names are started.
///
/// `old_styles` contains the pre-re-resolve `AnimStyle` snapshot. For the initial
/// render pass an empty slice (all names are considered new).
pub(crate) fn sync_css_animations(
    result: &mut PipelineResult,
    old_styles: &[(u64, AnimStyle, ComputedStyle)],
) {
    use elidex_css_anim::instance::AnimationInstance;

    // Build lookup from entity_bits -> old animation names (ordered Vec).
    let old_names_map: HashMap<u64, Vec<String>> = old_styles
        .iter()
        .map(|(bits, anim_style, _)| (*bits, anim_style.animation_name.clone()))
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
        let restart = result
            .dom
            .world_mut()
            .remove_one::<RestartCssEffects>(entity)
            .is_ok();
        let old_names_vec: Vec<&str> = old_names_map
            .get(entity_bits)
            .filter(|_| !restart)
            .map_or_else(Vec::new, |names| names.iter().map(String::as_str).collect());
        let new_names_vec: Vec<&str> = anim_style
            .animation_name
            .iter()
            .map(String::as_str)
            .collect();

        if old_names_vec != new_names_vec {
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
                if !repeated && old_names_vec.contains(&name.as_str()) {
                    continue;
                }
                if name == "none" {
                    continue;
                }
                if result.animation_engine.get_keyframes(name).is_none() {
                    continue;
                }
                let spec = build_animation_spec(name, i, anim_style);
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
            effects.update_animation_positions(
                &anim_style.animation_name,
                &anim_style.animation_play_state,
                timeline_time,
            );
        }
    }

    // Cancel animations for entities whose animation-name was cleared entirely
    // (no longer in `current` because filter requires non-empty animation_name).
    let current_set: std::collections::HashSet<u64> =
        current.iter().map(|(bits, _)| *bits).collect();
    for (entity_bits, old_names) in &old_names_map {
        if !old_names.is_empty() && !current_set.contains(entity_bits) {
            let events = cancel_target_animations(&result.dom, *entity_bits);
            cancel_events.extend(events);
        }
    }

    enqueue_events(&result.dom, result.document, cancel_events);
    if let Some(time) = timeline_time {
        result.produce_animation_events(time);
    }
}

fn has_repeated_names(names: &[&str]) -> bool {
    let mut seen = std::collections::HashSet::new();
    names.iter().any(|name| !seen.insert(*name))
}

/// Build a `SingleAnimationSpec` from `AnimStyle` lists with CSS cycling.
///
/// CSS Animations L1 5.2: when animation property lists have different lengths,
/// values cycle (index mod `list.len()`).
fn build_animation_spec(
    name: &str,
    index: usize,
    anim_style: &AnimStyle,
) -> elidex_css_anim::SingleAnimationSpec {
    use elidex_css_anim::style::{
        AnimationDirection, AnimationFillMode, IterationCount, PlayState,
    };
    use elidex_css_anim::timing::TimingFunction;

    let cycle = |list_len: usize| -> usize {
        if list_len == 0 {
            0
        } else {
            index % list_len
        }
    };

    elidex_css_anim::SingleAnimationSpec {
        name: name.to_string(),
        duration: anim_style
            .animation_duration
            .get(cycle(anim_style.animation_duration.len()))
            .copied()
            .unwrap_or(0.0),
        timing_function: anim_style
            .animation_timing_function
            .get(cycle(anim_style.animation_timing_function.len()))
            .cloned()
            .unwrap_or(TimingFunction::EASE),
        delay: anim_style
            .animation_delay
            .get(cycle(anim_style.animation_delay.len()))
            .copied()
            .unwrap_or(0.0),
        iteration_count: anim_style
            .animation_iteration_count
            .get(cycle(anim_style.animation_iteration_count.len()))
            .copied()
            .unwrap_or(IterationCount::default()),
        direction: anim_style
            .animation_direction
            .get(cycle(anim_style.animation_direction.len()))
            .copied()
            .unwrap_or(AnimationDirection::default()),
        fill_mode: anim_style
            .animation_fill_mode
            .get(cycle(anim_style.animation_fill_mode.len()))
            .copied()
            .unwrap_or(AnimationFillMode::default()),
        play_state: anim_style
            .animation_play_state
            .get(cycle(anim_style.animation_play_state.len()))
            .copied()
            .unwrap_or(PlayState::default()),
    }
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
    let previous = dom.world().get::<&ActiveAnimations>(entity).ok();
    let mut changed = Vec::new();
    for prop_name in elidex_css_anim::interpolate::ANIMATABLE_PROPERTIES {
        if !has_all && !named_props.contains(prop_name) {
            continue;
        }
        let old_val = elidex_style::get_computed_with_registry(prop_name, old_computed, registry);
        let new_val = elidex_style::get_computed_with_registry(prop_name, new_computed, registry);
        let running = previous.as_ref().and_then(|target| {
            target
                .active_transitions()
                .iter()
                .find(|t| t.property == *prop_name)
        });
        if running.is_some_and(|t| t.end_value() == &new_val) {
            continue;
        }
        let old_val = running
            .and_then(TransitionInstance::current_value)
            .unwrap_or(old_val);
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
    use elidex_css_anim::apply::apply_animated_value;

    let root = result.dom.first_element_child(result.document);
    let font_size = |dom: &elidex_ecs::EcsDom, entity| {
        dom.world()
            .get::<&ComputedStyle>(entity)
            .ok()
            .map(|style| style.font_size)
    };
    let initial_style = ComputedStyle::default();
    let initial_font = elidex_plugin::ResolveContext::default().root_font_size;
    let root_font_size = root
        .and_then(|e| font_size(&result.dom, e))
        .unwrap_or(initial_font);

    let mut samples = Vec::new();
    for (entity, effects) in &mut result.dom.world().query::<(Entity, &ActiveAnimations)>() {
        if effects.document != result.document.to_bits().get() {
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
        let target = result.dom.world().get::<&ComputedStyle>(entity).ok();
        let underlying_values = target.as_deref().map(|style| {
            let mut map = HashMap::new();
            for prop in elidex_css_anim::interpolate::ANIMATABLE_PROPERTIES {
                let v = elidex_style::get_computed_with_registry(prop, style, &result.registry);
                if !matches!(v, elidex_plugin::CssValue::Keyword(ref k) if k == "initial") {
                    map.insert((*prop).to_string(), v);
                }
            }
            map
        });

        let parent_style = inheritance_parent(&result.dom, entity)
            .and_then(|e| result.dom.world().get::<&ComputedStyle>(e).ok());
        let parent_style = parent_style.as_deref().unwrap_or(&initial_style);
        let parent_font = parent_style.font_size;
        let ctx = elidex_plugin::ResolveContext {
            em_base: font_size(&result.dom, entity).unwrap_or(parent_font),
            root_font_size,
            viewport: result.viewport,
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
            if let Some(progress) = anim.progress() {
                let kf_values = result.animation_engine.keyframe_values_for_target(
                    anim.name(),
                    f64::from(progress),
                    Some(anim.timing_function()),
                    &elidex_css_anim::engine::KeyframeTarget {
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
                                &result.registry,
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
    // All reference fonts and underlying endpoints come from this frame's cascade.
    for (entity, animated_values) in samples {
        if let Ok(mut style) = result.dom.world_mut().get::<&mut ComputedStyle>(entity) {
            for (property, value) in &animated_values {
                apply_animated_value(&mut style, property, value);
            }
        }
    }
}

#[cfg(test)]
mod grammar_tests;

#[cfg(test)]
mod frame_tests;
