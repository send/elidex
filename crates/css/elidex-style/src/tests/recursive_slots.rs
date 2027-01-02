use super::*;

fn append_element(dom: &mut EcsDom, parent: Entity, tag: &str) -> Entity {
    let node = dom.create_element_ownerless_fixture(tag, Attributes::default());
    assert!(dom.append_child(parent, node));
    node
}

fn style_visits(dom: &mut EcsDom, subject: Entity) -> usize {
    let _off = style_path::off();
    let visits = std::cell::Cell::new(0);
    resolve_styles_with_compat(
        dom,
        &StyleInputs {
            author_stylesheets: &[],
            extra_ua_sheets: &[],
            hint_generator: &|node, _| {
                if node == subject {
                    visits.set(visits.get() + 1);
                }
                vec![]
            },
            viewport: Size::new(800.0, 600.0),
            media: elidex_css::media::MediaEnvironment::for_viewport(
                Size::new(800.0, 600.0),
                elidex_css::media::Medium::Screen,
            ),
            base: None,
        },
    );
    visits.get()
}

#[test]
fn forwarded_leaf_keeps_origin_contexts_and_direct_inheritance() {
    let _trace = entered_children::Recording::start();
    for (combinator, important, expected_color) in [
        (">", "", CssColor::RED),
        (">", "!important", CssColor::BLUE),
        (" ", "", CssColor::RED),
        (" ", "!important", CssColor::BLUE),
    ] {
        let (mut dom, _, _, body) = build_simple_dom();
        let a = append_element(&mut dom, body, "section");
        let leaf = append_element(&mut dom, a, "li");
        let a_root = setup_shadow_with_style(
            &mut dom,
            a,
            &format!("#near::slotted(li) {{ color:red {important} }} #near {{font-size:31px}}"),
        );
        let b = append_element(&mut dom, a_root, "section");
        let near = append_element(&mut dom, b, "slot");
        dom.set_attribute(near, "id", "near");
        let b_root = setup_shadow_with_style(
            &mut dom,
            b,
            &format!(
                ".wrapper{combinator}#far::slotted(li) {{color:blue {important}; background-color:red}}
             #far::slotted(li)::before {{content:'forwarded';color:blue}}
             #far::slotted(slot) {{display:block}}"
            ),
        );
        let wrapper = append_element(&mut dom, b_root, "ol");
        dom.set_attribute(wrapper, "class", "wrapper");
        let far = append_element(&mut dom, wrapper, "slot");
        dom.set_attribute(far, "id", "far");
        for _ in 0..2 {
            assert_eq!(style_visits(&mut dom, leaf), 1);
            assert_eq!(dom.assigned_nodes(far, true), [leaf]);
            assert_eq!(dom.flat_tree_parent(leaf), Some(near));
            let style = get_style(&dom, leaf);
            assert_eq!(style.background_color, CssColor::RED);
            assert_eq!(style.color, expected_color);
            assert_eq!(style.font_size, 31.0);
            assert_eq!(get_style(&dom, near).display, Display::Contents);
            let generated = dom.checked_physical_children(leaf).0;
            assert_eq!(generated.len(), 1);
            assert_eq!(get_style(&dom, generated[0]).color, CssColor::BLUE);
        }
        dom.remove_attribute(wrapper, "class");
        dom.set_attribute(a, "class", "wrapper");
        resolve_styles(&mut dom, &[], Size::new(800.0, 600.0));
        assert_eq!(get_style(&dom, leaf).color, CssColor::RED);
        assert_ne!(get_style(&dom, leaf).background_color, CssColor::RED);
        // SF: forward near's fallback to the far sheet. Restoring Y
        // suppresses the fallback before the following style pass.
        dom.set_attribute(wrapper, "class", "wrapper");
        let z = append_element(&mut dom, near, "li");
        assert!(dom.remove_child(a, leaf));
        assert_eq!(style_visits(&mut dom, z), 1);
        assert_eq!(dom.flat_tree_parent(z), Some(near));
        assert_eq!(get_style(&dom, z).font_size, 31.0);
        assert_eq!(get_style(&dom, z).color, expected_color);
        assert_eq!(dom.assigned_nodes(far, true), [z]);
        assert_eq!(get_style(&dom, z).background_color, CssColor::RED);
        assert!(dom.append_child(a, leaf));
        assert_eq!(dom.assigned_nodes(far, true), [leaf]);
        assert_eq!(style_visits(&mut dom, z), 0);
        assert_eq!(dom.flat_tree_parent(z), None);
    }
}

#[test]
fn fallback_alias_ends_at_document_slot() {
    let _trace = entered_children::Recording::start();
    let (mut dom, _, _, body) = build_simple_dom();
    let host = append_element(&mut dom, body, "section");
    let root = setup_shadow_with_style(
        &mut dom,
        host,
        "#outer::slotted(li){display:none} #outer::slotted(slot){display:block}",
    );
    let outer = append_element(&mut dom, root, "slot");
    dom.set_attribute(outer, "id", "outer");
    let inner = append_element(&mut dom, outer, "slot");
    let t = dom.create_text_ownerless_fixture("first");
    assert!(dom.append_child(inner, t));
    let f = append_element(&mut dom, inner, "li");
    resolve_styles(&mut dom, &[], Size::new(800.0, 600.0));
    assert_eq!(dom.assigned_nodes(outer, true), [t, f]);
    assert_eq!(get_style(&dom, f).display, Display::None);
    assert!(dom.append_child(host, inner));
    let document_sheet = parse_stylesheet(
        "slot::slotted(li){display:none} li {color:blue}",
        Origin::Author,
    );
    for _ in 0..2 {
        resolve_styles(&mut dom, &[&document_sheet], Size::new(800.0, 600.0));
        assert_eq!(dom.assigned_nodes(outer, true), [inner]);
        for flatten in [false, true] {
            assert!(dom.assigned_nodes(inner, flatten).is_empty());
        }
        assert_eq!(dom.flat_tree_parent(f), Some(inner));
        assert_eq!(get_style(&dom, inner).display, Display::Block);
        assert_eq!(get_style(&dom, f).color, CssColor::BLUE);
        assert_eq!(get_style(&dom, f).display, Display::ListItem);
    }
}

#[test]
fn fallback_origins_in_one_sheet_share_cascade_source_order() {
    for outer_rule in [
        "#a::slotted(li){color:red}",
        "slot::slotted(#leaf){color:red}",
    ] {
        for peer in ["#b::slotted(li){color:blue}", "slot > li#leaf{color:blue}"] {
            // Both slotted rules have (1,0,2). The equally specific ordinary
            // selector below matches the fallback child in its physical tree.
            for (css, expected) in [
                (format!("{outer_rule}{peer}"), CssColor::BLUE),
                (format!("{peer}{outer_rule}"), CssColor::RED),
            ] {
                let (mut dom, _, _, body) = build_simple_dom();
                let host = append_element(&mut dom, body, "section");
                let root =
                    setup_shadow_with_style(&mut dom, host, &format!("aside{{color:green}}{css}"));
                let a = append_element(&mut dom, root, "slot");
                dom.set_attribute(a, "id", "a");
                let b = append_element(&mut dom, a, "slot");
                dom.set_attribute(b, "id", "b");
                let leaf = append_element(&mut dom, b, "li");
                dom.set_attribute(leaf, "id", "leaf");
                resolve_styles(&mut dom, &[], Size::new(800.0, 600.0));
                assert_eq!(get_style(&dom, leaf).color, expected, "{css}");
            }
        }
    }
}

fn assert_competing_display_rules(
    dom: &mut EcsDom,
    leaf: Entity,
    (a, near): (Entity, Entity),
    (b, far): (Entity, Entity),
) {
    use crate::cascade::{collect_and_cascade, ElementSheets, ShadowCascade, SlotRuleScope};
    let mut total_css = 0;
    let outer_sheet = crate::walk::host_stylesheet(
        dom,
        a,
        &mut total_css,
        &elidex_css::media::MediaEnvironment::default(),
    )
    .unwrap();
    let inner_sheet = crate::walk::host_stylesheet(
        dom,
        b,
        &mut total_css,
        &elidex_css::media::MediaEnvironment::default(),
    )
    .unwrap();
    for reverse in [false, true] {
        let mut scopes = [(near, a, 1, &outer_sheet), (far, b, 2, &inner_sheet)];
        if reverse {
            scopes.reverse();
        }
        let [(slot, host, depth, sheet), next] = scopes;
        let previous = SlotRuleScope {
            slot,
            host,
            depth,
            sheets: sheet,
        };
        let (slot, host, depth, sheet) = next;
        let current = SlotRuleScope {
            slot,
            host,
            depth,
            sheets: sheet,
        };
        let slots = [current, previous];
        let entries = collect_and_cascade(
            leaf,
            dom,
            ElementSheets::document(&[]),
            &[],
            &[],
            &ShadowCascade {
                slots: &slots,
                host: None,
            },
            &MediaEnvironment::default(),
        );
        let display: Vec<_> = entries
            .iter()
            .filter(|e| e.declaration.property == "display")
            .map(|e| &e.declaration.value)
            .collect();
        assert_eq!(display.len(), 2);
        for key in ["list-item", "none"] {
            assert!(display.contains(&&CssValue::Keyword(key.into())));
        }
        let result = crate::resolve::resolve_candidates(&entries, &ComputedStyle::default());
        assert_eq!(
            result.ordinary()["display"],
            &CssValue::Keyword("none".into())
        );
    }
}

#[test]
fn nested_slot_display_matches_umbrella_cells() {
    let _trace = entered_children::Recording::start();
    for (a_css, b_css, fallback, competing, expected) in [
        (
            "",
            "::slotted(li){display:none}",
            false,
            false,
            Display::None,
        ),
        (
            "",
            "::slotted(li){display:none}",
            true,
            false,
            Display::None,
        ),
        (
            "::slotted(li){display:none}",
            "::slotted(li){display:list-item}",
            false,
            true,
            Display::None,
        ),
        (
            "::slotted(li){display:list-item !important}",
            "::slotted(li){display:none !important}",
            false,
            true,
            Display::None,
        ),
    ] {
        let (mut dom, _, _, body) = build_simple_dom();
        let a = append_element(&mut dom, body, "section");
        let a_root = setup_shadow_with_style(&mut dom, a, a_css);
        let b = append_element(&mut dom, a_root, "section");
        let near = append_element(&mut dom, b, "slot");
        let css =
            format!("{b_css} ::slotted(slot){{display:block;counter-increment:list-item -1}}");
        let b_root = setup_shadow_with_style(&mut dom, b, &css);
        let list = append_element(&mut dom, b_root, "ol");
        append_element(&mut dom, list, "li");
        append_element(&mut dom, list, "li");
        let far = append_element(&mut dom, list, "slot");
        let leaf = append_element(&mut dom, if fallback { near } else { a }, "li");
        if competing {
            assert_competing_display_rules(&mut dom, leaf, (a, near), (b, far));
        }
        for present in [true, false] {
            if !present {
                assert!(dom.destroy_entity(leaf));
            }
            for _ in 0..2 {
                resolve_styles(&mut dom, &[], Size::new(800.0, 600.0));
                assert_eq!(dom.assigned_nodes(far, false), [near]);
                if present {
                    assert_eq!(dom.assigned_nodes(far, true), [leaf]);
                    assert_eq!(get_style(&dom, leaf).display, expected);
                } else {
                    assert!(dom.assigned_nodes(far, true).is_empty());
                }
                let style = get_style(&dom, near);
                assert_eq!(style.display, Display::Contents);
                assert!(style.counter_increment.is_empty());
            }
        }
    }
}

#[test]
fn prepared_fallback_chain_visits_each_slot_and_leaf_once() {
    let _off = style_path::off();
    for (depth, width) in [(16, 16), (32, 16), (16, 32)] {
        let (mut dom, _, _, body) = build_simple_dom();
        let host = append_element(&mut dom, body, "section");
        let root = setup_shadow_with_style(&mut dom, host, "::slotted(li){color:red}");
        let outer = append_element(&mut dom, root, "slot");
        let mut inner = outer;
        for _ in 1..depth {
            inner = append_element(&mut dom, inner, "slot");
        }
        let leaves: Vec<_> = (0..width)
            .map(|_| append_element(&mut dom, inner, "li"))
            .collect();
        dom.prepare_slot_projections();
        for _ in 0..2 {
            let [builds, copies, members] = dom.slot_projection_work_fixture();
            let reader_counts = dom.slot_reader_work_fixture();
            let start = dom.slot_work_fixture();
            let visits = std::cell::RefCell::new(Vec::new());
            resolve_styles_with_compat(
                &mut dom,
                &StyleInputs {
                    author_stylesheets: &[],
                    extra_ua_sheets: &[],
                    hint_generator: &|node, dom| {
                        if dom.matches_element_name(node, elidex_ecs::ElementNameQuery::Html("li"))
                        {
                            visits.borrow_mut().push(node);
                        }
                        vec![]
                    },
                    viewport: Size::new(800.0, 600.0),
                    media: elidex_css::media::MediaEnvironment::for_viewport(
                        Size::new(800.0, 600.0),
                        elidex_css::media::Medium::Screen,
                    ),
                    base: None,
                },
            );
            assert_eq!(*visits.borrow(), leaves);
            // Cascade and the subsequent generated-content walk each read every slot.
            assert_eq!(
                dom.slot_projection_work_fixture(),
                [builds, copies + 2 * depth, members]
            );
            assert_eq!(dom.slot_reader_work_fixture(), reader_counts);
            let end = dom.slot_work_fixture();
            assert_eq!(start[2], end[2]);
            assert!(end[0] - start[0] <= 8 * (depth + width + 8));
            for &leaf in &leaves {
                assert_eq!(get_style(&dom, leaf).color, CssColor::RED);
            }
            assert_eq!(dom.assigned_nodes(outer, true), leaves);
        }
    }
}

#[test]
fn same_name_sibling_cannot_supply_the_origin_selector() {
    let (mut dom, _, _, body) = build_simple_dom();
    let host = append_element(&mut dom, body, "section");
    let css = "#other::slotted(li){display:none}";
    let root = setup_shadow_with_style(&mut dom, host, css);
    let first = append_element(&mut dom, root, "slot");
    let other = append_element(&mut dom, root, "slot");
    dom.set_attribute(first, "id", "first");
    dom.set_attribute(other, "id", "other");
    let leaf = append_element(&mut dom, host, "li");
    assert_eq!(dom.assigned_nodes(first, true), [leaf]);
    assert!(dom.assigned_nodes(other, true).is_empty());
    let sheet = parse_stylesheet(css, Origin::Author);
    let selector = &sheet.rules()[0].selectors[0];
    let mut matches = 0;
    dom.visit_flattened_slot(first, |node, path| {
        matches += path
            .iter()
            .filter(|o| selector.matches_slot_leaf(node, &dom, host, o.slot))
            .count();
    })
    .unwrap();
    assert_eq!(matches, 0);
    resolve_styles(&mut dom, &[], Size::new(800.0, 600.0));
    assert_eq!(get_style(&dom, leaf).display, Display::ListItem);
}

#[test]
fn slotted_negation_matches_the_forwarded_leaf() {
    for (argument, unclassified) in [
        ("li:not(.skip)", Display::None),
        ("li :not(.skip)", Display::ListItem),
    ] {
        let (mut dom, _, _, body) = build_simple_dom();
        let host = append_element(&mut dom, body, "section");
        let root = setup_shadow_with_style(
            &mut dom,
            host,
            &format!("#outer::slotted({argument}){{display:none}}"),
        );
        let outer = append_element(&mut dom, root, "slot");
        dom.set_attribute(outer, "id", "outer");
        let inner = append_element(&mut dom, outer, "slot");
        let leaf = append_element(&mut dom, inner, "li");
        for (class, display) in [("", unclassified), ("skip", Display::ListItem)] {
            dom.set_attribute(leaf, "class", class);
            resolve_styles(&mut dom, &[], Size::new(800.0, 600.0));
            assert_eq!(
                get_style(&dom, leaf).display,
                display,
                "{argument}, class={class}"
            );
        }
    }
}

// CSS Cascade 5 §§6.1, 6.5: compare the hint origin before encapsulation.
#[test]
fn shadow_author_rules_override_outer_hints_even_through_forwarding() {
    use elidex_plugin::{Direction, TextAlign};
    for forward in [false, true] {
        let (mut dom, _, _, body) = build_simple_dom();
        let host = append_element(&mut dom, body, "div");
        let child = append_element(&mut dom, host, "p");
        let root = setup_shadow_with_style(
            &mut dom,
            host,
            ":host {text-align:right} ::slotted(p){direction:rtl}",
        );
        if forward {
            let bridge = append_element(&mut dom, root, "section");
            append_element(&mut dom, bridge, "slot");
            let inner = setup_shadow_with_style(&mut dom, bridge, "::slotted(p){color:blue}");
            append_element(&mut dom, inner, "slot");
        } else {
            append_element(&mut dom, root, "slot");
        }
        let hints = |entity, _: &EcsDom| {
            if entity == host {
                vec![Declaration::new(
                    "text-align",
                    CssValue::Keyword("left".into()),
                )]
            } else if entity == child {
                vec![
                    Declaration::new("direction", CssValue::Keyword("ltr".into())),
                    Declaration::new("color", CssValue::Color(CssColor::RED)),
                ]
            } else {
                Vec::new()
            }
        };
        resolve_styles_with_compat(
            &mut dom,
            &StyleInputs {
                author_stylesheets: &[],
                extra_ua_sheets: &[],
                hint_generator: &hints,
                viewport: Size::new(800., 600.),
                media: elidex_css::media::MediaEnvironment::default(),
                base: None,
            },
        );
        assert_eq!(get_style(&dom, host).text_align, TextAlign::Right);
        let style = get_style(&dom, child);
        assert_eq!(style.direction, Direction::Rtl);
        assert_eq!(
            style.color,
            if forward {
                CssColor::BLUE
            } else {
                CssColor::RED
            }
        );
    }
}

#[test]
fn shadow_style_owners_end_at_their_own_eof() {
    for (first, second, red) in [
        ("p{", "color:red}", false),
        ("/*", "p{color:red}", true),
        ("p{content:\"", "p{color:red}", true),
        ("@media print{", "p{color:red}", true),
        ("p{color:red}", "p{color:blue}", false),
    ] {
        let (mut dom, _, _, body) = build_simple_dom();
        let host = append_element(&mut dom, body, "div");
        let root = setup_shadow_with_style(&mut dom, host, first);
        let style = append_element(&mut dom, root, "style");
        let text = dom.create_text_ownerless_fixture(second);
        assert!(dom.append_child(style, text));
        let child = append_element(&mut dom, root, "p");
        resolve_styles(&mut dom, &[], Size::new(800., 600.));
        assert_eq!(
            get_style(&dom, child).color == CssColor::RED,
            red,
            "{first} | {second}"
        );
    }
}

#[test]
fn shadow_owner_order_drives_host_internal_pseudo_and_forwarded_rules() {
    let (mut dom, _, _, body) = build_simple_dom();
    let host = append_element(&mut dom, body, "div");
    let child = append_element(&mut dom, host, "p");
    let outer = setup_shadow_with_style(&mut dom, host, "");
    let bridge = append_element(&mut dom, outer, "section");
    append_element(&mut dom, bridge, "slot");
    let rules = |color: &str| {
        // Exercise indexed matching on both sides of the owner reorder.
        let padding = ".absent { color: green }".repeat(20);
        format!("{padding}:host, ::slotted(p), span, span::before {{ background-color:{color} }} span::before {{ content:'*' }}")
    };
    let inner = setup_shadow_with_style(&mut dom, bridge, &rules("red"));
    let span = append_element(&mut dom, inner, "span");
    append_element(&mut dom, inner, "slot");
    let early = dom.first_element_child(inner).unwrap();
    let late = append_element(&mut dom, inner, "style");
    let text = dom.create_text_ownerless_fixture(rules("blue"));
    assert!(dom.append_child(late, text));
    for expected in [CssColor::BLUE, CssColor::RED] {
        resolve_styles(&mut dom, &[], Size::new(800., 600.));
        let pseudo = dom
            .children_iter(span)
            .find(|e| dom.world().get::<&PseudoElementMarker>(*e).is_ok())
            .unwrap();
        for node in [bridge, span, child, pseudo] {
            assert_eq!(get_style(&dom, node).background_color, expected, "{node:?}");
        }
        assert!(dom.append_child(inner, early));
    }
}

#[test]
fn only_sheets_with_style_rules_reach_shadow_matching() {
    let (mut dom, _, _, body) = build_simple_dom();
    let host = append_element(&mut dom, body, "div");
    let root = setup_shadow_with_style(&mut dom, host, "/*empty*/");
    for _ in 0..64 {
        append_element(&mut dom, root, "style");
    }
    let mut bytes = 0;
    assert!(crate::walk::host_stylesheet(
        &mut dom,
        host,
        &mut bytes,
        &elidex_css::media::MediaEnvironment::default()
    )
    .unwrap()
    .is_empty());
    assert_eq!(bytes, "/*empty*/".len());
    let owner = append_element(&mut dom, root, "style");
    let css = "p{color:red}";
    let text = dom.create_text_ownerless_fixture(css);
    assert!(dom.append_child(owner, text));
    let mut bytes = 0;
    assert_eq!(
        crate::walk::host_stylesheet(
            &mut dom,
            host,
            &mut bytes,
            &elidex_css::media::MediaEnvironment::default()
        )
        .unwrap()
        .len(),
        1
    );
    assert_eq!(bytes, "/*empty*/".len() + css.len());
    assert_eq!(
        crate::sheets::collect_shadow_styles(
            &mut dom,
            root,
            &mut 0,
            &elidex_css::media::MediaEnvironment::default()
        )
        .len(),
        66
    );
}
