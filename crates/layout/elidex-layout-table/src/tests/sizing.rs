use super::*;

// ---------------------------------------------------------------------------
// Basic table tests
// ---------------------------------------------------------------------------

#[test]
fn mixed_internal_dimensions_have_auto_geometry_without_changing_style() {
    use elidex_plugin::{
        css_resolve::resolve_non_negative_dimension, CalcExpr, CssValue, LengthUnit,
    };
    let mixed = resolve_non_negative_dimension(
        &CssValue::Calc(Box::new(CalcExpr::Add(
            Box::new(CalcExpr::Percentage(10.)),
            Box::new(CalcExpr::Length(2., LengthUnit::Px)),
        ))),
        &elidex_plugin::ResolveContext::default(),
    );
    let fonts = FontDatabase::new();
    let layout = |table_layout, role, value: &Dimension| {
        let mut dom = EcsDom::new();
        let table = dom.create_element_ownerless_fixture("table", Attributes::default());
        dom.world_mut()
            .insert_one(
                table,
                ComputedStyle {
                    table_layout,
                    width: Dimension::Length(100.),
                    ..default_table_style()
                },
            )
            .unwrap();
        let mut add = |parent, tag: &str, display| {
            let e = dom.create_element_ownerless_fixture(tag, Attributes::default());
            assert!(dom.append_child(parent, e));
            let size = if display == role {
                value.clone()
            } else {
                Dimension::Auto
            };
            dom.world_mut()
                .insert_one(
                    e,
                    ComputedStyle {
                        display,
                        width: size.clone(),
                        height: size,
                        ..Default::default()
                    },
                )
                .unwrap();
            e
        };
        let cols = add(table, "colgroup", Display::TableColumnGroup);
        let col = add(cols, "col", Display::TableColumn);
        let rows = add(table, "tbody", Display::TableRowGroup);
        let row = add(rows, "tr", Display::TableRow);
        let first = add(row, "td", Display::TableCell);
        let second = add(row, "td", Display::TableCell);
        do_layout_table(
            &mut dom,
            table,
            100.,
            Some(100.),
            Point::ZERO,
            &fonts,
            0,
            BLOCK_ONLY,
        );
        for e in [cols, col, rows, row, first] {
            let style = dom.world().get::<&ComputedStyle>(e).unwrap();
            if style.display == role {
                assert_eq!((&style.width, &style.height), (value, value));
            }
        }
        [table, row, first, second].map(|e| get_layout(&dom, e).content)
    };
    for mode in [TableLayout::Auto, TableLayout::Fixed] {
        for role in [
            Display::TableColumn,
            Display::TableColumnGroup,
            Display::TableRow,
            Display::TableRowGroup,
            Display::TableCell,
        ] {
            assert_eq!(
                layout(mode, role, &mixed),
                layout(mode, role, &Dimension::Auto),
                "{mode:?} {role:?}"
            );
        }
    }
}

#[test]
fn comparison_of_percentages_sizes_the_first_fixed_column() {
    use elidex_plugin::{
        css_resolve::resolve_non_negative_dimension, CalcExpr, Comparison, CssValue, ResolveContext,
    };
    let (mut dom, table, cells) = create_simple_table(
        1,
        2,
        ComputedStyle {
            table_layout: TableLayout::Fixed,
            width: Dimension::Length(200.),
            ..default_table_style()
        },
    );
    let expr = CalcExpr::Compare(
        Comparison::Min,
        vec![CalcExpr::Percentage(25.), CalcExpr::Percentage(75.)],
    );
    dom.world_mut()
        .get::<&mut ComputedStyle>(cells[0])
        .unwrap()
        .width =
        resolve_non_negative_dimension(&CssValue::Calc(Box::new(expr)), &ResolveContext::default());
    do_layout_table(
        &mut dom,
        table,
        200.,
        None,
        Point::ZERO,
        &FontDatabase::new(),
        0,
        BLOCK_ONLY,
    );
    assert_eq!(get_layout(&dom, cells[0]).content.size.width, 50.);
    assert_eq!(get_layout(&dom, cells[1]).content.size.width, 150.);
}

#[test]
fn table_basic_two_columns() {
    let (mut dom, table, cells) = create_simple_table(
        1,
        2,
        ComputedStyle {
            width: Dimension::Length(400.0),
            ..default_table_style()
        },
    );
    let font_db = FontDatabase::new();
    do_layout_table(
        &mut dom,
        table,
        400.0,
        None,
        Point::ZERO,
        &font_db,
        0,
        BLOCK_ONLY,
    );
    let lb = get_layout(&dom, table);
    assert!(approx_eq(lb.content.size.width, 400.0));
    // Both cells should exist and share the width equally.
    let lb0 = get_layout(&dom, cells[0]);
    let lb1 = get_layout(&dom, cells[1]);
    assert!(
        approx_eq(lb0.content.size.width, 200.0),
        "cell 0 width: {} expected 200",
        lb0.content.size.width
    );
    assert!(
        approx_eq(lb1.content.size.width, 200.0),
        "cell 1 width: {} expected 200",
        lb1.content.size.width
    );
}

#[test]
fn table_three_rows() {
    let (mut dom, table, _cells) = create_simple_table(3, 2, default_table_style());
    let font_db = FontDatabase::new();
    do_layout_table(
        &mut dom,
        table,
        400.0,
        None,
        Point::ZERO,
        &font_db,
        0,
        BLOCK_ONLY,
    );
    let lb = get_layout(&dom, table);
    // Table should have some height from 3 rows.
    assert!(lb.content.size.height > 0.0);
}

#[test]
fn table_explicit_width() {
    let style = ComputedStyle {
        display: Display::Table,
        width: Dimension::Length(500.0),
        ..Default::default()
    };
    let (mut dom, table, _) = create_simple_table(1, 2, style);
    let font_db = FontDatabase::new();
    do_layout_table(
        &mut dom,
        table,
        800.0,
        None,
        Point::ZERO,
        &font_db,
        0,
        BLOCK_ONLY,
    );
    let lb = get_layout(&dom, table);
    assert!(approx_eq(lb.content.size.width, 500.0));
}

#[test]
fn table_auto_width() {
    let (mut dom, table, _) = create_simple_table(1, 2, default_table_style());
    let font_db = FontDatabase::new();
    do_layout_table(
        &mut dom,
        table,
        600.0,
        None,
        Point::ZERO,
        &font_db,
        0,
        BLOCK_ONLY,
    );
    let lb = get_layout(&dom, table);
    // CSS Tables 3 §3.9.1: as wide as its columns, and the cells are empty.
    assert_eq!(lb.content.size.width, 0.0);
}

/// CSS Tables 3 §3.9.1: the `auto` inline size of a table is that of its content, in a vertical
/// mode on the vertical axis (CSS Writing Modes 4 §7.1). A cell holds a block of 10 by 10 and is
/// `height: 20px`, which is its inline size in the vertical table: 2 * 10, 2 * 20, and 0 without
/// a cell.
#[test]
fn auto_inline_size_with_and_without_cells() {
    use elidex_plugin::WritingMode::{HorizontalTb, VerticalLr};
    let fonts = FontDatabase::new();
    for (writing_mode, columns, expected) in [
        (HorizontalTb, 2, 20.0),
        (HorizontalTb, 0, 0.0),
        (VerticalLr, 2, 40.0),
        (VerticalLr, 0, 0.0),
    ] {
        let style = ComputedStyle {
            writing_mode,
            ..default_table_style()
        };
        let rows = usize::from(columns > 0);
        let (mut dom, table, cells) = create_simple_table(rows, columns, style);
        for cell in cells {
            let content = dom.create_element_ownerless_fixture("div", Attributes::default());
            let style = ComputedStyle {
                display: Display::Block,
                writing_mode,
                width: Dimension::Length(10.0),
                height: Dimension::Length(10.0),
                ..Default::default()
            };
            dom.world_mut().insert_one(content, style).unwrap();
            assert!(dom.append_child(cell, content));
        }
        do_layout_table(
            &mut dom,
            table,
            600.0,
            Some(300.0),
            Point::ZERO,
            &fonts,
            0,
            BLOCK_ONLY,
        );
        let size = get_layout(&dom, table).content.size;
        let inline = if writing_mode == HorizontalTb {
            size.width
        } else {
            size.height
        };
        assert!(
            approx_eq(inline, expected),
            "{writing_mode:?}, {columns} columns: {inline}"
        );
    }
}

#[test]
fn table_border_spacing() {
    let style = ComputedStyle {
        display: Display::Table,
        border_spacing_h: 10.0,
        border_spacing_v: 10.0,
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
        BLOCK_ONLY,
    );
    let lb = get_layout(&dom, table);
    // CSS Tables 3 §3.8.2: the spacing counts "one plus the number of columns" times.
    assert_eq!(lb.content.size.width, 30.0);
}

#[test]
fn table_border_spacing_two_values() {
    let style = ComputedStyle {
        display: Display::Table,
        border_spacing_h: 5.0,
        border_spacing_v: 10.0,
        ..Default::default()
    };
    let (mut dom, table, _) = create_simple_table(2, 2, style);
    let font_db = FontDatabase::new();
    do_layout_table(
        &mut dom,
        table,
        400.0,
        None,
        Point::ZERO,
        &font_db,
        0,
        BLOCK_ONLY,
    );
    let lb = get_layout(&dom, table);
    // Height should include vertical spacing.
    assert!(lb.content.size.height > 0.0);
}

#[test]
#[allow(clippy::cast_precision_loss)]
fn table_auto_column_sizing() {
    // Verify the auto column sizing produces reasonable widths.
    let (mut dom, table, cells) = create_simple_table(1, 3, default_table_style());
    // Give different heights to verify cells are properly laid out.
    for (i, &cell) in cells.iter().enumerate() {
        dom.world_mut().insert_one(
            cell,
            ComputedStyle {
                display: Display::TableCell,
                height: Dimension::Length(20.0 + i as f64 * 10.0),
                ..Default::default()
            },
        );
    }
    let font_db = FontDatabase::new();
    do_layout_table(
        &mut dom,
        table,
        600.0,
        None,
        Point::ZERO,
        &font_db,
        0,
        BLOCK_ONLY,
    );
    // All cells should have LayoutBoxes.
    for &cell in &cells {
        assert!(dom.world().get::<&LayoutBox>(cell).is_ok());
    }
}

#[test]
fn table_column_distribution() {
    let (mut dom, table, cells) = create_simple_table(1, 2, default_table_style());
    let font_db = FontDatabase::new();
    do_layout_table(
        &mut dom,
        table,
        400.0,
        None,
        Point::ZERO,
        &font_db,
        0,
        BLOCK_ONLY,
    );
    let c0 = get_layout(&dom, cells[0]);
    let c1 = get_layout(&dom, cells[1]);
    // In auto layout with equal content, columns should get roughly equal widths.
    assert!(approx_eq(c0.content.size.width, c1.content.size.width));
}

// ---------------------------------------------------------------------------
// table-layout: fixed tests
// ---------------------------------------------------------------------------

#[test]
fn table_fixed_layout_basic() {
    let style = ComputedStyle {
        display: Display::Table,
        table_layout: TableLayout::Fixed,
        width: Dimension::Length(400.0),
        ..Default::default()
    };
    let (mut dom, table, _) = create_simple_table(1, 2, style);
    let font_db = FontDatabase::new();
    do_layout_table(
        &mut dom,
        table,
        600.0,
        None,
        Point::ZERO,
        &font_db,
        0,
        BLOCK_ONLY,
    );
    let lb = get_layout(&dom, table);
    assert!(approx_eq(lb.content.size.width, 400.0));
}

#[test]
fn table_fixed_layout_explicit_widths() {
    let style = ComputedStyle {
        display: Display::Table,
        table_layout: TableLayout::Fixed,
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

    let td1 = dom.create_element_ownerless_fixture("td", Attributes::default());
    dom.world_mut().insert_one(
        td1,
        ComputedStyle {
            display: Display::TableCell,
            width: Dimension::Length(100.0),
            height: Dimension::Length(20.0),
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
            ..Default::default()
        },
    );
    dom.append_child(tr, td2);

    let font_db = FontDatabase::new();
    do_layout_table(
        &mut dom,
        table,
        600.0,
        None,
        Point::ZERO,
        &font_db,
        0,
        BLOCK_ONLY,
    );
    assert!(dom.world().get::<&LayoutBox>(td1).is_ok());
    assert!(dom.world().get::<&LayoutBox>(td2).is_ok());
}

#[test]
fn table_fixed_layout_equal_distribution() {
    let style = ComputedStyle {
        display: Display::Table,
        table_layout: TableLayout::Fixed,
        width: Dimension::Length(400.0),
        ..Default::default()
    };
    let (mut dom, table, cells) = create_simple_table(1, 2, style);
    // No explicit widths on cells — should distribute equally.
    for &cell in &cells {
        dom.world_mut().insert_one(
            cell,
            ComputedStyle {
                display: Display::TableCell,
                height: Dimension::Length(20.0),
                ..Default::default()
            },
        );
    }
    let font_db = FontDatabase::new();
    do_layout_table(
        &mut dom,
        table,
        600.0,
        None,
        Point::ZERO,
        &font_db,
        0,
        BLOCK_ONLY,
    );
    let c0 = get_layout(&dom, cells[0]);
    let c1 = get_layout(&dom, cells[1]);
    assert!(approx_eq(c0.content.size.width, c1.content.size.width));
}

#[test]
fn table_fixed_overflow() {
    // Fixed layout where content exceeds column width — should not panic.
    let style = ComputedStyle {
        display: Display::Table,
        table_layout: TableLayout::Fixed,
        width: Dimension::Length(100.0),
        ..Default::default()
    };
    let (mut dom, table, _) = create_simple_table(1, 2, style);
    let font_db = FontDatabase::new();
    do_layout_table(
        &mut dom,
        table,
        600.0,
        None,
        Point::ZERO,
        &font_db,
        0,
        BLOCK_ONLY,
    );
    assert!(dom.world().get::<&LayoutBox>(table).is_ok());
}

// ---------------------------------------------------------------------------
// Safety / limits tests (R4-8)
// ---------------------------------------------------------------------------

#[test]
fn table_colspan_clamped_to_max() {
    // colspan="5000" should be clamped to remaining columns (max 1000 total).
    let mut dom = EcsDom::new();
    let table = dom.create_element_ownerless_fixture("table", Attributes::default());
    dom.world_mut().insert_one(table, default_table_style());

    let tbody = dom.create_element_ownerless_fixture("tbody", Attributes::default());
    dom.world_mut().insert_one(
        tbody,
        ComputedStyle {
            display: Display::TableRowGroup,
            ..Default::default()
        },
    );
    let _ = dom.append_child(table, tbody);

    let tr = dom.create_element_ownerless_fixture("tr", Attributes::default());
    dom.world_mut().insert_one(
        tr,
        ComputedStyle {
            display: Display::TableRow,
            ..Default::default()
        },
    );
    let _ = dom.append_child(tbody, tr);

    // One cell with colspan=5000 (exceeds MAX_TABLE_COLS=1000)
    let mut td_attrs = Attributes::default();
    td_attrs.set("colspan", "5000");
    let td = dom.create_element_ownerless_fixture("td", td_attrs);
    dom.world_mut().insert_one(
        td,
        ComputedStyle {
            display: Display::TableCell,
            ..Default::default()
        },
    );
    let _ = dom.append_child(tr, td);

    let font_db = FontDatabase::new();
    do_layout_table(
        &mut dom,
        table,
        800.0,
        None,
        Point::ZERO,
        &font_db,
        0,
        BLOCK_ONLY,
    );
    // Should not panic; layout succeeds with clamped colspan.
    assert!(dom.world().get::<&LayoutBox>(table).is_ok());
}

#[test]
fn table_column_limit_overflow() {
    // 10 cells each with colspan=200 → 2000 columns requested, capped at 1000.
    let mut dom = EcsDom::new();
    let table = dom.create_element_ownerless_fixture("table", Attributes::default());
    dom.world_mut().insert_one(table, default_table_style());

    let tbody = dom.create_element_ownerless_fixture("tbody", Attributes::default());
    dom.world_mut().insert_one(
        tbody,
        ComputedStyle {
            display: Display::TableRowGroup,
            ..Default::default()
        },
    );
    let _ = dom.append_child(table, tbody);

    let tr = dom.create_element_ownerless_fixture("tr", Attributes::default());
    dom.world_mut().insert_one(
        tr,
        ComputedStyle {
            display: Display::TableRow,
            ..Default::default()
        },
    );
    let _ = dom.append_child(tbody, tr);

    for _ in 0..10 {
        let mut td_attrs = Attributes::default();
        td_attrs.set("colspan", "200");
        let td = dom.create_element_ownerless_fixture("td", td_attrs);
        dom.world_mut().insert_one(
            td,
            ComputedStyle {
                display: Display::TableCell,
                ..Default::default()
            },
        );
        let _ = dom.append_child(tr, td);
    }

    let font_db = FontDatabase::new();
    do_layout_table(
        &mut dom,
        table,
        800.0,
        None,
        Point::ZERO,
        &font_db,
        0,
        BLOCK_ONLY,
    );
    // Should not panic; columns capped at MAX_TABLE_COLS.
    assert!(dom.world().get::<&LayoutBox>(table).is_ok());
}

/// The sizes of a cell with an `auto` width.
fn auto_cell(min: f32, max: f32) -> algo::CellSizes {
    algo::CellSizes {
        content: elidex_layout_block::IntrinsicSizes {
            min_content: min,
            max_content: max,
        },
        min_width: 0.0,
        width: algo::ColumnWidth::Auto,
        max_width: f32::INFINITY,
        edges: 0.0,
    }
}

#[test]
fn auto_column_widths_nan_infinity_sanitized() {
    // NaN, Infinity, and negative values in cell content widths should be sanitized.
    let cells = vec![
        CellInfo {
            entity: elidex_ecs::Entity::DANGLING,
            col: 0,
            row: 0,
            colspan: 1,
            rowspan: 1,
        },
        CellInfo {
            entity: elidex_ecs::Entity::DANGLING,
            col: 1,
            row: 0,
            colspan: 1,
            rowspan: 1,
        },
    ];
    let content_widths = [
        auto_cell(f32::NAN, f32::INFINITY),  // col 0: both non-finite
        auto_cell(-10.0, f32::NEG_INFINITY), // col 1: negative + neg-infinity
    ];
    let widths = algo::auto_column_widths(2, &cells, &content_widths, &[], 200.0);
    assert_eq!(widths.len(), 2);
    for w in &widths {
        assert!(w.is_finite(), "Width should be finite, got {w}");
        assert!(*w >= 0.0, "Width should be non-negative, got {w}");
    }
    // Total should equal available since all intrinsic sizes are zero.
    let total: f32 = widths.iter().sum();
    assert!(approx_eq(total, 200.0));
}

// ---------------------------------------------------------------------------
// T-1: auto_column_widths branch coverage (min overflow / max+remainder / proportional)
// ---------------------------------------------------------------------------

#[test]
fn auto_col_widths_branches() {
    // Each case: (description, content_widths_per_col, available_width, expected_widths)
    for (desc, content_widths, available, expected) in [
        (
            "min overflow: total_min (60+80=140) >= available (100) returns min widths",
            vec![(60.0, 200.0), (80.0, 300.0)],
            100.0,
            vec![60.0, 80.0],
        ),
        (
            "max with remainder: total_max (200) <= available (400), each gets 100 + (400-200)/2 = 200",
            vec![(50.0, 100.0), (50.0, 100.0)],
            400.0,
            vec![200.0, 200.0],
        ),
        (
            "proportional: total_min=60 < available=180 < total_max=300, fraction=0.5",
            vec![(20.0, 100.0), (40.0, 200.0)],
            180.0,
            vec![60.0, 120.0],
        ),
    ] {
        let num_cols = content_widths.len();
        let cells: Vec<_> = (0..num_cols).map(|c| make_cell(c, 0)).collect();
        let sizes: Vec<_> = content_widths
            .iter()
            .map(|&(min, max)| auto_cell(min, max))
            .collect();
        let widths = algo::auto_column_widths(num_cols, &cells, &sizes, &[], available);
        assert_eq!(
            widths.len(),
            expected.len(),
            "{desc}: column count mismatch"
        );
        for (col, (got, want)) in widths.iter().zip(expected.iter()).enumerate() {
            assert!(
                approx_eq(*got, *want),
                "{desc}: col {col} width: got {got}, expected {want}"
            );
        }
    }
}

#[test]
fn auto_col_widths_spanning_cell() {
    // A cell over 2 empty columns is shared evenly; what is left over goes to the column where
    // it originates (CSS Tables 3 §3.9.3.2 rule 1).
    let cells = vec![CellInfo {
        entity: elidex_ecs::Entity::DANGLING,
        col: 0,
        row: 0,
        colspan: 2,
        rowspan: 1,
    }];
    let sizes = [auto_cell(100.0, 200.0)];
    let widths = algo::auto_column_widths(2, &cells, &sizes, &[], 300.0);
    // min per col = 50, max per col = 100. total_max=200 <= 300.
    assert_eq!(widths.len(), 2);
    assert!(approx_eq(widths[0], 200.0));
    assert!(approx_eq(widths[1], 100.0));
}

/// CSS Tables 3 §3.9.3.2 rule 6: no column has an originating cell. A grid always has one in
/// its first column, so only a call without cells gets here.
#[test]
fn auto_col_widths_without_cells() {
    let widths = algo::auto_column_widths(2, &[], &[], &[], 100.0);
    assert_eq!(widths, [50.0, 50.0]);
}

// ---------------------------------------------------------------------------
// <col>/<colgroup> width tests
// ---------------------------------------------------------------------------

#[test]
fn col_width_overrides_cell_width_in_fixed_layout() {
    // Col width (150px) should override first-row cell width (200px).
    let cells = vec![make_cell(0, 0), make_cell(1, 0)];
    let cell_widths = vec![algo::ColumnWidth::Length(200.0), algo::ColumnWidth::Auto];
    let col_widths = vec![algo::ColumnWidth::Length(150.0), algo::ColumnWidth::Auto];
    let widths = algo::fixed_column_widths(2, &cells, &cell_widths, &col_widths, 400.0);
    // Col 0: 150 (from col element), Col 1: 400-150 = 250 (auto).
    assert!(approx_eq(widths[0], 150.0));
    assert!(approx_eq(widths[1], 250.0));
}

#[test]
fn col_width_in_fixed_layout_no_col() {
    // No col widths: falls back to cell widths.
    let cells = vec![make_cell(0, 0), make_cell(1, 0)];
    let cell_widths = vec![
        algo::ColumnWidth::Length(100.0),
        algo::ColumnWidth::Length(200.0),
    ];
    let col_widths = vec![algo::ColumnWidth::Auto; 2];
    let widths = algo::fixed_column_widths(2, &cells, &cell_widths, &col_widths, 400.0);
    // The 100px left over goes to the two in proportion to their widths.
    assert!(approx_eq(widths[0], 400.0 / 3.0));
    assert!(approx_eq(widths[1], 800.0 / 3.0));
}

/// Two cells of `width: 2px` with collapsed borders of 4px on both sides leave no width.
#[test]
fn fixed_layout_shares_equally_where_every_width_is_zero() {
    let cells = vec![make_cell(0, 0), make_cell(1, 0)];
    let widths = [algo::ColumnWidth::Length(0.0); 2];
    let columns = [algo::ColumnWidth::Auto; 2];
    let widths = algo::fixed_column_widths(2, &cells, &widths, &columns, 400.0);
    assert!(approx_eq(widths[0], 200.0) && approx_eq(widths[1], 200.0));
}

#[test]
fn col_element_width_integrated() {
    // Full integration: table with <col> elements specifying widths.
    let mut dom = EcsDom::new();
    let table = dom.create_element_ownerless_fixture("table", Attributes::default());
    dom.world_mut().insert_one(
        table,
        ComputedStyle {
            display: Display::Table,
            table_layout: TableLayout::Fixed,
            width: Dimension::Length(400.0),
            ..Default::default()
        },
    );

    // <col style="width: 150px">
    let col1 = dom.create_element_ownerless_fixture("col", Attributes::default());
    dom.world_mut().insert_one(
        col1,
        ComputedStyle {
            display: Display::TableColumn,
            width: Dimension::Length(150.0),
            ..Default::default()
        },
    );
    dom.append_child(table, col1);

    // <col> (no explicit width)
    let col2 = dom.create_element_ownerless_fixture("col", Attributes::default());
    dom.world_mut().insert_one(
        col2,
        ComputedStyle {
            display: Display::TableColumn,
            ..Default::default()
        },
    );
    dom.append_child(table, col2);

    // <tr> with 2 cells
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
        BLOCK_ONLY,
    );

    let lb1 = get_layout(&dom, td1);
    let lb2 = get_layout(&dom, td2);
    // Col 0: 150px from <col>, Col 1: remaining space.
    assert!(
        approx_eq(lb1.content.size.width, 150.0),
        "td1 width {} expected 150",
        lb1.content.size.width
    );
    assert!(
        lb2.content.size.width > 100.0,
        "td2 width {} should be > 100 (auto from remaining space)",
        lb2.content.size.width
    );
}

#[derive(Clone, Copy)]
enum ColumnSource {
    Contents,
    Assigned,
    Fallback,
}

fn check_fixed_group_widths(source: ColumnSource) {
    use elidex_ecs::{Entity, ShadowRootMode};
    fn add(
        dom: &mut EcsDom,
        parent: Entity,
        tag: &str,
        display: Display,
        width: Dimension,
    ) -> Entity {
        let child = dom.create_element_ownerless_fixture(tag, Attributes::default());
        assert!(dom.append_child(parent, child));
        dom.world_mut()
            .insert_one(
                child,
                ComputedStyle {
                    display,
                    width,
                    ..Default::default()
                },
            )
            .unwrap();
        child
    }
    let (mut dom, table, cells) = create_simple_table(
        1,
        2,
        ComputedStyle {
            table_layout: TableLayout::Fixed,
            width: Dimension::Length(200.),
            ..default_table_style()
        },
    );
    let doc = dom.create_document_root();
    assert!(dom.append_child(doc, table));
    let group = add(
        &mut dom,
        table,
        "div",
        Display::TableColumnGroup,
        Dimension::Auto,
    );
    let parent = if matches!(source, ColumnSource::Contents) {
        add(&mut dom, group, "span", Display::Contents, Dimension::Auto)
    } else {
        let shadow = dom.attach_shadow(group, ShadowRootMode::Open).unwrap();
        let slot = add(&mut dom, shadow, "slot", Display::Contents, Dimension::Auto);
        let ignored = add(
            &mut dom,
            group,
            "col",
            Display::TableColumn,
            Dimension::Length(90.),
        );
        dom.set_attribute(ignored, "slot", "absent");
        if matches!(source, ColumnSource::Assigned) {
            add(
                &mut dom,
                slot,
                "col",
                Display::TableColumn,
                Dimension::Length(75.),
            );
            group
        } else {
            slot
        }
    };
    add(
        &mut dom,
        parent,
        "col",
        Display::TableColumn,
        Dimension::Length(40.),
    );
    dom.prepare_slot_projections();
    do_layout_table(
        &mut dom,
        table,
        200.,
        None,
        Point::ZERO,
        &FontDatabase::new(),
        0,
        BLOCK_ONLY,
    );
    for (cell, expected) in cells.into_iter().zip([40., 160.]) {
        let width = get_layout(&dom, cell).content.size.width;
        assert!(
            (width - expected).abs() < 0.01,
            "got {width}, expected {expected}"
        );
    }
}

#[test]
fn fixed_column_behind_contents() {
    check_fixed_group_widths(ColumnSource::Contents);
}

#[test]
fn fixed_column_from_assignment_ignores_unassigned_and_fallback_columns() {
    check_fixed_group_widths(ColumnSource::Assigned);
}

#[test]
fn fixed_column_from_slot_fallback() {
    check_fixed_group_widths(ColumnSource::Fallback);
}
