//! [`EventHandlerAttributeConsumer`] — inline event-handler content
//! attribute detector (WHATWG HTML §8.1.8.1).
//!
//! [`MutationDispatcher`](elidex_ecs::MutationDispatcher) consumer. It
//! realises *synchronize event handlers* for event-handler content attributes
//! at four timings (`ProcessingTiming`; umbrella
//! `docs/plans/2026-10-event-handler-attrs-at-creation.md`):
//!
//! - **Bind** — [`EventHandlerAttributeConsumer::initialize_from_tree`]
//!   walks the bound document's pre-bind tree once, before the dispatcher
//!   is installed (pre-bind nodes never produced a [`MutationEvent`]).
//! - **Creation** ([`MutationEvent::SubtreeCreated`]): a clone or a fragment
//!   parse created a subtree. The spec's own point: WHATWG DOM §4.4 *clone a
//!   single node* step 2.6 and WHATWG HTML §13.2.6.1 *create an element for a
//!   token* step 25 append each attribute at the element's creation. The
//!   attributes are baked into the `Attributes` component, with no
//!   `AttributeChange`, so the arm walks the created subtree.
//! - **Insert** ([`MutationEvent::Insert`]): processes what neither a creation
//!   event nor the bind reached. WHATWG HTML defines no event-handler
//!   *insertion steps* (the hook that WHATWG DOM §4.2.3 Mutation algorithms'
//!   *insert* runs); the arm is an
//!   interim mechanism recorded by slot
//!   `#11-eh-attrs-creation-time-call-sites`. It walks the inserted subtree
//!   itself: `Insert` fires per inserted node (no descendants slice —
//!   unlike `Remove`).
//! - **First handler write** — the [`MutationEvent::AttributeChange`]
//!   arm (dynamic `setAttribute` / `removeAttribute`, fired at the
//!   `EcsDom::set_attribute` chokepoint) and the VM's IDL setters first
//!   process the element's creation-time attributes
//!   (`process_before_handler_write`).
//!
//! Window-delegating `<body>` / `<frameset>` pairs are delivered at bind and
//! creation, never at insertion or at the first write. Every delivery goes to
//! [`determine_event_handler_target`](crate::determine_event_handler_target)'s
//! result.
//!
//! # Layering
//!
//! Engine-independent: records the *uncompiled* source string into the
//! [`EventListeners`](crate::EventListeners) component's
//! [`ListenerKind::EventHandler`](crate::ListenerKind::EventHandler)
//! entry (`set_uncompiled`); it never compiles (no VM / `NativeContext`
//! access — `MutationDispatcher::dispatch` receives only `EcsDom`).
//! Compilation is lazy, performed VM-side at first read / dispatch
//! (WHATWG HTML §8.1.8.1 "get the current value"). This consumer is
//! placed in `elidex-script-session` (not `elidex-dom-api`/`elidex-form`
//! like the other consumers) by **write-locality**: [`EventListeners`](crate::EventListeners)
//! is defined here, and hosting the consumer in `elidex-form` would
//! introduce a new `elidex-form → elidex-script-session` dependency
//! edge. It is the first `MutationDispatcher` impl in this crate.

use crate::ListenerId;
use elidex_ecs::{EcsDom, Entity, MutationEvent};
use std::sync::{Arc, Mutex};

use crate::event_handler_processing::{
    clear_inline_handler, determine_event_handler_target, event_handler_content_attribute_row,
    process_before_handler_write, process_bound_document, process_created_subtree,
    process_handler_content_attributes, set_inline_handler, ActiveDocument, ProcessingTiming,
};

/// Which mixin / interface an event-handler IDL attribute belongs to
/// (WHATWG HTML §8.1.8.2 / §8.1.8.2.1). Drives VM-side prototype
/// installation (`elidex-js`) — kept in the engine-independent crate so
/// the attribute name list has a single source of truth shared by inline
/// detection (here) and IDL accessor install (VM-side).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HandlerScope {
    /// `GlobalEventHandlers` — Element + Document + Window.
    Global,
    /// `DocumentAndElementEventHandlers` — Document + Element.
    DocumentElement,
    /// `WindowEventHandlers` — Window (+ HTMLBodyElement delegation).
    Window,
    /// Document partial interface only (`onreadystatechange` etc.).
    DocumentOnly,
}

/// Canonical event-handler IDL attribute table (WHATWG HTML §8.1.8.2.1).
/// Event type = attribute name without the leading `on` (uniform across
/// the whole table — `onclick` → `click`, `onbeforeunload` →
/// `beforeunload`, etc.). Single SoT: inline detection (this module) and
/// VM-side accessor install both consume this list.
pub const EVENT_HANDLER_ATTRS: &[(&str, HandlerScope)] = &[
    // GlobalEventHandlers
    ("onabort", HandlerScope::Global),
    ("onauxclick", HandlerScope::Global),
    ("onbeforeinput", HandlerScope::Global),
    ("onbeforematch", HandlerScope::Global),
    ("onbeforetoggle", HandlerScope::Global),
    ("onblur", HandlerScope::Global),
    ("oncancel", HandlerScope::Global),
    ("oncanplay", HandlerScope::Global),
    ("oncanplaythrough", HandlerScope::Global),
    ("onchange", HandlerScope::Global),
    ("onclick", HandlerScope::Global),
    ("onclose", HandlerScope::Global),
    ("oncontextlost", HandlerScope::Global),
    ("oncontextmenu", HandlerScope::Global),
    ("oncontextrestored", HandlerScope::Global),
    ("oncuechange", HandlerScope::Global),
    ("ondblclick", HandlerScope::Global),
    ("ondrag", HandlerScope::Global),
    ("ondragend", HandlerScope::Global),
    ("ondragenter", HandlerScope::Global),
    ("ondragleave", HandlerScope::Global),
    ("ondragover", HandlerScope::Global),
    ("ondragstart", HandlerScope::Global),
    ("ondrop", HandlerScope::Global),
    ("ondurationchange", HandlerScope::Global),
    ("onemptied", HandlerScope::Global),
    ("onended", HandlerScope::Global),
    ("onerror", HandlerScope::Global),
    ("onfocus", HandlerScope::Global),
    ("onformdata", HandlerScope::Global),
    ("ongotpointercapture", HandlerScope::Global),
    ("oninput", HandlerScope::Global),
    ("oninvalid", HandlerScope::Global),
    ("onkeydown", HandlerScope::Global),
    ("onkeypress", HandlerScope::Global),
    ("onkeyup", HandlerScope::Global),
    ("onload", HandlerScope::Global),
    ("onloadeddata", HandlerScope::Global),
    ("onloadedmetadata", HandlerScope::Global),
    ("onloadstart", HandlerScope::Global),
    ("onlostpointercapture", HandlerScope::Global),
    ("onmousedown", HandlerScope::Global),
    ("onmouseenter", HandlerScope::Global),
    ("onmouseleave", HandlerScope::Global),
    ("onmousemove", HandlerScope::Global),
    ("onmouseout", HandlerScope::Global),
    ("onmouseover", HandlerScope::Global),
    ("onmouseup", HandlerScope::Global),
    ("onpause", HandlerScope::Global),
    ("onplay", HandlerScope::Global),
    ("onplaying", HandlerScope::Global),
    ("onpointercancel", HandlerScope::Global),
    ("onpointerdown", HandlerScope::Global),
    ("onpointerenter", HandlerScope::Global),
    ("onpointerleave", HandlerScope::Global),
    ("onpointermove", HandlerScope::Global),
    ("onpointerout", HandlerScope::Global),
    ("onpointerover", HandlerScope::Global),
    ("onpointerup", HandlerScope::Global),
    ("onprogress", HandlerScope::Global),
    ("onratechange", HandlerScope::Global),
    ("onreset", HandlerScope::Global),
    ("onresize", HandlerScope::Global),
    ("onscroll", HandlerScope::Global),
    ("onscrollend", HandlerScope::Global),
    ("onsecuritypolicyviolation", HandlerScope::Global),
    ("onseeked", HandlerScope::Global),
    ("onseeking", HandlerScope::Global),
    ("onselect", HandlerScope::Global),
    ("onslotchange", HandlerScope::Global),
    ("onstalled", HandlerScope::Global),
    ("onsubmit", HandlerScope::Global),
    ("onsuspend", HandlerScope::Global),
    ("ontimeupdate", HandlerScope::Global),
    ("ontoggle", HandlerScope::Global),
    ("ontransitioncancel", HandlerScope::Global),
    ("ontransitionend", HandlerScope::Global),
    ("ontransitionrun", HandlerScope::Global),
    ("ontransitionstart", HandlerScope::Global),
    ("onvolumechange", HandlerScope::Global),
    ("onwaiting", HandlerScope::Global),
    ("onwheel", HandlerScope::Global),
    // DocumentAndElementEventHandlers
    ("oncopy", HandlerScope::DocumentElement),
    ("oncut", HandlerScope::DocumentElement),
    ("onpaste", HandlerScope::DocumentElement),
    // WindowEventHandlers (Window + HTMLBodyElement delegation)
    ("onafterprint", HandlerScope::Window),
    ("onbeforeprint", HandlerScope::Window),
    ("onbeforeunload", HandlerScope::Window),
    ("onhashchange", HandlerScope::Window),
    ("onlanguagechange", HandlerScope::Window),
    ("onmessage", HandlerScope::Window),
    ("onmessageerror", HandlerScope::Window),
    ("onoffline", HandlerScope::Window),
    ("ononline", HandlerScope::Window),
    ("onpagehide", HandlerScope::Window),
    ("onpagereveal", HandlerScope::Window),
    ("onpageshow", HandlerScope::Window),
    ("onpageswap", HandlerScope::Window),
    ("onpopstate", HandlerScope::Window),
    ("onrejectionhandled", HandlerScope::Window),
    ("onstorage", HandlerScope::Window),
    ("onunhandledrejection", HandlerScope::Window),
    ("onunload", HandlerScope::Window),
    // Document partial interface
    ("onreadystatechange", HandlerScope::DocumentOnly),
    ("onvisibilitychange", HandlerScope::DocumentOnly),
];

/// Event-handler IDL attributes of `DedicatedWorkerGlobalScope` itself
/// (WHATWG HTML §10.2.1.2). That interface is `[Global]`, so they are own
/// properties of the global object (Web IDL §3.8). Each entry also appears in
/// [`EVENT_HANDLER_ATTRS`], so [`event_handler_attr_event_type`] resolves it.
pub const DEDICATED_WORKER_EVENT_HANDLER_ATTRS: &[&str] = &["onmessage", "onmessageerror"];

/// Event-handler IDL attributes of `WorkerGlobalScope` (WHATWG HTML
/// §10.2.1.1), which is not `[Global]`, so they are on the scope prototype.
/// Disjoint from the `HandlerScope`-keyed [`EVENT_HANDLER_ATTRS`] table because
/// the worker set is a hand-picked subset that overlaps the `Window` / `Global`
/// scopes (single-scope rows cannot be dual-tagged); every entry also appears
/// in it.
pub const WORKER_EVENT_HANDLER_ATTRS: &[&str] = &[
    "onerror",
    "onlanguagechange",
    "onoffline",
    "ononline",
    "onrejectionhandled",
    "onunhandledrejection",
];

/// Event-handler IDL attributes exposed on the main-side `Worker` object (the
/// parent's handle): `onerror` from the AbstractWorker mixin (WHATWG HTML
/// §10.2.6.1) plus `onmessage` / `onmessageerror` from the dedicated `Worker`
/// interface (§10.2.6.3). Kept here as the single source of
/// truth so the VM-side install reads one list; every entry also appears in
/// [`EVENT_HANDLER_ATTRS`], so [`event_handler_attr_event_type`] resolves each.
pub const WORKER_OBJECT_EVENT_HANDLER_ATTRS: &[&str] = &["onmessage", "onmessageerror", "onerror"];

/// If `name` is a name in the event handler table (whether it is a content
/// attribute *of an element* is `event_handler_content_attribute_row`'s
/// question), return its
/// event type (the name with the leading `on` stripped). Linear scan —
/// only on attribute mutations / element inserts, not a hot path.
#[must_use]
pub fn event_handler_attr_event_type(name: &str) -> Option<&str> {
    if EVENT_HANDLER_ATTRS.iter().any(|(attr, _)| *attr == name) {
        // Every entry's event type is the name minus "on".
        Some(&name[2..])
    } else {
        None
    }
}

/// The spec level of the **Web Storage family** — the SINGLE classification
/// source every Web Storage install seam reads (Codex R7).
///
/// The family spans several install surfaces — the `localStorage` /
/// `sessionStorage` accessors (`window.rs`), the `Storage` / `StorageEvent`
/// globals (`register_globals`), and the `window.onstorage` handler attribute
/// (via [`event_handler_attr_spec_level`]). Routing them all through this one
/// source means the family is demoted by **one edit** rather than N independent
/// `Modern` literals that must be flipped in lockstep (a missed one would leave a
/// split surface — `StorageEvent` without `localStorage`, accessors without the
/// constructors). A1 was [`Modern`](elidex_plugin::WebApiSpecLevel::Modern)
/// (installed in every mode — no behavior change); **A2 demotes the family to
/// [`Legacy`](elidex_plugin::WebApiSpecLevel::Legacy) here, in one place** (HTML
/// §12.2): under `BrowserCompat` (the only production mode) `Legacy` still
/// installs — byte-identical Window surface — while `BrowserCore` / `App`
/// (test-only until the async core lands) and any `compat-webapi`-off build drop
/// the whole family together.
///
/// One non-install surface is **out of A2's scope**: incoming `StorageEvent`
/// *delivery* (the shell broadcasts `BrowserToContent::StorageEvent` with no
/// `EngineMode` metadata). Suppressing delivery for a Web-Storage-excluded session
/// needs per-session mode plumbing the shell does not have yet: the content-side
/// dispatch has no mode awareness, so delivery to a Web-Storage-excluded session is
/// not suppressed. It is unreachable today, because no production session selects an
/// excluded mode (`BrowserCompat` is the only one). The fix is per-session mode
/// plumbing, owned by the S5 umbrella §6 mode-plumbing cohort together with
/// `#11-enginemode-full-session-threading`; the defect is deferred to slot
/// `#11-storage-event-mode-aware-delivery`. The
/// `window.onstorage` *handler-attr install* (via [`event_handler_attr_spec_level`])
/// IS gated here — the page cannot observe the event in an excluded mode regardless.
#[must_use]
pub fn web_storage_spec_level() -> elidex_plugin::WebApiSpecLevel {
    elidex_plugin::WebApiSpecLevel::Legacy
}

/// The spec level of `document.cookie` — the single classification source for the
/// cookie surface (single install surface, but kept a source for uniformity so
/// no demotable family is gated by a bare literal). A1 was `Modern`; **A3 demotes
/// it to [`Legacy`](elidex_plugin::WebApiSpecLevel::Legacy) here, in one place**
/// (HTML §3.1.4): under `BrowserCompat` (the only production mode) `Legacy` still
/// installs — byte-identical `document.cookie` accessor — while `BrowserCore` /
/// `App` (test-only until the async core lands) and any `compat-webapi`-off build
/// drop the JS accessor together.
///
/// This gates only the `document.cookie` **JS glue** — never the underlying
/// `CookieJar`, which is shared cross-cutting browsing-context state (CLAUDE.md
/// side-store exception (b)) that HTTP cookie handling and
/// `navigator.cookieEnabled` both read in every mode. So a `BrowserCore` / `App`
/// session still processes HTTP cookies (and reports `cookieEnabled === true`)
/// while the `document.cookie` script accessor is hidden — the demotion is of the
/// *script-reachable* surface, not the cookie store.
#[must_use]
pub fn document_cookie_spec_level() -> elidex_plugin::WebApiSpecLevel {
    elidex_plugin::WebApiSpecLevel::Legacy
}

/// The spec level of the **live-collection family** — the SINGLE classification
/// source every live-collection install seam reads (Codex R7).
///
/// The family spans many surfaces: the `Document` getters
/// `getElementsByTagName` / `getElementsByClassName` / `getElementsByName`
/// (DOM §4.5 / HTML §3.1.7), the `forms` / `images` / `links` accessors, the
/// ParentNode `children` mixin, plus `Element.prototype` getters / `table.rows` /
/// `select.options` in sibling files. Routing them all through this one source
/// makes the family a **one-edit demotion**. A1 = [`Living`](elidex_plugin::DomSpecLevel::Living)
/// (installs in every mode); **B0/B1 flip this to
/// [`Legacy`](elidex_plugin::DomSpecLevel::Legacy) here, in one place** (design
/// §12.1.2). A1 wires the `Document` getters as the representative seam; the
/// **full surface sweep** (`forms`/`images`/`links`/`children` + the cross-file
/// surfaces) is B0's classification work (A0 §5 B0 row), routed through this same
/// source — not a new gate.
#[must_use]
pub fn live_collection_spec_level() -> elidex_plugin::DomSpecLevel {
    elidex_plugin::DomSpecLevel::Living
}

/// The Web-API spec level of an event-handler IDL attribute — seam-3 of the A1
/// Web-API core/compat gate (the VM's `install_handler_attr_family` loop gates
/// each row by `installs(level)`).
///
/// **Total over [`EVENT_HANDLER_ATTRS`]** (sibling of
/// [`event_handler_attr_event_type`]): every attr — known or not — maps to a
/// level, so a future row added to the family table can never silently
/// mis-classify. `"onstorage"` reads [`web_storage_spec_level`] (it fires
/// `StorageEvent`, part of the Web Storage surface, HTML §12.2.4), so it is
/// withheld together with the rest of that family when A2 flips the one source;
/// every other attr is [`Modern`](elidex_plugin::WebApiSpecLevel::Modern). In A1
/// the source is `Modern`, so this installs in every mode (no behavior change).
#[must_use]
pub fn event_handler_attr_spec_level(name: &str) -> elidex_plugin::WebApiSpecLevel {
    match name {
        // `window.onstorage` is part of the Web Storage family — tie it to the
        // family's single source so A2's one flip hides it too.
        "onstorage" => web_storage_spec_level(),
        // Every other handler attr is Modern (total default — no silent
        // mis-classification when the family table grows).
        _ => elidex_plugin::WebApiSpecLevel::Modern,
    }
}

/// Engine half of the bind-time pair. The consumer can remove an ECS
/// listener synchronously, but only the engine owns its JS value.
#[derive(Default)]
pub struct HandlerRemovals(Arc<Mutex<Vec<ListenerId>>>);

impl HandlerRemovals {
    /// Take removed IDs without holding a lock while retiring engine roots.
    pub fn take(&mut self) -> Vec<ListenerId> {
        std::mem::take(&mut *self.0.lock().expect("handler removals mutex poisoned"))
    }
}

/// Inline event-handler content-attribute consumer. Per-entity handler state lives
/// in the [`EventListeners`](crate::EventListeners) ECS component; the consumer carries removal notices, the
/// session's [`SpecLevelPolicy`](elidex_plugin::SpecLevelPolicy) and the binding's
/// [`ActiveDocument`] (`None` for a worker), both immutable, set at construction.
///
/// The policy gates the **content-attribute** install seam by the SAME Web-API
/// core/compat policy as the **IDL accessor** seam (`install_handler_attr_family`,
/// VM-side): a `Legacy` handler attr — today only `onstorage`, tied to
/// [`web_storage_spec_level`] — is withheld in `BrowserCore`/`App` so the surface is
/// **absent together**. Without this, a `<body onstorage="…">` content attribute (or
/// `setAttribute('onstorage', …)`) would re-wire `window.onstorage` after the IDL
/// accessor was excluded, leaving a split surface (A2). `Default` =
/// [`BrowserCompat`](elidex_plugin::EngineMode::BrowserCompat) → installs everything,
/// so an unconfigured caller (no `with_policy`) wires every handler attr exactly as
/// before this change.
#[derive(Default)]
pub struct EventHandlerAttributeConsumer {
    removed: Option<Arc<Mutex<Vec<ListenerId>>>>,
    policy: elidex_plugin::SpecLevelPolicy,
    active: Option<ActiveDocument>,
}

impl EventHandlerAttributeConsumer {
    /// Construct a consumer that gates handler-attr wiring by `policy` — the session's
    /// engine-wide [`SpecLevelPolicy`](elidex_plugin::SpecLevelPolicy) derived from its
    /// [`EngineMode`](elidex_plugin::EngineMode) (VM-side, at construction) — and
    /// targets handlers by the binding's `active` document.
    #[must_use]
    pub fn with_policy(
        policy: elidex_plugin::SpecLevelPolicy,
        active: Option<ActiveDocument>,
    ) -> Self {
        Self {
            policy,
            active,
            removed: None,
        }
    }

    /// Pair a binding's consumer with the engine that owns the handler values.
    #[must_use]
    pub fn new_pair(
        policy: elidex_plugin::SpecLevelPolicy,
        active: Option<ActiveDocument>,
    ) -> (HandlerRemovals, Self) {
        let removals = HandlerRemovals::default();
        let consumer = Self {
            policy,
            active,
            removed: Some(Arc::clone(&removals.0)),
        };
        (removals, consumer)
    }

    /// Bind pass over the bound `document`'s shadow-including tree and the
    /// template contents in it, nested ones included (umbrella
    /// D-5 / D-11). Realises WHATWG HTML §13.2.6.1 Creating and inserting
    /// nodes, *create an element for a token* step 25 (the parser appended
    /// the attributes before any bind) and §8.1.8.1 Event handlers, *synchronize
    /// event handlers*; running them at the first bind instead of at creation has
    /// no spec step — it is an elidex mechanism (D-5). Called by
    /// `ConsumerDispatcher::initialize_consumers` before the dispatcher is
    /// installed.
    ///
    /// Keyed on, and marked on, the bound `document` (not `document_root()`);
    /// a document already marked [`PreBindHandlerAttrsProcessed`](crate::PreBindHandlerAttrsProcessed)
    /// is not walked again.
    pub fn initialize_from_tree(&mut self, dom: &mut EcsDom, document: Entity) {
        process_bound_document(dom, document, self.policy, self.active);
    }

    /// Dispatch entry invoked by the binding-layer composer.
    pub fn handle(&mut self, event: &MutationEvent<'_>, dom: &mut EcsDom) {
        match *event {
            MutationEvent::AttributeChange {
                node,
                name,
                old_value,
                new_value,
            } => {
                // Only scalar names can match the HTML event handler table.
                if let Some(name) = name.as_scalar() {
                    handle_attribute_change(self, node, name, old_value, new_value, dom);
                }
            }
            MutationEvent::Insert { node, .. } => {
                handle_insert(self.policy, node, dom, self.active);
            }
            MutationEvent::SubtreeCreated { root, cause } => {
                process_created_subtree(dom, root, cause, self.policy, self.active);
            }
            _ => {}
        }
    }
}

/// Dynamic `setAttribute` / `removeAttribute`: the attribute change steps (WHATWG
/// HTML §2.1.4 DOM trees, step 12), which run *synchronize event handlers* (HTML
/// §8.1.8.1 Event handlers) steps 1–3, 8 and 9. Its step 4 (CSP) is not
/// modelled.
fn handle_attribute_change(
    consumer: &EventHandlerAttributeConsumer,
    node: Entity,
    name: &str,
    old_value: Option<&elidex_plugin::DomString>,
    new_value: Option<&elidex_plugin::DomString>,
    dom: &mut EcsDom,
) {
    let policy = consumer.policy;
    let active = consumer.active;
    // Attribute change steps step 12 (WHATWG HTML §2.1.4 DOM trees): a name
    // that is not an event handler content attribute of
    // `node` returns, with no set and no clear, before the policy filter.
    // Step 1 is not realised (no attribute namespace is modelled;
    // slot `#11-attribute-namespace-model`).
    let Some((event_type, _)) = event_handler_content_attribute_row(dom, node, name) else {
        return;
    };
    // A2: gate the content-attribute install seam by the same source as the IDL seam.
    // A `Legacy` handler attr (`onstorage`) excluded in `BrowserCore`/`App` must not be
    // wired here either — else the content-attribute path re-exposes `window.onstorage`
    // after the IDL accessor was withheld (split surface). Skipping covers both the set
    // (no wire) and the remove (nothing was wired to clear).
    if !policy.installs(event_handler_attr_spec_level(name)) {
        return;
    }
    // *Synchronize event handlers* steps 1–2: a null target, no set and no clear.
    let Some(target) = determine_event_handler_target(dom, node, name, active) else {
        return;
    };
    // D-4 / D-8: the first handler write on an unprocessed element processes
    // its creation-time handler attributes first (restricted; see the entry).
    process_before_handler_write(dom, node, name, policy, active);
    match new_value {
        Some(src) => set_inline_handler(target, event_type, src.clone(), dom),
        // An absent content attribute cannot clear an IDL-only value.
        None if old_value.is_some() => {
            let id = clear_inline_handler(target, event_type, dom);
            if let (Some(id), Some(removed)) = (id, &consumer.removed) {
                removed
                    .lock()
                    .expect("handler removals mutex poisoned")
                    .push(id);
            }
        }
        None => {}
    }
}

/// Insertion of elements that no creation event reached. WHATWG HTML defines no
/// event-handler *insertion steps* (the hook that WHATWG DOM §4.2.3 Mutation
/// algorithms' *insert* runs): this arm is an
/// elidex mechanism, recorded by slot `#11-eh-attrs-creation-time-call-sites`.
/// `Insert` fires per inserted root only (no descendants slice), and
/// [`EcsDom::traverse_descendants`] excludes the root, so process the
/// inserted `node` itself plus every descendant.
fn handle_insert(
    policy: elidex_plugin::SpecLevelPolicy,
    node: Entity,
    dom: &mut EcsDom,
    active: Option<ActiveDocument>,
) {
    // Collect the walk set first (closure captures only the Vec), then
    // process each entity: a write touches only `EventListeners` and the
    // entity's own marker, which no later read in this arm reads.
    let mut entities: Vec<Entity> = vec![node];
    dom.traverse_descendants(node, |descendant| {
        entities.push(descendant);
        true
    });
    for entity in entities {
        process_handler_content_attributes(
            dom,
            entity,
            policy,
            ProcessingTiming::Insertion,
            active,
        );
    }
}

#[cfg(test)]
mod spec_level_tests {
    use super::{
        document_cookie_spec_level, event_handler_attr_spec_level, live_collection_spec_level,
        web_storage_spec_level, EVENT_HANDLER_ATTRS,
    };
    use elidex_plugin::{DomSpecLevel, WebApiSpecLevel};

    #[test]
    fn family_classification_sources() {
        // Each family's single classification source. A2 demoted Web Storage and
        // A3 demoted `document.cookie` to `Legacy` (HTML §12.2 / §3.1.4) — both now
        // install only under `BrowserCompat`. The live-collection family (B0/B1)
        // remains un-demoted; this assertion is the canary that catches an
        // accidental early demotion before that PR lands.
        assert_eq!(web_storage_spec_level(), WebApiSpecLevel::Legacy);
        assert_eq!(document_cookie_spec_level(), WebApiSpecLevel::Legacy);
        assert_eq!(live_collection_spec_level(), DomSpecLevel::Living);
    }

    #[test]
    fn onstorage_is_tied_to_the_web_storage_source() {
        // `window.onstorage` is part of the Web Storage family, so it MUST read the
        // family's single source — otherwise A2's one flip would hide the
        // accessors / `Storage` / `StorageEvent` but leave `onstorage` exposed
        // (Codex R7). This binds them so the tie cannot silently break.
        assert_eq!(
            event_handler_attr_spec_level("onstorage"),
            web_storage_spec_level()
        );
    }

    #[test]
    fn spec_level_is_total_over_the_handler_attr_table() {
        // Sibling of `event_handler_attr_event_type`'s totality: every row of
        // `EVENT_HANDLER_ATTRS` resolves to a level (no panic / no fall-through to
        // an unintended default), and only `onstorage` is non-Modern-by-source.
        for (attr, _scope) in EVENT_HANDLER_ATTRS {
            let level = event_handler_attr_spec_level(attr);
            if *attr == "onstorage" {
                assert_eq!(level, web_storage_spec_level());
            } else {
                assert_eq!(level, WebApiSpecLevel::Modern, "{attr} must be Modern");
            }
        }
    }

    // A2 regression (Codex R1 P2): the content-attribute install seam must honor the
    // same policy as the IDL seam, so `onstorage` is NOT wired in `BrowserCore`/`App`.
    // Without the gate, `<body onstorage=…>` / `setAttribute('onstorage', …)` would
    // re-expose `window.onstorage` after the IDL accessor was excluded (split surface).
    #[test]
    fn onstorage_content_attribute_gated_by_policy() {
        use super::{ActiveDocument, EventHandlerAttributeConsumer};
        use crate::EventListeners;
        use elidex_ecs::{Attributes, EcsDom, MutationEvent};
        use elidex_plugin::EngineMode;

        fn wires_onstorage(policy: elidex_plugin::SpecLevelPolicy) -> bool {
            let mut dom = EcsDom::new();
            let document = dom.create_document_root();
            let window = dom.create_window_root();
            // A `body`: `onstorage` is a WindowEventHandlers name, an event handler
            // content attribute of body and frameset only (T3-a, HTML §8.1.8.2),
            // whose target is the Window.
            let owner = dom.node_document_for_new_nodes(document);
            let el = dom.create_element_with_owner("body", Attributes::default(), owner);
            let mut consumer = EventHandlerAttributeConsumer::with_policy(
                policy,
                Some(ActiveDocument { document, window }),
            );
            consumer.handle(
                &MutationEvent::AttributeChange {
                    node: el,
                    name: &"onstorage".into(),
                    old_value: None,
                    new_value: Some(&"globalThis.hit = 1".into()),
                },
                &mut dom,
            );
            dom.world()
                .get::<&EventListeners>(window)
                .is_ok_and(|l| l.find_event_handler("storage").is_some())
        }

        // BrowserCompat installs Legacy → onstorage IS wired (positive control,
        // byte-identical to the pre-A2 behavior).
        assert!(
            wires_onstorage(EngineMode::BrowserCompat.spec_level_policy()),
            "BrowserCompat must wire onstorage content attribute"
        );
        // BrowserCore / App exclude Legacy → onstorage NOT wired (the A2 fix).
        for mode in [EngineMode::BrowserCore, EngineMode::App] {
            assert!(
                !wires_onstorage(mode.spec_level_policy()),
                "{mode:?}: onstorage content attribute must NOT be wired (Legacy excluded)"
            );
        }
    }
}
