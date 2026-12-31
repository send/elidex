//! Replay through document selection, timeline sampling, queue delivery and CSS publication.
use super::*;
use crate::{build_pipeline_interactive, re_render};
use elidex_css_anim::timeline::DocumentTimeline;
use std::time::{Duration, Instant};

thread_local! {
    static TARGET_VISITS: std::cell::RefCell<Option<Vec<(Entity, &'static str)>>> = const { std::cell::RefCell::new(None) };
}

pub(super) fn visit(entity: Entity, phase: &'static str) {
    TARGET_VISITS.with_borrow_mut(|visits| {
        if let Some(visits) = visits {
            visits.push((entity, phase));
        }
    });
}

fn clock(p: &mut PipelineResult) -> Instant {
    let origin = Instant::now();
    let mut timeline = DocumentTimeline::new(origin);
    timeline.sample_frame(origin);
    // Recreate initial effects and their queued records on the synthetic clock.
    p.clear_document_animations();
    p.dom
        .world_mut()
        .insert(p.document, (timeline, PendingAnimationEvents::default()))
        .unwrap();
    sync_css_animations(p, &[]);
    origin
}

fn eval(p: &mut PipelineResult, source: &str) {
    let result = p.eval_script(source);
    assert!(result.error.is_none(), "{:?}", result.error);
}

fn frames(p: &PipelineResult) -> Vec<(u64, AnimationEvent)> {
    p.dom
        .world()
        .get::<&PendingAnimationEvents>(p.document)
        .unwrap()
        .received
        .clone()
}

// CSS Color 4 §15.5 and CSSOM §9: inheritance preserves the keyword.
// The owner of the image supplies the color, even between animation frames.
#[test]
fn inherited_gradient_currentcolor_follows_the_child_animation() {
    use elidex_plugin::CssColor;
    use elidex_render::DisplayItem;

    let mut p = build_pipeline_interactive(
        "<div><p id='child'></p></div>",
        "div {color:red; background:linear-gradient(currentcolor, transparent)}
         p {background:inherit; width:50px; height:30px; color:blue;
            animation:tint 1s linear forwards}
         @keyframes tint {from {color:blue} to {color:white}}",
    );
    let origin = clock(&mut p);
    let child = p.dom.query_by_tag("p")[0];
    for millis in [0, 500, 1000] {
        p.advance_animation_frame(origin + Duration::from_millis(millis));
        apply_active_animations(&mut p);
        let color = p.dom.world().get::<&ComputedStyle>(child).unwrap().color;
        match millis {
            0 => assert_eq!(color, CssColor::BLUE),
            1000 => assert_eq!(color, CssColor::WHITE),
            _ => assert!(color != CssColor::BLUE && color != CssColor::WHITE),
        }
        let list = elidex_render::build_display_list(&p.dom, &p.font_db);
        let colors: Vec<_> = list
            .ungrouped_items()
            .filter_map(|item| match item {
                DisplayItem::LinearGradient { stops, .. } => Some(stops[0].1),
                _ => None,
            })
            .collect();
        assert_eq!(colors, [CssColor::RED, color]);
        eval(&mut p, "if (!getComputedStyle(document.getElementById('child')).backgroundImage.includes('currentcolor')) throw Error('stop')");
    }
}

#[test]
fn backwards_fill_uses_the_starting_keyframe_until_active_start() {
    for (direction, fill, from, timing, before, active) in [
        (
            "normal",
            "backwards",
            "opacity:0;animation-timing-function:steps(2, jump-start)",
            "linear",
            0.0,
            0.5,
        ),
        (
            "alternate",
            "both",
            "opacity:0;animation-timing-function:steps(2, jump-start)",
            "linear",
            0.0,
            0.5,
        ),
        ("reverse", "backwards", "opacity:0", "linear", 1.0, 1.0),
        (
            "normal",
            "none",
            "opacity:0;animation-timing-function:steps(2, jump-start)",
            "linear",
            1.0,
            0.5,
        ),
    ] {
        let css = format!("@keyframes fade {{from {{{from}}} to {{opacity:1}}}} div {{animation-name:fade;animation-duration:1s;animation-delay:1s;animation-direction:{direction};animation-fill-mode:{fill};animation-timing-function:{timing}}}");
        let mut p = build_pipeline_interactive("<div></div>", &css);
        let origin = clock(&mut p);
        let target = p.dom.query_by_tag("div")[0];
        for (millis, expected) in [(500, before), (1000, active)] {
            p.advance_animation_frame(origin + Duration::from_millis(millis));
            apply_active_animations(&mut p);
            assert_eq!(
                p.dom.world().get::<&ComputedStyle>(target).unwrap().opacity,
                expected,
                "{direction} at {millis}ms"
            );
        }
    }
}

// The binary64 references below are exactly representable as binary32.
fn opacity_matches(actual: f32, reference: f32) -> bool {
    (reference.next_down()..=reference.next_up()).contains(&actual)
}

#[test]
fn sampled_opacity_allows_one_final_ulp() {
    for reference in [0.125_f32, 0.5] {
        assert!(opacity_matches(reference, reference));
        assert!(opacity_matches(reference.next_up(), reference));
        assert!(opacity_matches(reference.next_down(), reference));
        assert!(!opacity_matches(reference.next_up().next_up(), reference));
        assert!(!opacity_matches(
            reference.next_down().next_down(),
            reference
        ));
    }
}

#[test]
fn element_steps_apply_at_active_start_after_backwards_fill() {
    let mut p = build_pipeline_interactive("<div></div>",
        "@keyframes fade {from {opacity:0} to {opacity:1}} div {animation:fade 1s steps(2,jump-start) 1s backwards}");
    let origin = clock(&mut p);
    let target = p.dom.query_by_tag("div")[0];
    for (millis, opacity) in [(500, 0.0), (1000, 0.5), (1250, 0.5)] {
        p.advance_animation_frame(origin + Duration::from_millis(millis));
        apply_active_animations(&mut p);
        let actual = p.dom.world().get::<&ComputedStyle>(target).unwrap().opacity;
        assert!(
            opacity_matches(actual, opacity),
            "{actual} at {millis}ms, expected {opacity}"
        );
    }
}

#[path = "matrix_endpoint_tests.rs"]
mod matrix_endpoint_tests;
#[path = "primitive_pairing_tests.rs"]
mod primitive_pairing_tests;

#[test]
fn integer_transport_adjacent_transitions() {
    let mut p = build_pipeline_interactive("<div></div>", "div {order:16777216;z-index:16777216;transition:all 1s linear} .to {order:16777217;z-index:16777217}");
    let origin = clock(&mut p);
    let x = p.dom.query_by_tag("div")[0];
    p.dom.set_attribute(x, "class", "to");
    re_render(&mut p);
    assert_eq!(
        p.dom
            .world()
            .get::<&ActiveAnimations>(x)
            .unwrap()
            .active_transitions()
            .len(),
        2
    );
    p.advance_animation_frame(origin + Duration::from_millis(500));
    apply_active_animations(&mut p);
    let style = p.dom.world().get::<&ComputedStyle>(x).unwrap();
    assert_eq!((style.order, style.z_index), (16_777_217, Some(16_777_217)));
}

#[test]
fn integer_transport_auto_transition_eligibility() {
    use elidex_css_anim::engine::TransitionEventKind::Cancel;
    for (before, after, expected) in [("auto", "7", Some(7)), ("7", "auto", None)] {
        let mut p = build_pipeline_interactive(
            "<div></div>",
            &format!(
                "div {{z-index:{before};transition:z-index 1s linear}} .to {{z-index:{after}}}"
            ),
        );
        let origin = clock(&mut p);
        let x = p.dom.query_by_tag("div")[0];
        p.dom.set_attribute(x, "class", "to");
        re_render(&mut p);
        assert_eq!(
            p.dom.world().get::<&ComputedStyle>(x).unwrap().z_index,
            expected
        );
        assert!(p
            .dom
            .world()
            .get::<&ActiveAnimations>(x)
            .map_or(true, |a| a.active_transitions().is_empty()));
        p.advance_animation_frame(origin + Duration::from_millis(1));
        assert!(frames(&p).is_empty());
    }
    let mut p = build_pipeline_interactive(
        "<div></div>",
        "div {z-index:0;transition:z-index 1s linear} .run {z-index:8} .stop {z-index:auto}",
    );
    let origin = clock(&mut p);
    let x = p.dom.query_by_tag("div")[0];
    p.dom.set_attribute(x, "class", "run");
    re_render(&mut p);
    p.advance_animation_frame(origin + Duration::from_millis(250));
    p.dom.set_attribute(x, "class", "stop");
    re_render(&mut p);
    assert_eq!(
        p.dom.world().get::<&ComputedStyle>(x).unwrap().z_index,
        None
    );
    p.advance_animation_frame(origin + Duration::from_millis(251));
    assert!(
        matches!(frames(&p).as_slice(), [(_, AnimationEvent::Transition(e))] if e.kind == Cancel)
    );
}

#[test]
fn read_barrier_detached_child_keeps_its_transition_baseline() {
    for read in [false, true] {
        let mut p = build_pipeline_interactive(
            "<div id='parentBox'><p id='target'></p></div>",
            "div{width:200px} p{opacity:0;transition:opacity 1s linear} .end{opacity:1}",
        );
        let origin = clock(&mut p);
        let target = p.dom.query_by_tag("p")[0];
        let getter = if read {
            "if(getComputedStyle(par).width!=='200px')throw Error('parent width');"
        } else {
            ""
        };
        eval(&mut p,&format!("var par=document.getElementById('parentBox'),kid=document.getElementById('target');par.removeChild(kid);{getter}par.appendChild(kid);kid.setAttribute('class','end')"));
        re_render(&mut p);
        p.advance_animation_frame(origin + Duration::from_millis(500));
        apply_active_animations(&mut p);
        assert!(
            opacity_matches(
                p.dom.world().get::<&ComputedStyle>(target).unwrap().opacity,
                0.5
            ),
            "read={read}"
        );
    }
}

#[test]
fn read_barrier_transient_hidden_style_does_not_retire_animation() {
    for read in [false, true] {
        let mut p=build_pipeline_interactive("<div id='target'></div>","@keyframes fade {from{opacity:0}to{opacity:1}} div{width:100px;height:40px;animation:fade 10s linear}");
        let origin = clock(&mut p);
        let target = p.dom.query_by_tag("div")[0];
        let id = p
            .dom
            .world()
            .get::<&ActiveAnimations>(target)
            .unwrap()
            .active_animations()[0]
            .id;
        let getter = if read {
            "seen=getComputedStyle(t).width;"
        } else {
            "seen='100px';"
        };
        eval(&mut p,&format!("var t=document.getElementById('target'),seen='';new ResizeObserver(()=>{{t.style.display='none';{getter}t.style.display='block';document.body.setAttribute('seen',seen)}}).observe(t)"));
        p.deliver_layout_observations();
        eval(&mut p, "var seen=document.body.getAttribute('seen');if(seen!=='100px') throw Error('observer '+seen)");
        p.advance_animation_frame(origin + Duration::from_millis(500));
        re_render(&mut p);
        let effects = p.dom.world().get::<&ActiveAnimations>(target).unwrap();
        assert_eq!(effects.active_animations()[0].id, id, "read={read}");
    }
}

#[test]
fn layout_reads_leave_transition_start_and_baseline_to_the_frame() {
    for reads in 0..=2 {
        let mut p = build_pipeline_interactive(
            "<div id='t'></div>",
            "div {width:100px;opacity:0;transition:opacity 1s linear} .mid {width:125px;opacity:.75} .show {width:150px;opacity:1}",
        );
        let origin = clock(&mut p);
        let target = p.dom.query_by_tag("div")[0];
        eval(
            &mut p,
            &format!(
                r"
            var t=document.getElementById('t');
            if ({reads} === 2 && getComputedStyle(t).width !== '100px') throw Error('initial width');
            t.setAttribute('class','mid');
            if ({reads} === 2 && getComputedStyle(t).width !== '125px') throw Error('mid width');
            t.setAttribute('class','show');
            if ({reads} > 0 && getComputedStyle(t).getPropertyValue('width') !== '150px') throw Error('final width');
        "
            ),
        );
        assert!(!p
            .dom
            .world()
            .get::<&ActiveAnimations>(target)
            .is_ok_and(|effects| !effects.active_transitions().is_empty()));
        re_render(&mut p);
        assert!(p.dom.world().get::<&BeforeChange>(target).is_err());
        let opacity =
            |p: &PipelineResult| p.dom.world().get::<&ComputedStyle>(target).unwrap().opacity;
        assert!(opacity_matches(opacity(&p), 0.), "{reads} reads");
        p.advance_animation_frame(origin + Duration::from_millis(500));
        apply_active_animations(&mut p);
        assert!(opacity_matches(opacity(&p), 0.5), "{reads} reads");
    }
}

#[test]
fn element_transition_samples_all_four_cubic_arguments() {
    let mut p = build_pipeline_interactive(
        "<div id='t'></div>",
        "div {opacity:0;transition:opacity 1s cubic-bezier(.25,0,.75,0)} .show {opacity:1}",
    );
    let origin = clock(&mut p);
    eval(
        &mut p,
        "document.getElementById('t').setAttribute('class','show')",
    );
    re_render(&mut p);
    p.advance_animation_frame(origin + Duration::from_millis(500));
    apply_active_animations(&mut p);
    let target = p.dom.query_by_tag("div")[0];
    let actual = p.dom.world().get::<&ComputedStyle>(target).unwrap().opacity;
    assert!(
        opacity_matches(actual, 0.125),
        "midpoint opacity {actual}, expected 0.125"
    );
}

#[test]
fn frame_time_is_relative_to_the_existing_global_clock() {
    let mut p = build_pipeline_interactive("<body></body>", "");
    let before = p.runtime.eval_f64("performance.now()");
    p.advance_animation_frame(Instant::now());
    let after = p.runtime.eval_f64("performance.now()");
    let frame_ms = p
        .dom
        .world()
        .get::<&DocumentTimeline>(p.document)
        .unwrap()
        .current_time()
        .unwrap()
        * 1000.0;
    assert!(
        (before..=after).contains(&frame_ms),
        "frame {frame_ms} ms, performance bracket {before}..={after} ms"
    );
}

#[test]
fn idle_time_midpoint_publication_and_reentry_share_the_document_clock() {
    let mut p = build_pipeline_interactive(
        "<style>@keyframes z {from {opacity:0} to {opacity:1}} .run {animation-name:z;animation-duration:1s;animation-iteration-count:2;animation-timing-function:linear} [title=sample] {font-size:23px}</style><div id='t'></div>",
        "",
    );
    let origin = clock(&mut p);
    assert_eq!(
        p.advance_animation_frame(origin + Duration::from_secs(3)),
        Some(false)
    );
    eval(&mut p, "var t=document.getElementById('t'); t.setAttribute('class','run'); t.setAttribute('trace',''); t.addEventListener('animationstart',()=>{t.setAttribute('trace',t.getAttribute('trace')+'s')}); t.addEventListener('animationiteration',()=>{t.setAttribute('trace',t.getAttribute('trace')+'i')}); t.addEventListener('animationend',()=>{t.setAttribute('trace',t.getAttribute('trace')+'e')});");
    re_render(&mut p);
    let target = p.dom.query_by_tag("div")[0];
    let frame = origin + Duration::from_millis(4500);
    assert_eq!(
        p.advance_animation_frame(origin + Duration::from_millis(3500)),
        Some(true)
    );
    assert_eq!(p.advance_animation_frame(frame), Some(true));
    eval(&mut p, "var t=document.getElementById('t'); var trace=t.getAttribute('trace'); if(trace!=='si') throw Error(trace); new MutationObserver(records=>{document.body.setAttribute('operations',records.map(r=>r.attributeName).join(','))}).observe(t,{attributes:true,attributeFilter:['data-first','title']}); t.setAttribute('data-first','1'); t.setAttribute('title','sample'); if(t.getAttribute('title')!=='sample') throw Error('not synchronous');");
    assert_eq!(p.dom.get_attribute(target, "title"), Some("sample".into()));
    re_render(&mut p);
    let instance = p
        .dom
        .world()
        .get::<&ActiveAnimations>(target)
        .unwrap()
        .active_animations()[0]
        .clone();
    assert_eq!(
        p.dom
            .world()
            .get::<&ComputedStyle>(target)
            .unwrap()
            .font_size,
        23.0
    );
    eval(&mut p, "var seen=document.body.getAttribute('operations'); if(seen!=='data-first,title') throw Error(seen);");
    assert_eq!(instance.start_time(), Some(3.0));
    assert_eq!(instance.progress(), Some(0.5));
    assert_eq!(
        p.dom.world().get::<&ComputedStyle>(target).unwrap().opacity,
        0.5
    );
    assert_eq!(p.advance_animation_frame(frame), None);
    assert_eq!(
        p.advance_animation_frame(origin + Duration::from_secs(5)),
        Some(true)
    );
    eval(&mut p, "var t=document.getElementById('t'); var trace=t.getAttribute('trace'); if(trace!=='sie') throw Error(trace);");
}

#[test]
fn direct_and_subtree_destruction_deliver_original_generation_once() {
    for subtree in [false, true] {
        let mut p = build_pipeline_interactive(
            "<section><div id='t'></div></section>",
            "@keyframes z {to {opacity:0}} div {animation: z 1s linear; color:black; transition:color 1s linear} .red {color:red}",
        );
        let origin = clock(&mut p);
        let target = p.dom.query_by_tag("div")[0];
        let parent = p.dom.get_parent(target).unwrap();
        p.dom.set_attribute(target, "class", "red");
        re_render(&mut p);
        p.advance_animation_frame(origin + Duration::from_millis(500));
        if subtree {
            assert!(p.dom.despawn_subtree(parent));
        } else {
            assert!(p.dom.destroy_entity(target));
        }
        // Subtree removal can return the parent index to the allocator first.
        let replacement = (0..=1)
            .map(|_| {
                p.dom.create_element_with_owner(
                    "span",
                    elidex_ecs::Attributes::default(),
                    p.dom.node_document_for_new_nodes(p.document),
                )
            })
            .find(|e| e.id() == target.id())
            .expect("released target index must be reused");
        assert_ne!(target, replacement);
        assert!(p.dom.world().get::<&ActiveAnimations>(replacement).is_err());
        let body = p.dom.query_by_tag("body")[0];
        assert!(p.dom.append_child(body, replacement));
        p.dom.set_attribute(replacement, "id", "replacement");
        eval(&mut p, "var r=document.getElementById('replacement'); for(const kind of ['transitioncancel','animationcancel']) r.addEventListener(kind,()=>r.setAttribute('delivered','yes'));");
        assert_eq!(
            p.advance_animation_frame(origin + Duration::from_secs(1)),
            Some(true)
        );
        let events = frames(&p);
        assert_eq!(events.len(), 2);
        assert!(
            matches!(&events[0].1, AnimationEvent::Transition(t) if t.kind == elidex_css_anim::engine::TransitionEventKind::Cancel && t.property == "color" && t.elapsed_time == 0.5)
        );
        assert_eq!(events[1].0, target.to_bits().get());
        assert_eq!(events[0].0, target.to_bits().get());
        let AnimationEvent::Animation(event) = &events[1].1 else {
            panic!("expected animationcancel")
        };
        assert_eq!(
            event.kind,
            elidex_css_anim::engine::AnimationEventKind::Cancel
        );
        assert_eq!(event.elapsed_time, 0.5);
        assert_eq!(event.name, "z");
        eval(
            &mut p,
            "if(document.getElementById('replacement').hasAttribute('delivered')) throw Error('replacement received cancellation');",
        );
        p.advance_animation_frame(origin + Duration::from_secs(2));
        assert!(frames(&p).is_empty());
    }
}

#[test]
fn equal_time_animations_follow_list_order_at_live_listeners() {
    for (names, expected) in [("z,a", "zazaza"), ("a,z", "azazaz")] {
        let mut p=build_pipeline_interactive("<div id='t'></div>",&format!("@keyframes a {{to {{color:red}}}} @keyframes z {{to {{opacity:0}}}} div {{animation-name:{names};animation-duration:1s;animation-iteration-count:2}}"));
        let origin = clock(&mut p);
        eval(&mut p,"var t=document.getElementById('t'); t.setAttribute('seen','');for(const kind of ['animationstart','animationiteration','animationend']) t.addEventListener(kind,e=>{t.setAttribute('seen',t.getAttribute('seen')+e.animationName)});");
        for ms in [500, 1000, 2000] {
            p.advance_animation_frame(origin + Duration::from_millis(ms));
        }
        eval(
            &mut p,
            &format!("var seen=document.getElementById('t').getAttribute('seen'); if(seen!=='{expected}') throw Error(seen);"),
        );
    }
}

#[test]
fn transition_generations_precede_property_order_at_equal_end_times() {
    for staggered in [false, true] {
        let mut p = build_pipeline_interactive(
            "<style>div {color:black;opacity:1;transition-property:opacity,color;transition-duration:2s,1s;transition-timing-function:linear} .fade {opacity:0} .both {opacity:0;color:red} .equal {transition-duration:1s}</style><div id='t'></div>", "");
        let origin = clock(&mut p);
        eval(&mut p, "var t=document.getElementById('t'); t.setAttribute('log',''); t.addEventListener('transitionend',e=>{t.setAttribute('log',t.getAttribute('log')+e.propertyName+';')});");
        if staggered {
            eval(
                &mut p,
                "document.getElementById('t').setAttribute('class','fade');",
            );
            re_render(&mut p);
            p.advance_animation_frame(origin + Duration::from_secs(1));
        }
        let class = if staggered { "both" } else { "both equal" };
        eval(
            &mut p,
            &format!("document.getElementById('t').setAttribute('class','{class}');"),
        );
        re_render(&mut p);
        p.advance_animation_frame(origin + Duration::from_secs(2));
        let expected = if staggered {
            "opacity;color;"
        } else {
            "color;opacity;"
        };
        eval(&mut p, &format!("var v=document.getElementById('t').getAttribute('log'); if(v!=='{expected}') throw Error(v);"));
    }
}

#[test]
fn hidden_descendants_cancel_at_live_targets() {
    let mut p=build_pipeline_interactive("<section id='parent' class='on'><div id='child' class='on'></div></section>","@keyframes tracking { to {opacity:0.5} } .on {animation-name:tracking;animation-duration:1s} .off {display:none}");
    let origin = clock(&mut p);
    for id in ["parent", "child"] {
        eval(&mut p,&format!("document.getElementById('{id}').addEventListener('animationcancel',e=>document.getElementById('{id}').setAttribute('elapsed',String(e.elapsedTime)));"));
    }

    p.advance_animation_frame(origin + Duration::from_millis(500));
    eval(
        &mut p,
        "document.getElementById('parent').setAttribute('class','on off');",
    );
    re_render(&mut p);
    assert!(!p.has_running_animations());
    p.advance_animation_frame(origin + Duration::from_secs(1));
    assert_eq!(frames(&p).len(), 2);
    eval(&mut p,"for (const id of ['parent','child']) {const t=document.getElementById(id); if(t.getAttribute('elapsed')!=='0.5') throw Error(id+':'+t.getAttribute('elapsed'));}");
    eval(
        &mut p,
        "document.getElementById('parent').setAttribute('class','on');",
    );
    re_render(&mut p);
    assert!(p.has_running_animations());
    p.advance_animation_frame(origin + Duration::from_millis(1100));
    assert_eq!(frames(&p).len(), 2);
}

fn running_and_paused_documents() -> (PipelineResult, Instant, Entity, Entity, Entity) {
    let mut p = build_pipeline_interactive(
        "<div id='first'></div>",
        "@keyframes z {to {opacity:0}} div {animation: z 1s linear}",
    );
    let origin = clock(&mut p);
    let a = p.dom.query_by_tag("div")[0];
    let second = p.dom.create_document_node();
    p.dom.set_document_visibility(second, true);
    let b = p.dom.create_element_with_owner(
        "div",
        elidex_ecs::Attributes::default(),
        p.dom.node_document_for_new_nodes(second),
    );
    assert!(p.dom.append_child(second, b));
    let style = (*p.dom.world().get::<&AnimStyle>(a).unwrap()).clone();
    p.dom
        .world_mut()
        .insert(
            b,
            (
                style,
                ComputedStyle {
                    font_size: 27.0,
                    ..ComputedStyle::default()
                },
            ),
        )
        .unwrap();
    let mut b_effects = ActiveAnimations::new(second.to_bits().get());
    let mut spec = p
        .dom
        .world()
        .get::<&AnimStyle>(a)
        .unwrap()
        .animation_spec(0)
        .unwrap();
    spec.play_state = elidex_css_anim::style::PlayState::Paused;
    b_effects.add_animation(
        b.to_bits().get(),
        elidex_css_anim::instance::AnimationInstance::new(&spec, 0.0),
    );
    p.dom.world_mut().insert_one(b, b_effects).unwrap();
    p.dom
        .world_mut()
        .insert(
            second,
            (
                DocumentTimeline::new(origin),
                PendingAnimationEvents::default(),
            ),
        )
        .unwrap();
    (p, origin, second, a, b)
}

#[test]
fn selected_document_ticks_and_publishes_only_its_own_targets() {
    let (mut p, origin, second, a, b) = running_and_paused_documents();
    let first = p.document;
    for doc in [first, second, second, first] {
        p.document = doc;
        assert_eq!(p.has_running_animations(), doc == first);
    }
    TARGET_VISITS.replace(Some(Vec::new()));
    capture_before_change(&mut p.dom, first);
    let before = take_before_change(&mut p.dom, first);
    sync_css_animations(&mut p, &before);
    assert_eq!(
        p.advance_animation_frame(origin + Duration::from_millis(500)),
        Some(true)
    );
    assert!(p
        .dom
        .world()
        .get::<&DocumentTimeline>(second)
        .unwrap()
        .current_time()
        .is_none());
    apply_active_animations(&mut p);
    let visited = TARGET_VISITS.take().unwrap();
    for phase in ["sync", "tick", "publish"] {
        assert!(
            visited.contains(&(a, phase)),
            "{phase} did not process the selected target"
        );
        assert!(
            !visited.contains(&(b, phase)),
            "{phase} visited the inactive document"
        );
    }
    assert_eq!(
        p.dom.world().get::<&ComputedStyle>(b).unwrap().font_size,
        27.0
    );
}

#[test]
fn selected_document_drains_only_its_own_cancellations() {
    let (mut p, origin, second, a, b) = running_and_paused_documents();
    let first = p.document;
    // Sample both outgoing effects so each document owns a cancellation to drain.
    p.advance_animation_frame(origin + Duration::from_millis(500));
    p.document = second;
    p.advance_animation_frame(origin + Duration::from_millis(500));
    assert!(
        matches!(&frames(&p)[..], [(id, AnimationEvent::Animation(event))]
        if *id == b.to_bits().get() && event.kind == elidex_css_anim::engine::AnimationEventKind::Start)
    );
    assert!(p.dom.destroy_entity(a));
    assert!(p.dom.destroy_entity(b));
    let mut stamp = origin + Duration::from_secs(1);
    for (doc, expected) in [
        (first, Some(a)),
        (first, None),
        (second, Some(b)),
        (second, None),
    ] {
        p.document = doc;
        p.advance_animation_frame(stamp);
        stamp += Duration::from_millis(10);
        let records = frames(&p);
        assert_eq!(
            records.iter().map(|r| r.0).collect::<Vec<_>>(),
            expected
                .map(|e| e.to_bits().get())
                .into_iter()
                .collect::<Vec<_>>()
        );
    }
}

#[test]
fn detached_transition_cancels_once_and_reinsertion_retains_the_full_id() {
    let mut p = build_pipeline_interactive(
        "<div id='x'></div>",
        "div {opacity:1;transition:opacity 1s linear} .fade {opacity:0}",
    );
    let origin = clock(&mut p);
    eval(&mut p,"var x=document.getElementById('x'); x.setAttribute('class','fade'); x.addEventListener('transitioncancel',e=>x.setAttribute('cancel',String(e.elapsedTime)));");
    re_render(&mut p);
    let x = p.dom.query_by_tag("div")[0];
    let parent = p.dom.get_parent(x).unwrap();
    p.advance_animation_frame(origin + Duration::from_millis(500));
    assert!(p.dom.remove_child(parent, x));
    re_render(&mut p);
    assert!(p.dom.world().get::<&ActiveAnimations>(x).is_err());
    p.advance_animation_frame(origin + Duration::from_secs(2));
    assert_eq!(frames(&p).len(), 1);
    assert_eq!(p.dom.get_attribute(x, "cancel"), Some("0.5".into()));
    assert!(p.dom.append_child(parent, x));
    assert!(p.dom.destroy_entity(x));
    p.advance_animation_frame(origin + Duration::from_secs(3));
    assert!(frames(&p).is_empty());
}

/// Calls the global function `setup` in the middle of a frame. It is no callback
/// of the page, so its microtasks stay pending.
#[allow(unsafe_code)]
fn call_setup_function(p: &mut PipelineResult) {
    use elidex_js::vm::value::JsValue;
    use elidex_script_session::{HostDriver, ScriptContext};
    let mut ctx = ScriptContext::new(&mut p.session, &mut p.dom, p.document);
    // SAFETY: the exclusive pipeline borrow is held throughout this bracket.
    unsafe {
        p.runtime.with_bound(&mut ctx, |engine, _| {
            let vm = engine.vm();
            let Some(JsValue::Object(setup)) = vm.get_global("setup") else {
                panic!("setup is a function");
            };
            vm.call(setup, JsValue::Undefined, &[]).unwrap();
        });
    }
}

#[test]
fn rejection_at_the_frame_checkpoint_is_reported_by_the_next_task_run() {
    let mut p = build_pipeline_interactive("<main></main>", "");
    let origin = clock(&mut p);
    eval(&mut p, "var m=document.querySelector('main'); globalThis.setup=()=>{Promise.reject(1);queueMicrotask(()=>m.setAttribute('checkpoint','1'))}; window.addEventListener('unhandledrejection',e=>{e.preventDefault();m.setAttribute('reported','1')});");
    p.after_animation_production(call_setup_function);
    assert_eq!(
        p.advance_animation_frame(origin + Duration::from_millis(16)),
        Some(false)
    );
    let m = p.dom.query_by_tag("main")[0];
    assert_eq!(p.dom.get_attribute(m, "checkpoint"), Some("1".into()));
    assert_eq!(p.dom.get_attribute(m, "reported"), None, "a later task");
    assert!(p.run_queued_tasks());
    assert_eq!(p.dom.get_attribute(m, "reported"), Some("1".into()));
    assert!(!p.run_queued_tasks());
}

#[test]
fn checkpoint_production_joins_snapshot_and_listener_production_waits_for_next_frame() {
    // Multi-argument append releases its transient fragment during synchronous
    // DOM execution. Inject a target cancellation at this lifecycle seam so the
    // checkpoint and listener exercise the same document queue as real teardown.
    fn capture(dom: &elidex_ecs::EcsDom, wrapper: Entity) -> Option<elidex_ecs::DespawnCapture> {
        let doc = dom.node_document(wrapper)?;
        let victim = dom.query_by_tag("aside").into_iter().find(|e| {
            dom.world()
                .get::<&ActiveAnimations>(*e)
                .is_ok_and(|t| t.has_active())
        })?;
        let capture = frame::prepare_effect_destruction(dom, victim)?;
        assert!(dom.contains(doc));
        Some(capture)
    }

    let mut p = build_pipeline_interactive(
        "<main id='t'></main><aside></aside><aside></aside>",
        "@keyframes z {to {opacity:0}} aside {animation:z 8s linear} main {animation:z 1s linear}",
    );
    let origin = clock(&mut p);
    p.advance_animation_frame(origin + Duration::from_millis(500));
    eval(&mut p,"var t=document.getElementById('t'); globalThis.setup=()=>queueMicrotask(()=>{document.body.append('x','y')}); t.addEventListener('animationend',()=>{t.setAttribute('ended','1');document.body.append('a','b')});");
    p.dom.set_before_despawn(capture);
    p.after_animation_production(call_setup_function);
    let end = origin + Duration::from_secs(1);
    assert_eq!(p.advance_animation_frame(end), Some(true));
    let first = frames(&p);
    assert_eq!(
        first.len(),
        2,
        "checkpoint cancellation and end reach the frame consumer"
    );
    let t = p.dom.query_by_tag("main")[0];
    assert_eq!(p.dom.get_attribute(t, "ended"), Some("1".into()));
    assert_eq!(p.advance_animation_frame(end), None);
    assert_eq!(
        p.advance_animation_frame(end + Duration::from_millis(10)),
        Some(true)
    );
    let next = frames(&p);
    assert_eq!(
        next.len(),
        1,
        "listener cancellation survives same-frame re-entry"
    );
    assert!(first.iter().all(|r| r.0 != next[0].0));
}

#[test]
fn mixed_batch_orders_class_then_current_tree_at_ties_and_time_first() {
    for earlier in [false, true] {
        let css = format!(
            "@keyframes z {{ to {{ color:red }} }} .effect {{animation:z {}s linear}} .transition {{opacity:0;transition:opacity 2s linear}}",
            if earlier {1} else {2});
        let mut p = build_pipeline_interactive(
            "<div id='a'></div><div id='b'></div><div id='c'></div>",
            &css,
        );
        let origin = clock(&mut p);
        eval(&mut p,"var body=document.body; body.setAttribute('log',''); for(const k of ['transitionrun','transitionstart','transitionend','animationstart','animationend']) body.addEventListener(k,e=>{body.setAttribute('log',body.getAttribute('log')+e.type+e.target.id+';')});");
        eval(&mut p,"document.getElementById('b').setAttribute('class','effect');document.getElementById('a').setAttribute('class','effect');document.getElementById('c').setAttribute('class','transition');");
        re_render(&mut p);
        eval(&mut p,"document.body.insertBefore(document.getElementById('b'),document.getElementById('a'));");
        p.advance_animation_frame(origin + Duration::from_secs(2));
        let end = if earlier {
            "animationendb;animationenda;transitionendc;"
        } else {
            "transitionendc;animationendb;animationenda;"
        };
        let expected =
            format!("transitionrunc;transitionstartc;animationstartb;animationstarta;{end}");
        eval(&mut p,&format!("var log=document.body.getAttribute('log');if(log!=='{expected}') throw Error(log);"));
    }
}

#[test]
fn replacement_cancels_keep_original_generation_elapsed_and_identity() {
    use elidex_css_anim::engine::TransitionEventKind::{Cancel, Run, Start};
    let mut p=build_pipeline_interactive("<div id='x'></div>","div {opacity:1;color:black;transition-property:opacity,color;transition-duration:10s;transition-timing-function:linear} .fade {opacity:0} .both {color:red;opacity:0} .replace {color:blue;opacity:0.7}");
    let origin = clock(&mut p);
    let x = p.dom.query_by_tag("div")[0];
    for (time, class) in [(0, "fade"), (1, "both"), (2, "replace")] {
        if time > 0 {
            p.advance_animation_frame(origin + Duration::from_secs(time));
        }
        p.dom.set_attribute(x, "class", class);
        re_render(&mut p);
    }
    p.advance_animation_frame(origin + Duration::from_millis(2010));
    let events = frames(&p);
    let rows: Vec<_> = events
        .iter()
        .map(|(_, e)| {
            let AnimationEvent::Transition(e) = e else {
                panic!("expected transition")
            };
            (
                e.kind,
                e.property.as_str(),
                e.elapsed_time,
                e.generation,
                e.instance,
            )
        })
        .collect();
    assert_eq!(
        rows.iter().map(|r| (r.0, r.1, r.2)).collect::<Vec<_>>(),
        [
            (Cancel, "opacity", 2.0),
            (Cancel, "color", 1.0),
            (Run, "color", 0.0),
            (Start, "color", 0.0),
            (Run, "opacity", 0.0),
            (Start, "opacity", 0.0)
        ]
    );
    assert!(rows[0].3 < rows[1].3 && rows[1].3 < rows[2].3);
    assert_eq!(rows[2].3, rows[4].3);
    assert_ne!(rows[0].4, rows[4].4);
    assert_ne!(rows[1].4, rows[2].4);
}

#[test]
fn unresolved_activation_and_pause_exclude_inactive_and_paused_time() {
    let spec = elidex_css_anim::SingleAnimationSpec {
        name: "pending".into(),
        duration: 2.0,
        delay: -0.25,
        timing_function: elidex_css_anim::timing::TimingFunction::Linear,
        iteration_count: elidex_css_anim::style::IterationCount::Number(1.0),
        direction: elidex_css_anim::style::AnimationDirection::default(),
        fill_mode: elidex_css_anim::style::AnimationFillMode::default(),
        play_state: elidex_css_anim::style::PlayState::default(),
    };
    let instance = elidex_css_anim::instance::AnimationInstance::on_timeline(&spec, None);
    assert_eq!(
        (
            instance.current_time(),
            instance.hold_time(),
            instance.progress()
        ),
        (None, None, None)
    );
    let mut target = ActiveAnimations::new(1);
    target.add_animation(2, instance);
    let mut events = Vec::new();
    target.sample_at(2, 4.0, &mut events);
    let active = &target.active_animations()[0];
    assert_eq!(
        (active.start_time(), active.current_time()),
        (Some(4.0), Some(0.0))
    );
    assert!(matches!(&events[..],[(_,AnimationEvent::Animation(e))] if e.elapsed_time==0.25));
    target.sample_at(2, 4.5, &mut events);
    target.update_animation_properties(
        &AnimStyle {
            animation_name: vec![Some(spec.name)],
            animation_duration: vec![spec.duration],
            animation_delay: vec![spec.delay],
            animation_play_state: vec![elidex_css_anim::style::PlayState::Paused],
            ..AnimStyle::default()
        },
        Some(4.5),
    );
    target.sample_at(2, 12.0, &mut events);
    assert_eq!(target.active_animations()[0].hold_time(), Some(0.5));
    let cancel = target.cancel_animations(2);
    assert!(matches!(&cancel[..],[(_,AnimationEvent::Animation(e))] if e.elapsed_time==0.75));
}

#[test]
fn adoption_retires_the_original_effect_before_the_new_document_can_start_it() {
    let mut p = build_pipeline_interactive(
        "<div id='x'></div>",
        "@keyframes z {to{opacity:0}} div {animation:z 1s linear}",
    );
    let origin = clock(&mut p);
    let original_document = p.document;
    let new_document = p.dom.create_document_node();
    p.dom.set_document_visibility(new_document, true);
    p.dom
        .world_mut()
        .insert(
            new_document,
            (
                DocumentTimeline::new(origin),
                PendingAnimationEvents::default(),
            ),
        )
        .unwrap();
    let x = p.dom.query_by_tag("div")[0];
    let old_id = p
        .dom
        .world()
        .get::<&ActiveAnimations>(x)
        .unwrap()
        .active_animations()[0]
        .id;
    p.advance_animation_frame(origin + Duration::from_millis(500));
    assert!(p.dom.append_child(new_document, x));
    p.reconcile_animation_targets();
    assert_eq!(p.dom.node_document(x), Some(new_document));
    assert!(p.dom.world().get::<&ActiveAnimations>(x).is_err());
    p.document = new_document;
    assert!(frames(&p).is_empty());
    capture_before_change(&mut p.dom, new_document);
    let before = take_before_change(&mut p.dom, new_document);
    p.reconcile_animation_targets();
    sync_css_animations(&mut p, &before);
    let effects = p.dom.world().get::<&ActiveAnimations>(x).unwrap();
    assert_ne!(effects.active_animations()[0].id, old_id);
    assert_eq!(effects.active_animations()[0].current_time(), None);
    drop(effects);
    p.advance_animation_frame(origin + Duration::from_secs(3));
    assert_eq!(
        p.dom
            .world()
            .get::<&ActiveAnimations>(x)
            .unwrap()
            .active_animations()[0]
            .current_time(),
        Some(0.0)
    );
    p.document = original_document;
    p.advance_animation_frame(origin + Duration::from_secs(3));
    assert!(
        matches!(&frames(&p)[..],[(bits,AnimationEvent::Animation(e))] if *bits==x.to_bits().get() && e.instance==old_id && e.elapsed_time==0.5)
    );
}

#[test]
fn rule_sweep_keeps_finished_fill_until_the_last_target_releases_it() {
    let mut pipeline = build_pipeline_interactive(
        "<div id='running'></div><div id='holding'></div>",
        "@keyframes authored {to {opacity:0}} div {animation:standalone 10s linear forwards} #holding {animation-duration:1s}",
    );
    let origin = clock(&mut pipeline);
    let mut standalone = pipeline
        .animation_engine
        .get_keyframes("authored")
        .unwrap()
        .clone();
    standalone.name = "standalone".into();
    pipeline.animation_engine.register_keyframes(standalone);
    sync_css_animations(&mut pipeline, &[]);
    pipeline.advance_animation_frame(origin + Duration::from_secs(2));
    let targets = pipeline.dom.query_by_tag("div");
    assert!(pipeline.dom.destroy_entity(targets[0]));
    pipeline.prune_unused_keyframes();
    assert!(pipeline
        .animation_engine
        .get_keyframes("standalone")
        .is_some());
    assert!(!pipeline.has_running_animations());
    let holding = pipeline
        .dom
        .world()
        .get::<&ActiveAnimations>(targets[1])
        .unwrap();
    assert_eq!(holding.active_animations()[0].progress(), Some(1.0));
    drop(holding);
    pipeline
        .dom
        .set_attribute(targets[1], "style", "animation:none");
    re_render(&mut pipeline);
    pipeline.prune_unused_keyframes();
    assert!(pipeline
        .animation_engine
        .get_keyframes("standalone")
        .is_none());
    assert!(pipeline
        .animation_engine
        .get_keyframes("authored")
        .is_some());
}

#[test]
fn document_initialization_preserves_a_running_clock_and_clear_is_scoped() {
    let mut pipeline = build_pipeline_interactive(
        "<div></div>",
        "@keyframes z {to {opacity:0}} div {animation:z 10s linear}",
    );
    let first = pipeline.document;
    let origin = clock(&mut pipeline);
    pipeline.advance_animation_frame(origin + Duration::from_secs(3));
    let target = pipeline.dom.query_by_tag("div")[0];
    let identity = |p: &PipelineResult| {
        p.dom
            .world()
            .get::<&ActiveAnimations>(target)
            .unwrap()
            .active_animations()[0]
            .id
    };
    let original = identity(&pipeline);
    super::frame::initialize_document_animations(&mut pipeline);
    assert_eq!(identity(&pipeline), original);
    assert_eq!(
        pipeline
            .dom
            .world()
            .get::<&DocumentTimeline>(first)
            .unwrap()
            .current_time(),
        Some(3.0)
    );
    let other = pipeline.dom.create_document_node();
    pipeline.dom.set_document_visibility(other, true);
    pipeline.document = other;
    super::frame::initialize_document_animations(&mut pipeline);
    pipeline.clear_document_animations();
    assert!(pipeline
        .dom
        .world()
        .get::<&DocumentTimeline>(other)
        .is_err());
    assert_eq!(identity(&pipeline), original);
    pipeline.document = first;
    assert_eq!(
        pipeline.advance_animation_frame(origin + Duration::from_secs(4)),
        Some(true)
    );
    assert_eq!(
        pipeline
            .dom
            .world()
            .get::<&ActiveAnimations>(target)
            .unwrap()
            .active_animations()[0]
            .current_time(),
        Some(4.0)
    );
}

#[path = "previous_frame_tests.rs"]
mod previous_frame_tests;

#[path = "event_matrix_tests.rs"]
mod event_matrix_tests;

#[test]
fn completed_transition_stays_complete_across_publication() {
    let mut p = build_pipeline_interactive(
        "<div></div>",
        "div {opacity:1;transition:opacity 1s linear} .fade {opacity:0}",
    );
    let origin = clock(&mut p);
    let target = p.dom.query_by_tag("div")[0];
    p.dom.set_attribute(target, "class", "fade");
    re_render(&mut p);
    p.advance_animation_frame(origin + Duration::from_millis(500));
    re_render(&mut p);
    assert_eq!(
        p.dom.world().get::<&ComputedStyle>(target).unwrap().opacity,
        0.5
    );
    p.advance_animation_frame(origin + Duration::from_secs(1));
    re_render(&mut p);
    assert!(
        !p.has_running_animations(),
        "the completion publication started a fresh transition"
    );
    assert_eq!(
        p.dom.world().get::<&ComputedStyle>(target).unwrap().opacity,
        0.0
    );
    assert_eq!(
        p.advance_animation_frame(origin + Duration::from_secs(2)),
        Some(false)
    );
    p.dom.remove_attribute(target, "class");
    re_render(&mut p);
    assert!(p.has_running_animations());
}

#[test]
fn new_endpoint_at_current_sample_cancels_transition() {
    let mut p = build_pipeline_interactive(
        "<div></div>",
        "div {opacity:1;transition:opacity 1s linear} .fade {opacity:0} .half {opacity:0.5}",
    );
    let origin = clock(&mut p);
    let target = p.dom.query_by_tag("div")[0];
    p.dom.set_attribute(target, "class", "fade");
    re_render(&mut p);
    p.advance_animation_frame(origin + Duration::from_millis(500));
    re_render(&mut p);
    p.dom.set_attribute(target, "class", "half");
    re_render(&mut p);
    assert!(
        !p.has_running_animations(),
        "the old transition still runs toward zero"
    );
    p.advance_animation_frame(origin + Duration::from_secs(1));
    assert!(
        matches!(&frames(&p)[..], [(_, AnimationEvent::Transition(event))]
        if event.kind == elidex_css_anim::engine::TransitionEventKind::Cancel && event.elapsed_time == 0.5)
    );
}

#[test]
fn animation_start_runs_the_job_and_leaves_the_message_for_a_task() {
    let mut p = build_pipeline_interactive(
        "<div></div>",
        "@keyframes a {to {color:red}} div {animation-name:a;animation-duration:1s}",
    );
    let origin = clock(&mut p);
    eval(
        &mut p,
        "const note = s => document.body.setAttribute('order',
        (document.body.getAttribute('order') || '') + s);
        window.addEventListener('message', () => note('M'));
        document.body.addEventListener('animationstart', () => {
            window.postMessage(1, '*');
            Promise.resolve().then(() => note('P'));
        });",
    );
    p.advance_animation_frame(origin + Duration::from_millis(500));
    let order =
        |p: &PipelineResult| crate::content::test_support::probe_body_attr(p, "order").unwrap();
    assert_eq!(order(&p), "P");
    assert!(p.run_queued_tasks());
    assert_eq!(order(&p), "PM");
}
