//! Viewport / content-area placement coverage for the content thread — the
//! producer→consumer `SetViewport` **and** `SetDeviceFacts` paths (`@media` flip,
//! `resize`-listener MQL freshness, device-fact delivery) and the single-builder
//! geometry invariant. Split out of `content_tests` (the catch-all content module)
//! to keep each test file focused (axes.md Axis 5).
//!
//! **>1000-line note** (C3 device-fact tests pushed this past 1000): kept as one
//! file — a **cohesive unit** (CLAUDE.md "1000-line debt = touch-time split":
//! 一枚岩の cohesive unit は対象外). Every test here exercises the single `ViewportCell`
//! → content delivery mechanism; the size-path and device-fact tests share infra and
//! the atomic-delivery test (`atomic_size_and_facts_delivery_*`) deliberately **spans
//! both** (size + facts in one `SetViewport`), so a size-vs-facts split would cut a
//! test in half — no clean scenario seam. If a future slice grows it materially, the
//! seam to revisit is size-delivery vs device-fact-delivery (with the atomic test on
//! the device-fact side); a split would then be a standalone prereq commit, not
//! bundled into a feature PR.

use super::test_support::{
    build_test_content_state, probe_attr, spawn_test_content, spawn_test_content_sized,
    test_network,
};
use crate::ipc::{self, BrowserToContent, ContentToBrowser};
use std::time::Duration;

/// A `SetViewport` that crosses an `@media (max-width: 900px)` boundary flips
/// the cascade so the div recolors — the carry-forward content test exercising
/// the producer→consumer viewport path end-to-end (the reordered `SetViewport`
/// consumer arm still re-evaluates media queries + restyles).
#[test]
fn content_thread_setviewport_flips_width_media_query() {
    let (browser, content) = ipc::channel_pair::<BrowserToContent, ContentToBrowser>();
    let (nh, jar, _np) = test_network();
    let handle = spawn_test_content(
        content,
        nh,
        jar,
        "<div id=\"box\">Box</div>".to_string(),
        "div { display: block; width: 100px; height: 100px; background-color: blue; }\
         @media (max-width: 900px) { div { background-color: red; } }"
            .to_string(),
    );

    let has_red = |dl: &elidex_render::DisplayList| {
        dl.ungrouped_items().any(|item| {
            matches!(
                item,
                elidex_render::DisplayItem::SolidRect { color, .. }
                    if *color == elidex_plugin::CssColor::rgb(255, 0, 0)
            )
        })
    };

    // Initial frame at the 1024px default viewport → @media does not match → blue.
    let ContentToBrowser::DisplayListReady(initial) =
        browser.recv_timeout(Duration::from_secs(5)).unwrap()
    else {
        panic!("expected initial DisplayListReady");
    };
    assert!(
        !has_red(&initial),
        "default 1024px viewport must NOT match @media (max-width: 900px)"
    );

    // Resize to 800px wide → @media (max-width: 900px) now matches → red. `seq: 1`
    // clears the build's high-water mark (0).
    browser
        .send(BrowserToContent::SetViewport {
            width: 800.0,
            height: 600.0,
            seq: 1,
            // Neutral facts (match the bridge default) at facts_seq 0 — a no-op for these
            // size-focused tests (the facts_seq guard drops 0 ≤ build mark 0).
            color_scheme: elidex_css::media::ColorScheme::Light,
            dppx: 1.0,
            facts_seq: 0,
        })
        .unwrap();
    let ContentToBrowser::DisplayListReady(resized) =
        browser.recv_timeout(Duration::from_secs(5)).unwrap()
    else {
        panic!("expected post-resize DisplayListReady");
    };
    assert!(
        has_red(&resized),
        "800px viewport must match @media (max-width: 900px) → red div"
    );

    browser.send(BrowserToContent::Shutdown).unwrap();
    handle.join().unwrap();
}

/// C1 — a content thread spawned at a non-default viewport lays out its **first**
/// frame at that size, *before* any `SetViewport` arrives (the construction-input
/// "born at the real size" invariant: spawn → `content_thread_main` builds the
/// cascade/layout at the passed viewport). At 640px wide the
/// `@media (max-width: 900px)` already matches, so the initial `DisplayListReady`
/// is red without any resize — pre-C1 (build at the 1024px default) it would be
/// blue.
#[test]
fn content_thread_first_frame_at_spawn_viewport() {
    let (browser, content) = ipc::channel_pair::<BrowserToContent, ContentToBrowser>();
    let (nh, jar, _np) = test_network();
    let handle = crate::content::spawn_content_thread(
        content,
        nh,
        jar,
        super::test_support::test_web_storage(),
        "<div id=\"box\">Box</div>".to_string(),
        "div { display: block; width: 100px; height: 100px; background-color: blue; }\
         @media (max-width: 900px) { div { background-color: red; } }"
            .to_string(),
        crate::ipc::ViewportCell::new(elidex_plugin::Size::new(640.0, 480.0)),
        Box::new(|| {}),
    );

    let has_red = |dl: &elidex_render::DisplayList| {
        dl.ungrouped_items().any(|item| {
            matches!(
                item,
                elidex_render::DisplayItem::SolidRect { color, .. }
                    if *color == elidex_plugin::CssColor::rgb(255, 0, 0)
            )
        })
    };

    let ContentToBrowser::DisplayListReady(initial) =
        browser.recv_timeout(Duration::from_secs(5)).unwrap()
    else {
        panic!("expected initial DisplayListReady");
    };
    assert!(
        has_red(&initial),
        "C1: first frame must lay out at the spawn viewport (640px), matching \
         @media (max-width: 900px) — without any SetViewport"
    );

    browser.send(BrowserToContent::Shutdown).unwrap();
    handle.join().unwrap();
}

/// A `resize` listener that reads a pre-existing `MediaQueryList`'s `matches`
/// must see the **post-resize** value (CSSOM View: the `matches` getter returns
/// the *current* matches state). The `SetViewport` consumer refreshes the MQL
/// cache **before** dispatching `resize`, so `mql.matches` read inside the
/// listener is already current; the MQL `change` *events* still fire after
/// `resize` (§8.1.7.3 step 8 < step 10). Regression for the
/// cache-refresh-before-resize ordering.
///
/// The query is `(min-width: 900px)` and the resize grows the viewport across
/// that boundary: the content thread is spawned at an explicit **800 px**
/// viewport (C1 seeds the JS bridge from the spawn viewport in
/// `run_scripts_and_finalize`, so the DEFAULT 1024 px spawn would start
/// `mql.matches` already `true` and erase the threshold crossing), so at script
/// time `mql.matches` is **false** (`800 < 900`). Resizing to 1000 px must flip
/// the cached state to **true** before the listener runs. The listener recolors
/// the box from that read alone
/// (no `@media` cascade, no MQL `change` event) — `red` ⇒ the listener saw the
/// fresh `true`; `lime` ⇒ it ran but read the **stale** cached `false` (the bug);
/// `blue` ⇒ the listener never ran. (A `max-width` query the other way is
/// already `true` at the 800 px default and cannot detect staleness.)
#[test]
fn content_thread_resize_listener_sees_fresh_matchmedia() {
    let (browser, content) = ipc::channel_pair::<BrowserToContent, ContentToBrowser>();
    let (nh, jar, _np) = test_network();
    // Spawn below the 900 px threshold so the resize to 1000 px crosses it (C1
    // seeds the bridge from the spawn viewport, so the DEFAULT 1024 px would
    // start `mql.matches` true and defeat this regression).
    let handle = spawn_test_content_sized(
        content,
        nh,
        jar,
        "<div id=\"box\">Box</div>\
         <script>\
           var mql = matchMedia('(min-width: 900px)');\
           window.addEventListener('resize', function() {\
             if (mql.matches) {\
               document.getElementById('box').style.setProperty('background-color', 'red');\
             } else {\
               document.getElementById('box').style.setProperty('background-color', 'lime');\
             }\
           });\
         </script>"
            .to_string(),
        "div { display: block; width: 100px; height: 100px; background-color: blue; }".to_string(),
        elidex_plugin::Size::new(800.0, 600.0),
    );

    let has_color = |dl: &elidex_render::DisplayList, c: elidex_plugin::CssColor| {
        dl.ungrouped_items().any(|item| {
            matches!(item, elidex_render::DisplayItem::SolidRect { color, .. } if *color == c)
        })
    };
    let red = elidex_plugin::CssColor::rgb(255, 0, 0);
    let lime = elidex_plugin::CssColor::rgb(0, 255, 0);

    // Initial frame: `min-width: 900px` is false at the 800 px spawn viewport and
    // the listener has not run → box is its blue default (neither red nor lime).
    let ContentToBrowser::DisplayListReady(initial) =
        browser.recv_timeout(Duration::from_secs(5)).unwrap()
    else {
        panic!("expected initial DisplayListReady");
    };
    assert!(
        !has_color(&initial, red) && !has_color(&initial, lime),
        "box must start blue (listener not yet run)"
    );

    // Grow to 1000 px (crosses min-width: 900): during the resize listener
    // `mql.matches` must already be true (cache refreshed before dispatch) → red.
    // `seq: 1` clears the build's high-water mark (0).
    browser
        .send(BrowserToContent::SetViewport {
            width: 1000.0,
            height: 600.0,
            seq: 1,
            // Neutral facts (match the bridge default) at facts_seq 0 — a no-op for these
            // size-focused tests (the facts_seq guard drops 0 ≤ build mark 0).
            color_scheme: elidex_css::media::ColorScheme::Light,
            dppx: 1.0,
            facts_seq: 0,
        })
        .unwrap();
    let ContentToBrowser::DisplayListReady(resized) =
        browser.recv_timeout(Duration::from_secs(5)).unwrap()
    else {
        panic!("expected post-resize DisplayListReady");
    };
    assert!(
        has_color(&resized, red),
        "resize listener read stale mql.matches (cache not refreshed before resize dispatch): \
         box is {}",
        if has_color(&resized, lime) {
            "lime (stale false)"
        } else {
            "blue (listener did not run)"
        }
    );

    browser.send(BrowserToContent::Shutdown).unwrap();
    handle.join().unwrap();
}

/// Idempotent viewport delivery (CSSOM View §13.1 "run the resize steps"
/// `#document-run-the-resize-steps` step 1): a `SetViewport` whose size equals the
/// content thread's current viewport must **not** fire `resize`, re-evaluate media
/// queries, or repaint. This is the invariant that lets C1's `broadcast_viewport`
/// fan the cached size to every tab on `resumed` unconditionally — the
/// just-spawned initial tab, already born at that size, drops the redundant
/// delivery instead of dispatching a spurious `resize`/double-painting.
///
/// A `resize` listener paints the box red. After the initial frame (blue) we send
/// a **same-size** `SetViewport` (must no-op) followed by a `VisibilityChanged`
/// fence (always produces a frame): a blue fenced frame ⇒ the same-size delivery
/// did not fire `resize`. A later **changed-size** `SetViewport` then flips the
/// box red, proving genuine resizes still fire.
#[test]
fn content_thread_same_size_setviewport_is_idempotent() {
    let (browser, content) = ipc::channel_pair::<BrowserToContent, ContentToBrowser>();
    let (nh, jar, _np) = test_network();
    let handle = spawn_test_content_sized(
        content,
        nh,
        jar,
        "<div id=\"box\">Box</div>\
         <script>\
           window.addEventListener('resize', function() {\
             document.getElementById('box').style.setProperty('background-color', 'red');\
           });\
         </script>"
            .to_string(),
        "div { display: block; width: 100px; height: 100px; background-color: blue; }".to_string(),
        elidex_plugin::Size::new(800.0, 600.0),
    );

    let has_color = |dl: &elidex_render::DisplayList, c: elidex_plugin::CssColor| {
        dl.ungrouped_items().any(|item| {
            matches!(item, elidex_render::DisplayItem::SolidRect { color, .. } if *color == c)
        })
    };
    let red = elidex_plugin::CssColor::rgb(255, 0, 0);

    // Initial frame: the listener has not run → box is its blue default.
    let ContentToBrowser::DisplayListReady(initial) =
        browser.recv_timeout(Duration::from_secs(5)).unwrap()
    else {
        panic!("expected initial DisplayListReady");
    };
    assert!(
        !has_color(&initial, red),
        "box must start blue (listener not yet run)"
    );

    // Same-size `SetViewport` must NOT fire `resize` (§13.1) — a fresh `seq: 1`
    // (> the build's mark 0) clears the *staleness* guard, so it is the *value*
    // guard under test that drops it. The following `VisibilityChanged` is a fence
    // that always produces a frame; processed in order, it follows the no-op
    // SetViewport, so the first frame received is still blue. Had the same-size
    // delivery fired `resize`, its (red) frame would be received first instead.
    browser
        .send(BrowserToContent::SetViewport {
            width: 800.0,
            height: 600.0,
            seq: 1,
            // Neutral facts (match the bridge default) at facts_seq 0 — a no-op for these
            // size-focused tests (the facts_seq guard drops 0 ≤ build mark 0).
            color_scheme: elidex_css::media::ColorScheme::Light,
            dppx: 1.0,
            facts_seq: 0,
        })
        .unwrap();
    browser
        .send(BrowserToContent::VisibilityChanged { visible: true })
        .unwrap();
    let ContentToBrowser::DisplayListReady(fenced) =
        browser.recv_timeout(Duration::from_secs(5)).unwrap()
    else {
        panic!("expected fenced DisplayListReady");
    };
    assert!(
        !has_color(&fenced, red),
        "same-size SetViewport fired a spurious resize (box went red before any size change)"
    );

    // A genuine size change still fires `resize` → box red. `seq: 2` (> the prior
    // delivery's 1) clears the staleness guard so the changed size applies.
    browser
        .send(BrowserToContent::SetViewport {
            width: 1000.0,
            height: 600.0,
            seq: 2,
            color_scheme: elidex_css::media::ColorScheme::Light,
            dppx: 1.0,
            facts_seq: 0,
        })
        .unwrap();
    let ContentToBrowser::DisplayListReady(resized) =
        browser.recv_timeout(Duration::from_secs(5)).unwrap()
    else {
        panic!("expected post-resize DisplayListReady");
    };
    assert!(
        has_color(&resized, red),
        "changed-size SetViewport must fire resize (box stayed blue — resize not dispatched)"
    );

    browser.send(BrowserToContent::Shutdown).unwrap();
    handle.join().unwrap();
}

/// The build reads the **latest published** cell value, not the seed (the
/// pull-source invariant, plan-memo §2.1). Construct a cell seeded at 1024 px
/// (`@media (max-width: 900px)` does *not* match → blue), then publish 640 px, dark and 1.2 dppx
/// (matches → red) **before** spawning. The first frame is red ⇒ the build read the
/// published size and device facts from the cell; a stale-snapshot build at the 1024 px seed would
/// be blue. This is the deterministic stand-in for "a resize landed during the
/// blocking load" — the publish-before-read ordering is forced on the test thread.
#[test]
fn content_thread_builds_at_latest_published_cell_size() {
    let (browser, content) = ipc::channel_pair::<BrowserToContent, ContentToBrowser>();
    let (nh, jar, _np) = test_network();

    // Seed at 1024 px (no @media match), then publish 640 px (matches) before spawn.
    // 640 ≠ 1024 → `publish_device_state` bumps to seq 1.
    let cell = crate::ipc::ViewportCell::new(elidex_plugin::Size::new(1024.0, 768.0));
    assert!(
        cell.publish_device_state(
            elidex_plugin::Size::new(640.0, 480.0),
            crate::ipc::DeviceFacts {
                dppx: 1.2,
                color_scheme: elidex_css::media::ColorScheme::Dark,
                ..Default::default()
            },
        )
        .size_changed
    );

    let handle = crate::content::spawn_content_thread(
        content,
        nh,
        jar,
        super::test_support::test_web_storage(),
        "<div id=\"box\">Box</div>".to_string(),
        "div { display: block; width: 100px; height: 100px; background-color: blue; }\
         @media (max-width: 900px) and (prefers-color-scheme: dark) and (resolution: 1.2dppx) { div { background-color: red; } }"
            .to_string(),
        cell,
        Box::new(|| {}),
    );

    let has_red = |dl: &elidex_render::DisplayList| {
        dl.ungrouped_items().any(|item| {
            matches!(
                item,
                elidex_render::DisplayItem::SolidRect { color, .. }
                    if *color == elidex_plugin::CssColor::rgb(255, 0, 0)
            )
        })
    };

    let ContentToBrowser::DisplayListReady(initial) =
        browser.recv_timeout(Duration::from_secs(5)).unwrap()
    else {
        panic!("expected initial DisplayListReady");
    };
    assert!(
        has_red(&initial),
        "first paint must use the published 640px, dark, 1.2dppx snapshot"
    );

    browser.send(BrowserToContent::Shutdown).unwrap();
    handle.join().unwrap();
}

/// A `SetViewport` whose `seq` is `≤` the seq the document **built** at is dropped
/// as stale — the cell-read build already absorbed that resize, so re-applying it
/// would flash the document backward (plan-memo §2.3 staleness guard). Publish once
/// (cell seq 1) before spawning, so the build's high-water mark is 1. A
/// `SetViewport(changed size, seq: 1)` — the canonical resume-time re-delivery of
/// the seq the build consumed — must NOT fire `resize`, even though the *size*
/// differs. A `VisibilityChanged` fence (always a frame) then proves the dropped
/// delivery left the box blue; a later `seq: 2` proves genuine newer resizes apply.
#[test]
fn content_thread_drops_stale_seq_viewport() {
    let (browser, content) = ipc::channel_pair::<BrowserToContent, ContentToBrowser>();
    let (nh, jar, _np) = test_network();

    // Reach cell (800px, seq 1) via a *real* size change: seed at 640px, then
    // `publish_device_state(800px)`. A same-size publish no longer bumps seq (C2), so
    // the pre-C2 seed-then-republish-same-size trick would leave seq 0; the build must
    // read 800px at seq 1 for the stale-seq drop asserted below.
    let cell = crate::ipc::ViewportCell::new(elidex_plugin::Size::new(640.0, 480.0));
    assert!(
        cell.publish_device_state(
            elidex_plugin::Size::new(800.0, 600.0),
            crate::ipc::DeviceFacts::default(),
        )
        .size_changed
    );

    let handle = crate::content::spawn_content_thread(
        content,
        nh,
        jar,
        super::test_support::test_web_storage(),
        "<div id=\"box\">Box</div>\
         <script>\
           window.addEventListener('resize', function() {\
             document.getElementById('box').style.setProperty('background-color', 'red');\
           });\
         </script>"
            .to_string(),
        "div { display: block; width: 100px; height: 100px; background-color: blue; }".to_string(),
        cell,
        Box::new(|| {}),
    );

    let has_red = |dl: &elidex_render::DisplayList| {
        dl.ungrouped_items().any(|item| {
            matches!(
                item,
                elidex_render::DisplayItem::SolidRect { color, .. }
                    if *color == elidex_plugin::CssColor::rgb(255, 0, 0)
            )
        })
    };

    // Initial frame: listener not yet run → blue.
    let ContentToBrowser::DisplayListReady(initial) =
        browser.recv_timeout(Duration::from_secs(5)).unwrap()
    else {
        panic!("expected initial DisplayListReady");
    };
    assert!(
        !has_red(&initial),
        "box must start blue (listener not yet run)"
    );

    // Stale `seq: 1` (== the build mark) with a CHANGED size must be dropped — no
    // resize. The `VisibilityChanged` fence follows in FIFO order and always frames;
    // a blue fenced frame ⇒ the stale delivery fired no `resize`.
    browser
        .send(BrowserToContent::SetViewport {
            width: 1200.0,
            height: 600.0,
            seq: 1,
            // Neutral facts (match the bridge default) at facts_seq 0 — a no-op for these
            // size-focused tests (the facts_seq guard drops 0 ≤ build mark 0).
            color_scheme: elidex_css::media::ColorScheme::Light,
            dppx: 1.0,
            facts_seq: 0,
        })
        .unwrap();
    browser
        .send(BrowserToContent::VisibilityChanged { visible: true })
        .unwrap();
    let ContentToBrowser::DisplayListReady(fenced) =
        browser.recv_timeout(Duration::from_secs(5)).unwrap()
    else {
        panic!("expected fenced DisplayListReady");
    };
    assert!(
        !has_red(&fenced),
        "stale-seq SetViewport (seq ≤ build mark) fired a spurious resize / backward flash"
    );

    // A genuinely newer `seq: 2` applies → red, proving the thread still resizes.
    browser
        .send(BrowserToContent::SetViewport {
            width: 1200.0,
            height: 600.0,
            seq: 2,
            color_scheme: elidex_css::media::ColorScheme::Light,
            dppx: 1.0,
            facts_seq: 0,
        })
        .unwrap();
    let ContentToBrowser::DisplayListReady(resized) =
        browser.recv_timeout(Duration::from_secs(5)).unwrap()
    else {
        panic!("expected post-resize DisplayListReady");
    };
    assert!(
        has_red(&resized),
        "fresh seq (> build mark) must apply the resize (box stayed blue)"
    );

    browser.send(BrowserToContent::Shutdown).unwrap();
    handle.join().unwrap();
}

/// Coordinate-bearing input mapped against a placement the seq guard has
/// **superseded** is dropped, not hit-tested against the current layout (Codex R2 /
/// plan-memo §10 — the input half of the `ViewportCell` seq reconciliation). A resize
/// during a blocked load can leave a queued click whose coordinates were mapped
/// against a placement the build dropped; hit-testing it against the build layout
/// would target the wrong element, so it is dropped. Here: advance the high-water mark
/// with `SetViewport(seq 1)`, then a `placement_seq: 0` click (mapped against the
/// superseded placement) must fire no click handler, while a fresh `placement_seq: 1`
/// click is processed.
#[test]
fn content_thread_drops_input_mapped_against_stale_placement() {
    let (browser, content) = ipc::channel_pair::<BrowserToContent, ContentToBrowser>();
    let (nh, jar, _np) = test_network();
    let handle = spawn_test_content_sized(
        content,
        nh,
        jar,
        "<div id=\"box\" style=\"width:100px;height:100px;background-color:blue\"></div>\
         <script>\
           document.getElementById('box').addEventListener('click', function() {\
             document.getElementById('box').style.setProperty('background-color', 'red');\
           });\
         </script>"
            .to_string(),
        "div { display: block; }".to_string(),
        elidex_plugin::Size::new(800.0, 600.0),
    );

    let has_red = |dl: &elidex_render::DisplayList| {
        dl.ungrouped_items().any(|item| {
            matches!(item, elidex_render::DisplayItem::SolidRect { color, .. }
                if *color == elidex_plugin::CssColor::rgb(255, 0, 0))
        })
    };
    let click_at = |placement_seq: u64| {
        BrowserToContent::MouseClick(crate::ipc::MouseClickEvent {
            point: elidex_plugin::Point::new(50.0, 50.0),
            client_point: elidex_plugin::Point::new(50.0, 50.0),
            button: 0,
            mods: crate::ipc::ModifierState::default(),
            placement_seq,
        })
    };

    // Initial frame: blue (no click yet).
    let ContentToBrowser::DisplayListReady(initial) =
        browser.recv_timeout(Duration::from_secs(5)).unwrap()
    else {
        panic!("expected initial DisplayListReady");
    };
    assert!(!has_red(&initial), "box must start blue");

    // Advance the high-water mark to seq 1 (a genuine resize).
    browser
        .send(BrowserToContent::SetViewport {
            width: 1000.0,
            height: 600.0,
            seq: 1,
            // Neutral facts (match the bridge default) at facts_seq 0 — a no-op for these
            // size-focused tests (the facts_seq guard drops 0 ≤ build mark 0).
            color_scheme: elidex_css::media::ColorScheme::Light,
            dppx: 1.0,
            facts_seq: 0,
        })
        .unwrap();
    let _resize_frame = browser.recv_timeout(Duration::from_secs(5)).unwrap();

    // Stale click (placement_seq 0 < applied 1) must be DROPPED → click handler never
    // runs. The `VisibilityChanged` fence always frames; a blue fenced frame ⇒ dropped.
    browser.send(click_at(0)).unwrap();
    browser
        .send(BrowserToContent::VisibilityChanged { visible: true })
        .unwrap();
    let ContentToBrowser::DisplayListReady(fenced) =
        browser.recv_timeout(Duration::from_secs(5)).unwrap()
    else {
        panic!("expected fenced DisplayListReady");
    };
    assert!(
        !has_red(&fenced),
        "stale-placement click fired the handler (should be dropped: placement_seq < applied)"
    );

    // Fresh click (placement_seq 1 == applied 1, not stale) is processed → box red.
    browser.send(click_at(1)).unwrap();
    let ContentToBrowser::DisplayListReady(clicked) =
        browser.recv_timeout(Duration::from_secs(5)).unwrap()
    else {
        panic!("expected post-click DisplayListReady");
    };
    assert!(
        has_red(&clicked),
        "fresh-placement click must be processed (placement_seq == applied) → red"
    );

    browser.send(BrowserToContent::Shutdown).unwrap();
    handle.join().unwrap();
}

/// Grep-guard for the single-builder invariant (F1, §2.3): the content-area
/// geometry primitives each have exactly one **production** caller — the
/// placement builder `App::content_area_placement` — so the cached `placement`
/// is the sole source of content-area size/origin/scale. `window.scale_factor()`
/// has two (the builder + egui's own render-init DPI read, the one documented
/// exception). A second caller of any (a re-computation instead of reading
/// `self.placement`) is the #716 strangler restated and fails here.
#[test]
fn placement_builder_is_sole_caller_of_geometry_primitives() {
    use std::path::Path;

    fn scan(dir: &Path, out: &mut Vec<(String, String)>) {
        for entry in std::fs::read_dir(dir).expect("read src dir") {
            let p = entry.expect("dir entry").path();
            if p.is_dir() {
                scan(&p, out);
                continue;
            }
            let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
            // Skip non-Rust + test files (this file's needle string-literals
            // must not self-count; in-crate `#[cfg(test)]` chrome.rs uses the
            // bare unqualified form, which the `chrome::` needles already miss).
            if p.extension().and_then(|e| e.to_str()) != Some("rs") || name.contains("test") {
                continue;
            }
            for (i, line) in std::fs::read_to_string(&p)
                .expect("read source")
                .lines()
                .enumerate()
            {
                let t = line.trim_start();
                if t.starts_with("//") {
                    continue; // skip line/doc comments (prose mentions in backticks)
                }
                out.push((format!("{}:{}", p.display(), i + 1), t.to_string()));
            }
        }
    }

    // Resolved at run time, not with `env!`: a shared target dir reuses another worktree's test binary, whose baked-in path would scan that tree.
    let src = std::path::PathBuf::from(
        std::env::var_os("CARGO_MANIFEST_DIR")
            .expect("cargo / nextest set CARGO_MANIFEST_DIR at run time"),
    )
    .join("src");
    let mut lines = Vec::new();
    scan(&src, &mut lines);
    let callers = |needle: &str| -> Vec<String> {
        lines
            .iter()
            .filter(|(_, t)| t.contains(needle))
            .map(|(loc, t)| format!("{loc}: {t}"))
            .collect()
    };

    let offset = callers("chrome::chrome_content_offset(");
    assert_eq!(
        offset.len(),
        1,
        "chrome_content_offset must have exactly one production caller (the \
         placement builder); found: {offset:#?}"
    );
    let size = callers("chrome::content_size(");
    assert_eq!(
        size.len(),
        1,
        "content_size must have exactly one production caller (the placement \
         builder); found: {size:#?}"
    );
    let scale = callers("window.scale_factor()");
    assert_eq!(
        scale.len(),
        2,
        "window.scale_factor() must have exactly two production callers (the \
         placement builder + the egui render-init exception); found: {scale:#?}"
    );
}

/// `ViewportCell::publish_device_state` bumps the seq **iff** the size differs (C2):
/// the seq identifies `size_logical` generations, so a same-size publish — which a pure
/// DPI/scale `Resized` produces (CSS px is scale-invariant) — must not advance it. This
/// pins the **producer-side** invariant whose violation was the §2 bug: a phantom seq
/// generation that lets `input_placement_stale` drop queued input mapped against the
/// still-current layout (the downstream input-survival is covered by
/// `content_thread_drops_stale_seq_viewport`). The returned `DeviceDelta.size_changed`
/// is the gate the producer uses to skip `broadcast_viewport`, so a no-op publish emits
/// no `SetViewport`. Pure cell-level guard — no window needed.
#[test]
fn publish_device_state_bumps_seq_only_on_size_change() {
    let facts = crate::ipc::DeviceFacts::default();
    let cell = ipc::ViewportCell::new(elidex_plugin::Size::new(800.0, 600.0));
    let snap = cell.read();
    assert_eq!(snap.size, elidex_plugin::Size::new(800.0, 600.0));
    assert_eq!(snap.seq, 0);

    // Same size as the seed → no change, no bump; gate is false (broadcast skipped).
    assert!(
        !cell
            .publish_device_state(elidex_plugin::Size::new(800.0, 600.0), facts)
            .size_changed
    );
    assert_eq!(cell.read().seq, 0, "same-size publish must not advance seq");

    // A real size change → bump to seq 1; gate is true (broadcast fires).
    assert!(
        cell.publish_device_state(elidex_plugin::Size::new(1024.0, 768.0), facts)
            .size_changed
    );
    let snap = cell.read();
    assert_eq!(snap.size, elidex_plugin::Size::new(1024.0, 768.0));
    assert_eq!(snap.seq, 1);

    // Republishing the now-current size is again a no-op — seq stays 1 (idempotent).
    assert!(
        !cell
            .publish_device_state(elidex_plugin::Size::new(1024.0, 768.0), facts)
            .size_changed
    );
    assert!(
        !cell
            .publish_device_state(elidex_plugin::Size::new(1024.0, 768.0), facts)
            .size_changed
    );
    assert_eq!(
        cell.read().seq,
        1,
        "repeated same-size publishes must not advance seq"
    );

    // Alternating sizes bump on each genuine change — assert relative to the current
    // seq so the claim ("these 2 changes advance by exactly 2") stays local and survives
    // edits to the publishes above.
    let before = cell.read().seq;
    assert!(
        cell.publish_device_state(elidex_plugin::Size::new(640.0, 480.0), facts)
            .size_changed
    );
    assert!(
        cell.publish_device_state(elidex_plugin::Size::new(1024.0, 768.0), facts)
            .size_changed
    );
    assert_eq!(
        cell.read().seq,
        before + 2,
        "each genuine size change advances seq by exactly one"
    );
}

/// C3 D3: device facts (dppx / color-scheme) are **orthogonal to the `seq`**. A
/// pure-scale change the OS absorbs (physical size changes, CSS-logical size preserved)
/// must ship `SetDeviceFacts` via `facts_changed` **without** bumping `seq` — bumping
/// would manufacture the phantom input-drop generation C2 exists to prevent. Conversely
/// a size change with unchanged facts reports `size_changed` only. Pins the per-fact
/// change-detection the redraw-top chokepoint gates its two broadcasts on.
#[test]
fn publish_device_state_facts_are_seq_orthogonal() {
    use elidex_css::media::ColorScheme;
    let size = elidex_plugin::Size::new(800.0, 600.0);
    let cell = ipc::ViewportCell::new(size);
    assert_eq!(cell.read().seq, 0);

    // dppx changes, size preserved (an OS-absorbed pure-scale change) → facts only.
    let delta = cell.publish_device_state(
        size,
        crate::ipc::DeviceFacts {
            dppx: 2.0,
            color_scheme: ColorScheme::Light,
            reduced_motion: elidex_css::media::ReducedMotion::NoPreference,
        },
    );
    assert!(!delta.size_changed, "preserved size must not bump seq");
    assert!(delta.facts_changed, "dppx change must report facts_changed");
    assert_eq!(
        cell.read().seq,
        0,
        "a facts-only change must not advance seq"
    );
    assert_eq!(cell.read().facts.dppx, 2.0);

    // color-scheme changes, size + dppx preserved → facts only, still no seq bump.
    let delta = cell.publish_device_state(
        size,
        crate::ipc::DeviceFacts {
            dppx: 2.0,
            color_scheme: ColorScheme::Dark,
            reduced_motion: elidex_css::media::ReducedMotion::NoPreference,
        },
    );
    assert!(!delta.size_changed);
    assert!(delta.facts_changed);
    assert_eq!(cell.read().seq, 0);
    assert_eq!(cell.read().facts.color_scheme, ColorScheme::Dark);

    // Re-publishing identical state → neither changed (idempotent; no broadcast).
    let delta = cell.publish_device_state(
        size,
        crate::ipc::DeviceFacts {
            dppx: 2.0,
            color_scheme: ColorScheme::Dark,
            reduced_motion: elidex_css::media::ReducedMotion::NoPreference,
        },
    );
    assert!(!delta.size_changed);
    assert!(!delta.facts_changed);

    // A size change with unchanged facts → size only.
    let delta = cell.publish_device_state(
        elidex_plugin::Size::new(1024.0, 768.0),
        crate::ipc::DeviceFacts {
            dppx: 2.0,
            color_scheme: ColorScheme::Dark,
            reduced_motion: elidex_css::media::ReducedMotion::NoPreference,
        },
    );
    assert!(delta.size_changed);
    assert!(!delta.facts_changed);
    assert_eq!(cell.read().seq, 1);
}

/// C3: the `SetDeviceFacts` content arm activates `window.devicePixelRatio` — the
/// previously-dead `set_device_pixel_ratio` setter (never called pre-C3, which is why
/// the getter was stuck at 1.0) — and `prefers-color-scheme`. Drives the arm
/// synchronously and asserts the bridge SoT the `screen.rs` getter + canonical
/// evaluator read.
#[test]
fn set_device_facts_activates_device_pixel_ratio_and_color_scheme() {
    use elidex_css::media::ColorScheme;
    let (mut state, _browser) = build_test_content_state("<body></body>", "");

    // Construction defaults (the bridge's `device_pixel_ratio: 1.0` / `Light`).
    assert_eq!(
        state.pipeline.runtime.eval_f64("window.devicePixelRatio"),
        1.0
    );
    assert_eq!(
        state
            .pipeline
            .runtime
            .eval_string("matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light'"),
        "light"
    );

    super::message_dispatch::handle_message_public(
        BrowserToContent::SetDeviceFacts {
            color_scheme: ColorScheme::Dark,
            dppx: 2.0,
            // First real-facts generation after the seed (build high-water mark = 0).
            facts_seq: 1,
        },
        &mut state,
    );

    assert_eq!(
        state.pipeline.runtime.eval_f64("window.devicePixelRatio"),
        2.0,
        "SetDeviceFacts must activate window.devicePixelRatio (was stuck at 1.0)"
    );
    assert_eq!(
        state
            .pipeline
            .runtime
            .eval_string("matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light'"),
        "dark"
    );
}

#[test]
fn supports_keyframes_follow_live_device_facts() {
    use elidex_css::media::ColorScheme::{Dark, Light};
    let (mut state, _browser) = build_test_content_state(
        "<p></p>",
        "@keyframes k{to{opacity:1}}
         @supports (display:grid){
           @media (prefers-color-scheme:light){@keyframes k{to{opacity:0}}}
           @media (resolution:2dppx){@keyframes high{to{opacity:0}}}
         }
         p{animation:k 1s forwards}",
    );
    for (facts_seq, color_scheme, dppx, opacity) in [
        (1, Dark, 1., 1.),
        (2, Dark, 2., 1.),
        (3, Light, 2., 0.),
        (4, Light, 1., 0.),
    ] {
        super::message_dispatch::handle_message_public(
            BrowserToContent::SetDeviceFacts {
                color_scheme,
                dppx,
                facts_seq,
            },
            &mut state,
        );
        let engine = &state.pipeline.animation_engine;
        assert_eq!(
            engine
                .get_keyframes("k")
                .unwrap()
                .keyframes
                .last()
                .unwrap()
                .declarations[0]
                .value,
            elidex_plugin::CssValue::Number(opacity),
            "{facts_seq}"
        );
        assert_eq!(engine.get_keyframes("high").is_some(), dppx == 2.);
    }
}

#[test]
fn device_facts_restyle_open_pages_without_resizing() {
    use elidex_css::media::ColorScheme::{Dark, Light};
    use elidex_plugin::{ComputedStyle, CssColor, Dimension};
    let (mut state, _browser) = build_test_content_state(
        "<!doctype html><div id='probe'></div>",
        "@media (prefers-color-scheme:light){div{color:red}}
         @media (prefers-color-scheme:dark){div{color:blue}}
         div{width:10px} @media (min-resolution:2dppx){div{width:20px}}",
    );
    let id = state
        .pipeline
        .dom
        .find_by_id(state.pipeline.document, "probe")
        .unwrap();
    for (facts_seq, color_scheme, dppx, color, width) in [
        (0, Light, 1., CssColor::RED, 10.),
        (1, Dark, 1., CssColor::BLUE, 10.),
        (2, Dark, 2., CssColor::BLUE, 20.),
        (3, Light, 2., CssColor::RED, 20.),
        (4, Light, 1., CssColor::RED, 10.),
    ] {
        if facts_seq != 0 {
            super::message_dispatch::handle_message_public(
                BrowserToContent::SetDeviceFacts {
                    color_scheme,
                    dppx,
                    facts_seq,
                },
                &mut state,
            );
        }
        let style = state
            .pipeline
            .dom
            .world()
            .get::<&ComputedStyle>(id)
            .unwrap();
        assert_eq!(style.color, color, "{facts_seq}");
        assert_eq!(style.width, Dimension::Length(width), "{facts_seq}");
    }
}

#[test]
fn grouping_media_matches_and_repaint_style() {
    check_grouping_repaint(false);
}

#[test]
fn grouping_media_matches_and_repaint_link() {
    check_grouping_repaint(true);
}

fn check_grouping_repaint(link: bool) {
    use super::test_support::{count_display_lists, drain_browser, eval};
    use elidex_css::media::ColorScheme;
    use elidex_plugin::{ComputedStyle, CssColor};
    use elidex_script_session::HostDriver;
    let css = "div{color:red} @media (prefers-color-scheme:dark) and (resolution:2dppx){
        @supports (display:grid){div{color:blue}}
    }";
    let (mut state, browser) = if link {
        build_test_content_state("<link rel='stylesheet'><div id='probe'></div>", "")
    } else {
        build_test_content_state("<div id='probe'></div>", css)
    };
    if link {
        let owner = state.pipeline.dom.query_by_tag("link")[0];
        state
            .pipeline
            .dom
            .world_mut()
            .insert_one(
                owner,
                elidex_ecs::LinkStylesheet {
                    source: css.into(),
                    href: "https://example.com/a.css".into(),
                    version: 1,
                },
            )
            .unwrap();
        state.re_render();
    }
    let id = state
        .pipeline
        .dom
        .find_by_id(state.pipeline.document, "probe")
        .unwrap();
    eval(
        &mut state.pipeline,
        if link {
            "globalThis.rule=document.getElementsByTagName('link')[0].sheet.cssRules[1];"
        } else {
            "globalThis.rule=document.styleSheets[0].cssRules[1];"
        },
    );
    let check = |p: &mut crate::PipelineResult, expected: bool, color| {
        eval(
            p,
            &format!("if(rule.matches!=={expected}) throw Error('wrong matches')"),
        );
        assert_eq!(
            p.dom.world().get::<&ComputedStyle>(id).unwrap().color,
            color
        );
    };
    check(&mut state.pipeline, false, CssColor::RED);
    super::message_dispatch::handle_message_public(
        BrowserToContent::SetDeviceFacts {
            color_scheme: ColorScheme::Dark,
            dppx: 2.,
            facts_seq: 1,
        },
        &mut state,
    );
    check(&mut state.pipeline, true, CssColor::BLUE);
    let mut last_frame = std::time::Instant::now();
    for (edit, expected, color) in [
        ("rule.media.mediaText='print'", false, CssColor::RED),
        ("rule.media='screen'", true, CssColor::BLUE),
        (
            "rule.cssRules[0].insertRule('div{color:red}',1)",
            true,
            CssColor::RED,
        ),
        ("rule.cssRules[0].deleteRule(1)", true, CssColor::BLUE),
    ] {
        drain_browser(&browser);
        eval(
            &mut state.pipeline,
            &format!("setTimeout(()=>{{{edit}}},0)"),
        );
        for _ in 0..10 {
            assert!(super::event_loop::pump_turn(&mut state, &mut last_frame).is_continue());
            if state.pipeline.runtime.next_timer_deadline().is_none() {
                break;
            }
        }
        assert!(count_display_lists(&browser) > 0, "{link} {edit}");
        check(&mut state.pipeline, expected, color);
    }
}

/// C3: a `SetDeviceFacts` delivery flips a live `MediaQueryList` and fires its
/// `change` event (CSSOM View §4.2.1) — the matchMedia/MQL surface, reading the new fact
/// through the canonical evaluator (D4). The change listener records `event.matches`
/// into a DOM attribute that `re_render` flushes, so the post-delivery DOM proves both
/// the flip and the event firing. (Value-guard corollary: a redundant same-facts
/// delivery fires nothing — covered by the bridge value-guard in the arm.)
#[test]
fn set_device_facts_flips_matchmedia_and_fires_change() {
    use elidex_css::media::ColorScheme;
    let (mut state, _browser) = build_test_content_state(
        "<div id='probe'></div>\
         <script>\
           var mql = matchMedia('(prefers-color-scheme: dark)');\
           var probe = document.getElementById('probe');\
           probe.setAttribute('data-initial', String(mql.matches));\
           mql.addEventListener('change', function(e) {\
             probe.setAttribute('data-changed', String(e.matches));\
           });\
         </script>",
        "",
    );

    // Initial: Light → the prefers-color-scheme:dark MQL does not match.
    assert_eq!(
        probe_attr(&state.pipeline, "probe", "data-initial").as_deref(),
        Some("false"),
        "default (Light) must not match prefers-color-scheme:dark"
    );
    assert!(
        probe_attr(&state.pipeline, "probe", "data-changed").is_none(),
        "no change should have fired before any delivery"
    );

    super::message_dispatch::handle_message_public(
        BrowserToContent::SetDeviceFacts {
            color_scheme: ColorScheme::Dark,
            dppx: 1.0,
            // First real-facts generation after the seed (build high-water mark = 0).
            facts_seq: 1,
        },
        &mut state,
    );

    // The MQL flipped to matches=true and its `change` listener fired with that value
    // (canonical evaluator read the Dark fact; re_render flushed the listener's mutation).
    assert_eq!(
        probe_attr(&state.pipeline, "probe", "data-changed").as_deref(),
        Some("true"),
        "SetDeviceFacts(Dark) must flip the MQL and fire `change` with matches=true"
    );
}

/// C3 (Codex R1): a `SetDeviceFacts` whose `facts_seq` is `≤` the build/last-applied
/// high-water mark is dropped as stale — the facts analog of the `SetViewport` seq
/// guard. A navigation racing rapid DPI/theme changes seeds the build from the cell's
/// **latest** facts; an *older* `SetDeviceFacts` still queued behind it would otherwise
/// replay backward (and fire a spurious MQL `change`) before a later delivery restores
/// the latest. The value-guard alone cannot catch this — the stale facts *differ* from
/// the freshly-seeded bridge, so only the `facts_seq` staleness guard drops them.
#[test]
fn stale_device_facts_delivery_is_dropped() {
    use elidex_css::media::ColorScheme;
    let (mut state, _browser) = build_test_content_state("<body></body>", "");

    // The current document built at the cell's latest facts: dppx 2.0 / Dark at
    // generation 2 (the build high-water mark this delivery establishes).
    super::message_dispatch::handle_message_public(
        BrowserToContent::SetDeviceFacts {
            color_scheme: ColorScheme::Dark,
            dppx: 2.0,
            facts_seq: 2,
        },
        &mut state,
    );
    assert_eq!(
        state.pipeline.runtime.eval_f64("window.devicePixelRatio"),
        2.0
    );
    assert_eq!(
        state
            .pipeline
            .runtime
            .eval_string("matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light'"),
        "dark"
    );

    // A STALE delivery (older generation 1) with *different* facts (1×/Light) arrives
    // behind the build — it must be dropped (1 ≤ 2), NOT flash the bridge backward.
    super::message_dispatch::handle_message_public(
        BrowserToContent::SetDeviceFacts {
            color_scheme: ColorScheme::Light,
            dppx: 1.0,
            facts_seq: 1,
        },
        &mut state,
    );
    assert_eq!(
        state.pipeline.runtime.eval_f64("window.devicePixelRatio"),
        2.0,
        "a stale (older facts_seq) delivery must not replay the bridge backward to 1.0"
    );
    assert_eq!(
        state
            .pipeline
            .runtime
            .eval_string("matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light'"),
        "dark",
        "a stale (older facts_seq) delivery must not replay the color scheme backward"
    );

    // A genuinely newer delivery (generation 3) still applies — the guard drops only
    // stale generations, not the live stream.
    super::message_dispatch::handle_message_public(
        BrowserToContent::SetDeviceFacts {
            color_scheme: ColorScheme::Light,
            dppx: 1.0,
            facts_seq: 3,
        },
        &mut state,
    );
    assert_eq!(
        state.pipeline.runtime.eval_f64("window.devicePixelRatio"),
        1.0,
        "a fresh (newer facts_seq) delivery must apply"
    );
    assert_eq!(
        state
            .pipeline
            .runtime
            .eval_string("matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light'"),
        "light"
    );
}

/// C3 (Codex R2): when one redraw changes BOTH the logical size and the device facts,
/// the producer delivers them in a SINGLE `SetViewport` (carrying the facts), so the
/// content runs ONE media re-eval reflecting both — never an inconsistent new-size +
/// old-facts intermediate that fires a spurious MQL `change`. A query depending on both
/// inputs whose final match equals its initial match must fire ZERO `change` events
/// across the combined delivery (the buggy two-message path would re-eval the
/// intermediate and fire, then fire again). Phase 2 (a facts-only delivery back to Light)
/// confirms the query is live — so phase-1's zero-fire is genuine atomicity, not a dead
/// query.
#[test]
fn atomic_size_and_facts_delivery_fires_no_intermediate_mql_change() {
    use elidex_css::media::ColorScheme;
    // Build at DEFAULT 1024×768 / Light. `(min-width: 1200px) and (prefers-color-scheme:
    // light)` is FALSE here (1024 < 1200, though light matches).
    let (mut state, _browser) = build_test_content_state(
        "<div id='probe'></div>\
         <script>\
           var mql = matchMedia('(min-width: 1200px) and (prefers-color-scheme: light)');\
           var probe = document.getElementById('probe');\
           probe.setAttribute('data-init', String(mql.matches));\
           probe.setAttribute('data-fires', '0');\
           mql.addEventListener('change', function(e) {\
             var n = Number(probe.getAttribute('data-fires')) + 1;\
             probe.setAttribute('data-fires', String(n));\
             probe.setAttribute('data-last', String(e.matches));\
           });\
         </script>",
        "",
    );
    assert_eq!(
        probe_attr(&state.pipeline, "probe", "data-init").as_deref(),
        Some("false"),
        "query is false at build (1024 < 1200)"
    );

    // ONE delivery changing BOTH: width 1024→1400 (crosses min-width:1200) AND Light→Dark.
    // Atomic final: 1400 ≥ 1200 (true) AND Dark (light = false) = FALSE — same as init, so
    // the query does NOT transition. The buggy two-message path re-evaluates the
    // intermediate (1400 + Light) = true AND true = TRUE first, firing a spurious change.
    super::message_dispatch::handle_message_public(
        BrowserToContent::SetViewport {
            width: 1400.0,
            height: 768.0,
            seq: 1,
            color_scheme: ColorScheme::Dark,
            dppx: 2.0,
            facts_seq: 1,
        },
        &mut state,
    );
    // Both inputs WERE applied atomically (facts: dppx/scheme; size: relayout) ...
    assert_eq!(
        state.pipeline.runtime.eval_f64("window.devicePixelRatio"),
        2.0,
        "the facts carried by SetViewport must be applied (proves atomic co-delivery)"
    );
    assert_eq!(
        state
            .pipeline
            .runtime
            .eval_string("matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light'"),
        "dark"
    );
    // ... yet the combined query fired ZERO `change` events (no spurious intermediate).
    assert_eq!(
        probe_attr(&state.pipeline, "probe", "data-fires").as_deref(),
        Some("0"),
        "size+facts applied atomically → no intermediate new-size+old-facts MQL fire (Codex R2)"
    );

    // Phase 2 — a facts-only delivery back to Light at the now-1400 width: the query
    // becomes 1400 ≥ 1200 (true) AND Light (true) = TRUE, so it DOES transition and fires
    // once. Proves the query parses + is responsive (phase-1's zero-fire was real).
    super::message_dispatch::handle_message_public(
        BrowserToContent::SetDeviceFacts {
            color_scheme: ColorScheme::Light,
            dppx: 2.0,
            facts_seq: 2,
        },
        &mut state,
    );
    assert_eq!(
        probe_attr(&state.pipeline, "probe", "data-fires").as_deref(),
        Some("1"),
        "facts-only delivery flips the live query exactly once"
    );
    assert_eq!(
        probe_attr(&state.pipeline, "probe", "data-last").as_deref(),
        Some("true"),
        "query is true at 1400px + Light"
    );
}

/// C3 (Codex R3): a fractional device scale (1.2×) reaches `window.devicePixelRatio` and
/// the canonical `@media (resolution)` evaluator with full **f64** precision. An `f32`
/// dppx rounds 1.2 to `1.2000000476837158`, which the exact (`RangeValue::Dppx`)
/// evaluator rejects for `(resolution: 1.2dppx)` and which JS observes as a wrong DPR —
/// so carrying dppx as `f64` end-to-end (placement → `DeviceFacts` → IPC → bridge →
/// `devicePixelRatio`/`MediaEnvironment`) is load-bearing, not cosmetic.
#[test]
fn fractional_dppx_is_lossless_to_devicepixelratio_and_media() {
    use elidex_css::media::ColorScheme;
    let (mut state, _browser) = build_test_content_state(
        "<div id='probe'></div>\
         <script>\
           var probe = document.getElementById('probe');\
           var mql = matchMedia('(resolution: 1.2dppx)');\
           probe.setAttribute('data-res-init', String(mql.matches));\
           mql.addEventListener('change', function(e) {\
             probe.setAttribute('data-res', String(e.matches));\
             probe.setAttribute('data-dpr', String(window.devicePixelRatio));\
           });\
         </script>",
        "",
    );
    assert_eq!(
        probe_attr(&state.pipeline, "probe", "data-res-init").as_deref(),
        Some("false"),
        "(resolution: 1.2dppx) is false at the default 1x"
    );

    // A real 1.2× display delivers dppx = 1.2 (the lossless f64 winit scale).
    super::message_dispatch::handle_message_public(
        BrowserToContent::SetDeviceFacts {
            color_scheme: ColorScheme::Light,
            dppx: 1.2,
            facts_seq: 1,
        },
        &mut state,
    );

    // The bridge holds the exact f64 1.2 (an f32 field would hold 1.2000000476837158).
    assert_eq!(
        state.pipeline.runtime.eval_f64("window.devicePixelRatio"),
        1.2,
        "dppx must reach the bridge as exact f64 1.2, not f32-rounded"
    );
    // `(resolution: 1.2dppx)` flipped to true — the exact evaluator matched 1.2 (an f32
    // device dppx of 1.2000000476837158 would not equal the query's 1.2 → stays false,
    // no change fires, this attribute stays absent → the assert fails, catching the regression).
    assert_eq!(
        probe_attr(&state.pipeline, "probe", "data-res").as_deref(),
        Some("true"),
        "@media (resolution: 1.2dppx) must match a real 1.2x display (f64-lossless)"
    );
    // JS observes the exact 1.2, not the f32-rounded 1.2000000476837158.
    assert_eq!(
        probe_attr(&state.pipeline, "probe", "data-dpr").as_deref(),
        Some("1.2"),
        "window.devicePixelRatio must be exactly 1.2, not 1.2000000476837158"
    );
}
