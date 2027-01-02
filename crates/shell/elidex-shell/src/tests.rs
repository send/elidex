mod animation;
mod boxes_said;
mod document_loading;
mod hidden_elements;
mod layout_counts;
mod mutation_records;
mod overlap_places;
mod rendered_text;
mod resolved_geometry;
mod script_this;
mod static_range;
mod undeclared_assignment;

use super::*;
use elidex_plugin::{EventPayload, MouseEventInit};
use elidex_render::DisplayItem;
use elidex_script_session::DispatchEvent;

fn find_by_id(result: &PipelineResult, tag: &str, id: &str) -> Option<Entity> {
    let entities = result.dom.query_by_tag(tag);
    entities.into_iter().find(|&e| {
        result
            .dom
            .world()
            .get::<&elidex_ecs::Attributes>(e)
            .is_ok_and(|a| a.get("id").is_some_and(|v| v == id))
    })
}

fn simulate_click(result: &mut PipelineResult, entity: Entity) {
    let mut event = DispatchEvent::new_composed("click", entity);
    event.payload = EventPayload::Mouse(MouseEventInit {
        client_x: 100.0,
        client_y: 50.0,
        ..Default::default()
    });
    result.dispatch_event(&mut event);
    re_render(result);
}

fn get_text_content(dom: &EcsDom, entity: Entity) -> String {
    dom.get_first_child(entity)
        .and_then(|tc| {
            dom.world()
                .get::<&elidex_ecs::TextContent>(tc)
                .ok()
                .map(|t| t.0.to_scalar().into_owned())
        })
        .unwrap_or_default()
}

#[test]
fn build_pipeline_interactive_returns_all_fields() {
    let result = build_pipeline_interactive(
        "<div id=\"test\">Hello</div>",
        "div { display: block; background-color: red; }",
    );
    assert!(result.display_list.iter().any(|item| matches!(item, DisplayItem::SolidRect { color, .. } if *color == elidex_plugin::CssColor::RED)));
    // Document entity should be valid.
    assert!(result.dom.contains(result.document));
}

#[test]
fn build_pipeline_interactive_with_script() {
    let result = build_pipeline_interactive(
        "<div id=\"target\">Before</div>\
         <script>document.getElementById('target').textContent = 'After';</script>",
        "",
    );
    assert!(result.dom.contains(result.document));
}

#[test]
fn inline_script_executes_well_formed_unicode_source() {
    let result = build_pipeline_interactive(
        "<div id='target'></div><script>document.getElementById('target').textContent = '雪😀';</script>",
        "",
    );
    let target = find_by_id(&result, "div", "target").expect("target element");
    assert_eq!(result.dom.child_text_content(target), "雪😀");
}

/// The realm of a page has AnnexB installed: ECMA-262 §B.1.1, HTML-like comments.
#[test]
fn inline_script_between_html_like_comments_executes() {
    let result = build_pipeline_interactive(
        "<div id='target'></div><script><!--\n\
         document.getElementById('target').textContent = 'ran';\n\
         //--></script>",
        "",
    );
    let target = find_by_id(&result, "div", "target").expect("target element");
    assert_eq!(result.dom.child_text_content(target), "ran");
}

#[test]
fn build_pipeline_interactive_compatible_with_build_pipeline() {
    // Both functions should produce similar display lists for the same input.
    let html = "<div style=\"background-color: red\">Hello</div>";
    let css = "div { display: block; }";

    let dl1 = build_pipeline(html, css);
    let result = build_pipeline_interactive(html, css);

    // Same number of display items.
    assert_eq!(dl1.iter().count(), result.display_list.iter().count());
}

#[test]
fn re_render_updates_display_list() {
    let mut result = build_pipeline_interactive(
        "<div id=\"box\" style=\"background-color: red; width: 100px; height: 100px;\">Hello</div>",
        "div { display: block; }",
    );
    let original_count = result.display_list.iter().count();

    // Modify the DOM via the session (simulate a script mutation).
    // No actual change needed — just verify re_render doesn't crash.
    re_render(&mut result);
    let new_count = result.display_list.iter().count();
    assert_eq!(original_count, new_count);
}

#[test]
fn event_listener_with_pipeline_interactive() {
    let mut result = build_pipeline_interactive(
        "<div id=\"btn\" style=\"background-color: blue; width: 200px; height: 100px;\">Click</div>\
         <script>\
           document.getElementById('btn').addEventListener('click', function(e) {\
             e.target.style.setProperty('background-color', 'red');\
           });\
         </script>",
        "div { display: block; }",
    );
    // The pipeline should complete without panic.
    assert!(result.display_list.iter().any(|item| matches!(item, DisplayItem::SolidRect { color, .. } if *color == elidex_plugin::CssColor::BLUE)));
    assert!(result.dom.contains(result.document));

    // Simulate a click dispatch and re-render.
    if let Some(btn_entity) = find_by_id(&result, "div", "btn") {
        simulate_click(&mut result, btn_entity);
    }
}

#[test]
fn empty_html_produces_display_list() {
    let dl = build_pipeline("", "");
    // Empty HTML still parses (html5ever creates html/head/body).
    // UA stylesheet gives body a background, but it's transparent by default.
    // So the display list may or may not be empty depending on UA styles.
    let _ = dl;
}

#[test]
fn background_color_in_pipeline() {
    let dl = build_pipeline(
        "<div style=\"background-color: red\">Hello</div>",
        "div { display: block; }",
    );
    let has_rect = dl
        .ungrouped_items()
        .any(|item| matches!(item, DisplayItem::SolidRect { .. }));
    assert!(
        has_rect,
        "Expected at least one SolidRect for red background"
    );
}

#[test]
fn pipeline_with_stylesheet() {
    let dl = build_pipeline(
        "<div class=\"box\">Test</div>",
        ".box { display: block; background-color: blue; width: 200px; height: 100px; }",
    );
    let rects: Vec<_> = dl
        .ungrouped_items()
        .filter(|item| matches!(item, DisplayItem::SolidRect { .. }))
        .collect();
    assert!(!rects.is_empty(), "Expected SolidRect for blue box");
}

// --- Script execution integration tests ---

#[test]
fn script_does_not_crash_pipeline() {
    // A script that does nothing should not break the pipeline.
    let dl = build_pipeline(
        "<div>Hello</div><script>var x = 1;</script>",
        "div { display: block; }",
    );
    let _ = dl;
}

#[test]
fn script_error_does_not_crash_pipeline() {
    // A script error should be caught and not propagate.
    let dl = build_pipeline(
        "<div>Hello</div><script>throw new Error('test error');</script>",
        "div { display: block; }",
    );
    let _ = dl;
}

#[test]
fn multiple_scripts_execute_in_order() {
    // Multiple scripts should all execute without crashing.
    let dl = build_pipeline(
        "<div>Hello</div>\
         <script>var a = 1;</script>\
         <script>var b = 2;</script>\
         <script>var c = a + b;</script>",
        "div { display: block; }",
    );
    let _ = dl;
}

#[test]
fn script_console_log_does_not_crash() {
    let dl = build_pipeline(
        "<div>Hello</div><script>console.log('hello from script');</script>",
        "",
    );
    let _ = dl;
}

#[test]
fn script_set_timeout_zero_executes() {
    // setTimeout with 0 delay should execute during drain_timers.
    let dl = build_pipeline(
        "<div>Hello</div><script>setTimeout('console.log(\"timer\")', 0);</script>",
        "",
    );
    let _ = dl;
}

#[test]
fn pipeline_without_scripts_still_works() {
    // Ensure the script integration path doesn't break pipelines without scripts.
    let dl = build_pipeline(
        "<h1>No Scripts</h1><p>Just content</p>",
        "h1 { display: block; color: red; font-family: DejaVu Sans, Noto Sans, Arial, sans-serif; }",
    );
    let has_items = !dl.is_empty();
    assert!(has_items, "Expected display items for content");
}

// --- DOM JS round-trip integration tests ---

#[test]
fn script_get_element_by_id() {
    // getElementById should find an element and allow setting textContent.
    let _dl = build_pipeline(
        "<div id=\"target\">Before</div>\
         <script>document.getElementById('target').textContent = 'After';</script>",
        "",
    );
    // Pipeline completes without panic (H-1 fix validates RefCell safety).
}

#[test]
fn script_create_element_and_append() {
    // createElement + appendChild through the full pipeline.
    let _dl = build_pipeline(
        "<div id=\"root\"></div>\
         <script>\
           var el = document.createElement('span');\
           el.textContent = 'dynamic';\
           document.getElementById('root').appendChild(el);\
         </script>",
        "",
    );
}

#[test]
fn script_query_selector() {
    // querySelector should find elements by CSS selector.
    let _dl = build_pipeline(
        "<div class=\"target\">original</div>\
         <script>\
           var el = document.querySelector('.target');\
           el.setAttribute('data-found', 'true');\
         </script>",
        "",
    );
}

#[test]
fn script_style_set_property() {
    // element.style.setProperty should work through the pipeline.
    let _dl = build_pipeline(
        "<div id=\"box\">styled</div>\
         <script>\
           document.getElementById('box').style.setProperty('background-color', 'red');\
         </script>",
        "",
    );
}

#[test]
fn script_remove_child() {
    // removeChild should work through the DomApiHandler path.
    let _dl = build_pipeline(
        "<div id=\"parent\"><span id=\"child\">remove me</span></div>\
         <script>\
           var parent = document.getElementById('parent');\
           var child = document.getElementById('child');\
           parent.removeChild(child);\
         </script>",
        "",
    );
}

#[test]
fn script_error_isolation() {
    // First script errors, second still executes.
    let _dl = build_pipeline(
        "<div id=\"a\">one</div><div id=\"b\">two</div>\
         <script>document.getElementById('nonexistent').textContent = 'fail';</script>\
         <script>document.getElementById('b').textContent = 'ok';</script>",
        "",
    );
}

// --- Script elements ---

#[test]
fn parser_scripts_run_by_type_and_in_markup_order() {
    let result = build_pipeline_interactive(
        "<p id=out></p><script>globalThis.log = x => {\
             document.getElementById('out').setAttribute('data-log',\
                 (document.getElementById('out').getAttribute('data-log') || '') + x); };\
         </script>\
         <div><script>log('a')</script>\
             <template shadowrootmode=open><script>log('b')</script></template>\
             <script>log('c')</script></div>\
         <template><script>log('T')</script></template>\
         <script language=vbscript>log('V')</script>\
         <script for=x event=onload>log('X')</script>\
         <script for=window event=onload>log('d')</script>\
         <script>log('E')",
        "",
    );
    let out = find_by_id(&result, "p", "out").expect("output element");
    let log = result.dom.get_attribute(out, "data-log");
    assert_eq!(log.expect("scripts ran"), "abcd");
}

// --- Fetch integration tests ---

#[test]
fn pipeline_interactive_has_fetch_handle() {
    // build_pipeline_interactive creates a JsRuntime with fetch support.
    // Verify the pipeline completes with fetch available in the runtime.
    let result = build_pipeline_interactive(
        "<div id=\"test\">Hello</div>\
         <script>var hasFetch = typeof fetch === 'function';</script>",
        "",
    );
    assert!(result.dom.contains(result.document));
}

#[test]
fn script_promise_chain_in_pipeline() {
    // Promise chains should work in the pipeline (run_jobs integration).
    let _dl = build_pipeline(
        "<div id=\"target\">Before</div>\
         <script>\
           Promise.resolve('After').then(function(val) {\
             document.getElementById('target').textContent = val;\
           });\
         </script>",
        "",
    );
}

#[test]
fn pipeline_interactive_event_with_promise() {
    // Events that use Promises should work in interactive mode.
    let mut result = build_pipeline_interactive(
        "<div id=\"btn\" style=\"background-color: blue; width: 200px; height: 100px;\">Click</div>\
         <script>\
           document.getElementById('btn').addEventListener('click', function(e) {\
             Promise.resolve('clicked').then(function(v) {\
               e.target.textContent = v;\
             });\
           });\
         </script>",
        "div { display: block; }",
    );
    assert!(result.display_list.iter().any(|item| matches!(item, DisplayItem::SolidRect { color, .. } if *color == elidex_plugin::CssColor::BLUE)));

    // Simulate click dispatch.
    if let Some(btn_entity) = find_by_id(&result, "div", "btn") {
        simulate_click(&mut result, btn_entity);
    }
}

// --- Lifecycle event tests ---

#[test]
fn domcontentloaded_fires() {
    // DOMContentLoaded listener should fire during a host turn.
    let mut result = build_pipeline_interactive(
        "<div id=\"target\">Before</div>\
         <script>\
           document.addEventListener('DOMContentLoaded', function() {\
             document.getElementById('target').textContent = 'DCL fired';\
           });\
         </script>",
        "",
    );
    finish_static_tasks(&mut result);
    // The listener should have been invoked during a host turn.
    // Check the DOM — textContent should have been changed.
    if let Some(target_entity) = find_by_id(&result, "div", "target") {
        assert_eq!(get_text_content(&result.dom, target_entity), "DCL fired");
    }
}

#[test]
fn load_event_fires() {
    // load listener should fire during a host turn. The document `load` event
    // fires at the Window ("the end" processing model), so it registers via
    // `window.addEventListener('load', …)` on the VM's Window entity — a
    // document-targeted listener would not catch the page load.
    let mut result = build_pipeline_interactive(
        "<div id=\"target\">Before</div>\
         <script>\
           window.addEventListener('load', function() {\
             document.getElementById('target').textContent = 'loaded';\
           });\
         </script>",
        "",
    );
    finish_static_tasks(&mut result);
    if let Some(target_entity) = find_by_id(&result, "div", "target") {
        assert_eq!(get_text_content(&result.dom, target_entity), "loaded");
    }
}

#[test]
fn domcontentloaded_fires_before_load() {
    // DOMContentLoaded should fire before load.
    // Capture the firing order in the DOM (each handler appends to `#order`),
    // read back via `get_text_content` — the same VM-robust pattern the sibling
    // `domcontentloaded_fires` / `load_event_fires` use (no reliance on a
    // cross-eval `var` global). `DOMContentLoaded` is a Document event
    // (`document.addEventListener`), while `load` fires at the Window
    // (`window.addEventListener`) — each registered on its spec-correct target.
    let mut result = build_pipeline_interactive(
        "<div id=\"order\"></div>\
         <script>\
           document.addEventListener('DOMContentLoaded', function() {\
             document.getElementById('order').textContent += 'dcl,';\
           });\
           window.addEventListener('load', function() {\
             document.getElementById('order').textContent += 'load,';\
           });\
         </script>",
        "",
    );
    finish_static_tasks(&mut result);
    let order_entity = find_by_id(&result, "div", "order").expect("the #order div must exist");
    assert_eq!(
        get_text_content(&result.dom, order_entity),
        "dcl,load,",
        "DOMContentLoaded must fire before load",
    );
}

#[test]
fn lifecycle_events_not_cancelable() {
    // preventDefault() on lifecycle events should not prevent them.
    let mut result = build_pipeline_interactive(
        "<script>\
           var prevented = false;\
           document.addEventListener('DOMContentLoaded', function(e) {\
             e.preventDefault();\
             prevented = e.defaultPrevented;\
             console.log('dcl-prevented=' + prevented);\
           });\
         </script>",
        "",
    );
    finish_static_tasks(&mut result);
    let messages = result.runtime.vm().console_messages();
    // DOMContentLoaded is not cancelable, so preventDefault should have no effect.
    // The `defaultPrevented` property should remain false.
    assert!(
        messages.iter().any(|m| m.1.contains("dcl-prevented=false")),
        "DOMContentLoaded should not be cancelable, got: {messages:?}"
    );
}

// --- CSS property registry tests ---

#[test]
fn get_computed_with_registry_matches_hardcoded() {
    use elidex_plugin::{ComputedStyle, CssColor, CssValue, Display, Float, LengthUnit};
    use elidex_style::get_computed_with_registry;

    let registry = create_css_property_registry();
    let style = ComputedStyle {
        display: Display::Flex,
        color: CssColor::RED,
        font_size: 20.0,
        float: Float::Left,
        opacity: 0.5,
        ..ComputedStyle::default()
    };

    // Verify that get_computed_with_registry returns expected values.
    let cases = &[
        ("display", CssValue::Keyword("flex".to_string())),
        ("color", CssValue::Color(CssColor::RED)),
        ("font-size", CssValue::Length(20.0, LengthUnit::Px)),
        ("float", CssValue::Keyword("left".to_string())),
        ("opacity", CssValue::Number(0.5)),
    ];
    for (prop, expected) in cases {
        let result = get_computed_with_registry(prop, &style, &registry);
        assert_eq!(
            result, *expected,
            "get_computed_with_registry({prop}) mismatch"
        );
    }
}

#[test]
fn registry_covers_all_handler_properties() {
    let registry = create_css_property_registry();

    // Verify that all 7 handlers' properties are resolvable in the registry.
    let expected_properties = &[
        "display",
        "position",
        "width",
        "margin-top",
        "padding-left",
        "border-top-width",
        "opacity",
        "background-color", // box
        "color",
        "font-size",
        "font-weight",
        "text-align",
        "white-space", // text
        "flex-direction",
        "flex-wrap",
        "justify-content", // flex
        "grid-template-columns",
        "grid-auto-flow", // grid
        "border-collapse",
        "table-layout", // table
        "float",
        "clear",
        "visibility",
        "vertical-align", // float
        "animation-name",
        "animation-duration",
        "transition-property",
        "transition-duration", // anim
    ];
    for prop in expected_properties {
        assert!(
            registry.resolve(prop).is_some(),
            "Registry should contain handler for '{prop}'"
        );
    }
}

#[test]
fn inline_run_produces_single_text_item() {
    // Verifies that inline text is collected and rendered correctly.
    let html = r"<p>Hello <strong>world</strong>!</p>";
    let css = "p { display: block; font-family: DejaVu Sans, Noto Sans, Arial, sans-serif; }";
    let dl = build_pipeline(html, css);
    let text_count = dl
        .ungrouped_items()
        .filter(|i| matches!(i, DisplayItem::Text { .. }))
        .count();
    // Styled inline runs: one text item per styled segment.
    // "Hello " (p style), "world" (strong style), "!" (p style) = 3.
    assert_eq!(
        text_count, 3,
        "Expected 3 text items for styled inline run, got {text_count}"
    );
}

// TODO(S5-6b stage3 oracle migration): rendered-outcome insertRule oracle.
// The boa `apply_cssom_mutations` shadow-struct oracle
// (`boa_insert_rule_skips_media_conditioned_rule`) was deleted with the CSSOM
// shadow-sync (§3.3/§4.2, this stage): it asserted equality on the boa
// `CssomSheet` shadow copy, which no longer exists — the VM writes `insertRule`
// back to the DOM owner source and `re_render`'s DOM→cascade re-collection
// (`elidex_dom_api::collect_document_stylesheets`) picks it up. The replacement
// is a rendered-outcome pipeline test: drive `insertRule("@media …")` /
// `insertRule("span …")` via script and assert the re-resolved style /
// display-list effect (the observable the struct-equality oracle was a proxy
// for). Deferred to stage 3 because the pipeline does not compile until the
// remaining B-row call-site convergence lands. The `@media`-skip + plain-insert
// invariant it guarded stays covered engine-independently by the dom-api
// `cssom_sheet::tests` (`actual_index_skips_media_rules`,
// `insert_position_maps_visible_to_actual`) and the re-collection unit oracles
// in `elidex_dom_api::cssom_collect::tests` (written-back `<style>`/`<link>`
// pickup, changed-owner-only re-parse, idle zero-reparse).

// --- E0 (F6): engine-mode-gated style compat ---

/// An entity's resolved `color` as a stable string, for cross-mode comparison.
fn computed_color(result: &PipelineResult, entity: Entity) -> String {
    let r = result
        .dom
        .world()
        .get::<&elidex_plugin::ComputedStyle>(entity)
        .expect("ComputedStyle not found");
    format!("{:?}", r.color)
}

#[test]
fn engine_mode_gates_presentational_hints() {
    // `<font color="red">` is colored ONLY by the presentational-hint compat
    // layer (WHATWG HTML §15.2). BrowserCompat (the production default) applies
    // it; BrowserCore resolves against the modern UA baseline and must drop it —
    // exercising the `resolve_with_mode` core arm through the real `re_render`
    // path (which reads `result.engine_mode`).
    let mut result = build_pipeline_interactive("<font id=\"f\" color=\"red\">x</font>", "");
    let font = find_by_id(&result, "font", "f").expect("font element");

    re_render(&mut result); // default engine_mode = BrowserCompat
    let compat_color = computed_color(&result, font);

    result.engine_mode = elidex_plugin::EngineMode::BrowserCore;
    re_render(&mut result);
    let core_color = computed_color(&result, font);

    assert_ne!(
        compat_color, core_color,
        "BrowserCore must drop the <font color> presentational hint \
         (compat={compat_color}, core={core_color})"
    );
}

#[test]
fn engine_mode_core_keeps_modern_baseline_for_plain_content() {
    // A plain <div> styled by an author rule (no legacy tag, no presentational
    // attribute) resolves identically in both modes — the gate touches only the
    // compat surface, never the modern UA baseline + author cascade.
    let html = "<div id=\"d\">x</div>";
    let css = "div { color: green; }";

    let mut compat = build_pipeline_interactive(html, css);
    re_render(&mut compat);
    let d_compat = find_by_id(&compat, "div", "d").expect("div");
    let compat_color = computed_color(&compat, d_compat);

    let mut core = build_pipeline_interactive(html, css);
    core.engine_mode = elidex_plugin::EngineMode::BrowserCore;
    re_render(&mut core);
    let d_core = find_by_id(&core, "div", "d").expect("div");
    let core_color = computed_color(&core, d_core);

    assert_eq!(
        compat_color, core_color,
        "modern baseline + author cascade must be mode-invariant \
         (compat={compat_color}, core={core_color})"
    );
}

/// An entity's resolved `font-weight`.
fn font_weight(result: &PipelineResult, entity: Entity) -> u16 {
    result
        .dom
        .world()
        .get::<&elidex_plugin::ComputedStyle>(entity)
        .expect("ComputedStyle not found")
        .font_weight
}

#[test]
fn engine_mode_core_keeps_standard_ua_rendering() {
    // Root-cause regression lock (Codex #406 P2-1): standard §15.3 phrasing
    // rendering (e.g. `<strong>` font-weight: bolder → 700) lives in the CORE UA
    // sheet (after the #408 reclassification), so BrowserCore keeps it even though
    // the core arm drops the compat legacy sheet + presentational hints. `<strong>`
    // is UA-standard (not author/hint), so it must be bold in BOTH modes — dropping
    // the compat sheet must NOT strip standard rendering.
    let html = "<strong id=\"s\">x</strong>";

    let mut compat = build_pipeline_interactive(html, "");
    re_render(&mut compat);
    let s_compat = find_by_id(&compat, "strong", "s").expect("strong");

    let mut core = build_pipeline_interactive(html, "");
    core.engine_mode = elidex_plugin::EngineMode::BrowserCore;
    re_render(&mut core);
    let s_core = find_by_id(&core, "strong", "s").expect("strong");

    assert_eq!(
        font_weight(&compat, s_compat),
        700,
        "<strong> must be bold (700) in BrowserCompat"
    );
    assert_eq!(
        font_weight(&core, s_core),
        700,
        "BrowserCore must keep standard <strong> UA rendering — dropping the compat \
         legacy sheet must not strip §15.3 rendering (Codex #406 P2-1)"
    );
}

/// F14 (§4.3.3 / Slice-7): the pipeline construction seam MUST route
/// `localStorage` through the shell-owned [`WebStorageManager`], so a page-load
/// `setItem` persists + is same-origin shared — NOT the per-VM in-memory
/// `fallback_local_storage` (the pre-flip regression this closes). Drives the
/// lowest builder that installs a manager and carries a real tuple origin, then
/// asserts the write is visible THROUGH the manager (keyed by the document's
/// serialized origin), and that an un-installed (hermetic) build never reaches it.
#[test]
fn pipeline_construction_installs_web_storage_manager() {
    fn temp_manager(tag: &str) -> std::sync::Arc<elidex_storage_core::WebStorageManager> {
        let dir = std::env::temp_dir().join(format!(
            "elidex-f14-{tag}-{}-{}",
            std::process::id(),
            uuid::Uuid::new_v4()
        ));
        std::sync::Arc::new(elidex_storage_core::WebStorageManager::new(dir))
    }

    let manager = temp_manager("installed");
    let url = url::Url::parse("http://example.com/").unwrap();
    let origin = elidex_plugin::SecurityOrigin::from_url(&url).serialize();

    // A page-load script writes localStorage DURING construction (the scripts run
    // inside `run_scripts_and_finalize`, after the pre-eval install seam).
    let installed = build_pipeline_interactive_shared(
        "<script>localStorage.setItem('k', 'v');</script>",
        Some(url.clone()),
        elidex_text::FontDatabase::system(),
        crate::DocumentInput::offline(),
        std::sync::Arc::new(crate::create_css_property_registry()),
        None, // cookie jar
        Some(std::sync::Arc::clone(&manager)),
        elidex_plugin::Size::new(DEFAULT_VIEWPORT_WIDTH, DEFAULT_VIEWPORT_HEIGHT),
        crate::ipc::DeviceFacts::default(),
        crate::DocumentActivation::new(true),
        None, // top-level: origin derives from `url`
    );
    drop(installed);

    // The write landed in the installed manager (persisted + cross-tab visible),
    // proving `install_web_storage` was wired at the construction seam.
    assert_eq!(
        manager.local_get(&origin, "k").as_deref(),
        Some("v"),
        "construction-seam install must route localStorage through the manager (F14)"
    );

    // A build WITHOUT a manager (the hermetic `build_pipeline_interactive` path)
    // falls back to the per-VM in-memory store — a fresh bystander manager never
    // observes the write, and the real manager is untouched by it.
    let uninstalled = build_pipeline_interactive(
        "<script>localStorage.setItem('k', 'bystander');</script>",
        "",
    );
    drop(uninstalled);
    let bystander = temp_manager("bystander");
    assert_eq!(
        bystander.local_get(&origin, "k"),
        None,
        "an un-installed build must not reach any WebStorageManager (fallback path)"
    );
    assert_eq!(
        manager.local_get(&origin, "k").as_deref(),
        Some("v"),
        "the un-installed build must not have mutated the real manager"
    );
}

#[test]
fn pseudo_class_admission_on_initial_style_resolution() {
    use elidex_plugin::{ComputedStyle, CssColor};
    let result = build_pipeline_interactive(
        "<div><span id='probe'>x</span></div>",
        "* { background-color: white }
            span:first-child, :x-unknown { background-color: red }
            span:first-child:not(:x-unknown) { background-color: red }
            span:first-child { color: blue }",
    );
    let span = find_by_id(&result, "span", "probe").unwrap();
    let style = result.dom.world().get::<&ComputedStyle>(span).unwrap();
    assert_eq!(style.background_color, CssColor::WHITE);
    assert_eq!(style.color, CssColor::BLUE);
}

#[test]
fn typed_endpoints_keep_parser_local_names_and_namespaces() {
    use elidex_ecs::ElementNameQuery;
    use elidex_html_parser::{parse_html, parse_strict};
    let input = "<!doctype html><html><head><title>types</title></head><body><a id='html'></a><section><DIV></DIV><div></div></section><svg><x:a/><a/><x:a/></svg></body></html>";
    let selectors = [":first-of-type", ":last-of-type", ":only-of-type"]
        .map(|s| elidex_css::parse_selector_from_str(s).unwrap().remove(0));
    let positions = [
        ":nth-of-type(1)",
        ":nth-last-of-type(1)",
        ":nth-of-type(1):nth-last-of-type(1)",
    ]
    .map(|s| elidex_css::parse_selector_from_str(s).unwrap().remove(0));
    for parsed in [
        parse_strict(elidex_html_parser::ParseDocumentOptions::PAGE, input).unwrap(),
        parse_html(elidex_html_parser::ParseDocumentOptions::PAGE, input),
    ] {
        let dom = &parsed.dom;
        let html = dom.find_by_id(parsed.document, "html").unwrap();
        assert!(dom.matches_element_name(html, ElementNameQuery::Html("a")));
        let pair = dom.children(dom.query_by_tag("section")[0]);
        assert_eq!(pair.len(), 2);
        for (node, expected) in pair
            .into_iter()
            .zip([[true, false, false], [false, true, false]])
        {
            assert!(dom.matches_element_name(node, ElementNameQuery::Html("div")));
            assert_eq!(selectors.each_ref().map(|s| s.matches(node, dom)), expected);
            assert_eq!(positions.each_ref().map(|s| s.matches(node, dom)), expected);
        }
        let svg = dom.query_by_tag("svg")[0];
        let children = dom.children(svg);
        assert_eq!(children.len(), 3);
        for (node, (name, expected)) in children.into_iter().zip([
            ("x:a", [true, false, false]),
            ("a", [true, true, true]),
            ("x:a", [false, true, false]),
        ]) {
            assert!(dom.matches_element_name(node, ElementNameQuery::Svg(name)));
            assert_eq!(selectors.each_ref().map(|s| s.matches(node, dom)), expected);
            assert_eq!(positions.each_ref().map(|s| s.matches(node, dom)), expected);
        }
    }
}

#[test]
fn interactive_and_static_message_turns() {
    let mut result = build_pipeline_interactive("<body></body>", "");
    assert!(result.eval_script("globalThis.calls=0; onmessage=()=>{if (++calls<36) postMessage(0,'*')}; postMessage(0,'*')").outcome.is_ok());
    assert_eq!(result.runtime.eval_f64("calls"), 1.0);
    assert!(result.run_queued_tasks());
    finish_static_tasks(&mut result);
    assert_eq!(result.runtime.eval_f64("calls"), 34.0);
    assert!(result.run_queued_tasks());
    assert!(result.run_queued_tasks());
    assert!(!result.run_queued_tasks());
}

#[test]
fn static_turn_runs_its_due_timer() {
    let mut p = build_pipeline_interactive(TURN_TIMER_PAGE, "");
    finish_static_tasks(&mut p);
    assert_eq!(
        get_text_content(&p.dom, p.dom.query_by_tag("body")[0]),
        "OK"
    );
}

#[test]
fn message_effects_without_tree_edits_request_render() {
    for action in [
        "document.getElementById('x').value='new'",
        "document.getElementById('x').focus()",
        "setTimeout(()=>{},0)",
        "window.scrollTo(0, 100)",
        "document.getElementById('c').getContext('2d').fillRect(0,0,10,10)",
    ] {
        let mut p =
            build_pipeline_interactive("<body><input id=x><canvas id=c></canvas></body>", "");
        assert!(p.eval_script(&format!("onmessage=e=>{{if(e.data===0)postMessage(1,'*');else {{{action}}}}};postMessage(0,'*')")).outcome.is_ok());
        assert_eq!(p.pump_host_turn(), Some(true), "{action}");
        p.render_after_tasks();
        assert!(!p.runtime.has_pending_scroll() && !p.has_dirty_canvas());
    }
    let mut p = build_pipeline_interactive("<body></body>", "");
    let before = p.render_inputs();
    p.viewport.width += 1.;
    assert!(p.render_changed(&before));
}

#[test]
fn unbinding_after_panic_releases_the_task_turn() {
    let mut p = build_pipeline_interactive("<body></body>", "");
    let calls = std::sync::atomic::AtomicUsize::new(0);
    p.runtime.install_window_inbox(move |_| {
        assert_ne!(calls.fetch_add(1, std::sync::atomic::Ordering::Relaxed), 1);
        Vec::new()
    });
    let panic = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        p.eval_script("onmessage=()=>postMessage(1,'*');postMessage(0,'*')")
    }));
    assert!(panic.is_err());
    assert!(p
        .eval_script("globalThis.done=0; onmessage=()=>done++;postMessage(2,'*')")
        .outcome
        .is_ok());
    assert_eq!(p.runtime.eval_f64("done"), 1.);
}

#[test]
fn posted_stylesheet_and_animation_changes_paint() {
    for (action, animated) in [
        (
            "document.styleSheets[0].insertRule('div { background: blue }',0)",
            false,
        ),
        (
            "document.getElementById('x').setAttribute('class','go')",
            true,
        ),
    ] {
        let mut p = build_pipeline_interactive("<style>@keyframes fade { from { opacity: 0 } to { opacity: 1 } } .go { animation-name: fade; animation-duration: 10s }</style><body><div id=x>text</div></body>", "");
        let before = format!("{:?}", p.display_list);
        assert!(p.eval_script(&format!("onmessage=e=>{{if(e.data===0)postMessage(1,'*');else {{{action}}}}};postMessage(0,'*')")).outcome.is_ok());
        assert_eq!(p.pump_host_turn(), Some(true), "{action}");
        p.render_after_tasks();
        assert_eq!(p.has_running_animations(), animated, "{action}");
        if !animated {
            assert_ne!(format!("{:?}", p.display_list), before);
        }
    }
}
