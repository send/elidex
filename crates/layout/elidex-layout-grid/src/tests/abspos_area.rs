//! The grid area that contains an absolutely positioned child (CSS Grid 2 §10.1).

use super::*;
use elidex_plugin::Position;

/// The size of a child stretched over the area from line 2 to `end` on both axes, in a grid
/// of three 60.35px tracks per axis and 5.1px padding, with the grid at `start` on both axes.
fn area_size(start: f32, end: &GridLine) -> elidex_plugin::Size {
    let tracks =
        || GridTrackList::Explicit(TrackSection::from_tracks(vec![TrackSize::Length(60.35); 3]));
    let mut dom = EcsDom::new();
    let grid = dom.create_element_ownerless_fixture("div", Attributes::default());
    let mut style = ComputedStyle {
        display: Display::Grid,
        position: Position::Relative,
        width: Dimension::Length(181.05),
        height: Dimension::Length(181.05),
        grid_template_columns: tracks(),
        grid_template_rows: tracks(),
        ..Default::default()
    };
    style.padding.right = Dimension::Length(5.1);
    style.padding.bottom = Dimension::Length(5.1);
    dom.world_mut().insert_one(grid, style).unwrap();
    let child = dom.create_element_ownerless_fixture("div", Attributes::default());
    let _ = dom.append_child(grid, child);
    dom.world_mut()
        .insert_one(
            child,
            ComputedStyle {
                display: Display::Block,
                position: Position::Absolute,
                top: Dimension::ZERO,
                right: Dimension::ZERO,
                bottom: Dimension::ZERO,
                left: Dimension::ZERO,
                grid_column_start: GridLine::Line(2),
                grid_column_end: end.clone(),
                grid_row_start: GridLine::Line(2),
                grid_row_end: end.clone(),
                ..Default::default()
            },
        )
        .unwrap();
    do_layout_grid(
        &mut dom,
        grid,
        800.0,
        None,
        Point::new(start, start),
        &FontDatabase::new(),
        0,
        layout_block_only,
    );
    get_layout(&dom, child).content.size
}

/// 60.35 is the track between the lines. From line 2 to the padding edge it is
/// 181.05 + 5.1 - 60.35.
#[test]
fn area_has_the_same_size_at_every_position() {
    for (end, expected) in [
        (GridLine::Line(3), 60.35_f32),
        (GridLine::Auto, 181.05 + 5.1 - 60.35),
    ] {
        let sizes: Vec<_> = [0.0, 8.0, 1000.3, 8192.0, 8192.3]
            .into_iter()
            .map(|start| (start, area_size(start, &end)))
            .collect();
        assert!(
            sizes.iter().all(|(_, size)| {
                [size.width, size.height].map(f32::to_bits) == [expected.to_bits(); 2]
            }),
            "{end:?}: expected {expected:.8} at every start, got {sizes:.8?}"
        );
    }
}
