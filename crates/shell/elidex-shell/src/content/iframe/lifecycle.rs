//! Iframe lifecycle: mutation detection, lazy loading, unloading, DOM scanning.

use elidex_ecs::Entity;
use elidex_script_session::HostDriver;

use super::load::{load_iframe, IframeSource};
use super::render::set_iframe_display_list;
use super::types::{BrowserToIframe, IframeEntry, IframeHandle, IframeLoadContext};

/// Reconcile the iframe registry against the live document tree (§4.3.8).
///
/// Replaces the record-driven `detect_iframe_mutations`, which STARVES under the
/// VM flip: VM-native DOM mutations write the `EcsDom` immediately and never enter
/// `SessionCore::pending`, so `crate::re_render`'s flush produces an empty record
/// stream and the record-fed add/remove/re-nav detection never fires. Instead the
/// shell's version-delta (`ContentState::last_render_dom_version`) gates ONE full
/// document walk that diffs the connected `<iframe>` set against the registry,
/// idempotently reproducing all three behaviors of the old record scan:
///
/// - **ADD**: a connected `<iframe>` not yet registered → `try_load` (respecting
///   `loading="lazy"` — a lazy iframe defers to the pending queue rather than
///   force-loading, same as `scan_initial_iframes`).
/// - **REMOVE**: a registered (or lazy-pending) entity no longer reachable from
///   the document root (detached / removed) → unload + drop from the lazy queue.
/// - **CHANGE**: a registered iframe whose live `IframeData` `src` OR `srcdoc`
///   differs from what it was loaded with → re-navigate (HTML "process the iframe
///   attributes"; both `src` and `srcdoc` trigger, `srcdoc` taking precedence in
///   `load_iframe`).
///
/// Returns `true` iff a load/unload/re-nav happened (a parent display-list rebuild
/// is needed). Only runs when the caller has already observed a document-tree
/// change this turn, so a full walk is acceptable. `connected_iframes` walks
/// from the document root, so it yields exactly the CONNECTED iframe entities —
/// connectedness (the old `is_connected` gate) is structural here: a detached
/// iframe simply is not in the set, so it neither loads (ADD) nor survives
/// (REMOVE), matching HTML §4.8.5 "content navigable on connection".
pub(in crate::content) fn rescan_iframes_by_diff(state: &mut crate::content::ContentState) -> bool {
    // 1. Walk the document for the current CONNECTED <iframe> entity set.
    let current = connected_iframes(&state.pipeline);
    let mut changed = false;

    // 2. REMOVE: registered entities no longer in the connected set (detached or
    //    removed → the walk can't reach them). Unload + drop any lazy-pending.
    let gone: Vec<_> = state
        .iframes
        .iter()
        .filter(|(entity, entry)| !entry.is_current(&state.pipeline.dom, **entity))
        .map(|(entity, entry)| (*entity, entry.incarnation))
        .collect();
    for (entity, incarnation) in gone {
        if state.iframes.get(entity).map(|entry| entry.incarnation) != Some(incarnation) {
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

fn retire_iframe_connection(state: &mut crate::content::ContentState, entity: Entity) {
    state.iframes.remove_lazy_pending(entity);
    if let Some(entry) = state.iframes.remove(entity) {
        unload_iframe_entry(state, entity, entry);
    }
}

/// Unload a single iframe entry: dispatch lifecycle events, clean up ECS state,
/// and clear focus tracking.
pub(super) fn unload_iframe_entry(
    state: &mut crate::content::ContentState,
    entity: Entity,
    entry: IframeEntry,
) {
    unload_iframe_handle(entry.handle);
    let _ = state
        .pipeline
        .dom
        .world_mut()
        .remove_one::<elidex_render::IframeDisplayList>(entity);
    if state.focused_iframe == Some(entity) {
        state.focused_iframe = None;
    }
}

/// Dispatch unload events or send shutdown for an iframe handle.
///
/// Shared by `unload_iframe_entry` and `shutdown_all`.
pub(super) fn unload_iframe_handle(handle: IframeHandle) {
    match handle {
        IframeHandle::InProcess(mut ip) => {
            crate::pipeline::dispatch_unload_events(
                &mut ip.pipeline.runtime,
                &mut ip.pipeline.session,
                &mut ip.pipeline.dom,
                ip.pipeline.document,
            );
            // Document-destruction boundary: force-close this iframe's live
            // WS/SSE connections + terminate its workers, then unbind (WHATWG
            // HTML §7.1 "destroy a document"). The per-turn `unbind` deliberately
            // KEEPS realtime connections alive across bracket storms, and the
            // engine-`Drop` backstop runs unbound (its close is `is_bound()`-gated
            // and skipped), so a plain drop of `ip` here would LEAK the broker
            // connection. This is the single iframe document-destruction
            // chokepoint (both the rescan REMOVE path via `unload_iframe_entry`
            // and `navigate_iframe` route through here).
            ip.pipeline.teardown_document();
        }
        IframeHandle::OutOfProcess(mut oop) => {
            let _ = oop.channel.send(BrowserToIframe::Shutdown);
            if let Some(thread) = oop.thread.take() {
                if let Err(e) = thread.join() {
                    eprintln!("iframe thread panicked: {e:?}");
                }
            }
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
    let Some(incarnation) = state.pipeline.dom.iframe_incarnation(entity) else {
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

    // A target can be selected before the turn's reconciliation pass.
    if state
        .iframes
        .get(entity)
        .is_some_and(|entry| entry.incarnation != Some(incarnation))
    {
        retire_iframe_connection(state, entity);
    }
    let source = match request {
        FrameLoad::Navigate(url) => IframeSource::from_url(url.clone()),
        FrameLoad::Attributes | FrameLoad::Resume => {
            // The VM's URL: a script's `pushState` changes it at once, the shell's
            // copy only when the history work is drained.
            IframeSource::from_attributes(&data, state.pipeline.runtime.current_url().as_ref())
        }
    };
    let parent_origin = state.pipeline.runtime.origin();
    if state.iframes.get(entity).is_none() {
        // HTML §4.8.5 creates an initial blank before processing src/srcdoc.
        let ctx = build_load_context(state, entity, &parent_origin);
        if matches!(request, FrameLoad::Attributes) && matches!(source, IframeSource::Blank(_)) {
            let initial = load_iframe(source, &data, &ctx);
            register_iframe_entry(state, entity, &data, initial, FrameLoadEvent::Now);
            return;
        }
        let initial = load_iframe(
            IframeSource::Blank(elidex_ecs::about_blank_url()),
            &data,
            &ctx,
        );
        register_iframe_entry(state, entity, &data, initial, FrameLoadEvent::Never);
    }
    if matches!(request, FrameLoad::Attributes)
        && data.loading == elidex_ecs::LoadingAttribute::Lazy
    {
        state.iframes.add_lazy_pending(entity, incarnation);
        return;
    }
    state.iframes.remove_lazy_pending(entity);
    // Keep the navigable while this connection changes documents.
    if let Some(previous) = state.iframes.entries.remove(&entity) {
        unload_iframe_entry(state, entity, previous);
    }
    let ctx = build_load_context(state, entity, &parent_origin);
    let entry = load_iframe(source, &data, &ctx);
    register_iframe_entry(state, entity, &data, entry, FrameLoadEvent::AfterLoading);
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
    let scroll_x = state.viewport_scroll.scroll_offset.x;
    let scroll_y = state.viewport_scroll.scroll_offset.y;
    let margin = 200.0_f32;

    let visible_left = scroll_x - margin;
    let visible_right = scroll_x + vp_width + margin;
    let visible_top = scroll_y - margin;
    let visible_bottom = scroll_y + vp_height + margin;

    let to_load: Vec<_> = state
        .iframes
        .lazy_pending
        .iter()
        .copied()
        .filter(|&(entity, _)| {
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
        .collect();

    if to_load.is_empty() {
        return false;
    }

    let mut loaded = false;
    for (entity, incarnation) in to_load {
        if state.pipeline.dom.iframe_incarnation(entity) == Some(incarnation) {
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
/// Dispatches unload events on the old iframe, removes it, loads the new URL,
/// and inserts the new entry.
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

/// Build an `IframeLoadContext` from `ContentState`.
///
/// The returned context borrows the `parent_origin` reference, so the caller
/// must provide a `&SecurityOrigin` that outlives the context.
///
/// Depth is computed from the parent document's `iframe_depth` (stored in the
/// bridge) plus 1, ensuring correct tracking across separate `EcsDom` instances
/// for nested same-origin iframes.
fn build_load_context<'a>(
    state: &'a crate::content::ContentState,
    _entity: Entity,
    parent_origin: &'a elidex_plugin::SecurityOrigin,
) -> IframeLoadContext<'a> {
    // `iframe_depth` converges to the engine-agnostic `HostDriver` trait; the
    // cookie jar is threaded from the shell-owned `PipelineResult::cookie_jar`
    // field (B18 — the `HostDriver` trait installs the jar but has no getter,
    // so the shell retains its own copy rather than reading it back).
    let parent_depth = state.pipeline.runtime.iframe_depth();
    IframeLoadContext {
        activation: crate::DocumentActivation::new(state.system_visible).after_publication(),
        transition_generation: &state.pipeline.transition_generation,
        parent_origin,
        parent_url: state.pipeline.runtime.current_url(),
        font_db: &state.pipeline.font_db,
        network_handle: &state.pipeline.network_handle,
        cookie_jar: state.pipeline.cookie_jar.clone(),
        web_storage: Some(std::sync::Arc::clone(&state.web_storage)),
        depth: parent_depth + 1,
        registry: &state.pipeline.registry,
        // Inherit the parent's live device facts — window/display facts the sub-frame
        // shares (C3). Read from the shell-owned `ContentState` SoT (B20 — the parent's
        // `SetDeviceFacts`/`SetViewport` arms fold every dppx/color-scheme change into
        // `state.pipeline.device_facts`, so it is current by construction at build time).
        device_facts: state.pipeline.device_facts,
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
/// an in-process document, store its display list and see to its `load` event.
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
    if let IframeHandle::InProcess(ref mut ip) = entry.handle {
        ip.pipeline.transition_generation = state.pipeline.transition_generation.clone();
    }

    entry.incarnation = state.pipeline.dom.iframe_incarnation(entity);
    entry.loaded_src.clone_from(&data.src);
    entry.loaded_srcdoc.clone_from(&data.srcdoc);
    state
        .iframes
        .insert(entity, entry, state.system_visible, &mut state.pipeline);
    let entry = state
        .iframes
        .get_mut(entity)
        .expect("newly registered iframe");
    let mut finished = None;
    if let IframeHandle::InProcess(ref mut ip) = entry.handle {
        ip.pipeline.run_initial_scripts();
        let arc_dl = std::sync::Arc::new(ip.pipeline.display_list.clone());
        ip.cached_display_list = Some(std::sync::Arc::clone(&arc_dl));
        set_iframe_display_list(&mut state.pipeline.dom, entity, arc_dl);
        // A frame thread reports this itself (`IframeToBrowser::DocumentLoaded`).
        if matches!(load_event, FrameLoadEvent::AfterLoading) {
            finished = Some(ip.pipeline.generation);
        }
    }
    if let Some(generation) = finished {
        state.iframes.finished_documents.push((entity, generation));
    }
    if matches!(load_event, FrameLoadEvent::Now) {
        dispatch_iframe_load_event(state, entity);
    }
}

/// Fire `load` at the elements of the frames whose documents have finished
/// loading (HTML §7.5.8 step 4).
///
/// A document that is no longer the one its connected element shows gets no
/// event. A document that a listener here adds to the queue waits for the next
/// call.
pub(in crate::content) fn fire_finished_frame_loads(
    state: &mut crate::content::ContentState,
    render: &mut crate::task_turn::TurnRender,
) {
    for (entity, generation) in std::mem::take(&mut state.iframes.finished_documents) {
        let shown = state.iframes.get(entity).is_some_and(|entry| {
            entry.is_current(&state.pipeline.dom, entity)
                && entry.document_generation() == generation
        });
        if shown {
            render.before_script(&state.pipeline);
            dispatch_iframe_load_event(state, entity);
        }
    }
}

/// Dispatch a "load" event on an iframe element entity in the parent document.
fn dispatch_iframe_load_event(state: &mut crate::content::ContentState, iframe_entity: Entity) {
    let mut event = elidex_script_session::DispatchEvent::new("load", iframe_entity);
    event.bubbles = false;
    event.cancelable = false;
    state.pipeline.dispatch_event(&mut event);
}

/// Walk connected iframe containers, including those in shadow trees.
fn connected_iframes(pipeline: &crate::PipelineResult) -> Vec<Entity> {
    let mut connected = Vec::new();
    pipeline.dom.for_each_uncapped_shadow_inclusive(
        pipeline.document,
        elidex_ecs::TemplateContentsWalk::Exclude,
        &mut |entity| {
            if pipeline.dom.iframe_incarnation(entity).is_some() {
                connected.push(entity);
            }
        },
    );
    connected
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::test_support::build_test_content_state;
    use crate::content::ContentState;
    use elidex_script_session::ScriptEngine;

    #[test]
    fn same_thread_initial_script_is_released_by_registration() {
        let (mut state, _browser) = build_test_content_state("<iframe></iframe>", "");
        let entity = single_iframe_entity(&state);
        state.iframes.remove(entity).unwrap();
        let origin = state.pipeline.runtime.origin();
        let ctx = build_load_context(&state, entity, &origin);
        let data = elidex_ecs::IframeData {
            srcdoc: Some("<div id='x'></div><script>document.getElementById('x').setAttribute('ran','yes')</script>".into()),
            ..elidex_ecs::IframeData::default()
        };
        let source = IframeSource::from_attributes(&data, ctx.parent_url.as_ref());
        let entry = load_iframe(source, &data, &ctx);
        let observed = |entry: &IframeEntry| {
            let IframeHandle::InProcess(child) = &entry.handle else {
                panic!("expected in-process child")
            };
            crate::content::test_support::probe_attr(&child.pipeline, "x", "ran")
        };
        assert_eq!(observed(&entry), None);
        register_iframe_entry(
            &mut state,
            entity,
            &data,
            entry,
            FrameLoadEvent::AfterLoading,
        );
        assert_eq!(
            observed(state.iframes.get(entity).unwrap()).as_deref(),
            Some("yes")
        );
    }

    /// Each document has its own global object with the operations of the scope
    /// interface as own properties (Web IDL §3.8, define the regular operations
    /// of a `[Global]` interface): deleting one from the parent leaves the
    /// child's.
    #[test]
    fn a_child_document_has_its_own_global_properties() {
        let (mut state, _browser) = build_test_content_state(
            "<iframe></iframe><div id='p'></div><script>
             delete window.fetch;
             document.getElementById('p').setAttribute('fetch', String('fetch' in window));
             </script>",
            "",
        );
        assert_eq!(
            crate::content::test_support::probe_attr(&state.pipeline, "p", "fetch").as_deref(),
            Some("false")
        );
        let entity = single_iframe_entity(&state);
        state.iframes.remove(entity).unwrap();
        let origin = state.pipeline.runtime.origin();
        let ctx = build_load_context(&state, entity, &origin);
        let data = elidex_ecs::IframeData {
            srcdoc: Some(
                "<div id='x'></div><script>
                 const d = Object.getOwnPropertyDescriptor(self, 'fetch') || {};
                 document.getElementById('x').setAttribute('fetch', ['fetch' in self,
                   typeof d.value, d.writable, d.enumerable, d.configurable].join('|'));
                 </script>"
                    .into(),
            ),
            ..elidex_ecs::IframeData::default()
        };
        let source = IframeSource::from_attributes(&data, ctx.parent_url.as_ref());
        let entry = load_iframe(source, &data, &ctx);
        register_iframe_entry(
            &mut state,
            entity,
            &data,
            entry,
            FrameLoadEvent::AfterLoading,
        );
        let IframeHandle::InProcess(child) = &state.iframes.get(entity).unwrap().handle else {
            panic!("expected in-process child")
        };
        assert_eq!(
            crate::content::test_support::probe_attr(&child.pipeline, "x", "fetch").as_deref(),
            Some("true|function|true|true|true")
        );
    }

    /// An iframe in the parsed document is loaded after the initial scripts: its
    /// relative `src` resolves against the URL that a `pushState` in them set.
    #[test]
    fn an_initial_iframe_resolves_against_the_url_an_initial_script_pushed() {
        let url = |path: &str| {
            url::Url::parse("https://example.com/")
                .unwrap()
                .join(path)
                .unwrap()
        };
        let page = |at: &url::Url, html: &'static str| {
            let response = elidex_net::Response {
                status: 200,
                headers: vec![("content-type".into(), "text/html".into())],
                body: html.into(),
                url: at.clone(),
                version: elidex_net::HttpVersion::H1,
                url_list: vec![at.clone()],
                is_redirect_tainted: false,
                credentialed_network: false,
            };
            (at.clone(), Ok(response))
        };
        let child = url("/dir/child");
        let handle = elidex_net::broker::NetworkHandle::mock_with_responses(vec![
            page(
                &url("/page"),
                "<iframe src='child'></iframe><script>history.pushState(null, '', '/dir/');</script>",
            ),
            page(&child, "<div id='x' doc='child'></div>"),
        ]);
        let (_browser, content) = crate::ipc::channel_pair();
        let state = crate::content::load_initial_document(
            crate::content::BrowserChannel::new(content, Box::new(|| {})),
            std::rc::Rc::new(handle),
            std::sync::Arc::new(elidex_net::CookieJar::new()),
            crate::content::test_support::test_web_storage(),
            &url("/page"),
            crate::ipc::ViewportCell::new(elidex_plugin::Size::new(
                crate::DEFAULT_VIEWPORT_WIDTH,
                crate::DEFAULT_VIEWPORT_HEIGHT,
            )),
        )
        .expect("the first load succeeds");

        let entry = state.iframes.get(single_iframe_entity(&state)).unwrap();
        let IframeHandle::InProcess(frame) = &entry.handle else {
            panic!("expected in-process child")
        };
        assert_eq!(frame.pipeline.url.as_ref(), Some(&child));
        assert_eq!(
            crate::content::test_support::probe_attr(&frame.pipeline, "x", "doc").as_deref(),
            Some("child")
        );
    }

    /// The single `<iframe>` entity in the parent DOM.
    fn single_iframe_entity(state: &ContentState) -> Entity {
        (&mut state
            .pipeline
            .dom
            .world()
            .query::<(Entity, &elidex_ecs::IframeData)>())
            .into_iter()
            .next()
            .map(|(e, _)| e)
            .expect("an <iframe> entity carrying IframeData should exist")
    }

    thread_local! {
        static ANIMATION_VISITS: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
    }

    fn record_child_animation_phases(state: &mut ContentState) {
        fn record(p: &mut crate::PipelineResult) {
            let child = p.dom.query_by_tag("main")[0];
            ANIMATION_VISITS.with_borrow_mut(|log| {
                log.push(
                    p.dom
                        .get_attribute(child, "id")
                        .unwrap()
                        .as_scalar()
                        .expect("scalar fixture id")
                        .to_owned(),
                );
            });
        }
        ANIMATION_VISITS.take();
        for (_, entry) in state.iframes.iter_mut() {
            let IframeHandle::InProcess(ip) = &mut entry.handle else {
                panic!("expected srcdoc")
            };
            ip.pipeline.after_animation_production(record);
        }
    }

    #[test]
    fn sibling_documents_enter_the_animation_phase_in_live_container_order() {
        let (mut state, _guard) = build_test_content_state(
            r#"<iframe id="first" srcdoc="<main id='a'></main>"></iframe><iframe srcdoc="<main id='b'></main>"></iframe>"#,
            "",
        );
        let first = state
            .pipeline
            .dom
            .query_by_tag("iframe")
            .into_iter()
            .find(|&e| {
                state
                    .pipeline
                    .dom
                    .get_attribute(e, "id")
                    .as_ref()
                    .and_then(|v| v.as_scalar())
                    == Some("first")
            })
            .unwrap();
        let parent = state.pipeline.dom.get_parent(first).unwrap();
        for expected in [["a", "b"], ["b", "a"]] {
            record_child_animation_phases(&mut state);
            super::super::advance_document_animation_frames(&mut state, std::time::Instant::now());
            assert_eq!(ANIMATION_VISITS.take(), expected);
            assert!(state.pipeline.dom.append_child(parent, first));
            rescan_iframes_by_diff(&mut state);
        }
    }

    #[test]
    fn parent_animation_listener_reorder_takes_effect_next_frame() {
        let (mut state, _guard) = build_test_content_state(
            r#"<div id="target"></div><iframe id="first" srcdoc="<main id='a'></main>"></iframe><iframe srcdoc="<main id='b'></main>"></iframe>"#,
            "@keyframes fade {from {opacity:0} to {opacity:1}} .run {animation-name:fade; animation-duration:10s}",
        );
        let install = state.pipeline.eval_script(
            r"
            var t = document.getElementById('target');
            t.addEventListener('animationstart', () => {
                var first = document.getElementById('first');
                first.parentNode.appendChild(first);
                t.setAttribute('moved', 'yes');
            });
            t.setAttribute('class', 'run');
        ",
        );
        assert!(install.error.is_none(), "{:?}", install.error);
        crate::re_render(&mut state.pipeline);
        let target = state.pipeline.dom.query_by_tag("div")[0];
        let mut last_frame = std::time::Instant::now();
        for expected in [["a", "b"], ["b", "a"]] {
            record_child_animation_phases(&mut state);
            assert!(
                crate::content::event_loop::pump_turn(&mut state, &mut last_frame).is_continue()
            );
            assert_eq!(
                state.pipeline.dom.get_attribute(target, "moved"),
                Some("yes".into())
            );
            assert_eq!(ANIMATION_VISITS.take(), expected);
        }
    }

    #[test]
    fn transition_generation_spans_parent_and_child_style_changes() {
        use elidex_css_anim::engine::ActiveAnimations;
        use std::sync::atomic::Ordering;

        fn change(pipeline: &mut crate::PipelineResult, opacity: &str) -> u64 {
            let target = pipeline.dom.query_by_tag("div")[0];
            pipeline.dom.set_attribute(
                target,
                "style",
                format!("opacity:{opacity};transition:opacity 10s linear"),
            );
            crate::re_render(pipeline);
            pipeline
                .dom
                .world()
                .get::<&ActiveAnimations>(target)
                .unwrap()
                .active_transitions()[0]
                .generation
        }

        let (mut parent, _parent_guard) =
            build_test_content_state(r#"<div></div><iframe srcdoc="<div></div>"></iframe>"#, "");
        let mut independent = crate::build_pipeline_interactive("<div></div>", "");
        let before = independent.transition_generation.load(Ordering::Relaxed);
        let frame = single_iframe_entity(&parent);
        let first = change(&mut parent.pipeline, "0");
        let IframeHandle::InProcess(child) = &mut parent.iframes.get_mut(frame).unwrap().handle
        else {
            panic!("srcdoc should load in process")
        };
        let second = change(&mut child.pipeline, "0");
        let third = change(&mut parent.pipeline, "0.5");
        assert!(first < second && second < third);
        assert_eq!(
            independent.transition_generation.load(Ordering::Relaxed),
            before
        );
        assert_eq!(change(&mut independent, "0"), before + 1);
    }

    fn is_lazy_queued(state: &ContentState, entity: Entity) -> bool {
        state.iframes.lazy_pending_iter().any(|&e| e == entity)
    }

    /// Finding #5 regression: a `loading="lazy"` iframe defers to the lazy queue
    /// on initial scan (the initial blank is registered). When a later turn flips `loading` lazy→eager
    /// (with a src/srcdoc change), `rescan_iframes_by_diff` must load it
    /// IMMEDIATELY — NOT strand it in the lazy queue until it happens to scroll
    /// near the viewport (`check_lazy_iframes` only re-tests the viewport margin,
    /// never the loading mode). Pre-fix, the `None` (unregistered) arm did an
    /// unconditional `continue` on `is_lazy_pending`, so the now-eager iframe stayed
    /// unloaded. No scroll / no `check_lazy_iframes` is driven here.
    #[test]
    fn lazy_to_eager_flip_loads_immediately_on_rescan_without_scroll() {
        let (mut state, _guard) = build_test_content_state(
            // Far below the viewport: an inline iframe has a box on its line, and a lazy
            // one near the viewport loads at once (`check_lazy_iframes`).
            r#"<div style="height:5000px"></div><iframe loading="lazy" srcdoc="<p>lazy</p>"></iframe>"#,
            "",
        );
        let entity = single_iframe_entity(&state);

        // The initial blank is live while its srcdoc navigation is pending.
        assert!(
            state.iframes.get(entity).is_some(),
            "a loading=lazy iframe must defer (not load) on initial scan"
        );
        assert!(
            is_lazy_queued(&state, entity),
            "the deferred iframe must be queued lazy-pending"
        );

        // A later turn changes srcdoc AND flips loading lazy→eager. Write the
        // attributes and re-derive `IframeData` through the canonical reconcile
        // seam (mirrors the flush reconcile a VM attribute write triggers).
        {
            let mut attrs = state
                .pipeline
                .dom
                .world_mut()
                .get::<&mut elidex_ecs::Attributes>(entity)
                .expect("the iframe carries an Attributes component");
            attrs.set("srcdoc", "<p>eager now</p>");
            attrs.remove("loading"); // absent ⇒ LoadingAttribute::Eager
        }
        // One reconcile re-derives the WHOLE IframeData (loading + srcdoc) from the
        // post-write attributes.
        state
            .pipeline
            .dom
            .reconcile_attribute_derived_components(entity, "loading");

        // The §4.3.8 version-delta walk — NO scroll, NO check_lazy_iframes.
        let changed = rescan_iframes_by_diff(&mut state);

        assert!(
            changed,
            "flipping lazy→eager must produce a real load (parent display-list rebuild)"
        );
        assert!(
            state.iframes.get(entity).is_some(),
            "the now-eager iframe must load immediately on rescan, not stay \
             stranded in the lazy queue"
        );
        assert!(
            !is_lazy_queued(&state, entity),
            "the loaded iframe must be dropped from the lazy queue"
        );
    }

    /// Finding #5 (non-regression pin): a still-`loading="lazy"` iframe that is
    /// merely re-walked (no eager flip) must RE-DEFER as an idempotent no-op —
    /// dropping the old `is_lazy_pending` early-continue must not cause a
    /// still-lazy iframe to force-load. The blank stays registered and the navigation stays queued exactly
    /// once (`add_lazy_pending` dedups).
    #[test]
    fn still_lazy_iframe_redefers_idempotently_on_rescan() {
        let (mut state, _guard) = build_test_content_state(
            // Far below the viewport: an inline iframe has a box on its line, and a lazy
            // one near the viewport loads at once (`check_lazy_iframes`).
            r#"<div style="height:5000px"></div><iframe loading="lazy" srcdoc="<p>lazy</p>"></iframe>"#,
            "",
        );
        let entity = single_iframe_entity(&state);
        assert!(state.iframes.get(entity).is_some());
        assert!(is_lazy_queued(&state, entity));

        let changed = rescan_iframes_by_diff(&mut state);

        assert!(
            !changed,
            "a re-walked still-lazy iframe must not load (no display-list rebuild)"
        );
        assert!(
            state.iframes.get(entity).is_some(),
            "a still-lazy iframe must stay deferred, not force-load"
        );
        assert_eq!(
            state
                .iframes
                .lazy_pending_iter()
                .filter(|&&e| e == entity)
                .count(),
            1,
            "re-defer is idempotent — the entity must be queued exactly once"
        );
    }

    /// Finding #6 regression (iframe-unload chokepoint): detaching a registered
    /// in-process iframe and rescanning routes the REMOVE through
    /// `unload_iframe_entry` → `unload_iframe_handle`, which now calls
    /// `teardown_document()` on the outgoing pipeline (force-close WS/SSE +
    /// terminate workers, then unbind) instead of a bare drop that leaks the
    /// broker connection. This drives that teardown on a real bound in-process
    /// pipeline and asserts it completes cleanly + the entry/focus are cleared.
    #[test]
    fn rescan_remove_unloads_registered_iframe_through_teardown_chokepoint() {
        let (mut state, _guard) =
            build_test_content_state(r#"<iframe srcdoc="<p>hi</p>"></iframe>"#, "");
        let entity = single_iframe_entity(&state);
        assert!(
            state.iframes.get(entity).is_some(),
            "an eager same-origin srcdoc iframe must load in-process on scan"
        );
        // Pin focus onto the iframe so we can observe the unload clearing it.
        state.focused_iframe = Some(entity);

        // Detach the iframe from the tree → the connected-set walk can no longer
        // reach it → REMOVE.
        let parent = state
            .pipeline
            .dom
            .get_parent(entity)
            .expect("the iframe has a parent in the document tree");
        assert!(
            state.pipeline.dom.remove_child(parent, entity),
            "detaching the iframe from its parent should succeed"
        );

        let changed = rescan_iframes_by_diff(&mut state);

        assert!(
            changed,
            "removing a loaded iframe rebuilds the parent display list"
        );
        assert!(
            state.iframes.get(entity).is_none(),
            "the detached iframe's entry must be unloaded + dropped from the registry"
        );
        assert_eq!(
            state.focused_iframe, None,
            "unloading the focused iframe must clear focus tracking"
        );
    }

    /// Finding #6 regression (navigate_iframe routing): `navigate_iframe` now
    /// routes the OLD entry through the same `unload_iframe_handle` teardown
    /// chokepoint (rather than an inline dispatch-then-drop that leaked the old
    /// document's WS/SSE + workers). This drives a re-navigation of a registered
    /// in-process iframe and asserts the old entry was torn down + a fresh entry
    /// took its place, exercising the chokepoint on a real pipeline.
    #[test]
    fn navigate_iframe_routes_old_entry_through_teardown_chokepoint() {
        let (mut state, _guard) =
            build_test_content_state(r#"<iframe srcdoc="<p>hi</p>"></iframe>"#, "");
        let entity = single_iframe_entity(&state);
        assert!(
            state.iframes.get(entity).is_some(),
            "the srcdoc iframe must be registered in-process before re-navigation"
        );

        let url = url::Url::parse("https://example.invalid/next").unwrap();
        navigate_iframe(&mut state, entity, &url);

        // Over the disconnected test network the fetch fails and `navigate_iframe`
        // force-loads a blank in-process fallback — the point is a FRESH entry
        // replaced the torn-down old one (the teardown chokepoint ran cleanly).
        let entry = state
            .iframes
            .get(entity)
            .expect("re-navigation must register a fresh entry for the iframe");
        assert!(
            matches!(entry.handle, IframeHandle::InProcess(_)),
            "the re-navigated (blank fallback) entry is in-process"
        );
    }

    /// Finding #6 (method-contract pin): `teardown_document` is idempotent — the
    /// chokepoints call it exactly once, but the engine-`Drop` backstop may follow,
    /// so a second call must be a harmless no-op. Also leaves the runtime unbound.
    #[test]
    fn teardown_document_is_idempotent() {
        let mut pipeline = crate::build_pipeline_interactive("<p>x</p>", "");
        pipeline.teardown_document();
        // A second call (explicit-then-Drop backstop shape) must not panic.
        pipeline.teardown_document();
        assert!(
            pipeline.runtime.bound_dom_mut().is_none(),
            "teardown_document unbinds the engine as its final step"
        );
    }
}
