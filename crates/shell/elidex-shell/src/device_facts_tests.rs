//! Device facts (dppx, colour scheme): how the content thread takes a `SetDeviceFacts`
//! and shows it to scripts and to media queries, and the delivery of a size and facts in
//! one `SetViewport`. `viewport_tests` covers the size alone.

use super::iframe;
use super::test_support::{
    build_test_content_state, count_pictures, drain_browser, iframe_entity, probe_attr,
};
use crate::ipc::{self, BrowserToContent};
use elidex_script_session::WindowGeometry;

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
            geometry: WindowGeometry::default(),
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
            geometry: WindowGeometry::default(),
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
            geometry: WindowGeometry::default(),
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
            geometry: WindowGeometry::default(),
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
            geometry: WindowGeometry::default(),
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
                geometry: WindowGeometry::default(),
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
                    geometry: WindowGeometry::default(),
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
    use super::test_support::eval;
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
                    origin_clean: true,
                    source: css.into(),
                    href: "https://example.com/a.css".into(),
                    version: 1,
                },
            )
            .unwrap();
        state.page_changed();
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
            geometry: WindowGeometry::default(),
        },
        &mut state,
    );
    check(&mut state.pipeline, true, CssColor::BLUE);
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
            assert!(super::event_loop::pump_turn(&mut state).is_continue());
            if state.pipeline.runtime.next_timer_deadline().is_none() {
                break;
            }
        }
        assert!(count_pictures(&browser) > 0, "{link} {edit}");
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
            geometry: WindowGeometry::default(),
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
            geometry: WindowGeometry::default(),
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
            geometry: WindowGeometry::default(),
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
            geometry: WindowGeometry::default(),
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
            geometry: WindowGeometry::default(),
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
            geometry: WindowGeometry::default(),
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
            geometry: WindowGeometry::default(),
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

fn geometry(x: f64, outer_width: f64) -> WindowGeometry {
    WindowGeometry {
        x,
        y: 20.0,
        outer_width,
        outer_height: 700.0,
        screen: Some((2560.0, 1440.0)),
    }
}

fn geometry_message(geometry: WindowGeometry, dppx: f64, facts_seq: u64) -> BrowserToContent {
    BrowserToContent::SetDeviceFacts {
        color_scheme: elidex_css::media::ColorScheme::Light,
        dppx,
        facts_seq,
        geometry,
    }
}

const GEOMETRY: &str = "[screenX, screenY, outerWidth, outerHeight, screen.width].join()";

/// The cell reports a geometry change as facts to deliver, without a new size
/// generation.
#[test]
fn a_geometry_change_is_facts_without_a_size_generation() {
    let size = elidex_plugin::Size::new(800.0, 600.0);
    let cell = ipc::ViewportCell::new(size);
    let facts = ipc::DeviceFacts {
        geometry: geometry(10.0, 900.0),
        ..Default::default()
    };
    let delta = cell.publish_device_state(size, facts);
    assert!(delta.facts_changed && !delta.size_changed);
    let read = cell.read();
    assert_eq!((read.seq, read.facts_seq), (0, 1));
    assert_eq!(read.facts, facts);
    let delta = cell.publish_device_state(size, facts);
    assert_eq!(delta, ipc::DeviceDelta::default());
    assert_eq!(cell.read().facts_seq, 1);
}

/// A change of the geometry alone reaches the engine and nothing else: no
/// frame, no `resize`, no media `change`. A stale delivery is dropped.
#[test]
fn geometry_alone_is_handed_to_the_engine_and_redraws_nothing() {
    let (mut state, browser) = build_test_content_state(
        "<div id='probe' data-events='none'></div>\
         <script>\
           var probe = document.getElementById('probe');\
           var note = function(e) { probe.setAttribute('data-events', e.type); };\
           window.addEventListener('resize', note);\
           matchMedia('(min-width: 1px)').addEventListener('change', note);\
         </script>",
        "",
    );
    drain_browser(&browser);
    super::message_dispatch::handle_message_public(
        geometry_message(geometry(10.0, 900.0), 1.0, 2),
        &mut state,
    );
    assert_eq!(
        state.pipeline.runtime.eval_string(GEOMETRY),
        "10,20,900,700,2560"
    );
    assert_eq!(count_pictures(&browser), 0);
    assert_eq!(
        probe_attr(&state.pipeline, "probe", "data-events").as_deref(),
        Some("none")
    );

    super::message_dispatch::handle_message_public(
        geometry_message(geometry(99.0, 99.0), 1.0, 1),
        &mut state,
    );
    assert_eq!(
        state.pipeline.runtime.eval_string(GEOMETRY),
        "10,20,900,700,2560"
    );
}

/// Geometry and dppx in one delivery: one re-evaluation, whose `change`
/// listeners read the new geometry.
#[test]
fn a_change_listener_reads_the_geometry_delivered_with_the_facts() {
    let (mut state, browser) = build_test_content_state(
        "<div id='probe' data-seen=''></div>\
         <script>\
           var probe = document.getElementById('probe');\
           matchMedia('(resolution: 2dppx)').addEventListener('change', function() {\
             probe.setAttribute('data-seen', probe.getAttribute('data-seen') + screenX + ';');\
           });\
         </script>",
        "",
    );
    drain_browser(&browser);
    super::message_dispatch::handle_message_public(
        geometry_message(geometry(30.0, 900.0), 2.0, 1),
        &mut state,
    );
    assert_eq!(
        probe_attr(&state.pipeline, "probe", "data-seen").as_deref(),
        Some("30;")
    );
    assert_eq!(count_pictures(&browser), 1);
}

/// Geometry and size in one delivery: `resize` listeners read the new geometry.
#[test]
fn a_resize_listener_reads_the_geometry_delivered_with_the_size() {
    let (mut state, _browser) = build_test_content_state(
        "<div id='probe'></div>\
         <script>\
           window.addEventListener('resize', function() {\
             document.getElementById('probe').setAttribute('data-outer', String(outerWidth));\
           });\
         </script>",
        "",
    );
    super::message_dispatch::handle_message_public(
        BrowserToContent::SetViewport {
            width: 1400.0,
            height: 768.0,
            seq: 1,
            color_scheme: elidex_css::media::ColorScheme::Light,
            dppx: 1.0,
            facts_seq: 1,
            geometry: geometry(0.0, 1410.0),
        },
        &mut state,
    );
    assert_eq!(
        probe_attr(&state.pipeline, "probe", "data-outer").as_deref(),
        Some("1410")
    );
}

/// The geometry is a construction input: the first script reads it.
#[test]
fn the_first_script_reads_the_geometry() {
    let nh = std::rc::Rc::new(elidex_net::broker::NetworkHandle::disconnected());
    let mut pipeline = crate::build_pipeline_interactive_with_network(
        "<div id='probe'></div>\
         <script>\
           document.getElementById('probe').setAttribute('data-geometry',\
             [screenX, screenY, outerWidth, outerHeight, screen.width].join());\
         </script>",
        "",
        nh,
        std::sync::Arc::new(elidex_net::CookieJar::new()),
        super::test_support::test_web_storage(),
        elidex_plugin::Size::new(800.0, 600.0),
        ipc::DeviceFacts {
            geometry: geometry(10.0, 900.0),
            ..Default::default()
        },
    );
    pipeline.run_initial_scripts();
    assert_eq!(
        probe_attr(&pipeline, "probe", "data-geometry").as_deref(),
        Some("10,20,900,700,2560")
    );
}

/// A frame made after a delivery is built with its parent's geometry.
#[test]
fn a_new_frame_reads_the_parents_geometry() {
    let (mut state, _browser) = build_test_content_state("<body></body>", "");
    super::message_dispatch::handle_message_public(
        geometry_message(geometry(10.0, 900.0), 1.0, 1),
        &mut state,
    );
    let r = state.pipeline.eval_script(
        "globalThis.f = document.createElement('iframe');\
         f.srcdoc = '<p>child</p>';\
         document.body.appendChild(f);",
    );
    assert!(r.outcome.is_ok(), "setup JS failed: {:?}", r.error);
    let f = iframe_entity(&state);
    assert!(iframe::rescan_iframes_by_diff(&mut state));
    let entry = state.iframes.get_mut(f).expect("iframe must be loaded");
    let iframe::IframeHandle::InProcess(ip) = &mut entry.handle else {
        panic!("a same-origin srcdoc iframe loads in-process");
    };
    assert_eq!(
        ip.pipeline.runtime.eval_string(GEOMETRY),
        "10,20,900,700,2560"
    );
}

#[test]
fn child_owner_and_inner_query_use_the_childs_resolution() {
    use elidex_plugin::{ComputedStyle, CssColor};

    let (mut state, _browser) = build_test_content_state("<body></body>", "");
    let result = state.pipeline.eval_script(
        r#"var f = document.createElement('iframe');
        f.srcdoc = '<style>p{background-color:red} @media (resolution:1dppx){#inner1{background-color:blue}} @media (resolution:2dppx){#inner2{background-color:blue}}</style>' +
          '<style media="(resolution:1dppx)">#owner1{background-color:blue}</style>' +
          '<style media="(resolution:2dppx)">#owner2{background-color:blue}</style>' +
          '<p id=inner1>A</p><p id=owner1>B</p><p id=inner2>C</p><p id=owner2>D</p>';
        document.body.appendChild(f);"#,
    );
    assert!(result.outcome.is_ok(), "{:?}", result.error);
    let f = iframe_entity(&state);
    assert!(iframe::rescan_iframes_by_diff(&mut state));
    for (seq, dppx) in [(1, 1.), (2, 2.)] {
        super::message_dispatch::handle_message_public(
            geometry_message(WindowGeometry::default(), dppx, seq),
            &mut state,
        );
        assert_eq!(state.pipeline.device_facts.dppx, dppx);
        let entry = state.iframes.get_mut(f).unwrap();
        let iframe::IframeHandle::InProcess(ip) = &mut entry.handle else {
            panic!("srcdoc must load in process");
        };
        let child = &mut ip.pipeline;
        crate::re_render(child);
        for (scale, ids) in [(1., ["inner1", "owner1"]), (2., ["inner2", "owner2"])] {
            let expected = if child.device_facts.dppx == scale {
                CssColor::BLUE
            } else {
                CssColor::RED
            };
            for id in ids {
                let node = child.dom.find_by_id(child.document, id).unwrap();
                let style = child.dom.world().get::<&ComputedStyle>(node).unwrap();
                assert_eq!(style.background_color, expected, "{seq}: {id}");
            }
        }
    }
}
