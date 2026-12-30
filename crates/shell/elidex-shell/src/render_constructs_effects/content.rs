//! Test-only access to content-state observations and real input handlers.
use super::{event_handlers, test_support::build_test_content_state};
use crate::render_constructs_effects::{eval, fixture_css, id, read};
use elidex_plugin::Point;

pub(crate) fn ticks(measure: bool) -> [(u64, u64, bool); 2] {
    let (mut state, _browser) =
        build_test_content_state("<p id='p'></p>", &fixture_css("p::before{content:'x'}"));
    let version = |p: &crate::PipelineResult| p.dom.inclusive_descendants_version(p.document);
    let readings = std::array::from_fn(|_| {
        let before = version(&state.pipeline);
        state.page_changed();
        if measure {
            crate::render_constructs_effects::produced(&state.pipeline, "p");
        }
        let after = version(&state.pipeline);
        (before, after, Some(after) == state.pipeline.listed_version)
    });
    eval(
        &mut state.pipeline,
        "document.body.appendChild(document.createTextNode('z'))",
    );
    assert_ne!(
        Some(version(&state.pipeline)),
        state.pipeline.listed_version
    );
    readings
}

pub(crate) fn input(click: bool) {
    let (mut state, _browser) = build_test_content_state(
        "<main id='main'><p id='p' tabindex='0'></p></main>",
        &fixture_css("body,p{margin:0}p::before{content:'x';font-size:20px;line-height:24px}"),
    );
    state.page_changed();
    let point = Point::new(4., 10.);
    if click {
        click_at(&mut state, point);
        assert_eq!(
            read(
                &mut state.pipeline,
                "document.activeElement===document.getElementById('p')"
            ),
            "true"
        );
    } else {
        event_handlers::handle_mouse_move(&mut state, point);
        assert_eq!(state.hover_chain.first(), Some(&id(&state.pipeline, "p")));
        for name in ["p", "main"] {
            assert!(state.hover_chain.contains(&id(&state.pipeline, name)));
            assert_eq!(
                read(
                    &mut state.pipeline,
                    &format!("document.getElementById('{name}').matches(':hover')")
                ),
                "true"
            );
        }
    }
}

pub(crate) fn height(p: &crate::PipelineResult) -> f32 {
    elidex_layout::screen_content_extent(&p.dom).height
}

#[test]
fn inline_generated_click_recipient() {
    let (mut state, _browser) = build_test_content_state(
        "<main id='main'><p id='p'></p></main>",
        &fixture_css("body,p{margin:0}p::before{content:'x';font-size:20px;line-height:24px}"),
    );
    eval(
        &mut state.pipeline,
        r"
        var calls = [];
        for (const n of ['p', 'main']) {
            document.getElementById(n).addEventListener('click', e => {
                let closest;
                try { closest = e.target.closest('main').id; }
                catch (err) { closest = err.name; }
                calls.push([e.currentTarget.id, e.target.nodeName,
                    e.target === document.getElementById('p'), closest].join('/'));
            });
        }
    ",
    );
    state.page_changed();
    let point = Point::new(4., 10.);
    let hit = state.pipeline.hit_test(point).unwrap();
    assert!(state
        .pipeline
        .dom
        .world()
        .satisfies::<&elidex_ecs::PseudoElementMarker>(hit.box_entity));
    click_at(&mut state, point);
    assert_eq!(
        read(&mut state.pipeline, "calls.join(',')"),
        "p/P/true/main,main/P/true/main"
    );
}

fn click_at(state: &mut super::ContentState, point: Point) {
    event_handlers::handle_click(
        state,
        &crate::ipc::MouseClickEvent {
            point,
            client_point: point.to_f64(),
            button: 0,
            mods: crate::ipc::ModifierState::default(),
            placement_seq: 0,
        },
    );
}

#[test]
fn a_click_in_nested_anonymous_table_boxes_reaches_the_table() {
    check_table_click(false);
}

#[test]
fn a_click_in_an_anonymous_cell_under_a_shadow_root_reaches_the_host() {
    check_table_click(true);
}

fn check_table_click(shadow: bool) {
    let html = if shadow {
        "<div id='table'></div>"
    } else {
        "<div id='table'><div style='margin-left:20px;width:40px;height:30px'>x</div></div>"
    };
    let (mut state, _browser) = build_test_content_state(
        html,
        &fixture_css("body{margin:0}#table{display:table;border-spacing:0}"),
    );
    if shadow {
        eval(
            &mut state.pipeline,
            r#"document.getElementById('table').attachShadow({mode:'open'}).innerHTML = "<div style='margin-left:20px;width:40px;height:30px'>x</div>""#,
        );
    }
    eval(&mut state.pipeline, "var clicks=[]; document.getElementById('table').addEventListener('click', e => clicks.push(e.target === e.currentTarget && e.target.closest('#table') === e.currentTarget))");
    state.page_changed();
    let point = Point::new(4., 10.);
    let hit = state.pipeline.hit_test(point).unwrap();
    let dom = &state.pipeline.dom;
    let cell = hit.box_entity;
    let row = dom.get_parent(cell).unwrap();
    for node in [cell, row] {
        assert!(dom
            .world()
            .satisfies::<&elidex_ecs::AnonymousTableMarker>(node));
    }
    let table = id(&state.pipeline, "table");
    let parent = if shadow {
        dom.get_shadow_root(table).unwrap()
    } else {
        table
    };
    assert_eq!(dom.get_parent(row), Some(parent));
    // Check before dispatch, which can independently retarget at a shadow root.
    assert_eq!(hit.target.entity(), table);
    event_handlers::handle_mouse_move(&mut state, point);
    assert_eq!(state.hover_chain.first(), Some(&table));
    assert_eq!(
        read(
            &mut state.pipeline,
            "document.getElementById('table').matches(':hover')"
        ),
        "true"
    );
    click_at(&mut state, point);
    assert_eq!(read(&mut state.pipeline, "clicks.join(',')"), "true");
}

const MIXED_TABLE: &str = "<div id='table'><span id='origin'></span><div>tail</div></div>";
const MIXED_STYLE: &str = "body{margin:0}#table{border-spacing:0}#origin{display:contents}#origin::before{content:'x';display:block;width:24px;height:24px}";

// Trigger the mixed run once, before an existing anonymous row can split it.
fn make_table(state: &mut super::ContentState) {
    eval(
        &mut state.pipeline,
        "document.getElementById('table').style.display = 'table'",
    );
    state.page_changed();
}

fn generated_point(p: &crate::PipelineResult) -> Point {
    let mut boxes = p
        .dom
        .world()
        .query::<(&elidex_ecs::PseudoElementMarker, &elidex_plugin::LayoutBox)>();
    let mut iter = boxes.iter();
    let (_, layout) = iter.next().expect("generated box in the table");
    assert!(iter.next().is_none());
    let rect = layout.content;
    Point::new(
        rect.origin.x + rect.size.width * 0.5,
        rect.origin.y + rect.size.height * 0.5,
    )
}

#[test]
fn table_fixup_preserves_the_origin_of_generated_content_for_input() {
    for click in [true, false] {
        let (mut state, _browser) =
            build_test_content_state(MIXED_TABLE, &fixture_css(MIXED_STYLE));
        eval(&mut state.pipeline, "var clicks=[]; document.getElementById('origin').addEventListener('click', e => clicks.push(e.target === e.currentTarget && e.target.closest('#table') === document.getElementById('table')))");
        make_table(&mut state);
        let point = generated_point(&state.pipeline);
        let hit = state.pipeline.hit_test(point).unwrap();
        let origin = id(&state.pipeline, "origin");
        let dom = &state.pipeline.dom;
        assert_eq!(dom.pseudo_origin(hit.box_entity), Some(origin));
        let cell = dom.get_parent(hit.box_entity).unwrap();
        let row = dom.get_parent(cell).unwrap();
        assert_eq!(dom.get_parent(row), Some(id(&state.pipeline, "table")));
        assert!(dom
            .world()
            .satisfies::<&elidex_ecs::AnonymousTableMarker>(cell));
        assert_eq!(hit.target.entity(), origin);
        if click {
            click_at(&mut state, point);
            assert_eq!(read(&mut state.pipeline, "clicks.join(',')"), "true");
        } else {
            event_handlers::handle_mouse_move(&mut state, point);
            assert_eq!(state.hover_chain.first(), Some(&origin));
            assert_eq!(
                read(
                    &mut state.pipeline,
                    "document.getElementById('origin').matches(':hover')"
                ),
                "true"
            );
        }
    }
}

#[test]
fn a_reparented_pseudo_box_cannot_target_an_origin_in_another_document() {
    let (mut state, _browser) = build_test_content_state(MIXED_TABLE, &fixture_css(MIXED_STYLE));
    eval(
        &mut state.pipeline,
        "window.kept = new DOMParser().parseFromString('', 'text/html');",
    );
    make_table(&mut state);
    let point = generated_point(&state.pipeline);
    let origin = id(&state.pipeline, "origin");
    let hit = state.pipeline.hit_test(point).unwrap();
    assert_eq!(hit.target.entity(), origin);
    assert_eq!(
        state.pipeline.dom.pseudo_origin(hit.box_entity),
        Some(origin)
    );
    let dom = &state.pipeline.dom;
    let cell = dom.get_parent(hit.box_entity).unwrap();
    let row = dom.get_parent(cell).unwrap();
    assert_eq!(dom.get_parent(row), Some(id(&state.pipeline, "table")));
    assert!(dom
        .world()
        .satisfies::<&elidex_ecs::AnonymousTableMarker>(cell));
    assert_eq!(
        dom.find_tree_root_composed(hit.box_entity),
        state.pipeline.document
    );
    eval(
        &mut state.pipeline,
        "kept.body.appendChild(document.getElementById('origin'));",
    );
    let dom = &state.pipeline.dom;
    assert!(dom.is_connected(origin));
    assert_ne!(dom.find_tree_root_composed(origin), state.pipeline.document);
    assert_eq!(
        dom.find_tree_root_composed(hit.box_entity),
        state.pipeline.document
    );
    assert!(state.pipeline.hit_test(point).is_none());
}
