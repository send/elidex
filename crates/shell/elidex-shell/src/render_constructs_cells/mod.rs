//! Umbrella §6. Assert the contract, independently of the measurements.
use crate::render_constructs_effects::hypotheses::{hit, hit_fixture, label, text_under};
use crate::render_constructs_effects::{
    bound_pass, case, eval, fixture, generated, id, pass, read, rows, table, Bound,
};
use crate::{re_render, PipelineResult};
use elidex_a11y::{build_tree_update, entity_to_node_id};
use elidex_ecs::{AnonymousTableMarker, Entity, NodeKind, PseudoElementMarker};
use elidex_plugin::{LayoutBox, Point, Rect};
use elidex_render::DisplayItem;

mod bx1;
mod bx2;
mod bx3;
mod bx4;
mod bx5;
mod delivery;
mod tree_writes;

fn rect(p: &PipelineResult, name: &str) -> Rect {
    p.dom
        .screen_geometry()
        .unwrap()
        .union_border_boxes(id(p, name))
        .unwrap_or_else(|| panic!("missing box for #{name}"))
}

fn glyphs(p: &PipelineResult) -> Vec<(u32, Point)> {
    let mut out = vec![];
    for item in p.display_list.ungrouped_items() {
        if let DisplayItem::Text { glyphs, .. } = item {
            out.extend(glyphs.iter().map(|g| (g.glyph_id, g.position)));
        }
    }
    out
}

fn text(p: &PipelineResult) -> Vec<u32> {
    glyphs(p).into_iter().map(|g| g.0).collect()
}

fn literal(s: &str) -> Vec<u32> {
    let mut p = fixture(&format!("<p>{s}</p>"), "");
    re_render(&mut p);
    let ids = text(&p);
    assert!(!ids.is_empty());
    ids
}

fn ax(p: &PipelineResult, name: &str) -> accesskit::Node {
    let key = entity_to_node_id(id(p, name));
    build_tree_update(&p.dom, p.document, None)
        .nodes
        .into_iter()
        .find(|(k, _)| *k == key)
        .unwrap()
        .1
}

fn entities(p: &PipelineResult) -> std::collections::HashSet<Entity> {
    p.dom.world().query::<Entity>().iter().collect()
}

fn nodes(p: &PipelineResult) -> usize {
    p.dom.world().query::<&NodeKind>().iter().count()
}

fn twice(p: &mut PipelineResult, mut check: impl FnMut(&mut PipelineResult)) {
    for _ in 0..2 {
        re_render(p);
        check(p);
    }
}

fn stale() -> (PipelineResult, Entity) {
    let mut p=fixture("<div style='height:50px'><div id='a'></div></div><div id='b'><div id='m'></div></div><div id='c'></div>",
        "body{margin:0}#a,#b,#c,#m{width:40px;height:50px}");
    re_render(&mut p);
    assert_eq!(hit(&mut p, 10., 10.), Some(id(&p, "a")));
    assert_eq!(hit(&mut p, 10., 60.), Some(id(&p, "m")));
    let removed = id(&p, "a");
    eval(
        &mut p,
        "byId('a').remove();byId('c').appendChild(byId('m'))",
    );
    (p, removed)
}

fn labelled(pseudo: bool) {
    let mut p = fixture(
        "<input id='input' aria-labelledby='l'><span id='l'>Name</span>",
        if pseudo {
            "#l::before{content:'x'}"
        } else {
            ""
        },
    );
    if pseudo {
        re_render(&mut p);
    }
    eval(&mut p, "byId('l').style.display='none'");
    twice(&mut p, |p| assert_eq!(label(p, "input"), "Name"));
}

fn root_position(html: &str, css: &str) -> (Rect, Vec<u8>) {
    // A new stacking context around #abs would trap it below the sibling.
    let mut p=fixture(&format!("{html}<div id='peer'></div>"),&format!("body{{margin:0}}#abs,#peer{{position:absolute;top:17px;left:13px;width:10px;height:10px}}#abs{{background:red;z-index:2}}#peer{{background:blue;z-index:1}}{css}"));
    re_render(&mut p);
    let a = rect(&p, "abs");
    assert!(a.size.width > 0. && a.size.height > 0.);
    re_render(&mut p);
    assert_eq!(rect(&p, "abs"), a);
    let order: Vec<_> = p
        .display_list
        .ungrouped_items()
        .filter_map(|item| match item {
            DisplayItem::SolidRect { color, .. }
                if color.g == 0 && (color.r == 255 || color.b == 255) =>
            {
                Some(color.r)
            }
            _ => None,
        })
        .collect();
    assert!(order.contains(&0) && order.contains(&255), "{order:?}");
    (a, order)
}

fn empty_cell(generated: bool) {
    let rule = if generated {
        "td::before{content:'x'}"
    } else {
        ""
    };
    let mut p=fixture("<table><tr><td></td></tr></table>",&format!("td{{width:40px;height:30px;empty-cells:hide;background:red;border:3px solid blue}}{rule}"));
    twice(&mut p, |p| {
        let solid = |red, blue| {
            p.display_list.ungrouped_items().any(|item|matches!(item,DisplayItem::SolidRect{color,..} if color.r==red&&color.g==0&&color.b==blue))
        };
        assert_eq!((solid(255, 0), solid(0, 255)), (generated, generated));
    });
}
