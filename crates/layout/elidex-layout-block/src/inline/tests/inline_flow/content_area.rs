use super::*;
use elidex_ecs::InlineFlow;
use elidex_plugin::{InlineClientRects, LineHeight};
use elidex_text::{shape_runs, FontStyle, ShapeAxis};

fn fonts() -> FontDatabase {
    FontDatabase::from_fixtures(
        &[
            include_bytes!("../../../../../../text/elidex-shaping/tests/fixtures/latin.ttf"),
            include_bytes!("../../../../../../text/elidex-shaping/tests/fixtures/kana.ttf"),
        ],
        "Straße Å",
    )
}

fn style() -> ComputedStyle {
    ComputedStyle {
        display: Display::Inline,
        font_family: vec!["serif".into(), "Kana".into()],
        font_size: 10.,
        line_height: LineHeight::Px(30.),
        ..Default::default()
    }
}

fn element(dom: &mut EcsDom, parent: Entity, style: ComputedStyle, text: &str) -> Entity {
    let child = dom.create_element_ownerless_fixture("span", Attributes::default());
    dom.world_mut().insert_one(child, style).unwrap();
    dom.append_child(parent, child);
    if !text.is_empty() {
        let node = dom.create_text_ownerless_fixture(text);
        dom.append_child(child, node);
    }
    child
}

fn page(style: ComputedStyle) -> (EcsDom, Entity) {
    let mut dom = EcsDom::new();
    let p = dom.create_element_ownerless_fixture("p", Attributes::default());
    dom.world_mut()
        .insert_one(
            p,
            ComputedStyle {
                display: Display::Block,
                ..style
            },
        )
        .unwrap();
    (dom, p)
}

fn layout(dom: &mut EcsDom, parent: Entity, width: f32) {
    let children = dom.composed_children(parent);
    layout_inline_context(dom, &children, width, parent, Point::ZERO, &env(&fonts()));
}

fn rect(dom: &EcsDom, entity: Entity) -> elidex_plugin::Rect {
    dom.world().get::<&LayoutBox>(entity).unwrap().content
}

fn near(value: f32, expected: f32) {
    assert!((value - expected).abs() < 0.01, "{value} vs {expected}");
}

#[test]
fn fallback_uses_first_face_metrics_even_beside_a_tall_atomic() {
    let db = fonts();
    let params = TextMeasureParams {
        families: &["serif", "Kana"],
        font_size: 10.,
        weight: 400,
        style: FontStyle::Normal,
        letter_spacing: 0.,
        word_spacing: 0.,
    };
    let mixed = shape_runs(&db, &params, "A漢", ShapeAxis::Horizontal).unwrap();
    assert!(mixed.runs.iter().any(|r| r.font_id != mixed.first_face));
    let empty = measure_text(&db, &params, "").unwrap();
    near(empty.ascent, mixed.metrics.ascent);
    near(empty.descent, mixed.metrics.descent);
    for tall in [false, true] {
        let (mut dom, p) = page(style());
        let span = element(
            &mut dom,
            p,
            ComputedStyle {
                line_height: LineHeight::Px(0.),
                ..style()
            },
            "A漢",
        );
        if tall {
            element(
                &mut dom,
                p,
                ComputedStyle {
                    display: Display::InlineBlock,
                    width: Dimension::Length(10.),
                    height: Dimension::Length(100.),
                    ..style()
                },
                "",
            );
        }
        layout(&mut dom, p, 200.);
        let area = rect(&dom, span);
        near(area.origin.y, 0.);
        near(area.size.height, empty.ascent - empty.descent);
        let flow = dom.world().get::<&InlineFlow>(span).unwrap();
        near(
            flow.fragments[0].lines[0].block_size,
            if tall { 100. } else { 0. },
        );
    }
}

#[test]
fn vertical_box_uses_its_own_em_at_the_column_center() {
    for mode in [WritingMode::VerticalLr, WritingMode::VerticalRl] {
        let owner = ComputedStyle {
            writing_mode: mode,
            ..style()
        };
        let (mut dom, p) = page(owner.clone());
        let span = element(&mut dom, p, owner.clone(), "");
        element(
            &mut dom,
            span,
            ComputedStyle {
                display: Display::Contents,
                font_size: 40.,
                ..owner
            },
            "漢",
        );
        layout(&mut dom, p, 200.);
        let flow = dom.world().get::<&InlineFlow>(span).unwrap();
        let line = &flow.fragments[0].lines[0];
        let area = rect(&dom, span);
        near(area.size.width, 10.);
        near(area.center().x, line.block_start + line.block_size / 2.);
    }
}

#[test]
fn wrapped_fragments_use_content_height_until_they_fit_on_one_line() {
    let (mut dom, p) = page(style());
    let span = element(&mut dom, p, style(), "AB AB");
    layout(&mut dom, p, 16.);
    {
        let lines = dom.world().get::<&InlineClientRects>(span).unwrap();
        assert_eq!(lines.0.len(), 2);
        for line in &lines.0 {
            near(line.size.height, 10.);
        }
        near(lines.0[1].origin.y, 30.);
    }
    layout(&mut dom, p, 100.);
    assert!(dom.world().get::<&InlineClientRects>(span).is_err());
    near(rect(&dom, span).size.height, 10.);
}

#[test]
fn box_starts_follow_the_elements_own_fragments_in_logical_order() {
    let (mut dom, p) = page(style());
    let first = element(&mut dom, p, style(), "AB AB");
    let second = element(&mut dom, p, style(), "AB");
    layout(&mut dom, p, 16.);
    {
        let flow = dom.world().get::<&InlineFlow>(first).unwrap();
        assert!(!flow.fragments[0].lines[0].boxes.spilled());
        let starts: Vec<_> = flow.fragments[0]
            .lines
            .iter()
            .flat_map(|line| line.boxes.iter().map(|b| (b.element, b.fragment)))
            .collect();
        let count = dom.inline_border_boxes(first).unwrap().lines().len();
        assert!(count > 1);
        assert_eq!(starts.len(), count + 1);
        for (index, start) in starts[..count].iter().enumerate() {
            assert_eq!(*start, (first, index));
        }
        assert_eq!(starts[count], (second, 0));
    }
    layout(&mut dom, p, 200.);
    let flow = dom.world().get::<&InlineFlow>(first).unwrap();
    let line = &flow.fragments[0].lines[0];
    assert_eq!(line.boxes.len(), 2);
    assert!(
        !line.boxes.spilled(),
        "two sibling starts allocated on the heap"
    );
    assert_eq!(line.boxes[0].before_run, 0);
    assert_eq!(line.boxes[1].before_run, line.runs.len() - 1);
    assert!(line.boxes.iter().all(|start| start.fragment == 0));
}
