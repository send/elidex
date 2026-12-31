//! Transition selection, events and history on the document clock.
use super::*;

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
fn candidates_are_longhands_in_the_document_registry() {
    let p = build_pipeline_interactive("<div></div>", "");
    for name in elidex_css_anim::interpolate::ANIMATABLE_PROPERTIES {
        assert!(
            elidex_css::shorthand_family(name, Some(&p.registry)).is_none(),
            "{name}"
        );
    }
}

#[test]
fn keyframes_keep_all_four_radii() {
    let mut p = build_pipeline_interactive("<div></div>", "@keyframes grow {from {border-radius:0px} to {border-radius:20px}} div {animation:grow 1s linear}");
    let origin = clock(&mut p);
    let target = p.dom.query_by_tag("div")[0];
    p.advance_animation_frame(origin + Duration::from_millis(500));
    apply_active_animations(&mut p);
    assert_eq!(
        p.dom
            .world()
            .get::<&ComputedStyle>(target)
            .unwrap()
            .border_radii,
        [10.; 4]
    );
}

#[test]
fn all_changes_only_the_changed_corner() {
    let mut p = build_pipeline_interactive("<div></div>", "div {border-radius:0px;transition:all 1s linear} .to {border-top-left-radius:20px} .named {transition-property:border-radius}");
    let origin = clock(&mut p);
    let target = p.dom.query_by_tag("div")[0];
    p.dom.set_attribute(target, "class", "to");
    re_render(&mut p);
    p.advance_animation_frame(origin + Duration::from_millis(500));
    apply_active_animations(&mut p);
    {
        let effects = p.dom.world().get::<&ActiveAnimations>(target).unwrap();
        assert_eq!(effects.active_transitions().len(), 1);
        assert_eq!(
            effects.active_transitions()[0].property,
            "border-top-left-radius"
        );
        assert_eq!(
            p.dom
                .world()
                .get::<&ComputedStyle>(target)
                .unwrap()
                .border_radii,
            [10., 0., 0., 0.]
        );
    }
    p.dom.set_attribute(target, "class", "to named");
    re_render(&mut p);
    p.advance_animation_frame(origin + Duration::from_millis(750));
    assert!(frames(&p).is_empty());
    assert!(p.has_running_animations());
}

#[test]
fn registered_background_reports_the_longhand() {
    use elidex_plugin::CssColor;
    let mut p = build_pipeline_interactive("<div id='t'></div>", "div {background-color:black;width:10px;transition:background .25s linear} .to {background-color:white;width:20px}");
    let origin = clock(&mut p);
    let target = p.dom.query_by_tag("div")[0];
    eval(&mut p, "var t=document.getElementById('t');t.setAttribute('ended','');t.addEventListener('transitionend',e=>t.setAttribute('ended',t.getAttribute('ended')+e.propertyName+';'));");
    p.dom.set_attribute(target, "class", "to");
    re_render(&mut p);
    p.advance_animation_frame(origin + Duration::from_millis(125));
    apply_active_animations(&mut p);
    {
        let style = p.dom.world().get::<&ComputedStyle>(target).unwrap();
        assert_ne!(style.background_color, CssColor::BLACK);
        assert_ne!(style.background_color, CssColor::WHITE);
        assert_eq!(style.width, elidex_plugin::Dimension::Length(20.));
    }
    p.advance_animation_frame(origin + Duration::from_millis(250));
    eval(
        &mut p,
        "if(t.getAttribute('ended')!=='background-color;')throw Error('missing longhand');",
    );
}

#[test]
fn implicit_all_preserves_background_history() {
    for replacement in ["transition-duration:1s", ""] {
        for elapsed in [500, 1000] {
            let mut p = build_pipeline_interactive("<div class='named'></div>", &format!("div {{background-color:black}} .named {{transition:background 1s linear}} .to {{background-color:white}} .implicit {{{replacement}}} .stop {{transition-property:none}}"));
            let origin = clock(&mut p);
            let target = p.dom.query_by_tag("div")[0];
            let history = |p: &PipelineResult| {
                p.dom
                    .world()
                    .get::<&ActiveAnimations>(target)
                    .is_ok_and(|e| e.has_transition_history() || !e.active_transitions().is_empty())
            };
            p.dom.set_attribute(target, "class", "to named");
            re_render(&mut p);
            assert!(p.has_running_animations());
            p.advance_animation_frame(origin + Duration::from_millis(elapsed));
            p.dom.set_attribute(target, "class", "to implicit");
            re_render(&mut p);
            assert!(history(&p));
            assert_eq!(p.has_running_animations(), elapsed < 1000);
            p.dom.set_attribute(target, "class", "to stop");
            re_render(&mut p);
            assert!(!history(&p));
        }
    }
}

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
fn renaming_a_side_preserves_running_and_completed_endpoints() {
    for elapsed in [500, 1000] {
        let mut p = build_pipeline_interactive(
            "<div></div>",
            "div {border-left-color:black;transition:border-left-color 1s linear}
             .to {border-left-color:white} .group {transition:border-color 0s}
             .other {transition:width 1s}",
        );
        let origin = clock(&mut p);
        let target = p.dom.query_by_tag("div")[0];
        p.dom.set_attribute(target, "class", "to");
        re_render(&mut p);
        assert!(p.has_running_animations());
        p.advance_animation_frame(origin + Duration::from_millis(elapsed));
        p.dom.set_attribute(target, "class", "to group");
        re_render(&mut p);
        {
            let effects = p.dom.world().get::<&ActiveAnimations>(target).unwrap();
            assert_eq!(effects.has_transition_history(), elapsed == 1000);
            assert_eq!(
                effects.active_transitions().len(),
                usize::from(elapsed == 500)
            );
        }
        p.dom.set_attribute(target, "class", "to other");
        re_render(&mut p);
        p.advance_animation_frame(origin + Duration::from_millis(elapsed + 1));
        assert!(!p
            .dom
            .world()
            .get::<&ActiveAnimations>(target)
            .is_ok_and(|e| e.has_transition_history() || !e.active_transitions().is_empty()));
        let events = frames(&p);
        assert_eq!(events.len(), usize::from(elapsed == 500));
        if elapsed == 500 {
            assert!(
                matches!(&events[0].1,AnimationEvent::Transition(e) if e.property=="border-left-color" && e.kind==elidex_css_anim::engine::TransitionEventKind::Cancel)
            );
        }
    }
}

#[test]
fn computed_reads_follow_after_change_candidates() {
    let all = elidex_css_anim::interpolate::ANIMATABLE_PROPERTIES.len();
    for (rule, reads) in [
        ("", 0),
        ("transition:opacity 1s", 2),
        ("transition:all 1s", 2 * all),
    ] {
        let mut p = build_pipeline_interactive(
            "<div></div><div></div><div></div>",
            &format!(".show {{opacity:.5;{rule}}}"),
        );
        clock(&mut p);
        let targets = p.dom.query_by_tag("div");
        for &target in &targets {
            p.dom.set_attribute(target, "class", "show");
        }
        TARGET_VISITS.replace(Some(Vec::new()));
        re_render(&mut p);
        let visits = TARGET_VISITS.take().unwrap();
        for target in targets {
            assert_eq!(
                visits
                    .iter()
                    .filter(|&&entry| entry == (target, "transition-value"))
                    .count(),
                reads,
                "{rule}"
            );
        }
    }
}

#[test]
fn four_sides_dispatch_once_each_in_property_order() {
    let mut p = build_pipeline_interactive(
        "<div id='t'></div>",
        "div {border-color:black;transition:border-color 1s linear} .to {border-color:white}",
    );
    let origin = clock(&mut p);
    eval(&mut p, "var t=document.getElementById('t'); for (const k of ['transitionrun','transitionstart','transitionend','transitioncancel']) {t.setAttribute(k,''); t.addEventListener(k,e=>t.setAttribute(k,t.getAttribute(k)+e.propertyName+';'));} t.setAttribute('class','to');");
    re_render(&mut p);
    p.advance_animation_frame(origin + Duration::from_secs(1));
    eval(&mut p, "for (const k of ['transitionrun','transitionstart','transitionend']) {var v=t.getAttribute(k); if(v!=='border-bottom-color;border-left-color;border-right-color;border-top-color;') throw Error(k+v);} if(t.getAttribute('transitioncancel')!=='') throw Error('cancel');");
}

#[test]
fn removing_the_declaration_and_changing_the_endpoint_clears_history() {
    for elapsed in [500, 1000] {
        let mut p = build_pipeline_interactive(
            "<div></div>",
            ".to {opacity:0;transition:opacity 1s linear}",
        );
        let origin = clock(&mut p);
        let target = p.dom.query_by_tag("div")[0];
        p.dom.set_attribute(target, "class", "to");
        re_render(&mut p);
        assert!(p.has_running_animations());
        p.advance_animation_frame(origin + Duration::from_millis(elapsed));
        p.dom.remove_attribute(target, "class");
        re_render(&mut p);
        assert!(!p
            .dom
            .world()
            .get::<&ActiveAnimations>(target)
            .is_ok_and(|e| e.has_transition_history() || !e.active_transitions().is_empty()));
        p.advance_animation_frame(origin + Duration::from_millis(elapsed + 1));
        let events = frames(&p);
        assert_eq!(events.len(), usize::from(elapsed == 500));
        if elapsed == 500 {
            assert!(
                matches!(&events[0].1, AnimationEvent::Transition(e) if e.kind == elidex_css_anim::engine::TransitionEventKind::Cancel && e.property == "opacity")
            );
        }
    }
}

#[test]
fn retargeting_a_margin_uses_the_current_sample_and_new_duration() {
    let mut p = build_pipeline_interactive("<div></div>", "div {margin-left:0;transition:margin 1s linear} .to {margin-left:20px} .next {margin-left:50px;transition:margin-left 1s linear, margin 2s linear}");
    let origin = clock(&mut p);
    let target = p.dom.query_by_tag("div")[0];
    p.dom.set_attribute(target, "class", "to");
    re_render(&mut p);
    p.advance_animation_frame(origin + Duration::from_millis(500));
    p.dom.set_attribute(target, "class", "next");
    re_render(&mut p);
    p.advance_animation_frame(origin + Duration::from_millis(1500));
    apply_active_animations(&mut p);
    let style = p.dom.world().get::<&ComputedStyle>(target).unwrap();
    assert_eq!(
        elidex_style::get_computed_with_registry("margin-left", &style, &p.registry),
        elidex_plugin::CssValue::Length(30., elidex_plugin::LengthUnit::Px)
    );
}
