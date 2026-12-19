use super::*;

#[test]
#[ignore = "#11-render-constructs-in-dom-tree C-hit-stale: passes once BX-2 lands"]
fn c_hit_stale_move() {
    let (mut p, _) = stale();
    let m = id(&p, "m");
    assert_eq!(hit(&mut p, 10., 110.), Some(m));
    assert_ne!(hit(&mut p, 10., 60.), Some(m));
}

#[test]
#[ignore = "#11-render-constructs-in-dom-tree C-hit: passes once BX-2 lands"]
fn c_hit_boundary() {
    for f in ["T", "G"] {
        let mut p = hit_fixture(f);
        for _ in 0..2 {
            let target = hit(&mut p, 4., 10.).expect("hit");
            assert!(p.dom.world().get::<&AnonymousTableMarker>(target).is_err());
            assert!(p.dom.world().get::<&PseudoElementMarker>(target).is_err());
            re_render(&mut p);
        }
    }
}

#[test]
fn c_a11y_contents() {
    let mut p = fixture(
        "<ul id='u' style='display:contents'><li id='li'>a</li></ul>",
        "",
    );
    let check = |p: &mut PipelineResult| {
        let list = ax(p, "u");
        assert_eq!(list.role(), accesskit::Role::List);
        assert!(list.children().contains(&entity_to_node_id(id(p, "li"))));
    };
    check(&mut p);
    twice(&mut p, check);
}

#[test]
fn c_a11y_section() {
    let mut p = fixture("<section id='s'><header id='h'>A</header></section>", "");
    re_render(&mut p);
    let role = ax(&p, "h").role();
    eval(&mut p, "byId('s').style.display='contents'");
    twice(&mut p, |p| {
        assert_eq!(ax(p, "h").role(), role);
        assert!(ax(p, "s")
            .children()
            .contains(&entity_to_node_id(id(p, "h"))));
    });
}

#[test]
fn c_a11y_labelledby_hidden() {
    labelled(false);
}

#[test]
fn c_empty_cell() {
    empty_cell(false);
}

#[test]
fn c_root() {
    let baseline = root_position("<div id='abs'>x</div>", "");
    assert_eq!(
        root_position("<div id='abs'>x</div>", "html{margin:40px}"),
        baseline
    );
}

#[test]
fn c_abs_gen() {
    let mut p = fixture(
        "<p><span id='real'>x</span></p>",
        "body,p{margin:0}p{position:relative}span{position:absolute;left:10px}",
    );
    twice(&mut p, |p| {
        assert_eq!(rect(p, "real").origin.x, 10.);
        assert!(!glyphs(p).is_empty());
    });
}

// C-teardown: held principal IDs. BX-3 and BX-4 add box-only orphan counts.
#[test]
fn c_teardown() {
    for subtree in [false, true] {
        let mut p = fixture(
            "<div id='origin'><span id='child'>x</span></div><aside id='new'></aside>",
            "body{margin:0}div{width:30px;height:30px}",
        );
        re_render(&mut p);
        let old = id(&p, "origin");
        let child = id(&p, "child");
        assert!(p
            .dom
            .screen_geometry()
            .unwrap()
            .principal_fragment(old)
            .is_some());
        eval(&mut p, "byId('new').appendChild(byId('origin'))");
        assert_eq!(id(&p, "origin"), old);
        assert!(if subtree {
            p.dom.despawn_subtree(old)
        } else {
            p.dom.destroy_entity(old)
        });
        assert_eq!(p.dom.contains(child), !subtree);
        let absent = |p: &mut PipelineResult| {
            assert!(p
                .dom
                .screen_geometry()
                .is_none_or(|g| g.box_fragments(old).count() == 0));
            assert!(!build_tree_update(&p.dom, p.document, None)
                .nodes
                .iter()
                .any(|(k, _)| *k == entity_to_node_id(old)));
            assert_ne!(hit(p, 4., 10.), Some(old));
        };
        absent(&mut p);
        let mut reused = false;
        for _ in 0..16 {
            eval(
                &mut p,
                "byId('new').appendChild(document.createElement('div'))",
            );
            if p.dom.get_last_child(id(&p, "new")).unwrap().id() == old.id() {
                reused = true;
                break;
            }
        }
        assert!(reused);
        twice(&mut p, absent);
    }
}
