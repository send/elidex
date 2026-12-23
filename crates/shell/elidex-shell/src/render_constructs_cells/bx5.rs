use super::*;

#[test]
fn c_mo_records() {
    for f in ["T", "G"] {
        assert_eq!(rows::observer(Bound, f, false).0, 0);
    }
}

#[test]
#[ignore = "#11-render-constructs-in-dom-tree C-mo: passes once BX-5 lands"]
fn c_mo_entries() {
    for f in ["T", "G"] {
        assert_eq!(rows::observer(Bound, f, false).1, 0);
    }
}

#[test]
#[ignore = "#11-render-constructs-in-dom-tree C-version: passes once BX-5 lands"]
fn c_version() {
    let mut p = generated("");
    re_render(&mut p);
    for _ in 0..2 {
        let before = p.dom.inclusive_descendants_version(p.document);
        crate::render_constructs_effects::bracket(&mut p,true,true,
            "globalThis.live=document.getElementsByTagName('p');if(live.length!==1)throw Error('setup')",
            "if(live.length!==1||live[0]!==byId('p'))throw Error('changed collection')");
        assert_eq!(p.dom.inclusive_descendants_version(p.document), before);
    }
    for (a, b, equal) in crate::content::render_constructs_content::ticks(false) {
        assert!(equal);
        assert_eq!(a, b);
    }
}

#[test]
#[ignore = "#11-render-constructs-in-dom-tree C-roots: passes once BX-5 lands"]
fn c_roots() {
    for f in ["T", "G"] {
        let mut p = case(f);
        let count = nodes(&p);
        let roots = p.dom.root_entities();
        let baseline = entities(&p);
        let mut created = std::collections::HashSet::new();
        twice(&mut p, |p| {
            created.extend(entities(p).difference(&baseline).copied());
            assert_eq!(nodes(p), count);
            assert_eq!(p.dom.root_entities(), roots);
        });
        eval(
            &mut p,
            if f == "T" {
                "byId('block').remove();byId('table').remove()"
            } else {
                "byId('p').remove()"
            },
        );
        twice(&mut p, |p| {
            let live = entities(p);
            assert!(created.is_disjoint(&live), "render entity survived removal");
        });
    }
}
