use super::super::test_support::iframe_entity;
use super::*;

// ---------------------------------------------------------------------------
// Iframe lifecycle (HTML §4.8.5 "content navigable on connection" + lazy)
// ---------------------------------------------------------------------------
//
// A lightweight in-thread `ContentState` harness (no spawned content thread):
// `eval_script` performs the *live* DOM mutations (createElement / appendChild /
// detach), then we call `rescan_iframes_by_diff` — the §4.3.8 full-document
// walk that reconciles the iframe registry against the live tree — and assert
// the load / no-load / lazy outcome.
//
// Under the VM flip the record stream starves (VM-native mutations write the
// `EcsDom` directly and never enter `SessionCore::pending`), so the scan is
// driven off the live DOM rather than synthesized `MutationRecord`s. The tree the
// `eval_script` mutations left is the scan's whole input: connectedness (the old
// `is_connected` gate) is structural — a detached iframe simply is not reached by
// the walk — and lazy re-deferral is preserved.

/// Whether `entity` is queued for lazy load.
fn is_lazy_pending(state: &ContentState, entity: elidex_ecs::Entity) -> bool {
    state.iframes.lazy_pending_iter().any(|&e| e == entity)
}

#[test]
fn detached_iframe_with_srcdoc_set_loads_only_on_insertion() {
    let (mut state, _browser) = build_test_content_state("<body></body>", "");

    // `createElement('iframe')` + set `srcdoc` while detached. HTML §4.8.5 only
    // gives an iframe a content navigable once it is connected, so a detached
    // iframe is structurally excluded from the `rescan_iframes_by_diff` walk (it
    // is not reachable from the document root).
    let r = state.pipeline.eval_script(
        "globalThis.f = document.createElement('iframe'); f.srcdoc = '<p>detached</p>';",
    );
    assert!(r.outcome.is_ok(), "setup JS failed: {:?}", r.error);

    let f = iframe_entity(&state);
    assert!(
        !state.pipeline.dom.is_connected(f),
        "iframe should still be detached"
    );

    let changed = iframe::rescan_iframes_by_diff(&mut state);
    assert!(
        !changed,
        "a detached srcdoc change must not change iframe state"
    );
    assert!(
        state.iframes.is_empty(),
        "a detached iframe must not load when its srcdoc is set"
    );
    assert!(
        !state.iframes.has_lazy_pending(),
        "a detached iframe must not be queued for lazy load"
    );

    // Insert into the connected tree → the walk now reaches the iframe, so it
    // loads.
    let r = state.pipeline.eval_script("document.body.appendChild(f);");
    assert!(r.outcome.is_ok(), "insert JS failed: {:?}", r.error);
    assert!(
        state.pipeline.dom.is_connected(f),
        "iframe should be connected after insertion"
    );

    let changed = iframe::rescan_iframes_by_diff(&mut state);
    assert!(changed, "connecting the iframe must load it");
    assert!(
        state.iframes.get(f).is_some(),
        "iframe must load once inserted into a connected tree"
    );
}

#[test]
fn iframe_under_detached_parent_loads_only_when_parent_connected() {
    let (mut state, _browser) = build_test_content_state("<body></body>", "");

    // Build `<div><iframe srcdoc></iframe></div>` with the div NOT inserted.
    // The iframe is not connected, so the document-root walk must not reach it.
    let r = state.pipeline.eval_script(
        "globalThis.d = document.createElement('div');\
         globalThis.f = document.createElement('iframe');\
         f.srcdoc = '<p>nested</p>';\
         d.appendChild(f);",
    );
    assert!(r.outcome.is_ok(), "setup JS failed: {:?}", r.error);

    let f = iframe_entity(&state);
    let _d = state
        .pipeline
        .dom
        .get_parent(f)
        .expect("iframe should have its (detached) div parent");
    assert!(
        !state.pipeline.dom.is_connected(f),
        "iframe under a detached parent should not be connected"
    );

    let changed = iframe::rescan_iframes_by_diff(&mut state);
    assert!(!changed, "appending under a detached parent must not load");
    assert!(
        state.iframes.is_empty() && !state.iframes.has_lazy_pending(),
        "an iframe under a detached parent subtree must not load"
    );

    // Connect the parent subtree. The walk now reaches the nested iframe, so it
    // loads.
    let r = state.pipeline.eval_script("document.body.appendChild(d);");
    assert!(r.outcome.is_ok(), "connect JS failed: {:?}", r.error);
    assert!(
        state.pipeline.dom.is_connected(f),
        "iframe should be connected after its ancestor is inserted"
    );

    let changed = iframe::rescan_iframes_by_diff(&mut state);
    assert!(
        changed,
        "connecting the ancestor must load the nested iframe"
    );
    assert!(
        state.iframes.get(f).is_some(),
        "iframe must load once its ancestor is connected"
    );
}

#[test]
fn lazy_iframe_srcdoc_change_while_offscreen_re_defers() {
    let (mut state, _browser) = build_test_content_state("<body></body>", "");

    // A connected `loading="lazy"` iframe laid out *below the viewport* (a
    // 5000px spacer pushes it past the 1024x768 default viewport + 200px lazy
    // margin), so `check_lazy_iframes` — the lazy-visibility pass the real
    // content loop runs right after detection (`content/mod.rs`) — must keep it
    // pending rather than load it. Exercising that pass (not just the detector)
    // is what makes the "while offscreen" condition real: a regression that
    // force-loads offscreen pending iframes would otherwise stay green.
    let r = state.pipeline.eval_script(
        "globalThis.spacer = document.createElement('div');\
         spacer.setAttribute('style', 'display:block;height:5000px');\
         document.body.appendChild(spacer);\
         globalThis.f = document.createElement('iframe');\
         f.loading = 'lazy';\
         f.setAttribute('style', 'display:block;width:100px;height:100px');\
         f.srcdoc = '<p>v1</p>';\
         document.body.appendChild(f);",
    );
    assert!(r.outcome.is_ok(), "setup JS failed: {:?}", r.error);

    let f = iframe_entity(&state);
    assert!(
        state.pipeline.dom.is_connected(f),
        "lazy iframe should be connected"
    );

    // Run layout (the free `re_render` flushes + lays out *without* the
    // `ContentState::re_render` wrapper's detect/lazy side-effects, keeping this
    // test in control of when those run). Then assert the iframe really is laid
    // out below the viewport + lazy margin — the precondition `check_lazy_iframes`
    // keys on — so the "offscreen" assertions below are not vacuous.
    crate::re_render(&mut state.pipeline);
    let frame_top = state
        .pipeline
        .dom
        .world()
        .get::<&elidex_plugin::LayoutBox>(f)
        .expect("the lazy iframe should have a layout box")
        .content
        .origin
        .y;
    assert!(
        frame_top > crate::DEFAULT_VIEWPORT_HEIGHT + 200.0,
        "iframe must be laid out below the viewport + lazy margin to test the offscreen path \
         (top {frame_top}, viewport {})",
        crate::DEFAULT_VIEWPORT_HEIGHT
    );

    // Connection installs the blank even though the authored navigation is offscreen.
    let changed = iframe::rescan_iframes_by_diff(&mut state);
    assert!(
        changed,
        "connecting a lazy iframe installs its initial blank document"
    );
    assert!(
        state.iframes.get(f).is_some(),
        "the initial blank remains registered: a lazy iframe must not load eagerly on connection"
    );
    assert!(
        is_lazy_pending(&state, f),
        "a lazy iframe must be queued as lazy-pending on connection"
    );

    // The lazy-visibility pass must NOT load the offscreen iframe — it stays
    // pending. This is the half PR #373's lazy contract depends on; running it
    // here (instead of only the detector) is what verifies the offscreen state.
    let loaded_offscreen = iframe::check_lazy_iframes(&mut state);
    assert!(
        !loaded_offscreen,
        "check_lazy_iframes must not load an iframe below the viewport"
    );
    assert!(
        is_lazy_pending(&state, f),
        "an offscreen lazy iframe must remain pending after the lazy-visibility pass"
    );

    // Change `srcdoc` while still offscreen → must NOT force-load. Under the
    // §4.3.8 walk, a still-pending lazy iframe is left in the queue (the scan's
    // `is_lazy_pending` skip), and its `IframeData` was already re-derived to the
    // new srcdoc at the attribute write — so the later `check_lazy_iframes` load
    // reads the fresh `v2` without any eager force-load here.
    let r = state.pipeline.eval_script("f.srcdoc = '<p>v2</p>';");
    assert!(r.outcome.is_ok(), "srcdoc-change JS failed: {:?}", r.error);

    let srcdoc_changed = iframe::rescan_iframes_by_diff(&mut state);
    assert!(
        !srcdoc_changed,
        "a srcdoc change on an offscreen lazy iframe must not force-load / rebuild — it stays pending"
    );
    // The re-derive DID land: the live `IframeData` now carries `v2`, so the
    // deferred load will read the new resource (not the stale `v1`).
    assert_eq!(
        state
            .pipeline
            .dom
            .world()
            .get::<&elidex_ecs::IframeData>(f)
            .ok()
            .and_then(|d| d.srcdoc.clone()),
        Some("<p>v2</p>".into()),
        "the srcdoc attribute change must re-derive IframeData to v2 (read by the later lazy load)"
    );
    assert!(
        state.iframes.get(f).is_some(),
        "the initial blank remains registered: a lazy iframe must not force-load on a srcdoc change while offscreen"
    );
    assert!(
        is_lazy_pending(&state, f),
        "a lazy iframe must remain lazy-pending after a srcdoc change"
    );

    // And the lazy-visibility pass still keeps it pending post-re-defer.
    let loaded_after_change = iframe::check_lazy_iframes(&mut state);
    assert!(
        !loaded_after_change,
        "check_lazy_iframes must still not load the offscreen iframe after the srcdoc re-defer"
    );
    assert!(
        is_lazy_pending(&state, f),
        "an offscreen lazy iframe must remain pending after a srcdoc re-defer + lazy-visibility pass"
    );
}

#[test]
fn connected_iframe_append_loads() {
    let (mut state, _browser) = build_test_content_state("<body></body>", "");

    // Baseline positive control: a normal eager iframe appended into the
    // connected body loads immediately.
    let r = state.pipeline.eval_script(
        "globalThis.f = document.createElement('iframe');\
         f.srcdoc = '<p>loaded</p>';\
         document.body.appendChild(f);",
    );
    assert!(r.outcome.is_ok(), "setup JS failed: {:?}", r.error);

    let f = iframe_entity(&state);
    assert!(
        state.pipeline.dom.is_connected(f),
        "appended iframe should be connected"
    );

    let changed = iframe::rescan_iframes_by_diff(&mut state);
    assert!(changed, "a connected eager iframe must load on insertion");
    assert_eq!(
        state.iframes.len(),
        1,
        "a connected eager iframe must load on insertion"
    );
    assert!(state.iframes.get(f).is_some());
}

/// C3: an in-process iframe inherits the **parent's** device facts (dppx /
/// color-scheme) at build, not a 1×/Light default. Device facts are window/display
/// facts — the same for every browsing context on the output device — so a sub-frame
/// on a HiDPI/dark display must report the parent's `devicePixelRatio`/`matchMedia`,
/// unlike its viewport *size* (genuinely unknown until the parent lays out the box,
/// `#11-iframe-build-viewport`). Regression for the Codex C3 R1 finding: the iframe
/// build defaulted `DeviceFacts::default()` even when the parent bridge held the real
/// facts.
#[test]
fn iframe_inherits_parent_device_facts_at_build() {
    use elidex_css::media::ColorScheme;
    let (mut state, _browser) = build_test_content_state("<body></body>", "");

    // The parent acquires non-default device facts (e.g. a HiDPI dark display) — the
    // shell `SetDeviceFacts` arm writes them into the parent bridge before the iframe
    // is created.
    super::super::message_dispatch::handle_message_public(
        crate::ipc::BrowserToContent::SetDeviceFacts {
            color_scheme: ColorScheme::Dark,
            dppx: 2.0,
            facts_seq: 1,
            geometry: elidex_script_session::WindowGeometry::default(),
        },
        &mut state,
    );
    assert_eq!(
        state.pipeline.runtime.eval_f64("window.devicePixelRatio"),
        2.0
    );

    // Create + append an iframe, then load it (same path as `connected_iframe_append_loads`).
    let r = state.pipeline.eval_script(
        "globalThis.f = document.createElement('iframe');\
         f.srcdoc = '<p style=column-rule-width:0.5px>child</p>';\
         document.body.appendChild(f);",
    );
    assert!(r.outcome.is_ok(), "setup JS failed: {:?}", r.error);
    let f = iframe_entity(&state);
    let changed = iframe::rescan_iframes_by_diff(&mut state);
    assert!(changed, "the iframe must load on insertion");

    // The loaded in-process iframe's bridge reports the parent's facts, not 1×/Light.
    let entry = state.iframes.get_mut(f).expect("iframe must be loaded");
    let iframe::IframeHandle::InProcess(ip) = &mut entry.handle else {
        panic!("a same-origin srcdoc iframe loads in-process");
    };
    let child = ip.pipeline.dom.query_by_tag("p")[0];
    let width = ip
        .pipeline
        .dom
        .world()
        .get::<&elidex_plugin::ComputedStyle>(child)
        .unwrap()
        .column_rule_width;
    assert_eq!(width, 0.5);
    let iframe_runtime = &mut ip.pipeline.runtime;
    assert_eq!(
        iframe_runtime.eval_f64("window.devicePixelRatio"),
        2.0,
        "iframe must inherit the parent's dppx (was stuck at 1.0 — Codex C3 R1)"
    );
    assert_eq!(
        iframe_runtime
            .eval_string("matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light'"),
        "dark",
        "iframe must inherit the parent's prefers-color-scheme"
    );
}
