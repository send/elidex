//! Column groups in the flattened box tree.

use super::*;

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
