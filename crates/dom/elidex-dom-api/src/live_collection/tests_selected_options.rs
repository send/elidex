//! `selectedOptions` (HTML §4.10.7).

#![allow(unused_must_use)] // the results of tree setup calls are not needed

use super::*;

fn make_select(dom: &mut EcsDom, multiple: bool) -> Entity {
    let mut attrs = Attributes::default();
    if multiple {
        attrs.set("multiple", "");
    }
    dom.create_element_ownerless_fixture("select", attrs)
}

fn make_option(dom: &mut EcsDom, selected: bool, disabled: bool) -> Entity {
    let mut attrs = Attributes::default();
    if selected {
        attrs.set("selected", "");
    }
    if disabled {
        attrs.set("disabled", "");
    }
    dom.create_element_ownerless_fixture("option", attrs)
}

#[test]
fn selected_options_explicit_attribute_only() {
    let mut dom = EcsDom::new();
    let s = make_select(&mut dom, /*multiple=*/ false);
    let o1 = make_option(&mut dom, /*selected=*/ false, /*disabled=*/ false);
    let o2 = make_option(&mut dom, /*selected=*/ true, /*disabled=*/ false);
    dom.append_child(s, o1);
    dom.append_child(s, o2);
    elidex_form_core::settle_created_selects(&mut dom, s);
    let mut coll = LiveCollection::new(
        s,
        CollectionFilter::SelectedOptions,
        CollectionKind::HtmlCollection,
    );
    assert_eq!(coll.length(&dom), 1);
    assert_eq!(coll.item(0, &dom), Some(o2));
}

#[test]
fn selected_options_implicit_default_for_size_one_select() {
    let mut dom = EcsDom::new();
    let s = make_select(&mut dom, /*multiple=*/ false);
    let o1 = make_option(&mut dom, /*selected=*/ false, /*disabled=*/ false);
    dom.append_child(s, o1);
    elidex_form_core::settle_created_selects(&mut dom, s);
    let mut coll = LiveCollection::new(
        s,
        CollectionFilter::SelectedOptions,
        CollectionKind::HtmlCollection,
    );
    // Implicit default: with no `selected` attribute and a
    // non-multiple select, the first non-disabled option is the
    // implicit selection.
    assert_eq!(coll.length(&dom), 1);
    assert_eq!(coll.item(0, &dom), Some(o1));
}

#[test]
fn selected_options_implicit_default_skips_disabled() {
    let mut dom = EcsDom::new();
    let s = make_select(&mut dom, /*multiple=*/ false);
    let o1 = make_option(&mut dom, /*selected=*/ false, /*disabled=*/ true);
    let o2 = make_option(&mut dom, /*selected=*/ false, /*disabled=*/ false);
    dom.append_child(s, o1);
    dom.append_child(s, o2);
    elidex_form_core::settle_created_selects(&mut dom, s);
    let mut coll = LiveCollection::new(
        s,
        CollectionFilter::SelectedOptions,
        CollectionKind::HtmlCollection,
    );
    assert_eq!(coll.length(&dom), 1);
    assert_eq!(coll.item(0, &dom), Some(o2));
}

#[test]
fn selected_options_implicit_default_skips_optgroup_disabled() {
    let mut dom = EcsDom::new();
    let s = make_select(&mut dom, /*multiple=*/ false);
    let mut og_attrs = Attributes::default();
    og_attrs.set("disabled", "");
    let og = dom.create_element_ownerless_fixture("optgroup", og_attrs);
    let o1 = make_option(&mut dom, /*selected=*/ false, /*disabled=*/ false);
    let o2 = make_option(&mut dom, /*selected=*/ false, /*disabled=*/ false);
    dom.append_child(s, og);
    dom.append_child(og, o1);
    dom.append_child(s, o2);
    elidex_form_core::settle_created_selects(&mut dom, s);
    let mut coll = LiveCollection::new(
        s,
        CollectionFilter::SelectedOptions,
        CollectionKind::HtmlCollection,
    );
    // o1 is disabled-via-optgroup; the implicit default falls
    // through to o2.
    assert_eq!(coll.length(&dom), 1);
    assert_eq!(coll.item(0, &dom), Some(o2));
}

#[test]
fn selected_options_multiple_no_implicit_default() {
    let mut dom = EcsDom::new();
    let s = make_select(&mut dom, /*multiple=*/ true);
    let o1 = make_option(&mut dom, /*selected=*/ false, /*disabled=*/ false);
    dom.append_child(s, o1);
    elidex_form_core::settle_created_selects(&mut dom, s);
    let mut coll = LiveCollection::new(
        s,
        CollectionFilter::SelectedOptions,
        CollectionKind::HtmlCollection,
    );
    // Multi-select with no explicit selectedness yields an empty
    // collection — there's no implicit default in this case.
    assert_eq!(coll.length(&dom), 0);
}

#[test]
fn selected_options_explicit_overrides_implicit() {
    let mut dom = EcsDom::new();
    let s = make_select(&mut dom, /*multiple=*/ false);
    let o1 = make_option(&mut dom, /*selected=*/ false, /*disabled=*/ false);
    let o2 = make_option(&mut dom, /*selected=*/ true, /*disabled=*/ false);
    dom.append_child(s, o1);
    dom.append_child(s, o2);
    elidex_form_core::settle_created_selects(&mut dom, s);
    let mut coll = LiveCollection::new(
        s,
        CollectionFilter::SelectedOptions,
        CollectionKind::HtmlCollection,
    );
    // Explicit selectedness on o2 short-circuits the implicit
    // default — only o2 is in the collection, even though o1
    // would be the implicit default if no option had `selected`.
    assert_eq!(coll.length(&dom), 1);
    assert_eq!(coll.item(0, &dom), Some(o2));
}

#[test]
fn selected_options_listbox_size_gt_one_no_implicit_default() {
    // R28 regression — `<select size="3">` is a listbox-style
    // select. HTML §4.10.7, selectedness setting algorithm step 6, requires
    // display size 1 for the fallback. Here selectedOptions stays empty.
    let mut dom = EcsDom::new();
    let mut s_attrs = Attributes::default();
    s_attrs.set("size", "3");
    let s = dom.create_element_ownerless_fixture("select", s_attrs);
    let o1 = make_option(&mut dom, /*selected=*/ false, /*disabled=*/ false);
    dom.append_child(s, o1);
    elidex_form_core::settle_created_selects(&mut dom, s);
    let mut coll = LiveCollection::new(
        s,
        CollectionFilter::SelectedOptions,
        CollectionKind::HtmlCollection,
    );
    assert_eq!(coll.length(&dom), 0);
}

#[test]
fn selected_options_size_zero_no_implicit_default() {
    // HTML §4.10.7: the display size is 0, and only a display size of 1 has a
    // default option.
    let mut dom = EcsDom::new();
    let mut s_attrs = Attributes::default();
    s_attrs.set("size", "0");
    let s = dom.create_element_ownerless_fixture("select", s_attrs);
    let o1 = make_option(&mut dom, /*selected=*/ false, /*disabled=*/ false);
    dom.append_child(s, o1);
    elidex_form_core::settle_created_selects(&mut dom, s);
    let mut coll = LiveCollection::new(
        s,
        CollectionFilter::SelectedOptions,
        CollectionKind::HtmlCollection,
    );
    assert_eq!(coll.length(&dom), 0);
}

#[test]
fn selected_options_size_one_implicit_default() {
    // Explicit `size="1"` is the default for non-multiple
    // selects — implicit default applies.
    let mut dom = EcsDom::new();
    let mut s_attrs = Attributes::default();
    s_attrs.set("size", "1");
    let s = dom.create_element_ownerless_fixture("select", s_attrs);
    let o1 = make_option(&mut dom, /*selected=*/ false, /*disabled=*/ false);
    dom.append_child(s, o1);
    elidex_form_core::settle_created_selects(&mut dom, s);
    let mut coll = LiveCollection::new(
        s,
        CollectionFilter::SelectedOptions,
        CollectionKind::HtmlCollection,
    );
    assert_eq!(coll.length(&dom), 1);
    assert_eq!(coll.item(0, &dom), Some(o1));
}

#[test]
fn selected_options_implicit_default_skips_nested_optgroup_disabled() {
    // R27 regression — `is_option_disabled_local` must walk the
    // full ancestor chain, not just the direct parent, so that
    // malformed trees with a wrapper between option and optgroup
    // (constructible via JS `appendChild`) still observe the
    // disabled propagation.  Tree: select > optgroup[disabled] >
    // div > o1  /  select > o2.
    let mut dom = EcsDom::new();
    let s = make_select(&mut dom, /*multiple=*/ false);
    let mut og_attrs = Attributes::default();
    og_attrs.set("disabled", "");
    let og = dom.create_element_ownerless_fixture("optgroup", og_attrs);
    let wrapper = dom.create_element_ownerless_fixture("div", Attributes::default());
    let o1 = make_option(&mut dom, /*selected=*/ false, /*disabled=*/ false);
    let o2 = make_option(&mut dom, /*selected=*/ false, /*disabled=*/ false);
    dom.append_child(s, og);
    dom.append_child(og, wrapper);
    dom.append_child(wrapper, o1);
    dom.append_child(s, o2);
    elidex_form_core::settle_created_selects(&mut dom, s);
    let mut coll = LiveCollection::new(
        s,
        CollectionFilter::SelectedOptions,
        CollectionKind::HtmlCollection,
    );
    // o1 is disabled-via-ancestor-optgroup (with a div wrapper);
    // implicit default falls through to o2.
    assert_eq!(coll.length(&dom), 1);
    assert_eq!(coll.item(0, &dom), Some(o2));
}

/// A choice in one select does not make the kept result of another one stale.
#[test]
fn a_kept_result_is_of_its_own_select() {
    let mut dom = EcsDom::new();
    let root = dom.create_document_root();
    let selects = [(); 2].map(|()| {
        let select = make_select(&mut dom, /*multiple=*/ false);
        dom.append_child(root, select);
        for _ in 0..2 {
            let option = make_option(&mut dom, /*selected=*/ false, /*disabled=*/ false);
            dom.append_child(select, option);
        }
        select
    });
    elidex_form_core::settle_created_selects(&mut dom, root);
    let mut kept = selects.map(|select| {
        LiveCollection::new(
            select,
            CollectionFilter::SelectedOptions,
            CollectionKind::HtmlCollection,
        )
    });
    let first = kept.each_mut().map(|list| list.item(0, &dom));
    let versions = kept.each_ref().map(|list| list.cached_version);
    elidex_form_core::set_selected_index(&mut dom, selects[0], 1);
    let second = kept.each_mut().map(|list| list.item(0, &dom));
    assert_ne!(second[0], first[0]);
    assert_eq!(second[1], first[1]);
    assert_ne!(kept[0].cached_version, versions[0]);
    assert_eq!(kept[1].cached_version, versions[1]);
}
