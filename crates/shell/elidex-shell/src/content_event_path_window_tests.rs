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
    let (mut p, _network) = build_main_document(
        "<body><script>
        window.addEventListener('load', e=>document.body.setAttribute('data-path', e.composedPath().length));
        </script></body>",
    );
    let _ = p.pump_host_turn();
    assert_eq!(probe_body_attr(&p, "data-path").as_deref(), Some("1"));
}

#[test]
fn lifecycle_document_ready_reaches_the_window() {
    let (mut p, _network) = build_main_document(
        "<body><script>
        window.addEventListener('DOMContentLoaded', e=>document.body.setAttribute('data-ready', e.target===document));
        </script></body>",
    );
    let _ = p.pump_host_turn();
    assert_eq!(probe_body_attr(&p, "data-ready").as_deref(), Some("true"));
}

/// Web IDL §3.7.7: a call without a receiver acts on the realm's global object,
/// in a page and in its frame.
#[test]
fn bare_listeners_run_when_a_page_and_its_frame_load() {
    const SCRIPT: &str = "<script>
        const log = [];
        const note = e => {
            log.push(e.type, e.currentTarget === window);
            document.body.setAttribute('data-log', log.join());
        };
        addEventListener('DOMContentLoaded', note);
        addEventListener('load', note);
        </script>";
    const LOADED: Option<&str> = Some("DOMContentLoaded,true,load,true");
    let (mut p, _network) = build_main_document(&format!("<body>{SCRIPT}</body>"));
    let _ = p.pump_host_turn();
    assert_eq!(probe_body_attr(&p, "data-log").as_deref(), LOADED);

    let (mut state, _browser) =
        build_test_content_state_with_url("<body><iframe></iframe></body>", base());
    let frame = iframe_entity(&state);
    state
        .pipeline
        .dom
        .set_attribute(frame, "srcdoc", format!("<body>{SCRIPT}</body>"));
    assert!(super::iframe::rescan_iframes_by_diff(&mut state));
    let _ = state.pipeline.pump_host_turn();
    super::iframe::run_frame_turns(&mut state);
    assert_eq!(
        probe_body_attr(&in_process_entry(&state).pipeline, "data-log").as_deref(),
        LOADED
    );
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

fn focus_transition(kind: &str, from: &str, to: &str, mutation: &str) -> String {
    let (mut p, _network) = build_main_document(&format!(
        r"<body><div id=h></div><i id=c></i><script>
        const h=document.getElementById('h'), c=document.getElementById('c');
        const root=h.attachShadow({{mode:'closed'}});
        const a=document.createElement('i'), b=document.createElement('i');
        a.id='a'; b.id='b'; root.appendChild(a); root.appendChild(b);
        const log=[];
        function save(e) {{
            log.push(e.target.id+'>'+e.relatedTarget.id);
            document.body.setAttribute('data-log',log.join(','));
        }}
        root.addEventListener('{kind}',save);
        window.addEventListener('{kind}',e=>{{save(e); {mutation}}},true);
        document.addEventListener('{kind}',save);
        </script></body>"
    ));
    let host = p.dom.find_by_id(p.document, "h").unwrap();
    let root = p.dom.get_shadow_root(host).unwrap();
    let get = |id: &str| {
        p.dom
            .find_by_id(root, id)
            .or_else(|| p.dom.find_by_id(p.document, id))
            .unwrap()
    };
    let mut event = DispatchEvent::new_composed(kind, get(from));
    event.payload = elidex_plugin::EventPayload::Focus(elidex_plugin::FocusEventInit {
        related_target: Some(get(to).to_bits().get()),
    });
    p.dispatch_event(&mut event);
    probe_body_attr(&p, "data-log").unwrap()
}

#[test]
fn internal_focus_transitions_end_at_the_shadow_root() {
    for kind in ["focusout", "focusin"] {
        assert_eq!(focus_transition(kind, "a", "b", ""), "a>b");
    }
}

#[test]
fn external_focus_transitions_adjust_both_sides() {
    for kind in ["focusout", "focusin"] {
        assert_eq!(focus_transition(kind, "c", "a", ""), "c>h,c>h");
        assert_eq!(focus_transition(kind, "a", "c", ""), "h>c,a>c,h>c");
    }
}

#[test]
fn removing_the_target_does_not_change_later_focus_listeners() {
    assert_eq!(
        focus_transition("focusout", "a", "c", "root.removeChild(a);"),
        "h>c,a>c,h>c"
    );
}

#[test]
fn moving_the_target_does_not_change_later_focus_listeners() {
    assert_eq!(
        focus_transition("focusin", "c", "a", "root.appendChild(c);"),
        "c>h,c>h"
    );
}

#[test]
fn lifecycle_load_targets_the_document() {
    let (mut p, _network) = build_main_document(
        "<body><script>
        const log=[];
        function record(name) {
            return function (e) {
                log.push([name, e.target===document, e.currentTarget===window, this===window,
                    e.eventPhase, e.composedPath().length, e.composedPath()[0]===window].join(' '));
                document.body.setAttribute('data-load', log.join(','));
            };
        }
        window.addEventListener('load', record('bubble'));
        window.addEventListener('load', record('capture'), true);
        </script></body>",
    );
    let _ = p.pump_host_turn();
    assert_eq!(
        probe_body_attr(&p, "data-load").as_deref(),
        Some("capture true true true 2 1 true,bubble true true true 2 1 true")
    );
}

#[test]
fn lifecycle_load_handler_targets_the_document() {
    let (mut p, _network) = build_main_document(
        "<body><script>
        window.onload=function (e) {
            document.body.setAttribute('data-on', [e.target===document, this===window].join(','));
        };
        </script></body>",
    );
    let _ = p.pump_host_turn();
    assert_eq!(probe_body_attr(&p, "data-on").as_deref(), Some("true,true"));
}

#[test]
fn unload_targets_the_document_and_beforeunload_the_window() {
    let (mut p, _network) = build_main_document(
        "<body><script>
        const log=[];
        function record(e) {
            const target = e.target===window ? 'window' : e.target===document ? 'document' : 'other';
            log.push([e.type, target, e.currentTarget===window].join(' '));
            document.body.setAttribute('data-unload', log.join(','));
        }
        window.addEventListener('beforeunload', record);
        window.addEventListener('unload', record);
        </script></body>",
    );
    let _ = p.fire_beforeunload();
    let _ = p.unload();
    assert_eq!(
        probe_body_attr(&p, "data-unload").as_deref(),
        Some("beforeunload window true,unload document true")
    );
}

#[test]
fn frame_load_targets_the_frame_document() {
    let (mut state, _browser) = build_test_content_state_with_url(
        "<body><script>
        window.addEventListener('load', e=>document.body.setAttribute('data-load', e.target===document));
        </script><iframe></iframe></body>",
        base(),
    );
    let frame = iframe_entity(&state);
    state.pipeline.dom.set_attribute(
        frame,
        "srcdoc",
        "<body><script>
            window.addEventListener('load', e=>document.body.setAttribute('data-load', e.target===document));
        </script></body>",
    );
    assert!(super::iframe::rescan_iframes_by_diff(&mut state));
    let _ = state.pipeline.pump_host_turn();
    super::iframe::run_frame_turns(&mut state);
    assert_eq!(
        probe_body_attr(&in_process_entry(&state).pipeline, "data-load").as_deref(),
        Some("true")
    );
    assert_eq!(
        probe_body_attr(&state.pipeline, "data-load").as_deref(),
        Some("true")
    );
}

#[test]
fn retained_load_keeps_the_document_target_and_clears_the_window_path() {
    let (mut p, _network) = build_main_document(
        "<body><script>
        window.addEventListener('load', e=>{
            globalThis.kept = e;
            document.body.setAttribute('data-during',
                [e.target===document, e.currentTarget===window, e.composedPath()[0]===window].join(','));
        });
        </script></body>",
    );
    let _ = p.pump_host_turn();
    assert_eq!(
        probe_body_attr(&p, "data-during").as_deref(),
        Some("true,true,true")
    );
    assert!(p.eval_script(
        "document.body.setAttribute('data-after',
            [kept.target===document, kept.currentTarget===null, kept.composedPath().length].join(','));"
    ).outcome.is_ok());
    assert_eq!(
        probe_body_attr(&p, "data-after").as_deref(),
        Some("true,true,0")
    );
}

#[test]
fn a_kept_load_event_dispatched_again_targets_the_window() {
    let (mut p, _network) = build_main_document(
        "<body><script>
        window.addEventListener('load', e=>{ globalThis.kept = e; });
        </script></body>",
    );
    let _ = p.pump_host_turn();
    assert!(p
        .eval_script(
            "const k = globalThis.kept;
            const first = k.target===document;
            let seen = [];
            window.addEventListener('load', e=>{
                seen = [e.target===window, e.composedPath()[0]===window];
            });
            window.dispatchEvent(k);
            document.body.setAttribute('data-kept',
                [first, seen[0], seen[1], k.target===window].join(','));"
        )
        .outcome
        .is_ok());
    assert_eq!(
        probe_body_attr(&p, "data-kept").as_deref(),
        Some("true,true,true,true")
    );
}

#[test]
fn shell_slot_path_survives_nested_dispatch_and_redispatch() {
    let (mut pipeline, _network) = build_main_document(
        "<body><div id=h><i id=x></i></div><script>
        const h=document.getElementById('h'), x=document.getElementById('x');
        const r=h.attachShadow({mode:'closed'}), s=document.createElement('slot');
        r.appendChild(s);
        const log=[];
        let kept;
        s.addEventListener('check', e=>{
            kept=e;
            const p=e.composedPath();
            log.push(p[0]===x && p[1]===s && p[2]===r && p[3]===h);
            p.length=0;
            x.dispatchEvent(new Event('nested',{bubbles:true}));
            log.push(e.composedPath()[1]===s);
            throw Error('listener');
        });
        window.addEventListener('check',e=>{
            const p=e.composedPath();
            log.push(p[0]===x && p[1]===h && p[p.length-1]===window);
        });
        </script></body>",
    );
    let target = pipeline.dom.find_by_id(pipeline.document, "x").unwrap();
    pipeline.dispatch_event(&mut DispatchEvent::new("check", target));
    let result = pipeline.eval_script(
        "log.push(kept.composedPath().length);
         x.dispatchEvent(kept);
         log.push(kept.composedPath().length);
         document.body.setAttribute('data-log',log.join(','));",
    );
    assert!(result.error.is_none(), "{:?}", result.error);
    assert_eq!(
        probe_body_attr(&pipeline, "data-log").as_deref(),
        Some("true,true,true,0,true,true,true,0")
    );
}
