use super::*;

#[test]
fn explicit_matrix_transitions_rotate_the_basis() {
    for (destination, cosine, sine) in [
        ("matrix(0,1,-1,0,0,0)", 0, 1),
        ("matrix3d(1,0,0,0,0,0,1,0,0,-1,0,0,0,0,0,1)", 5, 6),
    ] {
        let css = format!("div {{transform:matrix(1,0,0,1,0,0);transition:transform 1s linear}} .to {{transform:{destination}}}");
        let mut p = build_pipeline_interactive("<div></div>", &css);
        let origin = clock(&mut p);
        let x = p.dom.query_by_tag("div")[0];
        p.dom.set_attribute(x, "class", "to");
        re_render(&mut p);
        for ms in [250, 500] {
            p.advance_animation_frame(origin + Duration::from_millis(ms));
            apply_active_animations(&mut p);
            let style = p.dom.world().get::<&ComputedStyle>(x).unwrap();
            let matrix =
                elidex_plugin::transform_math::function_to_4x4_no_resolve(&style.transform[0]);
            let angle = if ms == 250 {
                std::f64::consts::FRAC_PI_8
            } else {
                std::f64::consts::FRAC_PI_4
            };
            assert!((matrix[cosine] - angle.cos()).abs() < 1e-12);
            assert!((matrix[sine] - angle.sin()).abs() < 1e-12);
        }
    }
}

#[test]
fn singular_matrix_restyle_skips_transition_and_events() {
    let singular = "matrix3d(1,0,0,1,0,1,0,0,0,0,1,0,1,0,0,1)";
    let identity = "matrix(1,0,0,1,0,0)";
    for (before, after) in [(singular, identity), (identity, singular)] {
        let css = format!(
            "div {{transform:{before};transition:transform 1s linear}} .to {{transform:{after}}}"
        );
        let mut p = build_pipeline_interactive("<div></div>", &css);
        let origin = clock(&mut p);
        let x = p.dom.query_by_tag("div")[0];
        p.dom.set_attribute(x, "class", "to");
        re_render(&mut p);
        let dst = p
            .dom
            .world()
            .get::<&ComputedStyle>(x)
            .unwrap()
            .transform
            .clone();
        assert_eq!(dst.len(), 1);
        let m = elidex_plugin::transform_math::function_to_4x4_no_resolve(&dst[0]);
        assert_eq!(m[3], f64::from(after == singular));
        assert!(p
            .dom
            .world()
            .get::<&ActiveAnimations>(x)
            .map_or(true, |a| a.active_transitions().is_empty()));
        p.advance_animation_frame(origin + Duration::from_millis(1));
        assert!(frames(&p).is_empty());
    }
}
