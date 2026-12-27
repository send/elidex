//! Cross-producer and ownership cases at the document queue.
use super::*;

#[test]
fn large_negative_delay_preserves_progress_across_frames() {
    let mut p = build_pipeline_interactive(
        "<div></div>",
        "@keyframes fade { from { opacity: 0 } to { opacity: 1 } }
         div { animation: fade 3s linear -36028797018963968s infinite }",
    );
    let origin = clock(&mut p);
    let element = p.dom.query_by_tag("div")[0];
    for (seconds, expected) in [(0, 2.0 / 3.0), (1, 0.0), (2, 1.0 / 3.0), (3, 2.0 / 3.0)] {
        p.advance_animation_frame(origin + Duration::from_secs(seconds));
        re_render(&mut p);
        let opacity = p
            .dom
            .world()
            .get::<&ComputedStyle>(element)
            .unwrap()
            .opacity;
        assert!(
            (opacity - expected).abs() < f32::EPSILON,
            "t={seconds}: {opacity}"
        );
    }
}

#[test]
fn zero_duration_infinite_alternate_reverse_fills_forwards() {
    let mut p = build_pipeline_interactive("<div></div>",
        "@keyframes z {from {opacity:0} to {opacity:1}} div {opacity:0.35;animation:z 10s linear infinite alternate-reverse forwards} .zero {animation-duration:0s}");
    let origin = clock(&mut p);
    let e = p.dom.query_by_tag("div")[0];
    p.advance_animation_frame(origin + Duration::from_secs(2));
    p.dom.set_attribute(e, "class", "zero");
    re_render(&mut p);
    let before = p.dom.world().get::<&ComputedStyle>(e).unwrap().opacity;
    p.advance_animation_frame(origin + Duration::from_secs(3));
    let trace: Vec<_> = frames(&p)
        .into_iter()
        .map(|(_, event)| anim_event_to_payload(&event).0)
        .collect();
    assert_eq!(trace, ["animationend"]);
    re_render(&mut p);
    let after = p.dom.world().get::<&ComputedStyle>(e).unwrap().opacity;
    assert_eq!((before, after), (1.0, 1.0));
}

#[test]
fn effects_removed_before_their_first_frame_emit_no_events() {
    let mut p = build_pipeline_interactive("<div></div>",
        "@keyframes z {to {color:red}} div {opacity:1;transition-property:none} .on {opacity:0;transition-property:opacity;transition-duration:5s;animation:z 5s linear}");
    let origin = clock(&mut p);
    let e = p.dom.query_by_tag("div")[0];
    p.advance_animation_frame(origin + Duration::from_secs(1));
    p.dom.set_attribute(e, "class", "on");
    re_render(&mut p);
    {
        let target = p.dom.world().get::<&ActiveAnimations>(e).unwrap();
        assert_eq!(target.active_transitions().len(), 1);
        assert_eq!(target.active_animations().len(), 1);
    }
    p.dom.remove_attribute(e, "class");
    re_render(&mut p);
    p.advance_animation_frame(origin + Duration::from_secs(2));
    let names: Vec<_> = frames(&p)
        .into_iter()
        .map(|(_, event)| anim_event_to_payload(&event).0)
        .collect();
    assert!(names.is_empty(), "{names:?}");
}

#[test]
fn zero_duration_edit_respects_fill_at_frozen_time() {
    let mut p = build_pipeline_interactive("<div></div>",
        "@keyframes z {from {opacity:0} to {opacity:1}} div {opacity:0.35;animation:z 10s linear} .zero {animation-duration:0s;animation-fill-mode:none}");
    let origin = clock(&mut p);
    let e = p.dom.query_by_tag("div")[0];
    p.advance_animation_frame(origin + Duration::from_secs(2));
    p.dom.set_attribute(e, "class", "zero");
    re_render(&mut p);
    let before = p.dom.world().get::<&ComputedStyle>(e).unwrap().opacity;
    p.advance_animation_frame(origin + Duration::from_secs(3));
    let trace: Vec<_> = frames(&p)
        .into_iter()
        .map(|(_, event)| anim_event_to_payload(&event).0)
        .collect();
    assert_eq!(trace, ["animationend"]);
    re_render(&mut p);
    let after = p.dom.world().get::<&ComputedStyle>(e).unwrap().opacity;
    assert_eq!((before, after), (0.35, 0.35));
}

#[test]
fn paused_survivor_retimes_at_held_time() {
    use elidex_css_anim::engine::AnimationEventKind::End;
    let mut p = build_pipeline_interactive("<div></div>",
        "@keyframes a {from {opacity:0} to {opacity:1}} @keyframes b {from {opacity:1} to {opacity:0}} div {animation-name:a,b;animation-duration:1s,8s;animation-iteration-count:10,1} .paused {animation-play-state:running,paused} .swap {animation-name:b,a;animation-play-state:paused,running;animation-iteration-count:1,10}");
    let origin = clock(&mut p);
    p.advance_animation_frame(origin + Duration::from_secs(2));
    let target = p.dom.query_by_tag("div")[0];
    p.dom.set_attribute(target, "class", "paused");
    re_render(&mut p);
    p.advance_animation_frame(origin + Duration::from_secs(3));
    p.dom.set_attribute(target, "class", "swap");
    re_render(&mut p);
    p.advance_animation_frame(origin + Duration::from_secs(4));
    let seen: Vec<_> = frames(&p)
        .into_iter()
        .filter_map(|(_, e)| match e {
            AnimationEvent::Animation(a) if a.name == "b" => Some((a.kind, a.elapsed_time)),
            _ => None,
        })
        .collect();
    assert_eq!(seen, [(End, 1.0)]);
}

#[test]
fn delay_edit_after_to_before_event_order() {
    use elidex_css_anim::engine::AnimationEventKind::{End, Start};
    let mut p = build_pipeline_interactive("<div></div>",
        "@keyframes a {from {opacity:0} to {opacity:1}} div {animation-name:a;animation-duration:1s;animation-fill-mode:forwards} .later {animation-delay:10s}");
    let origin = clock(&mut p);
    p.advance_animation_frame(origin + Duration::from_secs(2));
    let target = p.dom.query_by_tag("div")[0];
    p.dom.set_attribute(target, "class", "later");
    re_render(&mut p);
    assert!(
        p.needs_animation_frame(),
        "retiming the only filled effect requests a sample"
    );
    p.advance_animation_frame(origin + Duration::from_secs(3));
    let seen: Vec<_> = frames(&p)
        .into_iter()
        .filter_map(|(_, e)| match e {
            AnimationEvent::Animation(a) => Some((a.kind, a.elapsed_time, a.scheduled)),
            AnimationEvent::Transition(_) => None,
        })
        .collect();
    assert_eq!(seen, [(Start, 1.0, Some(2.0)), (End, 0.0, Some(2.0))]);
}

#[test]
fn two_restyles_between_frames() {
    let mut p = build_pipeline_interactive("<div></div>",
        "@keyframes a {from {opacity:0} to {opacity:1}} div {animation-name:a;animation-duration:10s;animation-iteration-count:5;animation-timing-function:linear} .short {animation-duration:1s}");
    let origin = clock(&mut p);
    p.advance_animation_frame(origin + Duration::from_secs(2));
    let target = p.dom.query_by_tag("div")[0];
    for (class, opacity) in [("short", 0.0), ("long", 0.2)] {
        p.dom.set_attribute(target, "class", class);
        re_render(&mut p);
        assert!(
            (p.dom.world().get::<&ComputedStyle>(target).unwrap().opacity - opacity).abs() < 1e-5
        );
    }
    p.advance_animation_frame(origin + Duration::from_secs(3));
    assert!(frames(&p).is_empty(), "{:?}", frames(&p));
}

#[test]
fn reordering_distinct_running_effects_changes_the_published_winner() {
    let mut p = crate::build_pipeline_interactive(
        "<div></div>",
        "@keyframes low { from { opacity:0.25 } to { opacity:0.25 } } @keyframes high { from { opacity:0.75 } to { opacity:0.75 } } div {animation-name:low,high;animation-duration:10s;animation-timing-function:linear} .swap {animation-name:high,low}",
    );
    let target = p.dom.query_by_tag("div")[0];
    crate::re_render(&mut p);
    assert_eq!(
        p.dom
            .world()
            .get::<&elidex_plugin::ComputedStyle>(target)
            .unwrap()
            .opacity,
        0.75,
        "initial winner"
    );
    p.dom.set_attribute(target, "class", "swap");
    crate::re_render(&mut p);
    assert_eq!(
        p.dom
            .world()
            .get::<&elidex_plugin::ComputedStyle>(target)
            .unwrap()
            .opacity,
        0.25,
        "winner after changing the list"
    );
}

#[test]
fn reordered_survivor_finishes_at_its_current_list_duration() {
    let mut p = build_pipeline_interactive(
        "<div></div>",
        "@keyframes first {from {opacity:0} to {opacity:1}} @keyframes second {from {opacity:1} to {opacity:0}} div {animation-name:first,second;animation-duration:2s,8s;animation-timing-function:linear} .swap {animation-name:second,first}",
    );
    let origin = clock(&mut p);
    p.advance_animation_frame(origin + Duration::from_secs(1));
    let target = p.dom.query_by_tag("div")[0];
    p.dom.set_attribute(target, "class", "swap");
    re_render(&mut p);
    p.advance_animation_frame(origin + Duration::from_secs(2));
    let finished: Vec<_> = frames(&p)
        .into_iter()
        .filter_map(|(_, event)| match event {
            AnimationEvent::Animation(a)
                if a.kind == elidex_css_anim::engine::AnimationEventKind::End =>
            {
                Some(a.name)
            }
            _ => None,
        })
        .collect();
    assert_eq!(finished, ["second"]);
}

#[test]
fn all_eight_queued_kinds_stay_with_the_producing_document_after_adoption() {
    for reuse in [false, true] {
        let mut pipeline = build_pipeline_interactive(
        "<div id='target'></div>",
        "@keyframes short {to {color:red}} @keyframes long {to {opacity:0}} div {color:black;opacity:1;transition-property:color,opacity;transition-duration:1s,10s;transition-timing-function:linear} .run {color:blue;opacity:0.2;animation-name:short,long;animation-duration:1s,10s;animation-iteration-count:2,1;animation-timing-function:linear}",
    );
        let origin = clock(&mut pipeline);
        let producer = pipeline.document;
        let target = pipeline.dom.query_by_tag("div")[0];
        eval(&mut pipeline, "var t=document.getElementById('target'); t.setAttribute('events',''); for(const kind of ['animationstart','animationiteration','animationend','animationcancel','transitionrun','transitionstart','transitionend','transitioncancel']) t.addEventListener(kind,e=>t.setAttribute('events',t.getAttribute('events')+e.type+';'));");
        pipeline.dom.set_attribute(target, "class", "run");
        re_render(&mut pipeline);
        pipeline.produce_animation_events(0.0);
        pipeline.produce_animation_events(1.0);
        pipeline
            .dom
            .world()
            .get::<&mut DocumentTimeline>(producer)
            .unwrap()
            .sample_frame(origin + Duration::from_secs(2));
        pipeline.produce_animation_events(2.0);
        // Disconnecting at the sampled time cancels just the remaining long effects.
        let parent = pipeline.dom.get_parent(target).unwrap();
        assert!(pipeline.dom.remove_child(parent, target));
        pipeline.reconcile_animation_targets();
        assert!(!pipeline.has_running_animations());
        assert!(pipeline.needs_animation_frame());
        let receiver = pipeline.dom.create_document_node();
        pipeline.dom.set_document_visibility(receiver, true);
        pipeline
            .dom
            .world_mut()
            .insert(
                receiver,
                (
                    DocumentTimeline::new(origin),
                    PendingAnimationEvents::default(),
                ),
            )
            .unwrap();
        assert!(pipeline.dom.append_child(receiver, target));
        pipeline.document = receiver;
        pipeline.advance_animation_frame(origin + Duration::from_secs(3));
        assert!(frames(&pipeline).is_empty());
        assert_eq!(
            pipeline.dom.get_attribute(target, "events"),
            Some("".into())
        );
        let replacement = if reuse {
            assert!(pipeline.dom.destroy_entity(target));
            pipeline.document = producer;
            eval(&mut pipeline, "var r=document.createElement('span');r.id='replacement';document.body.appendChild(r);for(const k of ['animationstart','animationiteration','animationend','animationcancel','transitionrun','transitionstart','transitionend','transitioncancel'])r.addEventListener(k,()=>r.setAttribute('delivered','yes'));");
            let replacement = pipeline.dom.query_by_tag("span")[0];
            assert_eq!(replacement.id(), target.id());
            assert_ne!(replacement, target);
            Some(replacement)
        } else {
            None
        };
        pipeline.document = producer;
        pipeline.advance_animation_frame(origin + Duration::from_secs(3));
        let batch = frames(&pipeline);
        let mut expected_trace = String::new();
        let mut kinds = std::collections::BTreeSet::new();
        for (entity, event) in &batch {
            assert_eq!(*entity, target.to_bits().get());
            let (name, _) = anim_event_to_payload(event);
            kinds.insert(name);
            expected_trace.push_str(name);
            expected_trace.push(';');
        }
        assert_eq!(kinds.len(), 8, "{expected_trace}");
        let check_delivery = |p: &PipelineResult| {
            if let Some(new_target) = replacement {
                assert!(p.dom.get_attribute(new_target, "delivered").is_none());
            } else {
                assert_eq!(
                    p.dom
                        .get_attribute(target, "events")
                        .as_ref()
                        .and_then(|v| v.as_scalar()),
                    Some(expected_trace.as_str())
                );
            }
        };
        check_delivery(&pipeline);
        pipeline.advance_animation_frame(origin + Duration::from_secs(4));
        assert!(frames(&pipeline).is_empty());
        check_delivery(&pipeline);
    }
}

#[test]
fn list_replacement_orders_cancel_before_survivor_boundary_and_incoming_start() {
    use elidex_css_anim::engine::AnimationEventKind::{Cancel, End, Iteration, Start};

    let mut pipeline = build_pipeline_interactive(
        "<div id='target'></div>",
        "@keyframes keep {to {color:red}} @keyframes leave {to {opacity:0}} @keyframes enter {to {color:blue}} div {animation-name:keep,leave;animation-duration:1s;animation-iteration-count:3} .replaced {animation-name:enter,keep}",
    );
    let origin = clock(&mut pipeline);
    let target = pipeline.dom.query_by_tag("div")[0];
    let identities = |p: &PipelineResult| {
        p.dom
            .world()
            .get::<&ActiveAnimations>(target)
            .unwrap()
            .active_animations()
            .iter()
            .map(|effect| (effect.name().to_owned(), effect.id))
            .collect::<HashMap<_, _>>()
    };
    let old = identities(&pipeline);
    pipeline.advance_animation_frame(origin + Duration::from_millis(500));
    pipeline
        .dom
        .world()
        .get::<&mut DocumentTimeline>(pipeline.document)
        .unwrap()
        .sample_frame(origin + Duration::from_secs(1));
    pipeline.produce_animation_events(1.0);
    pipeline.dom.set_attribute(target, "class", "replaced");
    re_render(&mut pipeline);
    let new = identities(&pipeline);
    assert_eq!(new["keep"], old["keep"]);
    assert_ne!(new["enter"], old["leave"]);
    pipeline.advance_animation_frame(origin + Duration::from_millis(1010));
    let rows = |p: &PipelineResult| {
        frames(p)
            .into_iter()
            .map(|(_, event)| {
                let AnimationEvent::Animation(event) = event else {
                    panic!("expected CSS animation")
                };
                (
                    event.kind,
                    event.instance,
                    event.elapsed_time,
                    event.list_position,
                )
            })
            .collect::<Vec<_>>()
    };
    let batch = rows(&pipeline);
    assert_eq!(batch[0], (Cancel, old["leave"], 1.0, 1));
    assert!(batch.contains(&(Iteration, old["keep"], 1.0, 1)));
    assert_eq!(batch.iter().filter(|e| e.0 == Start).count(), 1);
    assert!(batch.contains(&(Start, new["enter"], 0.0, 0)));
    pipeline.advance_animation_frame(origin + Duration::from_secs(2));
    assert_eq!(
        rows(&pipeline),
        [
            (Iteration, new["enter"], 1.0, 0),
            (Iteration, old["keep"], 2.0, 1)
        ]
    );
    pipeline.advance_animation_frame(origin + Duration::from_secs(3));
    assert_eq!(
        rows(&pipeline),
        [
            (Iteration, new["enter"], 2.0, 0),
            (End, old["keep"], 3.0, 1)
        ]
    );
}

#[test]
fn connected_slot_exclusion_and_reparenting_preserve_playback() {
    let mut pipeline = build_pipeline_interactive(
        "<main></main><section><div slot='one'></div></section>",
        "@keyframes z {to {opacity:0}} div {animation:z 4s linear}",
    );
    let origin = clock(&mut pipeline);
    let host = pipeline.dom.query_by_tag("section")[0];
    let child = pipeline.dom.query_by_tag("div")[0];
    let root = pipeline
        .dom
        .attach_shadow_with_init(host, elidex_ecs::ShadowInit::default())
        .unwrap();
    let slot = pipeline.dom.create_element_with_owner(
        "slot",
        elidex_ecs::Attributes::default(),
        pipeline.dom.node_document_for_new_nodes(root),
    );
    pipeline.dom.set_attribute(slot, "name", "one");
    assert!(pipeline.dom.append_child(root, slot));
    re_render(&mut pipeline);
    let sample = |p: &PipelineResult| {
        let state = p.dom.world().get::<&ActiveAnimations>(child).unwrap();
        let effect = &state.active_animations()[0];
        (effect.id, effect.current_time())
    };
    assert_eq!(pipeline.dom.current_assigned_slot(child, false), Some(slot));
    let original = sample(&pipeline).0;
    pipeline.advance_animation_frame(origin + Duration::from_secs(1));
    pipeline.dom.set_attribute(child, "slot", "missing");
    re_render(&mut pipeline);
    assert_eq!(pipeline.dom.current_assigned_slot(child, false), None);
    pipeline.advance_animation_frame(origin + Duration::from_secs(2));
    assert_eq!(sample(&pipeline), (original, Some(2.0)));
    let new_parent = pipeline.dom.query_by_tag("main")[0];
    assert!(pipeline.dom.append_child(new_parent, child));
    re_render(&mut pipeline);
    pipeline.advance_animation_frame(origin + Duration::from_secs(3));
    assert_eq!(sample(&pipeline), (original, Some(3.0)));
    assert!(frames(&pipeline).is_empty());
}

#[test]
fn detachment_during_delay_reports_only_elapsed_active_time() {
    for (delay, positive) in [("2s", true), ("-0.5s", false)] {
        let css = format!("@keyframes z {{to {{color:red}}}} div {{opacity:1;transition-property:opacity;transition-duration:3s;transition-delay:{delay}}} .on {{opacity:0;animation-name:z;animation-duration:3s;animation-delay:{delay}}}");
        let mut pipeline = build_pipeline_interactive("<div></div>", &css);
        let origin = clock(&mut pipeline);
        let target = pipeline.dom.query_by_tag("div")[0];
        pipeline.dom.set_attribute(target, "class", "on");
        re_render(&mut pipeline);
        pipeline.advance_animation_frame(origin + Duration::from_millis(500));
        let event_rows = |p: &PipelineResult| {
            frames(p)
                .into_iter()
                .map(|(_, event)| {
                    let name = anim_event_to_payload(&event).0;
                    let elapsed = match event {
                        AnimationEvent::Animation(e) => e.elapsed_time,
                        AnimationEvent::Transition(e) => e.elapsed_time,
                    };
                    (name, elapsed)
                })
                .collect::<Vec<_>>()
        };
        let expected = if positive {
            vec![("transitionrun", 0.0)]
        } else {
            vec![
                ("transitionrun", 0.5),
                ("transitionstart", 0.5),
                ("animationstart", 0.5),
            ]
        };
        assert_eq!(event_rows(&pipeline), expected);
        let parent = pipeline.dom.get_parent(target).unwrap();
        assert!(pipeline.dom.remove_child(parent, target));
        re_render(&mut pipeline);
        pipeline.advance_animation_frame(origin + Duration::from_secs(1));
        let elapsed = if positive { 0.0 } else { 1.0 };
        assert_eq!(
            event_rows(&pipeline),
            [("transitioncancel", elapsed), ("animationcancel", elapsed)]
        );
        pipeline.advance_animation_frame(origin + Duration::from_secs(8));
        assert!(frames(&pipeline).is_empty());
    }
}

#[test]
fn later_transition_generation_breaks_tied_delayed_start_on_one_target() {
    let mut pipeline = build_pipeline_interactive("<div></div>", "div {opacity:1;color:black;transition-property:opacity,color;transition-duration:5s;transition-delay:2s,1s} .first {opacity:0} .both {opacity:0;color:red}");
    let origin = clock(&mut pipeline);
    let target = pipeline.dom.query_by_tag("div")[0];
    pipeline.dom.set_attribute(target, "class", "first");
    re_render(&mut pipeline);
    pipeline.advance_animation_frame(origin + Duration::from_secs(1));
    pipeline.dom.set_attribute(target, "class", "both");
    re_render(&mut pipeline);
    pipeline.advance_animation_frame(origin + Duration::from_secs(2));
    let starts: Vec<_> = frames(&pipeline)
        .into_iter()
        .filter_map(|(_, event)| match event {
            AnimationEvent::Transition(e)
                if e.kind == elidex_css_anim::engine::TransitionEventKind::Start =>
            {
                Some((e.property, e.generation, e.scheduled))
            }
            _ => None,
        })
        .collect();
    assert_eq!(starts.len(), 2);
    assert_eq!(starts[0].0, "opacity");
    assert_eq!(starts[1].0, "color");
    assert!(starts[0].1 < starts[1].1);
    assert_eq!((starts[0].2, starts[1].2), (Some(2.0), Some(2.0)));
}

#[test]
fn replacing_same_generation_transitions_dispatches_cancel_then_incoming_run_and_start() {
    let mut pipeline = build_pipeline_interactive(
        "<div id='target'></div>",
        "div {opacity:1;color:black;transition-property:opacity,color;transition-duration:1s;transition-timing-function:linear} .outgoing {opacity:0;color:red} .incoming {opacity:0.75;color:blue}",
    );
    let origin = clock(&mut pipeline);
    let target = pipeline.dom.query_by_tag("div")[0];
    eval(&mut pipeline, "var t=document.getElementById('target');t.setAttribute('events','');for(const k of ['transitionrun','transitionstart','transitioncancel','transitionend'])t.addEventListener(k,e=>t.setAttribute('events',t.getAttribute('events')+e.type+':'+e.propertyName+';'));");
    pipeline.dom.set_attribute(target, "class", "outgoing");
    re_render(&mut pipeline);
    pipeline.advance_animation_frame(origin + Duration::from_millis(500));
    let starts =
        "transitionrun:color;transitionstart:color;transitionrun:opacity;transitionstart:opacity;";
    assert_eq!(
        pipeline
            .dom
            .get_attribute(target, "events")
            .as_ref()
            .and_then(|v| v.as_scalar()),
        Some(starts)
    );
    pipeline.dom.set_attribute(target, "class", "incoming");
    re_render(&mut pipeline);
    pipeline.advance_animation_frame(origin + Duration::from_secs(1));
    let replacements = format!("{starts}transitioncancel:color;transitioncancel:opacity;{starts}");
    assert_eq!(
        pipeline
            .dom
            .get_attribute(target, "events")
            .as_ref()
            .and_then(|v| v.as_scalar()),
        Some(replacements.as_str())
    );
    pipeline.advance_animation_frame(origin + Duration::from_millis(1500));
    assert_eq!(
        pipeline.dom.get_attribute(target, "events"),
        Some(format!("{replacements}transitionend:color;transitionend:opacity;").into())
    );
}

#[test]
fn selective_css_name_removal_preserves_transition_and_surviving_playback() {
    let mut pipeline = build_pipeline_interactive(
        "<div></div>",
        "@keyframes a {to {font-size:20px}} @keyframes b {to {color:red}} div {opacity:1;transition:opacity 4s linear;animation-name:a,b;animation-duration:4s} .fade {opacity:0} .one {animation-name:b}",
    );
    let origin = clock(&mut pipeline);
    let target = pipeline.dom.query_by_tag("div")[0];
    pipeline.dom.set_attribute(target, "class", "fade");
    re_render(&mut pipeline);
    pipeline.advance_animation_frame(origin + Duration::from_secs(1));
    let read = |p: &PipelineResult| {
        let effects = p.dom.world().get::<&ActiveAnimations>(target).unwrap();
        let transition = &effects.active_transitions()[0];
        let survivor = effects
            .active_animations()
            .iter()
            .find(|e| e.name() == "b")
            .unwrap();
        (
            transition.id,
            transition.current_value(),
            survivor.id,
            survivor.current_time(),
        )
    };
    let before = read(&pipeline);
    pipeline.dom.set_attribute(target, "class", "fade one");
    re_render(&mut pipeline);
    assert_eq!(read(&pipeline), before);
    pipeline.advance_animation_frame(origin + Duration::from_secs(2));
    assert!(
        matches!(&frames(&pipeline)[..], [(_, AnimationEvent::Animation(event))] if event.kind==elidex_css_anim::engine::AnimationEventKind::Cancel && event.name=="a" && event.elapsed_time==1.0)
    );
    let after = read(&pipeline);
    assert_eq!((before.0, before.2), (after.0, after.2));
    assert_ne!(before.1, after.1);
    assert_eq!((before.3, after.3), (Some(1.0), Some(2.0)));
}

#[test]
fn document_drains_keep_each_producers_full_batch_and_instance_ids() {
    use elidex_css_anim::instance::{AnimationInstance, TransitionInstance};
    use elidex_css_anim::timing::TimingFunction;
    use elidex_plugin::CssValue;

    let mut pipeline = build_pipeline_interactive(
        "<div id='one'></div><div id='two'></div>",
        "div {animation-name:short,long;animation-duration:1s,10s;animation-iteration-count:2,1}",
    );
    let origin = clock(&mut pipeline);
    let first = pipeline.document;
    let second = pipeline.dom.create_document_node();
    pipeline.dom.set_document_visibility(second, true);
    let targets = pipeline.dom.query_by_tag("div");
    assert!(pipeline.dom.append_child(second, targets[1]));
    let mut timeline = DocumentTimeline::new(origin);
    timeline.sample_frame(origin);
    pipeline
        .dom
        .world_mut()
        .insert(second, (timeline, PendingAnimationEvents::default()))
        .unwrap();
    for (doc, target) in [(first, targets[0]), (second, targets[1])] {
        pipeline.document = doc;
        let mut effects = ActiveAnimations::new(doc.to_bits().get());
        {
            let style = pipeline.dom.world().get::<&AnimStyle>(target).unwrap();
            for i in 0..style.animation_name.len() {
                let Some(spec) = style.animation_spec(i) else {
                    continue;
                };
                let mut anim = AnimationInstance::new(&spec, 0.0);
                anim.list_position = i;
                effects.add_animation(target.to_bits().get(), anim);
            }
        }
        for (name, duration) in [("opacity", 0.5), ("color", 10.0)] {
            let transition = TransitionInstance::new(
                name.into(),
                CssValue::Number(0.0),
                CssValue::Number(1.0),
                duration,
                0.0,
                TimingFunction::Linear,
            );
            assert!(effects
                .add_transition(target.to_bits().get(), transition)
                .is_empty());
        }
        pipeline
            .dom
            .world_mut()
            .insert_one(target, effects)
            .unwrap();
        pipeline.produce_animation_events(0.0);
        pipeline.produce_animation_events(1.0);
        pipeline
            .dom
            .world()
            .get::<&mut DocumentTimeline>(doc)
            .unwrap()
            .sample_frame(origin + Duration::from_secs(2));
        pipeline.produce_animation_events(2.0);
        assert!(pipeline.dom.destroy_entity(target));
    }
    for (document, owner) in [(first, targets[0]), (second, targets[1])] {
        pipeline.document = document;
        pipeline.advance_animation_frame(origin + Duration::from_secs(3));
        let batch = frames(&pipeline);
        let trace: Vec<_> = batch
            .iter()
            .map(|(id, e)| {
                assert_eq!(*id, owner.to_bits().get());
                anim_event_to_payload(e).0
            })
            .collect();
        assert_eq!(
            trace,
            [
                "transitionrun",
                "transitionstart",
                "transitionrun",
                "transitionstart",
                "animationstart",
                "animationstart",
                "transitionend",
                "animationiteration",
                "transitioncancel",
                "animationcancel",
                "animationend"
            ]
        );
        let identity = |event: &AnimationEvent| match event {
            AnimationEvent::Transition(e) => e.instance,
            AnimationEvent::Animation(e) => e.instance,
        };
        assert_eq!(identity(&batch[4].1), identity(&batch[7].1));
        assert_eq!(identity(&batch[4].1), identity(&batch[10].1));
        assert_eq!(identity(&batch[5].1), identity(&batch[9].1));
        pipeline.advance_animation_frame(origin + Duration::from_secs(4));
        assert!(frames(&pipeline).is_empty());
    }
}

#[test]
fn unresolved_cancellation_sorts_before_an_earlier_enqueued_resolved_one() {
    let mut pipeline = build_pipeline_interactive(
        "<div></div><div></div>",
        "@keyframes z { to {opacity:0} } div {animation:z 3s linear}",
    );
    let origin = clock(&mut pipeline);
    let targets = pipeline.dom.query_by_tag("div");
    pipeline.advance_animation_frame(origin + Duration::from_secs(1));
    assert!(pipeline.dom.destroy_entity(targets[0]));
    let doc = pipeline.document;
    let previous = pipeline
        .dom
        .world_mut()
        .remove_one::<DocumentTimeline>(doc)
        .unwrap();
    pipeline
        .dom
        .world_mut()
        .insert_one(doc, DocumentTimeline::new(origin))
        .unwrap();
    assert!(pipeline.dom.destroy_entity(targets[1]));
    pipeline.dom.world_mut().insert_one(doc, previous).unwrap();
    pipeline.advance_animation_frame(origin + Duration::from_secs(2));
    let times: Vec<_> = frames(&pipeline)
        .into_iter()
        .map(|(entity, event)| {
            let AnimationEvent::Animation(e) = event else {
                panic!("expected CSS animation")
            };
            (entity, e.scheduled)
        })
        .collect();
    assert_eq!(
        times,
        [
            (targets[1].to_bits().get(), None),
            (targets[0].to_bits().get(), Some(1.0))
        ]
    );
}

#[test]
fn adopted_transition_restarts_from_connected_before_and_after_styles_in_its_new_document() {
    for delay in [0, 2] {
        let style =
            |opacity: &str| format!("opacity:{opacity};transition:opacity 5s linear {delay}s");
        let mut pipeline = build_pipeline_interactive("<div></div>", "");
        let origin = clock(&mut pipeline);
        let first = pipeline.document;
        let target = pipeline.dom.query_by_tag("div")[0];
        pipeline.dom.set_attribute(target, "style", style("1"));
        re_render(&mut pipeline);
        pipeline.dom.set_attribute(target, "style", style("0"));
        re_render(&mut pipeline);
        let transition = |p: &PipelineResult| {
            p.dom
                .world()
                .get::<&ActiveAnimations>(target)
                .unwrap()
                .active_transitions()[0]
                .clone()
        };
        let original = transition(&pipeline);
        pipeline.advance_animation_frame(origin + Duration::from_millis(500));
        // Make the destination the root selected by the production style resolver.
        let second = pipeline.dom.create_document_root();
        pipeline.dom.set_document_visibility(second, true);
        pipeline
            .dom
            .world_mut()
            .insert(
                second,
                (
                    DocumentTimeline::new(origin),
                    PendingAnimationEvents::default(),
                ),
            )
            .unwrap();
        assert!(pipeline.dom.append_child(second, target));
        pipeline.document = second;
        pipeline.reconcile_animation_targets();
        assert!(pipeline
            .dom
            .world()
            .get::<&ActiveAnimations>(target)
            .is_err());
        pipeline.advance_animation_frame(origin + Duration::from_secs(10));
        assert!(frames(&pipeline).is_empty());
        pipeline.dom.set_attribute(target, "style", style("0.5"));
        re_render(&mut pipeline);
        pipeline.dom.set_attribute(target, "style", style("0.8"));
        re_render(&mut pipeline);
        let replacement = transition(&pipeline);
        assert_ne!(original.id, replacement.id);
        assert_eq!(replacement.start_time, 10.0);
        pipeline.document = first;
        pipeline.advance_animation_frame(origin + Duration::from_secs(11));
        let elapsed = if delay == 0 { 0.5 } else { 0.0 };
        assert!(
            matches!(&frames(&pipeline)[..], [(_,AnimationEvent::Transition(e))] if e.instance==original.id && e.kind==elidex_css_anim::engine::TransitionEventKind::Cancel && e.elapsed_time==elapsed)
        );
        pipeline.advance_animation_frame(origin + Duration::from_secs(12));
        assert!(frames(&pipeline).is_empty());
    }
}

#[test]
fn staggered_effects_ending_together_follow_the_live_animation_name_order() {
    let mut pipeline=build_pipeline_interactive("<div id='target'></div>", "@keyframes first {to {opacity:0}} @keyframes later {to {color:blue}} div {animation:first 2s linear} .both {animation-name:later,first;animation-duration:1s,2s}");
    let origin = clock(&mut pipeline);
    let target = pipeline.dom.query_by_tag("div")[0];
    eval(&mut pipeline,"var t=document.getElementById('target');t.setAttribute('ends','');t.addEventListener('animationend',e=>t.setAttribute('ends',t.getAttribute('ends')+e.animationName+';'));");
    pipeline.advance_animation_frame(origin + Duration::from_secs(1));
    pipeline.dom.set_attribute(target, "class", "both");
    re_render(&mut pipeline);
    pipeline.advance_animation_frame(origin + Duration::from_secs(2));
    assert_eq!(
        pipeline.dom.get_attribute(target, "ends"),
        Some("later;first;".into())
    );
}

#[test]
fn detached_animation_cancels_before_rule_free_adoption_and_starts_fresh_in_destination() {
    use elidex_css_anim::engine::AnimationEventKind::{Cancel, Start};
    let mut pipeline=build_pipeline_interactive("<style>@keyframes z {to {opacity:0}} .run {animation:z 1s linear}</style><div class='run'></div>","");
    let origin = clock(&mut pipeline);
    let original_doc = pipeline.document;
    let target = pipeline.dom.query_by_tag("div")[0];
    let id = |p: &PipelineResult| {
        p.dom
            .world()
            .get::<&ActiveAnimations>(target)
            .unwrap()
            .active_animations()[0]
            .id
    };
    re_render(&mut pipeline);
    assert!(
        pipeline
            .dom
            .world()
            .get::<&ActiveAnimations>(target)
            .is_ok(),
        "initial author style must create z"
    );
    let old_id = id(&pipeline);
    pipeline.advance_animation_frame(origin + Duration::from_millis(500));
    let parent = pipeline.dom.get_parent(target).unwrap();
    assert!(pipeline.dom.remove_child(parent, target));
    re_render(&mut pipeline);
    assert!(pipeline
        .dom
        .world()
        .get::<&ActiveAnimations>(target)
        .is_err());
    let destination = pipeline.dom.create_document_root();
    pipeline.dom.set_document_visibility(destination, true);
    pipeline
        .dom
        .world_mut()
        .insert(
            destination,
            (
                DocumentTimeline::new(origin),
                PendingAnimationEvents::default(),
            ),
        )
        .unwrap();
    assert!(pipeline.dom.append_child(destination, target));
    pipeline.dom.remove_attribute(target, "class");
    pipeline.advance_animation_frame(origin + Duration::from_secs(2));
    assert!(
        matches!(&frames(&pipeline)[..], [(_,AnimationEvent::Animation(e))] if e.kind==Cancel && e.instance==old_id && e.elapsed_time==0.5)
    );
    pipeline.document = destination;
    re_render(&mut pipeline);
    assert!(pipeline
        .dom
        .world()
        .get::<&ActiveAnimations>(target)
        .is_err());
    assert!(frames(&pipeline).is_empty());
    let owner = pipeline.dom.node_document_for_new_nodes(destination);
    let sheet =
        pipeline
            .dom
            .create_element_with_owner("style", elidex_ecs::Attributes::default(), owner);
    let text = pipeline.dom.create_text_with_owner(
        "@keyframes fresh {to {opacity:0}} .on {animation:fresh 1s linear}",
        owner,
    );
    assert!(pipeline.dom.append_child(destination, sheet));
    assert!(pipeline.dom.append_child(sheet, text));
    pipeline.dom.set_attribute(target, "class", "on");
    re_render(&mut pipeline);
    assert!(
        pipeline.animation_engine.get_keyframes("fresh").is_some(),
        "destination keyframes must be registered"
    );
    assert!(
        pipeline
            .dom
            .world()
            .get::<&ActiveAnimations>(target)
            .is_ok(),
        "destination style must start fresh"
    );
    let fresh = id(&pipeline);
    assert_ne!(old_id, fresh);
    pipeline.advance_animation_frame(origin + Duration::from_secs(4));
    assert!(
        matches!(&frames(&pipeline)[..], [(_,AnimationEvent::Animation(e))] if e.kind==Start && e.instance==fresh && e.elapsed_time==0.0)
    );
    pipeline.document = original_doc;
    pipeline.advance_animation_frame(origin + Duration::from_secs(5));
    assert!(frames(&pipeline).is_empty());
}

#[test]
fn authored_name_forms_select_rules_and_preserve_event_names() {
    let mut pipeline = build_pipeline_interactive(
        "<div id='target'></div>",
        r#"@keyframes "none" { to { opacity: 0 } }
           @keyframes "a,b" { to { color: red } }
           @keyframes Fade { to { color: green } }
           @keyframes "Spin" { to { color: blue } }
           div { animation-name: NoNe, "none", "a,b", "Fade", Spin, fade;
                 animation-duration: 20s, 1s, 2s, 3s, 4s, 5s }"#,
    );
    let origin = clock(&mut pipeline);
    let target = pipeline.dom.query_by_tag("div")[0];
    eval(&mut pipeline,"var t=document.getElementById('target');t.setAttribute('ends','');t.addEventListener('animationend',e=>t.setAttribute('ends',t.getAttribute('ends')+e.animationName+';'));");
    for (seconds, expected) in [
        (1, "none;"),
        (2, "none;a,b;"),
        (3, "none;a,b;Fade;"),
        (4, "none;a,b;Fade;Spin;"),
        (21, "none;a,b;Fade;Spin;"),
    ] {
        pipeline.advance_animation_frame(origin + Duration::from_secs(seconds));
        assert_eq!(
            pipeline.dom.get_attribute(target, "ends"),
            Some(expected.into())
        );
    }
}
