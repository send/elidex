//! Window management and event loop shell for elidex.
//!
//! Provides the top-level integration that ties together parsing, styling,
//! layout, and rendering into a windowed application.
//!
//! # Usage
//!
//! ```ignore
//! elidex_shell::run("<h1>Hello</h1>", "h1 { color: red; }").unwrap();
//! ```

/// Maximum rounds of CE callback stabilization after `re_render` flush.
const MAX_CE_STABILIZATION_ROUNDS: usize = 8;

pub(crate) mod animation;
mod app;
pub(crate) mod chrome;
mod content;
mod document_activation;
pub(crate) use document_activation::PreEvalFrameInputs;
pub use document_activation::{build_pipeline_from_loaded, build_pipeline_from_url};
use document_activation::{DocumentActivation, DocumentGeneration, DocumentInput};
mod gpu;
pub mod ipc;
mod key_dispatch;
pub(crate) mod key_map;
mod pipeline;
mod shortcuts;
mod task_turn;
pub use pipeline::{build_pipeline_interactive, PreEvalFrameState};
// `pub(crate)` builders keep their crate-only visibility across the move — the
// re-export mirrors the original in-`lib.rs` `pub(crate) fn` reach so every
// `crate::build_pipeline_*` call site stays identical.
pub(crate) use pipeline::{
    build_pipeline_interactive_shared, build_pipeline_interactive_with_network,
};

#[cfg(test)]
mod forced_break_tests;
#[cfg(test)]
mod inline_form_control_tests;
#[cfg(test)]
mod inline_level_tests;
#[cfg(test)]
mod inline_replaced_tests;
#[cfg(test)]
mod net_test_support;
#[cfg(test)]
mod render_constructs_cells;
#[cfg(test)]
mod render_constructs_effects;
#[cfg(test)]
mod selector_input_tests;
#[cfg(test)]
mod slot_projection_tests;
#[cfg(test)]
mod table_fixup_tests;
#[cfg(test)]
mod table_track_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod unrendered_document_tests;

use std::rc::Rc;
use std::sync::Arc;

use elidex_css::Stylesheet;
use elidex_css_anim::engine::AnimationEngine;
use elidex_dom_compat::{
    get_presentational_hints, legacy_ua_stylesheet, parse_compat_stylesheet_with_registry,
};
use elidex_ecs::EcsDom;
use elidex_ecs::Entity;
use elidex_js::ElidexJsEngine;
mod page_scroll;
mod screen;
mod screen_list;
use elidex_plugin::{EngineMode, Size, ViewportOverflow};
use elidex_render::DisplayList;
use elidex_script_session::{
    DomApiError, DomApiErrorKind, HostDriver, ScriptContext, ScriptEngine, SessionCore,
};
use elidex_style::{resolve_styles_with_compat, StyleInputs};
use elidex_text::FontDatabase;
use screen::{FrameDuties, LayoutRun, Screen};
use screen_list::BackgroundFrame;
use winit::event_loop::EventLoop;

use animation::{
    apply_active_animations, capture_before_change, detect_and_start_transitions,
    sync_css_animations, take_before_change,
};

use app::App;

/// Work has arrived on a browser IPC channel under ControlFlow::Wait.
#[derive(Debug, Clone, Copy)]
pub enum WakeEvent {
    /// Drain pending messages and present only if the visible state changed.
    Repaint,
}

/// Windowing-independent notification for a successful channel send.
pub type WakeHandle = Box<dyn Fn() + Send + Sync>;

/// Build the CSS property registry with all standard property handlers.
///
/// Delegates to [`elidex_style::create_css_property_registry`].
#[must_use]
pub fn create_css_property_registry() -> elidex_plugin::CssPropertyRegistry {
    elidex_style::create_css_property_registry()
}

/// Default viewport width for the initial layout pass.
const DEFAULT_VIEWPORT_WIDTH: f32 = 1024.0;
/// Default viewport height for the initial layout pass.
const DEFAULT_VIEWPORT_HEIGHT: f32 = 768.0;

/// HTML content for a blank new-tab page.
const BLANK_TAB_HTML: &str = "<html><body><h1>New Tab</h1></body></html>";
/// CSS for the blank new-tab page.
const BLANK_TAB_CSS: &str = "body { background-color: #ffffff; color: #333333; font-family: sans-serif; } h1 { text-align: center; margin-top: 200px; }";

/// Resolve styles under the engine-wide [`EngineMode`]'s style-compat policy.
///
/// `BrowserCompat` applies the compat cascade — the legacy UA stylesheet + HTML
/// presentational hints (WHATWG HTML §15.2) + the CSS property registry for
/// handler-based `is_inherited()` / `initial_value()` / `get_computed()`
/// dispatch. `BrowserCore` / `App` resolve against the modern UA baseline only
/// (no legacy UA sheet, no presentational hints).
///
/// The style-compat policy is derived **in parallel** to the Web-API
/// `SpecLevelPolicy` from the same one [`EngineMode`], so the CSS pipeline carries
/// no dependency on a Web-API classification enum (web-api-compat-split design
/// §5 / R3-6). Both arms evaluate `@media` with the same device facts.
fn resolve_with_mode(
    dom: &mut EcsDom,
    author_stylesheets: &[&Stylesheet],
    base: Option<&url::Url>,
    viewport: Size,
    media: elidex_css::media::MediaEnvironment,
    engine_mode: EngineMode,
) -> ViewportOverflow {
    let legacy_ua = [legacy_ua_stylesheet()];
    let inputs = style_inputs(
        author_stylesheets,
        &legacy_ua,
        base,
        viewport,
        media,
        engine_mode,
    );
    resolve_styles_with_compat(dom, &inputs)
}

/// `legacy_ua` holds [`legacy_ua_stylesheet`]; only a compat mode uses it.
fn style_inputs<'a>(
    author_stylesheets: &'a [&'a Stylesheet],
    legacy_ua: &'a [&'a Stylesheet],
    base: Option<&'a url::Url>,
    viewport: Size,
    media: elidex_css::media::MediaEnvironment,
    engine_mode: EngineMode,
) -> StyleInputs<'a> {
    let compat = engine_mode.style_compat_policy().presentational_compat();
    StyleInputs {
        author_stylesheets,
        // Core (BrowserCore/App): modern UA baseline only — no legacy UA sheet,
        // no presentational hints. This is the `elidex_style::resolve_styles`
        // surface with the caller's media environment. The modern baseline (core
        // `ua_stylesheet`) carries the standard §15.3 conforming rendering since
        // the UA-sheet reclassification (#408), so dropping the legacy sheet drops
        // only obsolete-element rendering (strike/big/center) + presentational
        // hints — standard rendering (e.g. `<strong>` bold) survives in core.
        extra_ua_sheets: if compat { legacy_ua } else { &[] },
        hint_generator: if compat {
            &get_presentational_hints
        } else {
            &no_hints
        },
        viewport,
        media,
        base,
    }
}

/// No-op presentational-hint generator for the core (non-compat) cascade.
///
/// The compat arm uses [`get_presentational_hints`]; `BrowserCore`/`App` supply
/// no hints (modern UA baseline). Mirrors `elidex_style`'s private `no_hints`.
fn no_hints(_entity: Entity, _dom: &EcsDom) -> Vec<elidex_css::Declaration> {
    Vec::new()
}

/// Run the full browser pipeline and display the result in a window.
///
/// Parses HTML, applies CSS, computes layout, builds a display list,
/// and opens a window rendering the result via Vello + wgpu.
///
/// Content processing (DOM, JS, style, layout) runs on a dedicated thread,
/// communicating with the browser thread via message passing.
///
/// This function blocks until the window is closed.
pub fn run(html: &str, css: &str) -> Result<(), Box<dyn std::error::Error>> {
    let event_loop = EventLoop::<WakeEvent>::with_user_event().build()?;
    let proxy = event_loop.create_proxy();
    let profile = elidex_storage_core::ProfileRoot::resolve()?;
    let mut app = App::new_threaded(html.to_string(), css.to_string(), proxy, &profile);
    event_loop.run_app(&mut app)?;

    Ok(())
}

/// Execute the rendering pipeline without opening a window.
///
/// Useful for testing the parse → style → layout → display list chain.
/// Includes script execution phase: `<script>` tags are evaluated after
/// initial style resolution, followed by re-resolution and layout.
///
/// Delegates to [`build_pipeline_interactive`] and returns only the display list.
#[must_use]
pub fn build_pipeline(html: &str, css: &str) -> Arc<DisplayList> {
    let mut result = build_pipeline_interactive(html, css);
    finish_static_tasks(&mut result);
    result.display_list
}

// A one-shot caller has no next frame. Bound self-post chains even if
// every message creates a successor.
const MAX_STATIC_MESSAGE_TURNS: usize = 32;

fn finish_static_tasks(result: &mut PipelineResult) {
    let mut changed = false;
    for _ in 0..MAX_STATIC_MESSAGE_TURNS {
        let Some(dirty) = result.pump_host_turn() else {
            break;
        };
        changed |= dirty;
        if !result.runtime.has_queued_tasks() {
            break;
        }
    }
    if changed {
        result.render_after_tasks();
    }
    if result.runtime.has_queued_tasks() {
        eprintln!(
            "[build_pipeline] tasks remain after {MAX_STATIC_MESSAGE_TURNS} additional turns"
        );
    }
}

/// Result of the interactive rendering pipeline.
///
/// Contains all state needed to handle user events and re-render.
#[allow(clippy::struct_excessive_bools)] // Independent facts of one document.
pub struct PipelineResult {
    stylesheet_completions: Vec<elidex_navigation::loader::StylesheetCompletion>,
    pending_initial_scripts: Option<Vec<elidex_navigation::ResolvedScript>>,
    generation: DocumentGeneration,
    /// The display list of the page. A build makes a new one.
    pub display_list: Arc<DisplayList>,
    // Retire before the document and its network handle, including on unwind.
    backgrounds: Option<Box<elidex_navigation::BackgroundRequests>>,
    background_frame: Option<Box<BackgroundFrame>>,
    /// The ECS DOM.
    pub dom: EcsDom,
    /// The document root entity.
    pub document: Entity,
    /// The script session state.
    pub session: SessionCore,
    /// The JavaScript runtime (S5-6b flip: boa `JsRuntime` → VM `ElidexJsEngine`).
    pub runtime: ElidexJsEngine,
    /// Document shaping handle backed by shared font resources.
    pub font_db: Arc<FontDatabase>,
    /// The URL of the current page, if loaded from a URL.
    pub url: Option<url::Url>,
    /// Whether the load of this document followed a redirect
    /// (`LoadedDocument::redirected`).
    pub redirected: bool,
    /// This document's own handle at the Network Process broker, the one its VM
    /// has. No other document reads it, and it ends with the document.
    /// `disconnected()` when no broker is available (standalone tests).
    pub network_handle: Rc<elidex_net::broker::NetworkHandle>,
    // Only the owner may retry after registration failed. The error
    // document and its runtime get an offline endpoint.
    retry_source: Option<Rc<elidex_net::broker::NetworkHandle>>,
    /// The document's cookie jar (a shared cross-cutting session resource,
    /// CLAUDE.md side-store exception (b)) — retained shell-side so navigation /
    /// iframe builds thread it into the next pipeline WITHOUT reading it back
    /// through the engine (the `HostDriver` trait has `install_cookie_jar` but
    /// deliberately no getter). B18.
    pub cookie_jar: Option<Arc<elidex_net::CookieJar>>,
    /// Whether this frame is a `credentialless` iframe — a browsing-context
    /// config (CLAUDE.md side-store exception (b)), NOT a VM-observable fact: the
    /// VM has no `credentialless()` getter (its opaque-origin behaviour derives
    /// from `set_origin`, S5-4b). Retained shell-side (the B18 cookie_jar
    /// precedent) to feed the OOP `Navigate` rebuild's `PreEvalFrameInputs`.
    /// `false` on a top-level document. (B19)
    pub credentialless: bool,
    /// The document's navigation referrer (an iframe's parent document URL,
    /// §7.4.2). The `HostDriver` trait has a `set_navigation_referrer` setter but
    /// deliberately NO getter (the shell-owned-config pattern: B18 cookie_jar /
    /// B20 device-facts), so the shell retains the value here to feed the OOP
    /// `Navigate` rebuild rather than reading it back. `None` on a top-level
    /// document / no referrer.
    pub referrer: Option<url::Url>,
    /// The broker behind `network_handle` if the App does not own it: that of a
    /// standalone pipeline or of a `credentialless` frame. `None` in normal tab mode.
    ///
    /// Declared after `runtime` and `network_handle`, so that the handles are
    /// dropped before it: dropping it ends the broker's thread.
    #[allow(dead_code)]
    pub(crate) broker_keepalive: Option<elidex_net::broker::NetworkProcessHandle>,
    /// CSS property registry (cached to avoid re-creation on each re-render).
    /// `Arc`-wrapped so it can be shared with child iframe pipelines.
    pub registry: Arc<elidex_plugin::CssPropertyRegistry>,
    /// CSS animation/transition engine.
    pub animation_engine: AnimationEngine,
    /// CSS Transitions 2 §3.2 generation shared by this top-level context.
    transition_generation: std::sync::Arc<std::sync::atomic::AtomicU64>,
    /// Current viewport dimensions for layout.
    pub viewport: Size,
    /// Window facts shared by CSS, the script runtime and new child frames.
    pub(crate) device_facts: crate::ipc::DeviceFacts,
    /// Whether the text input caret should be visible in the display list.
    ///
    /// Set by the content thread's caret blink timer. Defaults to `true`.
    pub caret_visible: bool,
    /// Viewport-level overflow propagated from root/body element.
    pub viewport_overflow: ViewportOverflow,
    /// Engine-wide operating mode — the embedder's single mode authority.
    ///
    /// The shell is a browser embedder, so a production session is
    /// [`EngineMode::BrowserCompat`] (the byte-identical full compat surface).
    /// Read by `re_render` and the pipeline builders to derive the style-compat
    /// policy ([`EngineMode::style_compat_policy`]); the *same* field will feed VM
    /// construction at the boa→elidex-js-VM cutover, so there is one mode authority,
    /// not a style-only one. `BrowserCore`/`App` await the async-core storage
    /// precondition (`#11-async-core-storage-cookiestore`) before a real session
    /// selects them — until then they are exercised by tests only.
    pub engine_mode: EngineMode,
    /// The version of the tree in the list of the last update. `None`: no update has built
    /// a list yet. A paint without the settling before it is no update.
    listed_version: Option<u64>,
    /// An update is due for a reason that the version does not show. An update clears it
    /// before it settles, so a reason that is raised later stays for the next one.
    update_due: bool,
    /// The updates of this document.
    #[cfg(test)]
    render_passes: u32,
}

/// On a Document whose viewport changed since it was told: the size that it was told last. It
/// stays while the document is hidden (HTML §8.1.7.3 "update the rendering" step 3).
struct ToldViewport(Size);

struct ScreenRead {
    document_url: url::Url,
    screen: Screen,
    animations: AnimationEngine,
}

impl std::fmt::Debug for ScreenRead {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ScreenRead")
            .field("document", &self.screen.document)
            .finish_non_exhaustive()
    }
}

fn screen_sheets(
    dom: &mut EcsDom,
    document: Entity,
    registry: &Arc<elidex_plugin::CssPropertyRegistry>,
) -> Vec<Arc<Stylesheet>> {
    elidex_dom_api::collect_with_registry(document, dom, Some(registry), |css| {
        Arc::new(parse_compat_stylesheet_with_registry(
            css,
            elidex_css::Origin::Author,
            registry,
        ))
    })
}

fn screen_cascade(
    dom: &mut EcsDom,
    sheets: &[Arc<Stylesheet>],
    base: Option<&url::Url>,
    viewport: Size,
    media: elidex_css::media::MediaEnvironment,
    mode: EngineMode,
) -> ViewportOverflow {
    let refs: Vec<&Stylesheet> = sheets.iter().map(AsRef::as_ref).collect();
    resolve_with_mode(dom, &refs, base, viewport, media, mode)
}

impl ScreenRead {
    fn update_layout(&mut self, dom: &mut EcsDom, target: Entity) -> Result<(), DomApiError> {
        // The reader can outlive the call that bound it to the VM.
        let entry = elidex_layout::LayoutEntry::capture();
        self.screen.base =
            elidex_dom_api::api_base_url(dom, self.screen.document, &self.document_url);
        let current = self.screen.current_at(dom, FrameDuties::Open, entry);
        if !current {
            elidex_stack::ensure_render_entry().map_err(|_| DomApiError {
                kind: DomApiErrorKind::StackExhausted,
                message: "Insufficient stack for synchronous layout".into(),
            })?;
        }
        capture_before_change(dom, self.screen.document);
        let kept = current || self.run_pass(dom, FrameDuties::Open, entry) == LayoutRun::Kept;
        #[cfg(not(test))]
        let _ = (target, kept);
        #[cfg(test)]
        if kept && screen::check::enabled() {
            let document = self.screen.document;
            let rerun = screen::check::Rerun::start(dom, document, Some(target));
            let _ = self.run_pass(dom, rerun.duties(), entry);
            rerun.finish(dom, document, Some(target));
        }
        Ok(())
    }

    fn pay_boxes(&mut self, dom: &mut EcsDom, target: Entity) -> Result<(), DomApiError> {
        let document = self.screen.document;
        if dom.world().satisfies::<&screen::BoxesOwed>(document) {
            self.update_layout(dom, target)?;
        }
        Ok(())
    }

    fn run_pass(
        &mut self,
        dom: &mut EcsDom,
        duties: FrameDuties,
        entry: elidex_layout::LayoutEntry,
    ) -> LayoutRun {
        let screen = &self.screen;
        let pass = screen.begin(dom, &mut self.animations, duties, entry);
        animation::apply_samples(
            dom,
            screen.document,
            &screen.registry,
            screen.viewport,
            screen.media.resolution_dppx,
            &self.animations,
        );
        pass.finish(dom)
    }
}

impl elidex_script_session::LayoutReader for ScreenRead {
    fn document_url_changed(&mut self, url: &url::Url) {
        self.document_url.clone_from(url);
    }
    fn refresh(
        &mut self,
        dom: &mut EcsDom,
        target: Entity,
        property: &str,
    ) -> Result<bool, DomApiError> {
        let name = if property.starts_with("--") {
            "--*"
        } else {
            property
        };
        elidex_plugin::tally::count("script-reads", name);
        self.update_layout(dom, target)?;
        Ok(elidex_layout::geometry_applies(dom, target, property))
    }

    fn style_path(
        &mut self,
        dom: &mut EcsDom,
        target: Entity,
    ) -> Result<Option<Vec<(Entity, elidex_plugin::ComputedStyle)>>, DomApiError> {
        let document = self.screen.document;
        let published = dom
            .world()
            .satisfies::<&elidex_plugin::ComputedStyle>(target);
        if published {
            if !dom.world().satisfies::<&screen::AnsweredByPath>(document) {
                return Ok(None);
            }
            // A sample is written over the published style only.
            if animation::has_effect(dom, target) {
                self.pay_boxes(dom, target)?;
                return Ok(None);
            }
        }
        self.screen.base = elidex_dom_api::api_base_url(dom, document, &self.document_url);
        let path = self.screen.style_path(dom, target);
        elidex_plugin::tally::count(
            "style-reads",
            match (path.is_some(), published) {
                (true, true) => "path-of-a-styled-element",
                (true, false) => "path-of-a-new-element",
                (false, _) => "no-path",
            },
        );
        if path.is_some() {
            let _ = dom.world_mut().insert_one(document, screen::AnsweredByPath);
            if !published {
                let _ = dom.world_mut().insert_one(document, screen::BoxesOwed);
            }
        } else if !published {
            self.update_layout(dom, target)?;
        }
        Ok(path)
    }

    fn refresh_boxes(&mut self, dom: &mut EcsDom, target: Entity) -> Result<(), DomApiError> {
        self.pay_boxes(dom, target)
    }

    fn rendered_text(
        &mut self,
        dom: &mut EcsDom,
        target: Entity,
    ) -> Result<Option<Vec<elidex_plugin::RenderedTextItem>>, DomApiError> {
        self.update_layout(dom, target)?;
        Ok(elidex_layout::rendered_text_items(dom, target))
    }
}

impl PipelineResult {
    fn bind_layout_reader(&mut self) {
        self.session.set_layout_reader(ScreenRead {
            document_url: self
                .runtime
                .current_url()
                .unwrap_or_else(elidex_ecs::about_blank_url),
            screen: Screen::from(&*self),
            animations: self.animation_engine.clone(),
        });
    }

    pub(crate) fn is_visible(&self) -> bool {
        self.dom.document_is_visible(self.document)
    }

    /// What is painted at `point` of the viewport.
    fn hit_test(&mut self, point: elidex_plugin::Point) -> Option<elidex_layout::HitTestResult> {
        self.dom.prepare_slot_projections();
        let scroll = self.scroll_offset();
        elidex_layout::hit_test_with_scroll(
            &self.dom,
            &elidex_layout::HitTestQuery { point, scroll },
        )
    }

    /// Dispatch a DOM event through the propagation path.
    ///
    /// Returns `true` if `preventDefault()` was called.
    ///
    /// S5-6b batch-bind bracket (§4.1 "UA / lifecycle event dispatch"): build
    /// `ScriptContext` ONCE, bind through it, drive `script_dispatch_event`
    /// under the SAME `&mut ctx`, unbind. `with_bound`'s RAII guard makes the
    /// bracket panic-safe and unpaired-form-unrepresentable. The driving-order
    /// invariant (never reconstruct `ScriptContext::new(&mut dom,…)` mid-bracket
    /// — a fresh `&mut dom` invalidates the bound `*mut dom`) is held by
    /// threading the single `ctx` the closure receives.
    ///
    /// The post-dispatch microtask + CE-reaction checkpoint (HTML §8.1.4.4
    /// *clean up after running script*) is owned by `script_dispatch_event`
    /// itself (it calls `drain_reactions` after the 3-phase listener walk), so
    /// this method must NOT drain again — a second checkpoint would run tasks a
    /// reaction queued (e.g. a `postMessage`) in THIS dispatch turn instead of
    /// the next one, perturbing observable ordering.
    #[allow(unsafe_code)]
    pub fn dispatch_event(&mut self, event: &mut elidex_script_session::DispatchEvent) -> bool {
        self.bind_layout_reader();
        let mut ctx = ScriptContext::new(&mut self.session, &mut self.dom, self.document);
        // SAFETY: `ctx` outlives the bracket and neither this method nor the
        // trait methods touch `ctx.session` / `ctx.dom` through a `&mut` while
        // bound (they use the bound pointers) — the `with_bound` contract.
        unsafe {
            self.runtime.with_bound(&mut ctx, |engine, ctx| {
                let active = engine.active_document();
                elidex_script_session::script_dispatch_event(engine, event, ctx, active)
            })
        }
    }

    /// Evaluate a JavaScript source string (bracketed, §4.1).
    #[allow(unsafe_code)]
    pub fn eval_script(&mut self, source: &str) -> elidex_script_session::EvalResult {
        self.bind_layout_reader();
        let mut ctx = ScriptContext::new(&mut self.session, &mut self.dom, self.document);
        // SAFETY: see `dispatch_event` — the `with_bound` unaliased contract.
        unsafe {
            self.runtime
                .with_bound(&mut ctx, |engine, ctx| engine.eval(source, ctx))
        }
    }

    /// Web Animations 1 §4.4, “update animations and send events”, steps 3–5: run the
    /// microtask checkpoint before taking the document’s pending-event snapshot.
    #[allow(unsafe_code)]
    fn animation_microtask_checkpoint(&mut self) {
        self.bind_layout_reader();
        let mut ctx = ScriptContext::new(&mut self.session, &mut self.dom, self.document);
        // SAFETY: the exclusive pipeline borrow owns both the runtime and the context.
        unsafe {
            self.runtime.with_bound(
                &mut ctx,
                elidex_script_session::ScriptEngine::run_microtasks,
            );
        }
    }

    /// Drain and execute all ready timers (bracketed, §4.1).
    pub fn drain_timers(&mut self) -> Vec<elidex_script_session::EvalResult> {
        self.drain_timers_with_activity().1
    }

    #[allow(unsafe_code)]
    fn drain_timers_with_activity(&mut self) -> (bool, Vec<elidex_script_session::EvalResult>) {
        self.bind_layout_reader();
        let mut ctx = ScriptContext::new(&mut self.session, &mut self.dom, self.document);
        // SAFETY: see `dispatch_event` — the `with_bound` unaliased contract.
        unsafe {
            self.runtime.with_bound(&mut ctx, |engine, ctx| {
                engine.drain_timers_with_activity(ctx)
            })
        }
    }

    /// Deliver a batch of flushed `MutationRecord`s to the engine and drain
    /// the resulting custom-element reactions, in ONE batch bracket (§4.1 +
    /// §4.3.1).
    ///
    /// `deliver_mutation_records` runs the record→CE enqueue (S5-6b §4.3.1,
    /// the single `elidex_custom_elements` classification) and
    /// `MutationObserver` delivery in one microtask checkpoint; `drain_reactions`
    /// then runs the tasks and reactions that its callbacks left. Both are
    /// assume-bound, so they run
    /// inside the `with_bound` bracket. `records` is external data (the flush
    /// output) — the driving-order invariant only forbids touching
    /// `ctx.session` / `ctx.dom` while bound, which neither method does.
    #[allow(unsafe_code)]
    fn deliver_records_and_drain(&mut self, records: &[elidex_script_session::MutationRecord]) {
        self.bind_layout_reader();
        let mut ctx = ScriptContext::new(&mut self.session, &mut self.dom, self.document);
        // SAFETY: see `dispatch_event` — the `with_bound` unaliased contract.
        // `records` is owned outside the bracket and does not alias `ctx`.
        unsafe {
            self.runtime.with_bound(&mut ctx, |engine, ctx| {
                engine.deliver_mutation_records(records);
                engine.drain_reactions(ctx);
            });
        }
    }

    /// Run the tasks this document's script left queued, if there are any, and
    /// say whether there were.  A rendering update only queues (HTML §8.1.7.3:
    /// the update is one task, and the tasks it queues are later ones).
    /// `run_turn` runs them with the other work of a turn; this is the
    /// step for tasks alone.
    ///
    /// After [`Self::eval_script`] or [`Self::drain_timers`], call once per
    /// host turn until this returns false. A listener can keep posting forever.
    pub fn run_queued_tasks(&mut self) -> bool {
        if !self.runtime.has_queued_tasks() {
            return false;
        }
        self.deliver_records_and_drain(&[]);
        true
    }

    /// Flush every dirty `<canvas>` into its display-list source (HTML §4.12.5),
    /// in ONE batch bracket (§4.1). Bracketed because `sync_dirty_canvases` is
    /// assume-bound (it reads the bound `EcsDom` to reach each canvas's backing
    /// store). `drain_reactions` follows the bracket contract — a canvas sync
    /// fires no JS itself, so the checkpoint is a no-op on an empty queue, but it
    /// keeps the post-deliver microtask/CE-reaction drain uniform with
    /// `dispatch_event` / `deliver_records_and_drain`.
    #[allow(unsafe_code)]
    pub fn sync_dirty_canvases(&mut self) {
        self.bind_layout_reader();
        let mut ctx = ScriptContext::new(&mut self.session, &mut self.dom, self.document);
        // SAFETY: see `dispatch_event` — the `with_bound` unaliased contract.
        unsafe {
            self.runtime.with_bound(&mut ctx, |engine, ctx| {
                engine.sync_dirty_canvases();
                engine.drain_reactions(ctx);
            });
        }
    }

    /// Non-consuming peek at whether any `<canvas>` is dirty — the render-dirty
    /// signal for a turn whose only visible effect is a canvas draw. A draw
    /// inserts a `CanvasDirty` marker (HTML §4.12.5) but bumps no DOM-tree
    /// version, so `needs_update` asks this too. Peek, don't
    /// consume — an update stays the single drain point
    /// ([`sync_dirty_canvases`](Self::sync_dirty_canvases)). Reads the pipeline's own `dom`
    /// directly (not through a `with_bound` bracket): the marker is a plain
    /// component read, no JS runs.
    #[must_use]
    pub fn has_dirty_canvas(&self) -> bool {
        elidex_api_canvas::has_dirty_canvas(&self.dom)
    }

    /// Deliver the queued `ResizeObserver` + `IntersectionObserver` callbacks in
    /// ONE batch bracket (§4.1 "no per-channel brackets" for the contiguous
    /// pair). Both are assume-bound (they read the bound state — intersection
    /// reads the viewport from it, no longer a passed `Rect`) and fire in this
    /// spec order (resize before intersection). `drain_reactions` follows the
    /// bracket contract, draining the microtask + CE reactions the observer
    /// callbacks produced.
    ///
    /// Nothing for a document that is hidden (HTML §8.1.7.3 "update the rendering" step 3
    /// removes it before steps 16 and 19), nor for one without an observed target.
    pub fn deliver_layout_observations(&mut self) {
        if self.is_visible() && elidex_api_observers::has_layout_target(&self.dom) {
            self.with_baseline(Self::call_layout_observers);
        }
    }

    #[allow(unsafe_code)]
    fn call_layout_observers(&mut self) {
        self.bind_layout_reader();
        let mut ctx = ScriptContext::new(&mut self.session, &mut self.dom, self.document);
        // SAFETY: see `dispatch_event` — the `with_bound` unaliased contract.
        unsafe {
            self.runtime.with_bound(&mut ctx, |engine, ctx| {
                engine.deliver_resize_observations();
                engine.deliver_intersection_observations();
                engine.drain_reactions(ctx);
            });
        }
    }

    /// Fire `versionchange` at this engine's open IndexedDB connections to
    /// `db_name` (IndexedDB-3 §4.2), in ONE batch bracket (§4.1). Assume-bound
    /// (it reaches the bound VM's open connections); `drain_reactions` follows
    /// the bracket contract, draining the microtask + CE reactions the
    /// `versionchange` handler produced.
    #[allow(unsafe_code)]
    pub fn deliver_idb_versionchange(
        &mut self,
        db_name: &str,
        old_version: u64,
        new_version: Option<u64>,
    ) {
        self.bind_layout_reader();
        let mut ctx = ScriptContext::new(&mut self.session, &mut self.dom, self.document);
        // SAFETY: see `dispatch_event` — the `with_bound` unaliased contract.
        // `db_name` is borrowed external data and does not alias `ctx`.
        unsafe {
            self.runtime.with_bound(&mut ctx, |engine, ctx| {
                engine.deliver_idb_versionchange(db_name, old_version, new_version);
                engine.drain_reactions(ctx);
            });
        }
    }

    /// Deliver a Service Worker client update from the shell coordinator to the
    /// window-realm `navigator.serviceWorker` client (the browser→content
    /// direction of the DR-B back-channel, WHATWG SW §3.1/§3.4). Settles
    /// `register()`/`update()`/`unregister()` promises and fires
    /// `statechange`/`updatefound`/`controllerchange`/`message`, in ONE bracket.
    #[allow(unsafe_code)]
    pub fn deliver_sw_client_update(&mut self, update: elidex_api_sw::SwClientUpdate) {
        self.bind_layout_reader();
        let mut ctx = ScriptContext::new(&mut self.session, &mut self.dom, self.document);
        // SAFETY: see `dispatch_event` — the `with_bound` unaliased contract.
        // `update` is owned external data and does not alias `ctx`.
        unsafe {
            self.runtime.with_bound(&mut ctx, |engine, ctx| {
                engine.deliver_sw_client_update(update);
                engine.drain_reactions(ctx);
            });
        }
    }

    /// Deliver the popstate / hashchange of a same-document history-step
    /// application (WHATWG HTML §7.4.6.2), in ONE batch bracket (§4.1).
    /// Assume-bound (it fires at the bound VM's `Window` and reconstructs
    /// `history.state`); it was previously called UNBRACKETED and so was a
    /// silent no-op. `drain_reactions` follows the bracket contract, draining
    /// the microtask + CE reactions the popstate/hashchange handlers produced.
    #[allow(unsafe_code)]
    pub fn deliver_history_step_events(&mut self, ev: elidex_script_session::HistoryStepEvents) {
        self.bind_layout_reader();
        let mut ctx = ScriptContext::new(&mut self.session, &mut self.dom, self.document);
        // SAFETY: see `dispatch_event` — the `with_bound` unaliased contract.
        // `ev` is owned external data and does not alias `ctx`.
        unsafe {
            self.runtime.with_bound(&mut ctx, |engine, ctx| {
                engine.deliver_history_step_events(ev);
                engine.drain_reactions(ctx);
            });
        }
    }

    /// Give the document the viewport `size`, without telling it. The engine gets it together with
    /// the current `device_facts`, so a `resize` listener reads the new `matchMedia().matches`.
    pub(crate) fn set_viewport(&mut self, size: Size) {
        let last = std::mem::replace(&mut self.viewport, size);
        let world = self.dom.world_mut();
        if last != size && world.get::<&ToldViewport>(self.document).is_err() {
            let _ = world.insert_one(self.document, ToldViewport(last));
        }
        self.update_due = true;
        self.runtime.set_media_environment(
            f64::from(size.width),
            f64::from(size.height),
            self.device_facts.dppx,
            self.device_facts.color_scheme,
            self.device_facts.reduced_motion,
        );
    }

    /// CSSOM View §13.1 "run the resize steps", unless the document is hidden. Returns whether
    /// its viewport was set to another size since the last run.
    pub(crate) fn run_resize_steps(&mut self) -> bool {
        if !self.is_visible() {
            return false;
        }
        let world = self.dom.world_mut();
        let told = world.remove_one::<ToldViewport>(self.document);
        if told.as_ref().is_ok_and(|told| told.0 != self.viewport) {
            // The Window has the listeners on its own entity, which the first bind makes.
            let window = self.runtime.window_entity().unwrap_or(self.document);
            let mut resize = elidex_script_session::DispatchEvent::new_composed("resize", window);
            resize.bubbles = false;
            resize.cancelable = false;
            self.dispatch_event(&mut resize);
        }
        told.is_ok()
    }

    /// HTML §8.1.7.3 "update the rendering" steps 8 and 10 for this document alone.
    pub(crate) fn report_viewport(&mut self) {
        self.run_resize_steps();
        self.deliver_media_query_changes();
    }

    /// Run the CSSOM-View §4.2 "evaluate media queries and report changes" pass and
    /// fire `change` at flipped `MediaQueryList`s, in ONE batch bracket (§4.1). The
    /// media sibling of [`deliver_layout_observations`](Self::deliver_layout_observations):
    /// the shell pushes the environment via `set_media_environment` (outside any
    /// bracket), then calls this once per update-the-rendering step to report flips.
    /// Assume-bound (it re-evaluates the bound VM's live `MediaQueryList`s);
    /// `drain_reactions` follows the bracket contract, draining the microtask + CE
    /// reactions the `change` handlers produced. A hidden document waits until it is visible.
    #[allow(unsafe_code)]
    pub fn deliver_media_query_changes(&mut self) {
        if !self.is_visible() {
            return;
        }
        self.bind_layout_reader();
        let mut ctx = ScriptContext::new(&mut self.session, &mut self.dom, self.document);
        // SAFETY: see `dispatch_event` — the `with_bound` unaliased contract.
        unsafe {
            self.runtime.with_bound(&mut ctx, |engine, ctx| {
                engine.deliver_media_query_changes();
                engine.drain_reactions(ctx);
            });
        }
    }

    /// Collect standalone rule references from surviving target components.
    pub(crate) fn prune_unused_keyframes(&mut self) {
        let mut targets = self
            .dom
            .world()
            .query::<&elidex_css_anim::engine::ActiveAnimations>();
        let referenced = targets
            .iter()
            .flat_map(|target| {
                target
                    .active_animations()
                    .iter()
                    .map(elidex_css_anim::instance::AnimationInstance::name)
            })
            .collect();
        self.animation_engine.prune_unused_keyframes(&referenced);
    }
}

/// Re-render after DOM changes: [`settle_before_paint`], then [`paint`].
pub(crate) fn re_render(result: &mut PipelineResult) {
    settle_before_paint(result);
    paint(result);
    // After the paint: the style pass takes generated content out of the tree and puts it in
    // again, which gives a new version.
    result.listed_version = Some(result.tree_version());
}

/// The part of a render before the paint, which can run script: the mutation records,
/// the custom element reactions and the focus fixup.
///
/// The flush record stream is delivered + consumed INTERNALLY (observers + CE via
/// `deliver_records_and_drain`); it is no longer returned. The step-17 focus
/// fixup runs every update, independent of it. The
/// shell's former record consumers (focusable-cache invalidation, iframe
/// add/remove detection) moved to the §4.3.8 version-delta
/// (`PipelineResult::listed_version`), because under the VM flip this flush
/// is usually EMPTY — VM-native mutations write the `EcsDom` directly and never
/// enter `SessionCore::pending`, so a record stream would starve those consumers.
pub(crate) fn settle_before_paint(result: &mut PipelineResult) {
    // First: a reason that is raised from here on stays for the next update.
    result.update_due = false;
    #[cfg(test)]
    {
        result.render_passes += 1;
    }
    // Flush applies buffered mutations to the DOM. `flush` runs OUTSIDE any
    // batch bracket — it takes `&mut dom`, which the bound `*mut dom` aliasing
    // contract forbids overlapping (§4.1). It returns a flat record stream (a
    // childList move yields two records).
    //
    // S5-6b §4.3.1 CE-loop dissolve: under the VM, `session.flush` is usually
    // EMPTY — VM-native mutations write the `EcsDom` immediately via `apply_*`,
    // settle CE inside the VM's own checkpoints (the bind-installed dispatcher +
    // `flush_ce_reactions`), and queue their observer records internally, so
    // they never enter `SessionCore::pending`. The flushed records are the
    // EXTERNAL (shell-buffered / layout-derived) case; each bracketed
    // `deliver_mutation_records` runs the record→CE enqueue (the single
    // `elidex_custom_elements` classification) + `MutationObserver` delivery
    // with the reactions of the records, and `drain_reactions` runs what those
    // callbacks left. CE
    // callbacks may record further mutations, so re-flush (unbound) → bracket
    // until stable, bounded.
    let mutation_records: Vec<elidex_script_session::MutationRecord> =
        result.session.flush(&mut result.dom);

    if !mutation_records.is_empty() {
        result.deliver_records_and_drain(&mutation_records);

        for round in 0..MAX_CE_STABILIZATION_ROUNDS {
            let follow_up: Vec<_> = result.session.flush(&mut result.dom);
            if follow_up.is_empty() {
                break;
            }
            result.deliver_records_and_drain(&follow_up);
            if round == MAX_CE_STABILIZATION_ROUNDS - 1 {
                eprintln!(
                    "[CE] stabilization loop hit max rounds ({MAX_CE_STABILIZATION_ROUNDS}); \
                     some mutations may be deferred to next frame"
                );
            }
        }
    }

    // Despawn drops the target component. Reclaim standalone keyframes once
    // the last running or filled animation referencing them is gone.
    result.prune_unused_keyframes();

    // WHATWG HTML "update the rendering" step 17 — the focus fixup. What it
    // resets, the events it fires and the single-element model's limits are
    // documented once on `elidex_dom_api::focus::focus_fixup_steps`; the spec
    // notes it "will usually fire blur events, and possibly change events",
    // while removal is the synchronous, eventless §2.1.4 reset instead.
    //
    // Ungated: it runs every rendering update, since VM-native mutations write
    // the `EcsDom` directly and leave the flush record stream empty; an idle
    // frame fires nothing (no holder, or a focusable one). Every pipeline
    // funnels through this function, so the parent document, in-process iframes
    // (`content::iframe::render::render_frames`) and OOP iframes
    // (`content::iframe::thread::iframe_thread_main`) each run their own fixup.
    //
    // Position: after this frame's observer delivery above, so a
    // `MutationObserver` callback for the frame's earlier mutations sees the
    // pre-fixup holder as `activeElement`; before style resolution, layout and
    // display-list build, so the listeners' writes and the cleared `FOCUS` bit
    // (`:focus`, caret) show this frame. Not spec order: ResizeObserver delivery
    // (step 16) runs after this, in `PipelineResult::deliver_layout_observations`;
    // moving the fixup after style/layout is obligation O1 on `#11-focusable-area-being-rendered`
    // (plan docs/plans/2026-11-focus-fixup-canonical-steps.md §8).
    // Listener JS running mid-render → `#11-fixup-author-js-render-phase`.
    crate::content::focus::focus_fixup(result);
    // A listener of the fixup can focus another control and disable it. The version of this
    // update includes that change, so the next update has to be asked for here.
    result.update_due |= elidex_dom_api::focus::focus_needs_fixup(&result.dom, result.document);
}

/// Re-resolve styles and re-layout, unless the published pass still holds
/// ([`Screen::current_at`]), settle the scroll offset and rebuild the display list. No script
/// runs.
///
/// A pass includes transition detection: saves old computed values for entities with
/// `AnimStyle`, re-resolves styles, compares old vs new values to detect
/// transitions, updates the target’s `ActiveAnimations`, and applies animated
/// values to `ComputedStyle` before layout.
pub(crate) fn paint(result: &mut PipelineResult) {
    let screen = Screen::from(&*result);
    let entry = elidex_layout::LayoutEntry::capture();
    let kept = screen.current_at(&result.dom, FrameDuties::Done, entry)
        || style_and_layout(result, &screen, entry) == LayoutRun::Kept;
    result.settle_scroll();
    result.rebuild_screen_list();
    #[cfg(not(test))]
    let _ = kept;
    #[cfg(test)]
    if kept && screen::check::enabled() {
        screen::check::rerun_frame(result);
    }
}

/// The style and layout of one frame, from the transition baseline to the published
/// pass.
fn style_and_layout(
    result: &mut PipelineResult,
    screen: &Screen,
    entry: elidex_layout::LayoutEntry,
) -> LayoutRun {
    // Phase 1: Save old computed values for entities with AnimStyle (transition detection).
    // Also snapshot entities without AnimStyle but with ComputedStyle, so that
    // entities gaining AnimStyle in this render cycle have a baseline for transitions.
    capture_before_change(&mut result.dom, result.document);
    let old_styles = take_before_change(&mut result.dom, result.document);

    // Phase 2: Re-resolve styles.
    //
    // DOM-as-truth CSSOM (S5-6 §4.2): re-collect the cascade-input stylesheets
    // from the live DOM's `<style>` / loaded `<link rel="stylesheet">` owners
    // every frame instead of reading a shell-side shadow copy. The VM's
    // `insertRule` / `deleteRule` write back to those owner sources
    // (`elidex-dom-api::cssom_sheet`), and this re-collection picks the changed
    // owners up (version-compared, re-parsing only what diverged) — the
    // replacement for the deleted boa CSSOM shadow-sync. The compat/registry
    // parser is dependency-injected (F3) so vendor-prefix normalisation +
    // `transition-*`/`animation-*` handler dispatch survive a script re-parse,
    // matching the build-time cascade's `parse_compat_stylesheet_with_registry`.
    let pass = screen.begin(
        &mut result.dom,
        &mut result.animation_engine,
        FrameDuties::Done,
        entry,
    );
    result.viewport_overflow = pass.overflow;

    // Phase 3: Detect transitions by comparing old vs new computed values.
    // Includes entities that newly gained AnimStyle (transition-* properties).
    detect_and_start_transitions(result, &old_styles);

    // Phase 3b: Start/cancel CSS animations based on animation-name changes.
    // CSS Animations L1 §4.1: when animation-name changes, old names are cancelled
    // and new names are started.
    sync_css_animations(result, &old_styles);

    // Phase 4: Apply animated values from active transitions/animations to ComputedStyle.
    apply_active_animations(result);

    pass.finish(&mut result.dom)
}

/// Run the browser from a URL string, opening a window.
///
/// Parses the URL, fetches the page and its resources, executes scripts,
/// renders the result, and runs the event loop.
///
/// Content processing runs on a dedicated thread.
///
/// This function blocks until the window is closed.
pub fn run_url(url_str: &str) -> Result<(), Box<dyn std::error::Error>> {
    let url = url::Url::parse(url_str)
        .map_err(|e| elidex_navigation::LoadError::InvalidUrl(format!("{url_str}: {e}")))?;

    let event_loop = EventLoop::<WakeEvent>::with_user_event().build()?;
    let proxy = event_loop.create_proxy();
    let profile = elidex_storage_core::ProfileRoot::resolve()?;
    let mut app = App::new_threaded_url(url, proxy, &profile);
    event_loop.run_app(&mut app)?;

    Ok(())
}

#[cfg(test)]
const TURN_TIMER_PAGE: &str = "<body>WAIT<script>onmessage=e=>{if(e.data<2)postMessage(e.data+1,'*');else setTimeout(()=>document.body.textContent='OK',0)};postMessage(0,'*')</script>";
