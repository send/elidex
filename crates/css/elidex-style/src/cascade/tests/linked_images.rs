use super::*;

fn linked(text: &str) -> Stylesheet {
    let mut sheet = elidex_css::parse_stylesheet_with_registry(
        text,
        Origin::Author,
        crate::default_css_property_registry(),
    );
    sheet.bind_location(Some(
        url::Url::parse("https://example.test/b/t.css").unwrap(),
    ));
    sheet
}

fn expected(name: &str) -> CssValue {
    CssValue::Url(format!("https://example.test/b/{name}"))
}

#[test]
fn page_and_margin_do_not_share_the_first_declaration() {
    let sheet = linked("@page{background-image:url(page);@top-left{background-image:url(margin)}}");
    let page = &sheet.page_rules[0].value;
    for (block, margin, name) in [
        (&page.declarations, None, "page"),
        (&page.boxes[0].1, Some(0), "margin"),
    ] {
        let mut entries = Vec::new();
        push_page_block(
            &mut entries,
            block,
            &sheet,
            0,
            0,
            margin,
            Specificity::default(),
        );
        assert_eq!(resolved(&entries)["background-image"], expected(name));
        assert!(sheet
            .location
            .as_ref()
            .unwrap()
            .image(ImageBlock::Page(0, margin), 0)
            .unwrap()
            .get()
            .is_some());
    }
}

#[test]
fn shadow_host_uses_the_shadow_sheet_location() {
    let (dom, host) = setup_shadow_host();
    let sheet = linked(":host{background-image:url(host)}");
    let shadow = ShadowCascade {
        host: Some(&[Arc::new(sheet)]),
        slots: &[],
    };
    let winners = ordinary_winners(host, &dom, &[], &[], &[], &shadow, &test_env());
    assert_eq!(winners["background-image"], expected("host"));
}

#[test]
fn detached_group_preserves_location_and_uses_its_own_cells() {
    let mut sheet = linked("@media screen { div{background-image:url(group)} }");
    let part = sheet.remove_rule_at(None, 0).unwrap();
    let (dom, _, div) = setup_with_element("div");
    let winners = ordinary_winners(
        div,
        &dom,
        &[&part],
        &[],
        &[],
        &ShadowCascade::default(),
        &test_env(),
    );
    assert_eq!(winners["background-image"], expected("group"));
}

#[test]
fn only_static_winners_initialize_and_unchanged_values_are_not_copied() {
    let sheet = linked("div{background-image:url(losing);background-image:url(data:,icon)}");
    let (dom, _, div) = setup_with_element("div");
    let location = sheet.location.as_ref().unwrap();
    let block = ImageBlock::Rule(sheet.rules()[0].rule_id);
    let winner = location.image(block, 1).unwrap();
    assert!(winner.get().is_none());
    for _ in 0..2 {
        let winners = ordinary_winners(
            div,
            &dom,
            &[&sheet],
            &[],
            &[],
            &ShadowCascade::default(),
            &test_env(),
        );
        assert_eq!(
            winners["background-image"],
            CssValue::Url("data:,icon".into())
        );
        assert!(matches!(winner.get(), Some(None)));
        assert!(location.image(block, 0).unwrap().get().is_none());
    }
}

#[test]
fn substitution_is_local_to_each_target() {
    let sheet =
        linked("div,span{background:var(--tile)} div{--tile:url(div)} span{--tile:url(span)}");
    for tag in ["div", "span"] {
        let (dom, _, node) = setup_with_element(tag);
        let winners = ordinary_winners(
            node,
            &dom,
            &[&sheet],
            &[],
            &[],
            &ShadowCascade::default(),
            &test_env(),
        );
        assert_eq!(winners["background-image"], expected(tag));
    }
}

#[test]
fn reinserted_style_rebuilds_the_cell_after_an_image_edit() {
    let mut sheet = linked("div{background-image:url(old)}");
    let (dom, _, div) = setup_with_element("div");
    let image = |sheet: &Stylesheet| {
        let winners = ordinary_winners(
            div,
            &dom,
            &[sheet],
            &[],
            &[],
            &ShadowCascade::default(),
            &test_env(),
        );
        let key = ImageBlock::Rule(sheet.rules()[0].rule_id);
        assert!(sheet
            .location
            .as_ref()
            .unwrap()
            .image(key, 0)
            .unwrap()
            .get()
            .is_some());
        winners["background-image"].clone()
    };
    assert_eq!(image(&sheet), expected("old"));
    let mut rule = sheet.remove_style(0).rules()[0].clone();
    rule.declarations[0].value = CssValue::Url("new".into());
    let mut next = rule.rule_id + 1;
    sheet.insert_style(0, rule, &mut next);
    assert_eq!(image(&sheet), expected("new"));
}
