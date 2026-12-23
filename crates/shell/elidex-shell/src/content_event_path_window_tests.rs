//! DOM §4.5 and §2.9 through the shell's bound dispatch path.
use super::test_support::{
    base, build_main_document, build_test_content_state_with_url, iframe_entity, in_process_entry,
    probe_body_attr,
};
use elidex_script_session::DispatchEvent;

#[test]
fn shell_click_reaches_the_window() {
    let (mut pipeline, _network) = build_main_document(
        "<body><button id=t>click</button><script>
        window.addEventListener('click', e=>{
            const p=e.composedPath();
            document.body.setAttribute('data-w', [e.currentTarget===window,p[0]===e.target,p[p.length-1]===window].join(','));
        });
        </script></body>",
    );
    let target = pipeline.dom.find_by_id(pipeline.document, "t").unwrap();
    pipeline.dispatch_event(&mut DispatchEvent::new("click", target));
    assert_eq!(
        probe_body_attr(&pipeline, "data-w").as_deref(),
        Some("true,true,true")
    );
}

#[test]
fn lifecycle_load_has_a_single_window_item() {
    let (p, _network) = build_main_document(
        "<body><script>
        window.addEventListener('load', e=>document.body.setAttribute('data-path', e.composedPath().length));
        </script></body>",
    );
    assert_eq!(probe_body_attr(&p, "data-path").as_deref(), Some("1"));
}

#[test]
fn lifecycle_document_ready_reaches_the_window() {
    let (p, _network) = build_main_document(
        "<body><script>
        window.addEventListener('DOMContentLoaded', e=>document.body.setAttribute('data-ready', e.target===document));
        </script></body>",
    );
    assert_eq!(probe_body_attr(&p, "data-ready").as_deref(), Some("true"));
}

#[test]
fn visibility_change_bubbles_from_the_document_to_its_window() {
    let (mut state, _browser) = build_test_content_state_with_url("<body></body>", base());
    assert!(state
        .pipeline
        .eval_script(
            "window.addEventListener('visibilitychange', e=>document.body.setAttribute('data-vis',
          [e.target===document,e.currentTarget===window,e.eventPhase].join(',')))"
        )
        .outcome
        .is_ok());
    super::message_dispatch::handle_message_public(
        crate::ipc::BrowserToContent::VisibilityChanged { visible: false },
        &mut state,
    );
    assert_eq!(
        probe_body_attr(&state.pipeline, "data-vis").as_deref(),
        Some("true,true,3")
    );
}

#[test]
fn child_click_only_reaches_the_child_window() {
    let (mut state, _browser) =
        build_test_content_state_with_url("<body><iframe></iframe></body>", base());
    assert!(state.pipeline.eval_script(
        "window.addEventListener('click',()=>document.body.setAttribute('data-parent','hit'),true)"
    ).outcome.is_ok());
    let frame = iframe_entity(&state);
    state.pipeline.dom.set_attribute(frame,"srcdoc",
        "<body><script>
            window.addEventListener('click', e=>document.body.setAttribute('data-child',e.currentTarget===window));
            document.body.dispatchEvent(new Event('click',{bubbles:true,composed:true}));
        </script></body>");
    assert!(super::iframe::rescan_iframes_by_diff(&mut state));
    assert_eq!(
        probe_body_attr(&in_process_entry(&state).pipeline, "data-child").as_deref(),
        Some("true")
    );
    assert_eq!(probe_body_attr(&state.pipeline, "data-parent"), None);
}
