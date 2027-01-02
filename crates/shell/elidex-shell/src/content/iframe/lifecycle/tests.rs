use super::*;
use crate::content::test_support::build_test_content_state;
use crate::content::ContentState;
use elidex_script_session::ScriptEngine;

#[test]
fn same_thread_initial_script_is_released_by_registration() {
    let (mut state, _browser) = build_test_content_state("<iframe></iframe>", "");
    let entity = single_iframe_entity(&state);
    state
        .iframes
        .remove(entity, &mut state.pipeline.dom)
        .unwrap();
    let origin = state.pipeline.runtime.origin();
    let ctx = build_load_context(
        &state,
        entity,
        &origin,
        state.pipeline.api_base_url(),
        csp_list(&state.pipeline),
    );
    let data = elidex_ecs::IframeData {
        srcdoc: Some("<div id='x'></div><script>document.getElementById('x').setAttribute('ran','yes')</script>".into()),
        ..elidex_ecs::IframeData::default()
    };
    let source = IframeSource::from_attributes(&data, &state.pipeline.url_environment());
    let entry = load_iframe(source, &data, &ctx).expect("a document")().unwrap();
    let observed = |entry: &IframeEntry| {
        let IframeHandle::InProcess(child) = &entry.handle else {
            panic!("expected in-process child")
        };
        crate::content::test_support::probe_attr(&child.pipeline, "x", "ran")
    };
    assert_eq!(observed(&entry), None);
    register_iframe_entry(
        &mut state,
        entity,
        &data,
        entry,
        FrameLoadEvent::AfterLoading,
    );
    assert_eq!(
        observed(state.iframes.get(entity).unwrap()).as_deref(),
        Some("yes")
    );
}

/// Each document has its own global object with the operations of the scope
/// interface as own properties (Web IDL §3.8, define the regular operations
/// of a `[Global]` interface): deleting one from the parent leaves the
/// child's.
#[test]
fn a_child_document_has_its_own_global_properties() {
    let (mut state, _browser) = build_test_content_state(
        "<iframe></iframe><div id='p'></div><script>
         delete window.fetch;
         document.getElementById('p').setAttribute('fetch', String('fetch' in window));
         </script>",
        "",
    );
    assert_eq!(
        crate::content::test_support::probe_attr(&state.pipeline, "p", "fetch").as_deref(),
        Some("false")
    );
    let entity = single_iframe_entity(&state);
    state
        .iframes
        .remove(entity, &mut state.pipeline.dom)
        .unwrap();
    let origin = state.pipeline.runtime.origin();
    let ctx = build_load_context(
        &state,
        entity,
        &origin,
        state.pipeline.api_base_url(),
        csp_list(&state.pipeline),
    );
    let data = elidex_ecs::IframeData {
        srcdoc: Some(
            "<div id='x'></div><script>
             const d = Object.getOwnPropertyDescriptor(self, 'fetch') || {};
             document.getElementById('x').setAttribute('fetch', ['fetch' in self,
               typeof d.value, d.writable, d.enumerable, d.configurable].join('|'));
             </script>"
                .into(),
        ),
        ..elidex_ecs::IframeData::default()
    };
    let source = IframeSource::from_attributes(&data, &state.pipeline.url_environment());
    let entry = load_iframe(source, &data, &ctx).expect("a document")().unwrap();
    register_iframe_entry(
        &mut state,
        entity,
        &data,
        entry,
        FrameLoadEvent::AfterLoading,
    );
    let IframeHandle::InProcess(child) = &state.iframes.get(entity).unwrap().handle else {
        panic!("expected in-process child")
    };
    assert_eq!(
        crate::content::test_support::probe_attr(&child.pipeline, "x", "fetch").as_deref(),
        Some("true|function|true|true|true")
    );
}

/// An iframe in the parsed document is loaded after the initial scripts: its
/// relative `src` resolves against the URL that a `pushState` in them set.
#[test]
fn an_initial_iframe_resolves_against_the_url_an_initial_script_pushed() {
    let url = |path: &str| {
        url::Url::parse("https://example.com/")
            .unwrap()
            .join(path)
            .unwrap()
    };
    let page = |at: &url::Url, html: &'static str| {
        let response = elidex_net::Response {
            status: 200,
            headers: vec![("content-type".into(), "text/html".into())],
            body: html.into(),
            url: at.clone(),
            version: elidex_net::HttpVersion::H1,
            url_list: vec![at.clone()],
            encoded_size: None,
            status_message: std::borrow::Cow::Borrowed(&[]),
            is_redirect_tainted: false,
            checked_cors: None,
        };
        (at.clone(), Ok(response))
    };
    let child = url("/dir/child");
    let handle = elidex_net::broker::NetworkHandle::mock_with_responses(vec![
        page(
            &url("/page"),
            "<iframe src='child'></iframe><script>history.pushState(null, '', '/dir/');</script>",
        ),
        page(&child, "<div id='x' doc='child'></div>"),
    ]);
    let (_browser, content) = crate::ipc::channel_pair();
    let state = crate::content::load_initial_document(
        crate::content::BrowserChannel::new(content, Box::new(|| {})),
        &std::rc::Rc::new(handle),
        std::sync::Arc::new(elidex_net::CookieJar::new()),
        crate::content::test_support::test_web_storage(),
        &url("/page"),
        crate::ipc::ViewportCell::new(elidex_plugin::Size::new(
            crate::DEFAULT_VIEWPORT_WIDTH,
            crate::DEFAULT_VIEWPORT_HEIGHT,
        )),
    )
    .expect("the first load succeeds");

    let entry = state.iframes.get(single_iframe_entity(&state)).unwrap();
    let IframeHandle::InProcess(frame) = &entry.handle else {
        panic!("expected in-process child")
    };
    assert_eq!(frame.pipeline.url.as_ref(), Some(&child));
    assert_eq!(
        crate::content::test_support::probe_attr(&frame.pipeline, "x", "doc").as_deref(),
        Some("child")
    );
}

/// The navigation reads the creator's base once: a context built after the
/// creator's URL changed holds the value that it is given.
#[test]
fn a_load_context_holds_the_base_read_at_the_start_of_the_navigation() {
    let url = |s| url::Url::parse(s).unwrap();
    let (mut state, _browser) = crate::content::test_support::build_test_content_state_with_url(
        "<iframe></iframe>",
        url("https://parent.example/dir/page"),
    );
    let entity = single_iframe_entity(&state);
    let read = state.pipeline.api_base_url();
    state
        .pipeline
        .runtime
        .set_current_url(Some(url("https://parent.example/new/p")));
    let origin = state.pipeline.runtime.origin();
    let ctx = build_load_context(
        &state,
        entity,
        &origin,
        read.clone(),
        csp_list(&state.pipeline),
    );
    assert_eq!(ctx.creator_base_url, read);
}

/// The single `<iframe>` entity in the parent DOM.
fn single_iframe_entity(state: &ContentState) -> Entity {
    (&mut state
        .pipeline
        .dom
        .world()
        .query::<(Entity, &elidex_ecs::IframeData)>())
        .into_iter()
        .next()
        .map(|(e, _)| e)
        .expect("an <iframe> entity carrying IframeData should exist")
}

thread_local! {
    static ANIMATION_VISITS: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

fn record_child_animation_phases(state: &mut ContentState) {
    fn record(p: &mut crate::PipelineResult) {
        let child = p.dom.query_by_tag("main")[0];
        ANIMATION_VISITS.with_borrow_mut(|log| {
            log.push(
                p.dom
                    .get_attribute(child, "id")
                    .unwrap()
                    .as_scalar()
                    .expect("scalar fixture id")
                    .to_owned(),
            );
        });
    }
    ANIMATION_VISITS.take();
    for (_, entry) in state.iframes.iter_mut() {
        let IframeHandle::InProcess(ip) = &mut entry.handle else {
            panic!("expected srcdoc")
        };
        ip.pipeline.after_animation_production(record);
    }
}

#[test]
fn sibling_documents_enter_the_animation_phase_in_live_container_order() {
    let (mut state, _guard) = build_test_content_state(
        r#"<iframe id="first" srcdoc="<main id='a'></main>"></iframe><iframe srcdoc="<main id='b'></main>"></iframe>"#,
        "",
    );
    let first = state
        .pipeline
        .dom
        .query_by_tag("iframe")
        .into_iter()
        .find(|&e| {
            state
                .pipeline
                .dom
                .get_attribute(e, "id")
                .as_ref()
                .and_then(|v| v.as_scalar())
                == Some("first")
        })
        .unwrap();
    let parent = state.pipeline.dom.get_parent(first).unwrap();
    for expected in [["a", "b"], ["b", "a"]] {
        record_child_animation_phases(&mut state);
        super::super::run_document_frames(&mut state, std::time::Instant::now());
        assert_eq!(ANIMATION_VISITS.take(), expected);
        assert!(state.pipeline.dom.append_child(parent, first));
        rescan_iframes_by_diff(&mut state);
    }
}

#[test]
fn parent_animation_listener_reorder_takes_effect_next_frame() {
    let (mut state, _guard) = build_test_content_state(
        r#"<div id="target"></div><iframe id="first" srcdoc="<main id='a'></main>"></iframe><iframe srcdoc="<main id='b'></main>"></iframe>"#,
        "@keyframes fade {from {opacity:0} to {opacity:1}} .run {animation-name:fade; animation-duration:10s}",
    );
    let install = state.pipeline.eval_script(
        r"
        var t = document.getElementById('target');
        t.addEventListener('animationstart', () => {
            var first = document.getElementById('first');
            first.parentNode.appendChild(first);
            t.setAttribute('moved', 'yes');
        });
        t.setAttribute('class', 'run');
    ",
    );
    assert!(install.error.is_none(), "{:?}", install.error);
    crate::re_render(&mut state.pipeline);
    let target = state.pipeline.dom.query_by_tag("div")[0];
    let clock = crate::content::frame_clock::test_clock::TestClock::start();
    for expected in [["a", "b"], ["b", "a"]] {
        record_child_animation_phases(&mut state);
        // Past the start of the document that the reordered frame gets in the first round.
        clock.advance(std::time::Duration::from_secs(1));
        assert!(crate::content::event_loop::pump_turn(&mut state).is_continue());
        assert_eq!(
            state.pipeline.dom.get_attribute(target, "moved"),
            Some("yes".into())
        );
        assert_eq!(ANIMATION_VISITS.take(), expected);
    }
}

#[test]
fn transition_generation_spans_parent_and_child_style_changes() {
    use elidex_css_anim::engine::ActiveAnimations;
    use std::sync::atomic::Ordering;

    fn change(pipeline: &mut crate::PipelineResult, opacity: &str) -> u64 {
        let target = pipeline.dom.query_by_tag("div")[0];
        pipeline.dom.set_attribute(
            target,
            "style",
            format!("opacity:{opacity};transition:opacity 10s linear"),
        );
        crate::re_render(pipeline);
        pipeline
            .dom
            .world()
            .get::<&ActiveAnimations>(target)
            .unwrap()
            .active_transitions()[0]
            .generation
    }

    let (mut parent, _parent_guard) =
        build_test_content_state(r#"<div></div><iframe srcdoc="<div></div>"></iframe>"#, "");
    let mut independent = crate::build_pipeline_interactive("<div></div>", "");
    let before = independent.transition_generation.load(Ordering::Relaxed);
    let frame = single_iframe_entity(&parent);
    let first = change(&mut parent.pipeline, "0");
    let IframeHandle::InProcess(child) = &mut parent.iframes.get_mut(frame).unwrap().handle else {
        panic!("srcdoc should load in process")
    };
    let second = change(&mut child.pipeline, "0");
    let third = change(&mut parent.pipeline, "0.5");
    assert!(first < second && second < third);
    assert_eq!(
        independent.transition_generation.load(Ordering::Relaxed),
        before
    );
    assert_eq!(change(&mut independent, "0"), before + 1);
}

fn is_lazy_queued(state: &ContentState, entity: Entity) -> bool {
    state.iframes.lazy_pending_iter().any(|&e| e == entity)
}

/// Finding #5 regression: a `loading="lazy"` iframe defers to the lazy queue
/// on initial scan (the initial blank is registered). When a later turn flips `loading` lazy→eager
/// (with a src/srcdoc change), `rescan_iframes_by_diff` must load it
/// IMMEDIATELY — NOT strand it in the lazy queue until it happens to scroll
/// near the viewport (`check_lazy_iframes` only re-tests the viewport margin,
/// never the loading mode). Pre-fix, the `None` (unregistered) arm did an
/// unconditional `continue` on `is_lazy_pending`, so the now-eager iframe stayed
/// unloaded. No scroll / no `check_lazy_iframes` is driven here.
#[test]
fn lazy_to_eager_flip_loads_immediately_on_rescan_without_scroll() {
    let (mut state, _guard) = build_test_content_state(
        // Far below the viewport: an inline iframe has a box on its line, and a lazy
        // one near the viewport loads at once (`check_lazy_iframes`).
        r#"<div style="height:5000px"></div><iframe loading="lazy" srcdoc="<p>lazy</p>"></iframe>"#,
        "",
    );
    let entity = single_iframe_entity(&state);

    // The initial blank is live while its srcdoc navigation is pending.
    assert!(
        state.iframes.get(entity).is_some(),
        "a loading=lazy iframe must defer (not load) on initial scan"
    );
    assert!(
        is_lazy_queued(&state, entity),
        "the deferred iframe must be queued lazy-pending"
    );

    // A later turn changes srcdoc AND flips loading lazy→eager. Write the
    // attributes and re-derive `IframeData` through the canonical reconcile
    // seam (mirrors the flush reconcile a VM attribute write triggers).
    {
        let mut attrs = state
            .pipeline
            .dom
            .world_mut()
            .get::<&mut elidex_ecs::Attributes>(entity)
            .expect("the iframe carries an Attributes component");
        attrs.set("srcdoc", "<p>eager now</p>");
        attrs.remove("loading"); // absent ⇒ LoadingAttribute::Eager
    }
    // One reconcile re-derives the WHOLE IframeData (loading + srcdoc) from the
    // post-write attributes.
    state
        .pipeline
        .dom
        .reconcile_attribute_derived_components(entity, "loading");

    // The §4.3.8 version-delta walk — NO scroll, NO check_lazy_iframes.
    let changed = rescan_iframes_by_diff(&mut state);

    assert!(
        changed,
        "flipping lazy→eager must produce a real load (parent display-list rebuild)"
    );
    assert!(
        state.iframes.get(entity).is_some(),
        "the now-eager iframe must load immediately on rescan, not stay \
         stranded in the lazy queue"
    );
    assert!(
        !is_lazy_queued(&state, entity),
        "the loaded iframe must be dropped from the lazy queue"
    );
}

/// Finding #5 (non-regression pin): a still-`loading="lazy"` iframe that is
/// merely re-walked (no eager flip) must RE-DEFER as an idempotent no-op —
/// dropping the old `is_lazy_pending` early-continue must not cause a
/// still-lazy iframe to force-load. The blank stays registered and the navigation stays queued exactly
/// once (`add_lazy_pending` dedups).
#[test]
fn still_lazy_iframe_redefers_idempotently_on_rescan() {
    let (mut state, _guard) = build_test_content_state(
        // Far below the viewport: an inline iframe has a box on its line, and a lazy
        // one near the viewport loads at once (`check_lazy_iframes`).
        r#"<div style="height:5000px"></div><iframe loading="lazy" srcdoc="<p>lazy</p>"></iframe>"#,
        "",
    );
    let entity = single_iframe_entity(&state);
    assert!(state.iframes.get(entity).is_some());
    assert!(is_lazy_queued(&state, entity));

    let changed = rescan_iframes_by_diff(&mut state);

    assert!(
        !changed,
        "a re-walked still-lazy iframe must not load (no display-list rebuild)"
    );
    assert!(
        state.iframes.get(entity).is_some(),
        "a still-lazy iframe must stay deferred, not force-load"
    );
    assert_eq!(
        state
            .iframes
            .lazy_pending_iter()
            .filter(|&&e| e == entity)
            .count(),
        1,
        "re-defer is idempotent — the entity must be queued exactly once"
    );
}

/// Detaching a registered in-process iframe and rescanning destroys its document
/// (`destroy()`: force-close WS/SSE, terminate workers, then unbind) and clears the entry
/// and the focus.
#[test]
fn rescan_remove_destroys_the_registered_iframe() {
    let (mut state, _guard) =
        build_test_content_state(r#"<iframe srcdoc="<p>hi</p>"></iframe>"#, "");
    let entity = single_iframe_entity(&state);
    assert!(
        state.iframes.get(entity).is_some(),
        "an eager same-origin srcdoc iframe must load in-process on scan"
    );
    // Pin focus onto the iframe so we can observe the unload clearing it.
    state.focused_iframe = Some(entity);

    // Detach the iframe from the tree → the connected-set walk can no longer
    // reach it → REMOVE.
    let parent = state
        .pipeline
        .dom
        .get_parent(entity)
        .expect("the iframe has a parent in the document tree");
    assert!(
        state.pipeline.dom.remove_child(parent, entity),
        "detaching the iframe from its parent should succeed"
    );

    let changed = rescan_iframes_by_diff(&mut state);

    assert!(
        changed,
        "removing a loaded iframe rebuilds the parent display list"
    );
    assert!(
        state.iframes.get(entity).is_none(),
        "the detached iframe's entry must be destroyed + dropped from the registry"
    );
    assert_eq!(
        state.focused_iframe, None,
        "removing the focused iframe must clear focus tracking"
    );
}

/// A navigation of a registered in-process iframe unloads its document, and a fresh entry
/// takes its place.
#[test]
fn navigate_iframe_replaces_the_old_entry() {
    let (mut state, _guard) =
        build_test_content_state(r#"<iframe srcdoc="<p>hi</p>"></iframe>"#, "");
    let entity = single_iframe_entity(&state);
    assert!(
        state.iframes.get(entity).is_some(),
        "the srcdoc iframe must be registered in-process before re-navigation"
    );

    let url = url::Url::parse("https://example.invalid/next").unwrap();
    navigate_iframe(&mut state, entity, &url);

    // Over the disconnected test network the fetch fails and `navigate_iframe`
    // registers an error document: a FRESH entry replaced the old one.
    let entry = state
        .iframes
        .get(entity)
        .expect("re-navigation must register a fresh entry for the iframe");
    assert!(
        matches!(entry.handle, IframeHandle::InProcess(_)),
        "the re-navigated (blank fallback) entry is in-process"
    );
}

/// Finding #6 (method-contract pin): `destroy` is idempotent — the engine-`Drop`
/// backstop may follow it, so a second run of the teardown must be a harmless
/// no-op. Also leaves the runtime unbound.
#[test]
fn destroy_is_idempotent() {
    let mut pipeline = crate::build_pipeline_interactive("<p>x</p>", "");
    pipeline.destroy();
    // A second call (explicit-then-Drop backstop shape) must not panic.
    pipeline.destroy();
    assert!(pipeline.is_destroyed());
    assert!(
        pipeline.runtime.bound_dom_mut().is_none(),
        "destroy unbinds the engine as its final step"
    );
}

#[test]
fn a_lost_receiver_cannot_install_a_document_in_a_removed_frame() {
    use super::super::frame_network_tests::{StartFailure, FAIL_NEXT};
    use crate::content::test_support::{base, build_test_content_state_with_network, eval, url};
    let target = url("https://other.example/page");
    let network = crate::net_test_support::page_with_headers(&target, &[], "child");
    let (mut state, _browser) =
        build_test_content_state_with_network("<iframe id=f></iframe>", base(), &network);
    let entity = single_iframe_entity(&state);
    let old = state
        .iframes
        .remove(entity, &mut state.pipeline.dom)
        .unwrap();
    destroy_iframe_handle(old.handle);
    let _ = state.iframes.take_changes();
    let parent = state.pipeline.runtime.origin();
    let ctx = build_load_context(
        &state,
        entity,
        &parent,
        state.pipeline.api_base_url(),
        csp_list(&state.pipeline),
    );
    let data = elidex_ecs::IframeData::default();
    FAIL_NEXT.set(Some(StartFailure::Activate));
    let entry = load_iframe(IframeSource::Url(target), &data, &ctx).expect("a document")().unwrap();
    assert!(FAIL_NEXT.take().is_none());
    eval(&mut state.pipeline, "document.getElementById('f').remove()");
    assert!(state.pipeline.dom.iframe_navigable(entity).is_none());
    register_iframe_entry(
        &mut state,
        entity,
        &data,
        entry,
        FrameLoadEvent::AfterLoading,
    );
    assert!(state.iframes.is_empty());
    assert!(state.iframes.take_changes().is_empty());
    assert!(!state.iframes.has_finished_documents());
}

#[test]
fn accepting_a_frame_response_does_not_request_its_stylesheet() {
    use crate::content::test_support::{base, build_test_content_state_with_network, url};
    use crate::net_test_support::{page_with_headers, sent_requests};
    for target in [
        url("https://example.com/page"),
        url("https://other.example/page"),
    ] {
        let network = page_with_headers(&target, &[], "<link rel=stylesheet href='/child.css'>");
        let (mut state, _browser) =
            build_test_content_state_with_network("<iframe></iframe>", base(), &network);
        let entity = single_iframe_entity(&state);
        let parent = state.pipeline.runtime.origin();
        let ctx = build_load_context(
            &state,
            entity,
            &parent,
            state.pipeline.api_base_url(),
            csp_list(&state.pipeline),
        );
        let data = elidex_ecs::IframeData::default();
        let publish = load_iframe(IframeSource::Url(target.clone()), &data, &ctx).unwrap();
        assert_eq!(sent_requests(&network), [format!("GET {target}")]);
        unload_entries(vec![state
            .iframes
            .remove(entity, &mut state.pipeline.dom)
            .unwrap()]);
        assert!(sent_requests(&network).is_empty());
        let entry = publish().unwrap();
        assert_eq!(
            sent_requests(&network),
            [format!("GET {}", target.join("/child.css").unwrap())]
        );
        destroy_iframe_handle(entry.handle);
    }
}

/// The list of the initiator is read as the navigation starts, that of the parent as
/// the document is made.
#[test]
fn a_local_document_takes_the_list_of_its_own_point_of_time() {
    let (state, _browser) = build_test_content_state("<iframe></iframe>", "");
    let entity = single_iframe_entity(&state);
    let origin = state.pipeline.runtime.origin();
    let at_start = csp_list(&state.pipeline);
    let world = state.pipeline.dom.world();
    world
        .get::<&mut elidex_ecs::DocumentCspList>(state.pipeline.document)
        .unwrap()
        .0
        .add_meta_policy("base-uri 'none'");
    let later = csp_list(&state.pipeline);
    assert_ne!(at_start, later);
    let ctx = build_load_context(
        &state,
        entity,
        &origin,
        state.pipeline.api_base_url(),
        at_start.clone(),
    );
    let data = elidex_ecs::IframeData::default();
    let markup = "<p></p>".into();
    for (source, expected) in [
        (IframeSource::Blank(elidex_ecs::about_blank_url()), at_start),
        (IframeSource::Srcdoc(&markup), later),
    ] {
        let entry = load_iframe(source, &data, &ctx).unwrap()().unwrap();
        let IframeHandle::InProcess(frame) = entry.handle else {
            panic!("expected an in-process frame");
        };
        assert_eq!(csp_list(&frame.pipeline), expected);
    }
}
