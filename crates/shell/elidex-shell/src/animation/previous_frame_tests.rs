//! CSS Transitions 1 §3 and Level 2 §3.3 require a rendered previous frame.
use super::*;

#[test]
fn sampling_detached_targets_defers_cancellation_until_cascade() {
    for read in [false, true] {
        for reattach_before_cascade in [true, false] {
            let mut p = build_pipeline_interactive(
                "<div id='target'></div>",
                "@keyframes tint {to{color:red}} div{width:30px;opacity:0;transition:opacity 1s linear;animation:tint 2s linear}",
            );
            let origin = clock(&mut p);
            let target = p.dom.query_by_tag("div")[0];
            let id = |p: &PipelineResult| {
                p.dom
                    .world()
                    .get::<&ActiveAnimations>(target)
                    .unwrap()
                    .active_animations()[0]
                    .id
            };
            let first = id(&p);
            eval(
                &mut p,
                r"
                var t=document.getElementById('target');
                t.setAttribute('events','');
                t.addEventListener('animationstart',()=>t.setAttribute('events',t.getAttribute('events')+'s'));
                t.addEventListener('animationcancel',()=>{
                    t.setAttribute('events',t.getAttribute('events')+'c');
                    document.body.appendChild(t);
                });
            ",
            );
            p.advance_animation_frame(origin + Duration::from_millis(100));
            let parent = p.dom.get_parent(target).unwrap();
            assert!(p.dom.remove_child(parent, target));
            if read {
                eval(&mut p, "getComputedStyle(document.body).width");
            }
            p.advance_animation_frame(origin + Duration::from_millis(200));
            assert_eq!(p.dom.get_parent(target), None);
            assert_eq!(p.dom.get_attribute(target, "events"), Some("s".into()));
            if reattach_before_cascade {
                assert!(p.dom.append_child(parent, target));
                p.dom.set_attribute(target, "style", "opacity:1");
            }
            re_render(&mut p);
            p.advance_animation_frame(origin + Duration::from_millis(300));
            assert_eq!(p.dom.get_parent(target), Some(parent));
            if reattach_before_cascade {
                assert_eq!(id(&p), first);
                assert_eq!(
                    p.dom
                        .world()
                        .get::<&ActiveAnimations>(target)
                        .unwrap()
                        .active_transitions()
                        .len(),
                    1
                );
            } else {
                assert_eq!(p.dom.get_attribute(target, "events"), Some("sc".into()));
            }
            for ms in [400, 500] {
                re_render(&mut p);
                p.advance_animation_frame(origin + Duration::from_millis(ms));
            }
            let expected = if reattach_before_cascade { "s" } else { "scs" };
            assert_eq!(p.dom.get_attribute(target, "events"), Some(expected.into()));
            assert_eq!(id(&p) == first, reattach_before_cascade);
        }
    }
}

#[test]
fn revealing_an_initially_hidden_animation_starts_it_once() {
    for read in [false, true] {
        let mut p = build_pipeline_interactive(
            "<div id='target'></div>",
            "@keyframes fade {to{opacity:0}} div{display:none;width:30px;animation:fade 1s linear}",
        );
        let origin = clock(&mut p);
        let target = p.dom.query_by_tag("div")[0];
        eval(
            &mut p,
            &format!(
                r"
            var t=document.getElementById('target');
            t.setAttribute('starts','');
            t.addEventListener('animationstart',()=>t.setAttribute('starts',t.getAttribute('starts')+'s'));
            t.style.display='block';
            if ({read} && getComputedStyle(t).width !== '30px') throw Error('width');
        "
            ),
        );
        for ms in [100, 200] {
            re_render(&mut p);
            p.advance_animation_frame(origin + Duration::from_millis(ms));
        }
        assert_eq!(
            p.dom.get_attribute(target, "starts"),
            Some("s".into()),
            "read={read}"
        );
    }
}

#[test]
fn mixed_transition_interpolates_before_resolving_width() {
    let mut p = build_pipeline_interactive(
        "<div id='target'></div>",
        "div{width:calc(0% + 10px);transition:width 1s linear}",
    );
    let origin = clock(&mut p);
    let target = p.dom.query_by_tag("div")[0];
    p.dom.set_attribute(target, "style", "width:30px");
    re_render(&mut p);
    p.advance_animation_frame(origin + Duration::from_millis(250));
    eval(&mut p, "if (getComputedStyle(document.getElementById('target')).width !== '15px') throw Error('quarter frame')");
}

#[test]
fn computed_width_changes_are_compared_before_narrowing_or_layout() {
    for (before, after, scheduled) in [
        ("min(50%,40px)", "calc(min(50%,40px))", false),
        ("calc(10% + 2px)", "calc(2px + 10%)", false),
        ("calc(10% + 2px)", "calc(20% + 2px)", true),
        ("1px", "calc(100% - 100% + 1px)", true),
        ("16777216px", "calc(16777216px + 1px)", true),
    ] {
        let mut p = build_pipeline_interactive(
            "<div></div>",
            &format!("div {{width:{before};transition:width 1s linear}}"),
        );
        let _origin = clock(&mut p);
        let target = p.dom.query_by_tag("div")[0];
        p.dom
            .set_attribute(target, "style", format!("width:{after}"));
        re_render(&mut p);
        let active = p
            .dom
            .world()
            .get::<&ActiveAnimations>(target)
            .is_ok_and(|a| a.active_transitions().iter().any(|t| t.property == "width"));
        assert_eq!(active, scheduled, "{before} to {after}");
    }
}

#[test]
fn no_transition_after_a_frame_detached_or_under_a_hidden_parent() {
    for detached in [true, false] {
        for read in [false, true] {
            let mut p = build_pipeline_interactive(
                "<section><div id='target'></div></section>",
                "div{width:40px;opacity:0;transition:opacity 1s linear}",
            );
            let origin = clock(&mut p);
            let target = p.dom.query_by_tag("div")[0];
            let parent = p.dom.get_parent(target).unwrap();
            if !detached {
                p.dom.set_attribute(parent, "style", "display:none");
                re_render(&mut p);
                p.dom.set_attribute(parent, "style", "display:block");
            }
            eval(
                &mut p,
                &format!(
                    r"
                var t=document.getElementById('target');
                t.style.opacity='1';
                if ({read} && getComputedStyle(t).width !== '40px') throw Error('width');
            "
                ),
            );
            if detached {
                assert!(p.dom.remove_child(parent, target));
                re_render(&mut p);
                assert!(p.dom.append_child(parent, target));
            }
            re_render(&mut p);
            p.advance_animation_frame(origin + Duration::from_millis(500));
            apply_active_animations(&mut p);
            assert!(
                !p.dom
                    .world()
                    .get::<&ActiveAnimations>(target)
                    .is_ok_and(|a| !a.active_transitions().is_empty()),
                "detached={detached}, read={read}"
            );
            assert!(opacity_matches(
                p.dom.world().get::<&ComputedStyle>(target).unwrap().opacity,
                1.
            ));
        }
    }
}

#[test]
fn hidden_targets_have_no_before_change_snapshots() {
    let mut p = build_pipeline_interactive(
        &"<div></div>".repeat(10_000),
        "div{display:none;transition:opacity 1s}",
    );
    let targets = p.dom.query_by_tag("div");
    assert_eq!(targets.len(), 10_000);
    for read in [false, true] {
        if read {
            eval(&mut p, "getComputedStyle(document.body).width");
        }
        capture_before_change(&mut p.dom, p.document);
        let count = targets
            .iter()
            .filter(|&&e| p.dom.world().get::<&BeforeChange>(e).is_ok())
            .count();
        assert_eq!(count, 0, "read={read}");
        re_render(&mut p);
    }
}

#[test]
fn geometry_reads_follow_live_keyframes_at_the_sampled_time() {
    for read in [false, true] {
        let mut p = build_pipeline_interactive(
            "<div id='target' style='width:25px;animation:grow 1s linear'></div>",
            "@keyframes grow {from{width:10px}to{width:110px}}",
        );
        let origin = clock(&mut p);
        let target = p.dom.query_by_tag("div")[0];
        let effect = |p: &PipelineResult| {
            let effects = p.dom.world().get::<&ActiveAnimations>(target).unwrap();
            let animations = effects.active_animations();
            assert_eq!(animations.len(), 1);
            (animations[0].id, animations[0].current_time())
        };
        p.advance_animation_frame(origin + Duration::from_millis(500));
        let before = effect(&p);
        let delivered = frames(&p).len();
        eval(
            &mut p,
            &format!(
                r"
            var rules = document.querySelector('style'), t = document.getElementById('target');
            function checkWidth(expected) {{
                if (!{read}) return;
                var actual = getComputedStyle(t).width;
                if (actual !== expected) throw Error(actual + ' expected ' + expected);
            }}
            checkWidth('60px');
            rules.textContent = '@keyframes grow {{from{{width:20px}}to{{width:220px}}}}';
            checkWidth('120px');
            rules.textContent = '';
            checkWidth('25px');
            rules.textContent = '@keyframes grow {{from{{width:30px}}to{{width:330px}}}}';
            for (var i = 0; i < 8; i++) checkWidth('180px');
        "
            ),
        );
        assert_eq!(effect(&p), before);
        assert_eq!(frames(&p).len(), delivered);
        re_render(&mut p);
        assert_eq!(effect(&p), before);
        p.advance_animation_frame(origin + Duration::from_millis(750));
        re_render(&mut p);
        assert!(frames(&p).is_empty());
        eval(&mut p, "if (getComputedStyle(document.getElementById('target')).width !== '255px') throw Error('next frame')");
    }
}

#[test]
fn filled_vertical_align_uses_target_line_height() {
    for (value, expected) in [("min(50%,40px)", 15.), ("calc(50% + 1px)", 16.)] {
        let mut p=build_pipeline_interactive("<div></div>",&format!("@keyframes rise {{to{{vertical-align:{value}}}}} div{{line-height:30px;animation:rise 1s linear forwards}}"));
        let origin = clock(&mut p);
        p.advance_animation_frame(origin + Duration::from_secs(2));
        apply_active_animations(&mut p);
        let target = p.dom.query_by_tag("div")[0];
        assert_eq!(
            p.dom
                .world()
                .get::<&ComputedStyle>(target)
                .unwrap()
                .vertical_align,
            elidex_plugin::VerticalAlign::Length(expected)
        );
    }
}

#[test]
fn deferred_keyframes_choose_endpoints_while_sums_interpolate() {
    for (start, quarter, three_quarters) in [
        ("min(50%,10px)", "10px", "30px"),
        ("calc(0% + 10px)", "15px", "25px"),
    ] {
        let mut p=build_pipeline_interactive("<div id='target'></div>",&format!("@keyframes expand {{from{{width:{start}}}to{{width:30px}}}} div{{animation:expand 1s linear}}"));
        let origin = clock(&mut p);
        for (millis, width) in [(250, quarter), (750, three_quarters)] {
            p.advance_animation_frame(origin + Duration::from_millis(millis));
            eval(&mut p,&format!("if (getComputedStyle(document.getElementById('target')).width !== '{width}') throw Error('sample {millis} for {start}')"));
        }
    }
}
