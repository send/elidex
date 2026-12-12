//! S5-4c — `window.open` drain wiring + named-target routing tests.
//!
//! Two invariants under test:
//!
//! - **Drain wiring (edge E4)**: both pumps drain the ordered `window.open`
//!   intent queue through the engine-agnostic session trait surface
//!   (`JsRuntime::take_pending_window_opens`), not the boa bridge, and route it
//!   via `route_window_opens` (one home, call order preserved). A gate-passed
//!   `_blank` open surfaces as `ContentToBrowser::OpenNewTab`; a sandbox-blocked
//!   open (boa's entry gate at `globals/window/mod.rs:359` blocks ALL of
//!   `window.open` without `allow-popups`) surfaces nothing — pinning the boa
//!   path end-to-end until the S5-6 flip.
//! - **Named-target MISS gating (edge E3)**: `route_window_opens` promotes
//!   a named-target MISS to a new tab **only** when the payload's call-time
//!   `aux_nav_allowed` snapshot permits (HTML §7.3.1.7 step 3 / step 8
//!   sandboxed auxiliary navigation); a HIT navigates the found iframe ungated
//!   (§7.4.2.4 step 2 — the descendant-only lookup makes the source an ancestor
//!   of the target). Since the boa path can only ever produce
//!   `aux_nav_allowed: true` (its entry gate blocks the sandboxed case
//!   upstream), the gate is exercised directly on synthesized payloads.
//!
//! Boa is the live shell engine until the S5-6 flip, so the oracle is the
//! `ContentToBrowser` channel (drain wiring) + the child document URL
//! (HIT navigate) — the same seams the S5-4b ordering tests observe.

use elidex_script_session::{HostDriver, NamedFrameNavigation, OpenTabRequest, WindowOpenIntent};

use elidex_navigation::DrainCoordinator;

use super::navigation::route_window_opens;
use super::test_support::{build_test_content_state, build_test_content_state_with_url};
use super::ContentState;
use crate::ipc::{BrowserToContent, ContentToBrowser, LocalChannel};

/// Wrap named-target navigations as ordered `window.open` intents (the shape
/// `route_window_opens` consumes).
fn named(navs: Vec<NamedFrameNavigation>) -> Vec<WindowOpenIntent> {
    navs.into_iter().map(WindowOpenIntent::NamedFrame).collect()
}

/// Collect every `OpenNewTab` URL currently queued on the browser channel end.
fn drain_open_new_tabs(
    browser: &LocalChannel<BrowserToContent, ContentToBrowser>,
) -> Vec<url::Url> {
    let mut urls = Vec::new();
    while let Ok(msg) = browser.try_recv() {
        if let ContentToBrowser::OpenNewTab(url) = msg {
            urls.push(url);
        }
    }
    urls
}

/// The `src` attribute currently on the single `<iframe>` entity.
fn iframe_src(state: &ContentState) -> Option<String> {
    let entity = (&mut state
        .pipeline
        .dom
        .world()
        .query::<(elidex_ecs::Entity, &elidex_ecs::IframeData)>())
        .into_iter()
        .next()
        .map(|(e, _)| e)?;
    state
        .pipeline
        .dom
        .world()
        .get::<&elidex_ecs::Attributes>(entity)
        .ok()
        .and_then(|a| {
            a.get("src")
                .map(|v| v.as_scalar().expect("scalar attribute fixture").to_owned())
        })
}

/// UNsandboxed `window.open(url, "_blank")` in an initial script → the drain
/// surfaces a `ContentToBrowser::OpenNewTab` (through the engine-agnostic
/// trait surface, not the boa bridge).
#[test]
fn window_open_blank_drains_to_open_new_tab() {
    let (mut state, browser) = build_test_content_state(
        "<script>window.open('https://example.com/', '_blank');</script>",
        "",
    );
    let outcome = DrainCoordinator::drain_synchronous_phase(&mut state);
    // A `_blank` popup opens ANOTHER context — it is applied (OpenNewTab below)
    // but does NOT count as an own-context action, so the drain reports
    // `own_context_action == false` (a co-located link's default navigation must
    // not be suppressed by the popup).
    assert!(
        !outcome.own_context_action,
        "a _blank popup is not an own-context navigation"
    );
    let tabs = drain_open_new_tabs(&browser);
    assert_eq!(
        tabs,
        vec![url::Url::parse("https://example.com/").unwrap()],
        "an unsandboxed _blank open must surface exactly one OpenNewTab"
    );
}

/// A sandboxed (`allow-scripts`, NO `allow-popups`) document's
/// `window.open(url, "_blank")` is blocked by boa's entry gate → nothing is
/// queued, so the drain surfaces no `OpenNewTab`. Pins the boa path end-to-end:
/// the sandbox verdict is enforced at the enqueue chokepoint, not the drain.
#[test]
fn sandboxed_window_open_blank_surfaces_no_open_new_tab() {
    let (mut state, browser) = build_test_content_state("", "");
    // Install allow-scripts (so the script runs) WITHOUT allow-popups.
    state
        .pipeline
        .runtime
        .set_sandbox_flags(elidex_plugin::parse_sandboxing_directive("allow-scripts"));
    let _ = state
        .pipeline
        .runtime
        .vm()
        .eval("window.open('https://example.com/', '_blank');");
    let outcome = DrainCoordinator::drain_synchronous_phase(&mut state);
    assert!(
        !outcome.own_context_action,
        "a sandbox-blocked open queues nothing, so the drain reports no own-context action"
    );
    assert!(
        drain_open_new_tabs(&browser).is_empty(),
        "a sandboxed no-allow-popups open must not surface an OpenNewTab"
    );
}

/// Named-target MISS with `aux_nav_allowed: false` → dropped silently (HTML
/// §7.3.1.7 step 8 sandboxed auxiliary navigation): no `OpenNewTab`. This is
/// the sandbox bypass the slice closes — the pre-S5-4c shell promoted every
/// miss unconditionally.
#[test]
fn named_miss_without_aux_nav_grant_drops_silently() {
    let (mut state, browser) = build_test_content_state("<div>no iframe here</div>", "");
    route_window_opens(
        &mut state,
        named(vec![NamedFrameNavigation {
            name: "nonexistent".to_string(),
            url: Some("https://example.com/".to_string()),
            aux_nav_allowed: false,
        }]),
    );
    assert!(
        drain_open_new_tabs(&browser).is_empty(),
        "a named MISS without an aux-nav grant must not promote to a new tab"
    );
}

/// Named-target MISS with `aux_nav_allowed: true` → promoted to a new tab.
#[test]
fn named_miss_with_aux_nav_grant_promotes_to_open_new_tab() {
    let (mut state, browser) = build_test_content_state("<div>no iframe here</div>", "");
    route_window_opens(
        &mut state,
        named(vec![NamedFrameNavigation {
            name: "nonexistent".to_string(),
            url: Some("https://example.com/".to_string()),
            aux_nav_allowed: true,
        }]),
    );
    assert_eq!(
        drain_open_new_tabs(&browser),
        vec![url::Url::parse("https://example.com/").unwrap()],
        "a named MISS with an aux-nav grant promotes to exactly one OpenNewTab"
    );
}

#[test]
fn detached_named_frame_allows_auxiliary_navigation() {
    check_named_frame_connection(false, false);
}

#[test]
fn reattached_named_frame_after_registry_cleanup_receives_navigation() {
    check_named_frame_connection(true, true);
}

#[test]
fn same_turn_detach_and_reattach_routes_to_new_named_frame() {
    check_named_frame_connection(true, false);
}

fn check_named_frame_connection(reconnect: bool, cleanup: bool) {
    let base = super::test_support::base();
    let target = base.join("destination").unwrap();
    let (mut state, browser) = build_test_content_state_with_url(
        "<iframe name='child' loading='lazy' src='/pending'></iframe>",
        base,
    );
    super::test_support::serve_page(&mut state, &target, "<div id='destination'></div>");
    let frame = state.pipeline.dom.query_by_tag("iframe")[0];
    let original = super::test_support::in_process_entry(&state)
        .pipeline
        .generation;
    let parent = state.pipeline.dom.get_parent(frame).unwrap();
    assert!(state.pipeline.dom.remove_child(parent, frame));
    if cleanup {
        assert!(super::iframe::rescan_iframes_by_diff(&mut state));
    }
    if reconnect {
        // The chosen URL also supersedes the container's authored srcdoc.
        state
            .pipeline
            .dom
            .set_attribute(frame, "srcdoc", "<p>pending</p>");
        assert!(state.pipeline.dom.append_child(parent, frame));
    }
    let result = state
        .pipeline
        .eval_script(&format!("window.open('{target}', 'child')"));
    assert!(result.error.is_none());
    let intents = state.pipeline.runtime.take_pending_window_opens();
    let outcome = route_window_opens(&mut state, intents);
    assert_eq!(outcome.navigated_iframe, reconnect);
    let tabs = drain_open_new_tabs(&browser);
    if !reconnect {
        assert_eq!(tabs, vec![target]);
        assert!(state
            .pipeline
            .network_handle
            .drain_recorded_requests()
            .is_empty());
        return;
    }
    assert!(tabs.is_empty());
    let child = &super::test_support::in_process_entry(&state).pipeline;
    assert_ne!(child.generation, original);
    assert_eq!(child.url.as_ref(), Some(&target));
    assert!(child
        .dom
        .find_by_id(child.document, "destination")
        .is_some());
    assert!(state
        .iframes
        .get(frame)
        .unwrap()
        .is_current(&state.pipeline.dom, frame));
    assert!(!super::iframe::rescan_iframes_by_diff(&mut state));
    assert_eq!(
        state
            .pipeline
            .network_handle
            .drain_recorded_requests()
            .len(),
        1
    );
}

#[test]
fn reinserting_named_child_loads_the_authored_src_again() {
    let base = super::test_support::base();
    let original = base.join("original").unwrap();
    let explicit = base.join("next").unwrap();
    let (mut state, _browser) = build_test_content_state_with_url(
        "<iframe name='child' src='/original' loading='lazy'></iframe>",
        base,
    );
    let frame = state.pipeline.dom.query_by_tag("iframe")[0];
    let parent = state.pipeline.dom.get_parent(frame).unwrap();
    assert!(state.pipeline.dom.remove_child(parent, frame));
    assert!(state.pipeline.dom.append_child(parent, frame));
    super::test_support::serve_page(&mut state, &explicit, "<div>next</div>");
    let result = state.pipeline.eval_script("window.open('/next','child')");
    assert!(result.error.is_none());
    let intents = state.pipeline.runtime.take_pending_window_opens();
    assert!(route_window_opens(&mut state, intents).navigated_iframe);
    assert_eq!(
        super::test_support::in_process_entry(&state)
            .pipeline
            .url
            .as_ref(),
        Some(&explicit)
    );
    assert_eq!(iframe_src(&state).as_deref(), Some("/original"));
    super::test_support::serve_page(&mut state, &original, "<div>original</div>");
    assert!(state.pipeline.dom.remove_child(parent, frame));
    state.pipeline.dom.set_attribute(frame, "loading", "eager");
    assert!(state.pipeline.dom.append_child(parent, frame));
    assert!(super::iframe::rescan_iframes_by_diff(&mut state));
    assert_eq!(
        super::test_support::in_process_entry(&state)
            .pipeline
            .url
            .as_ref(),
        Some(&original)
    );
    assert_eq!(
        state
            .pipeline
            .network_handle
            .drain_recorded_requests()
            .len(),
        1
    );
}

/// Named-target HIT stays ungated even with `aux_nav_allowed: false`: the found
/// child navigable loads the explicit URL and NO `OpenNewTab` is
/// sent. The descendant-only `find_iframe_by_name` makes the source an ancestor
/// of the target, discharging §7.4.2.4 step 2 unconditionally.
#[test]
fn named_hit_navigates_iframe_ungated() {
    let (mut state, browser) = build_test_content_state_with_url(
        r#"<iframe name="child" srcdoc="<p>child</p>"></iframe>"#,
        url::Url::parse("https://parent.example/").unwrap(),
    );
    route_window_opens(
        &mut state,
        named(vec![NamedFrameNavigation {
            name: "child".to_string(),
            url: Some("about:blank#next".to_string()),
            aux_nav_allowed: false,
        }]),
    );
    assert!(
        drain_open_new_tabs(&browser).is_empty(),
        "a named HIT navigates the iframe, never promotes to a new tab"
    );
    assert_eq!(
        super::test_support::in_process_entry(&state)
            .pipeline
            .url
            .as_ref()
            .unwrap()
            .as_str(),
        "about:blank#next"
    );
    assert_eq!(iframe_src(&state), None);
}

/// Async-pump drain symmetry (edge E4, Codex R1): the async `run_event_loop`
/// pump must drain the NAMED `window.open` intents too, not only `_blank`.
/// A named-target open queued outside an input turn (timer / postMessage)
/// would otherwise stall forever. Drive the async pump's drain — take the
/// runtime's ordered window.open queue and route it — with a named nav
/// enqueued on the runtime back-channel → the matching iframe is navigated
/// (HIT), and `route_window_opens` reports `true` (re-render needed). Before
/// the R1 fix the async pump never drained this channel, so the enqueued nav
/// was silently stranded.
#[test]
fn async_pump_drains_named_window_open_channel() {
    let (mut state, browser) = build_test_content_state_with_url(
        r#"<iframe name="child" srcdoc="<p>child</p>"></iframe>"#,
        url::Url::parse("https://parent.example/").unwrap(),
    );
    // Enqueue a named open on the runtime back-channel (what a timer-driven
    // `window.open('/x', 'child')` produces), then run ONLY the async pump's
    // drain — no `process_pending_actions` (the input-driven path).
    let _ = state
        .pipeline
        .runtime
        .vm()
        .eval("window.open('about:blank#next', 'child');");
    let intents = state.pipeline.runtime.take_pending_window_opens();
    let outcome = route_window_opens(&mut state, intents);
    assert!(
        outcome.navigated_iframe,
        "a named HIT re-navigates an iframe → re-render"
    );
    assert!(outcome.any_effect, "a named HIT is a real effect");
    assert!(
        drain_open_new_tabs(&browser).is_empty(),
        "a named HIT navigates the iframe, never promotes to a new tab"
    );
    assert_eq!(
        super::test_support::in_process_entry(&state)
            .pipeline
            .url
            .as_ref()
            .unwrap()
            .as_str(),
        "about:blank#next"
    );
    assert_eq!(iframe_src(&state), None);
}

/// Codex R5-F1: a batch whose every intent is a dropped no-op (a sandbox-blocked
/// named MISS) reports `any_effect == false`, so `process_pending_actions` does
/// not claim an action and a caller's default (a link's `<a href>` navigation)
/// is not suppressed by a `window.open` that did nothing.
#[test]
fn route_window_opens_reports_no_effect_for_dropped_noop() {
    let (mut state, browser) = build_test_content_state("<div>no iframe here</div>", "");
    let outcome = route_window_opens(
        &mut state,
        named(vec![NamedFrameNavigation {
            name: "missing".to_string(),
            url: Some("https://x.example/".to_string()),
            aux_nav_allowed: false,
        }]),
    );
    assert!(
        !outcome.any_effect,
        "a sandbox-blocked MISS is dropped — not a real effect"
    );
    assert!(!outcome.navigated_iframe);
    assert!(drain_open_new_tabs(&browser).is_empty());
}

/// Codex R5-F3: a `javascript:` / `vbscript:` `window.open` URL is blocked by the
/// shell navigation chokepoint (`resolve_nav_url`), NOT forwarded as an
/// `OpenNewTab` — the same scheme filter link / location navigation applies.
#[test]
fn route_window_opens_blocks_javascript_scheme_popup() {
    let (mut state, browser) = build_test_content_state("<div>doc</div>", "");
    let outcome = route_window_opens(
        &mut state,
        vec![WindowOpenIntent::Popup(OpenTabRequest {
            url: "javascript:alert(1)".to_string(),
        })],
    );
    assert!(
        !outcome.any_effect,
        "a blocked-scheme popup produces no OpenNewTab"
    );
    assert!(
        drain_open_new_tabs(&browser).is_empty(),
        "javascript: must never reach the browser as a new tab"
    );
}

/// Codex R5-F2: a same-turn `_blank` popup + own-context (`_self` / `location`)
/// navigation must BOTH surface. Phase 1a drains the (non-destructive) window.open
/// queue BEFORE the Phase-1c pipeline-replacing navigation, so the popup is not
/// stranded on the old pipeline's runtime. Drives the back-channels directly (a
/// `_blank` open + a `_self`-style pending navigation to a `data:` URL — inline,
/// no network) and asserts the popup's `OpenNewTab` still fires. Before the fix,
/// the navigation was drained first and replaced the pipeline, losing the popup.
#[test]
fn window_open_popup_survives_same_turn_self_navigation() {
    let (mut state, browser) = build_test_content_state("<div>doc</div>", "");
    let _ = state.pipeline.runtime.vm().eval(
        "window.open('https://popup.example/', '_blank'); \
         location.assign('data:text/html,<p>next</p>');",
    );
    let outcome = DrainCoordinator::drain_synchronous_phase(&mut state);
    assert!(
        outcome.own_context_action,
        "the own-context _self navigation is reported as an own-context action"
    );
    assert_eq!(
        drain_open_new_tabs(&browser),
        vec![url::Url::parse("https://popup.example/").unwrap()],
        "the _blank popup must open even though a same-turn _self navigation ran"
    );
}

/// Global ordering (Codex R2): a named-MISS and a `_blank` popup interleaved
/// on the ordered intent queue route their `OpenNewTab`s in QUEUE order — the
/// shell preserves whatever call order the engine recorded. A named MISS
/// (promoted) followed by a popup must open /first then /second, not reversed.
#[test]
fn route_window_opens_preserves_intent_order_across_popup_and_named() {
    let (mut state, browser) = build_test_content_state("<div>no iframe here</div>", "");
    route_window_opens(
        &mut state,
        vec![
            WindowOpenIntent::NamedFrame(NamedFrameNavigation {
                name: "missing".to_string(),
                url: Some("https://first.example/".to_string()),
                aux_nav_allowed: true,
            }),
            WindowOpenIntent::Popup(OpenTabRequest {
                url: "https://second.example/".to_string(),
            }),
        ],
    );
    assert_eq!(
        drain_open_new_tabs(&browser),
        vec![
            url::Url::parse("https://first.example/").unwrap(),
            url::Url::parse("https://second.example/").unwrap(),
        ],
        "OpenNewTab order must match intent (call) order — named MISS before popup"
    );
}

/// Empty-url named MISS (`url: None`) → new navigable defaulting to
/// about:blank (§7.2.2.1 step 15.3), gated on the aux-nav grant.
#[test]
fn named_miss_empty_url_promotes_to_about_blank_tab() {
    let (mut state, browser) = build_test_content_state("<div>no iframe here</div>", "");
    route_window_opens(
        &mut state,
        named(vec![NamedFrameNavigation {
            name: "nonexistent".to_string(),
            url: None,
            aux_nav_allowed: true,
        }]),
    );
    assert_eq!(
        drain_open_new_tabs(&browser),
        vec![url::Url::parse("about:blank").unwrap()],
        "an empty-url named MISS opens an about:blank tab (new-navigable default)"
    );
}

/// Empty-url named HIT (`url: None`) → NO-OP: §7.2.2.1 step 16.1 navigates an
/// existing navigable only for a non-null urlRecord, so the found iframe is
/// left untouched (its `src` unchanged) and no tab opens.
#[test]
fn named_hit_empty_url_is_a_noop() {
    let (mut state, browser) = build_test_content_state_with_url(
        r#"<iframe name="child" srcdoc="<p>child</p>"></iframe>"#,
        url::Url::parse("https://parent.example/").unwrap(),
    );
    let src_before = iframe_src(&state);
    route_window_opens(
        &mut state,
        named(vec![NamedFrameNavigation {
            name: "child".to_string(),
            url: None,
            aux_nav_allowed: true,
        }]),
    );
    assert!(drain_open_new_tabs(&browser).is_empty());
    assert_eq!(
        iframe_src(&state),
        src_before,
        "an empty-url named HIT is a no-op — the existing iframe is not navigated"
    );
}

/// Link-target top-navigation re-key (edge E3, §4.3.3): the shell's
/// `event_handlers.rs` `_top`/`_parent` link-click gate is re-keyed onto
/// `elidex_plugin::sandbox::top_navigation_allowed(flags, true)` — a click IS a
/// user gesture, so `activation = true`. This delivers the 2-flag fidelity: a
/// sandboxed iframe with ONLY `allow-top-navigation-by-user-activation`
/// permits a `_top` click (whereas the pre-S5-4c raw single-flag test
/// would have blocked it), while a sandbox
/// with no top-nav token blocks it.
///
/// **Harness gap**: there is no shell click-simulation harness for a real
/// `<a target="_top">` click (blocked vs allowed both terminate in
/// `send_display_list`, indistinguishable on the channel), so this pins the
/// exact predicate decision the re-keyed site makes. Full end-to-end click
/// coverage lands with a click harness (noted in the S5-4c report).
#[test]
fn link_top_nav_rekey_honours_user_activation_flag() {
    use elidex_plugin::{parse_sandboxing_directive, SandboxingFlagSet};
    // The re-keyed shell site passes activation=true (a click is a gesture).
    assert!(
        elidex_plugin::sandbox::top_navigation_allowed(
            parse_sandboxing_directive("allow-top-navigation-by-user-activation"),
            true,
        ),
        "allow-top-navigation-by-user-activation must permit a _top link CLICK (activation=true)"
    );
    assert!(
        !elidex_plugin::sandbox::top_navigation_allowed(SandboxingFlagSet::all_represented(), true),
        "a sandbox with no top-nav token blocks a _top link click"
    );
}
