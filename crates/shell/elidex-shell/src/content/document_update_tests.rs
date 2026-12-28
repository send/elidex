//! The updates of a page and its frames
//! (`docs/plans/2026-12-frame-display-lists.md` §9, PR 3).

use super::test_support::{
    build_test_content_state, eval, iframe_entity, in_process_entry, run_oop_and_collect_posts,
    synth_loaded,
};
use super::{iframe, ContentState};

fn frame(state: &mut ContentState) -> &mut crate::PipelineResult {
    let entity = iframe_entity(state);
    match &mut state.iframes.get_mut(entity).unwrap().handle {
        iframe::IframeHandle::InProcess(ip) => &mut ip.pipeline,
        iframe::IframeHandle::OutOfProcess(_) => panic!("expected an in-process frame"),
    }
}

fn turns(state: &mut ContentState) {
    let mut last = std::time::Instant::now();
    for _ in 0..3 {
        assert!(super::event_loop::pump_turn(state, &mut last).is_continue());
    }
}

/// T4
#[test]
fn a_resize_in_a_frame_calls_the_observer_of_the_frame() {
    let (mut state, _browser) = build_test_content_state(
        r#"<iframe srcdoc="<div id=box style='width:10px;height:10px'></div>"></iframe>"#,
        "",
    );
    turns(&mut state);
    eval(
        frame(&mut state),
        "globalThis.widths = '';
         const box = document.getElementById('box');
         new ResizeObserver(es => es.forEach(e => { widths += e.contentRect.width + ' ' }))
             .observe(box);
         setTimeout(() => {}, 0);",
    );
    turns(&mut state);
    eval(
        frame(&mut state),
        "if (widths !== '10 ') throw Error('first: ' + widths);
         box.setAttribute('style', 'width:20px;height:10px');
         setTimeout(() => {}, 0);",
    );
    turns(&mut state);
    eval(
        frame(&mut state),
        "if (widths !== '10 20 ') throw Error('second: ' + widths)",
    );
    assert!(in_process_entry(&state).pipeline.is_visible());
}

/// T23
#[test]
fn an_intersection_in_a_frame_with_its_own_thread_calls_the_observer_of_the_frame() {
    let loaded = synth_loaded(
        "<div id=root style='width:50px;height:50px'>
           <div id=box style='width:10px;height:10px'></div></div>
         <script>
           new IntersectionObserver(
             es => es.forEach(e => parent.postMessage('seen:' + e.isIntersecting, '*')),
             { root: document.getElementById('root') },
           ).observe(document.getElementById('box'));
         </script>",
        "https://other.example/",
    );
    let entry = iframe::make_out_of_process_entry(
        loaded,
        crate::PreEvalFrameState {
            origin: elidex_plugin::SecurityOrigin::opaque(),
            sandbox_flags: elidex_plugin::parse_sandboxing_directive("allow-scripts"),
            iframe_depth: 1,
            credentialless: false,
            referrer: None,
            about_base_url: None,
            top_level_creation_url: None,
            srcdoc_referrer_source: None,
        },
        crate::ipc::DeviceFacts::default(),
        std::sync::Arc::default(),
        crate::DocumentActivation::new(true),
        elidex_plugin::SecurityOrigin::opaque(),
    );
    let posts: Vec<_> = run_oop_and_collect_posts(entry)
        .into_iter()
        .map(|(data, _)| data)
        .collect();
    assert_eq!(posts.len(), 1, "{posts:?}");
    assert!(posts[0].contains("seen:true"), "{posts:?}");
}
