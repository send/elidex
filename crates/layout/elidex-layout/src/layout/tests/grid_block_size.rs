//! The box of a grid and the places of its items, as the layout gives them now
//! (docs/plans/2026-12-grid-block-size.md §5).
//!
//! A table holds pages of three lines each:
//!
//! ```text
//! = name: what repairs the page
//! css{child}{child}
//! x y width height | x y width height
//! ```
//!
//! The first line names a PR of that plan (§7) or a slot where the page is not yet what the
//! specification asks for, and nothing where it is. The boxes are border boxes in page
//! coordinates, in document order, of every element that is not marked with `~`. An element
//! `{20}` is an item with a block of that height in it, `~text:A` is a block with a text, and
//! [`SHORT`] has the other abbreviations.

use super::column_flex_cross::{Page, VIEWPORT};
use super::*;
use std::fmt::Write as _;
use std::panic::{catch_unwind, AssertUnwindSafe};

mod baseline;
mod column_distribution;
mod content_alignment;
mod flexible_tracks;
mod free_space;
mod item_alignment;
mod limits;
mod track_lists;

/// Declarations that many pages share. An `ABS` child of a positioned grid is no grid item
/// and shows the track that its `grid-row` or `grid-column` names.
const SHORT: [(&str, &str); 3] = [
    ("G;", "display:grid;width:300px;"),
    ("SUBROWS;", "display:grid;grid-template-rows:subgrid;"),
    ("ABS;", "position:absolute;top:0;right:0;bottom:0;left:0;"),
];

/// The `latin` fixture: its `A` and space advance 0.5em, so at 20px `AAAAAAAA` is 80px wide.
const FONT: &str = "font-family:serif;font-size:20px;line-height:20px";

fn fonts() -> FontDatabase {
    FontDatabase::from_fixtures(
        &[include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../text/elidex-shaping/tests/fixtures/latin.ttf"
        ))],
        "Straße Å",
    )
}

/// The elements of a page that are not marked with `~`, and those with `subgrid` in their css.
#[derive(Default)]
struct Elements {
    shown: Vec<Entity>,
    /// `true` for the rows, `false` for the columns.
    subgrids: Vec<(Entity, bool)>,
}

/// Adds the element that `source` starts with, and returns what follows its css and children.
fn add<'a>(page: &mut Page, parent: Entity, source: &'a str, elements: &mut Elements) -> &'a str {
    let end = source.find(['{', '}']).unwrap_or(source.len());
    let (css, mut rest) = source.split_at(end);
    let (hidden, css) = css
        .strip_prefix('~')
        .map_or((false, css), |css| (true, css));
    let content = css.strip_prefix("text:");
    let height = css.parse::<u32>().ok();
    let css = match (content, height) {
        (Some(_), _) => FONT.to_string(),
        (_, Some(_)) => String::new(),
        _ => SHORT.iter().fold(css.to_string(), |css, (short, long)| {
            css.replace(short, long)
        }),
    };
    let node = page.add(parent, &css);
    if !hidden {
        elements.shown.push(node);
    }
    for (property, rows) in [
        ("grid-template-rows:subgrid", true),
        ("grid-template-columns:subgrid", false),
    ] {
        if css.contains(property) {
            elements.subgrids.push((node, rows));
        }
    }
    if let Some(content) = content {
        let text = page.dom.create_text_ownerless_fixture(content);
        assert!(page.dom.append_child(node, text));
    }
    if let Some(height) = height {
        page.add(node, &format!("height:{height}px"));
    }
    while let Some(child) = rest.strip_prefix('{') {
        rest = add(page, node, child, elements)
            .strip_prefix('}')
            .expect("a child ends with }");
    }
    rest
}

/// The page and its elements that are not marked with `~`.
fn build(source: &str) -> (Page, Vec<Entity>) {
    let mut page = Page::new();
    let mut elements = Elements::default();
    let body = page.body;
    let rest = add(&mut page, body, source, &mut elements);
    assert!(rest.is_empty(), "after the page: {rest}");
    page.resolve_styles();
    // #11-css-property-handler-dual-implementation: `subgrid` computes to one `auto` track.
    for (node, rows) in elements.subgrids {
        let mut style = page
            .dom
            .world_mut()
            .get::<&mut ComputedStyle>(node)
            .unwrap();
        let list = elidex_plugin::GridTrackList::Subgrid {
            line_names: Vec::new(),
        };
        if rows {
            style.grid_template_rows = list;
        } else {
            style.grid_template_columns = list;
        }
    }
    (page, elements.shown)
}

/// The boxes of a page as a table has them, rounded to a hundredth.
fn boxes(source: &str) -> String {
    let (mut page, shown) = build(source);
    let fonts = if source.contains("text:") {
        fonts()
    } else {
        FontDatabase::new()
    };
    layout_tree(&mut page.dom, VIEWPORT, &fonts);
    let round = |value: f32| (value * 100.0).round() / 100.0 + 0.0;
    let boxes: Vec<_> = shown
        .iter()
        .map(|&node| {
            let rect = get_layout(&page.dom, node).border_box();
            format!(
                "{} {} {} {}",
                round(rect.origin.x),
                round(rect.origin.y),
                round(rect.size.width),
                round(rect.size.height)
            )
        })
        .collect();
    boxes.join(" | ")
}

/// Lays out every page of a table; one failure lists all pages with other boxes.
#[track_caller]
pub(super) fn check(table: &str) {
    let lines: Vec<_> = table
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();
    let mut differences = String::new();
    for page in lines.chunks(3) {
        let &[name, source, want] = page else {
            panic!("a page has three lines: {page:?}");
        };
        assert!(name.starts_with("= "), "not the name of a page: {name}");
        let got =
            catch_unwind(AssertUnwindSafe(|| boxes(source))).unwrap_or_else(|_| "panicked".into());
        if got != want {
            write!(
                differences,
                "\n{name}\n{source}\n  got  {got}\n  want {want}"
            )
            .unwrap();
        }
    }
    assert!(!lines.is_empty() && differences.is_empty(), "{differences}");
}

/// `(all layouts, those that are not probes)` of each element that is not marked with `~`.
fn layouts(source: &str) -> Vec<(usize, usize)> {
    let count = build(source).1.len();
    (0..count)
        .map(|index| {
            let (mut page, shown) = build(source);
            TRACK_CHILD.set(Some(shown[index]));
            TRACK_TOTAL.set(0);
            TRACK_DISPATCHES.set(0);
            layout_tree(&mut page.dom, VIEWPORT, &FontDatabase::new());
            TRACK_CHILD.set(None);
            (TRACK_TOTAL.get(), TRACK_DISPATCHES.get())
        })
        .collect()
}

/// CSS Grid 2 §12.1: columns ask for contributions, leaving one row measurement and one placement.
#[test]
fn a_grid_measures_the_row_then_places_each_item() {
    for grid in [
        "~G;grid-template-rows:auto 1fr auto{20}{100}{30}",
        "~G;height:300px;grid-template-rows:auto 1fr auto{20}{100}{30}",
    ] {
        assert_eq!(layouts(grid), [(2, 1); 3], "{grid}");
    }
}

/// #11-nested-flex-grid-items-laid-out-twice: two layouts per level give 2³ at depth three.
#[test]
fn a_grid_in_a_grid_in_a_grid_multiplies_the_layouts() {
    assert_eq!(layouts("~G;{~G;{~G;{20}}}"), [(8, 1)]);
}
