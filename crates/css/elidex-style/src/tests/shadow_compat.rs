use super::*;

/// HTML §15.3.8 tests the parent's computed value, including an explicit start.
#[test]
fn th_centers_only_under_initial_alignment() {
    use elidex_plugin::{Direction, TextAlign};
    for (css, expected) in [
        ("", TextAlign::Center),
        ("body{text-align:right}", TextAlign::Right),
        ("table{text-align:left}", TextAlign::Left),
        ("thead{text-align:justify}", TextAlign::Justify),
        ("tr{text-align:end}", TextAlign::End),
        (
            "table{text-align:left}tr{text-align:start}",
            TextAlign::Center,
        ),
        ("th{text-align:start}", TextAlign::Start),
        ("tr{text-align:right}th{text-align:left}", TextAlign::Left),
        ("th{text-align:inherit}", TextAlign::Start),
    ] {
        for shadow in [false, true] {
            let (mut dom, _, _, body) = build_simple_dom();
            let sheet = parse_stylesheet(css, Origin::Author);
            let mut parent = if shadow {
                setup_shadow_with_style(&mut dom, body, css)
            } else {
                body
            };
            for tag in ["table", "thead", "tr", "th"] {
                let child = dom.create_element_ownerless_fixture(tag, Attributes::default());
                assert!(dom.append_child(parent, child));
                parent = child;
            }
            dom.set_attribute(body, "dir", "rtl");
            let rtl = parse_stylesheet("[dir=rtl]{direction:rtl}", Origin::Author);
            resolve_styles(&mut dom, &[&sheet, &rtl], Size::new(800., 600.));
            let th = get_style(&dom, parent);
            assert_eq!(th.direction, Direction::Rtl);
            assert_eq!(th.text_align, expected, "{css} shadow={shadow}");
        }
    }
}

// --- resolve_styles_with_compat integration tests ---

#[test]
fn compat_extra_ua_and_hints_combined() {
    // Verify that resolve_styles_with_compat applies both extra UA sheets
    // and presentational hints from the hint_generator.
    let (mut dom, _root, _html, body) = build_simple_dom();

    // Create a <b> element (needs legacy UA for font-weight: bolder)
    let b = dom.create_element_ownerless_fixture("b", Attributes::default());
    dom.append_child(body, b);

    // Create an img with bgcolor (needs hint_generator for background-color)
    let mut attrs = Attributes::default();
    attrs.set("bgcolor", "red");
    let div = dom.create_element_ownerless_fixture("body", attrs);
    dom.append_child(body, div);

    // Extra UA sheet with b { font-weight: bolder; }
    let extra_ua = parse_stylesheet("b { font-weight: bolder; }", Origin::UserAgent);

    // Hint generator: emit background-color for bgcolor attribute
    let hint_gen = |entity: Entity, dom: &EcsDom| -> Vec<Declaration> {
        let Ok(attrs) = dom.world().get::<&Attributes>(entity) else {
            return Vec::new();
        };
        if let Some(val) = attrs.get("bgcolor") {
            if val == "red" {
                return vec![Declaration::new(
                    "background-color",
                    CssValue::Color(CssColor::RED),
                )];
            }
        }
        Vec::new()
    };

    resolve_styles_with_compat(
        &mut dom,
        &[],
        &[&extra_ua],
        &hint_gen,
        Size::new(1920.0, 1080.0),
        elidex_css::media::MediaEnvironment::for_viewport(
            Size::new(1920.0, 1080.0),
            elidex_css::media::Medium::Screen,
        ),
        None,
    );

    // <b> should pick up font-weight: bolder from extra UA sheet.
    let b_style = get_style(&dom, b);
    // bolder from 400 (default) -> 700
    assert_eq!(b_style.font_weight, 700);

    // div with bgcolor="red" should have background-color from hint.
    let div_style = get_style(&dom, div);
    assert_eq!(div_style.background_color, CssColor::RED);
}

#[test]
fn compat_hint_loses_to_author_selector() {
    // Hint (author origin, specificity (0,0,0)) should lose to author rule.
    let (mut dom, _root, _html, body) = build_simple_dom();
    let div = dom.create_element_ownerless_fixture("div", Attributes::default());
    dom.append_child(body, div);

    let author = parse_stylesheet("div { background-color: blue; }", Origin::Author);

    let hint_gen = |_entity: Entity, _dom: &EcsDom| -> Vec<Declaration> {
        vec![Declaration::new(
            "background-color",
            CssValue::Color(CssColor::RED),
        )]
    };

    resolve_styles_with_compat(
        &mut dom,
        &[&author],
        &[],
        &hint_gen,
        Size::new(1920.0, 1080.0),
        elidex_css::media::MediaEnvironment::for_viewport(
            Size::new(1920.0, 1080.0),
            elidex_css::media::Medium::Screen,
        ),
        None,
    );

    let style = get_style(&dom, div);
    assert_eq!(style.background_color, CssColor::BLUE);
}

// --- Shadow DOM style scoping tests (A1, A2, A3) ---

#[test]
fn a2_host_rule_applied_to_shadow_host() {
    let (mut dom, _root, _html, body) = build_simple_dom();
    let host = dom.create_element_ownerless_fixture("div", Attributes::default());
    dom.append_child(body, host);

    let sr = setup_shadow_with_style(
        &mut dom,
        host,
        ":host { color: red; background: url(local.png) no-repeat; column-count: 2; }",
    );
    let inner = dom.create_element_ownerless_fixture("span", Attributes::default());
    dom.append_child(sr, inner);

    resolve_styles(&mut dom, &[], Size::new(1920.0, 1080.0));

    let style = get_style(&dom, host);
    assert_eq!(style.color, CssColor::RED);
    assert_eq!(style.column_count, Some(2));
    assert!(matches!(&style.backgrounds().images.values()[0],
        elidex_plugin::background::BackgroundImage::Url(url) if url.ends_with("local.png")));
}

#[test]
fn a2_outer_rule_beats_host_rule() {
    let (mut dom, _root, _html, body) = build_simple_dom();
    let host = dom.create_element_ownerless_fixture("div", Attributes::default());
    dom.append_child(body, host);

    let sr = setup_shadow_with_style(&mut dom, host, ":host { color: red; }");
    let inner = dom.create_element_ownerless_fixture("span", Attributes::default());
    dom.append_child(sr, inner);

    let outer = parse_stylesheet("div { color: blue; }", Origin::Author);
    resolve_styles(&mut dom, &[&outer], Size::new(1920.0, 1080.0));

    let style = get_style(&dom, host);
    assert_eq!(style.color, CssColor::BLUE);
}

#[test]
fn a3_slotted_rule_applied_to_slotted_node() {
    let (mut dom, _root, _html, body) = build_simple_dom();
    let host = dom.create_element_ownerless_fixture("div", Attributes::default());
    dom.append_child(body, host);

    let light_p = dom.create_element_ownerless_fixture("p", Attributes::default());
    dom.append_child(host, light_p);

    let sr = setup_shadow_with_style(&mut dom, host, "::slotted(p) { color: red; }");
    let slot = dom.create_element_ownerless_fixture("slot", Attributes::default());
    dom.append_child(sr, slot);

    resolve_styles(&mut dom, &[], Size::new(1920.0, 1080.0));

    let style = get_style(&dom, light_p);
    assert_eq!(style.color, CssColor::RED);
}

#[test]
fn a3_outer_rule_beats_slotted_rule() {
    let (mut dom, _root, _html, body) = build_simple_dom();
    let host = dom.create_element_ownerless_fixture("div", Attributes::default());
    dom.append_child(body, host);

    let light_p = dom.create_element_ownerless_fixture("p", Attributes::default());
    dom.append_child(host, light_p);

    let sr = setup_shadow_with_style(&mut dom, host, "::slotted(p) { color: red; }");
    let slot = dom.create_element_ownerless_fixture("slot", Attributes::default());
    dom.append_child(sr, slot);

    let outer = parse_stylesheet("p { color: blue; }", Origin::Author);
    resolve_styles(&mut dom, &[&outer], Size::new(1920.0, 1080.0));

    let style = get_style(&dom, light_p);
    assert_eq!(style.color, CssColor::BLUE);
}

#[test]
fn a1_nested_slot_gets_styled() {
    let (mut dom, _root, _html, body) = build_simple_dom();
    let host = dom.create_element_ownerless_fixture("div", Attributes::default());
    dom.append_child(body, host);

    let light = dom.create_element_ownerless_fixture("span", Attributes::default());
    dom.append_child(host, light);

    let sr = setup_shadow_with_style(&mut dom, host, "::slotted(span) { color: green; }");
    let wrapper = dom.create_element_ownerless_fixture("div", Attributes::default());
    let slot = dom.create_element_ownerless_fixture("slot", Attributes::default());
    dom.append_child(sr, wrapper);
    dom.append_child(wrapper, slot);

    resolve_styles(&mut dom, &[], Size::new(1920.0, 1080.0));

    let style = get_style(&dom, light);
    assert_eq!(style.color, CssColor::GREEN);
}

#[test]
fn shadow_inherited_props_cross_boundary() {
    let (mut dom, _root, _html, body) = build_simple_dom();
    let host = dom.create_element_ownerless_fixture("div", Attributes::default());
    dom.append_child(body, host);

    let sr = setup_shadow_with_style(&mut dom, host, "");
    let inner = dom.create_element_ownerless_fixture("span", Attributes::default());
    dom.append_child(sr, inner);

    let outer = parse_stylesheet("div { font-size: 24px; }", Origin::Author);
    resolve_styles(&mut dom, &[&outer], Size::new(1920.0, 1080.0));

    let host_style = get_style(&dom, host);
    assert_eq!(host_style.font_size, 24.0);

    let inner_style = get_style(&dom, inner);
    assert_eq!(inner_style.font_size, 24.0);
}

#[test]
fn b2_host_not_matched_outside_shadow_context() {
    let (mut dom, _root, _html, body) = build_simple_dom();
    let host = dom.create_element_ownerless_fixture("div", Attributes::default());
    dom.append_child(body, host);

    let _sr = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();

    let outer_with_host = parse_stylesheet(":host { color: red; }", Origin::Author);
    resolve_styles(&mut dom, &[&outer_with_host], Size::new(1920.0, 1080.0));

    let style = get_style(&dom, host);
    assert_ne!(style.color, CssColor::RED);
}

#[test]
fn host_function_rule_matches_host() {
    let (mut dom, _root, _html, body) = build_simple_dom();
    let mut attrs = Attributes::default();
    attrs.set("class", "special");
    let host = dom.create_element_ownerless_fixture("div", attrs);
    dom.append_child(body, host);

    let sr = setup_shadow_with_style(&mut dom, host, ":host(.special) { color: red; }");
    let inner = dom.create_element_ownerless_fixture("span", Attributes::default());
    dom.append_child(sr, inner);

    resolve_styles(&mut dom, &[], Size::new(1920.0, 1080.0));

    let style = get_style(&dom, host);
    assert_eq!(style.color, CssColor::RED);
}

#[test]
fn nested_shadow_hosts_have_isolated_styles() {
    let (mut dom, _root, _html, body) = build_simple_dom();

    // Outer shadow host with :host { color: red }.
    let outer_host = dom.create_element_ownerless_fixture("div", Attributes::default());
    dom.append_child(body, outer_host);
    let outer_sr = setup_shadow_with_style(&mut dom, outer_host, ":host { color: red; }");

    // Inner shadow host inside the outer shadow tree.
    let inner_host = dom.create_element_ownerless_fixture("div", Attributes::default());
    dom.append_child(outer_sr, inner_host);
    let inner_sr = setup_shadow_with_style(&mut dom, inner_host, ":host { color: blue; }");
    let leaf = dom.create_element_ownerless_fixture("span", Attributes::default());
    dom.append_child(inner_sr, leaf);

    resolve_styles(&mut dom, &[], Size::new(1920.0, 1080.0));

    // Each shadow context is isolated: outer gets red, inner gets blue.
    let outer_style = get_style(&dom, outer_host);
    assert_eq!(outer_style.color, CssColor::RED, "outer host should be red");

    let inner_style = get_style(&dom, inner_host);
    assert_eq!(
        inner_style.color,
        CssColor::BLUE,
        "inner host should be blue"
    );
}

#[test]
fn assigned_host_display_obeys_tree_context_before_specificity() {
    for (element_css, slot_css, host_css, expected) in [
        (
            "",
            "::slotted(section) {display:grid}",
            ":host(#assigned) {display:flex}",
            Display::Grid,
        ),
        (
            "",
            "::slotted(#assigned) {display:grid !important}",
            ":host {display:flex !important}",
            Display::Flex,
        ),
        (
            "section {display:table}",
            "::slotted(section) {display:grid}",
            ":host(#assigned) {display:flex}",
            Display::Table,
        ),
        (
            "#assigned {display:table !important}",
            "::slotted(section) {display:grid !important}",
            ":host {display:flex !important}",
            Display::Flex,
        ),
        ("", "", ":host > section {display:none}", Display::Block),
        (
            "",
            "::slotted(section) {display:grid !important}",
            ":host > section {display:flex !important}",
            Display::Grid,
        ),
        ("", "", ":host(#assigned) {display:flex}", Display::Flex),
    ] {
        let (mut dom, _, _, body) = build_simple_dom();
        let outer = dom.create_element_ownerless_fixture("div", Attributes::default());
        dom.append_child(body, outer);
        let shadow = setup_shadow_with_style(&mut dom, outer, slot_css);
        let slot = dom.create_element_ownerless_fixture("slot", Attributes::default());
        dom.append_child(shadow, slot);
        let mut attrs = Attributes::default();
        attrs.set("id", "assigned");
        let assigned = dom.create_element_ownerless_fixture("section", attrs);
        dom.append_child(outer, assigned);
        setup_shadow_with_style(&mut dom, assigned, host_css);

        let sheet = parse_stylesheet(element_css, Origin::Author);
        resolve_styles(&mut dom, &[&sheet], Size::new(200.0, 100.0));
        assert_eq!(get_style(&dom, assigned).display, expected, "{slot_css}");
    }
}

#[test]
fn generated_links_leave_summary_assignment_and_publication_untouched() {
    let (mut dom, _, _, body) = build_simple_dom();
    let host = dom.create_element_ownerless_fixture("section", Attributes::default());
    assert!(dom.append_child(body, host));
    let root = dom
        .attach_shadow_with_init(
            host,
            elidex_ecs::ShadowInit {
                slot_assignment: elidex_ecs::SlotAssignmentMode::Manual,
                ..Default::default()
            },
        )
        .unwrap();
    let primary = dom.create_element_ownerless_fixture("slot", Attributes::default());
    let secondary = dom.create_element_ownerless_fixture("slot", Attributes::default());
    let sheet = dom.create_element_ownerless_fixture("style", Attributes::default());
    let text = dom.create_text_ownerless_fixture(
        "slot::before { content: 'before'; } slot::after { content: 'after'; }",
    );
    assert!(dom.append_child(sheet, text));
    assert!(dom.insert_children_before(root, &[primary, secondary, sheet], None));
    assert!(dom.set_summary_slots(host, elidex_ecs::SummarySlots { primary, secondary }));
    let light = dom.create_element_ownerless_fixture("span", Attributes::default());
    assert!(dom.append_child(host, light));
    let css = parse_stylesheet(
        "section::before { content: 'before'; } section::after { content: 'after'; }",
        Origin::Author,
    );
    let evaluations = dom.summary_evaluations_fixture(host);
    let mut previous = Vec::new();
    for _ in 0..2 {
        let writes = dom.slot_work_fixture()[2];
        let (_, changed) =
            dom.with_slot_changes(|dom| resolve_styles(dom, &[&css], Size::new(800., 600.)));
        assert!(changed.is_empty());
        assert_eq!(dom.slot_work_fixture()[2], writes);
        assert_eq!(dom.summary_evaluations_fixture(host), evaluations);
        assert!(dom.assigned_nodes(primary, false).is_empty());
        assert_eq!(dom.assigned_nodes(secondary, false), vec![light]);
        for old in previous.drain(..) {
            assert!(!dom.contains(old));
        }
        for entity in [host, primary] {
            let generated: Vec<_> = dom
                .checked_physical_children(entity)
                .0
                .into_iter()
                .filter(|&child| {
                    dom.world()
                        .get::<&elidex_ecs::PseudoElementMarker>(child)
                        .is_ok()
                })
                .collect();
            assert_eq!(generated.len(), 2);
            previous.extend(generated);
        }
    }
    let fallback = dom.create_text_ownerless_fixture("fallback");
    assert_eq!(
        dom.with_slot_changes(|dom| dom.append_child(primary, fallback)),
        (true, vec![primary])
    );
    assert_eq!(
        dom.with_slot_changes(|dom| dom.remove_child(primary, fallback)),
        (true, vec![primary])
    );
    let summary = dom.create_element_ownerless_fixture("summary", Attributes::default());
    assert!(dom.append_child(host, summary));
    assert_eq!(dom.summary_evaluations_fixture(host), evaluations + 1);
    assert_eq!(dom.assigned_nodes(primary, false), vec![summary]);
    assert_eq!(dom.assigned_nodes(secondary, false), vec![light]);
}

#[test]
fn style_pass_scans_shadow_wrappers_and_named_children_linearly() {
    for (names, wrappers) in [(16, 16), (32, 32), (16, 32)] {
        let (mut dom, _, _, body) = build_simple_dom();
        let host = dom.create_element_ownerless_fixture("section", Attributes::default());
        assert!(dom.append_child(body, host));
        let root = setup_shadow_with_style(&mut dom, host, "::slotted(p) {color:red}");
        for _ in 0..wrappers {
            let div = dom.create_element_ownerless_fixture("div", Attributes::default());
            assert!(dom.append_child(root, div));
        }
        for index in 0..names {
            let name = index.to_string();
            let slot = dom.create_element_ownerless_fixture("slot", Attributes::default());
            dom.set_attribute(slot, "name", &name);
            assert!(dom.append_child(root, slot));
            let p = dom.create_element_ownerless_fixture("p", Attributes::default());
            dom.set_attribute(p, "slot", &name);
            assert!(dom.append_child(host, p));
        }
        let before = dom.slot_work_fixture();
        resolve_styles(&mut dom, &[], Size::new(800., 600.));
        let after = dom.slot_work_fixture();
        let edges = after[0] - before[0];
        eprintln!(
            "names={names} wrappers={wrappers} edges={edges} lookups={} writes={}",
            after[1] - before[1],
            after[2] - before[2]
        );
        assert_eq!(
            after[1], before[1],
            "style reuses the published named assignment"
        );
        assert_eq!(after[2], before[2]);
        assert!(
            edges >= wrappers + names * 2 && edges <= 6 * (wrappers + names * 2 + 5),
            "{names} slots, {wrappers} wrappers: {edges} edges"
        );
    }
}

#[test]
fn manual_named_slot_walks_unnamed_member_once_and_stops_after_move() {
    let _trace = entered_children::Recording::start();
    let (mut dom, _, _, body) = build_simple_dom();
    let host = dom.create_element_ownerless_fixture("section", Attributes::default());
    assert!(dom.append_child(body, host));
    let root = dom
        .attach_shadow_with_init(
            host,
            elidex_ecs::ShadowInit {
                slot_assignment: elidex_ecs::SlotAssignmentMode::Manual,
                ..Default::default()
            },
        )
        .unwrap();
    let slot = dom.create_element_ownerless_fixture("slot", Attributes::default());
    dom.set_attribute(slot, "name", "named");
    let sheet = dom.create_element_ownerless_fixture("style", Attributes::default());
    let text = dom.create_text_ownerless_fixture("::slotted(p) { color:red; }");
    assert!(dom.append_child(sheet, text));
    assert!(dom.insert_children_before(root, &[sheet, slot], None));
    let x = dom.create_element_ownerless_fixture("p", Attributes::default());
    assert!(dom.append_child(host, x));
    dom.slot_assign(slot, vec![x]).unwrap();
    for assigned in [true, false] {
        if !assigned {
            assert!(dom.append_child(body, x));
        }
        let expected = if assigned { vec![x] } else { vec![] };
        let parent = if assigned { slot } else { body };
        for _ in 0..2 {
            assert_eq!(dom.flat_tree_parent(x), Some(parent));
            assert_eq!(dom.assigned_nodes(slot, false), expected);
            let seen = std::cell::Cell::new(0);
            let (_, changes) = dom.with_slot_changes(|dom| {
                resolve_styles_with_compat(
                    dom,
                    &[],
                    &[],
                    &|e, _| {
                        if e == x {
                            seen.set(seen.get() + 1);
                        }
                        vec![]
                    },
                    Size::new(800., 600.),
                    elidex_css::media::MediaEnvironment::for_viewport(
                        Size::new(800., 600.),
                        elidex_css::media::Medium::Screen,
                    ),
                    None,
                )
            });
            assert!(changes.is_empty());
            assert_eq!(seen.get(), 1);
            assert_eq!(get_style(&dom, x).color == CssColor::RED, assigned);
            assert_eq!(
                dom.checked_composed_children(slot),
                (expected.clone(), Ok(()))
            );
        }
    }
}

#[test]
fn cascade_reaches_last_assigned_and_fallback_child_in_wide_shadow_trees() {
    for preceding in [9_999, 10_000] {
        let (mut dom, _, _, body) = build_simple_dom();
        let element = |dom: &mut EcsDom, tag| {
            dom.create_element_ownerless_fixture(tag, Attributes::default())
        };
        let host = element(&mut dom, "section");
        let wrapper = element(&mut dom, "div");
        let empty = element(&mut dom, "slot");
        dom.set_attribute(empty, "name", "empty");
        let slot = element(&mut dom, "slot");
        let assigned = element(&mut dom, "p");
        let fallback = element(&mut dom, "b");
        for (parent, last) in [(wrapper, slot), (empty, fallback)] {
            assert!(dom.append_child(parent, last));
            let mut first = last;
            for _ in 0..preceding {
                let sibling = element(&mut dom, "i");
                assert!(dom.insert_before(parent, sibling, first));
                first = sibling;
            }
        }
        assert!(dom.append_child(body, host));
        assert!(dom.append_child(host, assigned));
        let root =
            setup_shadow_with_style(&mut dom, host, "::slotted(p) {color:red} b {color:red}");
        assert!(dom.append_child(root, wrapper));
        assert!(dom.append_child(root, empty));
        assert_eq!(dom.assigned_nodes(slot, false), vec![assigned]);
        assert!(dom.assigned_nodes(empty, false).is_empty());
        let visits = std::cell::Cell::new([0, 0]);
        resolve_styles_with_compat(
            &mut dom,
            &[],
            &[],
            &|node, _| {
                let [a, f] = visits.get();
                visits.set([
                    a + usize::from(node == assigned),
                    f + usize::from(node == fallback),
                ]);
                vec![]
            },
            Size::new(800., 600.),
            elidex_css::media::MediaEnvironment::for_viewport(
                Size::new(800., 600.),
                elidex_css::media::Medium::Screen,
            ),
            None,
        );
        assert_eq!(visits.get(), [1, 1], "{preceding} preceding siblings");
        for node in [assigned, fallback] {
            assert_eq!(get_style(&dom, node).color, CssColor::RED);
        }
    }
}

#[test]
fn scoped_sheet_reads_wide_physical_children_without_crossing_nested_roots() {
    for preceding in [9_999, 10_000] {
        let (mut dom, _, _, body) = build_simple_dom();
        let element = |dom: &mut EcsDom, tag| {
            dom.create_element_ownerless_fixture(tag, Attributes::default())
        };
        let host = element(&mut dom, "section");
        let nested = element(&mut dom, "div");
        let slot = element(&mut dom, "slot");
        let p = element(&mut dom, "p");
        let b = element(&mut dom, "b");
        let late_style = element(&mut dom, "style");
        let text = dom.create_text_ownerless_fixture("::slotted(p) {color:red}");
        assert!(dom.append_child(late_style, text));
        assert!(dom.append_child(nested, late_style));
        let early_style = element(&mut dom, "style");
        let late_text = dom.create_text_ownerless_fixture("::slotted(b) {color:red}");
        assert!(dom.append_child(early_style, late_text));
        let mut first_element = late_style;
        let mut first_text = late_text;
        for _ in 0..preceding {
            let sibling = element(&mut dom, "i");
            assert!(dom.insert_before(nested, sibling, first_element));
            first_element = sibling;
            let empty = dom.create_text_ownerless_fixture("");
            assert!(dom.insert_before(early_style, empty, first_text));
            first_text = empty;
        }
        setup_shadow_with_style(&mut dom, nested, "::slotted(p) {color:blue !important}");
        assert!(dom.append_child(body, host));
        assert!(dom.insert_children_before(host, &[p, b], None));
        let root = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
        assert!(dom.insert_children_before(root, &[slot, early_style, nested], None));
        assert_eq!(dom.assigned_nodes(slot, false), vec![p, b]);
        resolve_styles(&mut dom, &[], Size::new(800., 600.));
        let colors = [p, b].map(|node| get_style(&dom, node).color);
        assert_eq!(colors, [CssColor::RED; 2], "{preceding} preceding siblings");
    }
}

#[test]
fn second_pass_replaces_after_beyond_wide_slot_fallback() {
    for width in [9_999, 10_000] {
        let (mut dom, _, _, body) = build_simple_dom();
        let host = dom.create_element_ownerless_fixture("section", Attributes::default());
        let slot = dom.create_element_ownerless_fixture("slot", Attributes::default());
        let mut first = None;
        for _ in 0..width {
            let text = dom.create_text_ownerless_fixture("fallback");
            assert!(dom.insert_children_before(slot, &[text], first));
            first = Some(text);
        }
        assert!(dom.append_child(body, host));
        let root = setup_shadow_with_style(&mut dom, host, "slot::after { content:'after' }");
        assert!(dom.append_child(root, slot));

        let writes = dom.slot_work_fixture()[2];
        let mut previous = None;
        for _ in 0..2 {
            let (_, signals) =
                dom.with_slot_changes(|dom| resolve_styles(dom, &[], Size::new(800., 600.)));
            assert!(signals.is_empty());
            assert_eq!(dom.slot_work_fixture()[2], writes);
            assert!(dom.assigned_nodes(slot, false).is_empty());
            let (children, status) = dom.checked_physical_children(slot);
            assert_eq!(status, Ok(()));
            let generated: Vec<_> = children
                .into_iter()
                .filter(|&node| {
                    dom.world()
                        .get::<&elidex_ecs::PseudoElementMarker>(node)
                        .is_ok()
                })
                .collect();
            if let Some(old) = previous {
                assert!(!dom.contains(old), "stale ::after at width {width}");
            }
            assert_eq!(generated.len(), 1);
            previous = Some(generated[0]);
        }
    }
}

#[test]
fn generated_slot_content_preserves_prepared_assignment_between_style_reads() {
    for n in [16, 32] {
        let (mut dom, _, _, body) = build_simple_dom();
        let host = dom.create_element_ownerless_fixture("section", Attributes::default());
        assert!(dom.append_child(body, host));
        let root = setup_shadow_with_style(
            &mut dom,
            host,
            "slot::after { content:'after' } ::slotted(p) { color:red }",
        );
        let mut members = Vec::new();
        for i in 0..n {
            let slot = dom.create_element_ownerless_fixture("slot", Attributes::default());
            let member = dom.create_element_ownerless_fixture("p", Attributes::default());
            dom.set_attribute(slot, "name", i.to_string());
            dom.set_attribute(member, "slot", i.to_string());
            assert!(dom.append_child(root, slot));
            assert!(dom.append_child(host, member));
            members.push((slot, member));
        }
        for _ in 0..2 {
            let before = dom.slot_projection_work_fixture()[0];
            let readers = dom.slot_reader_work_fixture();
            let edges = dom.slot_work_fixture()[0];
            resolve_styles(&mut dom, &[], Size::new(800., 600.));
            assert!(dom.slot_work_fixture()[0] - edges <= 32 * n);
            for &(slot, member) in &members {
                assert_eq!(get_style(&dom, member).color, CssColor::RED);
                assert_eq!(dom.checked_composed_children(slot), (vec![member], Ok(())));
                assert!(dom.checked_physical_children(slot).0.iter().any(|&node| dom
                    .world()
                    .get::<&elidex_ecs::PseudoElementMarker>(node)
                    .is_ok()));
            }
            assert_eq!(dom.slot_projection_work_fixture()[0], before);
            assert_eq!(dom.slot_reader_work_fixture(), readers);
        }
    }
}

#[test]
fn foreign_shadow_sheet_cannot_style_host_or_consume_its_css_budget() {
    let (mut dom, _, html, body) = build_simple_dom();
    let host = dom.create_element_ownerless_fixture("section", Attributes::default());
    let wrong = dom.create_element_ownerless_fixture("div", Attributes::default());
    assert!(dom.insert_children_before(body, &[wrong, host], None));
    let ballast = format!("/*{}*/", " ".repeat(510_000));
    let root = setup_shadow_with_style(&mut dom, host, &ballast);
    let style = dom.create_element_ownerless_fixture("style", Attributes::default());
    let rule = dom.create_text_ownerless_fixture(":host {color:red}");
    assert!(dom.append_child(style, rule));
    assert!(dom.append_child(root, style));
    dom.set_shadow_redirect_fixture(wrong, root);
    resolve_styles(&mut dom, &[], Size::new(800., 600.));
    assert_ne!(get_style(&dom, wrong).color, CssColor::RED);
    assert_eq!(get_style(&dom, host).color, CssColor::RED);
    // The document element uses the same check during preliminary root resolution.
    dom.set_shadow_redirect_fixture(html, root);
    resolve_styles(&mut dom, &[], Size::new(800., 600.));
    assert_ne!(get_style(&dom, html).color, CssColor::RED);
}

#[test]
fn pseudo_edits_preserve_a_damaged_assignments_stop_inside_style_walk() {
    for verified in [0, 1] {
        observe_partial_assignment_during_pseudo_replacement(verified);
    }
}

fn observe_partial_assignment_during_pseudo_replacement(verified: usize) {
    let (mut dom, _, _, body) = build_simple_dom();
    let host = dom.create_element_ownerless_fixture("section", Attributes::default());
    assert!(dom.append_child(body, host));
    let root = setup_shadow_with_style(
        &mut dom,
        host,
        "slot::after {content:'after'} ::slotted(p) {color:red}",
    );
    let slot = dom.create_element_ownerless_fixture("slot", Attributes::default());
    let fallback = dom.create_element_ownerless_fixture("em", Attributes::default());
    assert!(dom.append_child(slot, fallback));
    assert!(dom.append_child(root, slot));
    let members = [0, 1].map(|_| {
        let p = dom.create_element_ownerless_fixture("p", Attributes::default());
        assert!(dom.append_child(host, p));
        p
    });
    let broken = members[verified];
    dom.set_slot_predecessor_fixture(broken, Some(broken));
    dom.prepare_slot_projections();
    for replacement in [false, true] {
        if replacement {
            // The previous ::after is reachable, but its outgoing edge to the
            // new sibling is not reciprocal when the style writer removes it.
            let tail = dom.create_element_ownerless_fixture("i", Attributes::default());
            assert!(dom.append_child(slot, tail));
            dom.set_slot_predecessor_fixture(tail, None);
            let (prefix, stop) = dom.checked_physical_children(slot);
            assert!(dom
                .world()
                .get::<&elidex_ecs::PseudoElementMarker>(*prefix.last().unwrap())
                .is_ok());
            assert_eq!(
                stop,
                Err(elidex_ecs::StructuralStop::InconsistentLink(tail))
            );
            dom.prepare_slot_projections();
        }
        let before = dom.slot_projection_work_fixture()[0];
        resolve_styles(&mut dom, &[], Size::new(800., 600.));
        assert!(dom.slot_projection_work_fixture()[0] > before);
        if verified == 0 {
            assert!(dom.world().get::<&ComputedStyle>(members[0]).is_err());
        } else {
            assert_eq!(get_style(&dom, members[0]).color, CssColor::RED);
        }
        assert!(dom.world().get::<&ComputedStyle>(members[1]).is_err());
        assert!(dom.world().get::<&ComputedStyle>(fallback).is_err());
        assert_eq!(
            dom.checked_composed_children(slot),
            (
                members[..verified].to_vec(),
                Err(elidex_ecs::StructuralStop::InconsistentLink(broken))
            )
        );
    }
}

#[test]
fn only_a_broken_pseudo_gap_invalidates_a_complete_assignment_in_the_walk() {
    let sheet = parse_stylesheet("p::after {content:'generated'}", Origin::Author);
    for damaged in [false, true] {
        let (mut dom, _, _, body) = build_simple_dom();
        let host = dom.create_element_ownerless_fixture("section", Attributes::default());
        assert!(dom.append_child(body, host));
        let root = setup_shadow_with_style(&mut dom, host, "::slotted(b) {color:red}");
        let [(first, member), (second, peer)] = ["p", "b"].map(|tag| {
            let slot = dom.create_element_ownerless_fixture("slot", Attributes::default());
            let child = dom.create_element_ownerless_fixture(tag, Attributes::default());
            dom.set_attribute(slot, "name", tag);
            dom.set_attribute(child, "slot", tag);
            assert!(dom.append_child(root, slot));
            assert!(dom.append_child(host, child));
            (slot, child)
        });
        resolve_styles(&mut dom, &[&sheet], Size::new(800., 600.));
        let pseudo = dom.get_first_child(member).unwrap();
        assert!(dom
            .world()
            .get::<&elidex_ecs::PseudoElementMarker>(pseudo)
            .is_ok());
        let tail = dom.create_element_ownerless_fixture("i", Attributes::default());
        assert!(dom.append_child(member, tail));
        if damaged {
            dom.set_slot_predecessor_fixture(tail, None);
        }
        // The gap is below a light member and outside shadow-slot discovery.
        // Both slot buckets are still complete before the writer runs.
        dom.prepare_slot_projections();
        assert_eq!(dom.checked_composed_children(first), (vec![member], Ok(())));
        assert_eq!(dom.checked_composed_children(second), (vec![peer], Ok(())));
        dom.world_mut().remove_one::<ComputedStyle>(peer).unwrap();
        let before = dom.slot_projection_work_fixture()[0];
        resolve_styles(&mut dom, &[&sheet], Size::new(800., 600.));
        assert_eq!(dom.contains(pseudo), damaged);
        if damaged {
            assert_eq!(dom.get_first_child(member), Some(pseudo));
            assert_eq!(dom.get_next_sibling(pseudo), Some(tail));
            assert_eq!(dom.get_last_child(member), Some(tail));
            assert_eq!(dom.get_prev_sibling(tail), None);
        }
        assert_eq!(get_style(&dom, peer).color, CssColor::RED);
        assert_eq!(
            dom.slot_projection_work_fixture()[0] - before,
            usize::from(damaged)
        );
    }
}

#[test]
fn selector_is_and_selector_where_shadow_subject_eligibility() {
    for function in [":is(", ":where("] {
        for (template, host_hit, child_hit) in [
            (":is(:host,.hit)", true, true),
            (":is(:host(.x),.hit)", false, true),
            (":is(:host(:is(.hit)),.other)", true, false),
            (":not(:is(.hit))", false, false),
            (":not(:is(:host(.x),.hit))", true, false),
            (":not(:is())", false, true),
            (":is(:host).hit", false, false),
            (":is(:host > .hit)", false, false),
        ] {
            let selector = template.replace(":is(", function);
            let (mut dom, _, _, body) = build_simple_dom();
            let mut attrs = Attributes::default();
            attrs.set("class", "hit");
            let host = dom.create_element_ownerless_fixture("div", attrs.clone());
            assert!(dom.append_child(body, host));
            let root = setup_shadow_with_style(
                &mut dom,
                host,
                &format!("{selector} {{background-color:red}}"),
            );
            let child = dom.create_element_ownerless_fixture("span", attrs.clone());
            let light = dom.create_element_ownerless_fixture("span", attrs);
            assert!(dom.append_child(root, child));
            assert!(dom.append_child(host, light));
            resolve_styles(&mut dom, &[], Size::new(800.0, 600.0));
            assert!(dom.world().get::<&ComputedStyle>(light).is_err());
            for (node, hit) in [(host, host_hit), (child, child_hit)] {
                assert_eq!(
                    get_style(&dom, node).background_color == CssColor::RED,
                    hit,
                    "{selector} {node:?}"
                );
            }
            if template == ":is(:host(.x),.hit)" {
                dom.set_attribute(host, "class", "hit x");
                resolve_styles(&mut dom, &[], Size::new(800., 600.));
                assert_eq!(get_style(&dom, host).background_color, CssColor::RED);
            }
        }
    }
}

#[test]
fn selector_is_and_selector_where_shadow_host_stops_combinators() {
    for function in [":is(", ":where("] {
        let cases = [
            (":is(body > :host)", false),
            (":is(html :host)", false),
            (":is(p + :host)", false),
            (":is(p ~ :host)", false),
            ("body > :not(:host(.x))", false),
            (":not(:is(body > :host))", true),
            (":host(:is(body > *))", true),
            (":host(:is(p + *))", true),
        ];
        let mut mismatches = Vec::new();
        for (template, expected) in cases {
            let selector = template.replace(":is(", function);
            let (mut dom, _, _, body) = build_simple_dom();
            let previous = dom.create_element_ownerless_fixture("p", Attributes::default());
            let host = dom.create_element_ownerless_fixture("div", Attributes::default());
            assert!(dom.append_child(body, previous));
            assert!(dom.append_child(body, host));
            setup_shadow_with_style(
                &mut dom,
                host,
                &format!("{selector} {{background-color:red}}"),
            );
            resolve_styles(&mut dom, &[], Size::new(800., 600.));
            if (get_style(&dom, host).background_color == CssColor::RED) != expected {
                mismatches.push(selector);
            }
        }
        assert!(mismatches.is_empty(), "{mismatches:?}");
    }
}

#[test]
fn selector_is_and_selector_where_slotted_parent_uses_light_tree() {
    for function in [":is(", ":where("] {
        for template in [
            ".h > span",
            ":is(.h) > span",
            "body > :is(.h) > span",
            "span:nth-last-child(1 of :is(.h) > span)",
        ] {
            let selector = template.replace(":is(", function);
            let (mut dom, _, _, body) = build_simple_dom();
            let mut attrs = Attributes::default();
            attrs.set("class", "h");
            let host = dom.create_element_ownerless_fixture("div", attrs);
            assert!(dom.append_child(body, host));
            let root = setup_shadow_with_style(
                &mut dom,
                host,
                &format!("slot::slotted({function}{selector})) {{background-color:red}}"),
            );
            let slot = dom.create_element_ownerless_fixture("slot", Attributes::default());
            assert!(dom.append_child(root, slot));
            let leaf = dom.create_element_ownerless_fixture("span", Attributes::default());
            assert!(dom.append_child(host, leaf));
            resolve_styles(&mut dom, &[], Size::new(800., 600.));
            assert_eq!(dom.assigned_nodes(slot, false), [leaf]);
            assert_eq!(
                get_style(&dom, leaf).background_color,
                CssColor::RED,
                "{selector}"
            );
            dom.set_attribute(host, "class", "other");
            resolve_styles(&mut dom, &[], Size::new(800., 600.));
            assert_ne!(
                get_style(&dom, leaf).background_color,
                CssColor::RED,
                "{selector}"
            );
        }
    }
}

#[test]
fn selector_is_and_selector_where_slot_origin_and_assignment() {
    for function in [":is(", ":where("] {
        let (mut dom, _, _, body) = build_simple_dom();
        let host = dom.create_element_ownerless_fixture("div", Attributes::default());
        assert!(dom.append_child(body, host));
        let root = setup_shadow_with_style(
            &mut dom,
            host,
            &":is(slot,.other)::slotted(:is(.hit,:unknown)) {background-color:red}
         :is(.absent)::slotted(:is(.hit)) {background-color:blue}"
                .replace(":is(", function),
        );
        let slot = dom.create_element_ownerless_fixture("slot", Attributes::default());
        assert!(dom.append_child(root, slot));
        let leaves = [("hit", false), ("hit", true), ("other", false)].map(|(class, missing)| {
            let mut attrs = Attributes::default();
            attrs.set("class", class);
            if missing {
                attrs.set("slot", "missing");
            }
            let leaf = dom.create_element_ownerless_fixture("span", attrs);
            assert!(dom.append_child(host, leaf));
            leaf
        });
        resolve_styles(&mut dom, &[], Size::new(800.0, 600.0));
        assert_eq!(dom.assigned_nodes(slot, false), [leaves[0], leaves[2]]);
        assert!(dom.world().get::<&ComputedStyle>(leaves[1]).is_err());
        for leaf in [leaves[0], leaves[2]] {
            assert_eq!(
                get_style(&dom, leaf).background_color == CssColor::RED,
                leaf == leaves[0]
            );
        }
    }
}

#[test]
fn match_parent_uses_the_style_parent_even_without_a_box() {
    use elidex_plugin::TextAlign::{Center, Justify, Left, Right, Start};
    for (direction, opposite, start, end) in
        [("ltr", "rtl", Left, Right), ("rtl", "ltr", Right, Left)]
    {
        for (value, expected) in [
            ("start", start),
            ("end", end),
            ("left", Left),
            ("right", Right),
            ("center", Center),
            ("justify", Justify),
        ] {
            let (mut dom, _, html, body) = build_simple_dom();
            let parent = dom.create_element_ownerless_fixture("div", Attributes::default());
            let child = dom.create_element_ownerless_fixture("p", Attributes::default());
            assert!(dom.append_child(body, parent));
            assert!(dom.append_child(parent, child));
            let css = format!(
                "html{{direction:{opposite};text-align:right;text-align:match-parent}}
                body{{text-align:{value}}} div{{display:contents;direction:{direction}}}
                p{{direction:{opposite};text-align:start;text-align:match-parent}}"
            );
            let sheet = parse_stylesheet(&css, Origin::Author);
            resolve_styles(&mut dom, &[&sheet], Size::new(800., 600.));
            assert_eq!(get_style(&dom, html).text_align, Start, "{css}");
            assert_eq!(get_style(&dom, child).text_align, expected, "{css}");
        }
    }
}

#[test]
fn only_html_list_items_match_the_parent_by_default() {
    use elidex_plugin::TextAlign::{Center, Left, Right, Start};
    for disabled in [false, true] {
        for shadow in [false, true] {
            let (mut dom, root, _, body) = build_simple_dom();
            if disabled {
                dom.world_mut()
                    .insert_one(root, crate::ua::ScriptingDisabled)
                    .unwrap();
            }
            let css = "li{direction:rtl}";
            let parent = if shadow {
                setup_shadow_with_style(&mut dom, body, css)
            } else {
                body
            };
            let mut item = |style: &str| {
                let mut attrs = Attributes::default();
                attrs.set("style", style);
                let li = dom.create_element_ownerless_fixture("li", attrs);
                assert!(dom.append_child(parent, li));
                li
            };
            let normal = item("");
            let foreign = item("");
            let inherited = item("text-align:inherit");
            let author = item("text-align:center");
            let variable = item("--a:match-parent;text-align:var(--a)");
            let missing = item("text-align:var(--missing)");
            dom.world_mut()
                .insert_one(foreign, elidex_ecs::Namespace::Svg)
                .unwrap();
            let sheet = parse_stylesheet(css, Origin::Author);
            for (direction, expected) in [("ltr", Left), ("rtl", Right)] {
                dom.set_attribute(body, "style", format!("direction:{direction}"));
                resolve_styles(&mut dom, &[&sheet], Size::new(800., 600.));
                assert_eq!(get_style(&dom, normal).display, Display::ListItem);
                assert_eq!(get_style(&dom, foreign).display, Display::Inline);
                assert_eq!(
                    get_style(&dom, normal).direction,
                    elidex_plugin::Direction::Rtl
                );
                for (li, align) in [
                    (normal, expected),
                    (foreign, Start),
                    (inherited, Start),
                    (author, Center),
                    (variable, expected),
                    (missing, Start),
                ] {
                    assert_eq!(
                        get_style(&dom, li).text_align,
                        align,
                        "{li:?} shadow={shadow} disabled={disabled} {direction}"
                    );
                }
            }
        }
    }
}
