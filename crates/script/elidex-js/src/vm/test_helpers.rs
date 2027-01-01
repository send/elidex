//! Shared test & benchmark helpers for engine-backed VM scenarios.
//!
//! These helpers consolidate the `install_host_data` + [`Vm::bind`]
//! boilerplate together with common element-wrapper and event-construction
//! patterns that were previously duplicated across several
//! `vm::tests::*` modules and `benches/event_dispatch.rs`.
//!
//! The module is published as `#[doc(hidden)] pub` under the `engine`
//! feature so that:
//!
//! 1. The bench crate (`benches/event_dispatch.rs`, which runs in a
//!    separate compilation unit and therefore cannot see `#[cfg(test)]`
//!    items) can reuse them.
//! 2. Library consumers do not see them in rustdoc output.
//!
//! Not part of the stable public API — do not rely on these from
//! downstream crates.

#![cfg(feature = "engine")]

use elidex_ecs::{Attributes, EcsDom, Entity};
use elidex_plugin::{EventPayload, EventPhase, LayoutBox, Rect};
use elidex_script_session::event_dispatch::DispatchEvent;
use elidex_script_session::{EventListeners, SessionCore};
#[cfg(test)]
use elidex_script_session::{NavigationRequest, WindowOpenIntent};

use super::host_data::HostData;
use super::value::JsValue;
use super::Vm;

/// Ensure `vm` has a [`HostData`] installed, then bind it against the
/// given `session` / `dom` / `document`.
///
/// Idempotent with respect to `HostData`: fresh VMs get a new
/// `HostData::new()` installed, and VMs that were previously bound and
/// then unbound reuse the existing `HostData` (preserving
/// `wrapper_cache` / `listener_store` — this mirrors how identity is
/// expected to persist across `bind` → `unbind` → `bind` cycles, see
/// `tests_document_global::document_identity_is_stable_across_rebinds`).
/// Calling [`Vm::install_host_data`] unconditionally would panic on
/// that second bind — the guard below is what makes the helper safe to
/// reuse across cycles.
///
/// # Safety
///
/// The raw pointers derived from `session` and `dom` outlive this
/// call.  The caller must keep both allocations live and non-aliased
/// until [`Vm::unbind`] is invoked.  This mirrors [`Vm::bind`] directly.
#[allow(unsafe_code)]
pub unsafe fn bind_vm(vm: &mut Vm, session: &mut SessionCore, dom: &mut EcsDom, document: Entity) {
    if vm.host_data().is_none() {
        vm.install_host_data(HostData::new());
    }
    unsafe {
        vm.bind(
            std::ptr::from_mut(session),
            std::ptr::from_mut(dom),
            document,
        );
    }
}

/// Create an element of the given `tag`, bind `vm` against
/// `session` / `dom` / `doc`, install the wrapper as `globalThis.el`,
/// and return the underlying entity.
///
/// Convenience for listener-integration tests that want a ready-to-use
/// `el` handle in JavaScript plus the Rust-side entity for direct DOM
/// inspection (`listeners_on`, etc).
///
/// # Safety
///
/// Inherits the full safety contract of [`bind_vm`] (to which this
/// function delegates): the raw pointers derived from `session` and
/// `dom` outlive this call, and the caller must keep both allocations
/// live and non-aliased — no outstanding Rust references to either —
/// until [`Vm::unbind`] is invoked.  Exposing this as a safe `fn`
/// would allow UB from purely safe code (e.g. resuming use of
/// `session` / `dom` while the VM still holds raw pointers into them).
#[allow(unsafe_code)]
pub unsafe fn setup_with_element(
    vm: &mut Vm,
    session: &mut SessionCore,
    dom: &mut EcsDom,
    doc: Entity,
    tag: &str,
) -> Entity {
    let owner = dom.node_document_for_new_nodes(doc);
    let el = dom.create_element_with_owner(tag, Attributes::default(), owner);
    // SAFETY: forwarded from the caller — `bind_vm`'s contract is
    // identical to our own, and the two are documented together.
    unsafe {
        bind_vm(vm, session, dom, doc);
    }
    let wrapper_id = vm.inner.create_element_wrapper(el);
    vm.set_global("el", JsValue::Object(wrapper_id));
    el
}

/// Build a connected page under `doc` — `doc` → `html` → `body` → `div` —
/// with no handler attributes, **before** binding (the pre-bind shape), then
/// bind `vm` and install the `<div>` wrapper as `globalThis.el`. Returns the
/// `<div>` entity.
///
/// Unlike [`setup_with_element`], whose `el` is detached, `el` here is
/// connected, so insertions into it reach the live, bound document.
/// Test support: no spec step.
///
/// # Safety
///
/// Inherits the full safety contract of [`bind_vm`]: the caller must keep
/// `session` and `dom` live and non-aliased until [`Vm::unbind`].
#[allow(unsafe_code)]
pub unsafe fn setup_page(
    vm: &mut Vm,
    session: &mut SessionCore,
    dom: &mut EcsDom,
    doc: Entity,
) -> Entity {
    let owner = dom.node_document_for_new_nodes(doc);
    let html = dom.create_element_with_owner("html", Attributes::default(), owner);
    let body = dom.create_element_with_owner("body", Attributes::default(), owner);
    let el = dom.create_element_with_owner("div", Attributes::default(), owner);
    assert!(dom.append_child(doc, html), "setup_page: append html");
    assert!(dom.append_child(html, body), "setup_page: append body");
    assert!(dom.append_child(body, el), "setup_page: append div");
    // SAFETY: forwarded from the caller (same contract as `bind_vm`).
    unsafe {
        bind_vm(vm, session, dom, doc);
    }
    let wrapper_id = vm.inner.create_element_wrapper(el);
    vm.set_global("el", JsValue::Object(wrapper_id));
    el
}

/// Run `body` against a fresh VM bound by `setup` (one VM, session and DOM per
/// call; `setup` gets the fresh `Vm`, `SessionCore`, `EcsDom` and document root).
///
/// RAII guard that unbinds the VM on drop — including during a panic unwind,
/// so `session` / `dom` are never dropped while the VM still holds raw
/// pointers into them (upholds [`Vm::bind`]'s safety contract even when a
/// test assertion panics inside `body`). `session` / `dom` are declared
/// **before** the VM so that, on unwind, the guard (dropped first) unbinds
/// before they are dropped: [`Vm::bind`] stores raw pointers into them, so
/// they MUST stay live and non-aliased until `unbind`.
#[cfg(test)]
pub(crate) fn with_bound_vm(
    setup: impl FnOnce(&mut Vm, &mut SessionCore, &mut EcsDom, Entity),
    body: impl FnOnce(&mut Vm),
) {
    struct BoundVm(Vm);
    impl Drop for BoundVm {
        fn drop(&mut self) {
            self.0.unbind();
        }
    }
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let mut vm = Vm::new();
    setup(&mut vm, &mut session, &mut dom, doc);
    let mut guard = BoundVm(vm);
    body(&mut guard.0);
    // `guard` drops here (or on unwind), unbinding before `dom` / `session`.
}

/// Run `body` in a VM whose bound document is at `url` and completely loaded.
#[cfg(test)]
pub(crate) fn with_loaded_document_at<R>(url: &str, body: impl FnOnce(&mut Vm) -> R) -> R {
    let mut result = None;
    with_bound_vm(
        |vm, session, dom, doc| {
            dom.finish_loading_fixture(doc);
            #[allow(unsafe_code)]
            // SAFETY: `with_bound_vm` keeps `session` / `dom` live until its guard
            // unbinds, and nothing touches them through a Rust reference meanwhile.
            unsafe {
                bind_vm(vm, session, dom, doc);
            }
        },
        |vm| {
            vm.inner
                .navigation
                .set_current_url(Some(url::Url::parse(url).unwrap()));
            result = Some(body(vm));
        },
    );
    result.expect("`with_bound_vm` runs the body")
}

/// What the scripts of the bound document asked of the owner of its navigable.
#[cfg(test)]
#[derive(Debug)]
pub(crate) struct TakenRequests {
    pub(crate) navigation: Option<NavigationRequest>,
    /// Popups and named opens, in call order.
    pub(crate) opens: Vec<WindowOpenIntent>,
}

#[cfg(test)]
impl TakenRequests {
    pub(crate) fn is_empty(&self) -> bool {
        self.navigation.is_none() && self.opens.is_empty()
    }
}

/// Take every request of the bound document, as the owner of its navigable does.
#[cfg(test)]
pub(crate) fn take_requests(vm: &mut Vm) -> TakenRequests {
    let host = vm.host_data().expect("a bound VM");
    let document = host.document();
    TakenRequests {
        navigation: elidex_script_session::take_script_request(host.dom(), document),
        opens: elidex_script_session::take_window_opens(host.dom(), document),
    }
}

/// Take the navigation that script requested, and check that it opened nothing.
#[cfg(test)]
pub(crate) fn take_navigation(vm: &mut Vm) -> Option<NavigationRequest> {
    let requests = take_requests(vm);
    assert!(requests.opens.is_empty(), "{:?}", requests.opens);
    requests.navigation
}

/// Run `body` against a fresh VM bound to a [`setup_page`] page.
#[cfg(test)]
pub(crate) fn with_page(body: impl FnOnce(&mut Vm)) {
    with_bound_vm(
        |vm, session, dom, doc| {
            #[allow(unsafe_code)]
            // SAFETY: `with_bound_vm` keeps `session` / `dom` live until its guard
            // unbinds, and nothing touches them through a Rust reference after this
            // call returns (the closure's `&mut` borrows end here).
            unsafe {
                setup_page(vm, session, dom, doc);
            }
        },
        body,
    );
}

/// [`with_page`] plus two harness-built foreign `body` elements, exposed as the
/// globals `svgBody` (SVG namespace) and `mathBody` (MathML namespace), each
/// owned by the bound document and detached. No script can create a foreign
/// `body` (the HTML parser's foreign content breaks out at a `body` start tag,
/// HTML §13.2.6.5, and JS `createElementNS` is not VM-wired), so the cells that
/// need one take it from here. When `#11-vm-create-element-ns-missing` wires
/// `createElementNS`, those cells (T-21: T3-a memo §8.3 item 3; T-19: T3-b memo §8.3
/// item 1) take their script form. Test support: no spec step.
///
/// The elements are created **before** the VM is bound (the pre-bind shape of
/// `setup_page`): once bound, the VM holds raw pointers into `dom`, so writing
/// through `&mut EcsDom` afterwards would alias them (UB under Stacked
/// Borrows). After binding only the VM's own path (`create_element_wrapper`,
/// `set_global`) is used.
#[cfg(test)]
pub(crate) fn with_page_and_foreign_bodies(body: impl FnOnce(&mut Vm)) {
    with_bound_vm(
        |vm, session, dom, doc| {
            let owner = dom.node_document_for_new_nodes(doc);
            let foreign = [
                ("svgBody", elidex_ecs::Namespace::Svg),
                ("mathBody", elidex_ecs::Namespace::MathMl),
            ]
            .map(|(global, namespace)| {
                (
                    global,
                    dom.create_element_ns("body", namespace, Attributes::default(), owner),
                )
            });
            #[allow(unsafe_code)]
            // SAFETY: `with_bound_vm` keeps `session` / `dom` live until its guard
            // unbinds; every `&mut EcsDom` use (the foreign-body creation above)
            // precedes this bind, and afterwards `dom` is not touched through a Rust
            // reference — only through the VM (wrappers below), so no aliasing.
            unsafe {
                setup_page(vm, session, dom, doc);
            }
            for (global, e) in foreign {
                let wrapper = vm.inner.create_element_wrapper(e);
                vm.set_global(global, JsValue::Object(wrapper));
            }
        },
        body,
    );
}

/// `fn` (a counted IDL callable), two DOMParser documents with an empty body
/// (`dp`, `dp2`) and the result array `r`; the prelude of [`run`].
#[cfg(test)]
pub(crate) const PRELUDE: &str = "\
    globalThis.fnRan = 0; \
    globalThis.fn = function () { globalThis.fnRan++; }; \
    globalThis.dp = new DOMParser().parseFromString('<body></body>', 'text/html'); \
    globalThis.dp2 = new DOMParser().parseFromString('<body></body>', 'text/html'); \
    globalThis.r = [];";

/// Run [`PRELUDE`] and `script` (which pushes into `r`), return `r.join()`.
#[cfg(test)]
pub(crate) fn run(vm: &mut Vm, script: &str) -> String {
    vm.eval(PRELUDE).expect("prelude");
    vm.eval(script).expect("cell script");
    eval_str(vm, "r.join()")
}

/// Bind a VM to a page whose initial HTML is parsed by one parser tier
/// (`strict` = Tier-1, else the tolerant html5ever converter) before the bind,
/// run `prelude` (which defines the result array `r`) then `script` (which
/// pushes into `r`), return `r.join()`.
#[cfg(test)]
pub(crate) fn parsed_page_cell(strict: bool, html: &str, prelude: &str, script: &str) -> String {
    let mut out = String::new();
    with_bound_vm(
        |vm, session, dom, _doc| {
            let parsed = if strict {
                elidex_html_parser::parse_strict(
                    elidex_html_parser::ParseDocumentOptions::PAGE,
                    html,
                )
                .expect("conforming input parses strict")
            } else {
                elidex_html_parser::parse_html(elidex_html_parser::ParseDocumentOptions::PAGE, html)
            };
            // The parser builds its own World, which takes the fresh one's place.
            *dom = parsed.dom;
            #[allow(unsafe_code)]
            // SAFETY: `with_bound_vm` keeps `session` / `dom` live until its guard
            // unbinds, and nothing touches them through a Rust reference after this
            // call returns (the closure's `&mut` borrows end here).
            unsafe {
                bind_vm(vm, session, dom, parsed.document);
            }
        },
        |vm| {
            vm.eval(prelude).expect("prelude");
            vm.eval(script).expect("cell script");
            out = eval_str(vm, "r.join()");
        },
    );
    out
}

/// Resolve the `Entity` behind a `HostObject` wrapper value.
#[cfg(test)]
pub(crate) fn entity_of(vm: &Vm, value: JsValue) -> Entity {
    let JsValue::Object(id) = value else {
        panic!("value is not an object: {value:?}")
    };
    let super::value::ObjectKind::HostObject { entity_bits } = vm.inner.get_object(id).kind else {
        panic!("value is not a HostObject")
    };
    Entity::from_bits(entity_bits).expect("valid entity bits")
}

/// Build a minimal [`DispatchEvent`] whose `target == current_target ==
/// entity`, with `bubbles = false` and `phase = AtTarget`.
///
/// Used by `create_event_object` tests and the event-dispatch micro
/// benchmark where propagation / capturing is not under test.
pub fn make_event(
    event_type: &str,
    cancelable: bool,
    payload: EventPayload,
    entity: Entity,
) -> DispatchEvent {
    let mut ev = DispatchEvent::new(event_type, entity);
    ev.bubbles = false;
    ev.cancelable = cancelable;
    ev.payload = payload;
    ev.phase = EventPhase::AtTarget;
    ev.current_target = Some(entity);
    ev
}

/// Snapshot the [`EventListeners`] component for `entity` via the
/// VM's currently-bound `HostData`, returning an owned clone (or
/// [`EventListeners::default`] if the component is absent).
///
/// Taking the DOM through `vm.host_data().dom()` — rather than via an
/// external `&EcsDom` parameter — is deliberate: `HostData::bind`'s
/// safety contract forbids any Rust reference to `dom` / `session` for
/// the duration of the binding (raw-pointer / `&mut` aliasing is UB
/// under Stacked Borrows).  Routing the lookup through the bound
/// pointer keeps both the caller and this helper on the same side of
/// that contract.
///
/// # Panics
///
/// Panics if the VM has no `HostData` installed or is not currently
/// bound — both conditions indicate a test wiring bug (the snapshot
/// requires the bound `EcsDom`).
pub fn listeners_on(vm: &mut Vm, entity: Entity) -> EventListeners {
    let dom = vm
        .host_data()
        .expect("listeners_on: HostData must be installed (call bind_vm first)")
        .dom();
    match dom.world().get::<&EventListeners>(entity) {
        Ok(r) => (*r).clone(),
        Err(_) => EventListeners::default(),
    }
}

/// Replace any existing `LayoutBox` on `entity` (via the bound DOM)
/// with a content-only box sized to `content`.  Test helper for code
/// paths that drive deliver methods directly without running the full
/// layout pass — the observer pair (D-22) is the canonical consumer,
/// `getBoundingClientRect` tests will reuse this next.
///
/// Inherits the same bound-state contract as [`listeners_on`]: the VM
/// must have `HostData` installed and bound; panics otherwise.
pub fn set_layout_box(vm: &mut crate::vm::Vm, entity: Entity, content: Rect) {
    let dom = vm
        .host_data()
        .expect("set_layout_box: HostData must be installed (call bind_vm first)")
        .dom();
    // Routed through the terminal-Z C-3a write chokepoint so the screen-geometry
    // phase is invalidated (plan §2). This module is `#[cfg(feature = "engine")]`, NOT
    // `#[cfg(test)]` — it is production-compiled, so a raw write here would leave
    // `CompletedScreen` standing over a replaced component and `screen_geometry()`
    // would serve a MIXED GENERATION (Codex PR#488 R7). The old `remove_one` is dropped
    // with it: `insert_one` already upserts, so the removal was a no-op that also made
    // this the only LayoutBox-removal site in shipped code.
    let lb = LayoutBox {
        content,
        ..LayoutBox::default()
    };
    // Take the chokepoint's own write signal rather than reading the component back.
    // A read-back here would be a raw geometry reader in PRODUCTION-compiled code
    // (this module is `#[cfg(feature = "engine")]`, not `#[cfg(test)]`), i.e. one more
    // site for C-4's "zero reads outside producers" gate — the exact debt the seam
    // exists to retire.
    assert!(
        dom.put_output(entity, lb, elidex_ecs::Placement::Definitive),
        "set_layout_box: write rejected (entity despawned?)"
    );
}

/// Evaluate `src` against `vm` and expect a string result, returning
/// the UTF-8 decode of the interned string.  Panics on any other value
/// kind or on evaluation errors.  Shared across DOM-test modules that
/// would otherwise each carry their own copy.
pub fn eval_str(vm: &mut Vm, src: &str) -> String {
    match vm.eval(src).unwrap() {
        JsValue::String(sid) => vm.get_string(sid),
        other => panic!("expected string, got {other:?}"),
    }
}

/// Evaluate `src` against `vm` and expect a number result.  Panics on
/// any other value kind or on evaluation errors.
pub fn eval_num(vm: &mut Vm, src: &str) -> f64 {
    match vm.eval(src).unwrap() {
        JsValue::Number(n) => n,
        other => panic!("expected number, got {other:?}"),
    }
}

/// Count interned wrappers of `kind` in the unified wrapper store
/// (`#11-wrapper-identity-seam`).  The store persists on `HostData`
/// across `Vm::unbind`, so this works in both bound and unbound state.
/// Test-only (benches don't probe the seam), so unlike the other
/// helpers it is `#[cfg(test)]` rather than bench-visible `pub`.
#[cfg(test)]
pub(crate) fn count_wrapper_kind(vm: &Vm, kind: super::wrapper_intern::WrapperKind) -> usize {
    vm.inner.host_data.as_deref().map_or(0, |hd| {
        hd.wrapper_store.keys().filter(|k| k.kind == kind).count()
    })
}

// Keep a leaf relation without a data payload. A fragment also carries
// root-only state and cannot stand in for an ordinary child.
#[cfg(test)]
pub(super) fn processing_instruction_without_data(dom: &mut EcsDom) -> Entity {
    let node = dom.create_comment_ownerless_fixture("");
    dom.world_mut()
        .remove_one::<elidex_ecs::CommentData>(node)
        .unwrap();
    dom.world_mut()
        .insert_one(node, elidex_ecs::NodeKind::ProcessingInstruction)
        .unwrap();
    node
}
