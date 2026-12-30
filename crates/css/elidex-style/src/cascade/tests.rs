use super::*;
use elidex_css::media::{MediaEnvironment, Medium};
use elidex_css::parse_stylesheet;
use elidex_ecs::Attributes;
use elidex_plugin::CssColor;

fn resolved(entries: &[CascadeEntry]) -> std::collections::HashMap<String, CssValue> {
    let winners =
        crate::resolve::resolve_candidates(entries, &elidex_plugin::ComputedStyle::default());
    winners
        .ordinary()
        .into_iter()
        .map(|(k, v)| (k.to_owned(), v.clone()))
        .collect()
}

fn ordinary_winners(
    entity: Entity,
    dom: &EcsDom,
    sheets: &[&Stylesheet],
    inline: &[Declaration],
    hints: &[Declaration],
    shadow: &ShadowCascade,
    media: &MediaEnvironment,
) -> std::collections::HashMap<String, CssValue> {
    resolved(&collect_and_cascade(
        entity,
        dom,
        ElementSheets::document(sheets),
        inline,
        hints,
        shadow,
        media,
    ))
}

/// Default `@media` environment for cascade tests (no `@media` rules ⇒ the gate
/// is a no-op; every rule is unconditional).
fn test_env() -> MediaEnvironment {
    MediaEnvironment::default()
}

fn elem(dom: &mut EcsDom, tag: &str) -> Entity {
    dom.create_element_ownerless_fixture(tag, Attributes::default())
}

fn elem_with_attrs(dom: &mut EcsDom, tag: &str, attrs: Attributes) -> Entity {
    dom.create_element_ownerless_fixture(tag, attrs)
}

/// Setup a DOM with a document root and a single element child.
#[allow(unused_must_use)]
fn setup_with_element(tag: &str) -> (EcsDom, Entity, Entity) {
    let mut dom = EcsDom::new();
    let root = dom.create_document_root();
    let el = elem(&mut dom, tag);
    dom.append_child(root, el);
    (dom, root, el)
}

/// Setup a DOM with a document root, a div shadow host, and an open shadow root.
#[allow(unused_must_use)]
fn setup_shadow_host() -> (EcsDom, Entity) {
    let mut dom = EcsDom::new();
    let root = dom.create_document_root();
    let host = elem(&mut dom, "div");
    dom.append_child(root, host);
    dom.attach_shadow(host, elidex_ecs::ShadowRootMode::Open);
    (dom, host)
}

#[test]
fn single_declaration_wins() {
    let (dom, _, div) = setup_with_element("div");
    let ss = parse_stylesheet("div { color: red; }", Origin::Author);
    let sheets: Vec<&Stylesheet> = vec![&ss];
    let winners = ordinary_winners(
        div,
        &dom,
        &sheets,
        &[],
        &[],
        &ShadowCascade::default(),
        &test_env(),
    );
    assert_eq!(winners.get("color"), Some(&CssValue::Color(CssColor::RED)));
}

#[test]
#[allow(unused_must_use)]
fn specificity_wins() {
    let mut dom = EcsDom::new();
    let root = dom.create_document_root();
    let mut attrs = Attributes::default();
    attrs.set("class", "highlight");
    let div = elem_with_attrs(&mut dom, "div", attrs);
    dom.append_child(root, div);

    let css = "div { color: red; } .highlight { color: blue; }";
    let ss = parse_stylesheet(css, Origin::Author);
    let sheets: Vec<&Stylesheet> = vec![&ss];
    let winners = ordinary_winners(
        div,
        &dom,
        &sheets,
        &[],
        &[],
        &ShadowCascade::default(),
        &test_env(),
    );
    assert_eq!(winners.get("color"), Some(&CssValue::Color(CssColor::BLUE)));
}

#[test]
#[allow(unused_must_use)]
fn source_order_tiebreak() {
    let mut dom = EcsDom::new();
    let root = dom.create_document_root();
    let div = elem(&mut dom, "div");
    dom.append_child(root, div);

    let css = "div { color: red; } div { color: blue; }";
    let ss = parse_stylesheet(css, Origin::Author);
    let sheets: Vec<&Stylesheet> = vec![&ss];
    let winners = ordinary_winners(
        div,
        &dom,
        &sheets,
        &[],
        &[],
        &ShadowCascade::default(),
        &test_env(),
    );
    assert_eq!(winners.get("color"), Some(&CssValue::Color(CssColor::BLUE)));
}

#[test]
#[allow(unused_must_use)]
fn important_beats_normal() {
    let mut dom = EcsDom::new();
    let root = dom.create_document_root();
    let div = elem(&mut dom, "div");
    dom.append_child(root, div);

    let css = "div { color: red !important; } div { color: blue; }";
    let ss = parse_stylesheet(css, Origin::Author);
    let sheets: Vec<&Stylesheet> = vec![&ss];
    let winners = ordinary_winners(
        div,
        &dom,
        &sheets,
        &[],
        &[],
        &ShadowCascade::default(),
        &test_env(),
    );
    assert_eq!(winners.get("color"), Some(&CssValue::Color(CssColor::RED)));
}

#[test]
#[allow(unused_must_use)]
fn ua_important_beats_author_important() {
    let mut dom = EcsDom::new();
    let root = dom.create_document_root();
    let div = elem(&mut dom, "div");
    dom.append_child(root, div);

    let ua = parse_stylesheet("div { color: green !important; }", Origin::UserAgent);
    let author = parse_stylesheet("div { color: red !important; }", Origin::Author);
    let sheets: Vec<&Stylesheet> = vec![&ua, &author];
    let winners = ordinary_winners(
        div,
        &dom,
        &sheets,
        &[],
        &[],
        &ShadowCascade::default(),
        &test_env(),
    );
    assert_eq!(
        winners.get("color"),
        Some(&CssValue::Color(CssColor::GREEN))
    );
}

#[test]
#[allow(unused_must_use)]
fn inline_beats_selector() {
    let mut dom = EcsDom::new();
    let root = dom.create_document_root();
    let mut attrs = Attributes::default();
    attrs.set("style", "color: blue");
    let div = elem_with_attrs(&mut dom, "div", attrs);
    dom.append_child(root, div);

    let ss = parse_stylesheet("div { color: red; }", Origin::Author);
    let sheets: Vec<&Stylesheet> = vec![&ss];
    let inline = get_inline_declarations(div, &dom);
    let winners = ordinary_winners(
        div,
        &dom,
        &sheets,
        &inline,
        &[],
        &ShadowCascade::default(),
        &test_env(),
    );
    assert_eq!(winners.get("color"), Some(&CssValue::Color(CssColor::BLUE)));
}

#[test]
#[allow(unused_must_use)]
fn important_inline_is_strongest_author() {
    let mut dom = EcsDom::new();
    let root = dom.create_document_root();
    let mut attrs = Attributes::default();
    attrs.set("style", "color: blue !important");
    attrs.set("class", "highlight");
    attrs.set("id", "main");
    let div = elem_with_attrs(&mut dom, "div", attrs);
    dom.append_child(root, div);

    let css = "#main { color: red !important; }";
    let ss = parse_stylesheet(css, Origin::Author);
    let sheets: Vec<&Stylesheet> = vec![&ss];
    let inline = get_inline_declarations(div, &dom);
    let winners = ordinary_winners(
        div,
        &dom,
        &sheets,
        &inline,
        &[],
        &ShadowCascade::default(),
        &test_env(),
    );
    assert_eq!(winners.get("color"), Some(&CssValue::Color(CssColor::BLUE)));
}

#[test]
#[allow(unused_must_use)]
fn independent_property_resolution() {
    let mut dom = EcsDom::new();
    let root = dom.create_document_root();
    let mut attrs = Attributes::default();
    attrs.set("class", "highlight");
    let div = elem_with_attrs(&mut dom, "div", attrs);
    dom.append_child(root, div);

    let css = r"
        .highlight { color: red; display: block; }
        div { color: blue; }
    ";
    let ss = parse_stylesheet(css, Origin::Author);
    let sheets: Vec<&Stylesheet> = vec![&ss];
    let winners = ordinary_winners(
        div,
        &dom,
        &sheets,
        &[],
        &[],
        &ShadowCascade::default(),
        &test_env(),
    );
    // color: .highlight (class specificity) beats div (tag specificity)
    assert_eq!(winners.get("color"), Some(&CssValue::Color(CssColor::RED)));
    // display: only .highlight declares it
    assert_eq!(
        winners.get("display"),
        Some(&CssValue::Keyword("block".to_string()))
    );
}

#[test]
#[allow(unused_must_use)]
fn no_matching_rules_empty_winners() {
    let mut dom = EcsDom::new();
    let root = dom.create_document_root();
    let div = elem(&mut dom, "div");
    dom.append_child(root, div);

    let ss = parse_stylesheet("p { color: red; }", Origin::Author);
    let sheets: Vec<&Stylesheet> = vec![&ss];
    let winners = ordinary_winners(
        div,
        &dom,
        &sheets,
        &[],
        &[],
        &ShadowCascade::default(),
        &test_env(),
    );
    assert!(winners.is_empty());
}

#[test]
#[allow(unused_must_use)]
fn author_normal_beats_ua_normal() {
    let mut dom = EcsDom::new();
    let root = dom.create_document_root();
    let div = elem(&mut dom, "div");
    dom.append_child(root, div);

    let ua = parse_stylesheet("div { color: green; }", Origin::UserAgent);
    let author = parse_stylesheet("div { color: red; }", Origin::Author);
    let sheets: Vec<&Stylesheet> = vec![&ua, &author];
    let winners = ordinary_winners(
        div,
        &dom,
        &sheets,
        &[],
        &[],
        &ShadowCascade::default(),
        &test_env(),
    );
    assert_eq!(winners.get("color"), Some(&CssValue::Color(CssColor::RED)));
}

// --- Presentational hint (extra_declarations) cascade priority tests ---

#[test]
#[allow(unused_must_use)]
fn extra_decl_beats_ua_rule() {
    let mut dom = EcsDom::new();
    let root = dom.create_document_root();
    let div = elem(&mut dom, "div");
    dom.append_child(root, div);

    let ua = parse_stylesheet("div { color: green; }", Origin::UserAgent);
    let sheets: Vec<&Stylesheet> = vec![&ua];
    let hints = [Declaration::new("color", CssValue::Color(CssColor::BLUE))];
    let winners = ordinary_winners(
        div,
        &dom,
        &sheets,
        &[],
        &hints,
        &ShadowCascade::default(),
        &test_env(),
    );
    assert_eq!(winners.get("color"), Some(&CssValue::Color(CssColor::BLUE)));
}

#[test]
#[allow(unused_must_use)]
fn extra_decl_loses_to_author_selector() {
    let mut dom = EcsDom::new();
    let root = dom.create_document_root();
    let div = elem(&mut dom, "div");
    dom.append_child(root, div);

    let author = parse_stylesheet("div { color: red; }", Origin::Author);
    let sheets: Vec<&Stylesheet> = vec![&author];
    let hints = [Declaration::new("color", CssValue::Color(CssColor::BLUE))];
    let winners = ordinary_winners(
        div,
        &dom,
        &sheets,
        &[],
        &hints,
        &ShadowCascade::default(),
        &test_env(),
    );
    assert_eq!(winners.get("color"), Some(&CssValue::Color(CssColor::RED)));
}

#[test]
#[allow(unused_must_use)]
fn outer_context_beats_inner_context() {
    let mut dom = EcsDom::new();
    let root = dom.create_document_root();
    let div = elem(&mut dom, "div");
    dom.append_child(root, div);

    // Inner context rule (high specificity).
    let inner = parse_stylesheet("#special.important { color: blue; }", Origin::Author);
    // Outer context rule (low specificity).
    let outer = parse_stylesheet("div { color: red; }", Origin::Author);

    let mut entries: Vec<CascadeEntry> = Vec::new();

    // Simulate rules from the inner shadow tree.
    let mut inner_attrs = Attributes::default();
    inner_attrs.set("id", "special");
    inner_attrs.set("class", "important");
    let inner_div = elem_with_attrs(&mut dom, "div", inner_attrs);
    dom.append_child(root, inner_div);

    let inner_sheets: Vec<&Stylesheet> = vec![&inner];
    let outer_sheets: Vec<&Stylesheet> = vec![&outer];
    collect_matching_rules(
        &mut entries,
        inner_div,
        &dom,
        ElementSheets::document(&inner_sheets),
        None,
        1,
        &test_env(),
    );
    collect_matching_rules(
        &mut entries,
        inner_div,
        &dom,
        ElementSheets::document(&outer_sheets),
        None,
        0,
        &test_env(),
    );

    let winners = resolved(&entries);

    // Outer context (div { color: red }) wins over inner context
    // despite lower specificity.
    assert_eq!(winners.get("color"), Some(&CssValue::Color(CssColor::RED)));
}

#[test]
fn host_selector_skipped_in_outer_context() {
    let (dom, host) = setup_shadow_host();

    // :host selector in outer stylesheet should be skipped.
    let outer_with_host = parse_stylesheet(":host { color: red; }", Origin::Author);
    let sheets: Vec<&Stylesheet> = vec![&outer_with_host];
    let winners = ordinary_winners(
        host,
        &dom,
        &sheets,
        &[],
        &[],
        &ShadowCascade::default(),
        &test_env(),
    );

    // :host in outer context should not match.
    assert!(!winners.contains_key("color"));
}

#[test]
fn shadow_cascade_host_participates() {
    let (dom, host) = setup_shadow_host();

    let shadow_sheet = parse_stylesheet(":host { color: blue; }", Origin::Author);
    let winners = ordinary_winners(
        host,
        &dom,
        &[],
        &[],
        &[],
        &ShadowCascade {
            host: Some(&shadow_sheet),
            slots: &[],
        },
        &test_env(),
    );

    assert_eq!(winners.get("color"), Some(&CssValue::Color(CssColor::BLUE)));
}

#[test]
#[allow(unused_must_use)]
fn shadow_cascade_slotted_participates() {
    let mut dom = EcsDom::new();
    let root = dom.create_document_root();
    let host = elem(&mut dom, "div");
    dom.append_child(root, host);

    let p = elem(&mut dom, "p");
    dom.append_child(host, p);

    let sr = dom
        .attach_shadow(host, elidex_ecs::ShadowRootMode::Open)
        .unwrap();
    let slot = elem(&mut dom, "slot");
    dom.append_child(sr, slot);

    assert_eq!(dom.current_assigned_slot(p, false), Some(slot));

    let shadow_sheet = parse_stylesheet("::slotted(p) { font-weight: bold; }", Origin::Author);
    let winners = ordinary_winners(
        p,
        &dom,
        &[],
        &[],
        &[],
        &ShadowCascade {
            slots: &[SlotRuleScope {
                slot,
                host,
                depth: 1,
                sheet: &shadow_sheet,
            }],
            host: None,
        },
        &test_env(),
    );

    assert_eq!(
        winners.get("font-weight"),
        Some(&CssValue::Keyword("bold".to_string()))
    );
}

#[test]
#[allow(unused_must_use)]
fn outer_rule_beats_slotted_rule() {
    let mut dom = EcsDom::new();
    let root = dom.create_document_root();
    let host = elem(&mut dom, "div");
    dom.append_child(root, host);

    let p = elem(&mut dom, "p");
    dom.append_child(host, p);

    let sr = dom
        .attach_shadow(host, elidex_ecs::ShadowRootMode::Open)
        .unwrap();
    let slot = elem(&mut dom, "slot");
    dom.append_child(sr, slot);

    assert_eq!(dom.current_assigned_slot(p, false), Some(slot));

    let outer = parse_stylesheet("p { font-weight: normal; }", Origin::Author);
    let shadow_sheet = parse_stylesheet("::slotted(p) { font-weight: bold; }", Origin::Author);
    let outer_sheets: Vec<&Stylesheet> = vec![&outer];
    let winners = ordinary_winners(
        p,
        &dom,
        &outer_sheets,
        &[],
        &[],
        &ShadowCascade {
            slots: &[SlotRuleScope {
                slot,
                host,
                depth: 1,
                sheet: &shadow_sheet,
            }],
            host: None,
        },
        &test_env(),
    );

    // Outer context wins over ::slotted().
    assert_eq!(
        winners.get("font-weight"),
        Some(&CssValue::Keyword("normal".to_string()))
    );
}

#[test]
#[allow(unused_must_use)]
fn extra_decl_loses_to_inline_style() {
    let mut dom = EcsDom::new();
    let root = dom.create_document_root();
    let mut attrs = Attributes::default();
    attrs.set("style", "color: red");
    let div = elem_with_attrs(&mut dom, "div", attrs);
    dom.append_child(root, div);

    let sheets: Vec<&Stylesheet> = vec![];
    let inline = get_inline_declarations(div, &dom);
    let hints = [Declaration::new("color", CssValue::Color(CssColor::BLUE))];
    let winners = ordinary_winners(
        div,
        &dom,
        &sheets,
        &inline,
        &hints,
        &ShadowCascade::default(),
        &test_env(),
    );
    // Inline style beats hint.
    assert_eq!(winners.get("color"), Some(&CssValue::Color(CssColor::RED)));
}

// --- CSS Cascading L4 §6.1: !important reversal for shadow context ---

#[test]
fn important_inner_beats_normal_outer() {
    // :host { color: red !important } should beat outer div { color: blue }
    let (dom, host) = setup_shadow_host();

    let outer = parse_stylesheet("div { color: blue; }", Origin::Author);
    let shadow_sheet = parse_stylesheet(":host { color: red !important; }", Origin::Author);
    let outer_sheets: Vec<&Stylesheet> = vec![&outer];
    let winners = ordinary_winners(
        host,
        &dom,
        &outer_sheets,
        &[],
        &[],
        &ShadowCascade {
            host: Some(&shadow_sheet),
            slots: &[],
        },
        &test_env(),
    );

    // Inner !important beats outer normal (CSS Cascading L4 §6.1).
    assert_eq!(winners.get("color"), Some(&CssValue::Color(CssColor::RED)));
}

#[test]
fn important_inner_beats_important_outer() {
    // CSS Cascading L4 §6.1: !important では inner が outer に勝つ。
    // :host { color: red !important } should beat outer div { color: blue !important }
    let (dom, host) = setup_shadow_host();

    let outer = parse_stylesheet("div { color: blue !important; }", Origin::Author);
    let shadow_sheet = parse_stylesheet(":host { color: red !important; }", Origin::Author);
    let outer_sheets: Vec<&Stylesheet> = vec![&outer];
    let winners = ordinary_winners(
        host,
        &dom,
        &outer_sheets,
        &[],
        &[],
        &ShadowCascade {
            host: Some(&shadow_sheet),
            slots: &[],
        },
        &test_env(),
    );

    // Both !important: inner context wins over outer (reversed per §6.1).
    assert_eq!(winners.get("color"), Some(&CssValue::Color(CssColor::RED)));
}

#[test]
#[allow(unused_must_use)]
fn important_slotted_beats_normal_outer() {
    // ::slotted(p) { font-weight: bold !important } beats outer p { font-weight: normal }
    let mut dom = EcsDom::new();
    let root = dom.create_document_root();
    let host = elem(&mut dom, "div");
    dom.append_child(root, host);

    let p = elem(&mut dom, "p");
    dom.append_child(host, p);

    let sr = dom
        .attach_shadow(host, elidex_ecs::ShadowRootMode::Open)
        .unwrap();
    let slot = elem(&mut dom, "slot");
    dom.append_child(sr, slot);

    assert_eq!(dom.current_assigned_slot(p, false), Some(slot));

    let outer = parse_stylesheet("p { font-weight: normal; }", Origin::Author);
    let shadow_sheet = parse_stylesheet(
        "::slotted(p) { font-weight: bold !important; }",
        Origin::Author,
    );
    let outer_sheets: Vec<&Stylesheet> = vec![&outer];
    let winners = ordinary_winners(
        p,
        &dom,
        &outer_sheets,
        &[],
        &[],
        &ShadowCascade {
            slots: &[SlotRuleScope {
                slot,
                host,
                depth: 1,
                sheet: &shadow_sheet,
            }],
            host: None,
        },
        &test_env(),
    );

    // Inner !important beats outer normal.
    assert_eq!(
        winners.get("font-weight"),
        Some(&CssValue::Keyword("bold".to_string()))
    );
}

// --- `@media` cascade gating (CSS Conditional §2 / mediaqueries-5) -----------

#[test]
fn media_min_width_gates_declaration() {
    let (dom, _root, div) = setup_with_element("div");
    let sheet = parse_stylesheet(
        "@media (min-width: 500px) { div { color: blue; } }",
        elidex_css::Origin::Author,
    );
    let sheets: Vec<&Stylesheet> = vec![&sheet];

    // Wide viewport (1024) → the condition matches → the declaration applies.
    let wide = MediaEnvironment {
        viewport_width: 1024.0,
        ..MediaEnvironment::default()
    };
    let winners = ordinary_winners(
        div,
        &dom,
        &sheets,
        &[],
        &[],
        &ShadowCascade::default(),
        &wide,
    );
    assert_eq!(
        winners.get("color"),
        Some(&CssValue::Color(CssColor::BLUE)),
        "min-width:500px should match a 1024px viewport"
    );

    // Narrow viewport (100) → the condition fails → the declaration is gated out.
    let narrow = MediaEnvironment {
        viewport_width: 100.0,
        ..MediaEnvironment::default()
    };
    let winners = ordinary_winners(
        div,
        &dom,
        &sheets,
        &[],
        &[],
        &ShadowCascade::default(),
        &narrow,
    );
    assert!(
        !winners.contains_key("color"),
        "min-width:500px should NOT match a 100px viewport"
    );
}

#[test]
fn media_print_excluded_on_screen() {
    let (dom, _root, div) = setup_with_element("div");
    let sheet = parse_stylesheet(
        "@media print { div { color: blue; } }",
        elidex_css::Origin::Author,
    );
    let sheets: Vec<&Stylesheet> = vec![&sheet];

    // Screen medium (the cascade default) → `@media print` rules do NOT apply.
    let screen = MediaEnvironment {
        medium: Medium::Screen,
        ..MediaEnvironment::default()
    };
    let winners = ordinary_winners(
        div,
        &dom,
        &sheets,
        &[],
        &[],
        &ShadowCascade::default(),
        &screen,
    );
    assert!(
        !winners.contains_key("color"),
        "@media print must not apply on a screen medium"
    );

    // Print medium → the same rule DOES apply (the evaluator reads env.medium).
    let print = MediaEnvironment {
        medium: Medium::Print,
        ..MediaEnvironment::default()
    };
    let winners = ordinary_winners(
        div,
        &dom,
        &sheets,
        &[],
        &[],
        &ShadowCascade::default(),
        &print,
    );
    assert_eq!(winners.get("color"), Some(&CssValue::Color(CssColor::BLUE)));
}

#[test]
fn media_source_order_tiebreak_across_boundary() {
    // CSS Cascade §6.1: a matching `@media` rule that comes later in source wins
    // the source-order tiebreak over an earlier unconditional rule of equal
    // specificity — flattening must preserve the interleaved source order.
    let (dom, _root, div) = setup_with_element("div");
    let sheet = parse_stylesheet(
        "div { color: red; } @media screen { div { color: blue; } }",
        elidex_css::Origin::Author,
    );
    let sheets: Vec<&Stylesheet> = vec![&sheet];
    let env = MediaEnvironment {
        medium: Medium::Screen,
        ..MediaEnvironment::default()
    };
    let winners = ordinary_winners(
        div,
        &dom,
        &sheets,
        &[],
        &[],
        &ShadowCascade::default(),
        &env,
    );
    assert_eq!(
        winners.get("color"),
        Some(&CssValue::Color(CssColor::BLUE)),
        "later @media screen rule should win the source-order tiebreak"
    );
}

#[test]
fn nested_media_gates_on_all_conditions() {
    // CSS Conditional §2: a rule nested in two `@media` blocks applies only when
    // ALL conditions are true.
    let (dom, _root, div) = setup_with_element("div");
    let sheet = parse_stylesheet(
        "@media screen { @media (min-width: 500px) { div { color: blue; } } }",
        elidex_css::Origin::Author,
    );
    let sheets: Vec<&Stylesheet> = vec![&sheet];

    // screen + 1024px → both conditions true → applies.
    let both = MediaEnvironment {
        medium: Medium::Screen,
        viewport_width: 1024.0,
        ..MediaEnvironment::default()
    };
    let winners = ordinary_winners(
        div,
        &dom,
        &sheets,
        &[],
        &[],
        &ShadowCascade::default(),
        &both,
    );
    assert_eq!(winners.get("color"), Some(&CssValue::Color(CssColor::BLUE)));

    // screen but only 100px → inner condition false → the whole chain fails.
    let inner_false = MediaEnvironment {
        medium: Medium::Screen,
        viewport_width: 100.0,
        ..MediaEnvironment::default()
    };
    let winners = ordinary_winners(
        div,
        &dom,
        &sheets,
        &[],
        &[],
        &ShadowCascade::default(),
        &inner_false,
    );
    assert!(
        !winners.contains_key("color"),
        "any failing condition in the chain gates the rule out"
    );
}

mod linked_images;

/// Rows in which the entries of two lists of positions would come in another order, or twice.
/// `collect_matching_rules` itself compares them with those of every rule.
#[test]
fn candidates_give_the_entries_of_every_rule() {
    let sheet = parse_stylesheet(
        ".a, #x {color: red} .miss, * {color: blue} :not(.miss) {width: 1px} \
         :is(.a) {height: 1px} .A {top: 1px} p.a.b, .a {left: 1px} .miss p {right: 1px}",
        Origin::Author,
    );
    let mut dom = EcsDom::new();
    let mut attrs = Attributes::default();
    attrs.set("id", "x");
    attrs.set("class", "b a a");
    let entity = elem_with_attrs(&mut dom, "p", attrs);
    let sheets = [&sheet];
    let mut entries = Vec::new();
    collect_matching_rules(
        &mut entries,
        entity,
        &dom,
        ElementSheets::document(&sheets),
        None,
        0,
        &test_env(),
    );
    let properties: Vec<_> = entries
        .iter()
        .map(|entry| entry.declaration.property.as_str())
        .collect();
    assert_eq!(properties, ["color", "color", "width", "height", "left"]);
}

// CSS Cascade 5 §§6.1, 6.4.3, 6.5. Each adjacent pair changes the deciding
// rank. Check both directions, ties and all transitive pairs.
#[test]
fn cascade_priority_orders_all_supported_bands() {
    let mut source = CascadeSource {
        origin: CascadeOrigin::Sheet(Origin::UserAgent),
        context: 0,
        is_inline: false,
        specificity: Specificity::default(),
        stylesheet_index: 0,
        source_order: 0,
    };
    let ua_important = source.priority(true, UNLAYERED);
    let mut keys = vec![source.priority(false, UNLAYERED)];
    source.origin = CascadeOrigin::Hint;
    keys.push(source.priority(false, UNLAYERED));
    source.origin = CascadeOrigin::Sheet(Origin::Author);
    source.context = 1;
    keys.push(source.priority(false, UNLAYERED));
    source.context = 0;
    keys.push(source.priority(false, 0));
    keys.push(source.priority(false, UNLAYERED));
    source.source_order = u32::MAX;
    keys.push(source.priority(false, UNLAYERED));
    source.stylesheet_index = 1;
    source.source_order = 0;
    keys.push(source.priority(false, UNLAYERED));
    source.specificity.tag = 1;
    keys.push(source.priority(false, UNLAYERED));
    source.specificity = Specificity::default();
    source.is_inline = true;
    keys.push(source.priority(false, UNLAYERED));
    source.is_inline = false;
    keys.push(source.priority(true, UNLAYERED));
    keys.push(source.priority(true, 0));
    source.is_inline = true;
    keys.push(source.priority(true, UNLAYERED));
    source.is_inline = false;
    source.context = 1;
    keys.push(source.priority(true, UNLAYERED));
    keys.push(ua_important);
    for (i, a) in keys.iter().enumerate() {
        for (j, b) in keys.iter().enumerate() {
            assert_eq!(a.cmp(b), i.cmp(&j), "{a:?} vs {b:?}");
        }
    }
}

#[test]
fn callback_priority_and_zero_specificity_author_rules() {
    let mut dom = EcsDom::new();
    let root = dom.create_document_root();
    let div = elem(&mut dom, "div");
    let _ = dom.append_child(root, div);
    let red = Declaration::new("color", CssValue::Color(CssColor::RED));
    let blue = Declaration::new("color", CssValue::Color(CssColor::BLUE));
    let mut hints = [red.clone(), blue.clone()];
    let check = |hints: &[Declaration], css, origin, inline: &[Declaration], expected| {
        let sheet = parse_stylesheet(css, origin);
        let winners = ordinary_winners(
            div,
            &dom,
            &[&sheet],
            inline,
            hints,
            &ShadowCascade::default(),
            &test_env(),
        );
        assert_eq!(
            winners.get("color"),
            Some(&CssValue::Color(expected)),
            "{css}"
        );
    };
    check(&hints, "", Origin::Author, &[], CssColor::BLUE);
    for css in ["* {color:red}", ":where(div) {color:red}"] {
        check(&hints, css, Origin::Author, &[], CssColor::RED);
    }
    check(
        &hints,
        "",
        Origin::Author,
        std::slice::from_ref(&red),
        CssColor::RED,
    );
    hints[1].important = true;
    check(
        &hints,
        "div {color:red}",
        Origin::Author,
        &[red],
        CssColor::BLUE,
    );
    for origin in [Origin::Author, Origin::UserAgent] {
        check(
            &hints,
            "* {color:red!important}",
            origin,
            &[],
            CssColor::RED,
        );
    }
}

#[test]
fn margin_block_ties_use_collection_order_before_declaration_position() {
    let sheet = parse_stylesheet("", Origin::Author);
    let normal = Declaration::new("color", CssValue::Color(CssColor::RED));
    let mut important = Declaration::new("color", CssValue::Color(CssColor::BLUE));
    important.important = true;
    let first = [normal.clone(), important.clone(), normal, important.clone()];
    let last = [important];
    let mut entries = Vec::new();
    for (i, block) in [first.as_slice(), last.as_slice()].into_iter().enumerate() {
        push_page_block(
            &mut entries,
            block,
            &sheet,
            0,
            0,
            Some(i),
            Specificity::default(),
        );
    }
    for (i, a) in entries.iter().enumerate() {
        for (j, b) in entries.iter().enumerate() {
            assert_eq!(
                a.wins(*b),
                (a.declaration.important, i) >= (b.declaration.important, j)
            );
        }
    }
}
