use super::*;
use crate::content::render_constructs_content::ticks;
use elidex_a11y::{build_tree_update, entity_to_node_id};
use elidex_plugin::{LayoutBox, Point};

#[test]
fn h_bound() {
    for f in ["T", "G"] {
        let mut p = case(f);
        let installed = if let Some(inner) = p.dom.take_mutation_dispatcher() {
            p.dom.set_mutation_dispatcher(inner);
            true
        } else {
            false
        };
        re_render(&mut p);
        check(&p, f);
        assert!(
            control(
                &mut p,
                "document.body.appendChild(document.createTextNode('z'))"
            )
            .total()
                > 0
        );
        Frame.report("H-bound", f, installed);
    }
}

#[test]
fn h2_records() {
    for r in REGIMES {
        for f in ["T", "G"] {
            r.report("H2", f, rows::observer(r, f, true).0);
        }
    }
}

pub(crate) fn hit(p: &mut PipelineResult, x: f32, y: f32) -> Option<Entity> {
    p.hit_test(&elidex_layout::HitTestQuery {
        point: Point::new(x, y),
        scroll: p.scroll_offset,
    })
    .map(|h| h.entity)
}

pub(crate) fn hit_fixture(f: &str) -> PipelineResult {
    let mut p=match f {
        // Anonymous padding is zero after layout. The child starts at x=20,
        // leaving (4,10) inside its cell but outside its own border box.
        "T"=>fixture("<div id='table'><div id='row'><div id='inner'>x</div></div></div>",
            "body{margin:0}#table{display:table;border-spacing:0}#row{display:table-row}#inner{margin-left:20px;width:40px;height:30px}"),
        "G"=>fixture("<p id='p'></p>","body,p{margin:0}p::before{content:'x';font-size:24px;line-height:30px}"),
        _=>fixture("<p id='p'>x</p>","body,p{margin:0;font-size:24px;line-height:30px}"),
    };
    re_render(&mut p);
    p
}

#[test]
fn h3_targets() {
    let mut author = hit_fixture("author");
    let origin = id(&author, "p");
    let target = hit(&mut author, 4., 10.).unwrap();
    assert!(target == origin || author.dom.get_parent(target) == Some(origin));
    for f in ["T", "G"] {
        let mut p = hit_fixture(f);
        let child = produced(&p, if f == "T" { "row" } else { "p" });
        if f == "T" {
            let cell = p.dom.world().get::<&LayoutBox>(child).unwrap();
            assert_eq!(cell.padding.horizontal(), 0.);
            assert!(cell.border_box().contains(Point::new(4., 10.)));
            assert!(
                p.dom
                    .world()
                    .get::<&LayoutBox>(id(&p, "inner"))
                    .unwrap()
                    .border_box()
                    .origin
                    .x
                    > 4.
            );
        }
        let result = hit(&mut p, 4., 10.);
        let pseudo = result.is_some_and(|e| p.dom.world().get::<&PseudoElementMarker>(e).is_ok());
        let anonymous =
            result.is_some_and(|e| p.dom.world().get::<&AnonymousTableMarker>(e).is_ok());
        let first = result.and_then(|e| {
            crate::app::hover::collect_hover_chain(&p.dom, e)
                .first()
                .copied()
        });
        Frame.report(
            "H3",
            f,
            format_args!("target={result:?} pseudo={pseudo} anonymous={anonymous} hover={first:?}"),
        );
    }
}

#[test]
fn h4_versions() {
    Frame.report(
        "H4",
        "G",
        format_args!("before/after/equal={:?}", ticks(true)),
    );
}

fn geometry(p: &PipelineResult, child: Entity) -> (bool, bool) {
    (
        p.dom.world().get::<&LayoutBox>(child).is_ok(),
        p.dom
            .screen_geometry()
            .unwrap()
            .box_fragments(child)
            .next()
            .is_some(),
    )
}

#[test]
fn h5_replaced() {
    for tag in ["img", "input", "video"] {
        let mut p = fixture(
            &format!("<{tag} id='origin'></{tag}><div id='control'></div>"),
            "#origin{width:100px;height:100px}",
        );
        eval(&mut p,"globalThis.child=document.createElement('div');child.textContent='x';byId('origin').appendChild(child)");
        let child = p.dom.get_last_child(id(&p, "origin")).unwrap();
        re_render(&mut p);
        let result = geometry(&p, child);
        eval(&mut p, "byId('control').appendChild(child)");
        re_render(&mut p);
        assert_eq!(geometry(&p, child), (true, true));
        Frame.report("H5", tag, format_args!("box/fragment={result:?}"));
    }
}

pub(crate) fn label(p: &PipelineResult, name: &str) -> String {
    let key = entity_to_node_id(id(p, name));
    let tree = build_tree_update(&p.dom, p.document, None);
    tree.nodes
        .iter()
        .find(|(n, _)| *n == key)
        .expect("accessible node")
        .1
        .label()
        .unwrap_or_default()
        .to_owned()
}

pub(crate) fn text_under(p: &PipelineResult, name: &str, text: &str) -> bool {
    let key = entity_to_node_id(id(p, name));
    let tree = build_tree_update(&p.dom, p.document, None);
    let parent = &tree.nodes.iter().find(|(n, _)| *n == key).unwrap().1;
    tree.nodes.iter().any(|(k, node)| {
        parent.children().contains(k)
            && node.role() == accesskit::Role::TextRun
            && node.label() == Some(text)
    })
}

#[test]
fn h6_pool_and_parent() {
    let mut p = pool();
    let expr = "byId('x').parentNode.tagName";
    assert_eq!(read(&mut p, expr), "DIV");
    re_render(&mut p);
    check(&p, "T");
    let tag = read(&mut p, expr);
    let wrappers: Vec<_> = p
        .dom
        .children_iter(id(&p, "block"))
        .filter(|&e| p.dom.world().get::<&AnonymousTableMarker>(e).is_ok())
        .collect();
    assert_eq!(wrappers.len(), 2);
    eval(&mut p, CHANGE_RUNS);
    re_render(&mut p);
    let wrapper = wrappers
        .iter()
        .copied()
        .find(|&e| p.dom.get_parent(e).is_none())
        .unwrap_or(wrappers[0]);
    let live = p.dom.contains(wrapper);
    let parentless = live && p.dom.get_parent(wrapper).is_none();
    let root = p.dom.root_entities().contains(&wrapper);
    Frame.report(
        "H6",
        "T",
        format_args!("live={live} parentless={parentless} root={root} parent={tag}"),
    );
}

#[test]
fn h6_empty_and_name() {
    let mut p = fixture(
        "<p id='p'></p><p id='control'>x</p><span role='button' id='button'>y</span>",
        "#p::before,span::before{content:'x'}span::after{content:'z'}",
    );
    let expr = "byId('p').matches(':empty')";
    assert_eq!(read(&mut p, expr), "true");
    re_render(&mut p);
    check(&p, "G");
    assert!(text_under(&p, "control", "x"));
    let empty = read(&mut p, expr);
    let run = text_under(&p, "p", "x");
    let name = label(&p, "button");
    Frame.report(
        "H6",
        "G",
        format_args!("empty={empty} text_run={run} name={name:?}"),
    );
}

#[test]
fn h7_whole_text() {
    let mut p = generated("y");
    let expr = "byId('p').lastChild.wholeText";
    let before = read(&mut p, expr);
    assert_eq!(before, "y");
    re_render(&mut p);
    check(&p, "G");
    let after = read(&mut p, expr);
    eval(&mut p,"globalThis.q=document.createElement('p');q.appendChild(document.createTextNode('x'));q.appendChild(document.createTextNode('y'))");
    assert_eq!(read(&mut p, "q.lastChild.wholeText"), "xy");
    Frame.report("H7", "G", format_args!("{before}->{after}"));
}
