//! G6 tests: anonymous table object generation (Steps 1-2).
//!
//! Step 1: Idempotent anonymous row wrapping.
//! Step 2: Full anonymous table object generation (CSS 2.1 §17.2.1).

use super::*;
use elidex_ecs::AnonymousTableMarker;
use elidex_plugin::Dimension;

// ---------------------------------------------------------------------------
// Step 1: Idempotent anonymous row wrapping
// ---------------------------------------------------------------------------

#[test]
fn idempotent_anonymous_row_relayout() {
    // Direct cells should be wrapped in an anonymous row.
    // Calling layout_table twice should NOT create a second anonymous row.
    let mut dom = EcsDom::new();
    let table = dom.create_element_ownerless_fixture("table", Attributes::default());
    dom.world_mut().insert_one(table, default_table_style());

    let td = dom.create_element_ownerless_fixture("td", Attributes::default());
    dom.world_mut().insert_one(
        td,
        ComputedStyle {
            display: Display::TableCell,
            height: Dimension::Length(20.0),
            ..Default::default()
        },
    );
    dom.append_child(table, td);

    let font_db = FontDatabase::new();
    // First layout.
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

    // Count anonymous rows.
    let count1 = dom
        .composed_children(table)
        .iter()
        .filter(|&&c| dom.world().get::<&AnonymousTableMarker>(c).is_ok())
        .count();

    // Second layout.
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

    let count2 = dom
        .composed_children(table)
        .iter()
        .filter(|&&c| dom.world().get::<&AnonymousTableMarker>(c).is_ok())
        .count();

    assert_eq!(
        count1, 1,
        "Should have exactly 1 anonymous row after first layout"
    );
    assert_eq!(
        count2, 1,
        "Should still have exactly 1 anonymous row after re-layout"
    );
}

#[test]
fn anonymous_row_marker_preserved() {
    let mut dom = EcsDom::new();
    let table = dom.create_element_ownerless_fixture("table", Attributes::default());
    dom.world_mut().insert_one(table, default_table_style());

    let td = dom.create_element_ownerless_fixture("td", Attributes::default());
    dom.world_mut().insert_one(
        td,
        ComputedStyle {
            display: Display::TableCell,
            height: Dimension::Length(20.0),
            ..Default::default()
        },
    );
    dom.append_child(table, td);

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

    // The anonymous row should have AnonymousTableMarker.
    let children = dom.composed_children(table);
    let anon_row = children
        .iter()
        .find(|&&c| dom.world().get::<&AnonymousTableMarker>(c).is_ok());
    assert!(
        anon_row.is_some(),
        "Anonymous row should have AnonymousTableMarker"
    );
}

#[test]
fn no_anonymous_row_without_direct_cells() {
    // A table with only <tr> children should not generate anonymous rows.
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
        BLOCK_ONLY,
    );

    let anon_count = dom
        .composed_children(table)
        .iter()
        .filter(|&&c| dom.world().get::<&AnonymousTableMarker>(c).is_ok())
        .count();
    assert_eq!(
        anon_count, 0,
        "No anonymous rows needed when rows have proper <tr> parents"
    );
}

// ---------------------------------------------------------------------------
// Step 2: Full anonymous table object generation
// ---------------------------------------------------------------------------

#[test]
fn non_cell_content_wrapped_in_anonymous_cell() {
    // A <span> inside a <tr> should be wrapped in an anonymous table-cell.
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

    // Normal cell.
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

    // Non-cell content (will be wrapped in anonymous td).
    let span = dom.create_element_ownerless_fixture("span", Attributes::default());
    dom.world_mut().insert_one(
        span,
        ComputedStyle {
            display: Display::Block,
            height: Dimension::Length(15.0),
            ..Default::default()
        },
    );
    dom.append_child(tr, span);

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

    // The span should have been laid out (via anonymous cell wrapping).
    assert!(dom.world().get::<&LayoutBox>(td).is_ok());
    assert!(dom.world().get::<&LayoutBox>(span).is_ok());
}

#[test]
fn mixed_cell_and_non_cell_in_row() {
    // <tr> with [td, div, td] — the div should be wrapped in anonymous cell.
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

    let div = dom.create_element_ownerless_fixture("div", Attributes::default());
    dom.world_mut().insert_one(
        div,
        ComputedStyle {
            display: Display::Block,
            height: Dimension::Length(10.0),
            ..Default::default()
        },
    );
    dom.append_child(tr, div);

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

    // All three elements should have layout boxes.
    assert!(dom.world().get::<&LayoutBox>(td1).is_ok());
    assert!(dom.world().get::<&LayoutBox>(div).is_ok());
    assert!(dom.world().get::<&LayoutBox>(td2).is_ok());
}

#[test]
fn idempotent_non_cell_wrapping() {
    // Re-layout should not create duplicate anonymous cells.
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

    let span = dom.create_element_ownerless_fixture("span", Attributes::default());
    dom.world_mut().insert_one(
        span,
        ComputedStyle {
            display: Display::Block,
            height: Dimension::Length(10.0),
            ..Default::default()
        },
    );
    dom.append_child(tr, span);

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
    let count1 = dom
        .composed_children(tr)
        .iter()
        .filter(|&&c| dom.world().get::<&AnonymousTableMarker>(c).is_ok())
        .count();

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
    let count2 = dom
        .composed_children(tr)
        .iter()
        .filter(|&&c| dom.world().get::<&AnonymousTableMarker>(c).is_ok())
        .count();

    assert_eq!(count1, 1);
    assert_eq!(
        count2, 1,
        "Re-layout should not create duplicate anonymous cells"
    );
}

#[test]
fn row_group_non_row_children_wrapped() {
    // Non-row children inside a <tbody> should be wrapped in anonymous rows.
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
    dom.append_child(table, tbody);

    // A cell directly in tbody (should be wrapped in anonymous row).
    let td = dom.create_element_ownerless_fixture("td", Attributes::default());
    dom.world_mut().insert_one(
        td,
        ComputedStyle {
            display: Display::TableCell,
            height: Dimension::Length(20.0),
            ..Default::default()
        },
    );
    dom.append_child(tbody, td);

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

    // The cell should have been laid out successfully.
    assert!(
        dom.world().get::<&LayoutBox>(td).is_ok(),
        "Cell in rowgroup via anonymous row"
    );
}

#[test]
fn row_group_mixed_row_and_non_row() {
    // <tbody> with [tr, div, tr] — the div should be wrapped in anonymous row.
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
    dom.append_child(table, tbody);

    let tr1 = dom.create_element_ownerless_fixture("tr", Attributes::default());
    dom.world_mut().insert_one(
        tr1,
        ComputedStyle {
            display: Display::TableRow,
            ..Default::default()
        },
    );
    dom.append_child(tbody, tr1);
    let td1 = dom.create_element_ownerless_fixture("td", Attributes::default());
    dom.world_mut().insert_one(
        td1,
        ComputedStyle {
            display: Display::TableCell,
            height: Dimension::Length(20.0),
            ..Default::default()
        },
    );
    dom.append_child(tr1, td1);

    let div = dom.create_element_ownerless_fixture("div", Attributes::default());
    dom.world_mut().insert_one(
        div,
        ComputedStyle {
            display: Display::Block,
            height: Dimension::Length(15.0),
            ..Default::default()
        },
    );
    dom.append_child(tbody, div);

    let tr2 = dom.create_element_ownerless_fixture("tr", Attributes::default());
    dom.world_mut().insert_one(
        tr2,
        ComputedStyle {
            display: Display::TableRow,
            ..Default::default()
        },
    );
    dom.append_child(tbody, tr2);
    let td2 = dom.create_element_ownerless_fixture("td", Attributes::default());
    dom.world_mut().insert_one(
        td2,
        ComputedStyle {
            display: Display::TableCell,
            height: Dimension::Length(20.0),
            ..Default::default()
        },
    );
    dom.append_child(tr2, td2);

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

    assert!(dom.world().get::<&LayoutBox>(td1).is_ok());
    assert!(dom.world().get::<&LayoutBox>(div).is_ok());
    assert!(dom.world().get::<&LayoutBox>(td2).is_ok());
}

// ---------------------------------------------------------------------------
// F-1: Pool-based anonymous entity creation (multiple runs)
// ---------------------------------------------------------------------------

#[test]
fn multiple_non_cell_runs_get_separate_anonymous_cells() {
    // <tr> with [span1, td, span2] — two separate non-cell runs.
    // Each should get a distinct anonymous cell, not reuse the same one.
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

    let span1 = dom.create_element_ownerless_fixture("span", Attributes::default());
    dom.world_mut().insert_one(
        span1,
        ComputedStyle {
            display: Display::Block,
            height: Dimension::Length(10.0),
            ..Default::default()
        },
    );
    dom.append_child(tr, span1);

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

    let span2 = dom.create_element_ownerless_fixture("span", Attributes::default());
    dom.world_mut().insert_one(
        span2,
        ComputedStyle {
            display: Display::Block,
            height: Dimension::Length(15.0),
            ..Default::default()
        },
    );
    dom.append_child(tr, span2);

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

    // Should have exactly 2 anonymous cells (one per non-cell run).
    let anon_count = dom
        .composed_children(tr)
        .iter()
        .filter(|&&c| dom.world().get::<&AnonymousTableMarker>(c).is_ok())
        .count();
    assert_eq!(
        anon_count, 2,
        "Two separate non-cell runs should produce 2 anonymous cells, got {anon_count}",
    );

    // All content should be laid out.
    assert!(dom.world().get::<&LayoutBox>(span1).is_ok());
    assert!(dom.world().get::<&LayoutBox>(td).is_ok());
    assert!(dom.world().get::<&LayoutBox>(span2).is_ok());
}

// ---------------------------------------------------------------------------
// F-2: Empty row group handling
// ---------------------------------------------------------------------------

#[test]
fn empty_row_group_does_not_break_layout() {
    // A <tbody> with no children should produce empty RowGroupInfo (start_row == end_row).
    let mut dom = EcsDom::new();
    let table = dom.create_element_ownerless_fixture("table", Attributes::default());
    dom.world_mut().insert_one(table, default_table_style());

    // Empty tbody.
    let empty_tbody = dom.create_element_ownerless_fixture("tbody", Attributes::default());
    dom.world_mut().insert_one(
        empty_tbody,
        ComputedStyle {
            display: Display::TableRowGroup,
            ..Default::default()
        },
    );
    dom.append_child(table, empty_tbody);

    // Non-empty tbody.
    let tbody = dom.create_element_ownerless_fixture("tbody", Attributes::default());
    dom.world_mut().insert_one(
        tbody,
        ComputedStyle {
            display: Display::TableRowGroup,
            ..Default::default()
        },
    );
    dom.append_child(table, tbody);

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
    // Should not panic even with empty row group.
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
    assert!(dom.world().get::<&LayoutBox>(td).is_ok());
}

// ---------------------------------------------------------------------------
// F-8: Style inheritance for anonymous table entities
// ---------------------------------------------------------------------------

#[test]
fn anonymous_row_inherits_parent_style() {
    // Anonymous rows should inherit color, font-size, etc. from parent.
    use elidex_plugin::CssColor;

    let mut dom = EcsDom::new();
    let table = dom.create_element_ownerless_fixture("table", Attributes::default());
    dom.world_mut().insert_one(
        table,
        ComputedStyle {
            display: Display::Table,
            color: CssColor::new(255, 0, 0, 255),
            font_size: 24.0,
            ..Default::default()
        },
    );

    let td = dom.create_element_ownerless_fixture("td", Attributes::default());
    dom.world_mut().insert_one(
        td,
        ComputedStyle {
            display: Display::TableCell,
            height: Dimension::Length(20.0),
            ..Default::default()
        },
    );
    dom.append_child(table, td);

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

    // Find the anonymous row.
    let children = dom.composed_children(table);
    let anon_row = children
        .iter()
        .find(|&&c| dom.world().get::<&AnonymousTableMarker>(c).is_ok())
        .copied();
    assert!(anon_row.is_some(), "Should have anonymous row");

    let anon_style = dom
        .world()
        .get::<&ComputedStyle>(anon_row.unwrap())
        .map(|s| (*s).clone())
        .unwrap();
    assert_eq!(anon_style.color, CssColor::new(255, 0, 0, 255));
    assert!((anon_style.font_size - 24.0).abs() < f32::EPSILON);
    // Non-inherited properties should be default.
    assert_eq!(anon_style.display, Display::TableRow);
}

#[test]
fn assigned_table_cells_share_projection_across_no_wrap_rows() {
    for n in [16, 32] {
        let mut dom = EcsDom::new();
        let host = dom.create_element_ownerless_fixture("section", Attributes::default());
        let root = dom
            .attach_shadow(host, elidex_ecs::ShadowRootMode::Open)
            .unwrap();
        let mut rows = Vec::new();
        let mut expected = Vec::new();
        for i in 0..n {
            let name = i.to_string();
            let row = dom.create_element_ownerless_fixture("slot", Attributes::default());
            let cell = dom.create_element_ownerless_fixture("td", Attributes::default());
            dom.set_attribute(row, "name", &name);
            dom.set_attribute(cell, "slot", &name);
            assert!(dom.append_child(root, row));
            assert!(dom.append_child(host, cell));
            for (node, display) in [(row, Display::TableRow), (cell, Display::TableCell)] {
                dom.world_mut()
                    .insert_one(
                        node,
                        ComputedStyle {
                            display,
                            ..Default::default()
                        },
                    )
                    .unwrap();
            }
            rows.push(row);
            expected.push(cell);
        }
        dom.prepare_slot_projections();
        let before = dom.slot_work_fixture();
        let readers = dom.slot_reader_work_fixture();
        let rows = crate::collect_all_rows(&mut dom, &[], &rows);
        crate::wrap_non_cell_content_in_rows(&mut dom, &rows);
        let (cells, columns, height) = crate::build_cell_grid(&dom, &rows);
        let after = dom.slot_work_fixture();
        assert_eq!((columns, height), (1, n));
        assert_eq!(cells.iter().map(|c| c.entity).collect::<Vec<_>>(), expected);
        assert_eq!(after[1], before[1]);
        assert_eq!(dom.slot_reader_work_fixture(), readers);
        assert_eq!(after[2], before[2]);
    }
}

#[test]
fn wrapping_an_assigned_non_cell_refreshes_the_grid_before_the_next_row() {
    let mut dom = EcsDom::new();
    let host = dom.create_element_ownerless_fixture("section", Attributes::default());
    let root = dom
        .attach_shadow(host, elidex_ecs::ShadowRootMode::Open)
        .unwrap();
    let rows = ["first", "second"].map(|name| {
        let row = dom.create_element_ownerless_fixture("slot", Attributes::default());
        dom.set_attribute(row, "name", name);
        assert!(dom.append_child(root, row));
        row
    });
    let members =
        [("first", Display::Block), ("second", Display::TableCell)].map(|(name, display)| {
            let member = dom.create_element_ownerless_fixture("div", Attributes::default());
            dom.set_attribute(member, "slot", name);
            assert!(dom.append_child(host, member));
            dom.world_mut()
                .insert_one(
                    member,
                    ComputedStyle {
                        display,
                        ..Default::default()
                    },
                )
                .unwrap();
            member
        });
    dom.prepare_slot_projections();
    for (row, member) in rows.iter().zip(members) {
        assert_eq!(dom.checked_composed_children(*row), (vec![member], Ok(())));
    }
    let shared = dom.slot_reader_work_fixture()[1];
    let all_rows = crate::collect_all_rows(&mut dom, &[], &rows);
    crate::wrap_non_cell_content_in_rows(&mut dom, &all_rows);
    assert_eq!(dom.slot_reader_work_fixture()[1], shared);
    let wrapper = dom.get_parent(members[0]).unwrap();
    assert!(dom.world().get::<&AnonymousTableMarker>(wrapper).is_ok());
    assert_eq!(dom.get_parent(wrapper), Some(rows[0]));
    let readers = dom.slot_reader_work_fixture();
    assert_eq!(
        dom.checked_composed_children(rows[0]),
        (vec![wrapper], Ok(()))
    );
    assert_eq!(
        dom.checked_composed_children(rows[1]),
        (vec![members[1]], Ok(()))
    );
    let (cells, columns, height) = crate::build_cell_grid(&dom, &all_rows);
    assert_eq!((columns, height), (1, 2));
    assert_eq!(
        cells.iter().map(|c| c.entity).collect::<Vec<_>>(),
        [wrapper, members[1]]
    );
    assert_eq!(dom.slot_reader_work_fixture(), readers);
    dom.rev_version(host);
    assert_eq!(
        dom.checked_composed_children(rows[0]),
        (vec![wrapper], Ok(()))
    );
    assert_eq!(
        dom.checked_composed_children(rows[1]),
        (vec![members[1]], Ok(()))
    );
    let (fresh, fresh_columns, fresh_height) = crate::build_cell_grid(&dom, &all_rows);
    assert_eq!((fresh_columns, fresh_height), (columns, height));
    assert_eq!(
        fresh.iter().map(|c| c.entity).collect::<Vec<_>>(),
        [wrapper, members[1]]
    );
}

/// Lays out a table with a cell and no row, and returns whether the cell got a row.
/// `left_out` is the set of the mark, if there is one: 0 is the parent of the table, 1 the table.
fn wraps_loose_cell(left_out: Option<&[usize]>) -> bool {
    let mut dom = EcsDom::new();
    let above = dom.create_element_ownerless_fixture("div", Attributes::default());
    let table = dom.create_element_ownerless_fixture("table", Attributes::default());
    let td = dom.create_element_ownerless_fixture("td", Attributes::default());
    assert!(dom.append_child(above, table));
    assert!(dom.append_child(table, td));
    dom.world_mut()
        .insert_one(table, default_table_style())
        .unwrap();
    let cell = ComputedStyle {
        display: Display::TableCell,
        ..Default::default()
    };
    dom.world_mut().insert_one(td, cell).unwrap();
    let _mark = left_out.map(|left| {
        let left = left.iter().map(|&index| [above, table][index]);
        crate::LayoutAfterWalk::begin(left.collect())
    });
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
    dom.get_parent(td) != Some(table)
}

#[test]
fn table_layout_wraps_without_a_walk_and_below_a_left_out_table() {
    for left_out in [None, Some(&[1][..]), Some(&[0])] {
        assert!(wraps_loose_cell(left_out), "{left_out:?}");
    }
}

/// The walk visits every table that layout reaches; one it missed must not lose its cells
/// without a sound.
#[test]
#[cfg(debug_assertions)]
#[should_panic(expected = "which the fixup walk did not visit")]
fn table_that_the_walk_missed_is_reported() {
    wraps_loose_cell(Some(&[]));
}

fn contents_table(levels: u32) -> (EcsDom, elidex_ecs::Entity, [elidex_ecs::Entity; 3]) {
    let mut dom = EcsDom::new();
    let mut make = |display| {
        let node = dom.create_element_ownerless_fixture("div", Attributes::default());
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
    };
    let table = make(Display::Table);
    let cells = std::array::from_fn(|_| make(Display::TableCell));
    let wrappers: Vec<_> = (0..levels).map(|_| make(Display::Contents)).collect();
    assert!(dom.append_child(table, cells[0]));
    let mut parent = table;
    for wrapper in wrappers {
        assert!(dom.append_child(parent, wrapper));
        parent = wrapper;
    }
    assert!(dom.append_child(parent, cells[1]));
    assert!(dom.append_child(table, cells[2]));
    (dom, table, cells)
}

#[test]
fn nested_contents_keep_cell_order_through_fixup_and_layout() {
    use elidex_layout_block::{composed_children_flat, limit::Stops, MAX_LAYOUT_DEPTH};
    let (mut dom, table, cells) = contents_table(MAX_LAYOUT_DEPTH - 1);
    let stops = Stops::now();
    assert_eq!(composed_children_flat(&dom, table), cells);
    let mut previous = None;
    for _ in 0..2 {
        let dispatch = crate::fixup_table(&mut dom, table).unwrap();
        assert_eq!(dispatch.parts, cells);
        let structure = crate::structure::table_structure(&mut dom, table, false);
        assert_eq!(structure.rows.len(), 1);
        let row = structure.rows[0].entity;
        assert_eq!(dom.composed_children(row), cells);
        assert_eq!(structure.children, [row]);
        if let Some(old) = previous.replace(row) {
            assert_eq!(row, old);
        }
    }
    assert!(!stops.interrupted());
}

#[test]
fn contents_at_the_limit_with_no_children_do_not_split_a_row() {
    use elidex_layout_block::{limit::Stops, MAX_LAYOUT_DEPTH};
    let (mut dom, table, [first, middle, last]) = contents_table(MAX_LAYOUT_DEPTH);
    let parent = dom.get_parent(middle).unwrap();
    assert!(dom.remove_child(parent, middle));
    let stops = Stops::now();
    assert_eq!(
        crate::fixup_table(&mut dom, table).unwrap().parts,
        [first, last]
    );
    assert_eq!(dom.get_parent(first), dom.get_parent(last));
    assert!(!stops.interrupted());
}

#[test]
fn rows_on_either_side_of_omitted_contents_stay_in_order() {
    use elidex_layout_block::{composed_children_flat, limit::Stops, MAX_LAYOUT_DEPTH};
    let (mut dom, table, [first, middle, last]) = contents_table(MAX_LAYOUT_DEPTH);
    let parent = dom.get_parent(middle).unwrap();
    let fonts = FontDatabase::new();
    let stops = Stops::now();
    assert_eq!(composed_children_flat(&dom, table), [first, last]);
    assert!(stops.interrupted());
    let mut previous = None;
    for _ in 0..2 {
        let fixup = Stops::now();
        assert_eq!(
            crate::fixup_table(&mut dom, table).unwrap().parts,
            [first, last]
        );
        assert!(fixup.interrupted());
        assert!(!fixup.short_of_space());
        let rows = [first, last].map(|cell| dom.get_parent(cell).unwrap());
        assert_ne!(rows[0], rows[1]);
        assert_eq!(composed_children_flat(&dom, table), rows);
        assert_eq!(dom.get_parent(middle), Some(parent));
        if let Some(old) = previous.replace(rows) {
            assert_eq!(rows, old);
        }
        let _mark = crate::LayoutAfterWalk::begin(std::collections::BTreeSet::new());
        do_layout_table(
            &mut dom,
            table,
            400.,
            None,
            Point::ZERO,
            &fonts,
            0,
            BLOCK_ONLY,
        );
        for cell in [first, last] {
            assert!(dom.world().satisfies::<&LayoutBox>(cell));
        }
    }
    // Shorten the chain itself, leaving the cell between the same two rows.
    let outer = dom.composed_children(table)[1];
    let nested = dom.get_first_child(outer).unwrap();
    assert!(dom.remove_child(outer, nested));
    assert!(dom.append_child(outer, middle));
    let recovered = Stops::now();
    assert_eq!(
        crate::fixup_table(&mut dom, table).unwrap().parts,
        [first, middle, last]
    );
    do_layout_table(
        &mut dom,
        table,
        400.,
        None,
        Point::ZERO,
        &fonts,
        0,
        BLOCK_ONLY,
    );
    // Check the cells, not the number of anonymous rows. Joining adjacent
    // anonymous rows belongs to BX-4 (#11-render-constructs-in-dom-tree).
    for cell in [first, middle, last] {
        assert!(dom.world().satisfies::<&LayoutBox>(cell));
    }
    assert!(!recovered.interrupted());
}

#[test]
fn a_row_spanning_two_parents_stays_after_the_first_row() {
    use elidex_layout_block::{composed_children_flat, MAX_LAYOUT_DEPTH};
    // table[contents[A, chain[X], B], C]. B and C need a row under the table.
    let (mut dom, table, [a, x, b]) = contents_table(MAX_LAYOUT_DEPTH - 1);
    let chain = dom.composed_children(table)[1];
    let wrapper = dom.create_element_ownerless_fixture("div", Attributes::default());
    let c = dom.create_element_ownerless_fixture("td", Attributes::default());
    for (node, display) in [(wrapper, Display::Contents), (c, Display::TableCell)] {
        dom.world_mut()
            .insert_one(
                node,
                ComputedStyle {
                    display,
                    ..Default::default()
                },
            )
            .unwrap();
    }
    assert!(dom.append_child(table, wrapper));
    assert!(dom.insert_children_before(wrapper, &[a, chain, b], None));
    assert!(dom.append_child(table, c));
    assert_eq!(composed_children_flat(&dom, table), [a, b, c]);

    let fonts = FontDatabase::new();
    let check = |dom: &mut EcsDom, expected: &[elidex_ecs::Entity]| {
        assert_eq!(crate::fixup_table(dom, table).unwrap().parts, expected);
        let _mark = crate::LayoutAfterWalk::begin(std::collections::BTreeSet::new());
        do_layout_table(dom, table, 400., None, Point::ZERO, &fonts, 0, BLOCK_ONLY);
        let grid = crate::structure::table_structure(dom, table, false);
        assert_eq!(
            grid.cells
                .iter()
                .map(|cell| cell.entity)
                .collect::<Vec<_>>(),
            expected
        );
        for &cell in expected {
            assert!(dom.world().satisfies::<&LayoutBox>(cell));
        }
    };
    check(&mut dom, &[a, b, c]);
    check(&mut dom, &[a, b, c]);
    let nested = dom.get_first_child(chain).unwrap();
    assert!(dom.remove_child(chain, nested));
    assert!(dom.append_child(chain, x));
    check(&mut dom, &[a, x, b, c]);
}

#[test]
fn anonymous_cell_refreshes_text_indent_on_reuse() {
    use crate::fixup::{fixup, Container};
    use elidex_plugin::TextIndent;
    let mut dom = EcsDom::new();
    let row = dom.create_element_ownerless_fixture("tr", Attributes::default());
    let explicit = dom.create_element_ownerless_fixture("td", Attributes::default());
    let text = dom.create_text_ownerless_fixture("cell");
    assert!(dom.append_child(row, explicit));
    assert!(dom.append_child(row, text));
    let mut previous = None;
    for value in [15., -8.] {
        let indent = TextIndent {
            amount: Dimension::Percentage(value),
            each_line: true,
            hanging: false,
        };
        for (node, display) in [(row, Display::TableRow), (explicit, Display::TableCell)] {
            dom.world_mut()
                .insert_one(
                    node,
                    ComputedStyle {
                        display,
                        text_indent: indent.clone(),
                        ..Default::default()
                    },
                )
                .unwrap();
        }
        let cells = fixup(&mut dom, row, Container::Row);
        assert_eq!(cells.len(), 1);
        assert_eq!(cells[0], *previous.get_or_insert(cells[0]));
        assert_eq!(
            dom.world()
                .get::<&ComputedStyle>(cells[0])
                .unwrap()
                .text_indent,
            dom.world()
                .get::<&ComputedStyle>(explicit)
                .unwrap()
                .text_indent
        );
    }
}
