//! The inline size of the boxes of table rows and row groups (CSS Tables 3 §3.11).

use super::*;

/// A row and its group span the columns and the spacing between them, wherever the table is.
#[test]
fn rows_and_groups_are_as_wide_as_their_columns_at_every_position() {
    let style = ComputedStyle {
        border_spacing_h: 2.1,
        width: Dimension::Length(120.7),
        ..default_table_style()
    };
    let font_db = FontDatabase::new();
    let widths: Vec<(f32, f32, f32)> = [0.0, 8.0, 1000.3, 8192.0, 8192.3]
        .into_iter()
        .map(|start| {
            let mut dom = EcsDom::new();
            let mut parent = dom.create_element_ownerless_fixture("table", Attributes::default());
            dom.world_mut().insert_one(parent, style.clone());
            let table = parent;
            let mut boxes = Vec::new();
            for (tag, display) in [("tbody", Display::TableRowGroup), ("tr", Display::TableRow)] {
                let child = dom.create_element_ownerless_fixture(tag, Attributes::default());
                dom.world_mut().insert_one(
                    child,
                    ComputedStyle {
                        display,
                        ..Default::default()
                    },
                );
                dom.append_child(parent, child);
                boxes.push(child);
                parent = child;
            }
            for _ in 0..2 {
                let cell = dom.create_element_ownerless_fixture("td", Attributes::default());
                dom.world_mut().insert_one(
                    cell,
                    ComputedStyle {
                        display: Display::TableCell,
                        height: Dimension::Length(20.0),
                        ..Default::default()
                    },
                );
                dom.append_child(parent, cell);
            }
            do_layout_table(
                &mut dom,
                table,
                800.0,
                None,
                Point::new(start, 0.0),
                &font_db,
                0,
                test_layout_child,
            );
            let width = |entity| get_layout(&dom, entity).content.size.width;
            (start, width(boxes[0]), width(boxes[1]))
        })
        .collect();
    assert!(
        widths
            .iter()
            .all(|&(_, group, row)| { [group, row].map(f32::to_bits) == [116.5_f32.to_bits(); 2] }),
        "expected 116.5 at every start, got (start, group, row) {widths:.8?}"
    );
}
