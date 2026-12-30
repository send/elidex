//! `:is()` and `:where()` around the selectors of shadow trees.
use super::*;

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
