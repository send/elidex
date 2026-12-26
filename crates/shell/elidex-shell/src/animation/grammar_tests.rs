use crate::{build_pipeline_interactive, re_render};
use elidex_plugin::{ComputedStyle, Dimension};

fn sample(keyframes: &str, progress: f64) -> ComputedStyle {
    sample_with_grow(keyframes, progress, 4.)
}

fn sample_with_grow(keyframes: &str, progress: f64, grow: f32) -> ComputedStyle {
    sample_on(
        keyframes,
        progress,
        &format!("flex-grow:{grow}; margin-left:80px"),
    )
}

fn sample_on(keyframes: &str, progress: f64, underlying: &str) -> ComputedStyle {
    let css = format!(
        "@keyframes test {{ {keyframes} }} div {{ {underlying}; animation-name:test; animation-duration:1s; animation-timing-function:linear }}"
    );
    let mut result = build_pipeline_interactive("<div></div>", &css);
    let target = result.dom.query_by_tag("div")[0];
    let _events = result.tick_animations(progress);
    re_render(&mut result);
    let style = result.dom.world().get::<&ComputedStyle>(target).unwrap();
    (*style).clone()
}

#[test]
fn rotation_axis_regression_opposite_z_uses_planar_interpolation() {
    for (from, to) in [(1, -1), (-1, 1)] {
        let rule = format!(
            "from {{transform:rotate3d(0,0,{from},91deg)}} to {{transform:rotate3d(0,0,{to},91deg)}}"
        );
        let style = sample(&rule, 0.5);
        let matrix = elidex_plugin::transform_math::function_to_4x4_no_resolve(&style.transform[0]);
        // The shorter planar arc crosses 180 degrees, mapping X to -X.
        assert!(
            (matrix[0] + 1.).abs() < 1e-12 && matrix[1].abs() < 1e-12,
            "{matrix:?}"
        );
    }
}

#[test]
fn keyframes_interpolate_distinct_rotation_axes() {
    for (x, y) in [
        ("rotateX(90deg)", "rotateY(90deg)"),
        ("rotate3d(1,0,0,90deg)", "rotate3d(0,1,0,90deg)"),
    ] {
        for (from, to) in [(x, y), (y, x)] {
            let rule = format!("from {{transform:{from}}} to {{transform:{to}}}");
            let style = sample(&rule, 0.5);
            let actual =
                elidex_plugin::transform_math::function_to_4x4_no_resolve(&style.transform[0]);
            // Midpoint quaternion (1,1,0,2)/sqrt(6), applied to X, Y and Z.
            for (column, expected) in [[2., 1., -2.], [1., 2., 2.], [2., -2., 1.]]
                .iter()
                .enumerate()
            {
                for (row, value) in expected.iter().enumerate() {
                    assert!(
                        (actual[4 * column + row] - value / 3.).abs() < 1e-12,
                        "{from} to {to}: {actual:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn keyframes_rotation_axes_quarter_progress_and_endpoints() {
    // X90 and Y90 are separated by pi/3 on the unit quaternion sphere.
    // Spherical weights give q=(x,y,0,x+y); its first column is the image of X.
    for reverse in [false, true] {
        let (from, to) = if reverse { ("Y", "X") } else { ("X", "Y") };
        let rule =
            format!("from {{transform:rotate{from}(90deg)}} to {{transform:rotate{to}(90deg)}}");
        for progress in [0., 0.25, 1.] {
            let t = if reverse { 1. - progress } else { progress };
            let angle = std::f64::consts::FRAC_PI_3;
            let weight = std::f64::consts::FRAC_1_SQRT_2 / angle.sin();
            let x = ((1. - t) * angle).sin() * weight;
            let y = (t * angle).sin() * weight;
            let expected = [1. - 2. * y * y, 2. * x * y, -2. * y * (x + y)];
            let style = sample_on(&rule, progress, "animation-fill-mode:both");
            let m = elidex_plugin::transform_math::function_to_4x4_no_resolve(&style.transform[0]);
            for (actual, oracle) in m.iter().zip(expected) {
                assert!(
                    (actual - oracle).abs() < 1e-12,
                    "{from} to {to} at {progress}: {m:?}"
                );
            }
        }
    }
}

#[test]
fn primitive_pairing_keeps_the_prefix_and_converts_only_the_suffix() {
    use elidex_plugin::{transform_math::function_list_product, Size};
    for (a, b) in [
        ("translateX(0px)", "translateY(0px)"),
        ("scaleX(1)", "scaleY(1)"),
        ("scaleX(1)", "scaleZ(1)"),
        ("translateZ(0px)", "translateY(0px)"),
    ] {
        let rule = format!(
            "from {{transform:{a} rotate(0deg) scale(1)}} to {{transform:{b} rotate(720deg) skewX(0deg)}}"
        );
        let style = sample(&rule, 0.25);
        assert_eq!(style.transform.len(), 3);
        let matrix = function_list_product(&style.transform, Size::ZERO);
        assert!((matrix[0] + 1.).abs() < 1e-12);
    }
    for (axis, expected_z) in [("1e-12", 1.), ("0", 0.)] {
        let rotation = format!("rotate3d({axis},0,0,90deg)");
        let rule = format!(
            "from {{transform:translateX(0px) {rotation}}} to {{transform:scale(1) {rotation}}}"
        );
        for t in [0., 0.5, 1.] {
            let style = sample_on(&rule, t, "animation-fill-mode:both");
            let matrix = function_list_product(&style.transform, Size::ZERO);
            assert!(
                (matrix[6] - expected_z).abs() < 1e-12
                    && (matrix[5] - (1. - expected_z)).abs() < 1e-12,
                "{axis}, {t}: {matrix:?}"
            );
        }
    }
}

#[test]
fn primitive_pairing_percentages_resolve_against_the_reference_box() {
    use elidex_plugin::{transform_math::function_list_product, Size};
    for (a, b) in [
        ("translateX(80%)", "translateY(40%)"),
        ("translateY(40%)", "translateX(80%)"),
    ] {
        let style = sample(&format!("from {{transform:{a}}} to {{transform:{b}}}"), 0.5);
        let matrix = function_list_product(&style.transform, Size::new(200., 100.));
        assert_eq!([matrix[12], matrix[13]], [80., 20.]);
    }
}

#[test]
fn primitive_pairing_singular_keyframes_switch_the_whole_property() {
    let singular = singular_matrices()[0].0;
    let prefixed = format!("rotate(90deg) {singular}");
    for (one, two) in [
        ("none", singular),
        ("rotate(0deg) scale(1)", prefixed.as_str()),
    ] {
        for (from, to) in [(one, two), (two, one)] {
            let rule = format!("from {{transform:{from}}} to {{transform:{to}}}");
            for (t, expected) in [(0.499, from), (0.5, to), (0.501, to)] {
                let direct = build_pipeline_interactive(
                    "<div></div>",
                    &format!("div {{transform:{expected}}}"),
                );
                let id = direct.dom.query_by_tag("div")[0];
                assert_eq!(
                    sample(&rule, t).transform,
                    direct
                        .dom
                        .world()
                        .get::<&ComputedStyle>(id)
                        .unwrap()
                        .transform
                );
            }
        }
    }
}

#[test]
fn singular_matrix_keyframes_switch_the_complete_value() {
    for (singular, coefficients) in singular_matrices() {
        let identity = "matrix(1,0,0,1,0,0)";
        for (a, b) in [(singular, identity), (identity, singular)] {
            let rule = format!("from {{transform:{a}}} to {{transform:{b}}}");
            for (t, expected) in [(0.499, a), (0.5, b)] {
                let result = sample(&rule, t).transform;
                assert_eq!(result.len(), 1);
                let matrix = elidex_plugin::transform_math::function_to_4x4_no_resolve(&result[0]);
                let reference = if expected == singular {
                    coefficients
                } else {
                    elidex_plugin::transform_math::IDENTITY_4X4
                };
                assert_eq!(matrix, reference);
            }
        }
    }
}

pub(super) fn singular_matrices() -> [(&'static str, [f64; 16]); 4] {
    let mut duplicate = elidex_plugin::transform_math::IDENTITY_4X4;
    duplicate[3] = 1.;
    duplicate[12] = 1.;
    let mut proportional = duplicate;
    proportional[12] = 49.;
    proportional[15] = 49.;
    let mut affine = elidex_plugin::transform_math::IDENTITY_4X4;
    affine[1] = 3.;
    affine[4] = 7.;
    affine[5] = 21.;
    [
        ("matrix3d(1,0,0,1,0,1,0,0,0,0,1,0,1,0,0,1)", duplicate),
        ("matrix(1,3,7,21,0,0)", affine),
        ("matrix3d(1,0,0,1,0,1,0,0,0,0,1,0,49,0,0,49)", proportional),
        // The full determinant is 49. Removing perspective makes columns 1 and 2 proportional.
        (
            "matrix3d(1,1,0,1,49,49,0,0,0,0,1,0,0,1,0,1)",
            [
                1., 1., 0., 1., 49., 49., 0., 0., 0., 0., 1., 0., 0., 1., 0., 1.,
            ],
        ),
    ]
}

#[test]
fn property_offsets_ignore_unrelated_or_invalid_declarations() {
    for interior in ["opacity:.5", "margin-left:invalid"] {
        let frames = format!(
            "from {{ flex:0 4 auto; margin-left:0px }} 50% {{ {interior}; animation-timing-function:steps(1, end) }} to {{ flex:calc(1 + 1) calc(-1) auto; margin-left:100px }}"
        );
        for (t, grow, shrink, margin) in [
            (0.25, 0.5, 3., 25.),
            (0.5, 1., 2., 50.),
            (0.75, 1.5, 1., 75.),
        ] {
            let style = sample(&frames, t);
            assert_eq!(style.flex_grow, grow);
            assert_eq!(style.flex_shrink, shrink);
            let literal = sample(
                "from { flex-grow:0; flex-shrink:4 } to { flex-grow:2; flex-shrink:0 }",
                t,
            );
            assert_eq!(
                (style.flex_grow, style.flex_shrink),
                (literal.flex_grow, literal.flex_shrink)
            );
            assert_eq!(style.margin_left, Dimension::Length(margin));
        }
    }
}

#[test]
fn pending_direct_and_shorthand_override_same_offset_discretely() {
    for declaration in ["flex:var(--x)", "flex-grow:var(--x)"] {
        let frames = format!("from {{ flex-grow:0 }} to {{ flex-grow:2; {declaration} }}");
        assert_eq!(sample(&frames, 0.25).flex_grow, 0.);
        assert_eq!(sample(&frames, 0.75).flex_grow, 4.);
    }
}

#[test]
fn missing_endpoints_read_underlying_value() {
    assert_eq!(sample("to { flex-grow:2 }", 0.5).flex_grow, 3.);
    assert_eq!(
        sample_with_grow("from { flex-grow:4 }", 0.5, 2.).flex_grow,
        3.
    );
    assert_eq!(
        sample("from { margin-left:0px } to { margin-left:1in }", 0.5).margin_left,
        Dimension::Length(48.)
    );
    assert_eq!(
        sample("to { margin-left:1in }", 0.5).margin_left,
        Dimension::Length(88.)
    );
}

#[test]
fn shared_keyframes_use_each_targets_font_and_current_viewport() {
    let css = "@keyframes test { from {margin-left:0px;margin-top:0px} to {margin-left:2em;margin-top:10lvw} } div {animation-name:test;animation-duration:1s;animation-timing-function:linear} #a {font-size:12px} #b {font-size:24px}";
    let mut result = build_pipeline_interactive("<div id=a></div><div id=b></div>", css);
    let _events = result.tick_animations(0.5);
    for width in [200., 400.] {
        result.viewport.width = width;
        re_render(&mut result);
        for entity in result.dom.query_by_tag("div") {
            let style = result.dom.world().get::<&ComputedStyle>(entity).unwrap();
            assert_eq!(
                style.margin_left,
                Dimension::Length(f64::from(style.font_size))
            );
            assert_eq!(style.margin_top, Dimension::Length(f64::from(width) * 0.05));
        }
    }
}

#[test]
fn keyframe_translation_uses_target_font_before_interpolating() {
    use elidex_plugin::{CssValue, LengthUnit, TransformFunction};
    let style = sample(
        "from {transform:translateX(0px)} to {transform:translateX(2em)}",
        0.5,
    );
    assert_eq!(
        style.transform,
        vec![TransformFunction::TranslateX(CssValue::Length(
            style.font_size,
            LengthUnit::Px
        ))]
    );
}

#[test]
fn parent_and_child_read_pre_animation_fonts_for_the_frame() {
    let css = "@keyframes parent {from {font-size:20px} to {font-size:40px}} @keyframes child {from {font-size:2em} to {font-size:2em}} div, span {animation-duration:1s;animation-timing-function:linear} div {font-size:20px;animation-name:parent} span {animation-name:child}";
    let mut result = build_pipeline_interactive("<div><span></span></div>", css);
    let _events = result.tick_animations(0.5);
    re_render(&mut result);
    for (tag, size) in [("div", 30.), ("span", 40.)] {
        let entity = result.dom.query_by_tag(tag)[0];
        assert_eq!(
            result
                .dom
                .world()
                .get::<&ComputedStyle>(entity)
                .unwrap()
                .font_size,
            size
        );
    }
}

#[test]
fn two_targets_share_declared_keyframes_and_keep_distinct_underlying_values() {
    let css = "@keyframes test { to { flex-grow:calc(1 + 1); flex-grow:-1; margin-left:1in } } div { animation-name:test; animation-duration:1s; animation-timing-function:linear; margin-left:0px } #first {flex-grow:4} #second {flex-grow:8}";
    let mut result = build_pipeline_interactive("<div id=first></div><div id=second></div>", css);
    let rule = result
        .animation_engine
        .get_keyframes("test")
        .unwrap()
        .clone();
    let _events = result.tick_animations(0.5);
    re_render(&mut result);
    let entities = result.dom.query_by_tag("div");
    assert_eq!(entities.len(), 2);
    for entity in entities {
        let attributes = result
            .dom
            .world()
            .get::<&elidex_ecs::Attributes>(entity)
            .unwrap();
        let expected = if attributes.get("id").is_some_and(|v| v == "first") {
            3.
        } else {
            5.
        };
        let style = result.dom.world().get::<&ComputedStyle>(entity).unwrap();
        assert_eq!(style.flex_grow, expected);
        assert_eq!(style.margin_left, Dimension::Length(48.));
    }
    assert_eq!(result.animation_engine.get_keyframes("test"), Some(&rule));
}

#[test]
fn css_wide_flex_endpoints_resolve_before_interpolation() {
    for t in [0.25, 0.75] {
        let expected = sample("from {flex:0 1 auto} to {flex:2 1 auto}", t).flex_grow;
        for decl in ["flex:initial", "flex-grow:initial", "flex:unset"] {
            assert_eq!(
                sample(&format!("from {{{decl}}} to {{flex:2 1 auto}}"), t).flex_grow,
                expected
            );
        }
    }
}

#[test]
fn integer_transport_explicit_keyframe_midpoint() {
    let style = sample_on(
        "from {order:16777216;z-index:16777216} to {order:16777218;z-index:16777218}",
        0.5,
        "order:0;z-index:0",
    );
    assert_eq!((style.order, style.z_index), (16_777_217, Some(16_777_217)));
}

#[test]
fn integer_transport_implicit_keyframe_endpoint() {
    for (time, expected) in [(0.375, 16_777_218), (0.0, 16_777_217)] {
        let style = sample_on(
            "to {order:16777219;z-index:16777219}",
            time,
            "order:16777217;z-index:16777217",
        );
        assert_eq!(
            (style.order, style.z_index),
            (expected, Some(expected)),
            "at {time}"
        );
    }
}

#[test]
fn integer_transport_auto_keyframe_switch() {
    for (from, to, first, last) in [
        ("auto", "16777217", None, Some(16_777_217)),
        ("16777217", "auto", Some(16_777_217), None),
    ] {
        let frames = format!("from {{z-index:{from}}} to {{z-index:{to}}}");
        for (time, expected) in [(0.5_f64.next_down(), first), (0.5, last)] {
            assert_eq!(sample(&frames, time).z_index, expected);
        }
    }
}

#[test]
fn integer_transport_inherited_and_substituted_declarations() {
    let p = build_pipeline_interactive(
        "<main><div></div></main>",
        "main {order:-16777217;--z:16777217} div {order:inherit;z-index:var(--z)}",
    );
    let target = p.dom.query_by_tag("div")[0];
    let style = p.dom.world().get::<&ComputedStyle>(target).unwrap();
    assert_eq!(
        (style.order, style.z_index),
        (-16_777_217, Some(16_777_217))
    );
}

#[test]
fn integer_keyframe_samples_round_ties_toward_positive_infinity() {
    for (from, to, t, expected) in [(1, 2, 0.75, 2), (-2, -1, 0.5, -1), (1, 2, 0.25, 1)] {
        let style = sample(
            &format!("from {{order:{from};z-index:{from}}} to {{order:{to};z-index:{to}}}"),
            t,
        );
        assert_eq!((style.order, style.z_index), (expected, Some(expected)));
    }
}

#[test]
fn translate_leaves_retain_physical_and_large_viewport_units() {
    for (source, control) in [("1in", "96px"), ("10lvw", "10vw"), ("10lvh", "10vh")] {
        for function in ["translateX", "translateY", "translateZ"] {
            let frames =
                |v| format!("from {{transform:{function}(0px)}} to {{transform:{function}({v})}}");
            assert_eq!(
                sample(&frames(source), 0.5).transform,
                sample(&frames(control), 0.5).transform
            );
        }
    }
}

#[test]
fn slotted_and_shadow_children_inherit_the_flat_tree_font() {
    use elidex_ecs::{Attributes, ShadowRootMode};
    let css = "@keyframes test {from {font-size:2em} to {font-size:2em}} div {font-size:10px} span {animation-name:test;animation-duration:1s}";
    let mut result = build_pipeline_interactive("<div><span></span></div>", css);
    let host = result.dom.query_by_tag("div")[0];
    let light = result.dom.query_by_tag("span")[0];
    let root = result
        .dom
        .attach_shadow(host, ShadowRootMode::Open)
        .unwrap();
    let slot = result
        .dom
        .create_element_ownerless_fixture("slot", Attributes::default());
    result.dom.set_attribute(slot, "style", "font-size:30px");
    assert!(result.dom.append_child(root, slot));
    let internal = result
        .dom
        .create_element_ownerless_fixture("p", Attributes::default());
    result.dom.set_attribute(
        internal,
        "style",
        "animation-name:test;animation-duration:1s",
    );
    assert!(result.dom.append_child(root, internal));
    re_render(&mut result);
    assert_eq!(
        result
            .dom
            .world()
            .get::<&ComputedStyle>(internal)
            .unwrap()
            .font_size,
        20.
    );
    assert_eq!(super::inheritance_parent(&result.dom, light), Some(slot));
    assert_eq!(super::inheritance_parent(&result.dom, slot), Some(host));
    assert_eq!(
        result
            .dom
            .world()
            .get::<&ComputedStyle>(light)
            .unwrap()
            .font_size,
        60.
    );
}

#[test]
fn stylesheet_versions_replace_only_changed_keyframe_indices() {
    let mut result = build_pipeline_interactive("<div></div>", "@keyframes keep {to {opacity:1}}");
    let doc = result.document;
    let style = result
        .dom
        .create_element_ownerless_fixture("style", elidex_ecs::Attributes::default());
    let text = result
        .dom
        .create_text_ownerless_fixture("@keyframes change {to {order:1}}");
    assert!(result.dom.append_child(style, text));
    assert!(result.dom.append_child(doc, style));
    re_render(&mut result);
    let keep = std::ptr::from_ref(result.animation_engine.get_keyframes("keep").unwrap());
    let change = std::ptr::from_ref(result.animation_engine.get_keyframes("change").unwrap());
    re_render(&mut result);
    assert_eq!(
        keep,
        std::ptr::from_ref(result.animation_engine.get_keyframes("keep").unwrap())
    );
    assert_eq!(
        change,
        std::ptr::from_ref(result.animation_engine.get_keyframes("change").unwrap())
    );
    assert!(result.dom.remove_child(style, text));
    let replacement = result
        .dom
        .create_text_ownerless_fixture("@keyframes change {to {order:2}}");
    assert!(result.dom.append_child(style, replacement));
    re_render(&mut result);
    assert_eq!(
        keep,
        std::ptr::from_ref(result.animation_engine.get_keyframes("keep").unwrap())
    );
    let changed = result.animation_engine.get_keyframes("change").unwrap();
    assert_ne!(change, std::ptr::from_ref(changed));
    assert_eq!(
        changed.keyframes.last().unwrap().declarations[0].value,
        elidex_plugin::CssValue::Integer(2)
    );
    assert!(result.dom.remove_child(doc, style));
    re_render(&mut result);
    assert!(result.animation_engine.get_keyframes("change").is_none());
}

#[test]
fn inherited_flex_keyframe_uses_the_parents_computed_factors() {
    let css = "@keyframes test {from {flex:inherit} to {flex:2 1 auto}} main {flex:6 3 auto} span {flex:8 5 auto;animation-name:test;animation-duration:1s;animation-timing-function:linear}";
    let mut result = build_pipeline_interactive("<main><span></span></main>", css);
    let _events = result.tick_animations(0.5);
    re_render(&mut result);
    let span = result.dom.query_by_tag("span")[0];
    let style = result.dom.world().get::<&ComputedStyle>(span).unwrap();
    assert_eq!((style.flex_grow, style.flex_shrink), (4., 2.));
}

#[test]
fn initial_border_endpoints_use_target_style_and_color() {
    let style = sample_on(
        "from {border-top-width:initial} to {border-top-width:9px}",
        0.5,
        "border-top-style:solid",
    );
    assert_eq!(style.border_top.width, 6.);
    for border in ["none", "hidden", "solid"] {
        let style = sample_on(
            "from {border-top-width:initial;border-top-color:initial} to {border-top-width:initial;border-top-color:initial}",
            0.5,
            &format!(
                "border-top-style:{border};border-top-width:12px;color:red;border-top-color:blue"
            ),
        );
        assert_eq!(
            style.border_top.width,
            if border == "solid" { 3. } else { 0. }
        );
        assert_eq!(style.border_top.color, style.color);
    }
}

#[test]
fn discrete_computed_endpoints_replace_nondefault_underlying_values() {
    for end in ["2", "initial"] {
        let frames = format!(
            "from {{z-index:initial;line-height:initial}} to {{z-index:{end};line-height:2}}"
        );
        let style = sample_on(&frames, 0.25, "position:relative;z-index:7;line-height:4");
        assert_eq!(style.z_index, None);
        assert_eq!(style.line_height, elidex_plugin::LineHeight::Normal);
        let later = sample_on(&frames, 0.75, "position:relative;z-index:7;line-height:4");
        assert_eq!(later.z_index, end.parse().ok());
        assert_eq!(later.line_height, elidex_plugin::LineHeight::Number(2.));
    }
}

#[test]
fn perspective_property_resolves_physical_and_viewport_literals() {
    for (unit, reference) in [("1in", "96px"), ("10lvw", "10vw")] {
        let frames = |v| format!("from {{perspective:96px}} to {{perspective:{v}}}");
        let style = sample(&frames(unit), 0.5);
        assert!(style.has_perspective);
        assert_eq!(
            style.perspective,
            sample(&frames(reference), 0.5).perspective
        );
        if unit == "1in" {
            assert_eq!(style.perspective, Some(96.));
        }
    }
}

#[test]
fn percentage_basis_samples_both_implicit_endpoints() {
    for (keyframes, expected) in [
        ("to { flex-basis:60% }", 30.),
        ("from { flex-basis:60% }", 50.),
    ] {
        let style = sample_on(keyframes, 0.25, "flex-basis:20%");
        assert_eq!(
            style.flex_basis,
            elidex_plugin::FlexBasis::Percentage(f64::from(expected))
        );
        assert_eq!(
            elidex_style::get_computed("flex-basis", &style),
            elidex_plugin::CssValue::Percentage(expected)
        );
    }
}

#[test]
fn calculated_flex_basis_samples_in_the_targets_length_context() {
    for property in ["flex:1 1", "flex-basis:"] {
        for (from, to, midpoint) in [
            ("calc(10px)", "calc(50px)", 30.),
            ("calc(1em + 4px)", "calc(2em)", 32.),
            ("calc(-10px)", "calc(50px)", 25.),
        ] {
            let frames = format!("from {{{property} {from}}} to {{{property} {to}}}");
            let style = sample_on(&frames, 0.5, "font-size:20px;flex-basis:7px");
            assert_eq!(
                style.flex_basis,
                elidex_plugin::FlexBasis::Length(midpoint),
                "{frames}"
            );
        }
    }
}

#[test]
fn inheritance_parent_tracks_direct_assignment_after_clear() {
    use elidex_ecs::{Attributes, EcsDom, ShadowInit, SlotAssignmentMode};
    let mut dom = EcsDom::new();
    let host = dom.create_element_ownerless_fixture("section", Attributes::default());
    let root = dom
        .attach_shadow_with_init(
            host,
            ShadowInit {
                slot_assignment: SlotAssignmentMode::Manual,
                ..Default::default()
            },
        )
        .unwrap();
    let slot = dom.create_element_ownerless_fixture("slot", Attributes::default());
    let child = dom.create_element_ownerless_fixture("slot", Attributes::default());
    let fallback = dom.create_text_ownerless_fixture("fallback");
    assert!(dom.append_child(root, slot));
    assert!(dom.append_child(slot, fallback));
    assert!(dom.append_child(host, child));
    assert_eq!(super::inheritance_parent(&dom, fallback), Some(slot));
    assert_eq!(dom.current_assigned_slot(fallback, false), None);
    dom.slot_assign(slot, vec![child]).unwrap();
    assert_eq!(super::inheritance_parent(&dom, child), Some(slot));
    dom.slot_assign(slot, vec![]).unwrap();
    assert_eq!(dom.historical_assigned_slot(child), Some(slot));
    assert_eq!(super::inheritance_parent(&dom, child), Some(host));
}

#[test]
fn rule_width_endpoints_use_the_target_scale_once() {
    use elidex_plugin::{CssValue, LengthUnit, ResolveContext};
    let ctx = ResolveContext {
        resolution_dppx: 1.5,
        ..ResolveContext::default()
    };
    let initial = ctx.initial_style();
    let parent = ComputedStyle {
        column_rule_width: 5. / 1.5,
        ..ComputedStyle::default()
    };
    let registry = elidex_style::default_css_property_registry();
    for (keyword, expected) in [(CssValue::Initial, 4. / 1.5), (CssValue::Inherit, 5. / 1.5)] {
        let value = super::defaulted_endpoint(
            "column-rule-width",
            &keyword,
            &parent,
            &initial,
            &initial,
            &ctx,
            registry,
        );
        assert_eq!(value, CssValue::Length(expected, LengthUnit::Px));
    }
}
