use super::*;

// ---------------------------------------------------------------------------
// Basic layout tests
// ---------------------------------------------------------------------------

#[test]
fn layout_tree_assigns_layout_box() {
    let (mut dom, _root, html, body) = build_styled_dom();
    let div = dom.create_element_ownerless_fixture("div", Attributes::default());
    dom.append_child(body, div);
    dom.world_mut().insert_one(
        div,
        ComputedStyle {
            display: Display::Block,
            ..Default::default()
        },
    );

    let font_db = FontDatabase::new();
    layout_tree(&mut dom, Size::new(800.0, 600.0), &font_db);

    // All elements should have LayoutBox
    assert!(dom.world().get::<&LayoutBox>(html).is_ok());
    assert!(dom.world().get::<&LayoutBox>(body).is_ok());
    assert!(dom.world().get::<&LayoutBox>(div).is_ok());
}

#[test]
fn nested_divs_position() {
    let (mut dom, _root, _html, body) = build_styled_dom();
    let div = dom.create_element_ownerless_fixture("div", Attributes::default());
    dom.append_child(body, div);
    dom.world_mut().insert_one(
        div,
        ComputedStyle {
            display: Display::Block,
            ..Default::default()
        },
    );

    let font_db = FontDatabase::new();
    layout_tree(&mut dom, Size::new(800.0, 600.0), &font_db);

    let div_lb = get_layout(&dom, div);
    assert!((div_lb.content.origin.x - 8.0).abs() < f32::EPSILON);
    assert!((div_lb.content.origin.y - 8.0).abs() < f32::EPSILON);
    assert!((div_lb.content.size.width - 784.0).abs() < f32::EPSILON);
}

#[test]
fn body_margin_reflected() {
    let (mut dom, _root, _html, body) = build_styled_dom();
    let font_db = FontDatabase::new();
    layout_tree(&mut dom, Size::new(1024.0, 768.0), &font_db);

    let body_lb = get_layout(&dom, body);
    assert!((body_lb.margin.top - 8.0).abs() < f32::EPSILON);
    assert!((body_lb.margin.left - 8.0).abs() < f32::EPSILON);
    assert!((body_lb.content.origin.x - 8.0).abs() < f32::EPSILON);
    assert!((body_lb.content.origin.y - 8.0).abs() < f32::EPSILON);
    assert!((body_lb.content.size.width - 1008.0).abs() < f32::EPSILON);
}

#[test]
fn mixed_block_text_content() {
    let (mut dom, _root, _html, body) = build_styled_dom();
    let div = dom.create_element_ownerless_fixture("div", Attributes::default());
    let text = dom.create_text_ownerless_fixture("Hello world");
    dom.append_child(body, div);
    dom.append_child(body, text);

    dom.world_mut().insert_one(
        div,
        ComputedStyle {
            display: Display::Block,
            height: Dimension::Length(50.0),
            ..Default::default()
        },
    );

    let font_db = FontDatabase::new();
    layout_tree(&mut dom, Size::new(800.0, 600.0), &font_db);

    let body_lb = get_layout(&dom, body);
    assert!(
        body_lb.content.size.height >= 50.0,
        "body height should be at least div height (50), got {}",
        body_lb.content.size.height
    );
}

// ---------------------------------------------------------------------------
// Grid integration tests
// ---------------------------------------------------------------------------

#[test]
fn grid_container_dispatches() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let container = dom.create_element_ownerless_fixture("div", Attributes::default());
    dom.append_child(doc, container);
    dom.world_mut().insert_one(
        container,
        ComputedStyle {
            display: Display::Grid,
            ..Default::default()
        },
    );
    let child = dom.create_element_ownerless_fixture("div", Attributes::default());
    dom.append_child(container, child);
    dom.world_mut().insert_one(
        child,
        ComputedStyle {
            display: Display::Block,
            height: Dimension::Length(50.0),
            ..Default::default()
        },
    );

    let font_db = FontDatabase::new();
    layout_tree(&mut dom, Size::new(800.0, 600.0), &font_db);

    assert!(dom.world().get::<&LayoutBox>(container).is_ok());
    assert!(dom.world().get::<&LayoutBox>(child).is_ok());
}

#[test]
fn grid_nested_in_block() {
    let (mut dom, _root, _html, body) = build_styled_dom();
    let grid = dom.create_element_ownerless_fixture("div", Attributes::default());
    dom.append_child(body, grid);
    dom.world_mut().insert_one(
        grid,
        ComputedStyle {
            display: Display::Grid,
            grid_template_columns: elidex_plugin::GridTrackList::Explicit(
                TrackSection::from_tracks(vec![
                    elidex_plugin::TrackSize::Fr(1.0),
                    elidex_plugin::TrackSize::Fr(1.0),
                ]),
            ),
            ..Default::default()
        },
    );
    let c1 = dom.create_element_ownerless_fixture("div", Attributes::default());
    dom.append_child(grid, c1);
    dom.world_mut().insert_one(
        c1,
        ComputedStyle {
            display: Display::Block,
            height: Dimension::Length(40.0),
            ..Default::default()
        },
    );
    let c2 = dom.create_element_ownerless_fixture("div", Attributes::default());
    dom.append_child(grid, c2);
    dom.world_mut().insert_one(
        c2,
        ComputedStyle {
            display: Display::Block,
            height: Dimension::Length(40.0),
            ..Default::default()
        },
    );

    let font_db = FontDatabase::new();
    layout_tree(&mut dom, Size::new(800.0, 600.0), &font_db);

    let grid_lb = get_layout(&dom, grid);
    let c1_lb = get_layout(&dom, c1);
    let c2_lb = get_layout(&dom, c2);

    assert!(approx_eq(grid_lb.content.origin.x, 8.0));
    assert!(approx_eq(grid_lb.content.size.width, 784.0));
    assert!(approx_eq(c1_lb.content.size.width, 392.0));
    assert!(approx_eq(c2_lb.content.size.width, 392.0));
    assert!(approx_eq(c2_lb.content.origin.x, 400.0));
}

#[test]
fn grid_item_is_flex_container() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let grid = dom.create_element_ownerless_fixture("div", Attributes::default());
    dom.append_child(doc, grid);
    dom.world_mut().insert_one(
        grid,
        ComputedStyle {
            display: Display::Grid,
            grid_template_columns: elidex_plugin::GridTrackList::Explicit(
                TrackSection::from_tracks(vec![elidex_plugin::TrackSize::Length(200.0)]),
            ),
            ..Default::default()
        },
    );
    let flex_item = dom.create_element_ownerless_fixture("div", Attributes::default());
    dom.append_child(grid, flex_item);
    dom.world_mut().insert_one(
        flex_item,
        ComputedStyle {
            display: Display::Flex,
            ..Default::default()
        },
    );
    let inner = dom.create_element_ownerless_fixture("div", Attributes::default());
    dom.append_child(flex_item, inner);
    dom.world_mut().insert_one(
        inner,
        ComputedStyle {
            display: Display::Block,
            width: Dimension::Length(50.0),
            height: Dimension::Length(30.0),
            ..Default::default()
        },
    );

    let font_db = FontDatabase::new();
    layout_tree(&mut dom, Size::new(800.0, 600.0), &font_db);

    let flex_lb = get_layout(&dom, flex_item);
    let inner_lb = get_layout(&dom, inner);

    assert!(approx_eq(flex_lb.content.size.width, 200.0));
    assert!(approx_eq(inner_lb.content.size.width, 50.0));
    assert!(approx_eq(inner_lb.content.size.height, 30.0));
}

#[test]
fn inline_grid_dispatches_to_grid() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let container = dom.create_element_ownerless_fixture("div", Attributes::default());
    dom.append_child(doc, container);
    dom.world_mut().insert_one(
        container,
        ComputedStyle {
            display: Display::InlineGrid,
            grid_template_columns: elidex_plugin::GridTrackList::Explicit(
                TrackSection::from_tracks(vec![
                    elidex_plugin::TrackSize::Length(200.0),
                    elidex_plugin::TrackSize::Length(200.0),
                ]),
            ),
            ..Default::default()
        },
    );
    let c1 = dom.create_element_ownerless_fixture("div", Attributes::default());
    dom.append_child(container, c1);
    dom.world_mut().insert_one(
        c1,
        ComputedStyle {
            display: Display::Block,
            height: Dimension::Length(40.0),
            ..Default::default()
        },
    );

    let font_db = FontDatabase::new();
    layout_tree(&mut dom, Size::new(600.0, 600.0), &font_db);

    let container_lb = get_layout(&dom, container);
    let c1_lb = get_layout(&dom, c1);

    assert!(approx_eq(container_lb.content.size.width, 400.0));
    assert!(approx_eq(c1_lb.content.size.width, 200.0));
}

#[test]
fn viewport_height_enables_root_percentage_height() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let root = dom.create_element_ownerless_fixture("div", Attributes::default());
    dom.append_child(doc, root);
    dom.world_mut().insert_one(
        root,
        ComputedStyle {
            display: Display::Block,
            height: Dimension::Percentage(50.0),
            ..Default::default()
        },
    );

    let font_db = FontDatabase::new();
    layout_tree(&mut dom, Size::new(800.0, 600.0), &font_db);

    let lb = get_layout(&dom, root);
    assert!(approx_eq(lb.content.size.height, 300.0));
}

// ---------------------------------------------------------------------------
// Table integration tests
// ---------------------------------------------------------------------------

#[test]
fn table_dispatches_to_table_layout() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let table = dom.create_element_ownerless_fixture("table", Attributes::default());
    dom.append_child(doc, table);
    dom.world_mut().insert_one(
        table,
        ComputedStyle {
            display: Display::Table,
            ..Default::default()
        },
    );

    let tr = dom.create_element_ownerless_fixture("tr", Attributes::default());
    dom.world_mut().insert_one(
        tr,
        ComputedStyle {
            display: Display::TableRow,
            ..Default::default()
        },
    );
    dom.append_child(table, tr);

    let td = dom.create_element_ownerless_fixture("td", Attributes::default());
    dom.world_mut().insert_one(
        td,
        ComputedStyle {
            display: Display::TableCell,
            height: Dimension::Length(30.0),
            ..Default::default()
        },
    );
    dom.append_child(tr, td);

    let font_db = FontDatabase::new();
    layout_tree(&mut dom, Size::new(600.0, 400.0), &font_db);

    assert!(dom.world().get::<&LayoutBox>(table).is_ok());
    assert!(dom.world().get::<&LayoutBox>(td).is_ok());
    let table_lb = get_layout(&dom, table);
    // CSS Tables 3 §3.9.1: as wide as its columns, and the cell is empty. A block has the 600.
    assert!(approx_eq(table_lb.content.size.width, 0.0));
}

#[test]
fn table_nested_in_block() {
    let (mut dom, _root, _html, body) = build_styled_dom();
    let table = dom.create_element_ownerless_fixture("table", Attributes::default());
    dom.append_child(body, table);
    dom.world_mut().insert_one(
        table,
        ComputedStyle {
            display: Display::Table,
            ..Default::default()
        },
    );

    let tr = dom.create_element_ownerless_fixture("tr", Attributes::default());
    dom.world_mut().insert_one(
        tr,
        ComputedStyle {
            display: Display::TableRow,
            ..Default::default()
        },
    );
    dom.append_child(table, tr);

    let td = dom.create_element_ownerless_fixture("td", Attributes::default());
    dom.world_mut().insert_one(
        td,
        ComputedStyle {
            display: Display::TableCell,
            height: Dimension::Length(30.0),
            ..Default::default()
        },
    );
    dom.append_child(tr, td);

    let font_db = FontDatabase::new();
    layout_tree(&mut dom, Size::new(800.0, 600.0), &font_db);

    let table_lb = get_layout(&dom, table);
    assert!(approx_eq(table_lb.content.origin.x, 8.0));
    // CSS Tables 3 §3.9.1: as wide as its columns, and the cell is empty. A block has the 784.
    assert!(approx_eq(table_lb.content.size.width, 0.0));
}

#[test]
fn table_is_block_level() {
    assert!(elidex_layout_block::block::is_block_level(Display::Table));
    assert!(!elidex_layout_block::block::is_block_level(
        Display::InlineTable
    ));
    assert!(elidex_layout_block::block::is_block_level(
        Display::TableCaption
    ));
    assert!(elidex_layout_block::block::is_block_level(
        Display::TableRow
    ));
    assert!(elidex_layout_block::block::is_block_level(
        Display::TableCell
    ));
    assert!(elidex_layout_block::block::is_block_level(
        Display::TableRowGroup
    ));
    assert!(elidex_layout_block::block::is_block_level(
        Display::TableHeaderGroup
    ));
    assert!(elidex_layout_block::block::is_block_level(
        Display::TableFooterGroup
    ));
}

#[test]
fn table_item_is_flex_container() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let table = dom.create_element_ownerless_fixture("table", Attributes::default());
    dom.append_child(doc, table);
    dom.world_mut().insert_one(
        table,
        ComputedStyle {
            display: Display::Table,
            ..Default::default()
        },
    );

    let tr = dom.create_element_ownerless_fixture("tr", Attributes::default());
    dom.world_mut().insert_one(
        tr,
        ComputedStyle {
            display: Display::TableRow,
            ..Default::default()
        },
    );
    dom.append_child(table, tr);

    let td = dom.create_element_ownerless_fixture("td", Attributes::default());
    dom.world_mut().insert_one(
        td,
        ComputedStyle {
            display: Display::TableCell,
            ..Default::default()
        },
    );
    dom.append_child(tr, td);

    let flex = dom.create_element_ownerless_fixture("div", Attributes::default());
    dom.world_mut().insert_one(
        flex,
        ComputedStyle {
            display: Display::Flex,
            ..Default::default()
        },
    );
    dom.append_child(td, flex);

    let inner = dom.create_element_ownerless_fixture("div", Attributes::default());
    dom.world_mut().insert_one(
        inner,
        ComputedStyle {
            display: Display::Block,
            width: Dimension::Length(50.0),
            height: Dimension::Length(30.0),
            ..Default::default()
        },
    );
    dom.append_child(flex, inner);

    let font_db = FontDatabase::new();
    layout_tree(&mut dom, Size::new(600.0, 400.0), &font_db);

    assert!(dom.world().get::<&LayoutBox>(table).is_ok());
    assert!(dom.world().get::<&LayoutBox>(flex).is_ok());
    assert!(dom.world().get::<&LayoutBox>(inner).is_ok());
    let inner_lb = get_layout(&dom, inner);
    assert!(approx_eq(inner_lb.content.size.height, 30.0));
}

// ---------------------------------------------------------------------------
// Anonymous table wrapper tests (G6)
// ---------------------------------------------------------------------------

#[test]
fn orphan_row_wrapped_in_anonymous_table() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let div = dom.create_element_ownerless_fixture("div", Attributes::default());
    dom.append_child(doc, div);
    dom.world_mut().insert_one(
        div,
        ComputedStyle {
            display: Display::Block,
            ..Default::default()
        },
    );

    let tr = dom.create_element_ownerless_fixture("tr", Attributes::default());
    dom.world_mut().insert_one(
        tr,
        ComputedStyle {
            display: Display::TableRow,
            ..Default::default()
        },
    );
    dom.append_child(div, tr);

    let td = dom.create_element_ownerless_fixture("td", Attributes::default());
    dom.world_mut().insert_one(
        td,
        ComputedStyle {
            display: Display::TableCell,
            height: Dimension::Length(20.0),
            ..Default::default()
        },
    );
    dom.append_child(tr, td);

    let font_db = FontDatabase::new();
    layout_tree(&mut dom, Size::new(600.0, 400.0), &font_db);

    assert!(dom.world().get::<&LayoutBox>(td).is_ok());
}

#[test]
fn orphan_row_group_wrapped_in_anonymous_table() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let div = dom.create_element_ownerless_fixture("div", Attributes::default());
    dom.append_child(doc, div);
    dom.world_mut().insert_one(
        div,
        ComputedStyle {
            display: Display::Block,
            ..Default::default()
        },
    );

    let tbody = dom.create_element_ownerless_fixture("tbody", Attributes::default());
    dom.world_mut().insert_one(
        tbody,
        ComputedStyle {
            display: Display::TableRowGroup,
            ..Default::default()
        },
    );
    dom.append_child(div, tbody);

    let tr = dom.create_element_ownerless_fixture("tr", Attributes::default());
    dom.world_mut().insert_one(
        tr,
        ComputedStyle {
            display: Display::TableRow,
            ..Default::default()
        },
    );
    dom.append_child(tbody, tr);

    let td = dom.create_element_ownerless_fixture("td", Attributes::default());
    dom.world_mut().insert_one(
        td,
        ComputedStyle {
            display: Display::TableCell,
            height: Dimension::Length(20.0),
            ..Default::default()
        },
    );
    dom.append_child(tr, td);

    let font_db = FontDatabase::new();
    layout_tree(&mut dom, Size::new(600.0, 400.0), &font_db);

    assert!(dom.world().get::<&LayoutBox>(td).is_ok());
}

// ---------------------------------------------------------------------------
// F-3: Grid/InlineGrid trigger anonymous table wrappers
// ---------------------------------------------------------------------------

#[test]
fn orphan_row_in_grid_wrapped_in_anonymous_table() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let grid = dom.create_element_ownerless_fixture("div", Attributes::default());
    dom.append_child(doc, grid);
    dom.world_mut().insert_one(
        grid,
        ComputedStyle {
            display: Display::Grid,
            ..Default::default()
        },
    );

    let tr = dom.create_element_ownerless_fixture("tr", Attributes::default());
    dom.world_mut().insert_one(
        tr,
        ComputedStyle {
            display: Display::TableRow,
            ..Default::default()
        },
    );
    dom.append_child(grid, tr);

    let td = dom.create_element_ownerless_fixture("td", Attributes::default());
    dom.world_mut().insert_one(
        td,
        ComputedStyle {
            display: Display::TableCell,
            height: Dimension::Length(20.0),
            ..Default::default()
        },
    );
    dom.append_child(tr, td);

    let font_db = FontDatabase::new();
    layout_tree(&mut dom, Size::new(600.0, 400.0), &font_db);

    assert!(
        dom.world().get::<&LayoutBox>(td).is_ok(),
        "Orphan <tr> in grid should be wrapped in anonymous table"
    );
}

#[test]
fn orphan_row_in_flex_wrapped_in_anonymous_table() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let flex = dom.create_element_ownerless_fixture("div", Attributes::default());
    dom.append_child(doc, flex);
    dom.world_mut().insert_one(
        flex,
        ComputedStyle {
            display: Display::Flex,
            ..Default::default()
        },
    );

    let tr = dom.create_element_ownerless_fixture("tr", Attributes::default());
    dom.world_mut().insert_one(
        tr,
        ComputedStyle {
            display: Display::TableRow,
            ..Default::default()
        },
    );
    dom.append_child(flex, tr);

    let td = dom.create_element_ownerless_fixture("td", Attributes::default());
    dom.world_mut().insert_one(
        td,
        ComputedStyle {
            display: Display::TableCell,
            height: Dimension::Length(20.0),
            ..Default::default()
        },
    );
    dom.append_child(tr, td);

    let font_db = FontDatabase::new();
    layout_tree(&mut dom, Size::new(600.0, 400.0), &font_db);

    assert!(
        dom.world().get::<&LayoutBox>(td).is_ok(),
        "Orphan <tr> in flex should be wrapped in anonymous table"
    );
}

// ---------------------------------------------------------------------------
// F-4: Orphan table-cell → anonymous row → anonymous table (§17.2.1 Rule 2+3)
// ---------------------------------------------------------------------------

#[test]
fn orphan_cell_wrapped_in_anonymous_row_and_table() {
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let div = dom.create_element_ownerless_fixture("div", Attributes::default());
    dom.append_child(doc, div);
    dom.world_mut().insert_one(
        div,
        ComputedStyle {
            display: Display::Block,
            ..Default::default()
        },
    );

    let td = dom.create_element_ownerless_fixture("td", Attributes::default());
    dom.world_mut().insert_one(
        td,
        ComputedStyle {
            display: Display::TableCell,
            height: Dimension::Length(30.0),
            ..Default::default()
        },
    );
    dom.append_child(div, td);

    let font_db = FontDatabase::new();
    layout_tree(&mut dom, Size::new(600.0, 400.0), &font_db);

    assert!(
        dom.world().get::<&LayoutBox>(td).is_ok(),
        "Orphan <td> in <div> should be wrapped in anonymous row + table"
    );
}

// ---------------------------------------------------------------------------
// Slice 3p-b-2 — relpos atomic inline reposition preserves the relative offset
// ---------------------------------------------------------------------------

#[test]
fn relpos_atomic_inline_reposition_preserves_offset() {
    // A `position:relative` atomic inline (inline-block) in an IFC is repositioned to
    // its on-line position while PRESERVING the relative offset that the real
    // `dispatch_layout_child` bakes (slice 3p-b-2). `<body><div><ib1/><ib2/></div>`:
    // ib1 is a sibling atomic so ib2 is NOT first in the IFC (it is repositioned off
    // the content-origin placement); ib2 with `left:10;top:5` lands exactly 10/5 past
    // where the same atomic lands when static. Two runs isolate the offset (cancel
    // out the body margin / div origin / ib1 advance / the inline-block sizing
    // details — whatever on-line position ib2 gets, the relpos run adds (10,5)). This
    // needs the REAL dispatcher (which applies `apply_relative_offset`) — the
    // `layout_block_only` stub in the layout-block unit tests does not, so the
    // offset-preservation crux lives here.
    fn layout_two_inline_blocks(relpos: bool) -> (EcsDom, Entity) {
        let (mut dom, _root, _html, body) = build_styled_dom();
        let div = dom.create_element_ownerless_fixture("div", Attributes::default());
        dom.append_child(body, div);
        dom.world_mut().insert_one(
            div,
            ComputedStyle {
                display: Display::Block,
                ..Default::default()
            },
        );
        // ib1: a sibling static inline-block, so ib2 is not the IFC's first in-flow
        // box and the reposition must move ib2 off the content-origin placement.
        let ib1 = dom.create_element_ownerless_fixture("span", Attributes::default());
        dom.append_child(div, ib1);
        dom.world_mut().insert_one(
            ib1,
            ComputedStyle {
                display: Display::InlineBlock,
                width: Dimension::Length(30.0),
                height: Dimension::Length(20.0),
                ..Default::default()
            },
        );
        // ib2: the atomic under test — static (baseline) or relative left:10/top:5.
        let ib2 = dom.create_element_ownerless_fixture("span", Attributes::default());
        dom.append_child(div, ib2);
        dom.world_mut().insert_one(
            ib2,
            ComputedStyle {
                display: Display::InlineBlock,
                position: if relpos {
                    Position::Relative
                } else {
                    Position::Static
                },
                left: if relpos {
                    Dimension::Length(10.0)
                } else {
                    Dimension::Auto
                },
                top: if relpos {
                    Dimension::Length(5.0)
                } else {
                    Dimension::Auto
                },
                width: Dimension::Length(20.0),
                height: Dimension::Length(20.0),
                ..Default::default()
            },
        );
        let font_db = FontDatabase::new();
        layout_tree(&mut dom, Size::new(800.0, 600.0), &font_db);
        (dom, ib2)
    }

    let (static_dom, static_ib2) = layout_two_inline_blocks(false);
    let static_box = get_layout(&static_dom, static_ib2);
    let (rel_dom, rel_ib2) = layout_two_inline_blocks(true);
    let rel_box = get_layout(&rel_dom, rel_ib2);

    // The reposition ran: the static ib2 is NOT left at the IFC content-origin
    // placement (8,8) where `layout_atomic_items` initially put it — it moved to its
    // on-line position (after ib1 on the same line, or on the next line, depending on
    // inline-block sizing; either way off the origin).
    assert!(
        !approx_eq(static_box.content.origin.x, 8.0)
            || !approx_eq(static_box.content.origin.y, 8.0),
        "static ib2 repositioned off the IFC content origin (8,8), got {:?}",
        static_box.content.origin
    );
    // The relpos ib2 = the same on-line position + the (left:10, top:5) offset, i.e.
    // the offset is preserved through the reposition, not stripped or doubled.
    assert!(
        approx_eq(rel_box.content.origin.x, static_box.content.origin.x + 10.0),
        "relpos atomic x = on-line + left:10 (offset preserved): static={}, rel={}",
        static_box.content.origin.x,
        rel_box.content.origin.x
    );
    assert!(
        approx_eq(rel_box.content.origin.y, static_box.content.origin.y + 5.0),
        "relpos atomic y = on-line + top:5 (offset preserved): static={}, rel={}",
        static_box.content.origin.y,
        rel_box.content.origin.y
    );
}

#[test]
fn multicol_in_table_cell_writes_no_duplicate_box_fragments() {
    // P1 (Z-1b-0): a table cell is laid out TWICE per layout pass — a height-probe
    // at a temporary position (`elidex-layout-table` `cell_input`) + a final
    // relayout at the resolved position. The height-probe is a throwaway
    // measurement, so it is marked `Probe::Layout`; otherwise a multicol inside
    // the cell would run `commit_columns` on BOTH passes with
    // `Probe::No` and APPEND duplicate per-column box fragments to the
    // append-only standalone store (which has no per-(entity, fragmentainer)
    // dedup). With the probe mark, the spanning div gets exactly its 2 real
    // fragments (one per column), not 4. (Flex's measure pass already uses
    // `..LayoutInput::probe`; this pins the table analogue.)
    use elidex_plugin::ColumnFill;
    let (mut dom, _root, _html, body) = build_styled_dom();

    let table = dom.create_element_ownerless_fixture("div", Attributes::default());
    dom.append_child(body, table);
    let _ = dom.world_mut().insert_one(
        table,
        ComputedStyle {
            display: Display::Table,
            ..Default::default()
        },
    );
    let cell = dom.create_element_ownerless_fixture("div", Attributes::default());
    dom.append_child(table, cell);
    let _ = dom.world_mut().insert_one(
        cell,
        ComputedStyle {
            display: Display::TableCell,
            ..Default::default()
        },
    );
    // A multicol in the cell: 2 columns, 50px tall → its spanning div breaks col-0/col-1.
    let mc = dom.create_element_ownerless_fixture("div", Attributes::default());
    dom.append_child(cell, mc);
    let _ = dom.world_mut().insert_one(
        mc,
        ComputedStyle {
            display: Display::Block,
            column_count: Some(2),
            column_fill: ColumnFill::Auto,
            height: Dimension::Length(50.0),
            ..Default::default()
        },
    );
    let span = dom.create_element_ownerless_fixture("div", Attributes::default());
    dom.append_child(mc, span);
    let _ = dom.world_mut().insert_one(
        span,
        ComputedStyle {
            display: Display::Block,
            ..Default::default()
        },
    );
    for _ in 0..2 {
        let part = dom.create_element_ownerless_fixture("div", Attributes::default());
        dom.append_child(span, part);
        let _ = dom.world_mut().insert_one(
            part,
            ComputedStyle {
                display: Display::Block,
                height: Dimension::Length(50.0),
                ..Default::default()
            },
        );
    }

    let font_db = FontDatabase::new();
    layout_tree(&mut dom, Size::new(800.0, 600.0), &font_db);

    let cols: Vec<u32> = dom
        .fragment_tree()
        .fragments_for(span)
        .map(|n| n.fragmentainer)
        .collect();
    assert_eq!(
        cols.len(),
        2,
        "multicol-in-table-cell span gets exactly 2 box fragments (height-probe suppressed, no duplicate), got {cols:?}"
    );
}

#[test]
fn first_child_dispatch_uses_published_display_through_contents() {
    let (mut dom, _, _, body) = build_styled_dom();
    let mut parent = body;
    for tag in ["section", "label", "span", "b", "i"] {
        let node = dom.create_element_ownerless_fixture(tag, Attributes::default());
        assert!(dom.append_child(parent, node));
        parent = node;
    }
    let item = dom.get_parent(parent).unwrap();
    let viewport = Size::new(200., 150.);
    let font_db = FontDatabase::new();
    let input = LayoutInput {
        available_height_if_indefinite: None,
        basis: elidex_layout_block::PercentageBasis::horizontal(CssSize::definite(200., 150.)),
        item_context: elidex_layout_block::ItemContext::NormalFlow,
        assigned: elidex_layout_block::UsedAssignment::default(),
        containing: CssSize::definite(200., 150.),
        offset: Point::ZERO,
        font_db: &font_db,
        depth: 0,
        float_ctx: None,
        scroll_limits: elidex_layout_block::ScrollLimits::default(),
        viewport: Some(viewport),
        fragmentainer: None,
        break_token: None,
        subgrid: None,
        layout_generation: 0,
        probe: elidex_layout_block::Probe::No,
    };
    for (inner, display, width) in [
        ("contents", Display::Flex, 200.),
        ("block", Display::InlineFlex, 20.),
    ] {
        let sheet = elidex_css::parse_stylesheet(
            &format!(
                "body {{margin:0}} section {{display:flex;flex-direction:column;width:200px}}
             label {{display:contents}} span {{display:{inner};color:red}}
             b {{display:inline-flex}} i {{display:block;width:20px;height:10px}}"
            ),
            elidex_css::Origin::Author,
        );
        elidex_style::resolve_styles(&mut dom, &[&sheet], viewport);
        {
            let style = dom.world().get::<&ComputedStyle>(item).unwrap();
            assert_eq!(style.display, display);
            assert_eq!(style.width, Dimension::Auto);
            assert_eq!(style.color, elidex_plugin::CssColor::RED);
        }
        // Enter the real dispatcher before any parent collection or placement override.
        FIRST_FORMATTER.set(None);
        let first = dispatch_layout_child(&mut dom, item, &input);
        assert_eq!(
            FIRST_FORMATTER.take(),
            Some(DispatchObservation {
                entity: item,
                formatter: std::any::type_name_of_val(&elidex_layout_flex::layout_flex),
                incoming_width: 200.,
                containing_width: 200.,
                assigned_width: (display == Display::InlineFlex).then_some(width),
                shrink_to_fit: display == Display::InlineFlex,
            })
        );
        assert!(
            approx_eq(first.layout_box.content.size.width, width),
            "first dispatch: {inner}, {:?}",
            first.layout_box.content
        );
        layout_tree(&mut dom, viewport, &font_db);
        assert!(
            approx_eq(get_layout(&dom, item).content.size.width, width),
            "final: {inner}, {:?}",
            get_layout(&dom, item).content
        );
    }
}
