//! Internal pipeline helpers: script execution, lifecycle event dispatch, and
//! the `build_pipeline_*` builder family (co-located with [`PreEvalFrameState`] and
//! the `prepare_script_runtime` chokepoint they feed).

use std::rc::Rc;
use std::sync::Arc;

use elidex_css::Stylesheet;
use elidex_dom_compat::parse_compat_stylesheet_with_registry;
use elidex_ecs::EcsDom;
use elidex_ecs::Entity;
use elidex_html_parser::parse_progressive_str;
use elidex_js::ElidexJsEngine;
use elidex_layout::layout_tree;
use elidex_navigation::prepare_inline_scripts;
use elidex_render::build_display_list;
use elidex_script_session::{DispatchEvent, HostDriver, ScriptContext, ScriptEngine, SessionCore};
use elidex_text::FontDatabase;

use elidex_plugin::ViewportOverflow;

use elidex_plugin::{EngineMode, SandboxingFlagSet, Size, Vector};

use crate::animation::initialize_document_animations;
use crate::{
    create_css_property_registry, resolve_with_mode, PipelineResult, DEFAULT_VIEWPORT_HEIGHT,
    DEFAULT_VIEWPORT_WIDTH,
};

/// Frame state installed on the JS bridge **before the first eval**. It bundles
/// two concerns that share the same pre-eval install point but not the same
/// spec role: `origin` / `sandbox_flags` / `iframe_depth` are **security**
/// (WHATWG HTML §7.1.5 sandboxing / §7.1.1 origin), while `referrer` is
/// **navigation metadata** (§4.8.5) — hence the neutral `PreEvalFrameState`
/// name rather than a security-only one.
///
/// Carried by the iframe load paths (`content/iframe/load.rs`, including the
/// OOP thread's initial build and its `Navigate` re-build in
/// `content/iframe/thread.rs`) into the pipeline builders so
/// `prepare_script_runtime` installs it at the same pre-eval seam that
/// seeds the cookie jar / viewport / device facts.
/// Invariant (S5-4b, closes `#11-iframe-origin-before-initial-scripts`):
/// **the installs precede the first eval on ALL iframe paths**
/// (in-process AND out-of-process) — a sandboxed iframe's initial scripts must
/// observe the opaque origin (and the sandbox flags, e.g. the `allow-scripts`
/// eval gate), not the URL-derived tuple origin. This is the `set_origin`
/// contract the engine documents (`elidex-js` `HostData::set_origin`: the
/// embedder "installs it before scripts run"). `None` = top-level document
/// (origin derived from the URL, unsandboxed, depth 0).
pub struct PreEvalFrameState {
    /// The document origin, with sandbox / credentialless opaqueness already
    /// applied (`apply_sandbox_origin`).
    pub origin: elidex_plugin::SecurityOrigin,
    /// Parsed `sandbox` attribute flag set (`unsandboxed()` = no `sandbox`
    /// attribute).
    pub sandbox_flags: elidex_plugin::SandboxingFlagSet,
    /// Iframe nesting depth (`MAX_IFRAME_DEPTH` enforcement across `EcsDom`s).
    pub iframe_depth: usize,
    /// Whether this is a `credentialless` iframe. Persisted on the bridge (like
    /// the sandbox flags) so a same-frame navigation can re-derive the opaque
    /// origin a credentialless browsing context keeps across navigations. Note
    /// the credentialless→opaque-origin semantics itself is pre-existing
    /// (`apply_sandbox_origin`, predates S5-4b); `PreEvalFrameState` only carries
    /// the flag so `Navigate` stays consistent with the initial load.
    pub credentialless: bool,
    /// The document's referrer — the parent document URL for an iframe (WHATWG
    /// HTML §4.8.5). Installed at the same pre-eval chokepoint as origin/flags
    /// so the initial scripts read a populated `document.referrer` instead of
    /// `""`. `None` = no referrer (top-level, or parent has no URL). Already a
    /// parsed `url::Url` (the `compute_referrer` output is parsed once at the
    /// construction site) so the pre-eval seam hands it to the engine's
    /// `set_navigation_referrer(Option<url::Url>)` without re-parsing.
    pub referrer: Option<url::Url>,
}

/// Deferred inputs for deriving a (sub-)frame's [`PreEvalFrameState`] **after** the
/// document loads — used by the URL-loading rebuild (`build_pipeline_from_url`,
/// the OOP iframe `Navigate` path) where the origin must come from the final
/// post-redirect `loaded.url`, not the requested URL (S5-4b F-a/F-c). The
/// srcdoc / inherited-origin paths derive their origin before the build and
/// pass a fully-formed [`PreEvalFrameState`] instead.
pub struct PreEvalFrameInputs {
    /// Parsed `sandbox` attribute flag set (`unsandboxed()` = no `sandbox`
    /// attribute).
    pub sandbox_flags: elidex_plugin::SandboxingFlagSet,
    /// Whether this is a `credentialless` iframe (opaques the origin).
    pub credentialless: bool,
    /// Iframe nesting depth.
    pub iframe_depth: usize,
    /// Referrer URL (parent document URL); carried across the rebuild unchanged.
    pub referrer: Option<url::Url>,
}

// `PreEvalFrameInputs::into_pre_eval_state` (the post-redirect origin
// derivation) lives in `content/iframe/load.rs`, beside the `apply_sandbox_origin`
// policy it applies — see that module. Keeping the derivation next to its policy
// lets `apply_sandbox_origin` stay private to `content/iframe`; the URL-loading
// builder below (`build_pipeline_from_url`) invokes the resolver by method
// dispatch rather than reaching up into the sandbox-origin policy.

/// Dispatch one UA/lifecycle event through the §4.1 batch-bind bracket — the
/// free-function analog of [`PipelineResult::dispatch_event`] for the pipeline
/// builders (`transition_ready_state` / `dispatch_lifecycle_events`), which hold
/// `session`/`dom`/`document` as separate `&mut` params rather than as a
/// `PipelineResult`. Under the VM, `script_dispatch_event` → `call_listener`
/// asserts the VM BOUND for every listener kind; a bare (unbracketed) dispatch
/// panics "call_listener while unbound".
/// So every dispatch is bracketed exactly like `dispatch_event`: build
/// `ScriptContext` ONCE, bind, drive `script_dispatch_event` under the SAME
/// `&mut ctx`, unbind (RAII-guarded, panic-safe). The post-dispatch
/// microtask/CE-reaction checkpoint is owned by `script_dispatch_event` (it
/// drains after the listener walk), so this fn must NOT drain again — a second
/// checkpoint would run a reaction-queued task (e.g. `postMessage`) in THIS
/// dispatch turn instead of the next. Sequential brackets (this + a following
/// `flush_with_ce_reactions`) never overlap, so the bound `*mut dom` aliasing
/// contract holds.
#[allow(unsafe_code)]
/// Returns `true` if a listener called `preventDefault()` (for the cancelable
/// `beforeunload` gate; the non-cancelable UA/lifecycle callers ignore it).
fn dispatch_event_bracketed(
    runtime: &mut ElidexJsEngine,
    session: &mut SessionCore,
    dom: &mut EcsDom,
    document: Entity,
    event: &mut DispatchEvent,
) -> bool {
    let mut ctx = ScriptContext::new(session, dom, document);
    // SAFETY: mirrors `PipelineResult::dispatch_event` — `ctx` outlives the
    // bracket and neither this fn nor the trait methods touch `ctx.session` /
    // `ctx.dom` through a `&mut` while bound (they use the bound pointers).
    unsafe {
        runtime.with_bound(&mut ctx, |engine, ctx| {
            elidex_script_session::script_dispatch_event(engine, event, ctx)
        })
    }
}

/// Flush pending DOM mutations, then deliver the resulting records to the
/// engine (record→CE enqueue + `MutationObserver` delivery) and drain the CE
/// reactions — S5-6b §4.3.1 CE-loop dissolve.
///
/// `session.flush` runs OUTSIDE any batch bracket (it takes `&mut dom`, which
/// the bound `*mut dom` aliasing contract forbids overlapping). Only when it
/// yields records — under the VM the common VM-native case is EMPTY (see
/// [`re_render`](crate::re_render)) — is a single bracket opened for the
/// assume-bound `deliver_mutation_records` + `drain_reactions`.
#[allow(unsafe_code)]
fn flush_with_ce_reactions(
    runtime: &mut ElidexJsEngine,
    session: &mut SessionCore,
    dom: &mut EcsDom,
    document: Entity,
) {
    let records: Vec<_> = session.flush(dom);
    if records.is_empty() {
        return;
    }
    let mut ctx = ScriptContext::new(session, dom, document);
    // SAFETY: `ctx` outlives the bracket and neither the caller nor the trait
    // methods touch `ctx.session` / `ctx.dom` through a `&mut` while bound (they
    // use the bound pointers). `records` is owned outside and does not alias
    // `ctx`. Same `with_bound` contract as the `PipelineResult` chokepoints.
    unsafe {
        runtime.with_bound(&mut ctx, |engine, ctx| {
            engine.deliver_mutation_records(&records);
            engine.drain_reactions(ctx);
        });
    }
}

/// Install the browsing context, styles and runtime inputs before author callbacks.
#[allow(clippy::too_many_arguments)]
fn prepare_script_runtime(
    dom: &mut EcsDom,
    document: Entity,
    stylesheets: &[Stylesheet],
    network_handle: Option<Rc<elidex_net::broker::NetworkHandle>>,
    cookie_jar: Option<std::sync::Arc<elidex_net::CookieJar>>,
    web_storage: Option<Arc<elidex_storage_core::WebStorageManager>>,
    current_url: Option<&url::Url>,
    registry: &elidex_plugin::CssPropertyRegistry,
    viewport: Size,
    device_facts: crate::ipc::DeviceFacts,
    engine_mode: EngineMode,
    activation: crate::DocumentActivation,
    pre_eval_state: Option<PreEvalFrameState>,
    history_state: Option<Vec<u8>>,
) -> (SessionCore, ElidexJsEngine, ViewportOverflow) {
    dom.activate_iframe_containers(document);
    if pre_eval_state
        .as_ref()
        .is_some_and(|s| !elidex_plugin::sandbox::scripting_enabled(s.sandbox_flags))
    {
        dom.world_mut()
            .insert_one(document, elidex_style::ua::ScriptingDisabled)
            .expect("active document");
    }
    dom.set_document_visibility(document, activation.visible);
    let stylesheet_refs: Vec<&Stylesheet> = stylesheets.iter().collect();

    // Initial style resolution (with compat layer) at the real content-area
    // viewport — so `@media (width)` evaluates correctly at the first cascade.
    let viewport_overflow = resolve_with_mode(
        dom,
        &stylesheet_refs,
        registry,
        viewport,
        device_facts.media_environment(viewport),
        engine_mode,
    );

    // Script execution phase.
    // S5-6b construction chokepoint (§3.1 / §5 item 2): boa
    // `JsRuntime::with_network` → VM `ElidexJsEngine::new()` + trait installs.
    // `ElidexJsEngine::new()` installs a `HostData` by construction
    // (`engine.rs`), so the cookie-jar / origin / sandbox / web-storage installs
    // below all land on a live host context (they are NOT inert).
    let mut runtime = ElidexJsEngine::new();
    if let Some(handle) = network_handle {
        runtime.install_network_handle(handle);
    }
    // B4/§4.3.3 web-storage install: route `localStorage` through the shell-owned
    // process-wide `WebStorageManager` (disk-backed, origin-scoped, shared across
    // same-origin browsing contexts) BEFORE the first eval, so page-load scripts
    // observe persisted + cross-tab-shared storage. Without an installed manager
    // (`None` — the hermetic test / standalone-unconfigured path) the Storage
    // natives fall back to the per-VM in-memory `fallback_local_storage`, cleared
    // on `Vm::unbind`. The production shell path always passes `Some` (F14).
    if let Some(manager) = web_storage {
        runtime.install_web_storage(manager);
        // F14 no-silent-regression pin: the install must have landed on a live
        // host context (a future construction site cannot pass a manager yet
        // silently regress to the in-memory fallback). Cheap read of the backing
        // `HostData`; only compiled in debug builds.
        debug_assert!(
            runtime.web_storage_installed(),
            "web-storage install did not reach an installed HostData at the \
             pipeline construction seam — localStorage would silently regress to \
             the per-VM in-memory fallback (F14)"
        );
    }
    // Set cookie jar BEFORE script execution so document.cookie works during page load.
    if let Some(jar) = cookie_jar {
        // B23: boa `.bridge().set_cookie_jar` → trait `install_cookie_jar`.
        runtime.install_cookie_jar(jar);
    }

    if let Some(url) = current_url {
        // B23b: `set_current_url` is trait-identical (does not require HostData).
        runtime.set_current_url(Some(url.clone()));
        // Top-level document (`pre_eval_state: None`): unsandboxed, origin
        // derived from the URL.
        if pre_eval_state.is_none() {
            // B23: `.bridge().set_origin` → trait `set_origin`.
            runtime.set_origin(elidex_plugin::SecurityOrigin::from_url(url));
        }
    }

    // Security-install chokepoint (S5-4b): sandbox flags + origin + iframe
    // depth land BEFORE the first eval below, so a frame's *initial* scripts
    // already observe them — the `allow-scripts` eval gate applies to the
    // initial scripts, and a sandboxed (no `allow-same-origin`) iframe's
    // scripts see the opaque origin, never the URL-derived tuple origin
    // (WHATWG HTML §7.1.5 sandboxed scripts / sandboxed origin flags; the
    // engine's `set_origin` contract, `elidex-js` `HostData::set_origin` —
    // installed "before scripts run"). The out-of-process iframe path routes
    // through this SAME seam: its thread-side builds (`iframe/load.rs`
    // `make_out_of_process_entry`, `iframe/thread.rs` `handle_navigate`) pass
    // `Some` too — no post-build install sequence anywhere. Closes
    // `#11-iframe-origin-before-initial-scripts`.
    if let Some(state) = pre_eval_state {
        // B23: `.bridge().set_*` → trait methods (1:1 name/signature).
        runtime.set_sandbox_flags(state.sandbox_flags);
        runtime.set_origin(state.origin);
        runtime.set_iframe_depth(state.iframe_depth);
        // TODO(S5-6b stage2 — B19/§4.5 credentialless is shell-owned): the VM has
        // no `set_credentialless` (its behavior derives from `set_origin`, S5-4b);
        // `credentialless` moves to the shell's `PreEvalFrameState` SoT. Dropped
        // here (was `runtime.bridge().set_credentialless(state.credentialless)`).
        let _ = state.credentialless;
        // Referrer rides the same pre-eval install so the initial scripts read a
        // populated `document.referrer` (the parent document URL, §4.8.5), not
        // the empty default — previously a post-build `set_referrer` landed it
        // only after the initial scripts had already run (and never on the OOP
        // path).
        // B23: `.bridge().set_referrer` → trait `set_navigation_referrer`. Both
        // take `Option<url::Url>` (`PreEvalFrameState.referrer` is parsed once at
        // its `compute_referrer` construction site), so the seam is a plain move —
        // no parse-adapter. The engine sanitises (fragment/userinfo strip) on store.
        runtime.set_navigation_referrer(state.referrer.clone());
    }

    // Seed the JS bridge viewport + device facts BEFORE running scripts so initial
    // scripts read the real `window.innerWidth`/`matchMedia`/`devicePixelRatio` (the
    // bridge defaults to 800×600 / 1× / Light otherwise). This is the bridge half of
    // the single construction-input injection (`prepare_script_runtime` feeds
    // cascade + bridge + layout from one `viewport`+`device_facts`); it mirrors the
    // per-message resize / `SetDeviceFacts` paths (`event_loop.rs`). Device facts ride
    // the same construction seam as the size (C3) so a tab on a HiDPI / dark display
    // is born with the right `devicePixelRatio` + `prefers-color-scheme`, not 1×/Light
    // raced-in after the first script.
    // B20/§4.3.5 media-environment seed (F4): boa seeded the bridge with three
    // separate setters (`set_viewport` / `set_device_pixel_ratio` /
    // `set_color_scheme`). The VM model INVERTS this into ONE fused push, so the
    // first paint's `matchMedia`/`devicePixelRatio`/`innerWidth` read the real facts
    // (not the VM default environment — the C3 regression this closes).
    // `set_screen_dimensions` (monitor dims) + the `VisualViewport` producer stay
    // DEFERRED to slot `#11-screen-monitor-dimensions-producer`: no monitor-dimension
    // source is plumbed (winit's `current_monitor` is not wired), boa never had a
    // screen setter either, and the flip-gate §A parity audit closed `window.screen`
    // — so `window.screen` reading the VM default IS boa parity.
    runtime.set_media_environment(
        f64::from(viewport.width),
        f64::from(viewport.height),
        device_facts.dppx,
        device_facts.color_scheme,
        device_facts.reduced_motion,
    );

    // Seed `history.state` from the session-history entry BEFORE the initial
    // scripts run (WHATWG HTML §7.4.6.2 step 7.3 "restore the history object
    // state", which precedes step 9.4 "scripts may run" — J5): a CROSS-document
    // traversal's rebuilt document reads the restored `history.state`, not `null`.
    // This is the restore-WITHOUT-fire seed (NO popstate — the fresh document is
    // `documentIsNew=true`, so §7.4.6.2 step 7.4 is skipped — J6), distinct from
    // the same-document `deliver_history_step_events` fire path. `None` (a plain
    // load / fresh nav) → `null`. Flip-inert value: the live boa `set_history_state`
    // is a no-op stub (boa passes `None` on every pushState, so the seed is `None`
    // anyway); the VM's `HostDriver::set_history_state` lights this up at S5-6.
    // B23: `.bridge().set_history_state` → trait `set_history_state`.
    runtime.set_history_state(history_state);

    (SessionCore::new(), runtime, viewport_overflow)
}

impl PipelineResult {
    /// Release parser scripts and lifecycle callbacks once the owner publishes this Document.
    #[allow(unsafe_code)]
    pub(crate) fn run_initial_scripts(&mut self) {
        let Some(scripts) = self.pending_initial_scripts.take() else {
            return;
        };
        self.bind_layout_reader();
        let document = self.document;
        let (session, runtime, dom) = (&mut self.session, &mut self.runtime, &mut self.dom);
        // S5-6b batch-bind bracket (§4.1 "`<script>` eval loop"): ONE bracket around
        // the per-script eval loop + timer drain — NOT per-script (cross-script
        // wrapper identity; `unbind` is a heavy browsing-context-cycle op). The
        // per-script `ScriptContext::new` is HOISTED OUT of the loop and reused
        // through the bound `ctx` (driving-order invariant: a fresh `&mut dom`
        // mid-bracket would invalidate the bound `*mut dom`). Scoped so `ctx` drops
        // (releasing the `&mut dom` reborrow) BEFORE the unbound `flush` below (§4.1
        // F11: flush takes `&mut dom`, forbidden while a bracket is open).
        {
            let mut ctx = ScriptContext::new(session, dom, document);
            // SAFETY: `ctx` outlives the bracket; the loop body only drives the
            // assume-bound trait methods (eval / drain_timers), never touching
            // `ctx.session` / `ctx.dom` directly — the `with_bound` contract.
            unsafe {
                runtime.with_bound(&mut ctx, |engine, ctx| {
                    for script in scripts {
                        engine.eval(&script.source_for_vm(), ctx);
                    }
                    engine.drain_timers(ctx);
                });
            }
        }
        // TODO(S5-6b stage2 — B2/§4.3.1 CE-reaction dissolve + §4.1 bracket): under the
        // VM, VM-native mutations settle CE inside the VM's own checkpoints, so this
        // boa 2-call `flush_with_ce_reactions` LOOP dissolves to the external-record
        // case; `enqueue_ce_reactions_from_mutations` / `drain_custom_element_reactions_public`
        // die with the crate. The lifecycle dispatch must ALSO be bracketed (it
        // reconstructs `ScriptContext::new` per event today — violates the
        // driving-order invariant). Left calling the boa helpers (will not compile
        // under `ElidexJsEngine`) as the stage-2 worklist marker.
        flush_with_ce_reactions(runtime, session, dom, document);

        // Dispatch lifecycle events.
        dispatch_lifecycle_events(runtime, session, dom, document);
        flush_with_ce_reactions(runtime, session, dom, document);

        // Re-resolve styles after DOM mutations from scripts (with compat layer).
        let stylesheet_refs: Vec<_> = self.stylesheets.iter().collect();
        self.viewport_overflow = resolve_with_mode(
            dom,
            &stylesheet_refs,
            &self.registry,
            self.viewport,
            self.device_facts.media_environment(self.viewport),
            self.engine_mode,
        );

        layout_tree(dom, self.viewport, &self.font_db);
        self.display_list = build_display_list(dom, &self.font_db);
        // Initial layout establishes the first frame baseline.
        let _ = crate::animation::take_before_change(dom, document);
        initialize_document_animations(self);
    }
}

/// Build a paged media pipeline result.
///
/// Performs style resolution, layout in paged mode, and builds a
/// [`PagedDisplayList`](elidex_render::PagedDisplayList) with one display
/// list per page. This is the entry point for print/PDF output.
///
/// The DOM must already have been parsed and stylesheets collected.
#[must_use]
#[allow(dead_code)] // Exposed for future print/PDF integration.
pub(super) fn build_paged_pipeline(
    dom: &mut EcsDom,
    stylesheets: &[Stylesheet],
    font_db: &elidex_text::FontDatabase,
    device: elidex_plugin::PageGeometry,
    engine_mode: EngineMode,
) -> (
    elidex_render::PagedDisplayList,
    elidex_plugin::PreparedPages,
) {
    let sheets: Vec<_> = stylesheets.iter().collect();
    let pages = if engine_mode.style_compat_policy().presentational_compat() {
        elidex_style::page::prepare_print_style(
            dom,
            &sheets,
            &[crate::legacy_ua_stylesheet()],
            &crate::get_presentational_hints,
            device,
        )
    } else {
        elidex_style::page::prepare_print_style(dom, &sheets, &[], &crate::no_hints, device)
    };
    let display = elidex_render::build_paged_display_lists_interleaved(dom, font_db, &pages);
    (display, pages)
}

/// Dispatch lifecycle events on the document per the HTML spec.
///
/// Sequence:
/// 1. `readystatechange` (Interactive) — document transitions to "interactive"
/// 2. `DOMContentLoaded` — HTML parsing and script execution complete
/// 3. `readystatechange` (Complete) — document transitions to "complete"
/// 4. `load` — all sub-resources have loaded
fn dispatch_lifecycle_events(
    runtime: &mut ElidexJsEngine,
    session: &mut SessionCore,
    dom: &mut EcsDom,
    document: Entity,
) {
    // 1. Transition to "interactive" and fire readystatechange.
    transition_ready_state(
        runtime,
        session,
        dom,
        document,
        elidex_script_session::ReadyState::Interactive,
    );

    // 2. DOMContentLoaded: bubbles, not cancelable.
    let mut dcl_event = DispatchEvent::new("DOMContentLoaded", document);
    dcl_event.cancelable = false;
    dispatch_event_bracketed(runtime, session, dom, document, &mut dcl_event);
    flush_with_ce_reactions(runtime, session, dom, document);

    // 3. Transition to "complete" and fire readystatechange.
    transition_ready_state(
        runtime,
        session,
        dom,
        document,
        elidex_script_session::ReadyState::Complete,
    );

    // 4. load: does NOT bubble (spec), not cancelable.
    //
    // Per HTML "the end" processing model, the document `load` event fires at
    // the **Window**. After the VM flip `window.onload` /
    // `window.addEventListener('load', …)` register on the dedicated Window
    // entity, and `load` does not bubble, so a document-targeted dispatch would
    // skip them — target the Window entity (falling back to `document` pre-bind),
    // exactly like `beforeunload`/`unload` above. Binding document unchanged.
    let window_target = runtime.window_entity().unwrap_or(document);
    let mut load_event = DispatchEvent::new("load", window_target);
    load_event.bubbles = false;
    load_event.cancelable = false;
    dispatch_event_bracketed(runtime, session, dom, document, &mut load_event);
}

/// Transition `document.readyState` and dispatch `readystatechange`.
///
/// Per HTML spec §3.1.5: The `readystatechange` event fires on the Document
/// object each time the readyState attribute's value changes.
fn transition_ready_state(
    runtime: &mut ElidexJsEngine,
    session: &mut SessionCore,
    dom: &mut EcsDom,
    document: Entity,
    new_state: elidex_script_session::ReadyState,
) {
    session.document_ready_state = new_state;
    let mut event = DispatchEvent::new("readystatechange", document);
    event.bubbles = false;
    event.cancelable = false;
    dispatch_event_bracketed(runtime, session, dom, document, &mut event);
    flush_with_ce_reactions(runtime, session, dom, document);
}

/// Dispatch `beforeunload` and `unload` events before navigation or shutdown.
///
/// Per HTML spec §7.1.8: `beforeunload` is cancelable (can prevent navigation),
/// `unload` is not cancelable. Both fire on the **Window** — after the VM flip
/// `window.addEventListener('beforeunload'|'unload', …)` / `window.onbeforeunload`
/// record their listeners against the dedicated Window entity (window.rs), so a
/// document-targeted dispatch would silently miss them (the same window-vs-
/// document routing the `resize` dispatch fixed). Target the VM's Window entity,
/// falling back to `document` pre-bind (`window_entity() == None`).
///
/// Returns `true` if navigation should proceed (beforeunload not cancelled).
pub(crate) fn dispatch_unload_events(
    runtime: &mut ElidexJsEngine,
    session: &mut SessionCore,
    dom: &mut EcsDom,
    document: Entity,
) -> bool {
    // Event TARGET = the VM Window entity (so window-registered listeners fire);
    // the ScriptContext still binds to `document` (the active document), exactly
    // like the `resize` dispatch (event target Window, binding document).
    let window_target = runtime.window_entity().unwrap_or(document);
    // beforeunload: cancelable (returnValue or preventDefault can block navigation).
    let mut beforeunload = DispatchEvent::new("beforeunload", window_target);
    beforeunload.cancelable = true;
    beforeunload.bubbles = false;
    let prevented = dispatch_event_bracketed(runtime, session, dom, document, &mut beforeunload);
    // Always flush mutations from beforeunload handlers, regardless of
    // whether the event was prevented, so the page state remains consistent.
    flush_with_ce_reactions(runtime, session, dom, document);
    if prevented {
        return false; // Navigation blocked by beforeunload handler.
    }

    // unload: not cancelable, not bubble.
    let mut unload = DispatchEvent::new("unload", window_target);
    unload.bubbles = false;
    unload.cancelable = false;
    dispatch_event_bracketed(runtime, session, dom, document, &mut unload);
    flush_with_ce_reactions(runtime, session, dom, document);
    true
}

// ---------------------------------------------------------------------------
// Pipeline builders (moved from lib.rs — touch-time 1000-line split, S5-4b F-f)
// ---------------------------------------------------------------------------

/// Embed an out-of-band `css` argument as a DOM `<style>` owner so `re_render`'s
/// DOM-as-truth stylesheet re-collection (`collect_document_stylesheets`, S5-6a)
/// finds it. The build cascade uses the parsed `stylesheets` vec directly, but
/// `re_render` re-collects author CSS from the live DOM's `<style>`/`<link>`
/// owners every frame — so a css-arg that never entered the DOM would VANISH on
/// the first re-render (dropping author styles, `@media` matches, `@keyframes`
/// animations). Test/standalone builders take css out-of-band; production
/// (`build_pipeline_from_loaded`) already has its CSS as `<style>`/`<link>` DOM
/// owners, so this only affects the css-arg builders below.
fn html_with_author_style<'a>(html: &'a str, css: &str) -> std::borrow::Cow<'a, str> {
    if css.is_empty() {
        std::borrow::Cow::Borrowed(html)
    } else {
        std::borrow::Cow::Owned(format!("<style>{css}</style>{html}"))
    }
}

/// Execute the rendering pipeline and return all state for interactive use.
///
/// Like `build_pipeline`, but returns the full `PipelineResult` instead
/// of just the display list. This allows the shell to handle user events,
/// dispatch DOM events, and re-render.
#[must_use]
pub fn build_pipeline_interactive(html: &str, css: &str) -> PipelineResult {
    let activation = crate::DocumentActivation::new(true);
    let html = html_with_author_style(html, css);
    let parse_result = parse_progressive_str(html.as_ref());
    for err in &parse_result.errors {
        eprintln!("HTML parse warning: {err}");
    }
    let mut dom = parse_result.dom;
    let document = parse_result.document;

    elidex_form::init_form_controls(&mut dom);

    let registry = Arc::new(create_css_property_registry());

    let stylesheets = vec![parse_compat_stylesheet_with_registry(
        css,
        elidex_css::Origin::Author,
        &registry,
    )];
    let font_db = Arc::new(FontDatabase::new());

    let scripts = prepare_inline_scripts(
        &mut dom,
        document,
        &parse_result.scripts,
        SandboxingFlagSet::unsandboxed(),
    );

    let device_facts = crate::ipc::DeviceFacts::default();
    let (session, runtime, viewport_overflow) = prepare_script_runtime(
        &mut dom,
        document,
        &stylesheets,
        None, // No NetworkHandle in standalone mode.
        None, // No CookieJar.
        None, // No WebStorageManager (hermetic test build → in-memory fallback).
        None,
        &registry,
        // Standalone/test build: no window, so the default viewport is the
        // explicit choice (D6 — not a silent in-pipeline guess).
        Size::new(DEFAULT_VIEWPORT_WIDTH, DEFAULT_VIEWPORT_HEIGHT),
        // No window → default device facts (1× / Light); C3 facts are a window thing.
        device_facts,
        EngineMode::BrowserCompat,
        activation,
        // Top-level document: no frame security (unsandboxed, URL-derived origin).
        None,
        // No traversal → no `history.state` seed (standalone/test build).
        None,
    );

    let animation_engine = elidex_css_anim::engine::AnimationEngine::from_stylesheets(
        &stylesheets,
        &elidex_css::media::MediaEnvironment::for_viewport(
            Size::new(DEFAULT_VIEWPORT_WIDTH, DEFAULT_VIEWPORT_HEIGHT),
            elidex_css::media::Medium::Screen,
        ),
    );

    let mut result = PipelineResult {
        pending_initial_scripts: Some(scripts),
        generation: activation.generation,
        display_list: elidex_render::DisplayList::default(),
        dom,
        document,
        session,
        runtime,
        stylesheets,
        font_db,
        url: None,
        redirected: false,
        network_handle: Rc::new(elidex_net::broker::NetworkHandle::disconnected()),
        cookie_jar: None,
        credentialless: false,
        referrer: None,
        registry,
        animation_engine,
        transition_generation: std::sync::Arc::default(),
        viewport: Size::new(DEFAULT_VIEWPORT_WIDTH, DEFAULT_VIEWPORT_HEIGHT),
        device_facts,
        caret_visible: true,
        viewport_overflow,
        scroll_offset: Vector::<f32>::ZERO,
        broker_keepalive: None,
        engine_mode: EngineMode::BrowserCompat,
    };

    // Start CSS animations declared in initial styles.
    if !activation.defer_until_registered {
        result.run_initial_scripts();
    }

    result
}

/// Like [`build_pipeline_interactive`] but with a `NetworkHandle` for network access.
pub(crate) fn build_pipeline_interactive_with_network(
    html: &str,
    css: &str,
    network_handle: Rc<elidex_net::broker::NetworkHandle>,
    cookie_jar: Arc<elidex_net::CookieJar>,
    web_storage: Arc<elidex_storage_core::WebStorageManager>,
    viewport: Size,
    device_facts: crate::ipc::DeviceFacts,
) -> PipelineResult {
    let activation = crate::DocumentActivation::new(true);
    let html = html_with_author_style(html, css);
    let parse_result = parse_progressive_str(html.as_ref());
    for err in &parse_result.errors {
        eprintln!("HTML parse warning: {err}");
    }
    let mut dom = parse_result.dom;
    let document = parse_result.document;

    elidex_form::init_form_controls(&mut dom);

    let registry = Arc::new(create_css_property_registry());
    let stylesheets = vec![parse_compat_stylesheet_with_registry(
        css,
        elidex_css::Origin::Author,
        &registry,
    )];
    let font_db = Arc::new(FontDatabase::new());
    let scripts = prepare_inline_scripts(
        &mut dom,
        document,
        &parse_result.scripts,
        SandboxingFlagSet::unsandboxed(),
    );

    let (session, runtime, viewport_overflow) = prepare_script_runtime(
        &mut dom,
        document,
        &stylesheets,
        Some(Rc::clone(&network_handle)),
        Some(Arc::clone(&cookie_jar)),
        Some(web_storage),
        None,
        &registry,
        viewport,
        device_facts,
        EngineMode::BrowserCompat,
        activation,
        // Top-level document: no frame security (unsandboxed, URL-derived origin).
        None,
        // No traversal → no `history.state` seed.
        None,
    );

    let animation_engine = elidex_css_anim::engine::AnimationEngine::from_stylesheets(
        &stylesheets,
        &elidex_css::media::MediaEnvironment::for_viewport(
            viewport,
            elidex_css::media::Medium::Screen,
        ),
    );

    let mut result = PipelineResult {
        pending_initial_scripts: Some(scripts),
        generation: activation.generation,
        display_list: elidex_render::DisplayList::default(),
        dom,
        document,
        session,
        runtime,
        stylesheets,
        font_db,
        url: None,
        redirected: false,
        network_handle,
        cookie_jar: Some(cookie_jar),
        credentialless: false,
        referrer: None,
        registry,
        animation_engine,
        transition_generation: std::sync::Arc::default(),
        viewport,
        device_facts,
        caret_visible: true,
        viewport_overflow,
        scroll_offset: Vector::<f32>::ZERO,
        broker_keepalive: None,
        engine_mode: EngineMode::BrowserCompat,
    };

    if !activation.defer_until_registered {
        result.run_initial_scripts();
    }

    result
}

/// Build a pipeline from HTML, sharing the parent's resources.
///
/// Like [`build_pipeline_interactive`], but uses the provided `font_db`,
/// `network_handle`, and `registry` instead of creating fresh instances.
// Mirrors `prepare_script_runtime`: the construction inputs (resources + viewport +
// device facts) are each distinct values fed straight through to the builder; bundling
// them into a struct would only move the argument list, not reduce it.
#[allow(clippy::too_many_arguments)]
pub(crate) fn build_pipeline_interactive_shared(
    html: &str,
    url: Option<url::Url>,
    font_db: Arc<FontDatabase>,
    network_handle: Rc<elidex_net::broker::NetworkHandle>,
    registry: Arc<elidex_plugin::CssPropertyRegistry>,
    cookie_jar: Option<Arc<elidex_net::CookieJar>>,
    web_storage: Option<Arc<elidex_storage_core::WebStorageManager>>,
    viewport: Size,
    device_facts: crate::ipc::DeviceFacts,
    activation: crate::DocumentActivation,
    pre_eval_state: Option<PreEvalFrameState>,
) -> PipelineResult {
    let parse_result = parse_progressive_str(html);
    for err in &parse_result.errors {
        eprintln!("HTML parse warning: {err}");
    }
    let mut dom = parse_result.dom;
    let document = parse_result.document;

    elidex_form::init_form_controls(&mut dom);

    let stylesheets = vec![parse_compat_stylesheet_with_registry(
        "",
        elidex_css::Origin::Author,
        &registry,
    )];

    let scripts = prepare_inline_scripts(
        &mut dom,
        document,
        &parse_result.scripts,
        pre_eval_state
            .as_ref()
            .map_or(SandboxingFlagSet::unsandboxed(), |s| s.sandbox_flags),
    );

    // Shell-owned frame config (no VM getter — B19): capture off `pre_eval_state`
    // before it is moved into the builder, to seed the `PipelineResult` fields the
    // OOP `Navigate` rebuild reads back.
    let (credentialless, referrer) = pre_eval_state
        .as_ref()
        .map_or((false, None), |s| (s.credentialless, s.referrer.clone()));
    let (session, runtime, viewport_overflow) = prepare_script_runtime(
        &mut dom,
        document,
        &stylesheets,
        Some(Rc::clone(&network_handle)),
        cookie_jar.clone(),
        web_storage,
        url.as_ref(),
        &registry,
        viewport,
        device_facts,
        EngineMode::BrowserCompat,
        activation,
        pre_eval_state,
        // Iframe same-document traversal (its `history.state` seed) is out of
        // scope for 5c (D7 `#11-iframe-fragment-navigation`); top-level only.
        None,
    );

    let animation_engine = elidex_css_anim::engine::AnimationEngine::from_stylesheets(
        &stylesheets,
        &elidex_css::media::MediaEnvironment::for_viewport(
            viewport,
            elidex_css::media::Medium::Screen,
        ),
    );

    let mut result = PipelineResult {
        pending_initial_scripts: Some(scripts),
        generation: activation.generation,
        display_list: elidex_render::DisplayList::default(),
        dom,
        document,
        session,
        runtime,
        stylesheets,
        font_db,
        url,
        redirected: false,
        network_handle,
        cookie_jar,
        credentialless,
        referrer,
        registry,
        animation_engine,
        transition_generation: std::sync::Arc::default(),
        viewport,
        device_facts,
        caret_visible: true,
        viewport_overflow,
        scroll_offset: Vector::<f32>::ZERO,
        broker_keepalive: None,
        engine_mode: EngineMode::BrowserCompat,
    };

    if !activation.defer_until_registered {
        result.run_initial_scripts();
    }

    result
}

/// Build a pipeline from a pre-loaded document (from [`elidex_navigation::load_document`]).
///
/// Merges all stylesheets, executes all scripts in document order,
/// resolves styles, computes layout, and builds the display list.
///
/// `pre_eval_state` is `Some` on iframe builds (in-process AND the OOP iframe
/// thread): it installs the sandbox flags / origin / depth on the bridge
/// **before** the initial scripts run (see [`PreEvalFrameState`]). Top-level
/// builds pass `None`.
///
/// `history_state` is `Some` on a CROSS-document history *traversal* rebuild
/// (`content/navigation.rs`): the target session-history entry's serialized
/// `history.state`, seeded on the bridge **before** the initial scripts run
/// (§7.4.6.2 step 7.3, restore-without-fire — J5/J6). A fresh navigation / reload
/// passes `None` (`history.state = null`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn build_pipeline_from_loaded_for_activation(
    loaded: elidex_navigation::LoadedDocument,
    network_handle: Rc<elidex_net::broker::NetworkHandle>,
    font_db: Arc<FontDatabase>,
    cookie_jar: Option<Arc<elidex_net::CookieJar>>,
    web_storage: Option<Arc<elidex_storage_core::WebStorageManager>>,
    viewport: Size,
    device_facts: crate::ipc::DeviceFacts,
    activation: crate::DocumentActivation,
    pre_eval_state: Option<PreEvalFrameState>,
    history_state: Option<Vec<u8>>,
) -> PipelineResult {
    let elidex_navigation::LoadedDocument {
        mut dom,
        document,
        stylesheets,
        scripts,
        url,
        redirected,
        response_headers: _, // Used by iframe loading for CSP/X-Frame-Options checks.
        manifest_url: _,     // Handled by content thread → IPC → browser thread.
    } = loaded;

    elidex_form::init_form_controls(&mut dom);

    let registry = Arc::new(create_css_property_registry());

    // Shell-owned frame config (no VM getter — B19): capture off `pre_eval_state`
    // before it is moved into the builder, to seed the `PipelineResult` fields the
    // OOP `Navigate` rebuild reads back.
    let (credentialless, referrer) = pre_eval_state
        .as_ref()
        .map_or((false, None), |s| (s.credentialless, s.referrer.clone()));
    let (session, runtime, viewport_overflow) = prepare_script_runtime(
        &mut dom,
        document,
        &stylesheets,
        Some(Rc::clone(&network_handle)),
        cookie_jar.clone(),
        web_storage,
        Some(&url),
        &registry,
        viewport,
        device_facts,
        EngineMode::BrowserCompat,
        activation,
        pre_eval_state,
        history_state,
    );

    let animation_engine = elidex_css_anim::engine::AnimationEngine::from_stylesheets(
        &stylesheets,
        &elidex_css::media::MediaEnvironment::for_viewport(
            viewport,
            elidex_css::media::Medium::Screen,
        ),
    );

    let mut result = PipelineResult {
        pending_initial_scripts: Some(scripts),
        generation: activation.generation,
        display_list: elidex_render::DisplayList::default(),
        dom,
        document,
        session,
        runtime,
        stylesheets,
        font_db,
        url: Some(url),
        redirected,
        network_handle,
        cookie_jar,
        credentialless,
        referrer,
        registry,
        animation_engine,
        transition_generation: std::sync::Arc::default(),
        viewport,
        device_facts,
        caret_visible: true,
        viewport_overflow,
        scroll_offset: Vector::<f32>::ZERO,
        broker_keepalive: None,
        engine_mode: EngineMode::BrowserCompat,
    };

    // Start CSS animations declared in initial styles.
    if !activation.defer_until_registered {
        result.run_initial_scripts();
    }

    result
}

/// Build a pipeline from a URL.
///
/// Spawns a temporary Network Process broker to load the document (standalone mode).
/// Content threads should use `build_pipeline_from_loaded` with a proper `NetworkHandle`.
///
/// `pre_eval_state` is `Some` on the OOP iframe thread's `Navigate` re-build
/// (`content/iframe/thread.rs`). It carries [`PreEvalFrameInputs`] rather than
/// a fully-formed `PreEvalFrameState` because the frame's origin must be derived
/// from the **post-redirect** `loaded.url` (S5-4b F-a/F-c): this builder resolves
/// the fetch (following redirects) and only then computes
/// `PreEvalFrameState.origin = apply_sandbox_origin(from_url(loaded.url), flags,
/// credentialless)` — the same derivation the initial OOP load performs — before
/// installing it at the pre-eval chokepoint (see [`PreEvalFrameState`]). Standalone
/// top-level callers pass `None` (URL-derived origin, unsandboxed).
pub(crate) fn build_pipeline_from_url_for_activation(
    url: &url::Url,
    viewport: Size,
    activation: crate::DocumentActivation,
    pre_eval_state: Option<PreEvalFrameInputs>,
) -> Result<PipelineResult, elidex_navigation::LoadError> {
    // Standalone mode: use a disconnected handle for pipeline (no broker).
    // load_document still routes through NetworkHandle::fetch_blocking which
    // returns "network process disconnected" for disconnected handles, so
    // we create a temporary broker for standalone URL loading.
    let np = elidex_net::broker::spawn_network_process(elidex_net::NetClient::new());
    let network_handle = Rc::new(np.create_renderer_handle());
    let mut result = crate::document_activation::build_url_with_handle(
        url,
        viewport,
        activation,
        pre_eval_state,
        network_handle,
        Arc::clone(np.cookie_jar()),
    )?;
    result.broker_keepalive = Some(np);
    Ok(result)
}

#[cfg(test)]
mod page_unit_tests;
