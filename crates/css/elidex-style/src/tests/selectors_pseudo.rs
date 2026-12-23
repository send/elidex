use super::*;

// --- M3-3: Selector enhancement integration tests ---

#[test]
fn attr_selector_style_integration() {
    let (mut dom, _root, _html, body) = build_simple_dom();
    let mut attrs = Attributes::default();
    attrs.set("type", "text");
    let input = dom.create_element_ownerless_fixture("input", attrs);
    let div = dom.create_element_ownerless_fixture("div", Attributes::default());
    dom.append_child(body, input);
    dom.append_child(body, div);

    let css = r#"[type="text"] { color: red; }"#;
    let ss = parse_stylesheet(css, Origin::Author);
    resolve_styles(&mut dom, &[&ss], Size::new(1920.0, 1080.0));

    let input_style = get_style(&dom, input);
    assert_eq!(input_style.color, CssColor::RED);
    // div should not be affected.
    let div_style = get_style(&dom, div);
    assert_ne!(div_style.color, CssColor::RED);
}

#[test]
fn adjacent_sibling_style_integration() {
    let (mut dom, _root, _html, body) = build_simple_dom();
    let h1 = dom.create_element_ownerless_fixture("h1", Attributes::default());
    let p = dom.create_element_ownerless_fixture("p", Attributes::default());
    dom.append_child(body, h1);
    dom.append_child(body, p);

    let css = "h1 + p { color: blue; }";
    let ss = parse_stylesheet(css, Origin::Author);
    resolve_styles(&mut dom, &[&ss], Size::new(1920.0, 1080.0));

    let p_style = get_style(&dom, p);
    assert_eq!(p_style.color, CssColor::BLUE);
}

#[test]
fn first_child_style_integration() {
    let (mut dom, _root, _html, body) = build_simple_dom();
    let li1 = dom.create_element_ownerless_fixture("li", Attributes::default());
    let li2 = dom.create_element_ownerless_fixture("li", Attributes::default());
    dom.append_child(body, li1);
    dom.append_child(body, li2);

    // Use background-color (non-inherited) to avoid inheritance leaks.
    let css = "li:first-child { background-color: green; }";
    let ss = parse_stylesheet(css, Origin::Author);
    resolve_styles(&mut dom, &[&ss], Size::new(1920.0, 1080.0));

    let li1_style = get_style(&dom, li1);
    assert_eq!(li1_style.background_color, CssColor::new(0, 128, 0, 255));
    let li2_style = get_style(&dom, li2);
    assert_ne!(li2_style.background_color, CssColor::new(0, 128, 0, 255));
}

#[test]
fn not_selector_style_integration() {
    let (mut dom, _root, _html, body) = build_simple_dom();
    let mut attrs = Attributes::default();
    attrs.set("class", "hidden");
    let hidden = dom.create_element_ownerless_fixture("div", attrs);
    let visible = dom.create_element_ownerless_fixture("div", Attributes::default());
    dom.append_child(body, hidden);
    dom.append_child(body, visible);

    let css = "div:not(.hidden) { color: red; }";
    let ss = parse_stylesheet(css, Origin::Author);
    resolve_styles(&mut dom, &[&ss], Size::new(1920.0, 1080.0));

    let hidden_style = get_style(&dom, hidden);
    assert_ne!(hidden_style.color, CssColor::RED);
    let visible_style = get_style(&dom, visible);
    assert_eq!(visible_style.color, CssColor::RED);
}

#[test]
fn child_first_child_combined_style_integration() {
    let (mut dom, _root, _html, body) = build_simple_dom();
    let ul = dom.create_element_ownerless_fixture("ul", Attributes::default());
    let li1 = dom.create_element_ownerless_fixture("li", Attributes::default());
    let li2 = dom.create_element_ownerless_fixture("li", Attributes::default());
    dom.append_child(body, ul);
    dom.append_child(ul, li1);
    dom.append_child(ul, li2);

    let css = "ul > li:first-child { color: red; }";
    let ss = parse_stylesheet(css, Origin::Author);
    resolve_styles(&mut dom, &[&ss], Size::new(1920.0, 1080.0));

    let li1_style = get_style(&dom, li1);
    assert_eq!(li1_style.color, CssColor::RED);
    let li2_style = get_style(&dom, li2);
    assert_ne!(li2_style.color, CssColor::RED);
}

// --- M3.5-0: Pseudo-element tests ---

#[test]
fn pseudo_before_generates_entity() {
    let (mut dom, _root, _html, body) = build_simple_dom();
    let p = dom.create_element_ownerless_fixture("p", Attributes::default());
    dom.append_child(body, p);

    let css = r#"p::before { content: ">>"; color: red; }"#;
    let ss = parse_stylesheet(css, Origin::Author);
    resolve_styles(&mut dom, &[&ss], Size::new(1920.0, 1080.0));

    // p should have a pseudo-element child.
    let children: Vec<Entity> = dom.children_iter(p).collect();
    let pe = children
        .iter()
        .find(|&&c| dom.world().get::<&PseudoElementMarker>(c).is_ok());
    assert!(pe.is_some(), "pseudo-element entity not found");
    let pe = *pe.unwrap();
    // Check text content.
    let tc = dom.world().get::<&TextContent>(pe).unwrap();
    assert_eq!(tc.0, ">>");
    // Check style.
    let pe_style = get_style(&dom, pe);
    assert_eq!(pe_style.color, CssColor::RED);
}

#[test]
fn pseudo_after_generates_entity() {
    let (mut dom, _root, _html, body) = build_simple_dom();
    let p = dom.create_element_ownerless_fixture("p", Attributes::default());
    dom.append_child(body, p);

    let css = r#"p::after { content: "<<"; }"#;
    let ss = parse_stylesheet(css, Origin::Author);
    resolve_styles(&mut dom, &[&ss], Size::new(1920.0, 1080.0));

    let children: Vec<Entity> = dom.children_iter(p).collect();
    let last = children.last().unwrap();
    assert!(dom.world().get::<&PseudoElementMarker>(*last).is_ok());
    let tc = dom.world().get::<&TextContent>(*last).unwrap();
    assert_eq!(tc.0, "<<");
}

#[test]
fn pseudo_content_none_no_entity() {
    let (mut dom, _root, _html, body) = build_simple_dom();
    let p = dom.create_element_ownerless_fixture("p", Attributes::default());
    dom.append_child(body, p);

    let css = r"p::before { content: none; }";
    let ss = parse_stylesheet(css, Origin::Author);
    resolve_styles(&mut dom, &[&ss], Size::new(1920.0, 1080.0));

    let children: Vec<Entity> = dom.children_iter(p).collect();
    let has_pe = children
        .iter()
        .any(|&c| dom.world().get::<&PseudoElementMarker>(c).is_ok());
    assert!(!has_pe);
}

#[test]
fn pseudo_content_attr() {
    let (mut dom, _root, _html, body) = build_simple_dom();
    let mut attrs = Attributes::default();
    attrs.set("title", "TitleText");
    let p = dom.create_element_ownerless_fixture("p", attrs);
    dom.append_child(body, p);

    let css = r"p::before { content: attr(title); }";
    let ss = parse_stylesheet(css, Origin::Author);
    resolve_styles(&mut dom, &[&ss], Size::new(1920.0, 1080.0));

    let children: Vec<Entity> = dom.children_iter(p).collect();
    let pe = children
        .iter()
        .find(|&&c| dom.world().get::<&PseudoElementMarker>(c).is_ok())
        .unwrap();
    let tc = dom.world().get::<&TextContent>(*pe).unwrap();
    assert_eq!(tc.0, "TitleText");
}

#[test]
fn pseudo_cascade_later_wins() {
    let (mut dom, _root, _html, body) = build_simple_dom();
    let mut attrs = Attributes::default();
    attrs.set("class", "x");
    let p = dom.create_element_ownerless_fixture("p", attrs);
    dom.append_child(body, p);

    let css = r#".x::before { content: "A"; } .x::before { content: "B"; }"#;
    let ss = parse_stylesheet(css, Origin::Author);
    resolve_styles(&mut dom, &[&ss], Size::new(1920.0, 1080.0));

    let children: Vec<Entity> = dom.children_iter(p).collect();
    let pe = children
        .iter()
        .find(|&&c| dom.world().get::<&PseudoElementMarker>(c).is_ok())
        .unwrap();
    let tc = dom.world().get::<&TextContent>(*pe).unwrap();
    assert_eq!(tc.0, "B");
}

#[test]
fn pseudo_re_resolve_removes_old() {
    let (mut dom, _root, _html, body) = build_simple_dom();
    let p = dom.create_element_ownerless_fixture("p", Attributes::default());
    let text = dom.create_text_ownerless_fixture("hello");
    dom.append_child(body, p);
    dom.append_child(p, text);

    let css = r#"p::before { content: ">>"; }"#;
    let ss = parse_stylesheet(css, Origin::Author);
    resolve_styles(&mut dom, &[&ss], Size::new(1920.0, 1080.0));

    // First resolution: one pseudo entity + one text node.
    let pe_count1 = dom
        .children_iter(p)
        .filter(|&c| dom.world().get::<&PseudoElementMarker>(c).is_ok())
        .count();
    assert_eq!(pe_count1, 1);

    // Re-resolve: should still have exactly one PE.
    resolve_styles(&mut dom, &[&ss], Size::new(1920.0, 1080.0));
    let pe_count2 = dom
        .children_iter(p)
        .filter(|&c| dom.world().get::<&PseudoElementMarker>(c).is_ok())
        .count();
    assert_eq!(pe_count2, 1);
}

#[test]
fn pseudo_does_not_affect_normal_element_matching() {
    // Ensure pseudo-element selectors don't affect normal element styling.
    let (mut dom, _root, _html, body) = build_simple_dom();
    let p = dom.create_element_ownerless_fixture("p", Attributes::default());
    dom.append_child(body, p);

    let css = r#"p::before { content: ">>"; color: red; } p { color: blue; }"#;
    let ss = parse_stylesheet(css, Origin::Author);
    resolve_styles(&mut dom, &[&ss], Size::new(1920.0, 1080.0));

    // p itself should be blue, not red.
    let p_style = get_style(&dom, p);
    assert_eq!(p_style.color, CssColor::BLUE);
}

#[test]
fn link_element_gets_link_state() {
    let (mut dom, _root, _html, body) = build_simple_dom();
    let mut attrs = Attributes::default();
    attrs.set("href", "https://example.com");
    let a = dom.create_element_ownerless_fixture("a", attrs);
    dom.append_child(body, a);

    resolve_styles(&mut dom, &[], Size::new(1920.0, 1080.0));

    let state = dom
        .world()
        .get::<&ElementState>(a)
        .ok()
        .map(|s| *s)
        .unwrap_or_default();
    assert!(state.contains(ElementState::LINK));
}

#[test]
fn svg_link_by_xlink_href_gets_link_state() {
    for svg in [true, false] {
        let (mut dom, _root, _html, body) = build_simple_dom();
        let mut attrs = Attributes::default();
        attrs.set("xlink:href", "https://example.com");
        let a = dom.create_element_ownerless_fixture("a", attrs);
        if svg {
            dom.world_mut().insert_one(a, Namespace::Svg).unwrap();
        }
        dom.append_child(body, a);

        resolve_styles(&mut dom, &[], Size::new(1920.0, 1080.0));

        let state = dom.world().get::<&ElementState>(a).map(|s| *s);
        assert_eq!(state.is_ok_and(|s| s.contains(ElementState::LINK)), svg);
    }
}

#[test]
fn ua_link_gets_blue_color() {
    let (mut dom, _root, _html, body) = build_simple_dom();
    let mut attrs = Attributes::default();
    attrs.set("href", "https://example.com");
    let a = dom.create_element_ownerless_fixture("a", attrs);
    let text = dom.create_text_ownerless_fixture("Link");
    dom.append_child(body, a);
    dom.append_child(a, text);

    resolve_styles(&mut dom, &[], Size::new(1920.0, 1080.0));

    let style = get_style(&dom, a);
    // UA a:link color is #0000ee = rgb(0, 0, 238)
    assert_eq!(style.color, CssColor::new(0, 0, 238, 255));
}

#[test]
fn pseudo_before_after_full_pipeline() {
    // Full pipeline: parse CSS -> resolve styles -> verify pseudo entities.
    let (mut dom, _root, _html, body) = build_simple_dom();
    let p = dom.create_element_ownerless_fixture("p", Attributes::default());
    let text = dom.create_text_ownerless_fixture("Hello");
    dom.append_child(body, p);
    dom.append_child(p, text);

    let css =
        "p::before { content: \">> \"; color: red; } p::after { content: \" <<\"; color: blue; }";
    let ss = parse_stylesheet(css, Origin::Author);
    resolve_styles(&mut dom, &[&ss], Size::new(1920.0, 1080.0));

    let children = dom.children(p);
    // Should have: ::before PE, text node, ::after PE = 3 children
    assert_eq!(
        children.len(),
        3,
        "expected 3 children (::before, text, ::after)"
    );

    // First child: ::before
    let before_pe = children[0];
    assert!(dom.world().get::<&PseudoElementMarker>(before_pe).is_ok());
    let before_tc = dom.world().get::<&TextContent>(before_pe).unwrap();
    assert_eq!(before_tc.0, ">> ");
    let before_style = get_style(&dom, before_pe);
    assert_eq!(before_style.color, CssColor::new(255, 0, 0, 255));

    // Last child: ::after
    let after_pe = children[2];
    assert!(dom.world().get::<&PseudoElementMarker>(after_pe).is_ok());
    let after_tc = dom.world().get::<&TextContent>(after_pe).unwrap();
    assert_eq!(after_tc.0, " <<");
    let after_style = get_style(&dom, after_pe);
    assert_eq!(after_style.color, CssColor::new(0, 0, 255, 255));

    // Middle child: original text node (no PseudoElementMarker)
    let text_node = children[1];
    assert!(dom.world().get::<&PseudoElementMarker>(text_node).is_err());
}

#[test]
fn hover_pseudo_class_applies_style() {
    use elidex_ecs::ElementState as DomState;
    let (mut dom, _root, _html, body) = build_simple_dom();
    let div = dom.create_element_ownerless_fixture("div", Attributes::default());
    dom.append_child(body, div);

    let css = "div { color: black; } div:hover { color: red; }";
    let ss = parse_stylesheet(css, Origin::Author);

    // Without hover: color is black.
    resolve_styles(&mut dom, &[&ss], Size::new(1920.0, 1080.0));
    let style_no_hover = get_style(&dom, div);
    assert_eq!(style_no_hover.color, CssColor::new(0, 0, 0, 255));

    // Set hover state and re-resolve.
    let mut state = DomState::default();
    state.insert(DomState::HOVER);
    dom.world_mut().insert_one(div, state);
    resolve_styles(&mut dom, &[&ss], Size::new(1920.0, 1080.0));

    let style_hover = get_style(&dom, div);
    assert_eq!(style_hover.color, CssColor::new(255, 0, 0, 255));
}

#[test]
fn pseudo_content_var_resolution() {
    let (mut dom, _root, _html, body) = build_simple_dom();
    let p = dom.create_element_ownerless_fixture("p", Attributes::default());
    let text = dom.create_text_ownerless_fixture("Hello");
    dom.append_child(body, p);
    dom.append_child(p, text);

    let css = r#":root { --icon: ">>"; } p::before { content: var(--icon); }"#;
    let ss = parse_stylesheet(css, Origin::Author);
    resolve_styles(&mut dom, &[&ss], Size::new(1920.0, 1080.0));

    // The ::before pseudo-element should have content from var(--icon).
    let children = dom.children(p);
    let pe_children: Vec<_> = children
        .iter()
        .filter(|&&c| dom.world().get::<&PseudoElementMarker>(c).is_ok())
        .collect();
    assert_eq!(pe_children.len(), 1, "expected 1 pseudo-element");
    let tc = dom.world().get::<&TextContent>(*pe_children[0]).unwrap();
    assert_eq!(tc.0, ">>");
}

#[test]
fn hover_pseudo_element_combined() {
    use elidex_ecs::ElementState as DomState;
    let (mut dom, _root, _html, body) = build_simple_dom();
    let div = dom.create_element_ownerless_fixture("div", Attributes::default());
    let text = dom.create_text_ownerless_fixture("Hello");
    dom.append_child(body, div);
    dom.append_child(div, text);

    let css = r#"div:hover::before { content: ">>"; color: green; }"#;
    let ss = parse_stylesheet(css, Origin::Author);

    // Without hover: no pseudo-element generated.
    resolve_styles(&mut dom, &[&ss], Size::new(1920.0, 1080.0));
    let children = dom.children(div);
    let pe_count = children
        .iter()
        .filter(|&&c| dom.world().get::<&PseudoElementMarker>(c).is_ok())
        .count();
    assert_eq!(pe_count, 0, "no PE without hover");

    // Set hover and re-resolve.
    let mut state = DomState::default();
    state.insert(DomState::HOVER);
    dom.world_mut().insert_one(div, state);
    resolve_styles(&mut dom, &[&ss], Size::new(1920.0, 1080.0));

    let children = dom.children(div);
    let pe_children: Vec<_> = children
        .iter()
        .filter(|&&c| dom.world().get::<&PseudoElementMarker>(c).is_ok())
        .collect();
    assert_eq!(pe_children.len(), 1, "1 PE with hover");
    let tc = dom.world().get::<&TextContent>(*pe_children[0]).unwrap();
    assert_eq!(tc.0, ">>");
    let pe_style = get_style(&dom, *pe_children[0]);
    assert_eq!(pe_style.color, CssColor::new(0, 128, 0, 255));
}

#[test]
fn pseudo_class_admission_discards_only_the_invalid_rule() {
    for (selector, count, background) in [
        ("span:first-child, :x-unknown", 2, CssColor::WHITE),
        ("span:first-child:not(:x-unknown)", 2, CssColor::WHITE),
        (":x-unknown, span:first-child", 2, CssColor::WHITE),
        ("span.probe:x-unknown", 2, CssColor::WHITE),
        ("span:only-of-type, :x-unknown", 2, CssColor::WHITE),
        ("span:only-of-type:not(:x-unknown)", 2, CssColor::WHITE),
        (
            "span:first-child, span:nth-of-type(2 of .x)",
            2,
            CssColor::WHITE,
        ),
        (
            "span:nth-last-of-type(n+), span:first-child",
            2,
            CssColor::WHITE,
        ),
        ("span.probe:nth-of-type(1 extra)", 2, CssColor::WHITE),
        ("span:not(:nth-last-of-type(2 of span))", 2, CssColor::WHITE),
        ("span:nth-of-type(1), :x-unknown", 2, CssColor::WHITE),
        (
            "span:nth-last-of-type(1):not(:x-unknown)",
            2,
            CssColor::WHITE,
        ),
        (
            "span, :nth-child(2 of .probe, :x-unknown)",
            2,
            CssColor::WHITE,
        ),
        (
            ":nth-last-child(2 of :x-unknown, .probe), span",
            2,
            CssColor::WHITE,
        ),
        ("span.probe:nth-child(1 of .probe,)", 2, CssColor::WHITE),
        ("span:not(:nth-child(1 of ::after))", 2, CssColor::WHITE),
        ("span:nth-child(1 of .probe, :host)", 3, CssColor::RED),
        ("span:nth-last-child(1 of .probe)", 3, CssColor::RED),
        ("span:nth-of-type(1)", 3, CssColor::RED),
        ("span:nth-last-of-type(odd)", 3, CssColor::RED),
        ("span:nth-of-type(0)", 3, CssColor::WHITE),
        ("span:only-of-type", 3, CssColor::RED),
        ("span:only-of-type:not(.absent)", 3, CssColor::RED),
        ("span:first-child", 3, CssColor::RED),
        ("span:first-child:not(.absent)", 3, CssColor::RED),
        ("span:first-child:not(.probe)", 3, CssColor::WHITE),
    ] {
        let (mut dom, _root, _html, body) = build_simple_dom();
        let div = dom.create_element_ownerless_fixture("div", Attributes::default());
        let mut attrs = Attributes::default();
        attrs.set("class", "probe");
        let span = dom.create_element_ownerless_fixture("span", attrs);
        dom.append_child(body, div);
        dom.append_child(div, span);
        let css = format!("* {{ background-color: white }} {selector} {{ background-color: red }} span {{ color: blue }}");
        let ss = parse_stylesheet(&css, Origin::Author);
        resolve_styles(&mut dom, &[&ss], Size::new(800.0, 600.0));
        let style = get_style(&dom, span);
        assert_eq!(ss.rules.len(), count, "{selector}");
        assert_eq!(ss.rules.last().unwrap().selector_text.trim(), "span");
        assert_eq!(style.color, CssColor::BLUE, "{selector}");
        assert_eq!(style.background_color, background, "{selector}");
    }
}

#[test]
fn typed_endpoints_cascade_and_non_subject_compounds() {
    let (mut dom, _root, _html, body) = build_simple_dom();
    let mut attrs = Attributes::default();
    attrs.set("class", "x");
    let span = dom.create_element_ownerless_fixture("span", attrs);
    assert!(dom.append_child(body, span));
    let typed = "span:only-of-type {color:red}";
    let class = "span.x {color:blue}";
    let both = "span:first-of-type:last-of-type {color:red}";
    for (css, expected) in [
        (format!("{typed} {class}"), CssColor::BLUE),
        (format!("{class} {typed}"), CssColor::RED),
        (format!("{both} {typed} {class}"), CssColor::RED),
    ] {
        let sheet = parse_stylesheet(&css, Origin::Author);
        resolve_styles(&mut dom, &[&sheet], Size::new(800.0, 600.0));
        assert_eq!(get_style(&dom, span).color, expected, "{css}");
    }
    let other = dom.create_element_ownerless_fixture("span", Attributes::default());
    let [left, right] = [span, other].map(|parent| {
        let child = dom.create_element_ownerless_fixture("i", Attributes::default());
        assert!(dom.append_child(parent, child));
        child
    });
    assert!(dom.append_child(body, other));
    let sheet = parse_stylesheet(
        "span:first-of-type > i { color: red } span:not(:first-of-type) > i { color: blue }",
        Origin::Author,
    );
    for (first, last) in [(left, right), (right, left)] {
        resolve_styles(&mut dom, &[&sheet], Size::new(800.0, 600.0));
        assert_eq!(get_style(&dom, first).color, CssColor::RED);
        assert_eq!(get_style(&dom, last).color, CssColor::BLUE);
        if first == left {
            assert!(dom.insert_before(body, other, span));
        }
    }
}

#[test]
fn typed_positions_cascade_in_both_directions() {
    let (mut dom, _, _, body) = build_simple_dom();
    let mut attrs = Attributes::default();
    attrs.set("class", "x");
    let span = dom.create_element_ownerless_fixture("span", attrs);
    let inner = dom.create_element_ownerless_fixture("i", Attributes::default());
    assert!(dom.append_child(body, span));
    assert!(dom.append_child(span, inner));
    for name in ["nth-of-type", "nth-last-of-type"] {
        let typed = format!("span:{name}(1) {{color:red}}");
        let class = "span.x {color:blue}";
        let stronger = "span:nth-of-type(1):nth-last-of-type(1) {color:red}";
        for (rules, expected) in [
            (format!("{typed} {class}"), CssColor::BLUE),
            (format!("{class} {typed}"), CssColor::RED),
            (format!("{stronger} {class}"), CssColor::RED),
        ] {
            let css = format!("{rules} span:{name}(1) > i {{background-color:blue}}");
            let sheet = parse_stylesheet(&css, Origin::Author);
            resolve_styles(&mut dom, &[&sheet], Size::new(800.0, 600.0));
            assert_eq!(get_style(&dom, span).color, expected, "{css}");
            assert_eq!(
                get_style(&dom, inner).background_color,
                CssColor::BLUE,
                "{css}"
            );
        }
    }
}

#[test]
fn typed_positions_use_independent_namespace_populations() {
    use elidex_ecs::{Namespace, NewNodeOwner};
    let (mut dom, _, _, body) = build_simple_dom();
    let mut create = |name: &str, ns| {
        let node = dom.create_element_ns(
            name,
            ns,
            Attributes::default(),
            NewNodeOwner::ownerless_fixture(),
        );
        assert!(dom.append_child(body, node));
        node
    };
    let mut boundaries = Vec::new();
    for ns in [Namespace::Html, Namespace::Svg, Namespace::MathMl] {
        let first = create("span", ns);
        for _ in 0..98 {
            create("span", ns);
        }
        boundaries.push((first, create("span", ns)));
    }
    for _ in 0..40 {
        create("div", Namespace::Svg);
        create("item", Namespace::MathMl);
    }
    let isolated = [
        create("div", Namespace::Html),
        create("item", Namespace::Svg),
    ];
    let sheet = parse_stylesheet(
        ":nth-of-type(100) {color:green}
         :nth-last-of-type(100) {background-color:blue}
         :nth-of-type(1):nth-last-of-type(1) {color:red}",
        Origin::Author,
    );
    resolve_styles(&mut dom, &[&sheet], Size::new(800.0, 600.0));
    let [forward, reverse, single] = [
        ":nth-of-type(100)",
        ":nth-last-of-type(100)",
        ":nth-of-type(1):nth-last-of-type(1)",
    ]
    .map(|s| elidex_css::parse_selector_from_str(s).unwrap().remove(0));
    for (first, last) in boundaries {
        assert!(forward.matches(last, &dom));
        assert!(reverse.matches(first, &dom));
        assert_eq!(get_style(&dom, last).color, CssColor::new(0, 128, 0, 255));
        assert_eq!(get_style(&dom, first).background_color, CssColor::BLUE);
    }
    for node in isolated {
        assert!(single.matches(node, &dom));
        assert_eq!(get_style(&dom, node).color, CssColor::RED);
    }
}

#[test]
fn child_positions_use_maximum_filter_specificity_once() {
    let (mut dom, _, _, body) = build_simple_dom();
    let [_, target, _] = ["hit", "hit target", "hit"].map(|class| {
        let mut attrs = Attributes::default();
        attrs.set("class", class);
        let child = dom.create_element_ownerless_fixture("span", attrs);
        assert!(dom.append_child(body, child));
        child
    });
    let inner = dom.create_element_ownerless_fixture("i", Attributes::default());
    assert!(dom.append_child(target, inner));
    for name in ["nth-child", "nth-last-child"] {
        let class = ".hit.target {color:blue}";
        let simple = format!(":{name}(2 of .hit)");
        let strong = format!(":{name}(2 of .hit, #absent)");
        for (rules, expected) in [
            (format!("{strong} {{color:red}} {class}"), CssColor::RED),
            (format!("{simple} {{color:red}} {class}"), CssColor::BLUE),
            (format!("{class} {simple} {{color:red}}"), CssColor::RED),
            (
                format!("{simple}, #absent {{color:red}} {class}"),
                CssColor::BLUE,
            ),
        ] {
            let css = format!("{rules} {simple} > i {{background-color:blue}}");
            let sheet = parse_stylesheet(&css, Origin::Author);
            resolve_styles(&mut dom, &[&sheet], Size::new(800.0, 600.0));
            assert_eq!(get_style(&dom, target).color, expected, "{css}");
            assert_eq!(
                get_style(&dom, inner).background_color,
                CssColor::BLUE,
                "{css}"
            );
        }
    }
}
#[test]
fn child_positions_parent_search_positive_control() {
    parent_search_control(":nth-child(odd of :nth-child(257) ~ div > span + span)");
}

#[test]
fn selector_is_parent_search_positive_control() {
    parent_search_control(":nth-child(odd of :is(:nth-child(257) ~ div > span + span))");
}

#[test]
fn selector_where_parent_search_positive_control() {
    parent_search_control(":nth-child(odd of :where(:nth-child(257) ~ div > span + span))");
}

fn parent_search_control(css: &str) {
    for width in [32usize, 64, 128, 256] {
        let (mut dom, _, _, body) = build_simple_dom();
        let mut parent = body;
        for _ in 0..width {
            parent = dom.create_element_ownerless_fixture("div", Attributes::default());
            assert!(dom.append_child(body, parent));
        }
        let nodes: Vec<_> = (0..width)
            .map(|_| {
                let span = dom.create_element_ownerless_fixture("span", Attributes::default());
                assert!(dom.append_child(parent, span));
                span
            })
            .collect();
        let sheet = parse_stylesheet(&format!("div > span{css} {{color:red}}"), Origin::Author);
        let size = Size::new(800., 600.);
        let colors = |dom: &EcsDom| {
            nodes
                .iter()
                .map(|&node| get_style(dom, node).color)
                .collect::<Vec<_>>()
        };
        resolve_styles(&mut dom, &[&sheet], size);
        let initial = colors(&dom);
        assert!(!initial.contains(&CssColor::RED));

        // Keep the sheet and span identities. Make the parent the 258th
        // element so that the 257th div precedes it.
        let mut added = Vec::new();
        for _ in width..258 {
            let div = dom.create_element_ownerless_fixture("div", Attributes::default());
            assert!(dom.insert_before(body, div, parent));
            added.push(div);
        }
        resolve_styles(&mut dom, &[&sheet], size);
        let positive = colors(&dom);
        for (i, &color) in positive.iter().enumerate() {
            assert_eq!(
                color,
                if i % 2 == 1 {
                    CssColor::RED
                } else {
                    initial[i]
                },
                "width {width} index {i}"
            );
        }
        for div in added {
            assert!(dom.remove_child(body, div));
        }
        resolve_styles(&mut dom, &[&sheet], size);
        let restored = colors(&dom);
        assert_eq!(restored, initial);
        let red = |values: &[CssColor]| {
            values
                .iter()
                .filter(|&&color| color == CssColor::RED)
                .count()
        };
        println!(
            "CONTROL m={width} css={css} spans={width} parent={width}/258/{width} red={}/{}/{}",
            red(&initial),
            red(&positive),
            red(&restored)
        );
    }
}

#[test]
fn selector_where_cascade_and_outer_list() {
    let (mut dom, _, _, body) = build_simple_dom();
    let mut attrs = Attributes::default();
    attrs.set("class", "hit");
    let node = dom.create_element_ownerless_fixture("span", attrs);
    assert!(dom.append_child(body, node));
    for (selector, competitor, green_first, wins) in [
        (":where(.hit,#absent)", ".hit", false, false),
        (":is(.hit,#absent)", ".hit", true, true),
        (":is(:where(#absent,.hit),span)", ".hit", false, false),
        (":where(:is(#absent,.hit))", "*", true, false),
        (":where(:is(#absent,.hit))", "*", false, true),
        (".hit:where(#absent,span)", ".hit", false, true),
        (".hit:where(#absent,span)", ".hit", true, false),
        (":nth-child(1 of :where(#absent,.hit))", ".hit", true, false),
        (
            ":nth-last-child(1 of :is(#absent,.hit))",
            ".hit",
            true,
            true,
        ),
        (":is(:where(.hit),#id:unknown)", ".hit", false, false),
        (":where(.hit),#absent", ".hit", false, false),
    ] {
        let green = format!("{selector} {{background-color:green}}");
        let red = format!("{competitor} {{background-color:red}}");
        let css = if green_first {
            format!("{green} {red}")
        } else {
            format!("{red} {green}")
        };
        let sheet = parse_stylesheet(&css, Origin::Author);
        for present in [false, true] {
            if present {
                dom.set_attribute(node, "id", "absent");
            } else {
                dom.remove_attribute(node, "id");
            }
            resolve_styles(&mut dom, &[&sheet], Size::new(800., 600.));
            let expected = if wins || (present && selector == ":where(.hit),#absent") {
                CssColor::new(0, 128, 0, 255)
            } else {
                CssColor::RED
            };
            assert_eq!(
                get_style(&dom, node).background_color,
                expected,
                "{css} {present}"
            );
        }
    }
}

#[test]
fn selector_is_maximum_and_outer_lists() {
    let (mut dom, _, _, body) = build_simple_dom();
    let [_, target, _] = ["hit", "hit target", "hit"].map(|class| {
        let mut attrs = Attributes::default();
        attrs.set("class", class);
        let child = dom.create_element_ownerless_fixture("span", attrs);
        assert!(dom.append_child(body, child));
        child
    });
    for (s, expected) in [
        (":is(.hit,#absent)", CssColor::RED),
        (":is(.hit,#bad:unknown)", CssColor::BLUE),
        (".hit,#absent", CssColor::BLUE),
        (":is(.hit,.target)", CssColor::BLUE),
        (":nth-child(2 of :is(.hit,.target,#absent))", CssColor::RED),
        (
            ":nth-last-child(2 of :is(.hit,.target,#absent))",
            CssColor::RED,
        ),
    ] {
        let css = format!("{s} {{color:red}} .hit {{color:blue}}");
        let sheet = parse_stylesheet(&css, Origin::Author);
        resolve_styles(&mut dom, &[&sheet], Size::new(800.0, 600.0));
        assert_eq!(get_style(&dom, target).color, expected, "{css}");
    }
}

#[test]
fn selector_is_and_selector_where_outer_pseudo_and_document_host_alternative() {
    for function in [":is(", ":where("] {
        let (mut dom, _, _, body) = build_simple_dom();
        let mut attrs = Attributes::default();
        attrs.set("class", "hit other");
        let node = dom.create_element_ownerless_fixture("span", attrs);
        assert!(dom.append_child(body, node));
        let sheet = parse_stylesheet(
            &r#"
       :is(:host,.hit) {background-color:red}
       .hit.other {color:blue}
       :is(.hit,.other) {color:red}
       :is(.hit,::slotted(*))::before {content:"ok"}
    "#
            .replace(":is(", function),
            Origin::Author,
        );
        resolve_styles(&mut dom, &[&sheet], Size::new(800.0, 600.0));
        assert_eq!(get_style(&dom, node).background_color, CssColor::RED);
        assert_eq!(get_style(&dom, node).color, CssColor::BLUE);
        let children: Vec<_> = dom.children_iter(node).collect();
        assert_eq!(children.len(), 1);
        assert_eq!(
            dom.world().get::<&TextContent>(children[0]).unwrap().0,
            "ok"
        );
    }
}
