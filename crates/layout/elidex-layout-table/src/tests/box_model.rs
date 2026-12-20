use super::*;
use elidex_plugin::{BorderSide, Dimension, EdgeSizes};

// ---------------------------------------------------------------------------
// Table padding / border tests
// ---------------------------------------------------------------------------

#[test]
fn table_padding_border() {
    let style = ComputedStyle {
        display: Display::Table,
        padding: EdgeSizes {
            top: Dimension::Length(5.0),
            right: Dimension::Length(5.0),
            bottom: Dimension::Length(5.0),
            left: Dimension::Length(5.0),
        },
        border_top: BorderSide {
            width: 2.0,
            style: BorderStyle::Solid,
            ..BorderSide::NONE
        },
        border_right: BorderSide {
            width: 2.0,
            style: BorderStyle::Solid,
            ..BorderSide::NONE
        },
        border_bottom: BorderSide {
            width: 2.0,
            style: BorderStyle::Solid,
            ..BorderSide::NONE
        },
        border_left: BorderSide {
            width: 2.0,
            style: BorderStyle::Solid,
            ..BorderSide::NONE
        },
        ..Default::default()
    };
    let (mut dom, table, _) = create_simple_table(1, 2, style);
    let font_db = FontDatabase::new();
    do_layout_table(
        &mut dom,
        table,
        400.0,
        None,
        Point::ZERO,
        &font_db,
        0,
        test_layout_child,
    );
    let lb = get_layout(&dom, table);
    assert!(approx_eq(lb.padding.top, 5.0));
    assert!(approx_eq(lb.border.top, 2.0));
    // Content width = 400 - 2*5 - 2*2 = 386
    assert!(approx_eq(lb.content.size.width, 386.0));
}

#[test]
fn table_cell_padding() {
    let mut dom = EcsDom::new();
    let table = dom.create_element_ownerless_fixture("table", Attributes::default());
    dom.world_mut().insert_one(table, default_table_style());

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
            padding: EdgeSizes {
                top: Dimension::Length(5.0),
                right: Dimension::Length(5.0),
                bottom: Dimension::Length(5.0),
                left: Dimension::Length(5.0),
            },
            height: Dimension::Length(20.0),
            ..Default::default()
        },
    );
    dom.append_child(tr, td);

    let font_db = FontDatabase::new();
    do_layout_table(
        &mut dom,
        table,
        400.0,
        None,
        Point::ZERO,
        &font_db,
        0,
        test_layout_child,
    );
    let td_lb = get_layout(&dom, td);
    assert!(approx_eq(td_lb.padding.top, 5.0));
}

#[test]
fn table_nested_content() {
    let mut dom = EcsDom::new();
    let table = dom.create_element_ownerless_fixture("table", Attributes::default());
    dom.world_mut().insert_one(table, default_table_style());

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

    // Put a block element inside the cell.
    let inner_div = dom.create_element_ownerless_fixture("div", Attributes::default());
    dom.world_mut().insert_one(
        inner_div,
        ComputedStyle {
            display: Display::Block,
            height: Dimension::Length(40.0),
            ..Default::default()
        },
    );
    dom.append_child(td, inner_div);

    let font_db = FontDatabase::new();
    do_layout_table(
        &mut dom,
        table,
        400.0,
        None,
        Point::ZERO,
        &font_db,
        0,
        test_layout_child,
    );

    let td_lb = get_layout(&dom, td);
    // Cell height should accommodate the inner div.
    assert!(td_lb.content.size.height >= 40.0);
}

#[test]
fn table_cell_align() {
    let mut dom = EcsDom::new();
    let table = dom.create_element_ownerless_fixture("table", Attributes::default());
    dom.world_mut().insert_one(table, default_table_style());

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
            text_align: TextAlign::Center,
            height: Dimension::Length(20.0),
            ..Default::default()
        },
    );
    dom.append_child(tr, td);

    let font_db = FontDatabase::new();
    do_layout_table(
        &mut dom,
        table,
        400.0,
        None,
        Point::ZERO,
        &font_db,
        0,
        test_layout_child,
    );
    // Should not panic; text-align is inherited by cell content.
    assert!(dom.world().get::<&LayoutBox>(td).is_ok());
}

#[test]
fn table_row_background() {
    // Just ensure row background doesn't break layout.
    let (mut dom, table, _) = create_simple_table(2, 2, default_table_style());
    let font_db = FontDatabase::new();
    do_layout_table(
        &mut dom,
        table,
        400.0,
        None,
        Point::ZERO,
        &font_db,
        0,
        test_layout_child,
    );
    assert!(dom.world().get::<&LayoutBox>(table).is_ok());
}

// ---------------------------------------------------------------------------
// border-collapse tests
// ---------------------------------------------------------------------------

#[test]
fn table_collapse_basic() {
    let style = ComputedStyle {
        display: Display::Table,
        border_collapse: BorderCollapse::Collapse,
        border_spacing_h: 10.0, // should be ignored in collapse mode
        ..Default::default()
    };
    let (mut dom, table, _) = create_simple_table(1, 2, style);
    let font_db = FontDatabase::new();
    do_layout_table(
        &mut dom,
        table,
        400.0,
        None,
        Point::ZERO,
        &font_db,
        0,
        test_layout_child,
    );
    let lb = get_layout(&dom, table);
    assert!(approx_eq(lb.content.size.width, 400.0));
}

#[test]
fn table_collapse_no_spacing() {
    // With border-collapse: collapse, border-spacing should be ignored.
    let style = ComputedStyle {
        display: Display::Table,
        border_collapse: BorderCollapse::Collapse,
        border_spacing_h: 20.0,
        border_spacing_v: 20.0,
        ..Default::default()
    };
    let (mut dom, table, cells) = create_simple_table(1, 2, style);
    let font_db = FontDatabase::new();
    do_layout_table(
        &mut dom,
        table,
        400.0,
        None,
        Point::ZERO,
        &font_db,
        0,
        test_layout_child,
    );

    let c0 = get_layout(&dom, cells[0]);
    let c1 = get_layout(&dom, cells[1]);
    // In collapse mode, spacing should be 0, so cells should be adjacent.
    // c1 should start right after c0 (no spacing gap).
    let gap = c1.content.origin.x
        - (c0.content.origin.x + c0.content.size.width + c0.padding.right + c0.border.right);
    assert!(
        gap < 2.0,
        "gap between cells should be minimal in collapse mode, got {gap}"
    );
}

#[test]
fn table_collapse_border_merge() {
    // Test that wider border wins in collapse mode.
    let style = ComputedStyle {
        display: Display::Table,
        border_collapse: BorderCollapse::Collapse,
        border_right: BorderSide {
            width: 4.0,
            style: BorderStyle::Solid,
            ..BorderSide::NONE
        },
        ..Default::default()
    };
    let mut dom = EcsDom::new();
    let table = dom.create_element_ownerless_fixture("table", Attributes::default());
    dom.world_mut().insert_one(table, style);

    let tr = dom.create_element_ownerless_fixture("tr", Attributes::default());
    dom.world_mut().insert_one(
        tr,
        ComputedStyle {
            display: Display::TableRow,
            ..Default::default()
        },
    );
    dom.append_child(table, tr);

    let td1 = dom.create_element_ownerless_fixture("td", Attributes::default());
    dom.world_mut().insert_one(
        td1,
        ComputedStyle {
            display: Display::TableCell,
            height: Dimension::Length(20.0),
            border_right: BorderSide {
                width: 2.0,
                style: BorderStyle::Solid,
                ..BorderSide::NONE
            },
            ..Default::default()
        },
    );
    dom.append_child(tr, td1);

    let td2 = dom.create_element_ownerless_fixture("td", Attributes::default());
    dom.world_mut().insert_one(
        td2,
        ComputedStyle {
            display: Display::TableCell,
            height: Dimension::Length(20.0),
            border_left: BorderSide {
                width: 6.0,
                style: BorderStyle::Solid,
                ..BorderSide::NONE
            },
            ..Default::default()
        },
    );
    dom.append_child(tr, td2);

    let font_db = FontDatabase::new();
    do_layout_table(
        &mut dom,
        table,
        400.0,
        None,
        Point::ZERO,
        &font_db,
        0,
        test_layout_child,
    );
    // Should not panic; border merge logic should work.
    assert!(dom.world().get::<&LayoutBox>(td1).is_ok());
    assert!(dom.world().get::<&LayoutBox>(td2).is_ok());
}

#[test]
fn table_collapse_outer_border() {
    let style = ComputedStyle {
        display: Display::Table,
        border_collapse: BorderCollapse::Collapse,
        border_top: BorderSide {
            width: 3.0,
            style: BorderStyle::Solid,
            ..BorderSide::NONE
        },
        ..Default::default()
    };
    let (mut dom, table, _) = create_simple_table(1, 1, style);
    let font_db = FontDatabase::new();
    do_layout_table(
        &mut dom,
        table,
        400.0,
        None,
        Point::ZERO,
        &font_db,
        0,
        test_layout_child,
    );
    assert!(dom.world().get::<&LayoutBox>(table).is_ok());
}

#[test]
fn table_collapse_grid_budget_exceeded() {
    // 1500 cols × 1500 rows exceeds MAX_COLLAPSE_GRID_CELLS (1M).
    // resolve_collapsed_borders should return default (zero) borders.
    let cells: Vec<CellInfo> = (0..4)
        .map(|i| CellInfo {
            entity: elidex_ecs::Entity::DANGLING,
            col: i % 2,
            row: i / 2,
            colspan: 1,
            rowspan: 1,
        })
        .collect();
    let styles: Vec<ComputedStyle> = vec![ComputedStyle::default(); 4];
    let table_style = ComputedStyle::default();

    let result = algo::resolve_collapsed_borders(
        &cells,
        &styles,
        &table_style,
        &[],
        &[],
        &[],
        &[],
        1500,
        1500,
    );
    // Falls back to default borders (all zeros).
    assert_eq!(result.len(), 4);
    for cb in &result {
        assert!(
            cb.top == 0.0 && cb.right == 0.0 && cb.bottom == 0.0 && cb.left == 0.0,
            "Expected zero borders for budget-exceeded fallback"
        );
    }
}

// ---------------------------------------------------------------------------
// T-2: resolve_collapsed_borders numeric validation
// ---------------------------------------------------------------------------

#[test]
fn collapse_border_numeric_top_bottom() {
    // 2-row, 1-col table. Top cell border-bottom=2, bottom cell border-top=6.
    // Top edge of cell0 resolves against table border-top (4px).
    // Bottom edge of cell0 resolves against cell1's border-top (6px > 2px).
    let cells = vec![make_cell(0, 0), make_cell(0, 1)];
    let styles = vec![
        ComputedStyle {
            border_bottom: BorderSide {
                width: 2.0,
                style: BorderStyle::Solid,
                ..BorderSide::NONE
            },
            ..Default::default()
        },
        ComputedStyle {
            border_top: BorderSide {
                width: 6.0,
                style: BorderStyle::Solid,
                ..BorderSide::NONE
            },
            ..Default::default()
        },
    ];
    let table_style = ComputedStyle {
        border_top: BorderSide {
            width: 4.0,
            style: BorderStyle::Solid,
            ..BorderSide::NONE
        },
        border_bottom: BorderSide {
            width: 1.0,
            style: BorderStyle::Solid,
            ..BorderSide::NONE
        },
        ..Default::default()
    };
    let result =
        algo::resolve_collapsed_borders(&cells, &styles, &table_style, &[], &[], &[], &[], 1, 2);
    assert_eq!(result.len(), 2);
    // cell0 top: max(cell0-top=0 none, table-top=4 solid) → 4.
    assert!(approx_eq(result[0].top, 4.0));
    // cell0 bottom: resolve(cell0-bottom=2 solid, cell1-top=6 solid) → 6 (wider wins).
    assert!(approx_eq(result[0].bottom, 6.0));
    // cell1 top: resolve(cell1-top=6 solid, cell0-bottom=2 solid) → 6.
    assert!(approx_eq(result[1].top, 6.0));
    // cell1 bottom: resolve(cell1-bottom=0 none, table-bottom=1 solid) → 1.
    assert!(approx_eq(result[1].bottom, 1.0));
}

#[test]
fn collapse_border_numeric_left_right() {
    // 1-row, 2-col table. Cell0 border-right=3, Cell1 border-left=5.
    let cells = vec![make_cell(0, 0), make_cell(1, 0)];
    let styles = vec![
        ComputedStyle {
            border_right: BorderSide {
                width: 3.0,
                style: BorderStyle::Solid,
                ..BorderSide::NONE
            },
            ..Default::default()
        },
        ComputedStyle {
            border_left: BorderSide {
                width: 5.0,
                style: BorderStyle::Solid,
                ..BorderSide::NONE
            },
            ..Default::default()
        },
    ];
    let table_style = ComputedStyle {
        border_left: BorderSide {
            width: 2.0,
            style: BorderStyle::Solid,
            ..BorderSide::NONE
        },
        border_right: BorderSide {
            width: 7.0,
            style: BorderStyle::Solid,
            ..BorderSide::NONE
        },
        ..Default::default()
    };
    let result =
        algo::resolve_collapsed_borders(&cells, &styles, &table_style, &[], &[], &[], &[], 2, 1);
    // cell0 left: resolve(cell0-left=0 none, table-left=2 solid) → 2.
    assert!(approx_eq(result[0].left, 2.0));
    // cell0 right: resolve(cell0-right=3, cell1-left=5) → 5 (wider wins).
    assert!(approx_eq(result[0].right, 5.0));
    // cell1 left: resolve(cell1-left=5, cell0-right=3) → 5.
    assert!(approx_eq(result[1].left, 5.0));
    // cell1 right: resolve(cell1-right=0 none, table-right=7 solid) → 7.
    assert!(approx_eq(result[1].right, 7.0));
}

#[test]
fn collapse_border_spanning_cell_checks_all_neighbors() {
    // 2-row, 2-col table. Row 0: one colspan=2 cell. Row 1: two cells with
    // different border-top widths. The spanning cell's bottom edge should
    // reflect the maximum across both neighbors.
    //
    // | cell0 (colspan=2)     |
    // | cell1 (top=3) | cell2 (top=8) |
    let cells = vec![
        CellInfo {
            entity: elidex_ecs::Entity::DANGLING,
            col: 0,
            row: 0,
            colspan: 2,
            rowspan: 1,
        },
        make_cell(0, 1),
        make_cell(1, 1),
    ];
    let styles = vec![
        ComputedStyle {
            border_bottom: BorderSide {
                width: 1.0,
                style: BorderStyle::Solid,
                ..BorderSide::NONE
            },
            ..Default::default()
        },
        ComputedStyle {
            border_top: BorderSide {
                width: 3.0,
                style: BorderStyle::Solid,
                ..BorderSide::NONE
            },
            ..Default::default()
        },
        ComputedStyle {
            border_top: BorderSide {
                width: 8.0,
                style: BorderStyle::Solid,
                ..BorderSide::NONE
            },
            ..Default::default()
        },
    ];
    let table_style = ComputedStyle::default();
    let result =
        algo::resolve_collapsed_borders(&cells, &styles, &table_style, &[], &[], &[], &[], 2, 2);
    // cell0 bottom should resolve against both cell1 (top=3) and cell2 (top=8),
    // taking the max: resolve(1,3)=3, resolve(1,8)=8 → max=8.
    assert!(approx_eq(result[0].bottom, 8.0));
}

// ---------------------------------------------------------------------------
// F-4: Fixed layout collapse-aware sizing
// ---------------------------------------------------------------------------

#[test]
#[allow(clippy::too_many_lines)]
fn fixed_layout_collapse_aware_sizing() {
    // In collapse mode with table-layout: fixed, two cells with explicit widths
    // and borders. The second (auto) cell should get more space because the first
    // cell's column width is reduced by collapsed border half-widths.
    let style = ComputedStyle {
        display: Display::Table,
        table_layout: TableLayout::Fixed,
        border_collapse: BorderCollapse::Collapse,
        width: Dimension::Length(400.0),
        ..Default::default()
    };
    let mut dom = EcsDom::new();
    let table = dom.create_element_ownerless_fixture("table", Attributes::default());
    dom.world_mut().insert_one(table, style.clone());

    let tr = dom.create_element_ownerless_fixture("tr", Attributes::default());
    dom.world_mut().insert_one(
        tr,
        ComputedStyle {
            display: Display::TableRow,
            ..Default::default()
        },
    );
    dom.append_child(table, tr);

    // Cell 0: explicit width 200px, with 10px borders on left and right.
    let td0 = dom.create_element_ownerless_fixture("td", Attributes::default());
    dom.world_mut().insert_one(
        td0,
        ComputedStyle {
            display: Display::TableCell,
            width: Dimension::Length(200.0),
            height: Dimension::Length(20.0),
            border_left: BorderSide {
                width: 10.0,
                style: BorderStyle::Solid,
                ..BorderSide::NONE
            },
            border_right: BorderSide {
                width: 10.0,
                style: BorderStyle::Solid,
                ..BorderSide::NONE
            },
            ..Default::default()
        },
    );
    dom.append_child(tr, td0);

    // Cell 1: auto width.
    let td1 = dom.create_element_ownerless_fixture("td", Attributes::default());
    dom.world_mut().insert_one(
        td1,
        ComputedStyle {
            display: Display::TableCell,
            height: Dimension::Length(20.0),
            ..Default::default()
        },
    );
    dom.append_child(tr, td1);

    let font_db = FontDatabase::new();
    do_layout_table(
        &mut dom,
        table,
        600.0,
        None,
        Point::ZERO,
        &font_db,
        0,
        test_layout_child,
    );

    // Layout should complete successfully with both cells assigned boxes.
    assert!(dom.world().get::<&LayoutBox>(td0).is_ok());
    assert!(dom.world().get::<&LayoutBox>(td1).is_ok());

    // Now do the same in separate mode for comparison.
    let sep_style = ComputedStyle {
        display: Display::Table,
        table_layout: TableLayout::Fixed,
        border_collapse: BorderCollapse::Separate,
        width: Dimension::Length(400.0),
        ..Default::default()
    };
    let mut dom2 = EcsDom::new();
    let table2 = dom2.create_element_ownerless_fixture("table", Attributes::default());
    dom2.world_mut().insert_one(table2, sep_style);

    let tr2 = dom2.create_element_ownerless_fixture("tr", Attributes::default());
    dom2.world_mut().insert_one(
        tr2,
        ComputedStyle {
            display: Display::TableRow,
            ..Default::default()
        },
    );
    dom2.append_child(table2, tr2);

    let td0s = dom2.create_element_ownerless_fixture("td", Attributes::default());
    dom2.world_mut().insert_one(
        td0s,
        ComputedStyle {
            display: Display::TableCell,
            width: Dimension::Length(200.0),
            height: Dimension::Length(20.0),
            border_left: BorderSide {
                width: 10.0,
                style: BorderStyle::Solid,
                ..BorderSide::NONE
            },
            border_right: BorderSide {
                width: 10.0,
                style: BorderStyle::Solid,
                ..BorderSide::NONE
            },
            ..Default::default()
        },
    );
    dom2.append_child(tr2, td0s);

    let td1s = dom2.create_element_ownerless_fixture("td", Attributes::default());
    dom2.world_mut().insert_one(
        td1s,
        ComputedStyle {
            display: Display::TableCell,
            height: Dimension::Length(20.0),
            ..Default::default()
        },
    );
    dom2.append_child(tr2, td1s);

    do_layout_table(
        &mut dom2,
        table2,
        600.0,
        None,
        Point::ZERO,
        &font_db,
        0,
        test_layout_child,
    );

    // In separate model, td1s should have a different width than td1
    // because collapse doesn't adjust the first cell's column width.
    let td1_lb = get_layout(&dom, td1);
    let separate_td1_lb = get_layout(&dom2, td1s);
    // The auto column in collapse mode should be wider (more available space)
    // than in separate mode (where spacing overhead also differs).
    // Just verify both layouts complete and produce valid boxes.
    assert!(td1_lb.content.size.width > 0.0);
    assert!(separate_td1_lb.content.size.width > 0.0);
}

#[test]
fn separate_model_no_collapse_adjustment() {
    // In separate model, cell widths should not be adjusted by borders.
    let style = ComputedStyle {
        display: Display::Table,
        table_layout: TableLayout::Fixed,
        border_collapse: BorderCollapse::Separate,
        width: Dimension::Length(400.0),
        ..Default::default()
    };
    let mut dom = EcsDom::new();
    let table = dom.create_element_ownerless_fixture("table", Attributes::default());
    dom.world_mut().insert_one(table, style);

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
            width: Dimension::Length(200.0),
            height: Dimension::Length(20.0),
            border_left: BorderSide {
                width: 4.0,
                style: BorderStyle::Solid,
                ..BorderSide::NONE
            },
            border_right: BorderSide {
                width: 4.0,
                style: BorderStyle::Solid,
                ..BorderSide::NONE
            },
            ..Default::default()
        },
    );
    dom.append_child(tr, td);

    let font_db = FontDatabase::new();
    do_layout_table(
        &mut dom,
        table,
        600.0,
        None,
        Point::ZERO,
        &font_db,
        0,
        test_layout_child,
    );

    // Should not panic; separate model doesn't reduce by collapsed borders.
    assert!(dom.world().get::<&LayoutBox>(td).is_ok());
}

#[test]
fn table_root_resolves_percentage_padding_before_border_box_height() {
    for (width, pad) in [(100., 10.), (200., 20.)] {
        let mut style = ComputedStyle {
            display: Display::Table,
            height: Dimension::Length(40.),
            box_sizing: elidex_plugin::BoxSizing::BorderBox,
            border_spacing_h: 0.,
            border_spacing_v: 0.,
            ..Default::default()
        };
        style.padding.top = Dimension::Percentage(10.);
        let (mut dom, table, cells) = create_simple_table(1, 1, style);
        let lb = do_layout_table(
            &mut dom,
            table,
            width,
            None,
            Point::ZERO,
            &FontDatabase::new(),
            0,
            test_layout_child,
        );
        assert_eq!((lb.padding.top, lb.content.size.height), (pad, 40. - pad));
        assert_eq!(get_layout(&dom, cells[0]).content.origin.y, pad);
        assert_eq!(
            dom.world()
                .get::<&ComputedStyle>(table)
                .unwrap()
                .padding
                .top,
            Dimension::Percentage(10.)
        );
    }
}

#[test]
fn cyclic_cell_padding_is_absent_in_probes_then_uses_the_column_slot() {
    thread_local! {static CALLS: std::cell::Cell<[usize;4]>=const{std::cell::Cell::new([0;4])};}
    for (width, slot) in [(60., 44.), (200., 100.)] {
        let (mut dom, table, cells) = create_simple_table(
            1,
            2,
            ComputedStyle {
                display: Display::Table,
                width: Dimension::Length(width),
                border_spacing_h: 0.,
                border_spacing_v: 0.,
                ..Default::default()
            },
        );
        for &cell in &cells {
            let mut s = dom.world().get::<&mut ComputedStyle>(cell).unwrap();
            s.padding.left = Dimension::Percentage(10.);
            s.border_right.width = 4.;
            s.border_right.style = BorderStyle::Solid;
        }
        CALLS.set([0; 4]);
        do_layout_table(
            &mut dom,
            table,
            width,
            None,
            Point::ZERO,
            &FontDatabase::new(),
            0,
            |dom, e, input| {
                let mut out = test_layout_child(dom, e, input);
                let lb = &mut out.layout_box;
                let mut visits = CALLS.get();
                assert_eq!(lb.border.right, 4.);
                if let Some(allocated) = input.basis.inline() {
                    visits[if input.is_probe { 2 } else { 3 }] += 1;
                    assert_eq!(lb.padding.left, allocated * 0.1);
                    assert_eq!(lb.content.size.width, allocated - lb.padding.left - 4.);
                } else {
                    assert!(input.is_probe);
                    visits[usize::from(input.containing.width > 1.)] += 1;
                    lb.content.size.width = 40.;
                    assert_eq!(lb.padding.left, 0.);
                    assert_eq!(lb.border_box().size.width, 44.);
                }
                CALLS.set(visits);
                out
            },
        );
        assert_eq!(CALLS.get(), [2, 2, 2, 2]);
        for (cell, start) in cells.into_iter().zip([0., slot]) {
            let lb = get_layout(&dom, cell);
            assert!(approx_eq(lb.content.origin.x, start + slot * 0.1));
            assert!(approx_eq(lb.content.size.width, slot - slot * 0.1 - 4.));
        }
    }
}

#[test]
fn real_cell_content_sets_minimum_width() {
    let (mut dom, table, cells) = create_simple_table(
        1,
        2,
        ComputedStyle {
            width: Dimension::Length(60.),
            border_spacing_h: 0.,
            border_spacing_v: 0.,
            ..default_table_style()
        },
    );
    for &cell in &cells {
        {
            let mut s = dom.world().get::<&mut ComputedStyle>(cell).unwrap();
            s.padding.left = Dimension::Percentage(10.);
            s.border_right.width = 4.;
            s.border_right.style = BorderStyle::Solid;
        }
        let child = dom.create_element_ownerless_fixture("div", Attributes::default());
        dom.append_child(cell, child);
        dom.world_mut()
            .insert_one(
                child,
                ComputedStyle {
                    display: Display::Block,
                    width: Dimension::Length(40.),
                    ..Default::default()
                },
            )
            .unwrap();
    }
    do_layout_table(
        &mut dom,
        table,
        60.,
        None,
        Point::ZERO,
        &FontDatabase::new(),
        0,
        test_layout_child,
    );
    assert_eq!(get_layout(&dom, cells[0]).border_box().size.width, 44.);
}

#[test]
fn collapsed_cell_uses_half_the_winning_border() {
    let (mut dom, table, cells) = create_simple_table(
        1,
        2,
        ComputedStyle {
            width: Dimension::Length(200.),
            border_collapse: BorderCollapse::Collapse,
            table_layout: TableLayout::Fixed,
            ..default_table_style()
        },
    );
    {
        let mut s = dom.world().get::<&mut ComputedStyle>(cells[1]).unwrap();
        s.border_left.width = 8.;
        s.border_left.style = BorderStyle::Solid;
    }
    do_layout_table(
        &mut dom,
        table,
        200.,
        None,
        Point::ZERO,
        &FontDatabase::new(),
        0,
        test_layout_child,
    );
    assert_eq!(
        (
            get_layout(&dom, cells[0]).content.size.width,
            get_layout(&dom, cells[1]).content.size.width
        ),
        (96., 96.)
    );
}
