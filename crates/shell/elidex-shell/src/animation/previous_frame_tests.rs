//! CSS Transitions 1 §3 and Level 2 §3.3 require a rendered previous frame.
use super::*;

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
