//! Iframe lifecycle: mutation detection, lazy loading, unloading, DOM scanning.

use elidex_ecs::Entity;
use elidex_layout::LayoutEntry;
use elidex_script_session::HostDriver;

use super::load::{load_iframe, IframeSource};
use super::types::{
    BrowserToIframe, FrameAnswer, IframeEntry, IframeHandle, IframeLoadContext, OutOfProcessIframe,
};
use super::IframeRegistry;
use crate::ipc::UnloadPurpose;

/// Reconcile the iframe registry against the live document tree (§4.3.8).
///
/// Replaces the record-driven `detect_iframe_mutations`, which STARVES under the
/// VM flip: VM-native DOM mutations write the `EcsDom` immediately and never enter
/// `SessionCore::pending`, so `crate::re_render`'s flush produces an empty record
/// stream and the record-fed add/remove/re-nav detection never fires. Instead the
/// shell's version-delta (`PipelineResult::listed_version`) gates ONE full
/// document walk that diffs the connected `<iframe>` set against the registry,
/// idempotently reproducing all three behaviors of the old record scan:
///
/// - **ADD**: a connected `<iframe>` not yet registered → `try_load` (respecting
///   `loading="lazy"` — a lazy iframe defers to the pending queue rather than
///   force-loading, same as `scan_initial_iframes`).
/// - **REMOVE**: a registered (or lazy-pending) entity no longer reachable from
///   the document root (detached / removed) → destroy + drop from the lazy queue.
/// - **CHANGE**: a registered iframe whose live `IframeData` `src` OR `srcdoc`
///   differs from what it was loaded with → re-navigate (HTML "process the iframe
///   attributes"; both `src` and `srcdoc` trigger, `srcdoc` taking precedence in
///   `load_iframe`).
///
/// Returns `true` iff a load/unload/re-nav happened. Only runs when the caller has
/// already observed a document-tree change this turn, so a full walk is acceptable.
/// `connected_iframes` walks
/// from the document root, so it yields exactly the CONNECTED iframe entities —
/// connectedness (the old `is_connected` gate) is structural here: a detached
/// iframe simply is not in the set, so it neither loads (ADD) nor survives
/// (REMOVE), matching HTML §4.8.5 "content navigable on connection".
pub(in crate::content) fn rescan_iframes_by_diff(state: &mut crate::content::ContentState) -> bool {
    // 1. Walk the document for the current CONNECTED <iframe> entity set.
    let current = connected_iframes(&state.pipeline);
    let mut changed = false;

    // 2. REMOVE: registered entities no longer in the connected set (detached or
    //    removed → the walk can't reach them). Destroy + drop any lazy-pending.
    let gone: Vec<_> = state
        .iframes
        .iter()
        .filter(|(entity, entry)| !entry.is_current(&state.pipeline.dom, **entity))
        .map(|(entity, entry)| (*entity, entry.navigable.clone()))
        .collect();
    for (entity, navigable) in gone {
        if state.iframes.get(entity).map(|entry| &entry.navigable) != Some(&navigable) {
            continue;
        }
        retire_iframe_connection(state, entity);
        changed = true;
    }
    // 3. For each current iframe: ADD (new) or CHANGE (src/srcdoc differs).
    for &entity in &current {
        let current_data = state
            .pipeline
            .dom
            .world()
            .get::<&elidex_ecs::IframeData>(entity)
            .ok()
            .map(|d| (*d).clone());
        let Some(current_data) = current_data else {
            continue;
        };
        match state.iframes.get(entity) {
            None => {
                try_load_iframe_entity(state, entity, FrameLoad::Attributes);
                changed = true;
            }
            Some(entry) => {
                if state
                    .iframes
                    .lazy_pending_iter()
                    .any(|pending| *pending == entity)
                {
                    if current_data.loading == elidex_ecs::LoadingAttribute::Lazy {
                        continue;
                    }
                    try_load_iframe_entity(state, entity, FrameLoad::Resume);
                    changed = true;
                    continue;
                }
                // Registered → re-navigate iff live src OR srcdoc drifted from
                // what it loaded with (HTML "process the iframe attributes";
                // matches the old `name == "src" || "srcdoc"` Attribute arm).
                if entry.loaded_src != current_data.src
                    || entry.loaded_srcdoc != current_data.srcdoc
                {
                    // `IframeData` is already re-derived from the new src/srcdoc
                    // by the `set_attribute` / flush reconcile seam, so `try_load`
                    // reads it fresh (srcdoc-over-src precedence in `load_iframe`).
                    // Attribute processing honors lazy loading.
                    try_load_iframe_entity(state, entity, FrameLoad::Attributes);
                    changed = true;
                }
            }
        }
    }
    changed
}

/// End the navigable of an `<iframe>` that was removed (HTML §7.3.1.6 *destroy a child
/// navigable*). Its document gets no event: HTML §4.8.5 "destroyed, not unloaded".
fn retire_iframe_connection(state: &mut crate::content::ContentState, entity: Entity) {
    state.iframes.remove_lazy_pending(entity);
    if let Some(entry) = state.iframes.remove(entity) {
        destroy_iframe_handle(entry.handle);
        release_frame_focus(state, entity);
    }
}

/// The document at `entity` is gone, so it has the focus no more.
fn release_frame_focus(state: &mut crate::content::ContentState, entity: Entity) {
    if state.focused_iframe == Some(entity) {
        state.focused_iframe = None;
    }
}

/// What the documents of the frames answered to `beforeunload`. The frame threads whose
/// document wants a prompt stand still until this is dropped. While it lives, this thread
/// must run no script and must not wait for a frame thread.
#[must_use]
#[derive(Default)]
pub(in crate::content) struct FramesAsked {
    /// Whether the document of a frame wants a prompt.
    pub(in crate::content) wants_prompt: bool,
    /// The ends that hold the threads.
    _held: Vec<crossbeam_channel::Sender<std::convert::Infallible>>,
}

/// Ask the documents of the frames in the document of `parent` whether they can be
/// unloaded (HTML §7.4.2.4 *checking if unloading is canceled*, steps 7 and 8), in tree
/// order. Every one of them is asked. Returns when every one has answered.
pub(in crate::content) fn ask_documents_to_unload(
    iframes: &mut IframeRegistry,
    parent: &crate::PipelineResult,
) -> FramesAsked {
    ask_frames_to_unload(iframes, &parent.dom, &connected_iframes(parent))
}

/// `beforeunload` at the documents of those of `frames` that are registered and still
/// connected. A frame thread answers on a channel of its own, so the parent handles no
/// other message while it waits. A thread that ends without an answer wants no prompt.
fn ask_frames_to_unload(
    iframes: &mut IframeRegistry,
    dom: &elidex_ecs::EcsDom,
    frames: &[Entity],
) -> FramesAsked {
    let mut answers = Vec::new();
    for &entity in frames {
        let Some(entry) = iframes.current_mut(dom, entity) else {
            continue;
        };
        if let IframeHandle::OutOfProcess(oop) = &entry.handle {
            let (answer, answered) = crossbeam_channel::bounded(1);
            if oop
                .channel
                .send(BrowserToIframe::BeforeUnload(answer))
                .is_ok()
            {
                answers.push(answered);
            }
        }
    }
    let mut wants_prompt = false;
    for &entity in frames {
        if let Some(IframeEntry {
            handle: IframeHandle::InProcess(ip),
            ..
        }) = iframes.current_mut(dom, entity)
        {
            wants_prompt |= ip.pipeline.fire_beforeunload();
        }
    }
    let mut held = Vec::new();
    for answered in answers {
        if let Ok(FrameAnswer::WantsPrompt(end)) = answered.recv() {
            wants_prompt = true;
            held.push(end);
        }
    }
    FramesAsked {
        wants_prompt,
        _held: held,
    }
}

/// Unload the documents of the frames in the document of `parent` (HTML §7.5.9 *unload a
/// document and its descendants*, steps 4 and 5), in tree order, and empty the registry.
/// Returns when every one is destroyed. A frame whose element was removed is destroyed
/// without an event.
pub(in crate::content) fn unload_frames(
    iframes: &mut IframeRegistry,
    parent: &crate::PipelineResult,
) {
    let mut entries = iframes.take_all();
    let connected: Vec<_> = connected_iframes(parent)
        .into_iter()
        .filter_map(|entity| {
            let current = entries.get(&entity)?.0.is_current(&parent.dom, entity);
            current
                .then(|| entries.remove(&entity))
                .flatten()
                .map(|(entry, _)| entry)
        })
        .collect();
    for (entry, _) in entries.into_values() {
        destroy_iframe_handle(entry.handle);
    }
    unload_entries(connected);
}

/// `unload` at the documents of `entries`, which end with it.
fn unload_entries(entries: Vec<IframeEntry>) {
    for entry in &entries {
        if let IframeHandle::OutOfProcess(oop) = &entry.handle {
            let _ = oop.channel.send(BrowserToIframe::Unload);
        }
    }
    let mut threads = Vec::new();
    for entry in entries {
        match entry.handle {
            IframeHandle::InProcess(mut ip) => {
                // What a frame's document queues for others has no reader.
                let _ = ip.pipeline.unload();
            }
            IframeHandle::OutOfProcess(oop) => threads.push(oop),
        }
    }
    for oop in threads {
        join_frame_thread(oop);
    }
}

/// Wait for the end of a frame thread that was told to end.
fn join_frame_thread(mut oop: OutOfProcessIframe) {
    if let Some(thread) = oop.thread.take() {
        if let Err(e) = thread.join() {
            eprintln!("iframe thread panicked: {e:?}");
        }
    }
}

/// Destroy a frame without any event.
pub(super) fn destroy_iframe_handle(handle: IframeHandle) {
    match handle {
        IframeHandle::InProcess(mut ip) => {
            // The per-turn `unbind` deliberately KEEPS realtime connections
            // alive across bracket storms, and the engine-`Drop` backstop runs
            // unbound (its close is `is_bound()`-gated and skipped), so a plain
            // drop of `ip` here would LEAK the broker connection.
            ip.pipeline.destroy();
        }
        IframeHandle::OutOfProcess(oop) => {
            let _ = oop.channel.send(BrowserToIframe::Shutdown);
            join_frame_thread(oop);
        }
    }
}

#[derive(Clone, Copy)]
enum FrameLoad<'a> {
    Attributes,
    Resume,
    Navigate(&'a url::Url),
}

/// Try to load an iframe for `entity` if it has `IframeData`.
///
/// Respects `loading="lazy"`: lazy iframes are deferred and loaded when
/// `check_lazy_iframes` detects proximity to the viewport.
///
/// A pending resumption or explicit navigation proceeds immediately.
fn try_load_iframe_entity(
    state: &mut crate::content::ContentState,
    entity: Entity,
    request: FrameLoad<'_>,
) {
    if state.pipeline.network_handle.retirement().retired() {
        return;
    }
    let Some(navigable) = state.pipeline.dom.iframe_navigable(entity) else {
        return;
    };
    let iframe_data = state
        .pipeline
        .dom
        .world()
        .get::<&elidex_ecs::IframeData>(entity)
        .ok()
        .map(|d| (*d).clone());
    let Some(data) = iframe_data else { return };
    // What this document hands to the navigation, read once as it starts: the
    // unload of the frame's old document comes later, when there is a new one.
    let creator_base_url = state.pipeline.api_base_url();
    let initiator_csp_list = csp_list(&state.pipeline);

    // A target can be selected before the turn's reconciliation pass.
    if state
        .iframes
        .get(entity)
        .is_some_and(|entry| entry.navigable.as_ref() != Some(&navigable))
    {
        retire_iframe_connection(state, entity);
    }
    let source = match request {
        FrameLoad::Navigate(url) => IframeSource::from_url(url.clone()),
        FrameLoad::Attributes | FrameLoad::Resume => {
            IframeSource::from_attributes(&data, &creator_base_url)
        }
    };
    let parent_origin = state.pipeline.runtime.origin();
    if state.iframes.get(entity).is_none() {
        // HTML §4.8.5 creates an initial blank before processing src/srcdoc.
        let ctx = build_load_context(
            state,
            entity,
            &parent_origin,
            creator_base_url.clone(),
            initiator_csp_list.clone(),
        );
        if matches!(request, FrameLoad::Attributes) && matches!(source, IframeSource::Blank(_)) {
            if let Some(initial) = load_iframe(source, &data, &ctx).and_then(|publish| publish()) {
                register_iframe_entry(state, entity, &data, initial, FrameLoadEvent::Now);
            }
            return;
        }
        let initial = load_iframe(
            IframeSource::Blank(elidex_ecs::about_blank_url()),
            &data,
            &ctx,
        );
        if let Some(initial) = initial.and_then(|publish| publish()) {
            register_iframe_entry(state, entity, &data, initial, FrameLoadEvent::Never);
        }
    }
    if matches!(request, FrameLoad::Attributes)
        && data.loading == elidex_ecs::LoadingAttribute::Lazy
    {
        state.iframes.add_lazy_pending(entity, navigable);
        return;
    }
    state.iframes.remove_lazy_pending(entity);
    // HTML §7.4.2.2 *navigate* step 25.1 asks the frame's document and the documents in it.
    // Frames in frames are not loaded (`#11-nested-iframe-loading`), so that is the frame alone.
    // The scheme of the URL does not matter as it does at the top level: a frame gets an error
    // document for each scheme that is not fetched, so its document would be unloaded.
    let asked = ask_frames_to_unload(&mut state.iframes, &state.pipeline.dom, &[entity]);
    let refused = asked.wants_prompt && !state.ask_user(UnloadPurpose::Navigation);
    // A held thread goes on before the load, which can run scripts, and before the unload,
    // which waits for the thread.
    drop(asked);
    if refused {
        keep_document(state, entity, &data);
        return;
    }
    if matches!(request, FrameLoad::Navigate(_)) {
        // This is before the layout of an update, and script can have changed the box of the
        // frame.
        state.pipeline.refresh_layout(LayoutEntry::capture());
    }
    let ctx = build_load_context(
        state,
        entity,
        &parent_origin,
        creator_base_url,
        initiator_csp_list,
    );
    let publish = load_iframe(source, &data, &ctx);
    finish_load(state, entity, navigable, &data, publish);
}

/// A response belongs to the connection that started the load. Reattaching
/// the element can give the same entity a different document.
pub(super) fn finish_load(
    state: &mut crate::content::ContentState,
    entity: Entity,
    navigable: elidex_ecs::NavigableId,
    data: &elidex_ecs::IframeData,
    publish: Option<impl FnOnce() -> Option<IframeEntry>>,
) {
    if state.pipeline.dom.iframe_navigable(entity).as_ref() != Some(&navigable)
        || state.pipeline.network_handle.retirement().retired()
    {
        return;
    }
    let Some(publish) = publish else {
        keep_document(state, entity, data);
        return;
    };
    // Keep the navigable while this connection changes documents.
    if let Some(previous) = state.iframes.remove(entity) {
        unload_entries(vec![previous]);
        release_frame_focus(state, entity);
    }
    if state.pipeline.dom.iframe_navigable(entity).as_ref() != Some(&navigable)
        || state.pipeline.network_handle.retirement().retired()
    {
        return;
    }
    let Some(mut entry) = publish() else {
        return;
    };
    if state.pipeline.dom.iframe_navigable(entity).as_ref() != Some(&navigable)
        || state.pipeline.network_handle.retirement().retired()
    {
        destroy_iframe_handle(entry.handle);
        return;
    }
    entry.navigable = Some(navigable);
    register_iframe_entry(state, entity, data, entry, FrameLoadEvent::AfterLoading);
}

/// The frame at `entity` keeps its document, because the answer to the request makes none or
/// the user chose to stay. The attributes in `data` have been processed.
fn keep_document(
    state: &mut crate::content::ContentState,
    entity: Entity,
    data: &elidex_ecs::IframeData,
) {
    if let Some(kept) = state.iframes.get_mut(entity) {
        kept.loaded_src.clone_from(&data.src);
        kept.loaded_srcdoc.clone_from(&data.srcdoc);
    }
}

/// Walk the DOM tree and load any `<iframe>` elements found during initial parse.
pub(in crate::content) fn scan_initial_iframes(state: &mut crate::content::ContentState) {
    for entity in connected_iframes(&state.pipeline) {
        try_load_iframe_entity(state, entity, FrameLoad::Attributes);
    }
}

/// Check lazy iframes and load those near the viewport.
///
/// Uses `LayoutBox` position to determine if a lazy iframe is within 200px
/// of the viewport bounds.
pub(in crate::content) fn check_lazy_iframes(state: &mut crate::content::ContentState) -> bool {
    if !state.iframes.has_lazy_pending() {
        return false;
    }

    let vp_width = state.pipeline.viewport.width;
    let vp_height = state.pipeline.viewport.height;
    let elidex_plugin::Vector {
        x: scroll_x,
        y: scroll_y,
    } = state.pipeline.scroll_offset();
    let margin = 200.0_f32;

    let visible_left = scroll_x - margin;
    let visible_right = scroll_x + vp_width + margin;
    let visible_top = scroll_y - margin;
    let visible_bottom = scroll_y + vp_height + margin;

    let to_load: Vec<_> = state
        .iframes
        .lazy_pending
        .iter()
        .filter(|&&(entity, _)| {
            state
                .pipeline
                .dom
                .world()
                .get::<&elidex_plugin::LayoutBox>(entity)
                .is_ok_and(|lb| {
                    let left = lb.content.origin.x;
                    let right = left + lb.content.size.width;
                    let top = lb.content.origin.y;
                    let bottom = top + lb.content.size.height;
                    right >= visible_left
                        && left <= visible_right
                        && bottom >= visible_top
                        && top <= visible_bottom
                })
        })
        .cloned()
        .collect();

    if to_load.is_empty() {
        return false;
    }

    let mut loaded = false;
    for (entity, navigable) in to_load {
        if state.pipeline.dom.iframe_navigable(entity) == Some(navigable) {
            try_load_iframe_entity(state, entity, FrameLoad::Resume);
            loaded = true;
        }
    }
    loaded
}

/// Find an iframe entity by its `name` attribute.
///
/// Searches the parent DOM for `<iframe>` elements whose `IframeData.name`
/// matches the given target name (WHATWG HTML §7.1.3).
pub(in crate::content) fn find_iframe_by_name(
    state: &crate::content::ContentState,
    name: &elidex_plugin::DomString,
) -> Option<Entity> {
    connected_iframes(&state.pipeline)
        .into_iter()
        .find(|&entity| {
            state
                .pipeline
                .dom
                .world()
                .get::<&elidex_ecs::IframeData>(entity)
                .is_ok_and(|data| data.name.as_ref() == Some(name))
        })
}

/// Navigate an iframe to a new URL.
///
/// Asks the frame's document (`beforeunload`), loads the URL, unloads the old document and
/// registers the new one. If the answer makes no document or the user refuses, the old
/// document stays.
pub(in crate::content) fn navigate_iframe(
    state: &mut crate::content::ContentState,
    iframe_entity: Entity,
    url: &url::Url,
) {
    // HTML window open steps 16.1 navigate the selected child. Its container
    // retains the authored source for subsequent attribute processing and reconnection.
    try_load_iframe_entity(state, iframe_entity, FrameLoad::Navigate(url));
}

// ---------------------------------------------------------------------------
// Internal helpers
// ---------------------------------------------------------------------------

/// A copy of the CSP list of the document of `pipeline`.
fn csp_list(pipeline: &crate::PipelineResult) -> elidex_plugin::CspList {
    pipeline
        .dom
        .world()
        .get::<&elidex_ecs::DocumentCspList>(pipeline.document)
        .map_or_else(
            |_| elidex_plugin::CspList::new(pipeline.runtime.origin()),
            |list| list.0.clone(),
        )
}

/// Build an `IframeLoadContext` from `ContentState`.
///
/// The returned context borrows the `parent_origin` reference, so the caller
/// must provide a `&SecurityOrigin` that outlives the context.
///
/// Depth is computed from the parent document's `iframe_depth` (stored in the
/// bridge) plus 1, ensuring correct tracking across separate `EcsDom` instances
/// for nested same-origin iframes.
fn build_load_context<'a>(
    state: &crate::content::ContentState,
    entity: Entity,
    parent_origin: &'a elidex_plugin::SecurityOrigin,
    creator_base_url: url::Url,
    initiator_csp_list: elidex_plugin::CspList,
) -> IframeLoadContext<'a> {
    // `iframe_depth` converges to the engine-agnostic `HostDriver` trait; the
    // cookie jar is threaded from the shell-owned `PipelineResult::cookie_jar`
    // field (B18 — the `HostDriver` trait installs the jar but has no getter,
    // so the shell retains its own copy rather than reading it back).
    let parent_depth = state.pipeline.runtime.iframe_depth();
    let parent_url = state.pipeline.runtime.current_url();
    let parent_document_url = parent_url
        .clone()
        .unwrap_or_else(elidex_ecs::about_blank_url);
    let parent_referrer_source = parent_url.map(|url| {
        elidex_dom_api::referrer_source_url(&state.pipeline.dom, state.pipeline.document, &url)
    });
    let top_level_creation_url = elidex_dom_api::top_level_creation_url(
        &state.pipeline.dom,
        state.pipeline.document,
        &parent_document_url,
    );
    IframeLoadContext {
        activation: crate::DocumentActivation::new(state.system_visible).after_publication(),
        transition_generation: state.pipeline.transition_generation.clone(),
        parent_origin,
        parent_referrer_source,
        creator_base_url,
        initiator_csp_list,
        parent_csp_list: csp_list(&state.pipeline),
        top_level_creation_url,
        font_db: state.pipeline.font_db.clone(),
        network_handle: state.pipeline.network_handle.clone(),
        cookie_jar: state.pipeline.cookie_jar.clone(),
        web_storage: Some(std::sync::Arc::clone(&state.web_storage)),
        depth: parent_depth + 1,
        registry: state.pipeline.registry.clone(),
        // Inherit the parent's live device facts — window/display facts the sub-frame
        // shares (C3). Read from the shell-owned `ContentState` SoT (B20 — the parent's
        // `SetDeviceFacts`/`SetViewport` arms fold every device-fact change into
        // `state.pipeline.device_facts`, so it is current by construction at build time).
        device_facts: state.pipeline.device_facts,
        viewport: super::render::frame_viewport(&state.pipeline, entity).unwrap_or(
            elidex_plugin::Size::new(
                crate::DEFAULT_VIEWPORT_WIDTH,
                crate::DEFAULT_VIEWPORT_HEIGHT,
            ),
        ),
    }
}

/// When the `load` event fires at the element of a frame that is registered.
#[derive(Clone, Copy)]
enum FrameLoadEvent {
    /// Now: the document is the initial about:blank that the frame keeps (HTML
    /// §4.8.5 "process the iframe attributes" step 2.3).
    Now,
    /// In a later task, after the document has loaded (HTML §7.5.8 step 4).
    AfterLoading,
    /// Not at all: the document is the initial about:blank that the pending
    /// navigation replaces.
    Never,
}

/// Register a loaded iframe: insert into the registry, run the initial scripts of
/// an in-process document, record its display list and see to its `load` event.
///
/// Stamps `loaded_src`/`loaded_srcdoc` from the exact `IframeData` used to load —
/// the single registry chokepoint, so the §4.3.8 `rescan_iframes_by_diff` re-nav
/// diff always compares against what was really loaded.
fn register_iframe_entry(
    state: &mut crate::content::ContentState,
    entity: Entity,
    data: &elidex_ecs::IframeData,
    mut entry: IframeEntry,
    load_event: FrameLoadEvent,
) {
    let Some(id) = state.pipeline.dom.iframe_navigable(entity) else {
        destroy_iframe_handle(entry.handle);
        return;
    };
    if entry
        .navigable
        .as_ref()
        .is_some_and(|expected| expected != &id)
        || state.pipeline.network_handle.retirement().retired()
    {
        destroy_iframe_handle(entry.handle);
        return;
    }
    entry.navigable = Some(id.clone());
    entry.loaded_src.clone_from(&data.src);
    entry.loaded_srcdoc.clone_from(&data.srcdoc);
    if !state
        .iframes
        .insert(entity, entry, state.system_visible, &mut state.pipeline)
    {
        // Joining the failed thread precedes any replacement. Never attach a
        // failure document to a later connection of the same element.
        if state.pipeline.dom.iframe_navigable(entity).as_ref() != Some(&id)
            || state.pipeline.network_handle.retirement().retired()
        {
            return;
        }
        let origin = state.pipeline.runtime.origin();
        let ctx = build_load_context(
            state,
            entity,
            &origin,
            state.pipeline.api_base_url(),
            csp_list(&state.pipeline),
        );
        let mut replacement = super::load::start_failure(data, &ctx);
        replacement.navigable = Some(id);
        register_iframe_entry(state, entity, data, replacement, load_event);
        return;
    }
    let entry = state
        .iframes
        .get_mut(entity)
        .expect("newly registered iframe");
    let mut first_list = None;
    if let IframeHandle::InProcess(ref mut ip) = entry.handle {
        ip.pipeline.transition_generation = state.pipeline.transition_generation.clone();
        if state.pipeline.backgrounds.is_some() {
            let lifetime = state.pipeline.dom.iframe_connection_lifetime(entity);
            let veto = elidex_net::broker::StartVeto::new(lifetime);
            ip.pipeline.backgrounds = Some(Box::new(
                elidex_navigation::BackgroundRequests::with_start_veto(veto),
            ));
        }
        ip.pipeline.run_initial_scripts();
        ip.pipeline.select_backgrounds();
        first_list = Some(std::sync::Arc::clone(&ip.pipeline.display_list));
        // A frame thread reports this itself (`IframeToBrowser::DocumentLoaded`).
        if matches!(load_event, FrameLoadEvent::AfterLoading) {
            ip.pipeline.parent_load = Some(ip.pipeline.generation);
        }
    }
    if let Some(list) = first_list {
        state.iframes.show(&state.pipeline.dom, entity, list);
    }
    if matches!(load_event, FrameLoadEvent::Now) {
        // Outside a turn, or in an update of the page after its settling.
        state
            .pipeline
            .with_baseline(|page| dispatch_iframe_load_event(page, entity));
    }
}

/// HTML §7.5.8. Enqueue the element tasks after accepting the child
/// messages, then drain one generation of the parent's tasks.
pub(in crate::content) fn deliver_frame_tasks(
    state: &mut crate::content::ContentState,
    render: &mut crate::task_turn::TurnRender,
) {
    let page = &mut state.pipeline;
    let mut queued = state.iframes.inbox.enqueue(page);
    if queued {
        render.before_tasks(page);
    }
    for (entity, generation) in std::mem::take(&mut state.iframes.finished_documents) {
        let Some((entry, registration)) = state.iframes.entries.get(&entity) else {
            continue;
        };
        if entry.is_current(&page.dom, entity) && entry.document_generation() == generation {
            render.before_script(page);
            page.runtime.queue_frame_load(
                &page.dom,
                entity,
                std::sync::Arc::downgrade(registration),
            );
            queued = true;
        }
    }
    if queued {
        page.run_queued_tasks();
    }
}

/// Dispatch a "load" event on an iframe element entity in the parent document.
fn dispatch_iframe_load_event(page: &mut crate::PipelineResult, iframe_entity: Entity) {
    let mut event = elidex_script_session::DispatchEvent::new("load", iframe_entity);
    event.bubbles = false;
    event.cancelable = false;
    page.dispatch_during_turn(&mut event);
}

/// Walk connected iframe containers, including those in shadow trees.
fn connected_iframes(pipeline: &crate::PipelineResult) -> Vec<Entity> {
    let mut connected = Vec::new();
    pipeline.dom.for_each_uncapped_shadow_inclusive(
        pipeline.document,
        elidex_ecs::TemplateContentsWalk::Exclude,
        &mut |entity| {
            if pipeline.dom.iframe_navigable(entity).is_some() {
                connected.push(entity);
            }
        },
    );
    connected
}

#[cfg(test)]
mod tests;
