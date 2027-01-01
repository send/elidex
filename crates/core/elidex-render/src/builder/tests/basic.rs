use super::*;

#[test]
fn positioned_root_fixed_button_paints_and_hits() {
    use elidex_plugin::{ComputedStyle, CssColor, Dimension, Display, Point, Position, Size};
    let mut dom = elidex_ecs::EcsDom::new();
    let mut parent = dom.create_document_root();
    for tag in ["html", "body", "form", "button"] {
        let child = dom.create_element_ownerless_fixture(tag, Attributes::default());
        assert!(dom.append_child(parent, child));
        let mut style = ComputedStyle {
            display: Display::Block,
            ..Default::default()
        };
        if tag == "button" {
            style.position = Position::Fixed;
            style.left = Dimension::Length(0.);
            style.top = Dimension::Length(0.);
            style.width = Dimension::Length(160.);
            style.height = Dimension::Length(80.);
            style.background_color = CssColor::RED;
        }
        dom.world_mut().insert_one(child, style).unwrap();
        parent = child;
    }
    let fonts = elidex_text::FontDatabase::new();
    elidex_layout::layout_tree(&mut dom, Size::new(1024., 768.), &fonts);
    let list = build_display_list(&dom, &fonts);
    let red: Vec<_> = list
        .iter()
        .filter_map(|item| match item {
            crate::display_list::DisplayItem::SolidRect { rect, color }
                if *color == CssColor::RED =>
            {
                Some(*rect)
            }
            _ => None,
        })
        .collect();
    assert_eq!(red, [Rect::new(0., 0., 160., 80.)]);
    assert_eq!(
        elidex_layout::hit_test(&dom, Point::new(40., 30.)).map(|r| r.target.entity()),
        Some(parent)
    );

    let form = dom.get_parent(parent).unwrap();
    let body = dom.get_parent(form).unwrap();
    for _ in 0..2 {
        let block = dom.create_element_ownerless_fixture("div", Attributes::default());
        assert!(dom.append_child(body, block));
        dom.world_mut()
            .insert_one(
                block,
                ComputedStyle {
                    display: Display::Block,
                    height: Dimension::Length(100.),
                    overflow_y: elidex_plugin::Overflow::Hidden,
                    ..Default::default()
                },
            )
            .unwrap();
    }
    let pages = elidex_style::page::fixture(300., 200., 50., "");
    let printed = crate::build_paged_display_lists_interleaved(&mut dom, &fonts, &pages);
    assert!(printed.pages.len() >= 2);
    for page in &printed.pages {
        assert!(page.iter().any(|item| matches!(item,
            crate::display_list::DisplayItem::SolidRect { rect, color }
            if *color == CssColor::RED && *rect == Rect::new(50.,50.,160.,80.))));
    }
}

#[test]
fn empty_dom_empty_display_list() {
    let dom = elidex_ecs::EcsDom::new();
    let font_db = elidex_text::FontDatabase::new();
    let dl = build_display_list(&dom, &font_db);
    assert!(dl.0.is_empty());
}

#[test]
fn background_color_emits_solid_rect() {
    let (dom, _) = setup_block_element(
        elidex_plugin::ComputedStyle {
            display: elidex_plugin::Display::Block,
            background_color: elidex_plugin::CssColor::RED,
            ..Default::default()
        },
        elidex_plugin::LayoutBox {
            content: Rect::new(10.0, 10.0, 100.0, 50.0),
            ..Default::default()
        },
    );
    let font_db = elidex_text::FontDatabase::new();
    let dl = build_display_list(&dom, &font_db);
    assert_eq!(viewport_items(&dl).len(), 1);
    let crate::display_list::DisplayItem::SolidRect { rect, color } = &viewport_items(&dl)[0]
    else {
        panic!("expected SolidRect");
    };
    assert_eq!(*color, elidex_plugin::CssColor::RED);
    assert!((rect.size.width - 100.0).abs() < f32::EPSILON);
}

#[test]
fn transparent_background_no_item() {
    let (dom, _) = setup_block_element(
        elidex_plugin::ComputedStyle {
            display: elidex_plugin::Display::Block,
            background_color: elidex_plugin::CssColor::TRANSPARENT,
            ..Default::default()
        },
        elidex_plugin::LayoutBox {
            content: Rect::new(0.0, 0.0, 100.0, 50.0),
            ..Default::default()
        },
    );
    let font_db = elidex_text::FontDatabase::new();
    let dl = build_display_list(&dom, &font_db);
    assert!(viewport_items(&dl).is_empty());
}

#[test]
#[allow(unused_must_use)]
fn text_node_emits_text_item() {
    let (mut dom, div) = setup_block_element(
        elidex_plugin::ComputedStyle {
            display: elidex_plugin::Display::Block,
            font_family: test_font_family_strings(),
            ..Default::default()
        },
        elidex_plugin::LayoutBox {
            content: Rect::new(0.0, 0.0, 800.0, 20.0),
            ..Default::default()
        },
    );
    let text = dom.create_text_ownerless_fixture("Hello");
    dom.append_child(div, text);

    let font_db = elidex_text::FontDatabase::new();

    let dl = build_display_list(&dom, &font_db);
    let text_items: Vec<_> =
        dl.0.iter()
            .filter(|i| matches!(i, crate::display_list::DisplayItem::Text { .. }))
            .collect();
    assert_eq!(text_items.len(), 1);
    let crate::display_list::DisplayItem::Text {
        glyphs, font_size, ..
    } = &text_items[0]
    else {
        unreachable!();
    };
    assert_eq!(glyphs.len(), 5); // "Hello" = 5 glyphs
    assert!((*font_size - 16.0).abs() < f32::EPSILON);
}

#[test]
#[allow(unused_must_use)]
fn nested_elements_painter_order() {
    let mut dom = elidex_ecs::EcsDom::new();
    let root = dom.create_document_root();
    let outer = dom.create_element_ownerless_fixture("div", Attributes::default());
    let inner = dom.create_element_ownerless_fixture("div", Attributes::default());
    dom.append_child(root, outer);
    dom.append_child(outer, inner);

    dom.world_mut().insert_one(
        outer,
        elidex_plugin::ComputedStyle {
            display: elidex_plugin::Display::Block,
            background_color: elidex_plugin::CssColor::RED,
            ..Default::default()
        },
    );
    dom.world_mut().insert_one(
        outer,
        elidex_plugin::LayoutBox {
            content: Rect::new(0.0, 0.0, 200.0, 100.0),
            ..Default::default()
        },
    );

    dom.world_mut().insert_one(
        inner,
        elidex_plugin::ComputedStyle {
            display: elidex_plugin::Display::Block,
            background_color: elidex_plugin::CssColor::BLUE,
            ..Default::default()
        },
    );
    dom.world_mut().insert_one(
        inner,
        elidex_plugin::LayoutBox {
            content: Rect::new(10.0, 10.0, 180.0, 80.0),
            ..Default::default()
        },
    );

    let font_db = elidex_text::FontDatabase::new();
    let dl = build_display_list(&dom, &font_db);

    // Painter's order: outer first, inner second.
    assert_eq!(viewport_items(&dl).len(), 2);
    match (&viewport_items(&dl)[0], &viewport_items(&dl)[1]) {
        (
            crate::display_list::DisplayItem::SolidRect {
                color: c1,
                rect: r1,
            },
            crate::display_list::DisplayItem::SolidRect {
                color: c2,
                rect: r2,
            },
        ) => {
            assert_eq!(*c1, elidex_plugin::CssColor::RED);
            assert_eq!(*c2, elidex_plugin::CssColor::BLUE);
            assert!((r1.size.width - 200.0).abs() < f32::EPSILON);
            assert!((r2.size.width - 180.0).abs() < f32::EPSILON);
        }
        _ => panic!("expected two SolidRects"),
    }
}

#[test]
#[allow(unused_must_use)]
fn display_none_skipped() {
    let mut dom = elidex_ecs::EcsDom::new();
    let root = dom.create_document_root();
    let visible = dom.create_element_ownerless_fixture("div", Attributes::default());
    let hidden = dom.create_element_ownerless_fixture("div", Attributes::default());
    dom.append_child(root, visible);
    dom.append_child(root, hidden);

    dom.world_mut().insert_one(
        visible,
        elidex_plugin::ComputedStyle {
            display: elidex_plugin::Display::Block,
            background_color: elidex_plugin::CssColor::RED,
            ..Default::default()
        },
    );
    dom.world_mut().insert_one(
        visible,
        elidex_plugin::LayoutBox {
            content: Rect::new(0.0, 0.0, 100.0, 50.0),
            ..Default::default()
        },
    );

    dom.world_mut().insert_one(
        hidden,
        elidex_plugin::ComputedStyle {
            display: elidex_plugin::Display::None,
            background_color: elidex_plugin::CssColor::BLUE,
            ..Default::default()
        },
    );
    dom.world_mut().insert_one(
        hidden,
        elidex_plugin::LayoutBox {
            content: Rect::new(0.0, 50.0, 100.0, 50.0),
            ..Default::default()
        },
    );

    let font_db = elidex_text::FontDatabase::new();
    let dl = build_display_list(&dom, &font_db);
    assert_eq!(viewport_items(&dl).len(), 1);
    let crate::display_list::DisplayItem::SolidRect { color, .. } = &viewport_items(&dl)[0] else {
        panic!("expected SolidRect");
    };
    assert_eq!(*color, elidex_plugin::CssColor::RED);
}

#[test]
fn background_uses_border_box() {
    let (dom, _) = setup_block_element(
        elidex_plugin::ComputedStyle {
            display: elidex_plugin::Display::Block,
            background_color: elidex_plugin::CssColor::GREEN,
            ..Default::default()
        },
        elidex_plugin::LayoutBox {
            content: Rect::new(20.0, 20.0, 100.0, 50.0),
            padding: EdgeSizes {
                top: 5.0,
                right: 5.0,
                bottom: 5.0,
                left: 5.0,
            },
            border: EdgeSizes {
                top: 2.0,
                right: 2.0,
                bottom: 2.0,
                left: 2.0,
            },
            ..Default::default()
        },
    );
    let font_db = elidex_text::FontDatabase::new();
    let dl = build_display_list(&dom, &font_db);
    assert_eq!(viewport_items(&dl).len(), 1);
    let crate::display_list::DisplayItem::SolidRect { rect, .. } = &viewport_items(&dl)[0] else {
        panic!("expected SolidRect");
    };
    // border box: x = 20 - 5 - 2 = 13, width = 100 + 10 + 4 = 114
    assert!((rect.origin.x - 13.0).abs() < f32::EPSILON);
    assert!((rect.origin.y - 13.0).abs() < f32::EPSILON);
    assert!((rect.size.width - 114.0).abs() < f32::EPSILON);
    assert!((rect.size.height - 64.0).abs() < f32::EPSILON);
}

#[test]
#[allow(unused_must_use)]
fn whitespace_only_text_node_skipped() {
    let (mut dom, div) = setup_block_element(
        elidex_plugin::ComputedStyle {
            display: elidex_plugin::Display::Block,
            ..Default::default()
        },
        elidex_plugin::LayoutBox {
            content: Rect::new(0.0, 0.0, 800.0, 20.0),
            ..Default::default()
        },
    );
    let ws = dom.create_text_ownerless_fixture("   \n   ");
    dom.append_child(div, ws);

    let font_db = elidex_text::FontDatabase::new();
    let dl = build_display_list(&dom, &font_db);
    // Whitespace-only text should produce no display items.
    assert!(viewport_items(&dl).is_empty());
}

/// Each block slot remains a separate node in the composed walk. Only assigned
/// children have a background, and their disjoint boxes identify paint order.
fn sibling_block_slots(
    n: u16,
    wrapper_depth: usize,
) -> (elidex_ecs::EcsDom, Vec<elidex_ecs::Entity>) {
    use elidex_plugin::{ComputedStyle, CssColor, Display, LayoutBox};

    let block = ComputedStyle {
        display: Display::Block,
        ..Default::default()
    };
    let (mut dom, host) = setup_block_element(block.clone(), LayoutBox::default());
    let root = dom
        .attach_shadow(host, elidex_ecs::ShadowRootMode::Open)
        .unwrap();
    let mut members = Vec::new();
    for i in 0..n {
        let name = i.to_string();
        let slot = dom.create_element_ownerless_fixture("slot", Attributes::default());
        let child = dom.create_element_ownerless_fixture("span", Attributes::default());
        dom.set_attribute(slot, "name", &name);
        dom.set_attribute(child, "slot", &name);
        let mut owner = root;
        for _ in 0..wrapper_depth {
            let wrapper = dom.create_element_ownerless_fixture("div", Attributes::default());
            assert!(dom.append_child(owner, wrapper));
            dom.world_mut()
                .insert_one(
                    wrapper,
                    ComputedStyle {
                        display: Display::Contents,
                        ..block.clone()
                    },
                )
                .unwrap();
            owner = wrapper;
        }
        assert!(dom.append_child(owner, slot));
        assert!(dom.append_child(host, child));
        let bounds = LayoutBox {
            content: Rect::new(f32::from(i) * 10.0, 0.0, 10.0, 10.0),
            ..Default::default()
        };
        let slot_style = if wrapper_depth == 0 {
            block.clone()
        } else {
            ComputedStyle {
                display: Display::Contents,
                ..block.clone()
            }
        };
        dom.world_mut()
            .insert(slot, (slot_style, bounds.clone()))
            .unwrap();
        dom.world_mut()
            .insert(
                child,
                (
                    ComputedStyle {
                        background_color: CssColor::RED,
                        ..block.clone()
                    },
                    bounds,
                ),
            )
            .unwrap();
        members.push(child);
    }
    dom.prepare_slot_projections();
    (dom, members)
}

#[test]
fn hit_test_sibling_block_slots_uses_linear_projection_work() {
    for n in [16, 32] {
        let (dom, members) = sibling_block_slots(n, 0);
        let before = dom.slot_work_fixture();
        let readers = dom.slot_reader_work_fixture();
        let builds = dom.slot_projection_work_fixture()[0];
        let hit = elidex_layout::hit_test(
            &dom,
            elidex_plugin::Point::new(f32::from(n) * 10.0 - 5.0, 5.0),
        );
        let after = dom.slot_work_fixture();
        assert_eq!(
            hit.map(|result| result.target.entity()),
            members.last().copied()
        );
        assert_eq!(after[1], before[1]);
        assert_eq!(dom.slot_reader_work_fixture(), readers);
        assert_eq!(dom.slot_projection_work_fixture()[0], builds);
        assert_eq!(after[2], before[2]);
    }
}

#[test]
fn paint_sibling_block_slots_uses_linear_projection_work() {
    let fonts = elidex_text::FontDatabase::new();
    for n in [16, 32] {
        let (dom, _) = sibling_block_slots(n, 0);
        let before = dom.slot_work_fixture();
        let readers = dom.slot_reader_work_fixture();
        let builds = dom.slot_projection_work_fixture()[0];
        let list = build_display_list(&dom, &fonts);
        let after = dom.slot_work_fixture();
        let rects: Vec<_> = list
            .0
            .iter()
            .filter_map(|item| match item {
                crate::display_list::DisplayItem::SolidRect { rect, color }
                    if *color == elidex_plugin::CssColor::RED =>
                {
                    Some(*rect)
                }
                _ => None,
            })
            .collect();
        let expected: Vec<_> = (0..n)
            .map(|i| Rect::new(f32::from(i) * 10.0, 0.0, 10.0, 10.0))
            .collect();
        assert_eq!(rects, expected);
        assert_eq!(after[1], before[1]);
        assert_eq!(dom.slot_reader_work_fixture(), readers);
        assert_eq!(dom.slot_projection_work_fixture()[0], builds);
        assert_eq!(after[2], before[2]);
    }
}

#[test]
fn formatter_hit_and_paint_share_a_phase_after_geometry_changes() {
    use elidex_plugin::{CssColor, LayoutBox, Point};
    let fonts = elidex_text::FontDatabase::new();
    for (n, depth) in [(16, 1), (32, 1), (16, 2), (32, 2)] {
        let (dom, members) = sibling_block_slots(n, depth);
        let (mut oracle, expected) = sibling_block_slots(n, depth);
        for offset in [0., 5.] {
            for (tree, nodes) in [(&dom, &members), (&oracle, &expected)] {
                for &node in nodes {
                    tree.world()
                        .get::<&mut LayoutBox>(node)
                        .unwrap()
                        .content
                        .origin
                        .y = offset;
                }
            }
            let observe = |tree: &elidex_ecs::EcsDom, nodes: &[elidex_ecs::Entity]| {
                let ordered = nodes
                    .iter()
                    .flat_map(|&node| {
                        let slot = tree.current_assigned_slot(node, false).unwrap();
                        elidex_layout_block::composed_children_flat(
                            tree,
                            tree.get_parent(slot).unwrap(),
                        )
                    })
                    .collect::<Vec<_>>();
                let hit =
                    elidex_layout::hit_test(tree, Point::new(f32::from(n) * 10. - 5., offset + 1.))
                        .unwrap()
                        .target
                        .entity();
                let rects = build_display_list(tree, &fonts)
                    .0
                    .into_iter()
                    .filter_map(|item| match item {
                        crate::DisplayItem::SolidRect { rect, color } if color == CssColor::RED => {
                            Some(rect)
                        }
                        _ => None,
                    })
                    .collect::<Vec<_>>();
                (ordered, hit, rects)
            };
            let host = oracle.get_parent(expected[0]).unwrap();
            oracle.rev_version(host);
            let reference = observe(&oracle, &expected);
            let before = dom.slot_work_fixture();
            let builds = dom.slot_projection_work_fixture()[0];
            let readers = dom.slot_reader_work_fixture();
            let result = observe(&dom, &members);
            let after = dom.slot_work_fixture();
            assert_eq!(result, reference);
            assert_eq!(result.0, members);
            assert_eq!(result.1, *members.last().unwrap());
            assert_eq!(result.2.len(), usize::from(n));
            assert!(result.2.iter().all(|r| r.origin.y == offset));
            assert!(after[0] - before[0] <= 32 * usize::from(n) * depth);
            assert_eq!(after[1..], before[1..]);
            assert_eq!(dom.slot_projection_work_fixture()[0], builds);
            assert_eq!(dom.slot_reader_work_fixture(), readers);
        }
    }
}

#[test]
fn forwarded_slot_pseudos_paint_once_around_leaf_content() {
    use elidex_ecs::{EcsDom, Entity, ShadowRootMode};
    fn element(dom: &mut EcsDom, parent: Entity, tag: &str) -> Entity {
        let node = dom.create_element_ownerless_fixture(tag, Attributes::default());
        assert!(dom.append_child(parent, node));
        node
    }
    let mut dom = EcsDom::new();
    let document = dom.create_document_root();
    let html = element(&mut dom, document, "html");
    let body = element(&mut dom, html, "body");
    assert!(
        dom.set_attribute(body, "style", "font-family: 'Elidex Test Digits'")
            .did_set
    );
    let a = element(&mut dom, body, "section");
    let leaf = element(&mut dom, a, "li");
    let text = dom.create_text_ownerless_fixture("2");
    assert!(dom.append_child(leaf, text));
    let a_root = dom.attach_shadow(a, ShadowRootMode::Open).unwrap();
    let b = element(&mut dom, a_root, "section");
    element(&mut dom, b, "slot");
    let b_root = dom.attach_shadow(b, ShadowRootMode::Open).unwrap();
    let far = element(&mut dom, b_root, "slot");
    assert!(dom.set_attribute(far, "id", "far").did_set);
    let style = element(&mut dom, b_root, "style");
    let css = dom.create_text_ownerless_fixture(
        "#far::slotted(li){display:block} #far::slotted(li:not(.skip))::before{content:'1'} #far::slotted(li:not(.skip))::after{content:'3'}"
    );
    assert!(dom.append_child(style, css));
    let fonts = elidex_text::FontDatabase::from_fixture(include_bytes!(
        "../../../tests/fixtures/digits.ttf"
    ));
    let viewport = elidex_plugin::Size::new(320.0, 200.0);
    for (class, keep_id) in [
        ("", true),
        ("", true),
        ("skip", true),
        ("skip", true),
        ("", false),
    ] {
        dom.set_attribute(leaf, "class", class);
        if !keep_id {
            dom.remove_attribute(far, "id");
        }
        elidex_style::resolve_styles(&mut dom, &[], viewport);
        elidex_layout::layout_tree(&mut dom, viewport, &fonts);
        let list = build_display_list(&dom, &fonts);
        let ids: Vec<_> = list
            .iter()
            .filter_map(|item| match item {
                crate::display_list::DisplayItem::Text { glyphs, .. } => Some(glyphs),
                _ => None,
            })
            .flatten()
            .map(|glyph| glyph.glyph_id)
            .collect();
        // digits.ttf has .notdef at index 0 and digit0..digit9 at 1..10.
        if keep_id && class.is_empty() {
            assert_eq!(ids, [2, 3, 4]);
        } else {
            assert_eq!(ids, [3]);
        }
    }
}

#[test]
fn following_box_is_painted() {
    use elidex_plugin::{ComputedStyle, CssColor, Display, LayoutBox};
    const CHILD: &str = "ELIDEX_BOX_TEST_CHILD";
    if std::env::var_os(CHILD).is_none() {
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["following_box_is_painted", "--nocapture"])
            .env(CHILD, "1")
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        assert!(String::from_utf8_lossy(&output.stdout).contains("box checks complete"));
        return;
    }
    std::thread::Builder::new()
        .stack_size(2 * 1024 * 1024)
        .spawn(|| {
            let mut dom = elidex_ecs::EcsDom::new();
            let document = dom.create_document_root();
            let mut add = |parent, background_color| {
                let node = dom.create_element_ownerless_fixture("div", Attributes::default());
                assert!(dom.append_child(parent, node));
                let style = ComputedStyle { display: Display::Block, background_color, ..Default::default() };
                let layout = LayoutBox { content: Rect::new(0., 0., 20., 20.), ..Default::default() };
                dom.world_mut().insert(node, (style, layout)).unwrap();
                node
            };
            let root = add(document, CssColor::WHITE);
            let mut parent = root;
            for _ in 0..2000 {
                parent = add(parent, CssColor::WHITE);
            }
            add(parent, CssColor::BLUE);
            add(root, CssColor::RED);
            let fonts = elidex_text::FontDatabase::new();
            let stops = elidex_layout_block::limit::Stops::now();
            let list = build_display_list(&dom, &fonts);
            assert!(stops.short_of_space());
            let painted = |wanted| list.iter().any(|item| matches!(item, crate::display_list::DisplayItem::SolidRect { color, .. } if *color == wanted));
            assert!(!painted(CssColor::BLUE));
            assert!(painted(CssColor::RED));
        })
        .unwrap()
        .join()
        .unwrap();
    println!("box checks complete");
}
