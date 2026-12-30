//! Internal pipeline helpers: script execution, lifecycle event dispatch, and
//! the `build_pipeline_*` builder family (co-located with [`PreEvalFrameState`] and
//! the `prepare_script_runtime` chokepoint they feed).
//! The builder that loads by URL is in `document_activation`.

use std::rc::Rc;
use std::sync::Arc;

use elidex_css::Stylesheet;
use elidex_ecs::EcsDom;
use elidex_ecs::Entity;
use elidex_html_parser::parse_progressive_str;
use elidex_js::ElidexJsEngine;

use elidex_navigation::prepare_inline_scripts;
use elidex_script_session::{HostDriver, ScriptContext, ScriptEngine, SessionCore};
use elidex_text::FontDatabase;

use elidex_plugin::ViewportOverflow;

use elidex_plugin::{CspList, EngineMode, SandboxingFlagSet, SecurityOrigin, Size};

use crate::animation::initialize_document_animations;
use crate::{
    create_css_property_registry, screen_cascade, screen_sheets, PipelineResult,
    DEFAULT_VIEWPORT_HEIGHT, DEFAULT_VIEWPORT_WIDTH,
};

mod document_end;
pub(crate) use document_end::QueuedForOthers;
pub(crate) mod error_document;
mod lifecycle;
use lifecycle::dispatch_lifecycle_events;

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
    /// The document's `document.referrer`, computed for an iframe from its
    /// parent's referrer source. It is not the referrer source of the
    /// document's own requests (`srcdoc_referrer_source`, or the document's
    /// URL). Installed at the same pre-eval chokepoint as origin/flags
    /// so the initial scripts read a populated `document.referrer` instead of
    /// `""`. `None` = no referrer (top-level, or parent has no URL). Already a
    /// parsed `url::Url` (the `compute_referrer` output is parsed once at the
    /// construction site) so the pre-eval seam hands it to the engine's
    /// `set_navigation_referrer(Option<url::Url>)` without re-parsing.
    pub referrer: Option<url::Url>,
    /// The document's about base URL (HTML §3.1.1): the creator's API base URL
    /// as it was when the navigation started (HTML §7.4.2.2 *navigate* steps
    /// 6.4 and 25.5.2). `Some` for an `about:blank` or `about:srcdoc` document
    /// only.
    pub about_base_url: Option<url::Url>,
    /// The CSP list that a local document takes (HTML §7.1.7 *determine navigation
    /// params policy container* steps 2 and 3): the parent's for `about:srcdoc`, the
    /// initiator's for `about:blank`. `None` for every other document; one that was
    /// loaded has the list of its response already.
    pub csp_list: Option<CspList>,
    /// The top-level creation URL of the frame's Document (HTML §7.5.1 *create
    /// and initialize a Document object* steps 11.7 and 11.9.2). `Some` for
    /// every frame.
    pub top_level_creation_url: Option<url::Url>,
    /// The referrer source of an iframe `srcdoc` document's requests (Referrer
    /// Policy §8.3 step 3, "client", steps 2.3 and 2.4). `Some` for a `srcdoc`
    /// document only.
    pub srcdoc_referrer_source: Option<url::Url>,
}

fn document_fonts(fonts: &FontDatabase, depth: Option<usize>) -> Arc<FontDatabase> {
    Arc::new(match depth {
        None | Some(0) => fonts.for_top_level_document(),
        Some(_) => fonts.for_document(),
    })
}

#[test]
fn document_font_limits() {
    let fonts = FontDatabase::system();
    for (depth, mib) in [(None, 16), (Some(0), 16), (Some(1), 4), (Some(2), 4)] {
        assert_eq!(
            document_fonts(fonts, depth).shaping_limit(),
            Some(mib * 1024 * 1024)
        );
    }
}

/// Flush pending DOM mutations, then deliver the resulting records to the
/// engine (CE reactions + `MutationObserver` delivery) and drain what their
/// callbacks left — S5-6b §4.3.1 CE-loop dissolve.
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
    network_handle: Option<Rc<elidex_net::broker::NetworkHandle>>,
    cookie_jar: Option<std::sync::Arc<elidex_net::CookieJar>>,
    web_storage: Option<Arc<elidex_storage_core::WebStorageManager>>,
    current_url: Option<&url::Url>,
    registry: &Arc<elidex_plugin::CssPropertyRegistry>,
    viewport: Size,
    device_facts: crate::ipc::DeviceFacts,
    engine_mode: EngineMode,
    activation: crate::DocumentActivation,
    pre_eval_state: Option<PreEvalFrameState>,
    history_state: Option<Vec<u8>>,
) -> (
    SessionCore,
    ElidexJsEngine,
    ViewportOverflow,
    elidex_css_anim::engine::AnimationEngine,
) {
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
    let stylesheets = screen_sheets(dom, document, registry);

    // Initial style resolution (with compat layer) at the real content-area
    // viewport — so `@media (width)` evaluates correctly at the first cascade.
    let media = device_facts.media_environment(viewport);
    let base = elidex_dom_api::api_base_url(
        dom,
        document,
        &current_url
            .cloned()
            .unwrap_or_else(elidex_ecs::about_blank_url),
    );
    let viewport_overflow =
        screen_cascade(dom, &stylesheets, Some(&base), viewport, media, engine_mode);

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
    // the in-memory `fallback_local_storage` retains values for the lifetime
    // of the Document.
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
        // Installed with the origin, so that it is there before the first
        // script and before any `<base>` of the document is frozen.
        if let Some(about_base_url) = state.about_base_url {
            elidex_dom_api::set_about_base_url(dom, document, about_base_url);
        }
        if let Some(url) = state.top_level_creation_url {
            elidex_dom_api::set_top_level_creation_url(dom, document, url);
        }
        if let Some(url) = state.srcdoc_referrer_source {
            elidex_dom_api::set_srcdoc_referrer_source(dom, document, url);
        }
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
    // The window's geometry is a construction input too. The `VisualViewport`
    // producer is not wired (`#11-screen-monitor-dimensions-producer`).
    runtime.set_media_environment(
        f64::from(viewport.width),
        f64::from(viewport.height),
        device_facts.dppx,
        device_facts.color_scheme,
        device_facts.reduced_motion,
    );
    runtime.set_window_geometry(device_facts.geometry);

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

    let mut animation_engine = elidex_css_anim::engine::AnimationEngine::new();
    animation_engine.sync_stylesheets(&stylesheets, &media);
    (
        SessionCore::new(),
        runtime,
        viewport_overflow,
        animation_engine,
    )
}

impl PipelineResult {
    /// The API base URL of this document's Window (HTML §7.2.2.6), which is
    /// also what it hands to a frame it makes.
    pub(crate) fn api_base_url(&self) -> url::Url {
        // The VM's URL: a script's `pushState` changes it at once, the shell's
        // copy only when the history work is drained.
        let document_url = self
            .runtime
            .current_url()
            .unwrap_or_else(elidex_ecs::about_blank_url);
        elidex_dom_api::api_base_url(&self.dom, self.document, &document_url)
    }

    #[cfg(test)]
    pub(crate) fn print_sheets(&mut self) -> Vec<Stylesheet> {
        screen_sheets(&mut self.dom, self.document, &self.registry)
            .iter()
            .map(|sheet| (**sheet).clone())
            .collect()
    }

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
            // assume-bound trait methods (run_microtasks / execute_script_element / drain_timers), never touching
            // `ctx.session` / `ctx.dom` directly — the `with_bound` contract.
            unsafe {
                runtime.with_bound(&mut ctx, |engine, ctx| {
                    // HTML §13.2.6.4.8, script end tag: checkpoint before script
                    // preparation. Parsing currently finishes before this batch.
                    engine.run_microtasks(ctx);
                    for script in scripts {
                        engine.execute_script_element(&script);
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
        dispatch_lifecycle_events(
            runtime,
            session,
            dom,
            document,
            std::mem::take(&mut self.stylesheet_completions),
        );
        flush_with_ce_reactions(runtime, session, dom, document);

        // Initial scripts can edit the live sheets before the first frame.
        let run = self.initial_pass();
        #[cfg(not(test))]
        let _ = run;
        #[cfg(test)]
        if run == crate::LayoutRun::Kept && crate::screen::check::enabled() {
            crate::screen::check::rerun_initial(self);
        }
        self.settle_scroll();
        self.rebuild_screen_list();
        // Initial layout establishes the first frame baseline.
        let _ = crate::animation::take_before_change(&mut self.dom, document);
        initialize_document_animations(self);
    }

    /// The style and layout at the end of the load.
    pub(crate) fn initial_pass(&mut self) -> crate::LayoutRun {
        let pass = crate::Screen::from(&*self).begin(
            &mut self.dom,
            &mut self.animation_engine,
            crate::FrameDuties::Done,
            elidex_layout::LayoutEntry::capture(),
        );
        self.viewport_overflow = pass.overflow;
        pass.finish(&mut self.dom)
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
    build_paged_pipeline_at_scale(dom, stylesheets, font_db, device, engine_mode, 1.)
}

/// The output density affects style computation even at a fixed sheet size.
pub(super) fn build_paged_pipeline_at_scale(
    dom: &mut EcsDom,
    stylesheets: &[Stylesheet],
    font_db: &elidex_text::FontDatabase,
    device: elidex_plugin::PageGeometry,
    engine_mode: EngineMode,
    resolution_dppx: f64,
) -> (
    elidex_render::PagedDisplayList,
    elidex_plugin::PreparedPages,
) {
    let sheets: Vec<_> = stylesheets.iter().collect();
    // The styles that the walk below replaces stay beside the new ones until the next pass of
    // the screen, which lays out because nothing is published, and settles.
    crate::screen::unpublish(dom);
    let pages = if engine_mode.style_compat_policy().presentational_compat() {
        elidex_style::page::prepare_print_style_at_scale(
            dom,
            &sheets,
            &[crate::legacy_ua_stylesheet()],
            &crate::get_presentational_hints,
            device,
            resolution_dppx,
        )
    } else {
        elidex_style::page::prepare_print_style_at_scale(
            dom,
            &sheets,
            &[],
            &crate::no_hints,
            device,
            resolution_dppx,
        )
    };
    let display = elidex_render::build_paged_display_lists_interleaved(dom, font_db, &pages);
    (display, pages)
}

// ---------------------------------------------------------------------------
// Pipeline builders (moved from lib.rs — touch-time 1000-line split, S5-4b F-f)
// ---------------------------------------------------------------------------

/// Give standalone CSS a DOM owner so initial and later cascades see the same sources.
fn html_with_author_style<'a>(html: &'a str, css: &str) -> std::borrow::Cow<'a, str> {
    if css.is_empty() {
        std::borrow::Cow::Borrowed(html)
    } else {
        std::borrow::Cow::Owned(format!("<style>{css}</style>{html}"))
    }
}

/// Write the CSP list of a document that was parsed from a string, with its root:
/// `taken`, or an empty one with the origin of the document's URL.
fn write_csp_list(
    dom: &mut EcsDom,
    document: Entity,
    taken: Option<CspList>,
    url: Option<&url::Url>,
) {
    let list = taken.unwrap_or_else(|| {
        CspList::new(url.map_or_else(SecurityOrigin::opaque, SecurityOrigin::from_url))
    });
    let _ = dom
        .world_mut()
        .insert_one(document, elidex_ecs::DocumentCspList(list));
}

/// Execute the rendering pipeline and return all state for interactive use.
///
/// Like `build_pipeline`, but returns the full `PipelineResult` instead
/// of just the display list. This allows the shell to handle user events,
/// dispatch DOM events, and re-render.
#[must_use]
pub fn build_pipeline_interactive(html: &str, css: &str) -> PipelineResult {
    let activation = crate::DocumentActivation::new(true);
    let (generation, network_handle) = crate::DocumentInput::offline().into_parts();
    let html = html_with_author_style(html, css);
    let parse_result = parse_progressive_str(html.as_ref());
    for err in &parse_result.errors {
        eprintln!("HTML parse warning: {err}");
    }
    let mut dom = parse_result.dom;
    let document = parse_result.document;
    write_csp_list(&mut dom, document, None, None);
    elidex_dom_api::finish_parsed_document(&mut dom, document, &elidex_ecs::about_blank_url());

    elidex_form::init_form_controls(&mut dom);

    let registry = Arc::new(create_css_property_registry());

    let font_db = FontDatabase::system();

    let scripts = prepare_inline_scripts(
        &mut dom,
        document,
        &parse_result.scripts,
        SandboxingFlagSet::unsandboxed(),
        None,
    );

    let device_facts = crate::ipc::DeviceFacts::default();
    let (session, runtime, viewport_overflow, animation_engine) = prepare_script_runtime(
        &mut dom,
        document,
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

    let mut result = PipelineResult {
        retry_source: None,
        stylesheet_completions: Vec::new(),
        pending_initial_scripts: Some(scripts),
        generation,
        display_list: Arc::default(),
        backgrounds: None,
        background_frame: None,
        dom,
        document,
        session,
        runtime,
        font_db: Arc::new(font_db.for_top_level_document()),
        url: None,
        redirected: false,
        network_handle,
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
        broker_keepalive: None,
        engine_mode: EngineMode::BrowserCompat,
        listed_version: None,
        update_due: false,
        #[cfg(test)]
        render_passes: 0,
    };

    // Start CSS animations declared in initial styles.
    if !activation.defer_until_registered {
        result.run_initial_scripts();
    }

    result
}

/// Like [`build_pipeline_interactive`] but with network access: the document gets
/// a handle of its own, a sibling of `network_handle`.
pub(crate) fn build_pipeline_interactive_with_network(
    html: &str,
    css: &str,
    network_handle: Rc<elidex_net::broker::NetworkHandle>,
    cookie_jar: Arc<elidex_net::CookieJar>,
    web_storage: Arc<elidex_storage_core::WebStorageManager>,
    viewport: Size,
    device_facts: crate::ipc::DeviceFacts,
) -> PipelineResult {
    let (input, candidate) = crate::DocumentInput::issue(&network_handle, html);
    let activation = crate::DocumentActivation::new(true).after_publication();
    let Ok(html) = candidate else {
        return crate::document_activation::registration_failure(
            input,
            network_handle,
            FontDatabase::system(),
            Some(cookie_jar),
            viewport,
            device_facts,
            activation,
            None,
        );
    };
    let (generation, network_handle) = input.into_parts();
    let html = html_with_author_style(html, css);
    let parse_result = parse_progressive_str(html.as_ref());
    for err in &parse_result.errors {
        eprintln!("HTML parse warning: {err}");
    }
    let mut dom = parse_result.dom;
    let document = parse_result.document;
    write_csp_list(&mut dom, document, None, None);
    elidex_dom_api::finish_parsed_document(&mut dom, document, &elidex_ecs::about_blank_url());

    elidex_form::init_form_controls(&mut dom);

    let registry = Arc::new(create_css_property_registry());
    let font_db = FontDatabase::system();
    let scripts = prepare_inline_scripts(
        &mut dom,
        document,
        &parse_result.scripts,
        SandboxingFlagSet::unsandboxed(),
        None,
    );

    let (session, runtime, viewport_overflow, animation_engine) = prepare_script_runtime(
        &mut dom,
        document,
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

    let mut result = PipelineResult {
        retry_source: None,
        stylesheet_completions: Vec::new(),
        pending_initial_scripts: Some(scripts),
        generation,
        display_list: Arc::default(),
        backgrounds: None,
        background_frame: None,
        dom,
        document,
        session,
        runtime,
        font_db: Arc::new(font_db.for_top_level_document()),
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
        broker_keepalive: None,
        engine_mode: EngineMode::BrowserCompat,
        listed_version: None,
        update_due: false,
        #[cfg(test)]
        render_passes: 0,
    };

    if !activation.defer_until_registered {
        result.run_initial_scripts();
    }

    result
}

/// Build a pipeline from HTML, sharing the parent's resources.
///
/// Like [`build_pipeline_interactive`], but uses the provided `font_db` and
/// `registry` instead of creating fresh instances.
// Mirrors `prepare_script_runtime`: the construction inputs (resources + viewport +
// device facts) are each distinct values fed straight through to the builder; bundling
// them into a struct would only move the argument list, not reduce it.
#[allow(clippy::too_many_arguments)]
pub(crate) fn build_pipeline_interactive_shared(
    html: &str,
    url: Option<url::Url>,
    font_db: &FontDatabase,
    input: crate::DocumentInput,
    registry: Arc<elidex_plugin::CssPropertyRegistry>,
    cookie_jar: Option<Arc<elidex_net::CookieJar>>,
    web_storage: Option<Arc<elidex_storage_core::WebStorageManager>>,
    viewport: Size,
    device_facts: crate::ipc::DeviceFacts,
    activation: crate::DocumentActivation,
    mut pre_eval_state: Option<PreEvalFrameState>,
) -> PipelineResult {
    let (generation, network_handle) = input.into_parts();
    let parse_result = parse_progressive_str(html);
    for err in &parse_result.errors {
        eprintln!("HTML parse warning: {err}");
    }
    let mut dom = parse_result.dom;
    let document = parse_result.document;
    let taken = pre_eval_state
        .as_mut()
        .and_then(|state| state.csp_list.take());
    write_csp_list(&mut dom, document, taken, url.as_ref());
    // `prepare_script_runtime` finishes the parse of a document with an about base
    // URL, by `set_about_base_url`.
    let has_about_base = pre_eval_state
        .as_ref()
        .is_some_and(|state| state.about_base_url.is_some());
    if !has_about_base {
        let fallback = url.clone().unwrap_or_else(elidex_ecs::about_blank_url);
        elidex_dom_api::finish_parsed_document(&mut dom, document, &fallback);
    }

    elidex_form::init_form_controls(&mut dom);

    let scripts = prepare_inline_scripts(
        &mut dom,
        document,
        &parse_result.scripts,
        pre_eval_state
            .as_ref()
            .map_or(SandboxingFlagSet::unsandboxed(), |s| s.sandbox_flags),
        // HTML §2.4.3, fallback base URL step 1 for srcdoc.
        pre_eval_state
            .as_ref()
            .and_then(|state| state.about_base_url.as_ref())
            .or(url.as_ref()),
    );

    // Shell-owned frame config (no VM getter — B19): capture off `pre_eval_state`
    // before it is moved into the builder, to seed the `PipelineResult` fields the
    // OOP `Navigate` rebuild reads back.
    let document_fonts = document_fonts(font_db, pre_eval_state.as_ref().map(|s| s.iframe_depth));
    let (credentialless, referrer) = pre_eval_state
        .as_ref()
        .map_or((false, None), |s| (s.credentialless, s.referrer.clone()));
    let (session, runtime, viewport_overflow, animation_engine) = prepare_script_runtime(
        &mut dom,
        document,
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

    let mut result = PipelineResult {
        retry_source: None,
        stylesheet_completions: Vec::new(),
        pending_initial_scripts: Some(scripts),
        generation,
        display_list: Arc::default(),
        backgrounds: None,
        background_frame: None,
        dom,
        document,
        session,
        runtime,
        font_db: document_fonts,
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
        broker_keepalive: None,
        engine_mode: EngineMode::BrowserCompat,
        listed_version: None,
        update_due: false,
        #[cfg(test)]
        render_passes: 0,
    };

    if !activation.defer_until_registered {
        result.run_initial_scripts();
    }

    result
}

/// Build a pipeline from a pre-loaded document (from [`elidex_navigation::publish_document`]).
///
/// Merges all stylesheets, executes all scripts in document order,
/// resolves styles, computes layout, and builds the display list. The document
/// consumes the input issued for this load.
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
    input: crate::DocumentInput,
    font_db: &FontDatabase,
    cookie_jar: Option<Arc<elidex_net::CookieJar>>,
    web_storage: Option<Arc<elidex_storage_core::WebStorageManager>>,
    viewport: Size,
    device_facts: crate::ipc::DeviceFacts,
    activation: crate::DocumentActivation,
    pre_eval_state: Option<PreEvalFrameState>,
    history_state: Option<Vec<u8>>,
) -> PipelineResult {
    let (generation, network_handle) = input.into_parts();
    let elidex_navigation::LoadedDocument {
        mut dom,
        document,
        scripts,
        stylesheet_completions,
        url,
        redirected,
        manifest_url: _, // Handled by content thread → IPC → browser thread.
    } = loaded;

    elidex_form::init_form_controls(&mut dom);

    let registry = Arc::new(create_css_property_registry());

    // Shell-owned frame config (no VM getter — B19): capture off `pre_eval_state`
    // before it is moved into the builder, to seed the `PipelineResult` fields the
    // OOP `Navigate` rebuild reads back.
    let document_fonts = document_fonts(font_db, pre_eval_state.as_ref().map(|s| s.iframe_depth));
    let (credentialless, referrer) = pre_eval_state
        .as_ref()
        .map_or((false, None), |s| (s.credentialless, s.referrer.clone()));
    let (session, runtime, viewport_overflow, animation_engine) = prepare_script_runtime(
        &mut dom,
        document,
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

    let mut result = PipelineResult {
        retry_source: None,
        stylesheet_completions,
        pending_initial_scripts: Some(scripts),
        generation,
        display_list: Arc::default(),
        backgrounds: None,
        background_frame: None,
        dom,
        document,
        session,
        runtime,
        font_db: document_fonts,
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
        broker_keepalive: None,
        engine_mode: EngineMode::BrowserCompat,
        listed_version: None,
        update_due: false,
        #[cfg(test)]
        render_passes: 0,
    };

    // Start CSS animations declared in initial styles.
    if !activation.defer_until_registered {
        result.run_initial_scripts();
    }

    result
}

#[cfg(test)]
mod author_background;
#[cfg(test)]
mod page_unit_tests;
