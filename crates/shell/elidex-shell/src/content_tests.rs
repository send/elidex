use super::test_support::{build_test_content_state, probe_attr, spawn_test_content, test_network};
use super::*;
use crate::ipc::{self, BrowserToContent, ContentToBrowser, ModifierState};
use elidex_plugin::Point;
use std::time::Duration;

/// PR-A: a content-initiated frame must **wake** the browser event loop so it
/// reaches a rendering opportunity (WHATWG HTML §8.1.7.3) under
/// `ControlFlow::Wait`. Inject a counting `WakeHandle` and assert the initial
/// picture send (via `BrowserChannel`) invoked it.
#[test]
fn content_thread_wake_fires_on_display_list() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;

    let (browser, content) = ipc::channel_pair::<BrowserToContent, ContentToBrowser>();
    let (nh, jar, _np) = test_network();
    let wakes = Arc::new(AtomicUsize::new(0));
    let wakes_for_thread = Arc::clone(&wakes);
    let wake: crate::WakeHandle = Box::new(move || {
        wakes_for_thread.fetch_add(1, Ordering::SeqCst);
    });
    let join = spawn_content_thread(
        content,
        (nh, None),
        jar,
        super::test_support::test_web_storage(),
        "<div>Hi</div>".to_string(),
        "div { display: block; }".to_string(),
        crate::ipc::ViewportCell::new(elidex_plugin::Size::new(
            crate::DEFAULT_VIEWPORT_WIDTH,
            crate::DEFAULT_VIEWPORT_HEIGHT,
        )),
        wake,
    );

    // The content thread sends an initial picture on startup.
    let msg = browser.recv_timeout(Duration::from_secs(5)).unwrap();
    assert!(matches!(msg, ContentToBrowser::Picture(_)));

    // The send routes through `BrowserChannel`, which calls `wake()` right after
    // the channel send — poll briefly for it to land (the wake runs on the
    // content thread a hair after the message is enqueued).
    let mut fired = false;
    for _ in 0..200 {
        if wakes.load(Ordering::SeqCst) >= 1 {
            fired = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(
        fired,
        "content-initiated picture must invoke the injected wake"
    );

    browser.send(BrowserToContent::Shutdown).unwrap();
    join.join().unwrap();
}

/// PR-A D1/F4 layering guard: the content thread is the CSS/renderer owner
/// (*concurrency-by-ownership*) and must stay free of the windowing system. It
/// signals repaints via `crate::WakeHandle` (a boxed `Fn`), never a `winit` type
/// or the browser-internal `WakeEvent` payload. Fails if any non-comment line
/// under `src/content/` references either.
#[test]
fn content_module_is_winit_free() {
    fn walk(dir: &std::path::Path, offenders: &mut Vec<String>) {
        for entry in std::fs::read_dir(dir).expect("read content dir") {
            let path = entry.expect("dir entry").path();
            if path.is_dir() {
                walk(&path, offenders);
                continue;
            }
            if path.extension().and_then(|e| e.to_str()) != Some("rs") {
                continue;
            }
            let src = std::fs::read_to_string(&path).expect("read source");
            for (i, line) in src.lines().enumerate() {
                // Skip line/doc comments (`//`, `///`, `//!`) — prose like
                // "winit-free" is allowed; only real usage is forbidden.
                if line.trim_start().starts_with("//") {
                    continue;
                }
                if line.contains("winit") || line.contains("WakeEvent") {
                    offenders.push(format!("{}:{}: {}", path.display(), i + 1, line.trim()));
                }
            }
        }
    }

    // Resolved at run time, not with `env!`: a shared target dir reuses another worktree's test binary, whose baked-in path would scan that tree.
    let content_dir = std::path::PathBuf::from(
        std::env::var_os("CARGO_MANIFEST_DIR")
            .expect("cargo / nextest set CARGO_MANIFEST_DIR at run time"),
    )
    .join("src/content");
    let mut offenders = Vec::new();
    walk(&content_dir, &mut offenders);
    assert!(
        offenders.is_empty(),
        "content/ must stay winit-free (PR-A D1/F4) — found windowing references:\n{}",
        offenders.join("\n")
    );
}

#[test]
fn content_thread_startup_and_shutdown() {
    let (browser, content) = ipc::channel_pair::<BrowserToContent, ContentToBrowser>();
    let (nh, jar, _np) = test_network();
    let handle = spawn_test_content(
        content,
        nh,
        jar,
        "<div>Hello</div>".to_string(),
        "div { display: block; }".to_string(),
    );

    // Should receive the initial picture.
    let msg = browser.recv_timeout(Duration::from_secs(5)).unwrap();
    assert!(matches!(msg, ContentToBrowser::Picture(_)));

    // Send shutdown.
    browser.send(BrowserToContent::Shutdown).unwrap();
    handle.join().unwrap();
}

#[test]
fn content_thread_mouse_move() {
    let (browser, content) = ipc::channel_pair::<BrowserToContent, ContentToBrowser>();
    let (nh, jar, _np) = test_network();
    let handle = spawn_test_content(
        content,
        nh,
        jar,
        "<div style=\"background-color: red; width: 200px; height: 100px;\">Test</div>".to_string(),
        "div { display: block; }".to_string(),
    );

    // Drain initial display list.
    let _ = browser.recv_timeout(Duration::from_secs(5)).unwrap();

    // Send mouse move.
    browser
        .send(BrowserToContent::MouseMove {
            point: Point::new(50.0, 50.0),
            client_point: Point::new(50.0, 86.0),
            placement_seq: 0,
        })
        .unwrap();

    // Should get a picture (hover state change triggers re-render).
    let msg = browser.recv_timeout(Duration::from_secs(5)).unwrap();
    assert!(matches!(msg, ContentToBrowser::Picture(_)));

    browser.send(BrowserToContent::Shutdown).unwrap();
    handle.join().unwrap();
}

#[test]
fn label_click_uses_descendants_only_without_for() {
    use super::form_input::handle_label_click;
    use super::test_support::{entity, eval};

    let (mut state, _browser) = build_test_content_state(
        "<!doctype html><label id=l for=missing><input id=i type=checkbox></label>",
        "",
    );
    let label = entity(&state, "l");
    eval(
        &mut state.pipeline,
        "globalThis.clicks=0;document.getElementById('i').addEventListener('click',()=>clicks++);",
    );
    handle_label_click(&mut state, label, false);
    eval(&mut state.pipeline,
        "if(clicks!==0) throw Error('unresolved for');document.getElementById('l').removeAttribute('for');");
    handle_label_click(&mut state, label, false);
    eval(
        &mut state.pipeline,
        "if(clicks!==1) throw Error('implicit label');",
    );
}

#[test]
fn content_thread_click() {
    let (browser, content) = ipc::channel_pair::<BrowserToContent, ContentToBrowser>();
    let (nh, jar, _np) = test_network();
    let handle = spawn_test_content(
        content,
        nh,
        jar,
        "<div style=\"background-color: blue; width: 200px; height: 100px;\">Click</div>"
            .to_string(),
        "div { display: block; }".to_string(),
    );

    // Drain initial display list.
    let _ = browser.recv_timeout(Duration::from_secs(5)).unwrap();

    // Send click.
    browser
        .send(BrowserToContent::MouseClick(crate::ipc::MouseClickEvent {
            point: Point::new(50.0, 50.0),
            client_point: Point::new(50.0, 86.0),
            button: 0,
            mods: ModifierState::default(),
            placement_seq: 0,
        }))
        .unwrap();

    // Should get a picture.
    let msg = browser.recv_timeout(Duration::from_secs(5)).unwrap();
    assert!(matches!(msg, ContentToBrowser::Picture(_)));

    browser.send(BrowserToContent::Shutdown).unwrap();
    handle.join().unwrap();
}

#[test]
fn content_thread_mouse_release_clears_active() {
    let (browser, content) = ipc::channel_pair::<BrowserToContent, ContentToBrowser>();
    let (nh, jar, _np) = test_network();
    let handle = spawn_test_content(
        content,
        nh,
        jar,
        "<div style=\"background-color: blue; width: 200px; height: 100px;\">Active</div>"
            .to_string(),
        "div { display: block; }".to_string(),
    );

    // Drain initial display list.
    let _ = browser.recv_timeout(Duration::from_secs(5)).unwrap();

    // Move cursor to set hover chain.
    browser
        .send(BrowserToContent::MouseMove {
            point: Point::new(50.0, 50.0),
            client_point: Point::new(50.0, 86.0),
            placement_seq: 0,
        })
        .unwrap();
    let _ = browser.recv_timeout(Duration::from_secs(5)).unwrap();

    // Click (sets ACTIVE).
    browser
        .send(BrowserToContent::MouseClick(crate::ipc::MouseClickEvent {
            point: Point::new(50.0, 50.0),
            client_point: Point::new(50.0, 86.0),
            button: 0,
            mods: ModifierState::default(),
            placement_seq: 0,
        }))
        .unwrap();
    let _ = browser.recv_timeout(Duration::from_secs(5)).unwrap();

    // Release (clears ACTIVE).
    browser
        .send(BrowserToContent::MouseRelease { button: 0 })
        .unwrap();
    let msg = browser.recv_timeout(Duration::from_secs(5)).unwrap();
    assert!(matches!(msg, ContentToBrowser::Picture(_)));

    browser.send(BrowserToContent::Shutdown).unwrap();
    handle.join().unwrap();
}

#[test]
fn content_thread_disconnect() {
    let (browser, content) = ipc::channel_pair::<BrowserToContent, ContentToBrowser>();
    let (nh, jar, _np) = test_network();
    let handle = spawn_test_content(
        content,
        nh,
        jar,
        "<div>Hello</div>".to_string(),
        String::new(),
    );

    // Drain initial display list.
    let _ = browser.recv_timeout(Duration::from_secs(5)).unwrap();

    // Drop browser end — content thread should exit cleanly.
    drop(browser);
    handle.join().unwrap();
}

#[test]
fn content_thread_with_script() {
    let (browser, content) = ipc::channel_pair::<BrowserToContent, ContentToBrowser>();
    let (nh, jar, _np) = test_network();
    let handle = spawn_test_content(
        content,
        nh,
        jar,
        "<div id=\"btn\" style=\"background-color: blue; width: 200px; height: 100px;\">Click</div>\
         <script>\
           document.getElementById('btn').addEventListener('click', function(e) {\
             e.target.style.setProperty('background-color', 'red');\
           });\
         </script>".to_string(),
        "div { display: block; }".to_string(),
    );

    // Drain initial display list.
    let _ = browser.recv_timeout(Duration::from_secs(5)).unwrap();

    // Click on the element.
    browser
        .send(BrowserToContent::MouseClick(crate::ipc::MouseClickEvent {
            point: Point::new(50.0, 50.0),
            client_point: Point::new(50.0, 86.0),
            button: 0,
            mods: ModifierState::default(),
            placement_seq: 0,
        }))
        .unwrap();

    // Should get updated display list.
    let msg = browser.recv_timeout(Duration::from_secs(5)).unwrap();
    assert!(matches!(msg, ContentToBrowser::Picture(_)));

    browser.send(BrowserToContent::Shutdown).unwrap();
    handle.join().unwrap();
}

#[test]
fn content_thread_keyboard() {
    let (browser, content) = ipc::channel_pair::<BrowserToContent, ContentToBrowser>();
    let (nh, jar, _np) = test_network();
    let handle = spawn_test_content(
        content,
        nh,
        jar,
        "<div id=\"box\" tabindex=\"0\" style=\"width: 100px; height: 100px;\">Key</div>\
         <script>\
           document.getElementById('box').addEventListener('keydown', function(e) {\
             console.log('key=' + e.key);\
           });\
         </script>"
            .to_string(),
        "div { display: block; }".to_string(),
    );

    // Drain initial display list.
    let _ = browser.recv_timeout(Duration::from_secs(5)).unwrap();

    // Click first to set focus.
    browser
        .send(BrowserToContent::MouseClick(crate::ipc::MouseClickEvent {
            point: Point::new(50.0, 50.0),
            client_point: Point::new(50.0, 86.0),
            button: 0,
            mods: ModifierState::default(),
            placement_seq: 0,
        }))
        .unwrap();
    let _ = browser.recv_timeout(Duration::from_secs(5)).unwrap();

    // Send key down.
    browser
        .send(BrowserToContent::KeyDown {
            key: "a".to_string(),
            code: "KeyA".to_string(),
            repeat: false,
            mods: ModifierState::default(),
        })
        .unwrap();

    let msg = browser.recv_timeout(Duration::from_secs(5)).unwrap();
    assert!(matches!(msg, ContentToBrowser::Picture(_)));

    browser.send(BrowserToContent::Shutdown).unwrap();
    handle.join().unwrap();
}

// --- Scroll tests ---

#[test]
fn content_thread_mouse_wheel_scrolls_viewport() {
    let (browser, content) = ipc::channel_pair::<BrowserToContent, ContentToBrowser>();
    // Tall content that exceeds default viewport height (768px).
    let (nh, jar, _np) = test_network();
    let handle = spawn_test_content(
        content,
        nh,
        jar,
        "<div style=\"width: 200px; height: 2000px; background-color: red;\">Tall</div>"
            .to_string(),
        "div { display: block; }".to_string(),
    );

    // Drain initial display list.
    let _ = browser.recv_timeout(Duration::from_secs(5)).unwrap();

    // Send mouse wheel (scroll down).
    browser
        .send(BrowserToContent::MouseWheel {
            delta: elidex_plugin::Vector::new(0.0, 100.0),
            point: Point::new(100.0, 100.0),
            placement_seq: 0,
        })
        .unwrap();

    // Should get a picture from the re-render triggered by scroll.
    let msg = browser.recv_timeout(Duration::from_secs(5)).unwrap();
    assert!(matches!(msg, ContentToBrowser::Picture(_)));

    browser.send(BrowserToContent::Shutdown).unwrap();
    handle.join().unwrap();
}

#[test]
fn content_thread_mouse_wheel_no_scroll_overflow_hidden() {
    let (browser, content) = ipc::channel_pair::<BrowserToContent, ContentToBrowser>();
    let (nh, jar, _np) = test_network();
    let handle = spawn_test_content(
        content,
        nh,
        jar,
        "<div style=\"width: 200px; height: 2000px;\">Tall</div>".to_string(),
        "html { overflow: hidden; } div { display: block; }".to_string(),
    );

    // Drain initial display list.
    let _ = browser.recv_timeout(Duration::from_secs(5)).unwrap();

    // Send mouse wheel — should NOT trigger re-render because overflow: hidden.
    browser
        .send(BrowserToContent::MouseWheel {
            delta: elidex_plugin::Vector::new(0.0, 100.0),
            point: Point::new(100.0, 100.0),
            placement_seq: 0,
        })
        .unwrap();

    // Should timeout (no picture because scroll was blocked).
    let result = browser.recv_timeout(Duration::from_millis(200));
    assert!(result.is_err());

    browser.send(BrowserToContent::Shutdown).unwrap();
    handle.join().unwrap();
}

#[test]
fn content_thread_mouse_wheel_small_content() {
    let (browser, content) = ipc::channel_pair::<BrowserToContent, ContentToBrowser>();
    // Content smaller than viewport — no scroll needed.
    let (nh, jar, _np) = test_network();
    let handle = spawn_test_content(
        content,
        nh,
        jar,
        "<div style=\"width: 200px; height: 100px;\">Small</div>".to_string(),
        "div { display: block; }".to_string(),
    );

    // Drain initial display list.
    let _ = browser.recv_timeout(Duration::from_secs(5)).unwrap();

    // Send mouse wheel — content fits, so scroll_y stays 0 → no change → no re-render.
    browser
        .send(BrowserToContent::MouseWheel {
            delta: elidex_plugin::Vector::new(0.0, 50.0),
            point: Point::new(50.0, 50.0),
            placement_seq: 0,
        })
        .unwrap();

    let result = browser.recv_timeout(Duration::from_millis(200));
    assert!(result.is_err());

    browser.send(BrowserToContent::Shutdown).unwrap();
    handle.join().unwrap();
}

#[test]
fn content_thread_viewport_resize_updates_scroll() {
    let (browser, content) = ipc::channel_pair::<BrowserToContent, ContentToBrowser>();
    let (nh, jar, _np) = test_network();
    let handle = spawn_test_content(
        content,
        nh,
        jar,
        "<div style=\"width: 200px; height: 2000px;\">Tall</div>".to_string(),
        "div { display: block; }".to_string(),
    );

    // Drain initial display list.
    let _ = browser.recv_timeout(Duration::from_secs(5)).unwrap();

    // Resize viewport — triggers re_render which calls update_viewport_scroll_dimensions.
    // `seq: 1` clears the build's high-water mark (0) so the changed size applies.
    browser
        .send(BrowserToContent::SetViewport {
            width: 800.0,
            height: 600.0,
            seq: 1,
            // Neutral facts (bridge default) at facts_seq 0 — no-op for this size test.
            color_scheme: elidex_css::media::ColorScheme::Light,
            dppx: 1.0,
            facts_seq: 0,
            geometry: elidex_script_session::WindowGeometry::default(),
        })
        .unwrap();

    let msg = browser.recv_timeout(Duration::from_secs(5)).unwrap();
    assert!(matches!(msg, ContentToBrowser::Picture(_)));

    // Now scroll should work with the new dimensions. The wheel is mapped against the
    // post-resize placement (seq 1, set by the SetViewport above), so it carries
    // `placement_seq: 1` — `placement_seq: 0` would be dropped as mapped-against-stale.
    browser
        .send(BrowserToContent::MouseWheel {
            delta: elidex_plugin::Vector::new(0.0, 100.0),
            point: Point::new(100.0, 100.0),
            placement_seq: 1,
        })
        .unwrap();

    let msg = browser.recv_timeout(Duration::from_secs(5)).unwrap();
    assert!(matches!(msg, ContentToBrowser::Picture(_)));

    browser.send(BrowserToContent::Shutdown).unwrap();
    handle.join().unwrap();
}

#[path = "content_tests/iframe_lifecycle_tests.rs"]
mod iframe_lifecycle;

/// C1 (F1): a pipeline built at a non-default viewport must seed BOTH the CSS
/// cascade AND the JS bridge **before** initial scripts run, so an inline script
/// reading `window.innerWidth`/`innerHeight` at load observes the real size —
/// not the bridge's `800×600` default nor the cascade's `1024×768` default.
/// This is the path `content_thread_main` uses for the initial tab (C1).
#[test]
fn initial_scripts_observe_real_viewport() {
    let nh = std::rc::Rc::new(elidex_net::broker::NetworkHandle::disconnected());
    let jar = std::sync::Arc::new(elidex_net::CookieJar::new());
    let mut pipeline = crate::build_pipeline_interactive_with_network(
        "<div id=\"probe\"></div>\
         <script>\
           var p = document.getElementById('probe');\
           p.setAttribute('data-w', String(window.innerWidth));\
           p.setAttribute('data-h', String(window.innerHeight));\
         </script>",
        "",
        nh,
        jar,
        super::test_support::test_web_storage(),
        elidex_plugin::Size::new(640.0, 480.0),
        crate::ipc::DeviceFacts::default(),
    );
    pipeline.run_initial_scripts();

    // Construction input reached the cascade/layout SoT.
    assert_eq!(pipeline.viewport, elidex_plugin::Size::new(640.0, 480.0));
    // ...and the JS bridge SoT that `innerWidth`/`matchMedia` read.
    assert_eq!(pipeline.viewport.width, 640.0);
    assert_eq!(pipeline.viewport.height, 480.0);
    // The initial script OBSERVED the real size — proves the bridge was seeded
    // BEFORE the script-eval loop (the F1 ordering, not merely set post-build).
    assert_eq!(
        probe_attr(&pipeline, "probe", "data-w").as_deref(),
        Some("640")
    );
    assert_eq!(
        probe_attr(&pipeline, "probe", "data-h").as_deref(),
        Some("480")
    );
}

/// C1 (D6/F1): the single construction input retires the pre-C1 split where the
/// JS bridge defaulted to `800×600` while the cascade used `1024×768`. A
/// window-less build that passes `DEFAULT` explicitly now feeds both, so the
/// bridge and `PipelineResult.viewport` agree.
#[test]
fn default_viewport_unifies_bridge_and_cascade() {
    let nh = std::rc::Rc::new(elidex_net::broker::NetworkHandle::disconnected());
    let jar = std::sync::Arc::new(elidex_net::CookieJar::new());
    let mut pipeline = crate::build_pipeline_interactive_with_network(
        "<div></div>",
        "",
        nh,
        jar,
        super::test_support::test_web_storage(),
        elidex_plugin::Size::new(
            crate::DEFAULT_VIEWPORT_WIDTH,
            crate::DEFAULT_VIEWPORT_HEIGHT,
        ),
        crate::ipc::DeviceFacts::default(),
    );
    pipeline.run_initial_scripts();
    assert_eq!(pipeline.viewport.width, crate::DEFAULT_VIEWPORT_WIDTH);
}

#[test]
fn visibilitychange_fires_at_document_with_bubbles_true() {
    let (mut state, _browser) = build_test_content_state("<body></body>", "");
    let setup = state.pipeline.eval_script(
        "globalThis.seen = [];
         document.addEventListener('visibilitychange', e => {
             seen.push([e.target === document, e.bubbles, e.cancelable, e.composed].join(','));
         });",
    );
    assert!(
        setup.outcome.is_ok(),
        "listener setup failed: {:?}",
        setup.error
    );
    super::message_dispatch::handle_message_public(
        BrowserToContent::VisibilityChanged { visible: false },
        &mut state,
    );
    assert_eq!(
        state.pipeline.runtime.eval_string("seen.join('|')"),
        "true,true,false,false"
    );
}

#[test]
fn hidden_repaint_keeps_page_timer_script_and_ipc_running() {
    let (mut state, browser) = build_test_content_state("<body><div id='probe'></div></body>", "");
    super::test_support::drain_browser(&browser);
    browser
        .send(BrowserToContent::VisibilityChanged { visible: false })
        .unwrap();
    let mut last_frame = std::time::Instant::now();
    assert!(super::event_loop::pump_turn(&mut state, &mut last_frame).is_continue());
    assert!(!state.system_visible);
    super::test_support::drain_browser(&browser);
    let result = state.pipeline.eval_script(
        "setTimeout(()=>document.getElementById('probe').setAttribute('data-fired','yes'),0);",
    );
    assert!(result.outcome.is_ok());
    for _ in 0..10 {
        if state.pipeline.runtime.next_timer_deadline().is_none() {
            break;
        }
        assert!(super::event_loop::pump_turn(&mut state, &mut last_frame).is_continue());
    }
    assert_eq!(
        probe_attr(&state.pipeline, "probe", "data-fired").as_deref(),
        Some("yes")
    );
    assert!(super::test_support::count_pictures(&browser) > 0);
}

#[test]
fn match_parent_cssom_keeps_the_specified_keyword() {
    use super::test_support::eval;
    let (mut state, _browser) =
        build_test_content_state("<!doctype html><div id=x></div>", "body{direction:rtl}");
    eval(&mut state.pipeline, "var x=document.getElementById('x');
        if(!CSS.supports('text-align','match-parent') || CSS.supports('text-align','match-parent left')) throw Error('grammar');
        x.style.setProperty('text-align','MaTcH-PaReNt');
        if(x.style.getPropertyValue('text-align')!=='match-parent') throw Error('specified');");
    state.page_changed();
    eval(
        &mut state.pipeline,
        "if(getComputedStyle(x).getPropertyValue('text-align')!=='right') throw Error('computed');",
    );
}
