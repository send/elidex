//! What a layout pass leaves on nodes, and what its sweep finds (`EcsDom::sweep_output`).

use super::column_flex_cross::{Page, VIEWPORT};
use super::*;
use elidex_ecs::{layout_output_types, AnonymousTableMarker, InColumn, InlineFlow, SweepCounts};
use elidex_plugin::{InlineClientRects, MulticolInfo};
use std::any::TypeId;
use std::collections::{HashMap, HashSet};

/// The `latin` fixture: its `A` and space advance 0.5em.
const FONT: &str = "font-family:serif;font-size:20px;line-height:20px";

pub(super) fn fonts() -> FontDatabase {
    FontDatabase::from_fixtures(
        &[include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../text/elidex-shaping/tests/fixtures/latin.ttf"
        ))],
        "Straße Å",
    )
}

fn text(page: &mut Page, parent: Entity, text: &str) {
    let node = page.dom.create_text_ownerless_fixture(text);
    assert!(page.dom.append_child(parent, node));
}

/// Every formatter, a multicol with a rule that breaks a paragraph with an atomic and an
/// inline element over lines, nested columns, and floated, relative and absolute boxes.
fn census_page() -> Page {
    let mut page = Page::new();
    let body = page.body;
    for display in ["block", "flex", "grid", "inline-block", "flow-root"] {
        let container = page.add(body, &format!("display:{display};{FONT}"));
        let item = page.add(container, "width:50px");
        text(&mut page, item, "AAAA");
    }
    let table = page.add(body, "display:table");
    let caption = page.add(table, "display:table-caption;caption-side:bottom");
    page.add(caption, "height:10px");
    let group = page.add(table, "display:table-row-group");
    let row = page.add(group, "display:table-row");
    for _ in 0..2 {
        let cell = page.add(row, "display:table-cell;vertical-align:middle");
        page.add(cell, "height:20px");
    }
    let loose = page.add(body, "");
    page.add(loose, "display:table-cell;height:20px");

    let columns = "width:200px;columns:2;column-gap:0;column-rule:2px solid;column-fill:auto";
    let multicol = page.add(body, &format!("{columns};height:60px"));
    let paragraph = page.add(multicol, FONT);
    let inline = page.add(paragraph, "display:inline");
    text(&mut page, inline, "AAAA AAAA AAAA ");
    let atomic = page.add(paragraph, "display:inline-block;width:100px;height:20px");
    page.add(atomic, "height:10px");
    let contents = page.add(paragraph, "display:contents");
    text(&mut page, contents, "AAAA AAAA");
    let outer = page.add(body, "width:400px;columns:2");
    let hidden = page.add(outer, "overflow:hidden;position:relative;top:5px");
    let inner = page.add(hidden, "columns:2");
    for _ in 0..3 {
        page.add(inner, "height:30px");
    }

    page.add(body, "float:left;width:20px;height:20px");
    let relative = page.add(body, "position:relative;left:5px;height:20px");
    page.add(relative, "position:absolute;top:1px;width:10px;height:10px");
    page.add(body, "position:fixed;top:1px;width:10px;height:10px");
    page.resolve_styles();
    page
}

fn lay_out(page: &mut Page) -> SweepCounts {
    layout_tree(&mut page.dom, VIEWPORT, &fonts());
    page.dom.last_sweep()
}

fn component_types(dom: &EcsDom) -> HashMap<Entity, HashSet<TypeId>> {
    let nodes = dom.world().iter();
    nodes
        .map(|node| (node.entity(), node.component_types().collect()))
        .collect()
}

/// C1: a component that layout adds to a node is known to the sweep, or named here.
#[test]
fn layout_output_census() {
    let mut page = census_page();
    let before = component_types(&page.dom);
    lay_out(&mut page);

    let mut known: HashSet<TypeId> = layout_output_types().into_iter().collect();
    // On the Document, and written by every pass.
    known.extend([
        TypeId::of::<ScreenViewport>(),
        TypeId::of::<ScreenContentExtent>(),
    ]);
    // Offset state survives the output sweep. Screen layout reconciles it separately.
    let scroll = TypeId::of::<elidex_ecs::ScrollState>();
    assert!(!known.contains(&scroll));
    known.insert(scroll);
    // The nodes that table fixup makes have the components that nodes are made of, and a mark.
    let mut of_new_nodes: HashSet<TypeId> = before.values().flatten().copied().collect();
    of_new_nodes.insert(TypeId::of::<AnonymousTableMarker>());

    let mut added = HashSet::new();
    for (entity, types) in component_types(&page.dom) {
        let had = before.get(&entity).unwrap_or(&of_new_nodes);
        added.extend(types.difference(had).copied());
    }
    let unknown: Vec<_> = added.difference(&known).collect();
    assert!(
        unknown.is_empty(),
        "layout adds {} component types that `layout_output_types` does not list: {unknown:?}",
        unknown.len()
    );
    for (name, id) in [
        ("LayoutBox", TypeId::of::<LayoutBox>()),
        ("InlineClientRects", TypeId::of::<InlineClientRects>()),
        (
            "InlineBoxPieces",
            TypeId::of::<elidex_ecs::InlineBoxPieces>(),
        ),
        ("InlineFlow", TypeId::of::<InlineFlow>()),
        ("InColumn", TypeId::of::<InColumn>()),
        ("MulticolInfo", TypeId::of::<MulticolInfo>()),
    ] {
        assert!(added.contains(&id), "the page has no {name}");
    }
}

/// The boxes of all nodes.
fn boxes(dom: &EcsDom) -> Vec<(Entity, LayoutBox)> {
    let mut query = dom.world().query::<(Entity, &LayoutBox)>();
    let mut boxes: Vec<_> = query.iter().map(|(e, lb)| (e, lb.clone())).collect();
    boxes.sort_by_key(|(entity, _)| *entity);
    boxes
}

/// S1: a pass over unchanged inputs places what the pass before did and finds nothing old.
#[test]
fn a_further_pass_finds_the_same() {
    let mut page = census_page();
    let first = lay_out(&mut page);
    let placed = boxes(&page.dom);
    assert_eq!((first.stale, first.demoted), (0, 0), "{first:?}");
    for _ in 0..2 {
        assert_eq!(lay_out(&mut page), first);
        assert_eq!(boxes(&page.dom), placed);
    }
}

/// K6: the content after the last overflow column is measured in every pass and never placed.
#[test]
fn content_past_the_overflow_columns_is_scratch_in_each_pass() {
    let mut page = Page::new();
    let multicol = page.add(page.body, "width:200px;columns:2;height:10px");
    for _ in 0..1001 {
        page.add(multicol, "height:10px");
    }
    let past = page.add(multicol, "height:10px");
    page.resolve_styles();
    let first = lay_out(&mut page);
    assert!(first.scratch > 0, "{first:?}");
    assert_eq!((first.stale, first.demoted), (0, 0), "{first:?}");
    assert!(page.dom.world().get::<&LayoutBox>(past).is_err());
    assert_eq!(lay_out(&mut page), first);
}

/// A subtree that is hidden loses its output, which the sweep counts as old.
#[test]
fn output_of_a_hidden_subtree_is_old() {
    let mut page = Page::new();
    let around = page.add(page.body, "");
    let inside = page.add(around, "height:10px");
    page.resolve_styles();
    let first = lay_out(&mut page);
    page.dom
        .world_mut()
        .get::<&mut ComputedStyle>(around)
        .unwrap()
        .display = Display::None;
    let second = lay_out(&mut page);
    assert_eq!((second.visited, second.stale), (first.visited, 2));
    assert!(page.dom.world().get::<&LayoutBox>(inside).is_err());
}
