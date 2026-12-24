use super::{rendered_text_items, LineFeed, Required, Tab, Text};
use elidex_ecs::{Attributes, EcsDom, Entity};
use elidex_plugin::{ComputedStyle, Display, Visibility};

fn element(dom: &mut EcsDom, parent: Entity, name: &str, display: Display) -> Entity {
    let node = dom.create_element_ownerless_fixture(name, Attributes::default());
    assert!(dom.append_child(parent, node));
    dom.world_mut()
        .insert_one(
            node,
            ComputedStyle {
                display,
                ..Default::default()
            },
        )
        .unwrap();
    node
}

fn fixture() -> (EcsDom, Entity) {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let root = element(&mut dom, doc, "div", Display::Block);
    (dom, root)
}

fn text(dom: &mut EcsDom, parent: Entity, value: &str) {
    let node = dom.create_text_ownerless_fixture(value);
    assert!(dom.append_child(parent, node));
}

#[test]
fn anonymous_block_before_a_block_sibling_trims_its_last_space() {
    let (mut dom, root) = fixture();
    text(&mut dom, root, "a ");
    let span = element(&mut dom, root, "span", Display::Inline);
    text(&mut dom, span, " b  ");
    let block = element(&mut dom, root, "div", Display::Block);
    text(&mut dom, block, " c ");
    text(&mut dom, root, " d ");
    assert_eq!(rendered_text_items(&dom, span).unwrap(), [Text("b".into())]);
    assert_eq!(
        rendered_text_items(&dom, root).unwrap(),
        [
            Text("a ".into()),
            Text("b".into()),
            Required(1),
            Text("c".into()),
            Required(1),
            Text("d".into())
        ]
    );
}

#[test]
fn inline_read_keeps_spaces_inside_the_parent_context() {
    let (mut dom, root) = fixture();
    text(&mut dom, root, "a");
    let span = element(&mut dom, root, "span", Display::Inline);
    text(&mut dom, span, " b ");
    text(&mut dom, root, "c");
    assert_eq!(
        rendered_text_items(&dom, span).unwrap(),
        [Text(" b ".into())]
    );
}

#[test]
fn absent_box_differs_from_rendered_empty_and_contents_passes_children_through() {
    let (mut dom, root) = fixture();
    let detached = dom.create_element_ownerless_fixture("div", Attributes::default());
    dom.world_mut()
        .insert_one(detached, ComputedStyle::default())
        .unwrap();
    assert_eq!(rendered_text_items(&dom, detached), None);
    let hidden = element(&mut dom, root, "div", Display::None);
    let child = element(&mut dom, hidden, "div", Display::Block);
    text(&mut dom, child, "hidden");
    assert_eq!(rendered_text_items(&dom, child), None);
    assert!(rendered_text_items(&dom, root).unwrap().is_empty());
    let contents = element(&mut dom, root, "span", Display::Contents);
    text(&mut dom, contents, "shown");
    assert_eq!(rendered_text_items(&dom, contents), None);
    assert_eq!(
        rendered_text_items(&dom, root).unwrap(),
        [Text("shown".into())]
    );
}

#[test]
fn visibility_preserves_visible_children_and_br_is_literal() {
    let (mut dom, root) = fixture();
    let hidden = element(&mut dom, root, "div", Display::Block);
    dom.world_mut()
        .get::<&mut ComputedStyle>(hidden)
        .unwrap()
        .visibility = Visibility::Hidden;
    text(&mut dom, hidden, "hidden");
    let p = element(&mut dom, hidden, "p", Display::Inline);
    text(&mut dom, p, "a ");
    element(&mut dom, p, "br", Display::Inline);
    text(&mut dom, p, " b");
    assert_eq!(
        rendered_text_items(&dom, root).unwrap(),
        [
            Required(2),
            Text("a".into()),
            LineFeed,
            Text("b".into()),
            Required(2)
        ]
    );
}

#[test]
fn select_only_exposes_options_and_textarea_does_not_supply_text() {
    let (mut dom, root) = fixture();
    let select = element(&mut dom, root, "select", Display::InlineBlock);
    text(&mut dom, select, "stray");
    let option = element(&mut dom, select, "option", Display::Inline);
    text(&mut dom, option, " A ");
    let group = element(&mut dom, select, "optgroup", Display::Inline);
    let second = element(&mut dom, group, "option", Display::Inline);
    text(&mut dom, second, "B");
    let omitted = element(&mut dom, group, "option", Display::None);
    text(&mut dom, omitted, "omitted");
    let area = element(&mut dom, root, "textarea", Display::InlineBlock);
    text(&mut dom, area, "initial");
    assert_eq!(
        rendered_text_items(&dom, root).unwrap(),
        [
            Required(1),
            Text("A".into()),
            Required(1),
            Required(1),
            Required(1),
            Text("B".into()),
            Required(1),
            Required(1)
        ]
    );
}

#[test]
fn anonymous_row_supplies_cell_and_row_boundaries_after_fixup() {
    let (mut dom, root) = fixture();
    let table = element(&mut dom, root, "div", Display::Table);
    for value in ["A", "B"] {
        let cell = element(&mut dom, table, "i", Display::TableCell);
        text(&mut dom, cell, value);
    }
    let row = element(&mut dom, table, "div", Display::TableRow);
    let last = element(&mut dom, row, "div", Display::TableCell);
    text(&mut dom, last, "C");
    elidex_layout_table::fixup_table(&mut dom, table).unwrap();
    let children = dom.children(table);
    assert_eq!(
        rendered_text_items(&dom, table).unwrap(),
        [
            Text("A".into()),
            Tab,
            Text("B".into()),
            LineFeed,
            Text("C".into())
        ]
    );
    assert_eq!(dom.children(table), children);
}

#[test]
fn reading_a_row_uses_its_own_table_and_omits_the_row_separator() {
    let (mut dom, root) = fixture();
    let table = element(&mut dom, root, "table", Display::Table);
    let group = element(&mut dom, table, "tbody", Display::TableRowGroup);
    let row = element(&mut dom, group, "tr", Display::TableRow);
    for value in ["A", "B"] {
        let cell = element(&mut dom, row, "td", Display::TableCell);
        text(&mut dom, cell, value);
    }
    let second = element(&mut dom, group, "tr", Display::TableRow);
    let cell = element(&mut dom, second, "td", Display::TableCell);
    text(&mut dom, cell, "C");
    elidex_layout_table::fixup_table(&mut dom, table).unwrap();
    assert_eq!(
        rendered_text_items(&dom, row).unwrap(),
        [Text("A".into()), Tab, Text("B".into())]
    );
    assert_eq!(
        rendered_text_items(&dom, group).unwrap(),
        [
            Text("A".into()),
            Tab,
            Text("B".into()),
            LineFeed,
            Text("C".into())
        ]
    );
}
