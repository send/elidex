use super::*;

/// A 300 x 600 flex container that does not stretch its items.
fn flex_start(writing_mode: WritingMode, flex_direction: FlexDirection) -> ComputedStyle {
    ComputedStyle {
        display: Display::Flex,
        align_items: AlignItems::FlexStart,
        writing_mode,
        flex_direction,
        ..sized(300., 600.)
    }
}

/// A block 10px wide and 50px high.
fn high(writing_mode: WritingMode) -> ComputedStyle {
    ComputedStyle {
        writing_mode,
        ..sized(10., 50.)
    }
}

/// The y and the height of an item 80px wide in a vertical column, which has the writing mode of
/// the column. A grid has one column of 50px.
#[track_caller]
fn check_column_items(formatters: &[&str], filled: bool, min_height: &Dimension, expected: f32) {
    for mode in [WritingMode::VerticalLr, WritingMode::VerticalRl] {
        let column = flex_start(mode, FlexDirection::Column);
        let what = format!("{mode:?} [y, height]");
        compare(formatters, [0., expected], &what, |formatter| {
            let edit = |s: &mut ComputedStyle| {
                s.writing_mode = mode;
                s.width = Length(80.);
                s.min_height = min_height.clone();
                s.grid_template_columns = columns(50.);
            };
            let content = filled.then(|| high(mode));
            let border = laid_out_with(formatter, &column, &edit, content).border_box();
            [border.origin.y, border.size.height]
        });
    }
}

/// CSS Flexbox 1 §9.4 step 7: an `auto` cross size is `fit-content`, along a vertical inline axis
/// as well. The content is 0 high, in the grid 50, so the minimum of 100 applies. On main the
/// flex container is right, and the block and the grid fill the 600px.
#[test]
fn an_empty_item_of_a_vertical_column_has_its_minimum_height() {
    check_column_items(&["block", "flex", "grid"], false, &Length(100.), 100.);
}

/// The same with content 50px high. On main the table is as high as it is wide, 80px.
#[test]
fn an_item_of_a_vertical_column_has_its_minimum_height() {
    let formatters = ["block", "flex", "grid", "table"];
    check_column_items(&formatters, true, &Length(100.), 100.);
}

/// Without a minimum the item is as high as its content, 50px.
#[test]
fn an_item_of_a_vertical_column_is_as_high_as_its_content() {
    check_column_items(&["block", "flex", "grid", "table"], true, &Auto, 50.);
}

/// CSS Flexbox 1 §9.4 step 7: the inline axis of a vertical item is the cross axis of a
/// horizontal row. On main the block fills the 600px.
#[test]
fn a_vertical_item_of_a_horizontal_row_is_as_high_as_its_content() {
    let row = flex_start(WritingMode::HorizontalTb, FlexDirection::Row);
    let formatters = ["block", "flex", "grid", "table"];
    compare(&formatters, [0., 50.], "[y, height]", |formatter| {
        let edit = |s: &mut ComputedStyle| {
            s.writing_mode = WritingMode::VerticalLr;
            s.grid_template_columns = columns(50.);
        };
        let content = Some(high(WritingMode::VerticalLr));
        let border = laid_out_with(formatter, &row, &edit, content).border_box();
        [border.origin.y, border.size.height]
    });
}

/// The same with the axes exchanged. On main the items fill the 300px.
#[test]
fn a_horizontal_item_of_a_vertical_row_is_as_wide_as_its_content() {
    let row = flex_start(WritingMode::VerticalLr, FlexDirection::Row);
    let formatters = ["block", "flex", "grid", "table"];
    compare(&formatters, [0., 50.], "[x, width]", |formatter| {
        let edit = |s: &mut ComputedStyle| s.grid_template_columns = columns(50.);
        let border = laid_out_with(formatter, &row, &edit, Some(sized(50., 10.))).border_box();
        [border.origin.x, border.size.width]
    });
}

/// CSS Grid 2 §12.5: an `auto` column takes the size of the content of its item, here a flex
/// container 50px high. The second column starts where the first one ends.
#[test]
fn a_flex_container_gives_a_vertical_grid_the_size_of_its_content() {
    for justify_self in [JustifySelf::Start, JustifySelf::Auto] {
        let (mut dom, body) = page();
        let grid = ComputedStyle {
            writing_mode: WritingMode::VerticalLr,
            height: Length(600.),
            justify_content: JustifyContent::FlexStart,
            grid_template_columns: GridTrackList::Explicit(TrackSection::from_tracks(vec![
                TrackSize::Auto,
                TrackSize::Auto,
            ])),
            ..displayed(Display::Grid)
        };
        let grid = child(&mut dom, body, "div", grid);
        let item = ComputedStyle {
            writing_mode: WritingMode::VerticalLr,
            justify_self,
            ..displayed(Display::Flex)
        };
        let item = child(&mut dom, grid, "div", item);
        child(&mut dom, item, "div", high(WritingMode::VerticalLr));
        let next = child(&mut dom, grid, "div", high(WritingMode::VerticalLr));
        run(&mut dom);
        let [item, next] = [item, next].map(|entity| get_layout(&dom, entity).border_box());
        assert_eq!(
            [item.origin.y, item.size.height, next.origin.y],
            [0., 50., 50.],
            "{justify_self:?}"
        );
    }
}

/// CSS 2 §10.3.5 along a vertical inline axis: the float is as high as its content.
#[test]
fn a_float_flex_container_in_a_vertical_block_is_as_high_as_its_content() {
    let edit = |s: &mut ComputedStyle| {
        s.writing_mode = WritingMode::VerticalLr;
        s.float = Float::Left;
    };
    let parent = ComputedStyle {
        height: Length(600.),
        ..vertical_parent()
    };
    let content = Some(high(WritingMode::VerticalLr));
    let border = laid_out_with("flex", &parent, &edit, content).border_box();
    assert_eq!([border.origin.y, border.size.height], [0., 50.]);
}

/// A float and an absolutely positioned box shrink to their content, 10px wide (CSS 2 §10.3.5,
/// §10.3.7).
#[test]
fn horizontal_boxes_out_of_flow_are_as_wide_as_their_content() {
    check(&["flex", "grid"], [0., 10.], |s| s.float = Float::Left);
    check(&["flex", "grid"], [0., 10.], |s| {
        s.position = Position::Absolute;
        s.left = Length(0.);
    });
}

/// CSS Grid 2 §6.2: a grid item fills its 400px column, or fits its content, 10px wide, where it
/// is not stretched.
#[test]
fn a_horizontal_grid_item_fills_its_area_or_fits_its_content() {
    let grid = ComputedStyle {
        grid_template_columns: columns(400.),
        ..displayed(Display::Grid)
    };
    for (justify_self, width) in [(JustifySelf::Auto, 400.), (JustifySelf::Start, 10.)] {
        let what = format!("{justify_self:?} [x, width]");
        compare(&["flex", "grid"], [0., width], &what, |formatter| {
            let edit = |s: &mut ComputedStyle| s.justify_self = justify_self;
            let border = laid_out(formatter, &grid, &edit).border_box();
            [border.origin.x, border.size.width]
        });
    }
}
