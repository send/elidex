use super::*;

#[test]
#[ignore = "#11-render-constructs-in-dom-tree C-hit-stale: passes once BX-1 lands"]
fn c_hit_stale_removed() {
    let (mut p, removed) = stale();
    assert_ne!(hit(&mut p, 10., 10.), Some(removed));
}

#[test]
#[ignore = "#11-render-constructs-in-dom-tree C-roots: passes once BX-1 lands"]
fn c_roots_pool() {
    let mut p = crate::render_constructs_effects::pool();
    let roots = p.dom.root_entities();
    re_render(&mut p);
    assert_eq!(p.dom.root_entities(), roots);
    eval(&mut p, crate::render_constructs_effects::CHANGE_RUNS);
    twice(&mut p, |p| {
        assert!(!p.dom.root_entities().iter().any(|&e| p
            .dom
            .world()
            .get::<&AnonymousTableMarker>(e)
            .is_ok()));
    });
}

fn removed() -> (PipelineResult, Entity, PipelineResult) {
    let mut p = fixture(
        "<div id='remove' style='height:3000px;background:red'>old</div><p>stay</p>",
        "",
    );
    re_render(&mut p);
    let e = id(&p, "remove");
    assert!(rect(&p, "remove").size.height >= 3000.);
    eval(&mut p, "byId('remove').remove()");
    re_render(&mut p);
    let mut control = fixture("<p>stay</p>", "");
    re_render(&mut control);
    (p, e, control)
}

#[test]
#[ignore = "#11-render-constructs-in-dom-tree C-roots: passes once BX-1 lands"]
fn c_roots_display() {
    let (p, e, control) = removed();
    assert!(!p.dom.root_entities().contains(&e));
    assert_eq!(glyphs(&p), glyphs(&control));
    assert_eq!(
        p.display_list.iter().count(),
        control.display_list.iter().count()
    );
}

#[test]
#[ignore = "#11-render-constructs-in-dom-tree C-roots: passes once #11-layout-box-retained-after-display-none lands"]
fn c_roots_removed_geometry() {
    use crate::content::render_constructs_content::height;
    let (p, e, control) = removed();
    let has_box = p.dom.world().get::<&LayoutBox>(e).is_ok();
    let fragments = p.dom.screen_geometry().unwrap().box_fragments(e).count();
    assert_eq!(
        (has_box, fragments, height(&p)),
        (false, 0, height(&control))
    );
}
