//! The baseline of a flex item whose cross size is stated (CSS Flexbox 1 §9.4): the item is
//! laid out for it before the lines are sized.

use super::column_flex_cross::Page;
use super::*;

/// An item that the flex algorithm needs no layout of, but for its baseline.
const STATED: &str = "width:100px;min-width:0";

/// The bottom edges of an atomic inline in each of two items, whose baselines they are.
fn baselines(align: &str) -> [[f32; 2]; 2] {
    let mut page = Page::new();
    let container = page.add(page.body, &format!("display:flex;align-items:{align}"));
    let atomics = [(50, 20), (90, 40)].map(|(item, atomic)| {
        let item = page.add(container, &format!("{STATED};height:{item}px"));
        page.add(
            item,
            &format!("display:inline-block;width:10px;height:{atomic}px"),
        )
    });
    [(); 2].map(|()| {
        page.layout();
        atomics.map(|atomic| get_layout(&page.dom, atomic).border_box().bottom())
    })
}

#[test]
fn items_with_a_stated_height_are_aligned_in_the_first_layout() {
    assert_eq!(baselines("baseline"), [[40., 40.]; 2]);
    assert_eq!(baselines("flex-start"), [[20., 40.]; 2], "control");
}

/// The boxes of a row of two items in the first layout. A child of the first item has half
/// its height, and the line under it, which has the baseline, ends at 60px as in the second.
fn row_with_a_percentage(align: &str) -> Vec<LayoutBox> {
    let mut page = Page::new();
    let container = page.add(page.body, &format!("display:flex;align-items:{align}"));
    let first = page.add(container, &format!("{STATED};height:80px"));
    let half = page.add(first, "height:50%");
    let atomic = "display:inline-block;width:10px;height";
    let below = page.add(first, &format!("{atomic}:20px"));
    let second = page.add(container, &format!("{STATED};height:90px"));
    let line = page.add(second, &format!("{atomic}:60px"));
    page.layout();
    assert_eq!(get_layout(&page.dom, half).content.size.height, 40.);
    [container, first, half, below, second, line]
        .map(|entity| get_layout(&page.dom, entity))
        .to_vec()
}

#[test]
fn a_percentage_of_a_stated_height_counts_for_the_baseline() {
    assert_eq!(
        row_with_a_percentage("baseline"),
        row_with_a_percentage("flex-start")
    );
}

/// The size across the main axis of an item whose child has `child` as a size and breaks two
/// atomics of 40px over as many lines as that needs.
fn cross_size(direction: &str, child: &str) -> f32 {
    let mut page = Page::new();
    let (container, item, atomic) = match direction {
        "column" => (
            "display:flex;flex-direction:column;align-items:flex-start;height:200px",
            "writing-mode:vertical-rl;height:100px;min-height:0",
            "display:inline-block;width:20px;height:40px",
        ),
        _ => (
            "display:flex;align-items:flex-start",
            "width:100px;min-width:0",
            "display:inline-block;width:40px;height:20px",
        ),
    };
    let container = page.add(page.body, container);
    let item = page.add(container, item);
    let child = page.add(item, child);
    for _ in 0..2 {
        page.add(child, atomic);
    }
    page.layout();
    let size = get_layout(&page.dom, item).content.size;
    if direction == "column" {
        size.width
    } else {
        size.height
    }
}

/// The layout that gives a column item its width has the item's height for percentages.
#[test]
fn a_percentage_in_a_column_item_counts_for_its_width() {
    let half = cross_size("column", "height:50px");
    assert!(half > cross_size("column", "height:100px"), "control");
    assert_eq!(cross_size("column", "height:50%"), half);
}

/// The layout that gives a row item its height has the item's width for percentages.
#[test]
fn a_percentage_in_a_row_item_counts_for_its_height() {
    let half = cross_size("row", "width:50px");
    assert!(half > cross_size("row", "width:100px"), "control");
    assert_eq!(cross_size("row", "width:50%"), half);
}

/// How often a box of the size `inner` is laid out in `depth` nested flex containers, each
/// with `sizes`.
fn layouts(depth: usize, align: &str, sizes: &str, inner: &str) -> usize {
    let mut page = Page::new();
    let mut around = page.body;
    for _ in 0..depth {
        let css = format!("{sizes};display:flex;align-items:{align}");
        around = page.add(around, &css);
    }
    let item = page.add(around, inner);
    TRACK_CHILD.set(Some(item));
    TRACK_TOTAL.set(0);
    page.layout();
    TRACK_CHILD.set(None);
    TRACK_TOTAL.get()
}

/// The number of layouts of the inner box in six containers. The last column is without the
/// layout that `layout_items_cross` does for the baseline of an item with a stated height.
///
/// | Sizes | `flex-start` | `baseline` | `baseline` without it |
/// |---|---|---|---|
/// | all heights stated | 1 | 64 | 1 |
/// | only the height of the inner box stated | 32 | 64 | 32 |
/// | the same, and no widths of the containers | 243 | 486 | 243 |
#[test]
fn number_of_layouts_in_nested_baseline_containers() {
    let stated = format!("{STATED};height:50px");
    for (depth, inner) in [4, 5, 6]
        .into_iter()
        .flat_map(|depth| [(depth, stated.as_str()), (depth, STATED)])
    {
        let counts = ["flex-start", "baseline"]
            .map(|align| [&stated, STATED, ""].map(|sizes| layouts(depth, align, sizes, inner)));
        println!("COUNTS depth {depth}, inner {inner}: {counts:?}");
        if (depth, inner) == (6, stated.as_str()) {
            assert_eq!(counts, [[1, 32, 243], [64, 64, 486]]);
        }
    }
}
