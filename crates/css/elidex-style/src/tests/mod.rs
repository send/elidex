#![allow(unused_must_use)]

use super::*;
use elidex_css::{parse_stylesheet, Declaration, Origin};
use elidex_ecs::{Attributes, Namespace, PseudoElementMarker, ShadowRootMode, TextContent};
use elidex_plugin::{BorderStyle, CssColor, CssValue, Dimension, Display, Overflow, Position};

#[test]
fn empty_shadow_skips_registry_snapshot_but_walks_children() {
    let (mut dom, _, _, host) = build_simple_dom();
    let root = setup_shadow_with_style(&mut dom, host, "  ");
    let child = dom.create_element_ownerless_fixture("span", Attributes::default());
    dom.append_child(root, child);
    let sheet = crate::walk::host_stylesheet(
        &mut dom,
        host,
        &mut 0,
        &elidex_css::media::MediaEnvironment::default(),
    )
    .unwrap();
    assert!(sheet.is_empty());
    let owners = crate::sheets::collect_shadow_styles(
        &mut dom,
        root,
        &mut 0,
        &elidex_css::media::MediaEnvironment::default(),
    );
    assert!(owners[0].grammar_registry.is_none());
    resolve_styles(&mut dom, &[], Size::new(800., 600.));
    assert!(dom.world().get::<&ComputedStyle>(child).is_ok());
}

#[test]
fn registered_sheet_preserves_builtin_admission() {
    use elidex_plugin::CssPropertyHandler;
    let registry = default_css_property_registry();
    let handlers: &[&dyn CssPropertyHandler] = &[
        &elidex_css_box::BoxHandler,
        &elidex_css_text::TextHandler,
        &elidex_css_flex::FlexHandler,
        &elidex_css_grid::GridHandler,
        &elidex_css_table::TableHandler,
        &elidex_css_float::FloatHandler,
        &elidex_css_anim::AnimHandler,
        &elidex_css_background::BackgroundHandler,
        &elidex_css_transform::TransformHandler,
        &elidex_css_multicol::MulticolHandler,
    ];
    let names: std::collections::BTreeSet<_> = handlers
        .iter()
        .flat_map(|h| h.property_names().iter().copied())
        .collect();
    assert_eq!(names.len(), registry.len());
    assert!(names.iter().all(|name| registry.resolve(name).is_some()));
    for name in names {
        if elidex_css::declaration_members(name, None).is_empty() {
            let css = format!("body {{ {name}: initial }}");
            let registered =
                elidex_css::parse_stylesheet_with_registry(&css, Origin::Author, registry);
            assert!(!registered.rules()[0].declarations.is_empty(), "{name}");
            continue;
        }
        let css = format!(
            "body {{ {name}: initial; {name}: var(--x); {name}: 1px; {name}: red !important }}"
        );
        let bare = parse_stylesheet(&css, Origin::Author);
        let registered = elidex_css::parse_stylesheet_with_registry(&css, Origin::Author, registry);
        assert!(!bare.rules()[0].declarations.is_empty(), "{name}");
        assert_eq!(
            bare.rules()[0].declarations,
            registered.rules()[0].declarations,
            "{name}"
        );
    }
}

mod alignment;
mod background;
mod cascade;
mod document_root;
pub(crate) mod entered_children;
mod flex_grammar;
mod item_display;
mod length_units;
mod multicol;
mod overflow_propagation;
mod properties;
mod recursive_slots;
mod selectors_pseudo;
mod shadow_compat;
mod shadow_is_where;
mod shorthand;
pub(crate) mod style_path;
mod substitution;

fn build_simple_dom() -> (EcsDom, Entity, Entity, Entity) {
    let mut dom = EcsDom::new();
    let root = dom.create_document_root();
    let html = dom.create_element_ownerless_fixture("html", Attributes::default());
    let body = dom.create_element_ownerless_fixture("body", Attributes::default());
    dom.append_child(root, html);
    dom.append_child(html, body);
    (dom, root, html, body)
}

fn get_style(dom: &EcsDom, entity: Entity) -> ComputedStyle {
    let r = dom
        .world()
        .get::<&ComputedStyle>(entity)
        .expect("ComputedStyle not found");
    (*r).clone()
}

/// Resolve styles for a single `div` child of `body`.
fn resolve_single(css: &str) -> (EcsDom, Entity, ComputedStyle) {
    let (mut dom, _root, _html, body) = build_simple_dom();
    let div = dom.create_element_ownerless_fixture("div", Attributes::default());
    dom.append_child(body, div);
    let ss = parse_stylesheet(css, Origin::Author);
    resolve_styles(&mut dom, &[&ss], Size::new(1920.0, 1080.0));
    let style = get_style(&dom, div);
    (dom, div, style)
}

#[test]
fn supports_and_media_share_the_cascade_in_source_order() {
    let (mut dom, _, _, body) = build_simple_dom();
    let div = dom.create_element_ownerless_fixture("div", Attributes::default());
    dom.append_child(body, div);
    let sheet = elidex_css::parse_stylesheet_with_registry(
        "div{color:black}
         @supports (column-count:2) { @media (min-width:500px) { div{color:red} } }
         @media (min-width:700px) { @supports selector(:is(div,p)) { div{color:blue} } }
         @supports (display:unknown) { div{color:white !important} }
         @supports selector(:is(div,:unknown)) {div{color:white}}",
        Origin::Author,
        crate::default_css_property_registry(),
    );
    for (width, color) in [
        (400., CssColor::BLACK),
        (510., CssColor::RED),
        (710., CssColor::BLUE),
        (400., CssColor::BLACK),
    ] {
        resolve_styles(&mut dom, &[&sheet], Size::new(width, 600.));
        assert_eq!(get_style(&dom, div).color, color);
    }
}

#[test]
fn media_medium_threads_through_resolve() {
    // R1-2 regression: the `medium` arg of `resolve_styles_with_compat` reaches
    // the cascade's `MediaEnvironment`, so `@media print` applies under
    // `Medium::Print` (paged output) and not under `Medium::Screen`.
    use elidex_css::media::Medium;
    let css = "@media print { div { color: red } }";

    let resolve_with_medium = |medium: Medium| -> ComputedStyle {
        let (mut dom, _root, _html, body) = build_simple_dom();
        let div = dom.create_element_ownerless_fixture("div", Attributes::default());
        dom.append_child(body, div);
        let ss = parse_stylesheet(css, Origin::Author);
        resolve_styles_with_compat(
            &mut dom,
            &StyleInputs {
                author_stylesheets: &[&ss],
                extra_ua_sheets: &[],
                hint_generator: &no_hints,
                viewport: Size::new(800.0, 600.0),
                media: elidex_css::media::MediaEnvironment::for_viewport(
                    Size::new(800.0, 600.0),
                    medium,
                ),
                base: None,
            },
        );
        get_style(&dom, div)
    };

    assert_eq!(
        resolve_with_medium(Medium::Print).color,
        CssColor::RED,
        "@media print must apply under Medium::Print (paged output)"
    );
    assert_ne!(
        resolve_with_medium(Medium::Screen).color,
        CssColor::RED,
        "@media print must NOT apply under Medium::Screen"
    );
}

/// Resolve styles with a `div` > `span` hierarchy.
fn resolve_with_child(css: &str) -> (EcsDom, Entity, Entity, ComputedStyle, ComputedStyle) {
    let (mut dom, _root, _html, body) = build_simple_dom();
    let div = dom.create_element_ownerless_fixture("div", Attributes::default());
    let span = dom.create_element_ownerless_fixture("span", Attributes::default());
    dom.append_child(body, div);
    dom.append_child(div, span);
    let ss = parse_stylesheet(css, Origin::Author);
    resolve_styles(&mut dom, &[&ss], Size::new(1920.0, 1080.0));
    let div_style = get_style(&dom, div);
    let span_style = get_style(&dom, span);
    (dom, div, span, div_style, span_style)
}

/// Helper: create shadow tree with <style> text and return shadow root.
fn setup_shadow_with_style(dom: &mut EcsDom, host: Entity, css: &str) -> Entity {
    let sr = dom.attach_shadow(host, ShadowRootMode::Open).unwrap();
    let style_el = dom.create_element_ownerless_fixture("style", Attributes::default());
    let style_text = dom.create_text_ownerless_fixture(css);
    dom.append_child(sr, style_el);
    dom.append_child(style_el, style_text);
    sr
}
mod grid_integers;
