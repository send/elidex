//! HTML §6.2 visibility initialization, live updates, and history/iframe lifetimes.

use super::frame_clock::test_clock::TestClock;
use super::iframe;
use super::navigation::{handle_navigate, HistoryCursorOp};
use super::test_support::{
    base, build_test_content_state_with_url, iframe_entity, in_process_entry, probe_attr,
    serve_page, take_updates,
};
use super::{ContentState, FRAME_INTERVAL};
use crate::ipc::BrowserToContent;
use elidex_script_session::HostDriver;
use std::time::{Duration, Instant};

fn visibility(state: &mut ContentState, visible: bool) {
    super::message_dispatch::handle_message_public(
        BrowserToContent::VisibilityChanged { visible },
        state,
    );
}

#[test]
fn child_url_first_script_uses_system_visibility_independently_of_css_and_parent_delivery() {
    let url = base().join("child").unwrap();
    for (visible, display) in [(true, "none"), (false, "block")] {
        let (mut state, _browser) = build_test_content_state_with_url("<div></div>", base());
        state.system_visible = visible;
        serve_page(&mut state, &url, FIRST);
        eval(&mut state.pipeline, &format!("let f=document.createElement('iframe'); f.style.display='{display}'; f.src='/child'; document.body.appendChild(f)"));
        assert!(iframe::rescan_iframes_by_diff(&mut state));
        let child = &in_process_entry(&state).pipeline;
        assert_eq!(
            probe_attr(child, "x", "first").as_deref(),
            Some(if visible {
                "visible/false"
            } else {
                "hidden/true"
            })
        );
        assert_eq!(probe_attr(child, "x", "event"), None);
        assert_eq!(
            child.runtime.origin().serialize(),
            base().origin().ascii_serialization()
        );
    }
}

#[test]
fn failed_child_load_activates_hidden_fallback() {
    let (mut state, _browser) = build_test_content_state_with_url("<div></div>", base());
    state.system_visible = false;
    eval(
        &mut state.pipeline,
        "let f=document.createElement('iframe'); f.src='/missing'; document.body.appendChild(f)",
    );
    assert!(iframe::rescan_iframes_by_diff(&mut state));
    let child = &in_process_entry(&state).pipeline;
    assert!(!child.is_visible());
}

const OOP_ANIMATION: &str = r#"<style>@keyframes k { to {opacity:0} } div {animation:k 20s linear infinite}</style><div id="x"></div><script>
parent.postMessage(document.visibilityState+"/"+document.hidden, "*");
document.addEventListener("visibilitychange", () => parent.postMessage("changed","*"));
document.getElementById("x").addEventListener("animationstart", () => parent.postMessage("start:"+document.visibilityState,"*"));
</script>"#;

#[test]
fn production_oop_child_advances_two_frames_after_synthetic_parent_grants() {
    use iframe::{BrowserToIframe, IframeHandle, IframeToBrowser};
    let url = url::Url::parse("https://child.example/page").unwrap();
    let (mut state, _browser) = build_test_content_state_with_url("<div></div>", base());
    visibility(&mut state, false);
    serve_page(&mut state, &url, OOP_ANIMATION);
    eval(&mut state.pipeline, "var f=document.createElement('iframe'); f.src='https://child.example/page'; document.body.appendChild(f)");
    assert!(iframe::rescan_iframes_by_diff(&mut state));
    let frame = iframe_entity(&state);
    let receive = |state: &ContentState| {
        let IframeHandle::OutOfProcess(oop) = &state.iframes.get(frame).unwrap().handle else {
            panic!("expected cross-origin child");
        };
        oop.channel
            .recv_timeout(std::time::Duration::from_secs(5))
            .unwrap()
    };
    let collect = |state: &ContentState| {
        state
            .iframes
            .inbox
            .take()
            .into_iter()
            .map(|(_, msg)| {
                assert_eq!(msg.origin.serialize(), url.origin().ascii_serialization());
                msg.data
            })
            .collect::<Vec<_>>()
    };
    let mut frames = 0;
    while frames < 2 {
        match receive(&state) {
            IframeToBrowser::Picture(_) => frames += 1,
            IframeToBrowser::DocumentLoaded(_) | IframeToBrowser::WantsAnimationFrame(_) => {}
            IframeToBrowser::RequestFrame(_) => panic!("hidden child requested a frame"),
        }
    }
    assert_eq!(collect(&state), ["hidden/true"]);
    visibility(&mut state, true);
    let mut admitted = 0;
    let deadline = Instant::now() + std::time::Duration::from_secs(5);
    while admitted < 3 {
        assert!(
            Instant::now() < deadline,
            "child stopped requesting frames after {admitted} grants"
        );
        match receive(&state) {
            IframeToBrowser::RequestFrame(generation) => {
                let IframeHandle::OutOfProcess(oop) = &state.iframes.get(frame).unwrap().handle
                else {
                    unreachable!()
                };
                assert_eq!(generation, oop.generation);
                oop.channel
                    .send(BrowserToIframe::FrameAdmission {
                        generation,
                        admitted: true,
                    })
                    .unwrap();
                admitted += 1;
            }
            IframeToBrowser::Picture(_)
            | IframeToBrowser::DocumentLoaded(_)
            | IframeToBrowser::WantsAnimationFrame(_) => {}
        }
    }
    assert_eq!(collect(&state), ["start:visible"]);
    state.iframes.destroy_all(&mut state.pipeline.dom);
}

fn eval(p: &mut crate::PipelineResult, js: &str) {
    let result = p.eval_script(js);
    assert!(result.outcome.is_ok(), "{js}: {:?}", result.error);
}

#[test]
fn frame_admission_requires_current_connection_and_generation() {
    use iframe::{BrowserToIframe, IframeHandle, IframeToBrowser};
    let (mut state, _browser) = build_test_content_state_with_url("<iframe></iframe>", base());
    let entity = iframe_entity(&state);
    let mut entry = state
        .iframes
        .remove(entity, &mut state.pipeline.dom)
        .unwrap();
    let generation = crate::DocumentGeneration::fresh();
    let (parent, child) = crate::ipc::channel_pair();
    entry.handle = IframeHandle::OutOfProcess(iframe::OutOfProcessIframe {
        generation,
        needs_animation_frame: false,
        frame_requested: None,
        admitted: false,
        sent_viewport: elidex_plugin::Size::ZERO,
        channel: parent,
        thread: None,
    });
    state
        .iframes
        .insert(entity, entry, state.system_visible, &mut state.pipeline);
    assert!(matches!(
        child.try_recv(),
        Ok(BrowserToIframe::Activate { visible: true, .. })
    ));
    let admit = |state: &mut ContentState, generation| {
        child
            .send(IframeToBrowser::RequestFrame(generation))
            .unwrap();
        state
            .iframes
            .drain_frames(&state.pipeline.dom, state.system_visible);
        match child.try_recv().unwrap() {
            BrowserToIframe::FrameAdmission {
                generation: addressed,
                admitted,
            } => {
                assert_eq!(addressed, generation);
                admitted
            }
            reply => panic!("unexpected frame reply {reply:?}"),
        }
    };
    assert!(admit(&mut state, generation));
    assert!(!admit(&mut state, crate::DocumentGeneration::fresh()));
    let parent = state.pipeline.dom.get_parent(entity).unwrap();
    assert!(state.pipeline.dom.remove_child(parent, entity));
    assert!(state.pipeline.dom.append_child(parent, entity));
    assert!(!admit(&mut state, generation));
}

#[test]
fn pump_advances_deadline_for_successive_oop_only_frames() {
    use iframe::{BrowserToIframe, IframeHandle, IframeToBrowser};
    let (mut state, _browser) = build_test_content_state_with_url("<iframe></iframe>", base());
    let entity = iframe_entity(&state);
    let mut entry = state
        .iframes
        .remove(entity, &mut state.pipeline.dom)
        .unwrap();
    let generation = crate::DocumentGeneration::fresh();
    let (parent, child) = crate::ipc::channel_pair();
    entry.handle = IframeHandle::OutOfProcess(iframe::OutOfProcessIframe {
        generation,
        needs_animation_frame: true,
        frame_requested: None,
        admitted: false,
        sent_viewport: elidex_plugin::Size::ZERO,
        channel: parent,
        thread: None,
    });
    state
        .iframes
        .insert(entity, entry, true, &mut state.pipeline);
    assert!(matches!(
        child.try_recv(),
        Ok(BrowserToIframe::Activate { .. })
    ));
    state.page_changed();
    let clock = TestClock::start();
    for _ in 0..2 {
        clock.advance(FRAME_INTERVAL * 3);
        child
            .send(IframeToBrowser::RequestFrame(generation))
            .unwrap();
        assert!(super::event_loop::pump_turn(&mut state).is_continue());
        assert!(std::iter::from_fn(|| child.try_recv().ok())
            .any(|msg| matches!(msg, BrowserToIframe::FrameAdmission { admitted: true, .. })));
        assert_eq!(
            super::event_loop::idle_wait_timeout(&mut state, Instant::now()),
            FRAME_INTERVAL
        );
    }
}

#[test]
fn lazy_url_fetches_once_on_resumption_and_reconnection_creates_a_new_blank() {
    let url = base().join("child").unwrap();
    let (mut state, _browser) = build_test_content_state_with_url("<div></div>", base());
    serve_page(&mut state, &url, FIRST);
    eval(&mut state.pipeline, "var f=document.createElement('iframe'); f.src='/child'; f.loading='lazy'; f.setAttribute('style','display:block;width:100px;height:100px'); document.body.appendChild(f)");
    assert!(iframe::rescan_iframes_by_diff(&mut state));
    let frame = iframe_entity(&state);
    let blank = in_process_entry(&state).pipeline.generation;
    assert!(state
        .pipeline
        .network_handle
        .drain_recorded_requests()
        .is_empty());
    // Layout puts the frame inside the viewport, admitting the pending navigation.
    crate::re_render(&mut state.pipeline);
    assert!(iframe::check_lazy_iframes(&mut state));
    let loaded = &in_process_entry(&state).pipeline;
    assert_ne!(loaded.generation, blank);
    assert_eq!(
        probe_attr(loaded, "x", "first").as_deref(),
        Some("visible/false")
    );
    let old_document = loaded.generation;
    assert_eq!(
        state
            .pipeline
            .network_handle
            .drain_recorded_requests()
            .len(),
        1
    );
    assert!(!iframe::check_lazy_iframes(&mut state));
    state.system_visible = false;
    let parent = state.pipeline.dom.get_parent(frame).unwrap();
    assert!(state.pipeline.dom.remove_child(parent, frame));
    assert!(state.pipeline.dom.append_child(parent, frame));
    assert!(iframe::rescan_iframes_by_diff(&mut state));
    let next_blank = &in_process_entry(&state).pipeline;
    assert_ne!(next_blank.generation, old_document);
    assert!(!next_blank.is_visible());
    assert!(next_blank.dom.query_by_tag("script").is_empty());
    assert!(state
        .pipeline
        .network_handle
        .drain_recorded_requests()
        .is_empty());
}

#[test]
fn oop_activation_orders_first_eval_before_later_addressed_visibility() {
    use iframe::{BrowserToIframe, IframeHandle};
    let child_url = "https://child.example/page";
    let loaded = super::test_support::synth_loaded(
        r#"<script>
    parent.postMessage("first:"+document.visibilityState+"/"+document.hidden,"*");
    document.addEventListener("visibilitychange",()=>parent.postMessage("event","*"));
    window.addEventListener("message",()=>parent.postMessage("now:"+document.visibilityState+"/"+document.hidden,"*"));
    </script>"#,
        child_url,
    );
    let frame_state = crate::PreEvalFrameState {
        origin: elidex_plugin::SecurityOrigin::from_url(&url::Url::parse(child_url).unwrap()),
        sandbox_flags: elidex_plugin::SandboxingFlagSet::unsandboxed(),
        iframe_depth: 1,
        credentialless: false,
        referrer: None,
        about_base_url: None,
        csp_list: None,
        top_level_creation_url: None,
        srcdoc_referrer_source: None,
    };
    let entry = iframe::make_out_of_process_entry(
        loaded,
        frame_state,
        crate::ipc::DeviceFacts::default(),
        std::sync::Arc::default(),
        elidex_plugin::SecurityOrigin::from_url(&base()),
    );
    let (mut state, _browser) = build_test_content_state_with_url("<iframe></iframe>", base());
    let entity = iframe_entity(&state);
    let mut entry = entry;
    entry.navigable = state.pipeline.dom.iframe_navigable(entity);
    visibility(&mut state, false);
    state
        .iframes
        .insert(entity, entry, state.system_visible, &mut state.pipeline);
    visibility(&mut state, true);
    let IframeHandle::OutOfProcess(oop) = &state.iframes.get(entity).unwrap().handle else {
        unreachable!()
    };
    // A delayed write for another live generation on this endpoint must be ignored.
    oop.channel
        .send(BrowserToIframe::VisibilityChanged {
            generation: crate::DocumentGeneration::fresh(),
            visible: false,
        })
        .unwrap();
    oop.channel
        .send(BrowserToIframe::TestWindowMessage {
            data: "read".into(),
            origin: base().origin().ascii_serialization(),
        })
        .unwrap();
    let mut log = Vec::new();
    let deadline = Instant::now() + std::time::Duration::from_secs(5);
    while log.len() < 2 {
        let _ = oop
            .channel
            .recv_timeout(deadline.saturating_duration_since(Instant::now()))
            .unwrap();
        log.extend(
            state
                .iframes
                .inbox
                .take()
                .into_iter()
                .map(|(_, msg)| msg.data),
        );
    }
    assert_eq!(log, ["first:hidden/true", "now:visible/false"]);
    state.iframes.destroy_all(&mut state.pipeline.dom);
}

const FIRST: &str = r#"<div id="x"></div><script>
let x = document.getElementById("x");
x.setAttribute("first", document.visibilityState + "/" + document.hidden);
document.addEventListener("visibilitychange", () => x.setAttribute("event","seen"));
window.addEventListener("pageshow", e => x.setAttribute("shows",
    (x.getAttribute("shows") || "") + document.visibilityState + "/" + e.persisted));
</script>"#;

#[test]
fn registered_lazy_blank_and_replacement_observe_the_traversable_input() {
    let (mut state, _browser) =
        build_test_content_state_with_url("<div id='parent'></div>", base());
    // Hold the parent's delivered document visible while its owner is hidden.
    state.system_visible = false;
    eval(
        &mut state.pipeline,
        "var f=document.createElement('iframe'); f.loading='lazy'; f.setAttribute('style','display:block;width:100px;height:100px'); document.body.appendChild(f);",
    );
    let frame = iframe_entity(&state);
    state.pipeline.dom.set_attribute(frame, "srcdoc", FIRST);
    assert!(iframe::rescan_iframes_by_diff(&mut state));
    assert!(state.pipeline.is_visible());
    let blank = &in_process_entry(&state).pipeline;
    let blank_generation = blank.generation;
    assert!(!blank.is_visible());
    assert_eq!(
        blank.runtime.origin().serialize(),
        base().origin().ascii_serialization()
    );
    assert!(blank.dom.query_by_tag("script").is_empty());
    assert!(state.iframes.lazy_pending_iter().any(|e| *e == frame));
    state.pipeline.dom.set_attribute(frame, "loading", "eager");
    assert!(iframe::rescan_iframes_by_diff(&mut state));
    let child = &in_process_entry(&state).pipeline;
    assert_ne!(child.generation, blank_generation);
    assert_eq!(
        probe_attr(child, "x", "first").as_deref(),
        Some("hidden/true")
    );
    assert_eq!(probe_attr(child, "x", "event"), None);
    assert!(!state.iframes.has_lazy_pending());
    assert!(!iframe::rescan_iframes_by_diff(&mut state));
    visibility(&mut state, true);
    assert!(in_process_entry(&state).pipeline.is_visible());
}

#[test]
fn reconnecting_same_container_revokes_registration_before_rescan() {
    let (mut state, _browser) = build_test_content_state_with_url(
        "<div id='wrap'><iframe srcdoc='<p>x</p>'></iframe></div>",
        base(),
    );
    let frame = iframe_entity(&state);
    let old_connection = state.pipeline.dom.iframe_navigable(frame).unwrap();
    let old_document = in_process_entry(&state).pipeline.generation;
    let parent = state.pipeline.dom.query_by_tag("div")[0];
    let body = state.pipeline.dom.get_parent(parent).unwrap();
    assert!(state.pipeline.dom.remove_child(body, parent));
    assert_eq!(state.pipeline.dom.iframe_navigable(frame), None);
    assert!(state.pipeline.dom.append_child(body, parent));
    let new_connection = state.pipeline.dom.iframe_navigable(frame).unwrap();
    assert_ne!(old_connection, new_connection);
    state.system_visible = false;
    assert!(iframe::rescan_iframes_by_diff(&mut state));
    let child = &in_process_entry(&state).pipeline;
    assert_ne!(child.generation, old_document);
    assert!(!child.is_visible());
}

#[test]
fn fresh_fragment_and_back_preserve_generation_and_only_back_reinitializes_visibility() {
    let url = base();
    let (mut state, _browser) = build_test_content_state_with_url(FIRST, url.clone());
    let _ = state.pipeline.pump_host_turn();
    state.nav_controller.push(url.clone());
    let generation = state.pipeline.generation;
    state.system_visible = false;
    let fragment = url.join("#next").unwrap();
    assert!(handle_navigate(
        &mut state,
        &fragment,
        HistoryCursorOp::Push,
        None
    ));
    assert!(state.pipeline.is_visible());
    assert!(handle_navigate(
        &mut state,
        &url,
        HistoryCursorOp::Commit(0),
        None
    ));
    assert_eq!(state.pipeline.generation, generation);
    assert!(!state.pipeline.is_visible());
    assert_eq!(probe_attr(&state.pipeline, "x", "event"), None);
    let _ = state.pipeline.pump_host_turn();
    assert_eq!(
        probe_attr(&state.pipeline, "x", "shows").as_deref(),
        Some("visible/false")
    );
}

#[test]
fn reconnected_child_is_excluded_before_registry_rescan() {
    let (mut state, _browser) = build_test_content_state_with_url("<iframe></iframe>", base());
    let frame = iframe_entity(&state);
    state.pipeline.dom.set_attribute(frame, "srcdoc", r#"<style>@keyframes k{to{opacity:0}}div{animation:k 10s linear}</style><div id="x"></div><script>let x=document.getElementById('x'); x.addEventListener('animationstart',()=>x.setAttribute('starts','old'));</script>"#);
    assert!(iframe::rescan_iframes_by_diff(&mut state));
    let iframe::IframeHandle::InProcess(child) = &mut state.iframes.get_mut(frame).unwrap().handle
    else {
        unreachable!()
    };
    child.pipeline.after_animation_production(|pipeline| {
        eval(
            pipeline,
            "document.body.setAttribute('stale-frame','sampled')",
        );
    });
    let parent = state.pipeline.dom.get_parent(frame).unwrap();
    assert!(state.pipeline.dom.remove_child(parent, frame));
    assert!(state.pipeline.dom.append_child(parent, frame));
    let now = Instant::now();
    for n in [1, 2] {
        iframe::run_document_frames(&mut state, now + FRAME_INTERVAL * n);
    }
    let pipeline = &in_process_entry(&state).pipeline;
    let body = pipeline.dom.query_by_tag("body")[0];
    assert_eq!(pipeline.dom.get_attribute(body, "stale-frame"), None);
    assert_eq!(probe_attr(pipeline, "x", "starts"), None);
}

#[test]
fn a_reconnected_lazy_frame_does_not_resume_its_old_reservation() {
    let (mut state, _browser) = build_test_content_state_with_url("<div></div>", base());
    let url = base().join("child").unwrap();
    serve_page(&mut state, &url, FIRST);
    eval(&mut state.pipeline, "for(let n=0;n<2;n++){let f=document.createElement('iframe');f.id='f'+n;f.loading='lazy';f.src='/child';f.setAttribute('style','display:block;width:100px;height:100px');document.body.appendChild(f);}");
    iframe::rescan_iframes_by_diff(&mut state);
    crate::re_render(&mut state.pipeline);
    eval(
        &mut state.pipeline,
        "const f=document.getElementById('f1'); document.body.removeChild(f); document.body.appendChild(f);",
    );
    assert!(iframe::check_lazy_iframes(&mut state));
    assert_eq!(
        state
            .pipeline
            .network_handle
            .drain_recorded_requests()
            .len(),
        1
    );
    let second = super::test_support::entity(&state, "f1");
    assert!(iframe::rescan_iframes_by_diff(&mut state));
    assert!(state.iframes.lazy_pending_iter().any(|e| *e == second));
    assert!(state
        .pipeline
        .network_handle
        .drain_recorded_requests()
        .is_empty());
}

#[test]
fn hidden_born_srcdoc_delivers_one_animation_start_on_show() {
    let (mut state, _browser) = build_test_content_state_with_url("<div></div>", base());
    visibility(&mut state, false);
    eval(
        &mut state.pipeline,
        "var f=document.createElement('iframe'); document.body.appendChild(f);",
    );
    let frame = iframe_entity(&state);
    state.pipeline.dom.set_attribute(frame, "srcdoc", r#"<style>@keyframes k{to{opacity:0}}div{animation:k 10s linear}</style><div id="x"></div><script>let x=document.getElementById('x'); x.addEventListener('animationstart',()=>x.setAttribute('starts',(x.getAttribute('starts')||'')+document.visibilityState));</script>"#);
    assert!(iframe::rescan_iframes_by_diff(&mut state));
    let now = Instant::now();
    iframe::run_document_frames(&mut state, now);
    assert_eq!(
        probe_attr(&in_process_entry(&state).pipeline, "x", "starts"),
        None
    );
    visibility(&mut state, true);
    for n in [1, 2] {
        iframe::run_document_frames(&mut state, now + FRAME_INTERVAL * n);
    }
    assert_eq!(
        probe_attr(&in_process_entry(&state).pipeline, "x", "starts").as_deref(),
        Some("visible")
    );
}

#[test]
fn synthetic_oop_navigation_observes_replacement_visibility_before_parser_script() {
    let url = base().join("replacement").unwrap();
    let (mut state, _browser) = build_test_content_state_with_url(FIRST, base());
    serve_page(&mut state, &url, FIRST);
    let network = state.pipeline.network_handle.clone();
    let old = state.pipeline.generation;
    let activation = crate::DocumentActivation::new(false);
    let (_parent, child) = crate::ipc::channel_pair();
    iframe::thread::handle_navigate(
        &mut state.pipeline,
        &url,
        activation,
        &child,
        &super::test_support::capture_routes().0,
        &elidex_plugin::SecurityOrigin::from_url(&base()),
        |url, viewport, grant, frame, storage| {
            crate::document_activation::prepare_url_with_handle(
                url,
                viewport,
                grant,
                frame,
                network,
                std::sync::Arc::default(),
                storage,
            )
        },
    );
    assert_ne!(state.pipeline.generation, old);
    assert_eq!(
        probe_attr(&state.pipeline, "x", "first").as_deref(),
        Some("hidden/true")
    );
    assert_eq!(probe_attr(&state.pipeline, "x", "event"), None);
    assert_eq!(
        state.pipeline.runtime.origin().serialize(),
        url.origin().ascii_serialization()
    );
}

#[test]
fn reconnecting_a_lazy_cross_origin_iframe_retires_its_thread_and_installs_a_fresh_blank() {
    let (mut state, _browser) = build_test_content_state_with_url("<div></div>", base());
    let url = url::Url::parse("https://child.example/page").unwrap();
    serve_page(&mut state, &url, FIRST);
    eval(&mut state.pipeline, "var f=document.createElement('iframe'); f.src='https://child.example/page'; f.loading='lazy'; f.setAttribute('style','display:block;width:100px;height:100px'); document.body.appendChild(f)");
    assert!(iframe::rescan_iframes_by_diff(&mut state));
    let frame = iframe_entity(&state);
    let first = in_process_entry(&state).pipeline.generation;
    crate::re_render(&mut state.pipeline);
    assert!(iframe::check_lazy_iframes(&mut state));
    let iframe::IframeHandle::OutOfProcess(oop) = &state.iframes.get(frame).unwrap().handle else {
        panic!("expected cross-origin owner");
    };
    let old_generation = oop.generation;
    assert_ne!(old_generation, first);
    visibility(&mut state, false);
    let parent = state.pipeline.dom.get_parent(frame).unwrap();
    assert!(state.pipeline.dom.remove_child(parent, frame));
    assert!(state.pipeline.dom.append_child(parent, frame));
    assert!(iframe::rescan_iframes_by_diff(&mut state));
    let blank = &in_process_entry(&state).pipeline;
    assert_ne!(blank.generation, old_generation);
    assert_ne!(blank.generation, first);
    assert!(!blank.is_visible());
    assert!(state.iframes.lazy_pending_iter().any(|e| *e == frame));
}

#[test]
fn top_publication_precedes_first_script() {
    let url = base();
    let (mut state, _browser) = build_test_content_state_with_url("<p>old</p>", url.clone());
    serve_page(&mut state, &url, FIRST);
    let old = state.pipeline.generation;
    state.on_top_publication = Some(|published| {
        assert!(published.dom.find_by_id(published.document, "x").is_some());
        assert_eq!(probe_attr(published, "x", "first"), None);
    });
    assert!(handle_navigate(
        &mut state,
        &url,
        HistoryCursorOp::Keep,
        None
    ));
    assert!(state.on_top_publication.is_none());
    assert_ne!(state.pipeline.generation, old);
    assert_eq!(
        probe_attr(&state.pipeline, "x", "first").as_deref(),
        Some("visible/false")
    );
}

#[test]
fn initial_blank_url_does_not_schedule_a_lazy_navigation() {
    for src in ["about:blank?foo", "ABOUT:blank#anchor"] {
        let html = format!("<iframe loading='lazy' src='{src}'></iframe>");
        let (state, _browser) = build_test_content_state_with_url(&html, base());
        assert!(!state.iframes.has_lazy_pending());
        assert_eq!(
            in_process_entry(&state).pipeline.url,
            Some(url::Url::parse(src).unwrap())
        );
    }
}

#[test]
fn lazy_navigation_to_blank_retains_document_until_resumed() {
    let (mut state, _browser) =
        build_test_content_state_with_url("<iframe srcdoc='<div>old</div>'></iframe>", base());
    let generation = in_process_entry(&state).pipeline.generation;
    eval(&mut state.pipeline,"let f=document.querySelector('iframe');f.setAttribute('style','display:block;width:100px;height:100px;margin-top:5000px');f.loading='lazy';f.src='about:blank';f.removeAttribute('srcdoc');");
    assert!(iframe::rescan_iframes_by_diff(&mut state));
    assert_eq!(in_process_entry(&state).pipeline.generation, generation);
    assert!(state.iframes.has_lazy_pending());
    crate::re_render(&mut state.pipeline);
    assert!(!iframe::check_lazy_iframes(&mut state));
    eval(&mut state.pipeline,"document.querySelector('iframe').setAttribute('style','display:block;width:100px;height:100px')");
    crate::re_render(&mut state.pipeline);
    assert!(iframe::check_lazy_iframes(&mut state));
    assert_ne!(in_process_entry(&state).pipeline.generation, generation);
    assert!(!state.iframes.has_lazy_pending());
}

#[test]
fn hidden_reload_initializes_before_first_script_and_preserves_url_origin() {
    let url = base();
    let (mut state, _browser) = build_test_content_state_with_url(FIRST, url.clone());
    serve_page(&mut state, &url, FIRST);
    visibility(&mut state, false);
    let old = state.pipeline.generation;
    assert!(handle_navigate(
        &mut state,
        &url,
        HistoryCursorOp::Keep,
        None
    ));
    assert_ne!(state.pipeline.generation, old);
    assert_eq!(
        probe_attr(&state.pipeline, "x", "first").as_deref(),
        Some("hidden/true")
    );
    assert_eq!(probe_attr(&state.pipeline, "x", "event"), None);
    assert_eq!(
        state.pipeline.runtime.origin().serialize(),
        url.origin().ascii_serialization()
    );
    let _ = state.pipeline.pump_host_turn();
    assert_eq!(
        probe_attr(&state.pipeline, "x", "shows").as_deref(),
        Some("hidden/false")
    );
}

/// A rejection that waits for the next turn is reported in an embedded document that nothing else wakes, and what its listener
/// changes is painted, or kept for the next paint while the tab is hidden.
#[test]
fn child_tasks_run_every_turn_and_repaint_the_child() {
    for visible in [true, false] {
        let (mut state, _browser) = build_test_content_state_with_url("<iframe></iframe>", base());
        let frame = iframe_entity(&state);
        state.pipeline.dom.set_attribute(frame, "srcdoc", r#"<div id="x" style="width:50px;height:50px;background:red"></div><script>var x=document.getElementById('x'); window.addEventListener('unhandledrejection',e=>{e.preventDefault(); if(e.reason===1)Promise.reject(2); else{x.setAttribute('reported','2');x.setAttribute('style','width:50px;height:50px;background:blue')}}); setTimeout(()=>Promise.reject(1),20);</script>"#);
        assert!(iframe::rescan_iframes_by_diff(&mut state));
        visibility(&mut state, visible);
        let mut before = String::new();
        for _ in 0..40 {
            let child = in_process_entry(&state);
            if probe_attr(&child.pipeline, "x", "reported").is_some() {
                break;
            }
            before = format!("{:?}", child.pipeline.display_list);
            assert!(super::event_loop::pump_turn(&mut state).is_continue());
        }
        let child = in_process_entry(&state);
        assert_eq!(
            probe_attr(&child.pipeline, "x", "reported").as_deref(),
            Some("2"),
            "visible: {visible}"
        );
        let painted = format!("{:?}", child.pipeline.display_list) != before;
        assert!(
            painted || child.pipeline.needs_update(),
            "visible: {visible}"
        );
        assert!(painted || !visible, "visible: {visible}");
    }
}

#[test]
fn posted_turns_only_render_changes() {
    for child in [true, false] {
        for mutate in [false, true] {
            let (mut state, _browser) =
                build_test_content_state_with_url("<body><iframe></iframe></body>", base());
            let frame = iframe_entity(&state);
            state
                .pipeline
                .dom
                .set_attribute(frame, "srcdoc", "<body>child</body>");
            iframe::rescan_iframes_by_diff(&mut state);
            super::test_support::fire_frame_loads(&mut state);
            state.page_changed();
            let p = if child {
                let iframe::IframeHandle::InProcess(ip) =
                    &mut state.iframes.get_mut(frame).unwrap().handle
                else {
                    panic!()
                };
                &mut ip.pipeline
            } else {
                &mut state.pipeline
            };
            assert!(p
                .eval_script(&format!(
                    "onmessage=e=>{{
                if ({mutate} && e.data===50) document.body.setAttribute('class','changed');
                if(e.data<100) postMessage(e.data+1,'*')
            }};postMessage(0,'*')"
                ))
                .outcome
                .is_ok());
            take_updates(&mut state);
            for _ in 0..100 {
                assert!(super::event_loop::pump_turn(&mut state).is_continue());
                let p = if child {
                    &in_process_entry(&state).pipeline
                } else {
                    &state.pipeline
                };
                if !p.runtime.has_queued_tasks() {
                    break;
                }
            }
            let p = if child {
                &in_process_entry(&state).pipeline
            } else {
                &state.pipeline
            };
            assert!(!p.runtime.has_queued_tasks());
            assert_eq!(
                take_updates(&mut state),
                (u32::from(mutate && !child), u32::from(mutate && child)),
                "child={child} mutate={mutate}"
            );
        }
    }
}

#[test]
fn idle_and_timer_turns_skip_control_snapshots() {
    for child in [false, true] {
        let (mut state, _browser) = build_test_content_state_with_url(
            "<body><textarea></textarea><iframe></iframe></body>",
            base(),
        );
        let frame = iframe_entity(&state);
        state
            .pipeline
            .dom
            .set_attribute(frame, "srcdoc", "<body><textarea></textarea></body>");
        iframe::rescan_iframes_by_diff(&mut state);
        super::test_support::fire_frame_loads(&mut state);
        state.page_changed();
        crate::task_turn::SNAPSHOTS.with(|n| n.set(0));
        assert!(super::event_loop::pump_turn(&mut state).is_continue());
        assert_eq!(crate::task_turn::SNAPSHOTS.with(std::cell::Cell::get), 0);
        let p = if child {
            let iframe::IframeHandle::InProcess(ip) =
                &mut state.iframes.get_mut(frame).unwrap().handle
            else {
                panic!()
            };
            &mut ip.pipeline
        } else {
            &mut state.pipeline
        };
        assert!(p.eval_script("setTimeout(()=>{},0)").outcome.is_ok());
        take_updates(&mut state);
        assert!(super::event_loop::pump_turn(&mut state).is_continue());
        assert_eq!(
            take_updates(&mut state),
            (u32::from(!child), u32::from(child))
        );
        assert_eq!(crate::task_turn::SNAPSHOTS.with(std::cell::Cell::get), 0);
    }
}

#[test]
fn later_message_drains_paint_live_values() {
    // 4 is never reached: the same turns run without a visual change.
    for generation in [2, 3, 4] {
        let (mut state, _browser) =
            build_test_content_state_with_url("<body><input id=x></body>", base());
        state.page_changed();
        assert!(state.pipeline.eval_script(&format!(
            "onmessage=e=>{{globalThis.last=e.data;if(e.data<3)postMessage(e.data+1,'*');if(e.data==={generation})document.getElementById('x').value='painted'}};postMessage(0,'*')"
        )).outcome.is_ok());
        state.pipeline.render_passes = 0;
        // The script's own end ran generation 0. Each turn runs the next one, with one
        // baseline. A paint has checkpoints of its own, which can run one more.
        let mut turns = 0;
        while state.pipeline.runtime.has_queued_tasks() {
            turns += 1;
            assert!(turns <= 3, "generation {generation}");
            let last = state.pipeline.runtime.eval_f64("last");
            let painted = state.pipeline.render_passes;
            assert_eq!(
                super::event_loop::idle_wait_timeout(&mut state, Instant::now()),
                Duration::ZERO,
                "a task that waits ends the wait"
            );
            crate::task_turn::SNAPSHOTS.with(|n| n.set(0));
            assert!(super::event_loop::pump_turn(&mut state).is_continue());
            let ran = state.pipeline.runtime.eval_f64("last") - last;
            if state.pipeline.render_passes == painted {
                assert_eq!(ran, 1.0, "one generation in a turn");
            } else {
                assert!(ran >= 1.0, "the turn of a paint");
            }
            assert_eq!(crate::task_turn::SNAPSHOTS.with(std::cell::Cell::get), 1);
        }
        assert_eq!(state.pipeline.runtime.eval_f64("last"), 3.0);
        let input = state.pipeline.dom.query_by_tag("input")[0];
        assert_eq!(
            state
                .pipeline
                .dom
                .world()
                .get::<&elidex_form::FormControlState>(input)
                .unwrap()
                .value
                .to_scalar(),
            if generation == 4 { "" } else { "painted" }
        );
        assert_eq!(
            state.pipeline.render_passes,
            u32::from(generation != 4),
            "generation {generation}"
        );
    }
}
