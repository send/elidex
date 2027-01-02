//! Boxes that take the min-content width of text without spaces (CSS Sizing 3 §2.1, CSS Text 3
//! §5). Every character is 10px wide.

use super::column_flex_cross::{Page, VIEWPORT};
use super::*;

const FONT: &str = "font-family:Elidex Test Digits;font-size:20px;line-height:20px";

fn text(page: &mut Page, parent: Entity, content: &str) {
    let text = page.dom.create_text_ownerless_fixture(content);
    assert!(page.dom.append_child(parent, text));
}

fn digits() -> FontDatabase {
    FontDatabase::from_fixture(include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../core/elidex-render/tests/fixtures/digits.ttf"
    )))
}

fn sizes(page: &mut Page, nodes: &[Entity]) -> Vec<(f32, f32)> {
    let fonts = digits();
    page.resolve_styles();
    layout_tree(&mut page.dom, VIEWPORT, &fonts);
    let size = |&node: &Entity| {
        let size = get_layout(&page.dom, node).content.size;
        (size.width, size.height)
    };
    nodes.iter().map(size).collect()
}

/// The automatic minimum size of an item (CSS Flexbox 1 §4.5) is one character, not a sentence.
#[test]
fn a_flex_item_shrinks_to_the_widest_piece() {
    let mut page = Page::new();
    let items = ["日本語", "foo-bar"].map(|content| {
        let container = page.add(page.body, "display:flex;width:1px;align-items:start");
        let item = page.add(container, FONT);
        text(&mut page, item, content);
        item
    });
    assert_eq!(sizes(&mut page, &items), [(10., 60.), (40., 40.)]);
}

/// A column is not narrower than the min-content of its cells (CSS Tables 3 §3.8.3).
#[test]
fn a_table_column_shrinks_to_the_widest_piece() {
    let mut page = Page::new();
    let table = page.add(page.body, "display:table;width:1px;border-spacing:0");
    let row = page.add(table, "display:table-row");
    let cells = ["日本語", "foo-bar"].map(|content| {
        let cell = page.add(row, &format!("display:table-cell;{FONT}"));
        text(&mut page, cell, content);
        cell
    });
    let widths: Vec<_> = sizes(&mut page, &cells).iter().map(|s| s.0).collect();
    assert_eq!(widths, [10., 40.]);
}

#[test]
// Before removing the two trial layouts, all eight min/max pairs were
// 1/300. An orthogonal atomic in a run still counts as zero under no_probe
// (#11-orthogonal-atomic-chain-doubles-layout).
fn grid_auto_column_with_a_single_inline_block() {
    for (owner, child, kind) in [
        ("horizontal-tb", "vertical-rl", "fixed"),
        ("horizontal-tb", "horizontal-tb", "fixed"),
        ("vertical-rl", "horizontal-tb", "fixed"),
        ("vertical-rl", "vertical-rl", "fixed"),
        ("vertical-rl", "horizontal-tb", "digits"),
        ("vertical-rl", "vertical-rl", "digits"),
        ("vertical-rl", "horizontal-tb", "image"),
        ("vertical-rl", "vertical-rl", "image"),
    ] {
        let mut page = Page::new();
        let grid = page.add(page.body, &format!("display:grid;writing-mode:{owner};width:300px;height:300px;grid-template-columns:auto;justify-content:flex-start"));
        let item = page.add(grid, FONT);
        let atomic = page.add(item, &format!("display:inline-block;writing-mode:{child}"));
        if kind == "digits" {
            text(&mut page, atomic, "123");
        } else {
            page.add_tag(
                if kind == "image" { "img" } else { "div" },
                atomic,
                "display:block;width:42px;height:37px",
            );
        }

        let (width, height) = sizes(&mut page, &[item])[0];
        let inline = if owner == "horizontal-tb" {
            width
        } else {
            height
        };
        if owner == child {
            assert!(inline > 0., "{owner} {kind}");
        } else {
            assert_eq!(inline, 0., "{owner} {kind}");
        }
    }
}

#[test]
fn grid_flexible_columns_share_space_down_to_the_widest_piece() {
    for (extra, expected) in [
        ("", (150., 40.)),
        ("white-space:nowrap", (300., 20.)),
        ("white-space:nowrap;min-width:0", (150., 20.)),
        ("white-space:nowrap;overflow:scroll", (150., 20.)),
    ] {
        let mut page = Page::new();
        let grid = page.add(
            page.body,
            "display:grid;width:300px;grid-template-columns:1fr 1fr",
        );
        let items = [(); 2].map(|()| {
            let item = page.add(grid, &format!("{FONT};{extra}"));
            text(&mut page, item, &"日本語".repeat(10));
            item
        });
        assert_eq!(sizes(&mut page, &items), [expected; 2], "{extra}");
    }
}

fn grid_sizes(page: &mut Page, grid: Entity) -> (f32, f32) {
    use elidex_layout_block::intrinsic::{content_sizes, max_content_size};
    page.resolve_styles();
    let fonts = digits();
    let env = super::intrinsic_pr1::env(&fonts);
    let reference = Size {
        width: None,
        height: None,
    };
    let both = content_sizes(&mut page.dom, grid, reference, &env);
    assert_eq!(
        max_content_size(&mut page.dom, grid, reference, &env),
        both.max_content
    );
    (both.min_content, both.max_content)
}

#[test]
fn grid_measures_anonymous_and_wrapped_text_in_both_constraints() {
    for (content, extra, expected) in [
        ("日本語", "", (10., 30.)),
        ("日本。", "", (20., 30.)),
        ("foo-bar", "", (40., 70.)),
        ("日本語", "white-space:nowrap", (30., 30.)),
    ] {
        for anonymous in [true, false] {
            let mut page = Page::new();
            let grid = page.add(page.body, &format!("display:grid;{FONT};{extra}"));
            let parent = if anonymous { grid } else { page.add(grid, "") };
            text(&mut page, parent, content);
            assert_eq!(
                grid_sizes(&mut page, grid),
                expected,
                "{content} {extra} {anonymous}"
            );
        }
    }
}

#[test]
fn grid_button_contributes_its_children_and_its_outer_edges_once() {
    for display in ["flex", "grid"] {
        let mut page = Page::new();
        let grid = page.add(page.body, "display:grid");
        let button = page.add_button(
            grid,
            &format!("display:{display};padding:0 5px;border:0;margin:0 3px"),
        );
        page.add(button, "width:400px;height:20px");
        assert_eq!(grid_sizes(&mut page, grid), (416., 416.), "{display}");
    }
}

#[test]
fn inherited_axis_drops_the_items_own_width_before_sizes_are_known() {
    let mut page = Page::new();
    let grid = page.add(page.body, "display:grid");
    let child = page.add(
        grid,
        "display:grid;width:80px;min-width:80px;max-width:80px",
    );
    page.resolve_styles();
    page.dom
        .world_mut()
        .get::<&mut ComputedStyle>(child)
        .unwrap()
        .grid_template_columns = elidex_plugin::GridTrackList::Subgrid { line_names: vec![] };
    let fonts = digits();
    let env = super::intrinsic_pr1::env(&fonts);
    let both = elidex_layout_block::intrinsic::compute_intrinsic_sizes(&mut page.dom, grid, &env);
    assert_eq!((both.min_content, both.max_content), (0., 0.));
}

#[test]
fn grid_maximum_keeps_the_minimum_floor_after_negative_spacing_or_indent() {
    for (extra, expected) in [("word-spacing:-40px", 20.), ("text-indent:-20px", 40.)] {
        let mut page = Page::new();
        let grid = page.add(page.body, "display:grid");
        let item = page.add(grid, &format!("{FONT};{extra}"));
        if extra.starts_with("word") {
            text(&mut page, item, "AA AA");
        } else {
            page.add(item, "display:inline-block;width:10px;height:5px");
            let atomic = page.add(item, "display:inline-block;text-indent:0");
            text(&mut page, atomic, "AAAA");
        }
        assert_eq!(grid_sizes(&mut page, grid), (expected, expected));
    }
}

#[test]
fn grid_rows_and_final_placement_see_the_same_space_for_floats() {
    for (width, height) in [(30, 40.), (100, 20.)] {
        let mut page = Page::new();
        let grid = page.add(
            page.body,
            &format!("display:grid;grid-template-columns:{width}px"),
        );
        let item = page.add(grid, "align-self:center;height:100%");
        let children = [(); 2].map(|()| page.add(item, "float:left;width:25px;height:20px"));
        let boxes = sizes(&mut page, &[grid, item, children[0], children[1]]);
        assert_eq!((boxes[0].1, boxes[1].1), (height, height));
        assert_eq!(&boxes[2..], &[(25., 20.); 2]);
        let top = |child| get_layout(&page.dom, child).content.origin.y;
        assert_eq!(top(children[1]) - top(children[0]), height - 20.);
    }
}
