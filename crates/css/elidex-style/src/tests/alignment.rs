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
