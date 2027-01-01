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
    assert_eq!(
        rendered_text_items(&mut dom, span).unwrap(),
        [Text("b".into())]
    );
    assert_eq!(
        rendered_text_items(&mut dom, root).unwrap(),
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
        rendered_text_items(&mut dom, span).unwrap(),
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
    assert_eq!(rendered_text_items(&mut dom, detached), None);
    let hidden = element(&mut dom, root, "div", Display::None);
    let child = element(&mut dom, hidden, "div", Display::Block);
    text(&mut dom, child, "hidden");
    assert_eq!(rendered_text_items(&mut dom, child), None);
    assert!(rendered_text_items(&mut dom, root).unwrap().is_empty());
    let contents = element(&mut dom, root, "span", Display::Contents);
    text(&mut dom, contents, "shown");
    assert_eq!(rendered_text_items(&mut dom, contents), None);
    assert_eq!(
        rendered_text_items(&mut dom, root).unwrap(),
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
        rendered_text_items(&mut dom, root).unwrap(),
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
        rendered_text_items(&mut dom, root).unwrap(),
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
        rendered_text_items(&mut dom, table).unwrap(),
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
        rendered_text_items(&mut dom, row).unwrap(),
        [Text("A".into()), Tab, Text("B".into())]
    );
    assert_eq!(
        rendered_text_items(&mut dom, group).unwrap(),
        [
            Text("A".into()),
            Tab,
            Text("B".into()),
            LineFeed,
            Text("C".into())
        ]
    );
}

#[test]
fn preformatted_whitespace_between_table_boxes_has_no_text_box() {
    let (mut dom, root) = fixture();
    let table = element(&mut dom, root, "table", Display::Table);
    let group = element(&mut dom, table, "tbody", Display::TableRowGroup);
    let row = element(&mut dom, group, "tr", Display::TableRow);
    let a = element(&mut dom, row, "td", Display::TableCell);
    text(&mut dom, a, "A");
    text(&mut dom, row, "  ");
    let b = element(&mut dom, row, "td", Display::TableCell);
    text(&mut dom, b, "B");
    text(&mut dom, group, "\n  ");
    let next = element(&mut dom, group, "tr", Display::TableRow);
    let c = element(&mut dom, next, "td", Display::TableCell);
    text(&mut dom, c, "C");
    text(&mut dom, table, "\n");
    for node in [root, table, group, row, a, b, next, c] {
        dom.world_mut()
            .get::<&mut ComputedStyle>(node)
            .unwrap()
            .white_space = elidex_plugin::WhiteSpace::Pre;
    }
    elidex_layout_table::fixup_table(&mut dom, table).unwrap();
    assert_eq!(
        rendered_text_items(&mut dom, table).unwrap(),
        [
            Text("A".into()),
            Tab,
            Text("B".into()),
            LineFeed,
            Text("C".into())
        ]
    );
}

#[test]
fn columns_do_not_render_child_boxes() {
    let (mut dom, root) = fixture();
    let table = element(&mut dom, root, "table", Display::Table);
    let group = element(&mut dom, table, "colgroup", Display::TableColumnGroup);
    let column = element(&mut dom, group, "col", Display::TableColumn);
    let block = element(&mut dom, column, "div", Display::Block);
    text(&mut dom, block, "not rendered");
    assert!(rendered_text_items(&mut dom, table).unwrap().is_empty());
    assert_eq!(rendered_text_items(&mut dom, block), None);
}

#[test]
fn flex_and_grid_skip_only_whitespace_sequences_even_in_pre() {
    for display in [Display::Flex, Display::Grid] {
        let (mut dom, root) = fixture();
        let container = element(&mut dom, root, "div", display);
        dom.world_mut()
            .get::<&mut ComputedStyle>(container)
            .unwrap()
            .white_space = elidex_plugin::WhiteSpace::Pre;
        text(&mut dom, container, " ");
        text(&mut dom, container, "Hello");
        let first = element(&mut dom, container, "span", Display::Inline);
        text(&mut dom, first, "A");
        text(&mut dom, container, "\n");
        let second = element(&mut dom, container, "span", Display::Inline);
        text(&mut dom, second, "B");
        assert_eq!(
            rendered_text_items(&mut dom, container).unwrap(),
            [
                Text(" ".into()),
                Text("Hello".into()),
                Text("A".into()),
                Text("B".into())
            ],
            "{display:?}"
        );
    }
}

#[test]
fn generated_before_and_after_are_never_authored_text() {
    use elidex_plugin::Position;
    for (display, position) in [
        (Display::Inline, Position::Static),
        (Display::Block, Position::Static),
        (Display::InlineBlock, Position::Static),
        (Display::Inline, Position::Absolute),
    ] {
        let (mut dom, root) = fixture();
        for value in ["before", "authored", "after"] {
            let node = dom.create_text_ownerless_fixture(value);
            assert!(dom.append_child(root, node));
            if value != "authored" {
                dom.mark_pseudo_element(
                    node,
                    root,
                    if value == "before" {
                        elidex_ecs::PseudoElementMarker::Before
                    } else {
                        elidex_ecs::PseudoElementMarker::After
                    },
                );
                dom.world_mut()
                    .insert_one(
                        node,
                        ComputedStyle {
                            display,
                            position,
                            ..Default::default()
                        },
                    )
                    .unwrap();
            }
        }
        assert_eq!(
            rendered_text_items(&mut dom, root).unwrap(),
            [Text("authored".into())],
            "{display:?} {position:?}"
        );
    }
}

#[test]
fn siblings_share_one_index_until_the_next_screen_pass() {
    let (mut dom, root) = fixture();
    let left = element(&mut dom, root, "span", Display::Inline);
    let right = element(&mut dom, root, "span", Display::Inline);
    text(&mut dom, left, "a ");
    text(&mut dom, right, " b ");
    dom.screen_layout_pass(|_| ());
    assert!(dom.world().get::<&super::InlineText>(root).is_err());
    assert_eq!(
        rendered_text_items(&mut dom, right).unwrap(),
        [Text("b".into())]
    );
    let first = {
        dom.world()
            .get::<&super::InlineText>(root)
            .unwrap()
            .entries
            .as_ptr()
    };

    assert_eq!(
        rendered_text_items(&mut dom, left).unwrap(),
        [Text("a ".into())]
    );
    assert_eq!(
        first,
        dom.world()
            .get::<&super::InlineText>(root)
            .unwrap()
            .entries
            .as_ptr()
    );
    text(&mut dom, root, "c");
    dom.screen_layout_pass(|_| ());
    assert_eq!(
        rendered_text_items(&mut dom, right).unwrap(),
        [Text("b ".into())]
    );
    assert_eq!(
        dom.world()
            .get::<&super::InlineText>(root)
            .unwrap()
            .generation,
        dom.published_screen_generation().unwrap()
    );
}

#[test]
fn index_storage_tracks_text_bytes_and_source_count() {
    let (mut dom, root) = fixture();
    let mut last = root;
    for _ in 0..2_000 {
        last = element(&mut dom, root, "span", Display::Inline);
        text(&mut dom, last, "x");
    }
    dom.screen_layout_pass(|_| ());
    assert_eq!(
        rendered_text_items(&mut dom, last).unwrap(),
        [Text("x".into())]
    );
    let index = dom.world().get::<&super::InlineText>(root).unwrap();
    assert_eq!(index.entries.len(), 2_000);
    assert_eq!(index.text.len(), 2_000);
    let bytes =
        std::mem::size_of_val(&*index) + std::mem::size_of_val(&*index.entries) + index.text.len();
    eprintln!("inline index retained {bytes} bytes");
}

#[test]
fn indexed_inline_text_matches_scoped_collection_in_tree_order() {
    let (mut dom, root) = fixture();
    let span = element(&mut dom, root, "span", Display::Inline);
    let last = dom.create_text_ownerless_fixture(" 終😄");
    text(&mut dom, span, "日🌊本 ");
    element(&mut dom, span, "br", Display::Inline);
    let block = element(&mut dom, root, "div", Display::Block);
    text(&mut dom, block, "別");
    let tail = element(&mut dom, root, "span", Display::Inline);
    text(&mut dom, tail, "最初");
    let atomic = element(&mut dom, tail, "span", Display::InlineBlock);
    text(&mut dom, atomic, "箱🌕");
    assert!(dom.append_child(tail, last));

    // Without a published generation the same collector filters by scope.
    let expected = [span, tail].map(|e| rendered_text_items(&mut dom, e).unwrap());
    assert!(expected[0].contains(&LineFeed));
    assert!(expected[1].contains(&Text("箱🌕".into())));
    dom.screen_layout_pass(|_| ());
    for (e, items) in [span, tail].into_iter().zip(expected) {
        assert_eq!(rendered_text_items(&mut dom, e).unwrap(), items);
    }
}

#[test]
fn a_partial_inline_collection_is_not_cached() {
    let (mut dom, root) = fixture();
    let child = element(&mut dom, root, "span", Display::Inline);
    text(&mut dom, child, "read again");
    dom.screen_layout_pass(|_| ());
    let generation = dom.published_screen_generation();
    elidex_stack::test_seam::with_rendering_space(0, 0, || {
        let _ = rendered_text_items(&mut dom, child);
    });
    assert!(dom.world().get::<&super::InlineText>(root).is_err());
    assert_eq!(
        rendered_text_items(&mut dom, child).unwrap(),
        [Text("read again".into())]
    );
    assert!(dom.world().get::<&super::InlineText>(root).is_ok());
    assert_eq!(dom.published_screen_generation(), generation);
}

#[test]
fn omitted_contents_do_not_publish_an_inline_index() {
    let (mut dom, root) = fixture();
    let span = element(&mut dom, root, "span", Display::Inline);
    text(&mut dom, span, "A");
    let mut parent = root;
    for _ in 0..elidex_layout_block::MAX_LAYOUT_DEPTH {
        parent = element(&mut dom, parent, "span", Display::Contents);
    }
    text(&mut dom, parent, "B");
    dom.screen_layout_pass(|_| ());
    let generation = dom.published_screen_generation().unwrap();
    for _ in 0..2 {
        assert_eq!(
            rendered_text_items(&mut dom, span).unwrap(),
            [Text("A".into())]
        );
        assert!(dom.world().get::<&super::InlineText>(root).is_err());
        assert_eq!(dom.published_screen_generation(), Some(generation));
    }
}

#[test]
fn a_depth_stop_in_contents_before_inline_runs_prevents_caching() {
    // The count limit is intentionally reached before stack space runs out.
    std::thread::Builder::new()
        .stack_size(16 * 1024 * 1024)
        .spawn(|| {
            let (mut dom, root) = fixture();
            let child = element(&mut dom, root, "span", Display::Inline);
            text(&mut dom, child, "visible");
            let mut parent = root;
            for _ in 0..crate::MAX_LAYOUT_DEPTH {
                parent = element(&mut dom, parent, "i", Display::Contents);
            }
            text(&mut dom, parent, "omitted");
            dom.screen_layout_pass(|_| ());
            let stops = elidex_layout_block::limit::Stops::now();
            assert_eq!(
                rendered_text_items(&mut dom, child).unwrap(),
                [Text("visible".into())]
            );
            assert!(stops.interrupted());
            assert!(!stops.short_of_space());
            assert!(dom.world().get::<&super::InlineText>(root).is_err());
        })
        .unwrap()
        .join()
        .unwrap();
}
