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
        event_handlers::handle_click(
            &mut state,
            &crate::ipc::MouseClickEvent {
                point,
                client_point: Point::new(4., 10.),
                button: 0,
                mods: crate::ipc::ModifierState::default(),
                placement_seq: 0,
            },
        );
        assert_eq!(
            read(
                &mut state.pipeline,
                "document.activeElement===document.getElementById('p')"
            ),
            "true"
        );
    } else {
        event_handlers::handle_mouse_move(&mut state, point);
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
