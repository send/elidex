//! Iframe loading: URL resolution, security checks, pipeline construction.

use std::rc::Rc;
use std::sync::Arc;

use elidex_navigation::{Embedding, NavigationController};
use elidex_net::broker::{try_spawn_network_process, NetworkHandle, NetworkProcessHandle};
use elidex_plugin::{SandboxingFlagSet, SecurityOrigin};
use elidex_script_session::HostDriver;

use super::referrer::{compute_referrer, iframe_referrer_policy};
use super::thread::iframe_thread_main;
use super::types::{
    BrowserToIframe, IframeEntry, IframeHandle, IframeLoadContext, IframeToBrowser,
    InProcessIframe, OutOfProcessIframe,
};
use crate::pipeline::error_document::{error_document, LoadFailure, NavigableFacts};

// ---------------------------------------------------------------------------
// The network of a frame
// ---------------------------------------------------------------------------

/// The network of a frame: what its load uses, and what each document that the load
/// can end in is built from.
pub(super) struct FrameNetwork {
    /// The handle that the load uses and that the document's own is a sibling of.
    pub(super) handle: Rc<NetworkHandle>,
    pub(super) cookie_jar: Option<Arc<elidex_net::CookieJar>>,
    pub(super) web_storage: Option<Arc<elidex_storage_core::WebStorageManager>>,
    /// The broker behind `handle`, if it is the frame's own. It goes with the document
    /// that is built (`PipelineResult::broker_keepalive`). Declared last, so that
    /// `handle` is dropped before it.
    pub(super) broker: Option<NetworkProcessHandle>,
}

impl FrameNetwork {
    /// The network that the attributes of the `<iframe>` ask for: that of the parent
    /// document, or one of its own for a `credentialless` frame.
    fn choose(iframe_data: &elidex_ecs::IframeData, ctx: &IframeLoadContext<'_>) -> Self {
        if iframe_data.credentialless {
            return Self::own(ctx.network_handle, || {
                try_spawn_network_process(elidex_net::NetClient::new_credentialless())
            });
        }
        Self {
            handle: Rc::clone(ctx.network_handle),
            cookie_jar: ctx.cookie_jar.clone(),
            web_storage: ctx.web_storage.clone(),
            broker: None,
        }
    }

    /// A network on a broker of its own, without a cookie jar or a web storage. If the
    /// broker could not be started, the handle is a disconnected one.
    pub(super) fn own(
        parent: &NetworkHandle,
        spawn: impl FnOnce() -> std::io::Result<NetworkProcessHandle>,
    ) -> Self {
        let (handle, broker) = parent
            .create_frame_network(spawn)
            .inspect_err(|error| eprintln!("no network process for a frame: {error}"))
            .ok()
            .flatten()
            .map_or_else(
                || (NetworkHandle::disconnected(), None),
                |(handle, broker)| (handle, Some(broker)),
            );
        Self {
            handle: Rc::new(handle),
            cookie_jar: None,
            web_storage: None,
            broker,
        }
    }
}

// ---------------------------------------------------------------------------
// Public loading entry point
// ---------------------------------------------------------------------------

pub(super) enum IframeSource<'a> {
    /// The `srcdoc` resource (HTML §4.8.5 *process the iframe attributes* step
    /// 1.3): the markup of a document whose URL is `about:srcdoc`.
    Srcdoc(&'a elidex_plugin::DomString),
    Blank(url::Url),
    Url(url::Url),
}

impl<'a> IframeSource<'a> {
    /// HTML §4.8.5 shared attribute processing and §2.4.1 matches about:blank.
    pub(super) fn from_attributes(
        data: &'a elidex_ecs::IframeData,
        creator_base_url: &url::Url,
    ) -> Self {
        if let Some(html) = data.srcdoc.as_ref() {
            return Self::Srcdoc(html);
        }
        let blank = elidex_ecs::about_blank_url();
        let url = data
            .src
            .as_ref()
            .filter(|s| !s.is_empty())
            .and_then(|s| creator_base_url.join(&s.to_scalar()).ok())
            .unwrap_or(blank);
        Self::from_url(url)
    }

    pub(super) fn from_url(url: url::Url) -> Self {
        if url.scheme() == "about" && url.host().is_none() && url.path() == "blank" {
            Self::Blank(url)
        } else {
            Self::Url(url)
        }
    }
}

/// Load an iframe document from a `src` URL or `srcdoc` content.
///
/// 1. Resolves the iframe's origin from its URL (or parent origin for srcdoc/about:blank)
/// 2. Checks CSP frame-ancestors and X-Frame-Options headers
/// 3. Creates a `PipelineResult` (DOM, JS runtime, styles, layout)
/// 4. Wraps it in an `InProcessIframe` (same-origin) or `OutOfProcessIframe` (cross-origin)
///
/// If the load fails, the response refuses framing, or the nesting limit is reached, the
/// entry holds an [`error_document`]. `None` if the answer to a request makes no document
/// ([`DocumentResponse::accept`](elidex_navigation::DocumentResponse::accept)).
///
/// `ctx.depth` is the nesting depth of this iframe (`parent_depth + 1`).
/// It is stored on the iframe's bridge so nested iframes can compute their own depth.
pub(super) fn load_iframe(
    source: IframeSource<'_>,
    iframe_data: &elidex_ecs::IframeData,
    ctx: &IframeLoadContext<'_>,
) -> Option<IframeEntry> {
    // Parse sandbox flags once, before the depth guard — every path (including
    // the guard's error document) reuses them without re-parsing.
    let sandbox_flags = parse_sandbox(iframe_data);
    // The iframe element's `referrerpolicy` attribute (canonical keyword), read
    // once and threaded into every referrer computation below.
    let referrer_policy = iframe_referrer_policy(iframe_data);
    // Chosen once, for the load and for every kind of document it can end in.
    let network = FrameNetwork::choose(iframe_data, ctx);

    // Guard against excessive iframe nesting (DoS prevention).
    if ctx.depth >= elidex_plugin::MAX_IFRAME_DEPTH {
        eprintln!("iframe nesting exceeds MAX_IFRAME_DEPTH ({})", ctx.depth);
        let host = match &source {
            IframeSource::Url(url) => url.host_str(),
            IframeSource::Blank(_) | IframeSource::Srcdoc(_) => None,
        };
        return Some(error_entry(
            LoadFailure::NestedTooDeep,
            host,
            iframe_data,
            sandbox_flags,
            referrer_policy,
            network,
            ctx,
        ));
    }

    let (content, document_url, about_base_url, srcdoc_referrer_source) = match source {
        IframeSource::Url(url) => {
            return load_iframe_from_url(
                &url,
                iframe_data,
                sandbox_flags,
                referrer_policy,
                network,
                ctx,
            )
        }
        IframeSource::Blank(url) => (
            std::borrow::Cow::Borrowed(""),
            Some(url),
            Some(ctx.creator_base_url.clone()),
            None,
        ),
        // HTML §4.8.5 *process the iframe attributes* step 1.3. The iframe
        // document loader accepts scalar HTML. Keep the exact srcdoc in the
        // attribute and the navigation comparison cache.
        IframeSource::Srcdoc(html) => (
            html.to_scalar(),
            Some(elidex_ecs::about_srcdoc_url()),
            Some(ctx.creator_base_url.clone()),
            ctx.parent_referrer_source.clone(),
        ),
    };
    let mut state = pre_eval_state(
        parent_inherited_origin(iframe_data, sandbox_flags, ctx),
        sandbox_flags,
        iframe_data.credentialless,
        referrer_policy,
        ctx,
    );
    state.about_base_url = about_base_url;
    state.srcdoc_referrer_source = srcdoc_referrer_source;
    let pipeline = build_iframe_pipeline(&content, document_url, network, ctx, state);

    Some(make_in_process_entry(pipeline))
}

/// Load an iframe from a URL, handling security checks and origin-based dispatch.
#[allow(clippy::too_many_lines)] // Cohesive load → framing-check → origin-dispatch routine.
fn load_iframe_from_url(
    resolved: &url::Url,
    iframe_data: &elidex_ecs::IframeData,
    sandbox_flags: SandboxingFlagSet,
    referrer_policy: &str,
    network: FrameNetwork,
    ctx: &IframeLoadContext<'_>,
) -> Option<IframeEntry> {
    let accepted = elidex_navigation::receive_document(resolved, None, &network.handle)
        .and_then(|response| response.accept(framed_embedding(ctx.parent_origin, sandbox_flags)))
        .transpose()?;
    Some(match accepted {
        Ok(accepted) => {
            let loaded =
                elidex_navigation::publish_document(accepted, &network.handle, sandbox_flags);
            let doc_origin = SecurityOrigin::from_url(&loaded.url);
            let origin = apply_sandbox_origin(
                doc_origin.clone(),
                sandbox_flags,
                iframe_data.credentialless,
            );

            if ctx.parent_origin != &origin {
                // OOP routing ⟺ the *document* origin differs from the parent's
                // (cross-origin OR sandboxed/credentialless-opaque), so the frame
                // needs its own process. But the referrer's cross-origin-ness is
                // the REQUEST relationship, not this routing decision: it keys on
                // `parent_origin` vs `doc_origin` (the ACTUAL loaded-URL origin,
                // BEFORE sandbox opaque-ification), so a same-origin request that
                // is merely sandboxed-to-opaque still shares the full parent URL
                // (W3C Referrer Policy §8.3). The whole policy — no-referrer-source
                // precondition (opaque origin / local scheme), TLS downgrade,
                // per-policy URL/origin/none selection — is the ONE
                // `compute_referrer` pipeline applied to every path under the
                // iframe element's `referrerpolicy` attribute; only the OTHER
                // per-request ReferrerPolicy sources (meta referrer, rel=noreferrer,
                // Referrer-Policy header, no-attr parent-policy inheritance) remain
                // deferred → slot #11-referrer-policy (a new carve; ledger
                // registration is a landing deliverable).
                let mut state = pre_eval_state(
                    origin,
                    sandbox_flags,
                    iframe_data.credentialless,
                    referrer_policy,
                    ctx,
                );
                state.referrer = compute_referrer(
                    referrer_policy,
                    ctx.parent_referrer_source.as_ref(),
                    ctx.parent_origin,
                    &doc_origin,
                )
                // Parse the referrer to `url::Url` at the construction source so
                // `PreEvalFrameState.referrer` is already typed for the pre-eval
                // seam (`set_navigation_referrer`). `compute_referrer` emits a
                // serialized absolute URL (stripped source URL or origin-as-URL),
                // so this parse never fails in practice.
                .and_then(|s| url::Url::parse(&s).ok());
                // `network` served the load and ends here. The thread's document has
                // a disconnected handle (`#11-oop-iframe-has-no-network-handle`).
                return Some(make_out_of_process_entry(
                    loaded,
                    state,
                    ctx.device_facts,
                    ctx.transition_generation.clone(),
                    ctx.activation,
                    ctx.parent_origin.clone(),
                    network.web_storage,
                ));
            }

            // iframe initial build: the sub-browsing-context box is not yet known
            // (the parent lays out the <iframe> element + delivers it via
            // SetViewport later), so build at DEFAULT *size*. NOTE C1's
            // `prepare_script_runtime` now also seeds the JS bridge from this
            // viewport before initial scripts run (the same cascade/bridge
            // unification F1 applies to top-level), so iframe initial-script
            // `innerWidth` observes DEFAULT — where pre-C1 the bridge
            // stayed at its 800x600 default while the cascade used DEFAULT. The
            // size is a placeholder for the real iframe box; the correct box-at-build
            // is deferred → slot #11-iframe-build-viewport.
            let mut pipeline = crate::pipeline::build_pipeline_from_loaded_for_activation(
                loaded,
                network.handle,
                ctx.font_db.clone(),
                network.cookie_jar,
                network.web_storage,
                elidex_plugin::Size::new(
                    crate::DEFAULT_VIEWPORT_WIDTH,
                    crate::DEFAULT_VIEWPORT_HEIGHT,
                ),
                // Device facts, unlike the size, ARE known at build: dppx/color-scheme
                // are window/display facts the sub-frame shares with its parent (C3), so
                // seed the parent's real facts (`IframeLoadContext::device_facts`) — the
                // iframe's `devicePixelRatio`/`matchMedia` are correct from birth instead
                // of stuck at 1×/Light on a HiDPI/dark display.
                ctx.device_facts,
                ctx.activation,
                // Security installs precede the initial scripts released after registration (see `PreEvalFrameState`).
                Some(pre_eval_state(
                    origin,
                    sandbox_flags,
                    iframe_data.credentialless,
                    referrer_policy,
                    ctx,
                )),
                // Iframe load is not a top-level history traversal → no
                // `history.state` seed (iframe traversal is D7, non-goal).
                None,
            );
            pipeline.broker_keepalive = network.broker;
            make_in_process_entry(pipeline)
        }
        Err(e) => {
            eprintln!("iframe load error: {e}");
            error_entry(
                LoadFailure::from(&e),
                resolved.host_str(),
                iframe_data,
                sandbox_flags,
                referrer_policy,
                network,
                ctx,
            )
        }
    })
}

// ---------------------------------------------------------------------------
// Entry constructors
// ---------------------------------------------------------------------------

/// Create a same-origin `IframeEntry` from a pipeline.
///
/// The security state (sandbox flags / origin / depth) is NOT installed here:
/// it rides the pipeline build as [`crate::PreEvalFrameState`] so it is on the
/// bridge **before** the initial scripts run (S5-4b ordering invariant) — by
/// the time this constructor wraps the pipeline, the installs already happened.
pub(super) fn make_in_process_entry(pipeline: crate::PipelineResult) -> IframeEntry {
    IframeEntry {
        handle: IframeHandle::InProcess(Box::new(InProcessIframe {
            pipeline,
            nav_controller: NavigationController::new(),
            scroll_state: elidex_ecs::ScrollState::default(),
            // Registration runs initial scripts and builds the first display list
            // without passing through `crate::re_render`, so the
            // child's first rendering update (step-17 focus fixup included) is
            // still owed: a load-time `b.focus(); b.disabled = true;` must be
            // reset on the next frame, not whenever a later writer sets the flag.
            needs_render: true,
            cached_display_list: None,
        })),
        // Stamped from the loaded `IframeData` at `register_iframe_entry` (the
        // single registry chokepoint); `None` until then.
        navigable: None,
        loaded_src: None,
        loaded_srcdoc: None,
    }
}

/// Create a cross-origin `IframeEntry` that runs in a separate thread.
///
/// Receives the already-fetched `LoadedDocument` from the parent thread,
/// avoiding a redundant HTTP request. The `PipelineResult` is constructed
/// on the iframe thread because it contains `!Send` types (`Rc`, boa `Context`).
///
/// `state` (already sandbox/credentialless-adjusted by the caller) rides the
/// pipeline build as [`crate::PreEvalFrameState`] — the same pre-eval chokepoint as
/// the in-process paths, so the initial scripts run inside the build already
/// observe the origin / sandbox flags / depth (S5-4b ordering invariant). No
/// post-build install sequence exists on this path anymore.
///
/// `parent_origin` is the origin of the parent's document. The thread keeps it
/// for the framing check of each later navigation.
///
/// `pub(in crate::content)` for the OOP-path ordering tests
/// (`content_iframe_security_tests`), which drive this entry directly with a
/// synthesized `LoadedDocument` — the production route requires a real
/// cross-origin network load.
pub(in crate::content) fn make_out_of_process_entry(
    loaded: elidex_navigation::LoadedDocument,
    state: crate::PreEvalFrameState,
    device_facts: crate::ipc::DeviceFacts,
    transition_generation: std::sync::Arc<std::sync::atomic::AtomicU64>,
    activation: crate::DocumentActivation,
    parent_origin: SecurityOrigin,
    web_storage: Option<Arc<elidex_storage_core::WebStorageManager>>,
) -> IframeEntry {
    let (parent_chan, iframe_chan) = crate::ipc::channel_pair::<BrowserToIframe, IframeToBrowser>();

    let thread = elidex_plugin::spawn_script_thread(move || {
        let (visible, routes) = loop {
            match iframe_chan.recv_timeout(std::time::Duration::from_secs(60)) {
                Ok(BrowserToIframe::Activate { visible, routes }) => break (visible, routes),
                Err(crossbeam_channel::RecvTimeoutError::Timeout) => {}
                _ => return,
            }
        };
        let activation = crate::DocumentActivation {
            defer_until_registered: true,
            visible,
            ..activation
        };
        // Build pipeline on this thread (PipelineResult is !Send).
        // Use the already-fetched LoadedDocument — no redundant HTTP request.
        let network_handle = std::rc::Rc::new(elidex_net::broker::NetworkHandle::disconnected());
        let font_db = std::sync::Arc::clone(elidex_text::FontDatabase::system());
        // OOP iframe initial build at DEFAULT *size* — box delivered later via
        // SetViewport (slot #11-iframe-build-viewport, same as the in-process path). As
        // there, C1 now seeds the bridge from this DEFAULT size before initial scripts
        // (was the boa 800x600 bridge default pre-C1); a placeholder pending the real box.
        let mut oop_pipeline = crate::pipeline::build_pipeline_from_loaded_for_activation(
            loaded,
            network_handle,
            font_db,
            None,
            web_storage.clone(),
            elidex_plugin::Size::new(
                crate::DEFAULT_VIEWPORT_WIDTH,
                crate::DEFAULT_VIEWPORT_HEIGHT,
            ),
            // Device facts inherited from the parent (C3) — `DeviceFacts` is `Copy + Send`,
            // captured into this thread. dppx/color-scheme are window/display facts shared
            // across origins on the same display, so a cross-origin OOP frame inherits them
            // too (they carry no origin-private information — already exposed via matchMedia).
            device_facts,
            activation,
            // Security installs precede the initial scripts run inside this
            // build (see `PreEvalFrameState`) — the same chokepoint as the
            // in-process paths. `PreEvalFrameState` is `Send`, captured into this
            // thread.
            Some(state),
            // OOP iframe load is not a top-level history traversal → no
            // `history.state` seed (iframe traversal is D7, non-goal).
            None,
        );

        oop_pipeline.transition_generation = transition_generation;
        oop_pipeline.runtime.install_window_routes(routes.clone());
        oop_pipeline.run_initial_scripts();
        let _ = iframe_chan.send(IframeToBrowser::DocumentLoaded(oop_pipeline.generation));
        iframe_thread_main(
            oop_pipeline,
            &iframe_chan,
            activation.visible,
            &routes,
            &parent_origin,
            |url, viewport, grant, target| {
                crate::document_activation::build_pipeline_from_url_for_activation(
                    url,
                    viewport,
                    grant,
                    target,
                    web_storage.clone(),
                )
            },
        );
    });

    IframeEntry {
        handle: IframeHandle::OutOfProcess(OutOfProcessIframe {
            generation: activation.generation,
            needs_animation_frame: true,
            channel: parent_chan,
            display_list: elidex_render::DisplayList::default(),
            thread: Some(thread),
        }),
        // Stamped from the loaded `IframeData` at `register_iframe_entry` (the
        // single registry chokepoint); `None` until then.
        navigable: None,
        loaded_src: None,
        loaded_srcdoc: None,
    }
}

/// Create an `InProcess` entry that holds an [`error_document`].
///
/// The caller passes the already-parsed `sandbox_flags`, the host of the URL the
/// frame was to load, and the frame's `network`.
fn error_entry(
    failure: LoadFailure,
    host: Option<&str>,
    iframe_data: &elidex_ecs::IframeData,
    sandbox_flags: SandboxingFlagSet,
    referrer_policy: &str,
    network: FrameNetwork,
    ctx: &IframeLoadContext<'_>,
) -> IframeEntry {
    let mut pipeline = error_document(
        NavigableFacts {
            sandbox_flags,
            credentialless: iframe_data.credentialless,
            iframe_depth: ctx.depth,
            referrer: same_origin_referrer(referrer_policy, ctx),
            top_level_creation_url: Some(ctx.top_level_creation_url.clone()),
        },
        failure,
        host,
        ctx.font_db.clone(),
        network.handle,
        ctx.registry.clone(),
        network.cookie_jar,
        // iframe build at DEFAULT *size* — box not yet known (slot #11-iframe-build-viewport).
        elidex_plugin::Size::new(
            crate::DEFAULT_VIEWPORT_WIDTH,
            crate::DEFAULT_VIEWPORT_HEIGHT,
        ),
        ctx.device_facts,
        ctx.activation,
    );
    pipeline.broker_keepalive = network.broker;
    make_in_process_entry(pipeline)
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

/// Parse the sandboxing flag set from `IframeData` (WHATWG HTML §4.8.5
/// post-connection steps step 2). An absent `sandbox` attribute yields
/// `SandboxingFlagSet::unsandboxed()` (removal empties the set).
fn parse_sandbox(iframe_data: &elidex_ecs::IframeData) -> SandboxingFlagSet {
    iframe_data
        .sandbox
        .as_ref()
        .map_or(SandboxingFlagSet::unsandboxed(), |v| {
            elidex_plugin::parse_sandboxing_directive(&v.to_scalar())
        })
}

/// Bundle the security state an iframe build (in-process or OOP-thread)
/// installs **before** its initial scripts run (see [`crate::PreEvalFrameState`]).
///
/// The referrer rides the same pre-eval chokepoint as origin/flags/depth so the
/// initial scripts read a populated `document.referrer`. This is the same-origin
/// path (srcdoc / about:blank / same-origin URL in-process build), so it is the
/// [`same_origin_referrer`]; the cross-origin call site (OOP branch) replaces it
/// with one computed for the real request origin.
fn pre_eval_state(
    origin: SecurityOrigin,
    sandbox_flags: SandboxingFlagSet,
    credentialless: bool,
    referrer_policy: &str,
    ctx: &IframeLoadContext<'_>,
) -> crate::PreEvalFrameState {
    crate::PreEvalFrameState {
        origin,
        sandbox_flags,
        iframe_depth: ctx.depth,
        credentialless,
        referrer: same_origin_referrer(referrer_policy, ctx),
        about_base_url: None,
        top_level_creation_url: Some(ctx.top_level_creation_url.clone()),
        srcdoc_referrer_source: None,
    }
}

/// The referrer of a frame whose request origin is the parent's origin, from the
/// single [`compute_referrer`] pipeline under the iframe element's
/// `referrer_policy` (canonical keyword from [`iframe_referrer_policy`]).
fn same_origin_referrer(referrer_policy: &str, ctx: &IframeLoadContext<'_>) -> Option<url::Url> {
    compute_referrer(
        referrer_policy,
        ctx.parent_referrer_source.as_ref(),
        ctx.parent_origin,
        ctx.parent_origin,
    )
    .and_then(|s| url::Url::parse(&s).ok())
}

/// Parent-inherited origin with sandbox / credentialless opaqueness applied.
///
/// For the `srcdoc` and `about:blank` documents only. A frame with no `src`, or
/// one that does not parse, has an `about:blank` document (WHATWG HTML §4.8.5).
fn parent_inherited_origin(
    iframe_data: &elidex_ecs::IframeData,
    sandbox_flags: SandboxingFlagSet,
    ctx: &IframeLoadContext<'_>,
) -> SecurityOrigin {
    apply_sandbox_origin(
        ctx.parent_origin.clone(),
        sandbox_flags,
        iframe_data.credentialless,
    )
}

/// Build an iframe pipeline from HTML content, on the frame's `network`.
fn build_iframe_pipeline(
    html: &str,
    url: Option<url::Url>,
    network: FrameNetwork,
    ctx: &IframeLoadContext<'_>,
    state: crate::PreEvalFrameState,
) -> crate::PipelineResult {
    let mut pipeline = crate::build_pipeline_interactive_shared(
        html,
        url,
        ctx.font_db.clone(),
        network.handle,
        ctx.registry.clone(),
        network.cookie_jar,
        network.web_storage,
        // iframe build at DEFAULT *size* — box not yet known (slot #11-iframe-build-viewport).
        elidex_plugin::Size::new(
            crate::DEFAULT_VIEWPORT_WIDTH,
            crate::DEFAULT_VIEWPORT_HEIGHT,
        ),
        // Device facts ARE known: window/display facts inherited from the parent (C3),
        // not box facts — so seed the real dppx/color-scheme, not a 1×/Light placeholder.
        ctx.device_facts,
        ctx.activation,
        Some(state),
    );
    pipeline.broker_keepalive = network.broker;
    pipeline
}

// ---------------------------------------------------------------------------
// Security helpers
// ---------------------------------------------------------------------------

/// What the framing check of a navigation in a frame reads besides the headers.
struct FramedNavigation<'a> {
    /// The origin of the parent's document.
    parent_origin: &'a SecurityOrigin,
    sandbox_flags: SandboxingFlagSet,
    /// The URL of the response, after redirects.
    final_url: &'a url::Url,
}

/// The [`Embedding`] of a document in a frame, for the initial load and for each
/// later navigation.
fn framed_embedding(
    parent_origin: &SecurityOrigin,
    sandbox_flags: SandboxingFlagSet,
) -> Embedding<'_> {
    Embedding::Framed(Box::new(move |headers, final_url| {
        check_framing_allowed(
            headers,
            &FramedNavigation {
                parent_origin,
                sandbox_flags,
                final_url,
            },
        )
    }))
}

/// Check framing permission from response headers.
///
/// Each line of `Content-Security-Policy`, and each comma-separated part of a
/// line, is a policy of its own (CSP3 §2.2.2), and every policy with
/// `frame-ancestors` must allow the origin that is checked. If no policy has the
/// directive, `X-Frame-Options` decides (HTML §7.7).
///
/// The two rules take the document's own origin differently. `'self'` is the
/// origin of the final URL (CSP3 §2.2.2 step 4). `SAMEORIGIN` means the origin
/// the document will have (HTML §7.3.2.1 *determine the origin*), which is opaque
/// if the sandbox does not allow the same origin.
fn check_framing_allowed(headers: &[(String, String)], navigation: &FramedNavigation<'_>) -> bool {
    let parent_origin = navigation.parent_origin;
    let self_origin = SecurityOrigin::from_url(navigation.final_url);
    let destination_origin =
        apply_sandbox_origin(self_origin.clone(), navigation.sandbox_flags, false);
    let mut has_frame_ancestors = false;
    let policies = headers
        .iter()
        .filter(|(name, _)| name.eq_ignore_ascii_case("content-security-policy"))
        .flat_map(|(_, line)| line.split(','))
        .filter_map(elidex_plugin::parse_frame_ancestors);
    for policy in policies {
        has_frame_ancestors = true;
        if !elidex_plugin::is_framing_allowed(&policy, parent_origin, &self_origin) {
            return false;
        }
    }
    if has_frame_ancestors {
        return true;
    }
    // HTML §7.7 step 3: get, decode, and split over all lines.
    let Some(combined) = elidex_net::cors::get_header(headers, "x-frame-options") else {
        return true;
    };
    let values: Vec<&str> = elidex_api_fetch::split_header_value(&combined).collect();
    elidex_plugin::check_x_frame_options(&values, parent_origin, &destination_origin)
}

/// Apply sandbox and credentialless origin overrides.
///
/// If sandbox is present without `allow-same-origin`, or if the iframe is
/// `credentialless`, returns an opaque origin. Otherwise returns the input origin.
///
/// Private to `content/iframe`: the post-redirect origin derivation
/// ([`crate::PreEvalFrameInputs::into_pre_eval_state`], co-located below)
/// reuses this single policy for the URL-loading rebuild, so the policy never
/// leaves this module.
fn apply_sandbox_origin(
    origin: SecurityOrigin,
    sandbox_flags: SandboxingFlagSet,
    credentialless: bool,
) -> SecurityOrigin {
    if !elidex_plugin::sandbox::same_origin_allowed(sandbox_flags) {
        return SecurityOrigin::opaque();
    }
    if credentialless {
        return SecurityOrigin::opaque();
    }
    origin
}

// The framing check and the post-redirect origin derivation are co-located with
// the [`apply_sandbox_origin`] policy they apply (rather than in `pipeline.rs` with
// the [`crate::PreEvalFrameState`] bundle) so the policy stays private to this
// module — the URL-loading builder (`build_url_with_handle`) invokes them by
// method dispatch instead of reaching up into the origin policy.
impl crate::PreEvalFrameInputs {
    /// The [`Embedding`] of the document this frame navigates to.
    pub(crate) fn embedding(&self) -> Embedding<'_> {
        framed_embedding(&self.parent_origin, self.sandbox_flags)
    }

    /// Derive the [`crate::PreEvalFrameState`] from the **post-redirect** loaded URL.
    ///
    /// The origin is `apply_sandbox_origin(from_url(loaded_url), flags,
    /// credentialless)` — the exact derivation the initial OOP load performs on
    /// `loaded.url` (above), so `Navigate` attributes the navigated document to
    /// the URL it actually resolved to (post-redirect), and a credentialless
    /// frame keeps its opaque origin.
    #[must_use]
    pub(crate) fn into_pre_eval_state(self, loaded_url: &url::Url) -> crate::PreEvalFrameState {
        crate::PreEvalFrameState {
            origin: apply_sandbox_origin(
                SecurityOrigin::from_url(loaded_url),
                self.sandbox_flags,
                self.credentialless,
            ),
            sandbox_flags: self.sandbox_flags,
            iframe_depth: self.iframe_depth,
            credentialless: self.credentialless,
            referrer: self.referrer,
            about_base_url: None,
            top_level_creation_url: self.top_level_creation_url,
            srcdoc_referrer_source: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use elidex_plugin::parse_sandboxing_directive;

    fn is_opaque(origin: &SecurityOrigin) -> bool {
        matches!(origin, SecurityOrigin::Opaque(_))
    }

    fn tuple() -> SecurityOrigin {
        SecurityOrigin::from_url(&url::Url::parse("https://example.com/").unwrap())
    }

    /// C10e: the origin goes opaque iff `allow-same-origin` is absent from a
    /// present `sandbox` attribute, or the frame is credentialless; an absent
    /// attribute keeps the input origin.
    #[test]
    fn apply_sandbox_origin_is_opaque_iff_sandboxed_without_same_origin_or_credentialless() {
        let unsandboxed = SandboxingFlagSet::unsandboxed();
        assert_eq!(
            apply_sandbox_origin(tuple(), unsandboxed, false),
            tuple(),
            "absent attribute keeps the input origin"
        );
        assert!(is_opaque(&apply_sandbox_origin(tuple(), unsandboxed, true)));
        for (directive, opaque) in [
            ("", true),
            ("allow-scripts", true),
            ("allow-same-origin", false),
            ("ALLOW-SAME-ORIGIN allow-scripts", false),
        ] {
            let origin =
                apply_sandbox_origin(tuple(), parse_sandboxing_directive(directive), false);
            assert_eq!(is_opaque(&origin), opaque, "sandbox = {directive:?}");
            let cred = apply_sandbox_origin(tuple(), parse_sandboxing_directive(directive), true);
            assert!(is_opaque(&cred), "credentialless, sandbox = {directive:?}");
        }
    }

    /// Response headers from `(name, value)` lines, keeping the line order.
    fn headers(lines: &[(&str, &str)]) -> Vec<(String, String)> {
        lines
            .iter()
            .map(|(name, value)| ((*name).to_string(), (*value).to_string()))
            .collect()
    }

    /// (header lines, document URL, allowed).
    type Row<'a> = (&'a [(&'a str, &'a str)], &'a url::Url, bool);

    /// The header rules of HTML §7.7 and CSP3 §2.2.2 and §6.7.2.7.
    #[test]
    fn check_framing_allowed_header_rules() {
        const XFO: &str = "x-frame-options";
        const CSP: &str = "content-security-policy";
        let same = url::Url::parse("https://example.com/").unwrap();
        let cross = url::Url::parse("https://other.example/").unwrap();
        // The parent is `tuple()`, the origin of `same`.
        let rows: &[Row<'_>] = &[
            (&[(XFO, "SAMEORIGIN"), (XFO, "foo")], &same, false),
            (&[(XFO, "SAMEORIGIN, foo")], &same, false),
            (&[(XFO, "SAMEORIGIN"), (XFO, "SAMEORIGIN")], &same, true),
            (&[(XFO, "foo, bar")], &same, true),
            (&[(XFO, "ALLOWALL")], &same, true),
            (&[(XFO, "ALLOWALL, foo")], &same, false),
            // An empty value counts as a value.
            (&[(XFO, "SAMEORIGIN,")], &same, false),
            (&[(XFO, "ALLOWALL,")], &same, false),
            (&[(XFO, "\"a, DENY\"")], &same, true),
            (&[(XFO, "\"a, DENY, b\"")], &same, true),
            (&[(XFO, "\"DENY, x\""), (XFO, "DENY")], &same, false),
            (
                &[(CSP, "default-src 'self', frame-ancestors 'none'")],
                &same,
                false,
            ),
            (
                &[(CSP, "frame-ancestors *"), (CSP, "frame-ancestors 'none'")],
                &same,
                false,
            ),
            (&[(CSP, "frame-ancestors")], &same, false),
            (&[(CSP, "default-src 'self'"), (XFO, "DENY")], &same, false),
            (&[(XFO, "SAMEORIGIN")], &cross, false),
            (&[(XFO, "SAMEORIGIN"), (XFO, "SAMEORIGIN")], &cross, false),
        ];
        for (lines, final_url, allowed) in rows {
            let navigation = FramedNavigation {
                parent_origin: &tuple(),
                sandbox_flags: SandboxingFlagSet::unsandboxed(),
                final_url,
            };
            assert_eq!(
                check_framing_allowed(&headers(lines), &navigation),
                *allowed,
                "{lines:?}, document at {final_url}"
            );
        }
    }
}
