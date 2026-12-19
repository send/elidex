use super::*;
use crate::render_constructs_effects::{TABLE_CSS, TABLE_HTML};

#[test]
#[ignore = "#11-render-constructs-in-dom-tree C-title: passes once BX-4 lands"]
fn c_title() {
    let mut p = fixture(
        "<div></div>",
        "head{display:table} title{display:table-row}title::before{content:'x'}",
    );
    eval(&mut p,"globalThis.title=document.createElement('title');globalThis.page=document.createTextNode('Page');title.appendChild(page);var child=document.createElement('span');child.textContent='excluded';title.appendChild(child);document.head.appendChild(title)");
    let check = |p: &mut PipelineResult| {
        assert_eq!(
            read(
                p,
                "[title.text,document.title,page.parentNode===title].join('/')"
            ),
            "Page/Page/true"
        );
    };
    check(&mut p);
    twice(&mut p, check);
}

#[test]
#[ignore = "#11-render-constructs-in-dom-tree C-rows: passes once BX-4 lands"]
fn c_rows() {
    let mut p = fixture("<table id='t'></table>", "");
    eval(&mut p,"globalThis.t=byId('t');t.appendChild(document.createElement('thead'));t.appendChild(document.createElement('thead')).appendChild(document.createElement('td'))");
    let check = |p: &mut PipelineResult| assert_eq!(read(p, "t.rows.length"), "0");
    check(&mut p);
    twice(&mut p, check);
}

// C-reach: public parent and painted order. BX-4 adds box relation membership.
#[test]
#[ignore = "#11-render-constructs-in-dom-tree C-reach: passes once BX-4 lands"]
fn c_reach() {
    let mut parents = Vec::new();
    for contents in [false, true] {
        let cell = "<div id='c'>C</div>";
        let middle = if contents {
            format!("<div id='wrap'>{cell}</div>")
        } else {
            cell.to_owned()
        };
        let mut p = fixture(
            &format!("<div id='block'><div>A</div>{middle}<div>B</div></div>"),
            "#c{display:table-cell}#wrap{display:contents}",
        );
        let cell = id(&p, "c");
        let parent = p.dom.get_parent(cell);
        let expected = literal("ACB");
        twice(&mut p, |p| {
            parents.push((
                contents,
                p.dom.get_parent(cell) == parent,
                text(p) == expected,
            ));
        });
    }
    assert!(
        parents.iter().all(|(_, ok, order)| *ok && *order),
        "contents, parent preserved, ACB order: {parents:?}"
    );
}

fn xy(explicit: bool) -> PipelineResult {
    let row = if explicit {
        "<div id='row' style='display:table-row'><div id='x'>X</div></div>"
    } else {
        "<div id='x'>X</div>"
    };
    let mut p = fixture(
        &format!("<div id='t' style='display:table'>{row}</div>"),
        "#x,#y,#w{display:table-cell;width:40px;height:30px}",
    );
    eval(
        &mut p,
        if explicit {
            "globalThis.row=byId('row')"
        } else {
            "globalThis.row=byId('t')"
        },
    );
    p
}

// C-xy: public answers only. Anchor and box identities belong to BX-4.
#[test]
#[ignore = "#11-render-constructs-in-dom-tree C-xy: passes once BX-4 lands"]
fn c_xy() {
    let mut p = xy(false);
    let mut control = xy(true);
    let mut differences = Vec::new();
    let mut cells = std::collections::HashMap::new();
    let append = "globalThis.y=document.createElement('div'); \
        y.id='y'; y.textContent='Y'; row.appendChild(y)";
    let prepend = "globalThis.w=document.createElement('div'); \
        w.id='w'; w.textContent='W'; row.insertBefore(w,row.firstChild)";
    for (js, order) in [("", "X"), (append, "XY"), (prepend, "WXY")] {
        for page in [&mut p, &mut control] {
            eval(page, js);
        }
        for c in order.to_lowercase().chars() {
            cells.entry(c).or_insert_with(|| id(&p, &c.to_string()));
        }
        let expected = literal(order);
        for _ in 0..2 {
            re_render(&mut p);
            re_render(&mut control);
            assert_eq!(text(&control), expected);
            if glyphs(&p) != glyphs(&control) {
                differences.push(format!("{order} glyph order or placement"));
            }
            let tree = build_tree_update(&p.dom, p.document, None);
            for c in order.to_lowercase().chars() {
                let name = c.to_string();
                let cell = cells[&c];
                if p.dom.get_parent(cell) != Some(id(&p, "t")) {
                    differences.push(format!("{order} parent of {name}"));
                }
                if p.dom.find_by_id(p.document, &name) != Some(cell) {
                    differences.push(format!("{order} lost #{name} from document"));
                }
                let role = tree
                    .nodes
                    .iter()
                    .find(|(key, _)| *key == entity_to_node_id(cell))
                    .map(|(_, node)| node.role());
                if role != Some(ax(&control, &name).role()) {
                    differences.push(format!("{order} role of {name}"));
                }
                let r = rect(&control, &name);
                let x = r.origin.x + r.size.width / 2.;
                let y = r.origin.y + r.size.height / 2.;
                let target = id(&control, &name);
                assert_eq!(hit(&mut control, x, y), Some(target));
                if hit(&mut p, x, y) != Some(cell) {
                    differences.push(format!("{order} hit on {name}"));
                }
            }
        }
    }
    assert!(differences.is_empty(), "{differences:?}");
}

// C-slot: slot signals and parentage now, box location at BX-4.
#[test]
#[ignore = "#11-render-constructs-in-dom-tree C-slot: passes once BX-4 lands"]
fn c_slot() {
    let mut p = rows::slotted();
    eval(
        &mut p,
        "globalThis.block=document.createElement('div');root.appendChild(block);block.appendChild(slot)",
    );
    p.animation_microtask_checkpoint();
    eval(&mut p, "signals=0");
    assert_eq!(read(&mut p, rows::ASSIGNED), "1/true/true/0");
    twice(&mut p, |p| {
        p.animation_microtask_checkpoint();
        assert_eq!(read(p, rows::ASSIGNED), "1/true/true/0");
    });
}

#[test]
#[ignore = "#11-render-constructs-in-dom-tree C-range: passes once BX-4 lands"]
fn c_range() {
    let (a, b) = rows::range("T", false);
    assert_eq!(b, a);
}

#[test]
#[ignore = "#11-render-constructs-in-dom-tree C-range: passes once BX-4 lands"]
fn c_range_title() {
    let mut p = fixture("<div></div>", "head{display:table}title{display:table-row}");
    let (a,b)=rows::boundaries(&mut p,
        "globalThis.t=document.createElement('title');globalThis.n=document.createTextNode('Page');globalThis.r=document.createRange();document.head.appendChild(t);t.appendChild(n);r.setStart(n,1);r.setEnd(n,3)",
        "[r.startContainer===n,r.startOffset,r.endContainer===n,r.endOffset].join('/')",
        "document.body.appendChild(n)","false/0/false/0");
    assert_eq!(a, "true/1/true/3");
    assert_eq!(b, a);
}

#[test]
#[ignore = "#11-render-constructs-in-dom-tree C-ce: passes once BX-4 lands"]
fn c_ce() {
    assert_eq!(rows::reactions(Bound, false), "");
}

#[test]
#[ignore = "#11-render-constructs-in-dom-tree C-focus: passes once BX-4 lands"]
fn c_focus() {
    let mut p = xy(false);
    eval(
        &mut p,
        "globalThis.input=document.createElement('input');byId('x').appendChild(input)",
    );
    re_render(&mut p);
    eval(
        &mut p,
        "input.focus();var y=document.createElement('div');y.id='y';row.appendChild(y)",
    );
    assert_eq!(read(&mut p, "document.activeElement===input"), "true");
    twice(&mut p, |p| {
        assert_eq!(read(p, "document.activeElement===input"), "true");
    });
}

#[test]
#[ignore = "#11-render-constructs-in-dom-tree C-iter: passes once BX-4 lands"]
fn c_iter() {
    let (a, b) = rows::iterator(false);
    assert_eq!(a, b);
}

#[test]
#[ignore = "#11-render-constructs-in-dom-tree C-reach-script: passes once BX-4 lands"]
fn c_reach_script() {
    let mut p = xy(false);
    let expr="[byId('x').parentNode===row,document.getElementsByTagName('tr').length,document.querySelectorAll('tr').length].join('/')";
    assert_eq!(read(&mut p, expr), "true/0/0");
    twice(&mut p, |p| assert_eq!(read(p, expr), "true/0/0"));
}

#[test]
#[ignore = "#11-render-constructs-in-dom-tree C-hit: passes once BX-4 lands"]
fn c_hit() {
    let mut p = hit_fixture("T");
    assert_eq!(hit(&mut p, 4., 10.), Some(id(&p, "row")));
    twice(&mut p, |p| assert_eq!(hit(p, 4., 10.), Some(id(p, "row"))));
}

#[test]
fn c_root() {
    let abs = "<div id='abs'>x</div>";
    let anon = root_position(
        &format!("<div id='cell'>{abs}</div>"),
        "body{margin:40px}#cell{display:table-cell}",
    );
    let explicit = root_position(
        &format!("<div id='table'><div id='row'><div id='cell'>{abs}</div></div></div>"),
        "body{margin:40px}#table{display:table}#row{display:table-row}#cell{display:table-cell}",
    );
    assert_eq!(anon, explicit);
}

#[test]
#[ignore = "#11-render-constructs-in-dom-tree C-tbl-walk: passes once BX-4 lands"]
fn c_tbl_walk() {
    let mut p = fixture("<table id='t' cellpadding='12'></table>", "");
    eval(&mut p,"globalThis.td=document.createElement('td');td.id='cell';td.textContent='x';byId('t').appendChild(td)");
    let cell = id(&p, "cell");
    let hints = |p: &PipelineResult| elidex_dom_compat::get_presentational_hints(cell, &p.dom);
    let before = hints(&p);
    assert!(!before.is_empty());
    twice(&mut p, |p| {
        assert_eq!(p.dom.get_parent(cell), Some(id(p, "t")));
        assert_eq!(hints(p), before);
    });
}

#[test]
#[ignore = "#11-render-constructs-in-dom-tree C-a11y-anon: passes once BX-4 lands"]
fn c_a11y_anon() {
    for contents in [false, true] {
        let (mut p, parent, child) = if contents {
            (
                fixture(
                    "<div id='a'>A<div id='wrap'><div id='c'>C</div></div>B</div>",
                    "#wrap{display:contents}#c{display:table-cell}",
                ),
                "wrap",
                "c",
            )
        } else {
            (xy(false), "t", "x")
        };
        let before = build_tree_update(&p.dom, p.document, None).nodes.len();
        let check = |p: &mut PipelineResult| {
            let tree = build_tree_update(&p.dom, p.document, None);
            assert_eq!(tree.nodes.len(), before);
            assert!(ax(p, parent)
                .children()
                .contains(&entity_to_node_id(id(p, child))));
            for e in p
                .dom
                .world()
                .query::<(Entity, &AnonymousTableMarker)>()
                .iter()
                .map(|(e, _)| e)
            {
                assert!(!tree.nodes.iter().any(|(k, _)| *k == entity_to_node_id(e)));
            }
        };
        check(&mut p);
        twice(&mut p, check);
    }
}

// C-probe: the two intrinsic width requests go through layout. BX-4 adds
// the relation-write counter and equality to a fresh box derivation.
#[test]
#[ignore = "#11-render-constructs-in-dom-tree C-probe: passes once BX-4 lands"]
fn c_probe() {
    for width in ["min-content", "max-content"] {
        let mut p = fixture(
            TABLE_HTML,
            &format!("{TABLE_CSS} #table,#block{{width:{width}}}"),
        );
        bound_pass(&mut p, true, false);
        let before = p.dom.inclusive_descendants_version(p.document);
        let entries = bound_pass(&mut p, false, true);
        assert_eq!(
            (
                entries.total(),
                p.dom.inclusive_descendants_version(p.document)
            ),
            (0, before)
        );
    }
}

// C-idem: full IDs, including generations, count creations that survive
// each pass. BX-4 adds box-order and anchor assertions.
#[test]
fn c_idem() {
    let mut p = table();
    pass(&mut p, Bound);
    let warmed = entities(&p);
    for styles in 0..=2 {
        for _ in 0..styles {
            bound_pass(&mut p, true, false);
            assert_eq!(entities(&p), warmed);
        }
        for _ in 0..2 {
            bound_pass(&mut p, false, true);
            assert_eq!(entities(&p), warmed);
        }
    }
}
