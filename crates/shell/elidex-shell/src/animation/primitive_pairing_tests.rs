use super::*;
use elidex_layout::HitTestQuery;
use elidex_plugin::{Point, Vector};
use elidex_render::DisplayItem;

fn check_frame(p: &mut PipelineResult, target: Entity, left: f64, right: f64, probes: [f32; 2]) {
    let mut affine = None;
    let mut bounds = None;
    for item in p.display_list.ungrouped_items() {
        match item {
            DisplayItem::PushTransform { affine: transform } => affine = Some(*transform),
            DisplayItem::PopTransform => affine = None,
            DisplayItem::SolidRect { rect, color }
                if color.r == 255 && color.g == 0 && color.b == 0 =>
            {
                let [scale, _, _, _, offset, _] = affine.expect("transformed target fill");
                let start = f64::from(rect.origin.x) * scale + offset;
                bounds = Some((start, start + f64::from(rect.size.width) * scale));
            }
            _ => {}
        }
    }
    let (actual_left, actual_right) = bounds.expect("painted red rectangle");
    assert!(
        (actual_left - left).abs() < 1e-8 && (actual_right - right).abs() < 1e-8,
        "{bounds:?} vs [{left}, {right})"
    );
    for x in probes {
        let hit = p.hit_test(&HitTestQuery {
            point: Point::new(x, 1.),
            scroll: Vector::<f32>::ZERO,
        });
        assert_eq!(
            hit.is_some_and(|h| h.entity == target),
            (left..right).contains(&f64::from(x)),
            "hit at {x}, [{left},{right})"
        );
    }
}

#[test]
fn primitive_pairing_orders_static_and_animated_paint_and_hits() {
    for (width, height, transform, pivot, translation, probes) in [
        (2., 2., "scale(2) translateX(10px)", 0., 20., [11., 21.]),
        (2., 2., "translateX(10px) scale(2)", 0., 10., [6., 11.]),
        (20., 4., "scale(2)", 10., 0., [3., 28.]),
    ] {
        let css = format!("html,body {{margin:0}} div {{width:{width}px;height:{height}px;background-color:red;transform-origin:{pivot}px 0px;transform:{transform};transition:transform 1s linear}} .to {{transform:rotate(0deg)}}");
        let mut p = build_pipeline_interactive("<div></div>", &css);
        let origin = clock(&mut p);
        let target = p.dom.query_by_tag("div")[0];
        for frame in [None, Some(0.), Some(1. / 1024.), Some(0.5)] {
            if let Some(t) = frame {
                if t == 0. {
                    p.dom.set_attribute(target, "class", "to");
                    re_render(&mut p);
                }
                p.advance_animation_frame(origin + Duration::from_secs_f64(t));
                re_render(&mut p);
            }
            let t = Duration::from_secs_f64(frame.unwrap_or(0.)).as_secs_f64();
            let scale = 2. - t;
            let left = translation * (1. - t) + pivot * (1. - scale);
            check_frame(&mut p, target, left, left + width * scale, probes);
        }
    }
}

#[test]
fn percentage_translation_restyle_samples_omitted_coordinates() {
    use elidex_plugin::{transform_math::function_list_product, CssValue, Size, TransformFunction};
    for horizontal in ["translateX(80%)", "translate(80%)"] {
        for (from, to, reverse) in [
            (horizontal, "translateY(40%)", false),
            ("translateY(40%)", horizontal, true),
        ] {
            let css = format!("div {{width:200px;height:100px;transform:{from};transition:transform 1s linear}} .to {{transform:{to}}}");
            let mut p = build_pipeline_interactive("<div></div>", &css);
            let origin = clock(&mut p);
            let id = p.dom.query_by_tag("div")[0];
            p.dom.set_attribute(id, "class", "to");
            re_render(&mut p);
            assert_eq!(
                p.dom
                    .world()
                    .get::<&ActiveAnimations>(id)
                    .unwrap()
                    .active_transitions()
                    .len(),
                1
            );
            for (ms, forward_x, forward_y) in [(250, 60., 10.), (500, 40., 20.), (750, 20., 30.)] {
                p.advance_animation_frame(origin + Duration::from_millis(ms));
                re_render(&mut p);
                let style = p.dom.world().get::<&ComputedStyle>(id).unwrap();
                let (x, y) = if reverse {
                    (80. - forward_x, 40. - forward_y)
                } else {
                    (forward_x, forward_y)
                };
                assert_eq!(
                    style.transform,
                    vec![TransformFunction::Translate(
                        CssValue::Percentage(x),
                        CssValue::Percentage(y)
                    )],
                    "{from} to {to} at {ms}ms"
                );
                let m = function_list_product(&style.transform, Size::new(200., 100.));
                assert_eq!([m[12], m[13]], [2. * f64::from(x), f64::from(y)]);
            }
        }
    }
}

#[test]
fn percentage_translation_restyle_pads_shorter_list_in_both_directions() {
    use elidex_plugin::{transform_math::function_list_product, CssValue, Size, TransformFunction};
    let short = "scale(1)";
    let long = "scale(1) translateY(40%)";
    for (from, to) in [(short, long), (long, short)] {
        let css = format!("div {{width:200px;height:100px;transform:{from};transition:transform 1s linear}} .to {{transform:{to}}}");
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
        assert_eq!(
            style.transform,
            vec![
                TransformFunction::Scale(1., 1.),
                TransformFunction::TranslateY(CssValue::Percentage(20.))
            ]
        );
        assert_eq!(
            function_list_product(&style.transform, Size::new(200., 100.))[13],
            20.
        );
    }
}

#[test]
fn primitive_pairing_singular_none_and_suffix_skip_transitions() {
    let singular = crate::animation::grammar_tests::singular_matrices()[0].0;
    let prefixed = format!("rotate(90deg) {singular}");
    for (one, two) in [
        ("none", singular),
        ("rotate(0deg) scale(1)", prefixed.as_str()),
    ] {
        for (before, after) in [(one, two), (two, one)] {
            let css = format!("div {{transform:{before};transition:transform 1s linear}} .to {{transform:{after}}}");
            let mut p = build_pipeline_interactive("<div></div>", &css);
            let expected =
                build_pipeline_interactive("<div></div>", &format!("div {{transform:{after}}}"));
            let id = expected.dom.query_by_tag("div")[0];
            let destination = expected
                .dom
                .world()
                .get::<&ComputedStyle>(id)
                .unwrap()
                .transform
                .clone();
            let origin = clock(&mut p);
            let id = p.dom.query_by_tag("div")[0];
            p.dom.set_attribute(id, "class", "to");
            re_render(&mut p);
            for ms in [0, 500, 1000] {
                p.advance_animation_frame(origin + Duration::from_millis(ms));
                re_render(&mut p);
                assert_eq!(
                    p.dom.world().get::<&ComputedStyle>(id).unwrap().transform,
                    destination
                );
                assert!(p
                    .dom
                    .world()
                    .get::<&ActiveAnimations>(id)
                    .map_or(true, |a| a.active_transitions().is_empty()));
                assert!(frames(&p).is_empty());
            }
        }
    }
}
