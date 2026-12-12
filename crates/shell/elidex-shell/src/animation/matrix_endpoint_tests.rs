use super::*;

const IDENTITY_2D: &str = "matrix(1,0,0,1,0,0)";
const IDENTITY_3D: &str = "matrix3d(1,0,0,0,0,1,0,0,0,0,1,0,0,0,0,1)";
const ROTATE_Z: &str = "matrix(0,1,-1,0,0,0)";
const ROTATE_X: &str = "matrix3d(1,0,0,0,0,0,1,0,0,-1,0,0,0,0,0,1)";

#[test]
fn rotation_axis_regression_retarget_preserves_full_turn() {
    let css = "div { transform:rotate3d(2,3,0,0deg); transition:transform 1s linear }
               .first { transform:rotate3d(2,3,0,180deg) }
               .second { transform:rotate3d(2,3,0,450deg) }";
    let mut p = build_pipeline_interactive("<div></div>", css);
    let origin = clock(&mut p);
    let target = p.dom.query_by_tag("div")[0];
    for (class, elapsed, angle) in [("first", 500, 90.), ("second", 1000, 270.)] {
        p.dom.set_attribute(target, "class", class);
        re_render(&mut p);
        p.advance_animation_frame(origin + Duration::from_millis(elapsed));
        re_render(&mut p);
        let style = p.dom.world().get::<&ComputedStyle>(target).unwrap();
        let matrix = elidex_plugin::transform_math::function_to_4x4_no_resolve(&style.transform[0]);
        let expected = -3. / 13_f64.sqrt() * f64::to_radians(angle).sin();
        assert!(
            (matrix[2] - expected).abs() < 1e-12,
            "{class}: {} vs {expected}",
            matrix[2]
        );
    }
}

fn check_quarter_turn(identity: &str, rotation: &str, axis: usize) {
    for reverse in [false, true] {
        let (before, after) = if reverse {
            (rotation, identity)
        } else {
            (identity, rotation)
        };
        let css = format!(
            "div {{transform:{before};transition:transform 1s linear}} .to {{transform:{after}}}"
        );
        let mut p = build_pipeline_interactive("<div></div>", &css);
        let origin = clock(&mut p);
        let x = p.dom.query_by_tag("div")[0];
        p.dom.set_attribute(x, "class", "to");
        re_render(&mut p);
        for ms in [0_u32, 250, 500, 1000] {
            p.advance_animation_frame(origin + Duration::from_millis(ms.into()));
            re_render(&mut p);
            let style = p.dom.world().get::<&ComputedStyle>(x).unwrap();
            let actual =
                elidex_plugin::transform_math::function_to_4x4_no_resolve(&style.transform[0]);
            let elapsed = if reverse { 1000 - ms } else { ms };
            let (sin, cos) = (f64::from(elapsed) / 1000.0 * std::f64::consts::FRAC_PI_2).sin_cos();
            let mut expected = elidex_plugin::transform_math::IDENTITY_4X4;
            let first = (axis + 1) % 3;
            let second = (axis + 2) % 3;
            expected[5 * first] = cos;
            expected[5 * second] = cos;
            expected[4 * first + second] = sin;
            expected[4 * second + first] = -sin;
            for (i, (a, b)) in actual.iter().zip(expected).enumerate() {
                assert!(
                    (a - b).abs() < 1e-12,
                    "{before} → {after}, {ms}ms, coefficient {i}: {a} vs {b}"
                );
            }
        }
    }
}

#[test]
fn quarter_turn_same_matrix_2d() {
    check_quarter_turn(IDENTITY_2D, ROTATE_Z, 2);
}

#[test]
fn quarter_turn_same_matrix_3d() {
    check_quarter_turn(IDENTITY_3D, ROTATE_X, 0);
}

#[test]
fn quarter_turn_mixed_affine() {
    check_quarter_turn(IDENTITY_3D, ROTATE_Z, 2);
}

#[test]
fn quarter_turn_mixed_spatial() {
    check_quarter_turn(IDENTITY_2D, ROTATE_X, 0);
}

fn active_step_transform(from: &str, to: &str, timing: &str) -> ComputedStyle {
    let css =
        format!("div {{transform:{from};transition:transform 1s {timing}}} .to {{transform:{to}}}");
    let mut p = build_pipeline_interactive("<div></div>", &css);
    let origin = clock(&mut p);
    let target = p.dom.query_by_tag("div")[0];
    p.dom.set_attribute(target, "class", "to");
    re_render(&mut p);
    p.advance_animation_frame(origin + Duration::from_millis(500));
    re_render(&mut p);
    assert_eq!(
        p.dom
            .world()
            .get::<&ActiveAnimations>(target)
            .unwrap()
            .active_transitions()
            .len(),
        1
    );
    let style = p.dom.world().get::<&ComputedStyle>(target).unwrap();
    (*style).clone()
}

#[test]
fn mismatched_shear_transition_keeps_authored_endpoints() {
    let shear = "matrix(1,0,3,4,0,8)";
    let rotate = "rotate(0deg)";
    for (from, to, timing) in [
        (shear, rotate, "steps(1,end)"),
        (rotate, shear, "steps(1,start)"),
    ] {
        let style = active_step_transform(from, to, timing);
        let mut expected = elidex_plugin::transform_math::IDENTITY_4X4;
        expected[4] = 3.;
        expected[5] = 4.;
        expected[13] = 8.;
        assert_eq!(
            elidex_plugin::transform_math::function_to_4x4_no_resolve(&style.transform[0]),
            expected,
            "{timing}"
        );
    }
}

#[test]
fn none_matrix_transition_retains_identity_at_active_endpoint() {
    let scale = "matrix(2,0,0,2,0,0)";
    for (from, to, timing) in [
        ("none", scale, "steps(1,end)"),
        (scale, "none", "steps(1,start)"),
    ] {
        let style = active_step_transform(from, to, timing);
        assert!(style.has_transform, "{from} to {to}");
        assert_eq!(
            style.transform,
            vec![elidex_plugin::TransformFunction::Matrix(
                elidex_plugin::transform_math::IDENTITY
            )]
        );
    }
}

#[test]
fn singular_matrix_restyle_skips_transition_and_events() {
    for (singular, coefficients) in crate::animation::grammar_tests::singular_matrices() {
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
            assert_eq!(
                m,
                if after == singular {
                    coefficients
                } else {
                    elidex_plugin::transform_math::IDENTITY_4X4
                }
            );
            assert!(p
                .dom
                .world()
                .get::<&ActiveAnimations>(x)
                .map_or(true, |a| a.active_transitions().is_empty()));
            p.advance_animation_frame(origin + Duration::from_millis(1));
            assert!(frames(&p).is_empty());
        }
    }
}
