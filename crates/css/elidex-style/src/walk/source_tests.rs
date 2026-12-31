use super::*;
use crate::sheets::{collect_shadow_styles, MAX_SHADOW_CSS_SIZE};
use elidex_ecs::Attributes;

#[test]
fn shadow_css_joins_units_before_projection() {
    let mut dom = EcsDom::new();
    let root = dom.create_document_root();
    let style = dom.create_element_ownerless_fixture("style", Attributes::default());
    assert!(dom.append_child(root, style));
    for unit in [0xd83d, 0xde00, 0xd800] {
        let text =
            dom.create_text_ownerless_fixture(elidex_plugin::DomString::from_units(vec![unit]));
        assert!(dom.append_child(style, text));
    }
    let mut bytes = 0;
    let sheets = collect_shadow_styles(
        &mut dom,
        root,
        &mut bytes,
        &elidex_css::media::MediaEnvironment::default(),
    );
    assert_eq!(sheets.len(), 1);
    assert_eq!(bytes, "😀�".len());
    assert_eq!(
        crate::sheets::with_owner_source(style, &dom, str::to_owned),
        "😀�"
    );
}

#[test]
fn shadow_css_preserves_source_order_across_nested_containers() {
    let mut dom = EcsDom::new();
    let mut nested = dom.create_element_ownerless_fixture("div", Attributes::default());
    let first = dom.create_element_ownerless_fixture("style", Attributes::default());
    assert!(dom.append_child(nested, first));
    let text = dom.create_text_ownerless_fixture("a{}");
    assert!(dom.append_child(first, text));
    for _ in 0..=elidex_ecs::MAX_ANCESTOR_DEPTH {
        let parent = dom.create_element_ownerless_fixture("div", Attributes::default());
        assert!(dom.append_child(parent, nested));
        nested = parent;
    }
    let last = dom.create_element_ownerless_fixture("style", Attributes::default());
    assert!(dom.append_child(nested, last));
    let text = dom.create_text_ownerless_fixture("b{}");
    assert!(dom.append_child(last, text));
    let mut bytes = 0;
    let sheets = collect_shadow_styles(
        &mut dom,
        nested,
        &mut bytes,
        &elidex_css::media::MediaEnvironment::default(),
    );
    assert_eq!(sheets.len(), 2);
    for (owner, sheet) in [first, last].into_iter().zip(sheets) {
        assert!(Arc::ptr_eq(
            &sheet,
            &dom.world()
                .get::<&crate::sheets::CollectedStylesheet>(owner)
                .unwrap()
                .parsed
        ));
    }
    assert_eq!(bytes, 6);
}

fn append_sheet(dom: &mut EcsDom, root: Entity, css: &str) -> (Entity, Entity) {
    let owner = dom.create_element_ownerless_fixture("style", Attributes::default());
    let text = dom.create_text_ownerless_fixture(css);
    assert!(dom.append_child(root, owner));
    assert!(dom.append_child(owner, text));
    (owner, text)
}

#[test]
fn shadow_cache_follows_owner_order_and_only_reparses_changed_text() {
    let mut dom = EcsDom::new();
    let root = dom.create_document_root();
    let (a, _) = append_sheet(&mut dom, root, "a{}");
    let (_, text) = append_sheet(&mut dom, root, "b{}");
    let first = collect_shadow_styles(
        &mut dom,
        root,
        &mut 0,
        &elidex_css::media::MediaEnvironment::default(),
    );
    assert!(dom.set_text_data(text, "div{color:red}").is_some());
    assert!(Arc::ptr_eq(
        first[0].grammar_registry.as_ref().unwrap(),
        first[1].grammar_registry.as_ref().unwrap()
    ));
    let edited = collect_shadow_styles(
        &mut dom,
        root,
        &mut 0,
        &elidex_css::media::MediaEnvironment::default(),
    );
    assert!(Arc::ptr_eq(&first[0], &edited[0]));
    assert!(!Arc::ptr_eq(&first[1], &edited[1]));
    assert!(dom.append_child(root, a));
    let moved = collect_shadow_styles(
        &mut dom,
        root,
        &mut 0,
        &elidex_css::media::MediaEnvironment::default(),
    );
    assert!(Arc::ptr_eq(&moved[0], &edited[1]));
    assert_eq!(moved[0].rules().len(), 1);
}

#[test]
fn shadow_byte_limit_spans_roots_and_counts_cache_hits() {
    let mut dom = EcsDom::new();
    let a = dom.create_document_root();
    let b = dom.create_element_ownerless_fixture("section", Attributes::default());
    let (owner, _) = append_sheet(&mut dom, a, "a{}");
    append_sheet(&mut dom, b, "b{}");
    let screen = elidex_css::media::MediaEnvironment::default();
    for media in ["screen", "print", "screen"] {
        dom.set_attribute(owner, "media", media);
        for (left, count) in [(0, 0), (1, 1), (3, 1), (4, 2), (3, 1)] {
            let mut total = MAX_SHADOW_CSS_SIZE - left;
            let first = collect_shadow_styles(&mut dom, a, &mut total, &screen);
            let second = collect_shadow_styles(&mut dom, b, &mut total, &screen);
            assert_eq!(first.len(), usize::from(count > 0 && media == "screen"));
            assert_eq!(second.len(), usize::from(count == 2));
            assert_eq!(total, MAX_SHADOW_CSS_SIZE - left + 3 * count);
        }
    }
}

#[test]
fn a_document_parser_stamp_cannot_supply_shadow_style_or_vice_versa() {
    let mut dom = EcsDom::new();
    let root = dom.create_document_root();
    let (owner, _) = append_sheet(&mut dom, root, "p{color:red}");
    let document = |dom: &mut EcsDom| {
        crate::sheets::collect_document_owner(owner, dom, None, &|_| {
            Arc::new(Stylesheet::empty(elidex_css::Origin::Author))
        })
    };
    assert!(document(&mut dom).parsed.rules().is_empty());
    assert_eq!(
        collect_shadow_styles(
            &mut dom,
            root,
            &mut 0,
            &elidex_css::media::MediaEnvironment::default()
        )[0]
        .rules()
        .len(),
        1
    );
    assert!(document(&mut dom).parsed.rules().is_empty());
}
