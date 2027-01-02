//! Positioned descendants must retain their existing text paint route when
//! inline backgrounds are enabled. Compare the text commands independently.
use super::*;
use elidex_ecs::{EcsDom, Entity, Placement, PseudoElementMarker, TextContent};
use elidex_layout_block::{inline::layout_inline_context, LayoutEnv, NoProbe, Probe, BLOCK_ONLY};
use elidex_plugin::{ComputedStyle, CssColor, Display, LayoutBox, Point, Position};

#[derive(Clone, Copy, Debug)]
pub(super) enum Case {
    Legacy,
    Flow,
    Isolated,
    IsolatedZ,
    Contents,
    Generated,
    Atomic,
}

fn positioned_subtree(dom: &mut EcsDom, parent: Entity, case: Case) -> (Entity, Entity, Entity) {
    use elidex_plugin::Position::{Relative, Static};
    let mut child = |parent, display, position, background_color| {
        let e = dom.create_element_ownerless_fixture("span", Attributes::default());
        assert!(dom.append_child(parent, e));
        dom.world_mut()
            .insert_one(
                e,
                ComputedStyle {
                    display,
                    position,
                    background_color,
                    font_family: test_font_family_strings(),
                    ..Default::default()
                },
            )
            .unwrap();
        dom.put_output(
            e,
            LayoutBox {
                content: Rect::new(0., 0., 40., 20.),
                ..Default::default()
            },
            Placement::Definitive,
        );
        e
    };
    let outer = child(parent, Display::Inline, Static, CssColor::TRANSPARENT);
    let display = if matches!(case, Case::Contents) {
        Display::Contents
    } else {
        Display::Inline
    };
    let positioned = child(outer, display, Relative, CssColor::TRANSPARENT);
    let inner = match case {
        Case::Atomic => child(
            positioned,
            Display::InlineBlock,
            Relative,
            CssColor::TRANSPARENT,
        ),
        Case::Generated => positioned,
        _ => child(positioned, Display::Inline, Static, CssColor::RED),
    };
    (outer, positioned, inner)
}

pub(super) fn paint(case: Case) -> crate::display_list::DisplayList {
    let (mut dom, parent) = setup_block_element(
        ComputedStyle {
            display: Display::Block,
            ..Default::default()
        },
        LayoutBox {
            content: Rect::new(0., 0., 100., 50.),
            ..Default::default()
        },
    );
    let (outer, positioned, inner) = positioned_subtree(&mut dom, parent, case);
    if matches!(case, Case::Legacy) {
        dom.world_mut()
            .get::<&mut LayoutBox>(positioned)
            .unwrap()
            .content
            .origin
            .y = 12.;
    }
    if matches!(case, Case::Isolated | Case::IsolatedZ | Case::Atomic) {
        dom.world_mut()
            .get::<&mut ComputedStyle>(outer)
            .unwrap()
            .opacity = 0.5;
    }
    if matches!(case, Case::IsolatedZ) {
        dom.world_mut()
            .get::<&mut ComputedStyle>(positioned)
            .unwrap()
            .z_index = Some(2);
    }
    if matches!(case, Case::Flow) {
        // Give the outer run text so that it also takes the persisted path.
        let a = dom.create_text_ownerless_fixture("A");
        assert!(dom.insert_before(outer, a, positioned));
    }
    if matches!(case, Case::Generated) {
        dom.world_mut()
            .insert_one(positioned, PseudoElementMarker::Before)
            .unwrap();
        dom.put_style_output(positioned, TextContent("B".into()));
    } else {
        if matches!(case, Case::Atomic) {
            let a = dom.create_text_ownerless_fixture("A");
            assert!(dom.insert_before(positioned, a, inner));
        }
        let text = dom.create_text_ownerless_fixture("B");
        assert!(dom.append_child(inner, text));
    }
    let fonts = elidex_text::FontDatabase::new();
    if matches!(case, Case::Flow | Case::Atomic) {
        let env = layout_env(&fonts);
        layout_inline_context(
            &mut dom,
            &[outer],
            100.,
            parent,
            elidex_plugin::Point::ZERO,
            &env,
        );
    }
    if matches!(case, Case::Flow) {
        assert!(dom.output::<InlineFlow>(outer).is_some());
        assert!(dom.output::<InlineFlow>(inner).is_some());
    }
    build_display_list(&dom, &fonts)
}

#[test]
fn positioned_text_commands() {
    use std::hash::{Hash, Hasher};
    for case in [
        Case::Legacy,
        Case::Flow,
        Case::Isolated,
        Case::IsolatedZ,
        Case::Contents,
        Case::Generated,
        Case::Atomic,
    ] {
        let dl = paint(case);
        let glyphs: usize = text_item_glyph_counts(&dl).iter().sum();
        let expected = match case {
            Case::Legacy | Case::Flow | Case::Atomic => 2,
            Case::Isolated | Case::IsolatedZ | Case::Contents | Case::Generated => 1,
        };
        assert_eq!(glyphs, expected, "{case:?}");
        for item in &dl.0 {
            if let DisplayItem::Text {
                glyphs,
                font,
                font_size,
                color,
            } = item
            {
                let mut id = std::collections::hash_map::DefaultHasher::new();
                font.data.data().hash(&mut id);
                println!(
                    "inline-text {case:?} {glyphs:?} {:?} {} {font_size:?} {color:?}",
                    id.finish(),
                    font.index
                );
            }
        }
    }
}

fn layout_env(fonts: &elidex_text::FontDatabase) -> LayoutEnv<'_> {
    LayoutEnv {
        font_db: fonts,
        dispatch: BLOCK_ONLY,
        depth: 0,
        scroll_limits: elidex_layout_block::ScrollLimits::default(),
        viewport: None,
        layout_generation: 0,
        probe: Probe::No,
        no_probe: NoProbe::Off,
        in_cell_question: false,
        measures_cell: false,
    }
}

fn element(dom: &mut EcsDom, parent: Entity, style: ComputedStyle) -> Entity {
    let e = dom.create_element_ownerless_fixture("span", Attributes::default());
    assert!(dom.append_child(parent, e));
    dom.world_mut().insert_one(e, style).unwrap();
    e
}

fn relative_style() -> ComputedStyle {
    ComputedStyle {
        display: Display::Inline,
        position: Position::Relative,
        font_family: test_font_family_strings(),
        color: CssColor::RED,
        ..Default::default()
    }
}

#[derive(Clone, Copy)]
enum Anchor {
    Direct,
    Ancestor,
    Own,
}

fn margin_text(fonts: &elidex_text::FontDatabase, margin: f32, anchor: Anchor) -> Point {
    use elidex_plugin::Dimension;
    let (mut dom, parent) = setup_block_element(
        ComputedStyle {
            display: Display::Block,
            margin_top: Dimension::Length(f64::from(margin)),
            ..Default::default()
        },
        LayoutBox::default(),
    );
    let child = element(
        &mut dom,
        parent,
        ComputedStyle {
            display: Display::Block,
            margin_top: Dimension::Length(2. * f64::from(margin)),
            ..Default::default()
        },
    );
    let outer = if matches!(anchor, Anchor::Ancestor) {
        let outer = element(
            &mut dom,
            child,
            ComputedStyle {
                display: Display::Inline,
                font_family: test_font_family_strings(),
                ..Default::default()
            },
        );
        let x = dom.create_text_ownerless_fixture("X");
        assert!(dom.append_child(outer, x));
        outer
    } else {
        child
    };
    let mut style = relative_style();
    if !matches!(anchor, Anchor::Direct) {
        style.color = CssColor::BLACK;
    }
    let span = element(&mut dom, outer, style);
    if matches!(anchor, Anchor::Own) {
        let x = dom.create_text_ownerless_fixture("X");
        assert!(dom.append_child(span, x));
    }
    let text_parent = if matches!(anchor, Anchor::Direct) {
        span
    } else {
        element(
            &mut dom,
            span,
            ComputedStyle {
                display: Display::Inline,
                font_family: test_font_family_strings(),
                color: CssColor::RED,
                background_color: CssColor::RED,
                ..Default::default()
            },
        )
    };
    let a = dom.create_text_ownerless_fixture("A");
    assert!(dom.append_child(text_parent, a));
    let block = element(
        &mut dom,
        span,
        ComputedStyle {
            display: Display::Block,
            font_family: test_font_family_strings(),
            ..Default::default()
        },
    );
    let b = dom.create_text_ownerless_fixture("B");
    assert!(dom.append_child(block, b));
    let lb = elidex_layout_block::block::layout_block(&mut dom, parent, 800., Point::ZERO, fonts);
    assert!((lb.margin.top - 2. * margin).abs() < 0.01);
    assert!(dom.output::<InlineFlow>(a).is_none());
    if matches!(anchor, Anchor::Direct) && margin > 0. {
        let area = dom.output::<LayoutBox>(span).unwrap().border_box();
        let at = |y| {
            elidex_layout::hit_test(&dom, Point::new(area.center().x, y))
                .map(|hit| hit.target.entity())
        };
        // The lower strip still belongs to the span. A shift up by the
        // collapsed margin would give it the strip above its top instead.
        assert_eq!(at(area.bottom() - 1.), Some(span));
        assert_ne!(at(area.origin.y - 1.), Some(span));
    }
    let dl = build_display_list(&dom, fonts);
    assert!(!dl
        .0
        .iter()
        .any(|item| matches!(item, DisplayItem::SolidRect {color, ..} if *color == CssColor::RED)));
    let direct: Vec<_> =
        dl.0.iter()
            .filter_map(|item| match item {
                DisplayItem::Text { color, glyphs, .. } if *color == CssColor::RED => Some(glyphs),
                _ => None,
            })
            .collect();
    assert_eq!(direct.len(), 1);
    assert_eq!(direct[0].len(), 1);
    direct[0][0].position
}

#[test]
fn positioned_geometry_keeps_legacy_text_at_its_pre_collapse_origin() {
    let fonts = elidex_text::FontDatabase::new();
    check_anchor(&fonts, Anchor::Direct);
}

#[test]
fn positioned_legacy_keeps_ancestor_and_own_origins_without_backgrounds() {
    let fonts = elidex_text::FontDatabase::new();
    check_anchor(&fonts, Anchor::Ancestor);
    check_anchor(&fonts, Anchor::Own);
}

fn check_anchor(fonts: &elidex_text::FontDatabase, anchor: Anchor) {
    let reference = margin_text(fonts, 0., anchor);
    let shifted = margin_text(fonts, 10., anchor);
    // The block shifts by -10, but the positioned legacy run keeps 10 + 20.
    assert!((shifted.x - reference.x).abs() < 0.01);
    assert!(
        (shifted.y - reference.y - 30.).abs() < 0.01,
        "{shifted:?} vs {reference:?}"
    );
}

fn paged_text(fonts: &elidex_text::FontDatabase, origin: Point) -> Point {
    use elidex_layout_block::{
        inline::{layout_inline_context_fragmented, InlineFragConstraint},
        FragmentationType,
    };
    let (mut dom, parent) = setup_block_element(
        ComputedStyle {
            display: Display::Block,
            ..Default::default()
        },
        LayoutBox::default(),
    );
    let span = element(&mut dom, parent, relative_style());
    let text = dom.create_text_ownerless_fixture("aaa bbb ccc ddd");
    assert!(dom.append_child(span, text));
    let mut env = layout_env(fonts);
    let mut frag = InlineFragConstraint {
        available_block: 0.,
        orphans: 1,
        widows: 1,
        progress: None,
        fragmentation_type: FragmentationType::Page,
    };
    dom.begin_layout_pass();
    let mut first = None;
    for generation in [1, 2] {
        env.layout_generation = generation;
        let result = layout_inline_context_fragmented(
            &mut dom,
            &[span],
            1.,
            Some(1.),
            parent,
            None,
            None,
            origin,
            &env,
            Some(&frag),
        );
        let mut dl = crate::display_list::DisplayList::default();
        let mut ctx = PaintContext {
            dom: &dom,
            output: crate::builder::Output {
                sites: None,
                font_db: fonts,
                caret_visible: false,
            },
            dl: &mut dl,
            scroll_offset: elidex_plugin::Vector::<f32>::ZERO,
            counter_state: elidex_style::counter::CounterState::new(),
            paged: true,
            canvas_source: None,
            screen_root: None,
            expected_generation: Some(generation),
            continuation_entities: None,
            columns: super::super::super::columns::PaintColumns::default(),
            open: Vec::new(),
            clipped_groups: Vec::new(),
        };
        crate::builder::walk(
            &mut ctx,
            span,
            0,
            &elidex_plugin::transform_math::Perspective::default(),
            false,
            None,
        );
        let items = text_item_glyphs(&dl);
        if generation == 1 {
            assert_eq!(items.len(), 1);
            first = Some(items[0][0].position);
            frag.progress = Some(result.continuation.unwrap());
            frag.available_block = 1000.;
        } else {
            // The existing layer walk skips the previous generation's box.
            assert!(
                items.is_empty(),
                "the background pass changed page two text"
            );
        }
    }
    first.unwrap()
}

#[test]
fn positioned_geometry_keeps_page_text_commands_and_coordinates() {
    let fonts = elidex_text::FontDatabase::new();
    let reference = paged_text(&fonts, Point::ZERO);
    let shifted = paged_text(&fonts, Point::new(8., 17.));
    assert!((shifted.x - reference.x - 8.).abs() < 0.01);
    assert!((shifted.y - reference.y - 17.).abs() < 0.01);
}

/// Compare the same fixture on either side of the inline-background change.
/// Time layout and display-list construction together, excluding DOM setup.
#[test]
#[ignore = "manual timing comparison across revisions"]
fn background_free_long_text() {
    let fonts = elidex_text::FontDatabase::new();
    let env = layout_env(&fonts);
    for siblings in [0, 1, 64] {
        let (mut dom, parent) = setup_block_element(
            ComputedStyle {
                display: Display::Block,
                font_family: test_font_family_strings(),
                ..Default::default()
            },
            LayoutBox {
                content: Rect::new(0., 0., 640., 8000.),
                ..Default::default()
            },
        );
        let mut children = Vec::new();
        for _ in 0..siblings.max(1) {
            let owner = if siblings == 0 {
                parent
            } else {
                element(
                    &mut dom,
                    parent,
                    ComputedStyle {
                        display: Display::Inline,
                        font_family: test_font_family_strings(),
                        ..Default::default()
                    },
                )
            };
            let text = dom.create_text_ownerless_fixture(
                "a long line of words ".repeat(256 / siblings.max(1)),
            );
            assert!(dom.append_child(owner, text));
            children.push(if siblings == 0 { text } else { owner });
        }
        for sample in 0..8 {
            let start = std::time::Instant::now();
            layout_inline_context(&mut dom, &children, 640., parent, Point::ZERO, &env);
            let dl = build_display_list(&dom, &fonts);
            let elapsed = start.elapsed().as_nanos();
            assert!(text_item_glyphs(&dl).len() > 1);
            if sample > 0 {
                println!("inline-ns {siblings} {elapsed}");
            }
        }

        if siblings == 1 {
            time_misses(&dom, children[0]);
        }
    }
}

fn time_misses(dom: &EcsDom, span: Entity) {
    use std::hint::black_box;
    let area = dom.output::<LayoutBox>(span).unwrap().border_box();
    let outside = Point::new(area.right() + 1., area.center().y);
    assert_ne!(
        elidex_layout::hit_test(dom, outside).map(|hit| hit.target.entity()),
        Some(span)
    );
    // Vary only the miss count to subtract fixture setup from process instruction counts.
    let misses = std::env::var("ELIDEX_INLINE_MISSES")
        .map_or(10_000, |count| count.parse::<usize>().unwrap());
    for sample in 0..8 {
        let start = std::time::Instant::now();
        for _ in 0..misses {
            let _ = black_box(elidex_layout::hit_test(dom, black_box(outside)));
        }
        let elapsed = start.elapsed().as_nanos();
        if sample > 0 {
            println!("inline-ns miss {elapsed}");
        }
    }
}
