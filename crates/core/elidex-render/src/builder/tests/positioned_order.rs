//! CSS 2 Appendix E and CSS Display 3 §3. Co-locate the boxes so a hit
//! at their common centre must pick the last painted participant.
use super::{build_display_list, Attributes, Rect};
use crate::display_list::DisplayItem;
use elidex_ecs::{EcsDom, Entity, ShadowRootMode};
use elidex_plugin::{ComputedStyle, CssColor, Display, LayoutBox, Point, Position};

fn add(dom: &mut EcsDom, parent: Entity, tag: &str, display: Display, order: i32) -> Entity {
    let node = dom.create_element_ownerless_fixture(tag, Attributes::default());
    assert!(dom.append_child(parent, node));
    let style = ComputedStyle {
        display,
        order,
        ..Default::default()
    };
    dom.world_mut().insert_one(node, style).unwrap();
    if display != Display::Contents {
        dom.world_mut()
            .insert_one(
                node,
                LayoutBox {
                    content: Rect::new(0., 0., 40., 40.),
                    ..Default::default()
                },
            )
            .unwrap();
    }
    node
}

fn context(display: Display) -> (EcsDom, Entity) {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let root = add(&mut dom, doc, "div", display, 0);
    {
        let mut style = dom.world().get::<&mut ComputedStyle>(root).unwrap();
        style.position = Position::Relative;
        style.z_index = Some(0);
    }
    (dom, root)
}

fn item(dom: &mut EcsDom, parent: Entity, order: i32, z: Option<i32>, color: CssColor) -> Entity {
    let node = add(dom, parent, "div", Display::Block, order);
    let mut style = dom.world().get::<&mut ComputedStyle>(node).unwrap();
    style.position = Position::Relative;
    style.z_index = z;
    style.background_color = color;
    node
}

fn check(mut dom: EcsDom, order: &[Entity]) {
    dom.prepare_slot_projections();
    let list = build_display_list(&dom, &elidex_text::FontDatabase::new());
    let actual: Vec<_> = list
        .iter()
        .filter_map(|item| match item {
            DisplayItem::SolidRect { color, .. } => Some(*color),
            _ => None,
        })
        .collect();
    let expected: Vec<_> = order
        .iter()
        .map(|&n| {
            dom.world()
                .get::<&ComputedStyle>(n)
                .unwrap()
                .background_color
        })
        .collect();
    let hit = elidex_layout::hit_test(&dom, Point::new(20., 20.)).map(|r| r.target.entity());
    assert_eq!((actual, hit), (expected, order.last().copied()));
}

#[test]
fn positioned_items_follow_order() {
    for display in [Display::Flex, Display::Grid] {
        for (first, second) in [
            (None, None),
            (Some(0), None),
            (Some(-1), Some(-1)),
            (Some(1), Some(1)),
        ] {
            let (mut dom, root) = context(display);
            let red = item(&mut dom, root, 1, first, CssColor::RED);
            let blue = item(&mut dom, root, -1, second, CssColor::BLUE);
            check(dom, &[blue, red]);
        }
    }
}

#[test]
fn absolute_between_items_has_zero_order() {
    for order in [-8, 8] {
        let (mut dom, root) = context(Display::Flex);
        let a = item(&mut dom, root, 1, None, CssColor::RED);
        let b = item(&mut dom, root, order, None, CssColor::GREEN);
        dom.world().get::<&mut ComputedStyle>(b).unwrap().position = Position::Absolute;
        let c = item(&mut dom, root, -1, None, CssColor::BLUE);
        check(dom, &[c, b, a]);
    }
}

#[test]
fn static_item_owns_the_order_of_its_positioned_child() {
    let (mut dom, root) = context(Display::Grid);
    let outer = add(&mut dom, root, "div", Display::Block, 1);
    let a = item(&mut dom, outer, -10, None, CssColor::RED);
    let b = item(&mut dom, root, 0, Some(0), CssColor::BLUE);
    check(dom, &[b, a]);
}

#[test]
fn nested_flex_orders_its_own_items_through_contents() {
    let (mut dom, root) = context(Display::Flex);
    let outer = add(&mut dom, root, "div", Display::Flex, 2);
    let contents = add(&mut dom, outer, "div", Display::Contents, -10);
    let a = item(&mut dom, contents, 1, None, CssColor::RED);
    let b = item(&mut dom, outer, -1, None, CssColor::BLUE);
    let c = item(&mut dom, root, 0, None, CssColor::GREEN);
    check(dom, &[c, b, a]);
}

#[test]
fn projected_items_follow_slot_order_and_ignore_unassigned_light_boxes() {
    let (mut dom, root) = context(Display::Block);
    let host = add(&mut dom, root, "div", Display::Flex, 0);
    let a = item(&mut dom, host, 0, None, CssColor::RED);
    let b = item(&mut dom, host, 0, Some(0), CssColor::BLUE);
    item(&mut dom, host, 0, None, CssColor::GREEN);
    let shadow = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
    for (child, name) in [(b, "second"), (a, "first")] {
        dom.set_attribute(child, "slot", name);
        let slot = add(&mut dom, shadow, "slot", Display::Contents, 0);
        dom.set_attribute(slot, "name", name);
    }
    check(dom, &[b, a]);
}

#[test]
fn absolute_host_before_stays_before_shadow_content() {
    let (mut dom, root) = context(Display::Block);
    let host = add(&mut dom, root, "div", Display::Block, 0);
    let before = item(&mut dom, host, 0, None, CssColor::RED);
    dom.world_mut()
        .insert_one(before, elidex_ecs::PseudoElementMarker::Before)
        .unwrap();
    dom.world()
        .get::<&mut ComputedStyle>(before)
        .unwrap()
        .position = Position::Absolute;
    let shadow = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
    let child = item(&mut dom, shadow, 0, None, CssColor::BLUE);
    check(dom, &[before, child]);
}

#[test]
fn legacy_text_under_contents_uses_the_shadow_block_as_run_parent() {
    let fonts = elidex_text::FontDatabase::from_fixture(include_bytes!(
        "../../../tests/fixtures/digits.ttf"
    ));
    for wrap in [false, true] {
        let (mut dom, root) = context(Display::Block);
        let host = add(&mut dom, root, "div", Display::Block, 0);
        let parent = if wrap {
            add(&mut dom, host, "span", Display::Contents, 0)
        } else {
            host
        };
        let text = dom.create_text_ownerless_fixture("2");
        assert!(dom.append_child(parent, text));
        let shadow = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
        let block = add(&mut dom, shadow, "div", Display::Block, 0);
        dom.world()
            .get::<&mut ComputedStyle>(block)
            .unwrap()
            .font_family = vec!["Elidex Test Digits".into()];
        dom.world()
            .get::<&mut LayoutBox>(block)
            .unwrap()
            .content
            .origin
            .x = 17.;
        add(&mut dom, block, "slot", Display::Contents, 0);
        dom.prepare_slot_projections();
        // Deliberately omit InlineFlow so the legacy geometry lookup must run.
        assert_eq!(
            elidex_layout_block::composed_children_flat(&dom, block),
            [text]
        );
        let list = build_display_list(&dom, &fonts);
        let starts: Vec<_> = list
            .iter()
            .filter_map(|item| match item {
                DisplayItem::Text { glyphs, .. } => Some(glyphs[0].position.x),
                _ => None,
            })
            .collect();
        assert_eq!(starts.len(), 1);
        assert!((starts[0] - 17.).abs() < 0.01, "{starts:?}");
    }
}

#[test]
fn host_before_survives_an_empty_shadow_tree() {
    let (mut dom, root) = context(Display::Block);
    let host = add(&mut dom, root, "div", Display::Block, 0);
    let before = item(&mut dom, host, 0, None, CssColor::RED);
    dom.world_mut()
        .insert_one(before, elidex_ecs::PseudoElementMarker::Before)
        .unwrap();
    dom.world()
        .get::<&mut ComputedStyle>(before)
        .unwrap()
        .position = Position::Absolute;
    dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
    check(dom, &[before]);
}

#[test]
fn contents_position_does_not_trap_paint_or_hits() {
    for position in [
        Position::Static,
        Position::Relative,
        Position::Sticky,
        Position::Absolute,
        Position::Fixed,
    ] {
        let (mut dom, root) = context(Display::Block);
        let block = add(&mut dom, root, "div", Display::Block, 0);
        let wrapper = add(&mut dom, block, "span", Display::Contents, 0);
        dom.world()
            .get::<&mut ComputedStyle>(wrapper)
            .unwrap()
            .position = position;
        let red = item(&mut dom, wrapper, 0, None, CssColor::RED);
        let blue = item(&mut dom, wrapper, 0, None, CssColor::BLUE);
        dom.world().get::<&mut ComputedStyle>(red).unwrap().position = Position::Absolute;
        dom.world()
            .get::<&mut ComputedStyle>(blue)
            .unwrap()
            .position = Position::Fixed;
        let layers = elidex_layout_block::paint_order::collect_sc_participants(
            &dom,
            &[block],
            Some(Display::Block),
        );
        assert_eq!(layers.layer6, [red, blue], "{position:?}");
        check(dom, &[red, blue]);
    }
}

fn contents_position_text(nested: bool, layout: bool) {
    let fonts = elidex_text::FontDatabase::from_fixture(include_bytes!(
        "../../../tests/fixtures/digits.ttf"
    ));
    for position in [
        Position::Static,
        Position::Relative,
        Position::Sticky,
        Position::Absolute,
        Position::Fixed,
    ] {
        let (mut dom, root) = context(Display::Block);
        let parent = if nested {
            add(&mut dom, root, "span", Display::Inline, 0)
        } else {
            root
        };
        let wrapper = add(&mut dom, parent, "span", Display::Contents, 0);
        for node in [root, parent, wrapper] {
            dom.world()
                .get::<&mut ComputedStyle>(node)
                .unwrap()
                .font_family = vec!["Elidex Test Digits".into()];
        }
        {
            let mut style = dom.world().get::<&mut ComputedStyle>(wrapper).unwrap();
            style.position = position;
            style.color = CssColor::RED;
        }
        let text = dom.create_text_ownerless_fixture("2");
        assert!(dom.append_child(wrapper, text));
        dom.prepare_slot_projections();
        if layout {
            elidex_layout::layout_tree(&mut dom, elidex_plugin::Size::new(400., 400.), &fonts);
        }
        let list = build_display_list(&dom, &fonts);
        let colors: Vec<_> = list
            .iter()
            .filter_map(|item| match item {
                DisplayItem::Text { color, .. } => Some(*color),
                _ => None,
            })
            .collect();
        assert_eq!(colors, [CssColor::RED], "{position:?}");
    }
}

#[test]
fn contents_position_nested_text() {
    contents_position_text(true, true);
}

#[test]
fn contents_position_direct_text() {
    contents_position_text(false, true);
}

#[test]
fn contents_position_legacy_text() {
    contents_position_text(false, false);
}

#[test]
fn contents_position_alternating_blocks_and_text_do_not_rescan_siblings() {
    let (mut dom, root) = context(Display::Block);
    let wrapper = add(&mut dom, root, "span", Display::Contents, 0);
    for _ in 0..1000 {
        add(&mut dom, wrapper, "div", Display::Block, 0);
        let text = dom.create_text_ownerless_fixture("2");
        assert!(dom.append_child(wrapper, text));
    }
    let flat = elidex_layout_block::composed_children_flat(&dom, root);
    assert_eq!(flat.len(), 2000);
    let style = dom.world().get::<&ComputedStyle>(root).unwrap();
    let before = dom.slot_work_fixture()[0];
    for &text in flat.iter().skip(1).step_by(2) {
        let source =
            elidex_layout_block::inline::with_text_style(&dom, text, root, &style, |owner, _| {
                owner
            });
        assert_eq!(source, wrapper);
    }
    assert_eq!(dom.slot_work_fixture()[0], before);
}

#[test]
fn contents_position_text_inherits_from_slot_or_innermost_wrapper() {
    let fonts = elidex_text::FontDatabase::from_fixture(include_bytes!(
        "../../../tests/fixtures/digits.ttf"
    ));
    for assigned in [false, true] {
        for nested in [false, true] {
            let (mut dom, root) = context(Display::Block);
            let host = add(&mut dom, root, "div", Display::Block, 0);
            let shadow = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
            let slot = add(&mut dom, shadow, "slot", Display::Contents, 0);
            let mut parent = if assigned { host } else { slot };
            if nested {
                parent = add(&mut dom, parent, "span", Display::Contents, 0);
                parent = add(&mut dom, parent, "span", Display::Contents, 0);
            }
            let source = if nested { parent } else { slot };
            {
                let mut style = dom.world().get::<&mut ComputedStyle>(source).unwrap();
                style.color = CssColor::BLUE;
                style.font_family = vec!["Elidex Test Digits".into()];
            }
            let text = dom.create_text_ownerless_fixture("2");
            assert!(dom.append_child(parent, text));
            dom.prepare_slot_projections();
            elidex_layout::layout_tree(&mut dom, elidex_plugin::Size::new(400., 400.), &fonts);
            let list = build_display_list(&dom, &fonts);
            let colors: Vec<_> = list
                .iter()
                .filter_map(|item| match item {
                    DisplayItem::Text { color, .. } => Some(*color),
                    _ => None,
                })
                .collect();
            assert_eq!(colors, [CssColor::BLUE], "{assigned:?} {nested:?}");
        }
    }
}

#[test]
fn contents_position_first_in_relative_inline_matches_unwrapped_glyphs() {
    let fonts = elidex_text::FontDatabase::from_fixture(include_bytes!(
        "../../../tests/fixtures/digits.ttf"
    ));
    let draw = |position: Option<Position>| {
        let (mut dom, root) = context(Display::Block);
        let span = add(&mut dom, root, "span", Display::Inline, 0);
        dom.world()
            .get::<&mut ComputedStyle>(span)
            .unwrap()
            .position = Position::Relative;
        let first = position.map_or(span, |position| {
            let wrapper = add(&mut dom, span, "span", Display::Contents, 0);
            dom.world()
                .get::<&mut ComputedStyle>(wrapper)
                .unwrap()
                .position = position;
            wrapper
        });
        for node in [root, span, first] {
            dom.world()
                .get::<&mut ComputedStyle>(node)
                .unwrap()
                .font_family = vec!["Elidex Test Digits".into()];
        }
        for (parent, digit) in [(first, "1"), (span, "2")] {
            let text = dom.create_text_ownerless_fixture(digit);
            assert!(dom.append_child(parent, text));
        }
        elidex_layout::layout_tree(&mut dom, elidex_plugin::Size::new(400., 400.), &fonts);
        let list = build_display_list(&dom, &fonts);
        list.iter()
            .filter_map(|item| match item {
                DisplayItem::Text { glyphs, .. } => Some(glyphs),
                _ => None,
            })
            .flatten()
            .map(|g| (g.glyph_id, g.position))
            .collect::<Vec<_>>()
    };
    let expected = draw(None);
    assert_eq!(expected.iter().map(|g| g.0).collect::<Vec<_>>(), [2, 3]);
    assert!(expected[0].1.x < expected[1].1.x);
    for position in [Position::Static, Position::Relative, Position::Absolute] {
        assert_eq!(draw(Some(position)), expected, "{position:?}");
    }
}

#[test]
fn box_parent_of_an_assigned_inline_finds_the_shadow_container() {
    let (mut dom, root) = context(Display::Block);
    let host = add(&mut dom, root, "div", Display::Block, 0);
    let shadow = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
    let block = add(&mut dom, shadow, "div", Display::Block, 0);
    dom.world().get::<&mut LayoutBox>(block).unwrap().content = Rect::new(11., 12., 13., 14.);
    let slot = add(&mut dom, block, "slot", Display::Contents, 0);
    let inline = add(&mut dom, host, "span", Display::Inline, 0);
    dom.world_mut().remove_one::<LayoutBox>(inline).unwrap();
    dom.prepare_slot_projections();
    assert_eq!(dom.flat_tree_parent(inline), Some(slot));
    let nearest = super::super::find_nearest_layout_box(&dom, inline).unwrap();
    assert_eq!(nearest.content, Rect::new(11., 12., 13., 14.));
}
