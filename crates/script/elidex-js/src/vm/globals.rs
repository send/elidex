//! Built-in global registration order: `register_globals` runs the
//! `register_*` families in the sequence the prototype chain requires.
//!
//! Where the families live: `globals_fundamentals.rs` (prototype roots,
//! iterator prototypes, `Object` / `Array` / `Math` / `JSON`),
//! `globals_install.rs` (shared property-install primitives),
//! `globals_primitives.rs` (String / Number / Boolean / RegExp / Symbol /
//! BigInt, `console`), `globals_errors.rs` (Error family),
//! `globals_async.rs` (Promise, Generator). Not exhaustive: Date lives under
//! `natives_date/`, and the host / Web API families `register_globals` calls
//! live under `vm/host/`.

use super::natives::{
    native_decode_uri, native_decode_uri_component, native_encode_uri, native_encode_uri_component,
    native_is_finite, native_is_nan, native_parse_float, native_parse_int,
};
use super::natives_promise::native_queue_microtask;
use super::natives_timer::{
    native_clear_interval, native_clear_timeout, native_set_interval, native_set_timeout,
};
use super::shape::PropertyAttrs;
use super::value::{JsValue, Object, ObjectKind, PropertyStorage, PropertyValue};
#[cfg(all(test, feature = "engine"))]
use super::value::{NativeContext, VmError};
#[cfg(feature = "engine")]
use super::GlobalScopeKind;
use super::VmInner;
#[cfg(all(test, feature = "engine"))]
use elidex_plugin::WebApiSpecLevel;
// Only the (compat-webapi-gated) Web Storage install blocks read this source.
#[cfg(all(feature = "engine", feature = "compat-webapi"))]
use elidex_script_session::web_storage_spec_level;

/// Test-only RO-accessor getter backing the seam-1 A1 gate proof
/// (`__a1LegacyAccessorProbe`, installed via `install_ro_accessors` in
/// `register_globals`). The test asserts the property's presence/absence, not its
/// value, so a constant getter suffices.
#[cfg(all(test, feature = "engine"))]
fn native_a1_legacy_probe_getter(
    _ctx: &mut NativeContext<'_>,
    _this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    Ok(JsValue::Boolean(true))
}

impl VmInner {
    // -- Global registration -------------------------------------------------

    // Flat sequence of intrinsic / host-global `register_*_global()` calls.
    // Registration structure: `#11-vm-globals-registration-structure`.
    // The sibling [`Self::register_prototypes`] (in `globals_fundamentals.rs`)
    // carries the same allow.
    #[allow(clippy::too_many_lines)]
    pub(super) fn register_globals(&mut self) {
        // Allocate the global object (`globalThis` / `window`).  It is a
        // `HostObject` backed by the Window ECS entity so that
        // `window.addEventListener(...)` targets a distinct entity from
        // `document.addEventListener(...)` (WHATWG HTML §7.2).  The
        // initial `entity_bits` is `0`, which `Entity::from_bits`
        // rejects — `entity_from_this` therefore treats any
        // pre-bind/post-unbind access as a silent no-op rather than
        // panicking.  `Vm::bind` overwrites `entity_bits` with the
        // `HostData::window_entity()` value on every bind; `Vm::unbind`
        // resets it back to `0`.
        //
        // Its own properties are the only place for global values. It starts
        // as a dictionary: a shape for each of the names would copy the
        // layout table once per registration.
        let global_obj = self.alloc_object(Object {
            kind: ObjectKind::HostObject { entity_bits: 0 },
            storage: PropertyStorage::dictionary(),
            prototype: None, // chain finalised after Window.prototype exists
            extensible: true,
        });
        self.global_object = global_obj;
        #[cfg(feature = "engine")]
        self.alloc_scope_prototype();

        // undefined, NaN, Infinity
        let undef_name = self.well_known.undefined;
        self.define_global_property(
            undef_name,
            PropertyValue::Data(JsValue::Undefined),
            PropertyAttrs::BUILTIN,
        );

        let nan_name = self.well_known.nan;
        self.define_global_property(
            nan_name,
            PropertyValue::Data(JsValue::Number(f64::NAN)),
            PropertyAttrs::BUILTIN,
        );

        let inf_name = self.well_known.infinity;
        self.define_global_property(
            inf_name,
            PropertyValue::Data(JsValue::Number(f64::INFINITY)),
            PropertyAttrs::BUILTIN,
        );

        // Function properties (ECMA-262 §19.2) and Web IDL operations (§3.7.7).
        let (method, operation) = (PropertyAttrs::METHOD, PropertyAttrs::DATA);
        // Global functions: parseInt, parseFloat, isNaN, isFinite, URI encoding
        // ECMA-262 §19.2.4–5. Number shares these intrinsic functions.
        for (name, func, arity) in [
            ("parseInt", native_parse_int as super::NativeFn, 2),
            ("parseFloat", native_parse_float, 1),
        ] {
            let id = self.create_native_with_arity(name, func, arity);
            let key = self.strings.intern(name);
            self.define_global_property(key, PropertyValue::Data(JsValue::Object(id)), method);
        }
        self.register_global_function("isNaN", native_is_nan, method);
        self.register_global_function("isFinite", native_is_finite, method);
        self.register_global_function("encodeURI", native_encode_uri, method);
        self.register_global_function("decodeURI", native_decode_uri, method);
        self.register_global_function("encodeURIComponent", native_encode_uri_component, method);
        self.register_global_function("decodeURIComponent", native_decode_uri_component, method);
        // queueMicrotask (HTML §8.8).  Registered early so later built-in
        // setup that wants to defer work can rely on it if needed.
        self.register_scope_function("queueMicrotask", native_queue_microtask, operation);
        // Timers (WHATWG §8.7): setTimeout/setInterval schedule a callback
        // on the VM's timer heap; clearTimeout/clearInterval cancel by id.
        // Drain is driven by the shell via VmInner::drain_timers (PR6).
        self.register_scope_function("setTimeout", native_set_timeout, operation);
        self.register_scope_function("setInterval", native_set_interval, operation);
        self.register_scope_function("clearTimeout", native_clear_timeout, operation);
        self.register_scope_function("clearInterval", native_clear_interval, operation);

        // globalThis (§18.1) — points to the global object
        let global_this_name = self.strings.intern("globalThis");
        self.define_global_property(
            global_this_name,
            PropertyValue::Data(JsValue::Object(global_obj)),
            PropertyAttrs::METHOD,
        );

        // Object.prototype and Array.prototype
        self.register_prototypes();
        #[cfg(all(feature = "engine", feature = "compat-webapi"))]
        self.install_annex_b_escape();

        // Error constructors
        self.register_error_constructors();

        // Object global
        self.register_object_global();

        // Function global
        self.register_function_global();

        // Array global
        self.register_array_global();
        self.register_collections();

        // Math global
        self.register_math_global();

        // JSON global (stubs for M4-10)
        self.register_json_global();

        // Iterator prototypes (array + string)
        self.register_iterator_prototypes();
        self.register_collection_iterators(self.iterator_prototype.expect("iterator intrinsic"));

        // String.prototype
        self.register_string_prototype();

        // Number.prototype + Boolean.prototype + RegExp.prototype
        self.register_number_prototype();
        self.register_date_prototype();
        self.register_boolean_prototype();
        self.register_regexp_prototype();

        // Symbol.prototype + Symbol global
        self.register_symbol_prototype();
        self.register_symbol_global();

        // console namespace (Console Standard §1)
        self.register_console();

        // BigInt global
        self.register_bigint_global();

        // Promise global (constructable) + prototype
        self.register_promise_global();

        // Generator.prototype — shared prototype for generator iterator
        // objects. No constructable `Generator` global is exposed (spec);
        // users obtain generators by calling `function* g() { ... }` forms.
        self.register_generator_prototype();
        self.register_async_iterators();

        // EventTarget.prototype — shared root of the DOM wrapper
        // prototype chain (WHATWG DOM §2.7).  Carries only the three
        // EventTarget methods; Node-level members live on
        // Node.prototype one level up.
        self.register_event_target_prototype();

        // Node.prototype — chained to EventTarget.prototype.  Carries
        // Node-common accessors (parentNode, nodeType, textContent, …)
        // and mutation methods (appendChild, …).  Every DOM Node
        // wrapper reaches this prototype; Window (EventTarget but
        // not a Node) does not — Window.prototype chains directly to
        // EventTarget.prototype.
        #[cfg(feature = "engine")]
        self.register_node_prototype();

        // CharacterData.prototype — chained to Node.prototype.  Holds
        // the Text / Comment shared members (`data`, `length`,
        // `appendData` / `insertData` / ...).  Wrappers for Text and
        // Comment entities route through here via
        // `create_element_wrapper`'s `PrototypeKind` branch; Text
        // wrappers further chain through `Text.prototype`.
        #[cfg(feature = "engine")]
        self.register_character_data_prototype();

        // Text.prototype mixes in Slottable and inherits CharacterData.prototype.
        #[cfg(feature = "engine")]
        self.register_text_prototype();

        // DocumentType.prototype — chained to Node.prototype.  Carries
        // `name` / `publicId` / `systemId` (WHATWG §4.7).  Does not
        // participate in the CharacterData / Text chain; DocumentType
        // has no character data of its own.
        #[cfg(feature = "engine")]
        self.register_document_type_prototype();

        // Element.prototype — chained to Node.prototype.  Holds
        // Element-specific members (tree nav, attributes, matches).
        // Wrappers for entities carrying a `TagType` component pick
        // it up automatically via `create_element_wrapper`'s
        // per-entity prototype branch; Text / Comment wrappers skip
        // this level.
        #[cfg(feature = "engine")]
        self.register_element_prototype();

        // HTMLElement.prototype — shared intermediate layer for every
        // HTML-namespace element wrapper (WHATWG HTML §3.2.8).  Must
        // run *after* `register_element_prototype` (chains there)
        // and *before* `register_html_iframe_prototype` (which
        // re-parents the iframe prototype onto this one so that
        // `iframe instanceof HTMLElement === true`).
        #[cfg(feature = "engine")]
        self.register_html_element_prototype();

        // HTMLIFrameElement.prototype — tag-specific layer for
        // <iframe> wrappers.  Chains to `HTMLElement.prototype`
        // (spliced in by `register_html_element_prototype` above),
        // so the runtime chain is `iframe → HTMLIFrameElement →
        // HTMLElement → Element → Node → EventTarget → Object`.
        #[cfg(feature = "engine")]
        self.register_html_iframe_prototype();

        // T1-v2 form-control prototypes (slot #11-tags-T1-v2).  Each
        // chains to `HTMLElement.prototype`, mirroring the iframe
        // pattern.  Registration order: smallest IDL surface first
        // (Label / OptGroup / Legend) so the install pattern is
        // exercised quickly; larger surfaces (Option / FieldSet /
        // Form / Button / TextArea / Select / Input) follow in the
        // same #[cfg(feature = "engine")] block.
        #[cfg(feature = "engine")]
        {
            self.register_html_label_prototype();
            self.register_html_optgroup_prototype();
            self.register_html_legend_prototype();
            self.register_html_option_prototype();
            self.register_html_fieldset_prototype();
            self.register_html_form_prototype();
            self.register_html_button_prototype();
            self.register_html_textarea_prototype();
            self.register_html_select_prototype();
            self.register_html_input_prototype();
            // ValidityState.prototype + ConstraintValidation mixin
            // install on the 5 form-control prototypes that already
            // exist above (Input / Select / TextArea / Button /
            // FieldSet).  HTML §4.10.21.3 — must run after each
            // host-element prototype is allocated.
            self.register_validity_state_prototype();
            if let Some(input_proto) = self.html_input_prototype {
                self.install_constraint_validation_mixin(input_proto);
            }
            if let Some(select_proto) = self.html_select_prototype {
                self.install_constraint_validation_mixin(select_proto);
            }
            if let Some(textarea_proto) = self.html_textarea_prototype {
                self.install_constraint_validation_mixin(textarea_proto);
            }
            if let Some(button_proto) = self.html_button_prototype {
                self.install_constraint_validation_mixin(button_proto);
            }
            if let Some(fieldset_proto) = self.html_fieldset_prototype {
                self.install_constraint_validation_mixin(fieldset_proto);
            }

            // T2a per-tag prototypes (slot `#11-tags-T2a-url-bearing`).
            // Each chains to `HTMLElement.prototype` (same pattern as
            // iframe and the T1-v2 form-control protos above).
            // Registration order matches `tag_specific_html_prototype`
            // dispatch chain extension.  Each `register_html_*` body
            // allocates the prototype, installs its accessors / methods,
            // and (for hyperlink-bearing protos) installs the
            // HTMLHyperlinkElementUtils mixin.
            self.register_html_anchor_prototype();
            self.register_html_area_prototype();
            self.register_html_image_prototype();
            self.register_html_script_prototype();
            self.register_html_link_prototype();

            // Canvas 2D (slot `#11-canvas-2d-vm`): HTMLCanvasElement.prototype
            // (chains `HTMLElement.prototype`) + CanvasRenderingContext2D.prototype
            // + the constructable `ImageData` global (both chain `Object.prototype`).
            self.register_html_canvas_prototype();
            self.register_canvas_rendering_context_2d_prototype();
            self.register_image_data_global();

            // OffscreenCanvas + OffscreenCanvasRenderingContext2D (slot
            // `#11-offscreen-canvas-vm`, HTML §4.12.5.3 / §4.12.5.3.1). Main-thread side
            // only — worker-side transferable receipt is deferred.
            self.register_offscreen_canvas_global();
            self.register_offscreen_canvas_rendering_context_2d_prototype();

            // T2b passive head + grouping prototypes (slot
            // `#11-tags-T2b-passive`).  Brand-only bundle first so
            // the 14 shared-pattern prototypes land before the 10
            // accessor-bearing ones — no ordering dependency between
            // them (each chains to `HTMLElement.prototype` via the
            // existing parent), but grouping the brand-only install
            // keeps the prototype-id allocation contiguous which
            // helps the GC `proto_roots` pass identify them as a
            // single span.
            self.register_html_passive_brand_only_prototypes();
            self.register_html_title_prototype();
            self.register_html_base_prototype();
            self.register_html_meta_prototype();
            self.register_html_style_prototype();
            self.register_html_quote_prototype();
            self.register_html_olist_prototype();
            self.register_html_li_prototype();
            self.register_html_map_prototype();
            self.register_html_data_prototype();
            self.register_html_time_prototype();

            // T2c HTMLTable family prototypes (slot
            // `#11-tags-T2c-table`).  6 prototypes routed across 10
            // dispatch arms (3 share section, 2 share cell, 2 share
            // col).  Each chains to `HTMLElement.prototype` via the
            // existing parent.
            self.register_html_table_prototype();
            self.register_html_table_section_prototype();
            self.register_html_table_row_prototype();
            self.register_html_table_cell_prototype();
            self.register_html_table_caption_prototype();
            self.register_html_table_col_prototype();

            // T2d interactive prototypes (slot
            // `#11-tags-T2d-interactive`).  7 prototypes routed across
            // 7 dispatch arms (no shared prototypes).  Each chains to
            // `HTMLElement.prototype` via the existing parent.  Order
            // matches the dispatch chain extension in
            // `tag_specific_t2d_prototype`.
            self.register_html_dialog_prototype();
            self.register_html_details_prototype();
            self.register_html_template_prototype();
            self.register_html_datalist_prototype();
            self.register_html_output_prototype();
            self.register_html_progress_prototype();
            self.register_html_meter_prototype();
            // ConstraintValidation mixin install on `<output>` —
            // HTML §4.10.12 lists `<output>` as a listed form-control
            // (`willValidate` / `validity` / `validationMessage` /
            // `checkValidity` / `reportValidity` / `setCustomValidity`).
            // Mirrors the T1-v2 install block above for the 5 form
            // controls; must run after `register_html_output_prototype`
            // so the prototype slot is populated.
            if let Some(output_proto) = self.html_output_prototype {
                self.install_constraint_validation_mixin(output_proto);
            }
        }

        // HTMLCollection.prototype / NodeList.prototype — shared
        // DOM collection prototypes.  Chain directly to
        // `Object.prototype` (WebIDL §3.10: legacy collection
        // interfaces are not `EventTarget`s, so they skip the DOM
        // proto chain).  Register here so subsequent document /
        // element surface migration (still in this commit) can
        // hand out collection wrappers.
        #[cfg(feature = "engine")]
        {
            self.register_html_collection_prototype();
            self.register_node_list_prototype();
            // HTMLOptionsCollection.prototype subclass — must land
            // AFTER `register_html_collection_prototype` since it
            // chains to that prototype.
            self.register_html_options_collection_prototype();
            // Attr.prototype must land BEFORE NamedNodeMap.prototype —
            // NamedNodeMap methods allocate Attr wrappers via
            // `alloc_attr`, which panics if `attr_prototype` is
            // still `None`.
            self.register_attr_prototype();
            self.register_named_node_map_prototype();
            // DocumentFragment.prototype (WHATWG DOM §4.7) — chains
            // to `Node.prototype` and carries the ParentNode mixin.
            // Must land BEFORE `register_shadow_root_prototype` since
            // ShadowRoot.prototype chains to it (WHATWG DOM §4.8).
            // Also adopted by `<template>.content` /
            // `document.createDocumentFragment()` wrappers (PR-A
            // hookup happens in those creation paths separately).
            self.register_document_fragment_prototype();
            // ShadowRoot.prototype (WHATWG DOM §4.8) — backs
            // `Element.attachShadow` / `Element.shadowRoot` returns.
            // Must land after DocumentFragment.prototype (parent).
            self.register_shadow_root_prototype();
            // HTMLSlotElement.prototype (WHATWG HTML §4.12.4) —
            // backs `<slot>` element wrappers. Chains to
            // `HTMLElement.prototype`.
            self.register_html_slot_prototype();
            // DOMTokenList.prototype / DOMStringMap.prototype —
            // backing `Element.classList` / `HTMLElement.dataset`.
            // Chain to `Object.prototype` so they are not
            // EventTargets (mirrors the legacy collection
            // prototypes' policy).
            self.register_dom_token_list_prototype();
            self.register_dom_string_map_prototype();
            // CSSOM §§6.1.2, 6.4.1, 6.4.3 and 6.2.2 — CSSStyleSheet,
            // CSSRuleList, CSSStyleRule, StyleSheetList prototypes.
            if matches!(self.global_scope_kind, GlobalScopeKind::Window) {
                self.register_cssom_sheet_prototypes();
            }
            // CSS namespace global (`CSS.escape` / `CSS.supports`) —
            // CSSOM §6.7.  Plain object on globalThis; chains to
            // `Object.prototype`.
            self.register_css_namespace_global();
            // MutationObserver — chains directly to Object.prototype.
            // Registered after object_prototype is populated and
            // before the Window splice, since the constructor is a
            // top-level global and has no Window dependency.
            self.register_mutation_observer_global();
            // ResizeObserver / IntersectionObserver (D-22) — same
            // chain target / ordering rationale as MutationObserver
            // above; both are top-level globals chaining directly to
            // `Object.prototype` with no Window dependency.  Order
            // among the three observers is irrelevant: each prototype
            // is independent.
            self.register_resize_observer_global();
            self.register_intersection_observer_global();
            // Register Range before the Window splice. The VM skips the NodeRange
            // prototype required by DOM §5.6 and Web IDL §3.7.3 (`#11-range-interface-prototype-chain`).
            self.register_range_global();
            // StaticRange (DOM §5.5) has immutable boundaries and needs no live registry.
            self.register_static_range_global();
            // TreeWalker / NodeIterator / NodeFilter — WHATWG DOM §6.
            // Constructor-less interfaces (TreeWalker / NodeIterator
            // ctors throw); instances via document.createTreeWalker /
            // createNodeIterator.  NodeFilter is a constant-namespace
            // object with 13 SHOW_* + 3 FILTER_* constants.
            self.register_tree_walker_global();
            self.register_node_iterator_global();
            self.register_node_filter_namespace();
            // Selection — Selection API §3.  Per-document singleton
            // reached via `window.getSelection()` /
            // `document.getSelection()`.  Constructor throws
            // "Illegal constructor" (`new Selection()` is not
            // user-callable per spec). Registration installs the method.
            // getRangeAt(0) uses the Range cache and prototype at call time.
            self.register_selection_global();
            // Storage — chains directly to Object.prototype.
            // Constructor is a stub (`Storage()` throws) but the
            // `Storage` global must exist before
            // `register_window_prototype` so the `localStorage` /
            // `sessionStorage` accessors can reference
            // `storage_prototype` when they allocate the cached
            // wrappers.  See `vm/host/window.rs`
            // `register_window_prototype`'s storage-getter install.
            //
            // Seam-2 of the A1 core/compat gate: the demotable `register_*_global`
            // installers route through the general `installs(level)` predicate
            // reading the Web Storage family's SINGLE source `web_storage_spec_level()`
            // (Codex R7 — same source as the accessors + StorageEvent + onstorage, so
            // A2 flips the family in one place). Permanently-`Modern` globals
            // (crypto/fetch/ws) are not gated (never excluded).
            //
            // Window-scope only: `Storage` is `[Exposed=Window]` (HTML §12.2.1), so
            // worker / SW realms must not expose it (A2 realm-scope correction — the
            // accessors are already Window-only via `register_window_prototype`).
            // The whole glue is `compat-webapi`-gated (A2): absent in `App` builds.
            #[cfg(feature = "compat-webapi")]
            if matches!(self.global_scope_kind, super::GlobalScopeKind::Window)
                && self.installs(web_storage_spec_level())
            {
                self.register_storage_global();
            }
            // Crypto / SubtleCrypto (WebCrypto §10 / §14, slot
            // `#11-crypto-subtle-min`).  Both chain to
            // `Object.prototype`.  SubtleCrypto first so the eventual
            // `Crypto.prototype.subtle` accessor can reference
            // `subtle_crypto_prototype` when it allocates the cached
            // wrapper via `alloc_or_cached_subtle_crypto`.  Crypto's
            // `register_*` eagerly installs `crypto` as a data property of
            // the object `scope_member_holder` picks.
            self.register_subtle_crypto_global();
            self.register_crypto_key_global();
            self.register_crypto_global();
            // D-17 `#11-custom-elements-vm`. HTML §7.2.2 declares
            // `customElements` on Window. HTML §4.13.4 marks
            // `CustomElementRegistry` as `[Exposed=Window]`. Gate the
            // whole install so worker VMs skip the registry allocation
            // and prototype methods too.
            if matches!(self.global_scope_kind, super::GlobalScopeKind::Window) {
                // DOM §4.9 and Web IDL §3.7.1. Only Window exposes Element.
                let node = self.node_prototype.expect("Node registered");
                let element = self
                    .element_prototype
                    .expect("Element prototype registered");
                let ctor = self.create_illegal_interface("Element", node);
                self.wire_constructor_global("Element", ctor, element);
                self.register_custom_element_registry_global();
                // D-17b `#11-html-element-constructor-base-vm`
                // (HTML §3.2.3). MUST run after the CE registry is
                // wired (customElements.define references must work
                // before any user-defined subclass invokes
                // `new HTMLElement()` via super()). Window scope
                // only — Worker scope has no HTMLElement.
                self.register_html_element_constructor(ctor);
                self.register_foreign_element_prototypes();
            }
            // D-12 `#11-net-ws-sse` — realtime constructors
            // (WebSocket / EventSource).  Both chain directly to
            // `Object.prototype` in this PR; the full EventTarget
            // surface for non-Entity targets is deferred to
            // `#11-realtime-event-listeners`.  Order does not
            // matter relative to each other or to crypto.
            self.register_websocket_global();
            self.register_event_source_global();
            #[cfg(feature = "compat-webapi")]
            if self.installs(elidex_plugin::WebApiSpecLevel::Legacy)
                && !matches!(
                    self.global_scope_kind,
                    GlobalScopeKind::ServiceWorker { .. }
                )
            {
                self.register_xhr();
            }
        }

        // Window.prototype — prototype for the `globalThis` `HostObject`
        // (WHATWG HTML §7.2).  Must run *after*
        // `register_event_target_prototype` because the Window prototype
        // chains to it.  After creation, splice Window.prototype into
        // globalThis's prototype slot, finalising
        // `globalThis → Window.prototype → EventTarget.prototype →
        // Object.prototype`.
        // Fork the global-scope-specific prototype + singletons. Window
        // (WHATWG HTML §7.2) installs `window` / `navigator` / `location` /
        // `history`; a dedicated worker (§10.2.1.1) installs the
        // `WorkerGlobalScope` surface and installs no `document` global (it still
        // binds an internal Document entity reachable via `Range`; slot
        // `#11-worker-scope-exposes-window-only-interfaces`). The shared
        // `register_event_target_prototype` ran above and roots both chains.
        #[cfg(feature = "engine")]
        match self.global_scope_kind.clone() {
            GlobalScopeKind::Window => {
                self.register_window_prototype();
                self.get_object_mut(self.global_object).prototype = self.window_prototype;
                // `Document.prototype` — the one prototype every Document
                // entity's wrapper gets (chosen in `create_element_wrapper`).
                // Window-only: `Document` is `[Exposed=Window]`.  Worker / SW
                // VMs bind an internal Document entity (never exposed as a
                // global) whose wrapper keeps `Node.prototype` — see the scope
                // rule in `create_element_wrapper`.
                self.register_document_prototype();
                // `navigator.serviceWorker` client surface (WHATWG SW §3.4;
                // D-19 PR-3) — builds the ServiceWorkerContainer singleton that
                // `register_navigator_global` exposes, so it MUST run first.
                self.register_service_worker_client();
                // `navigator` — static Navigator object (WHATWG HTML §8.10.1).
                // Installed after the Window prototype chain is in place so
                // `navigator.hasOwnProperty`, `Object.getPrototypeOf(navigator)`
                // etc. resolve against `Object.prototype` as expected.
                self.register_navigator_global();
                // `performance` — HR-Time §9.1.  Shares the time origin
                // (`VmInner::start_instant`) with `Event.timeStamp`.
                self.register_performance_global();
                // `location` — WHATWG HTML §7.1.  Reads/writes
                // `VmInner::navigation` (in-memory only at Phase 2).
                self.register_location_global();
                // `history` — WHATWG HTML §7.2.5.  Shares navigation state
                // with `location`.
                self.register_history_global();
                // The Window's own accessors (`window === globalThis`, …);
                // needs the `location` object made above.
                self.install_window_own_members();
                // HTML §10.2.6.3 exposes `Worker` on Window, DedicatedWorker
                // and SharedWorker. Only Window installs it here today.
                // `Worker.prototype` chains to `EventTarget.prototype`
                // (registered above), so it must run after the shared
                // `register_event_target_prototype()`.
                self.register_worker_global();
            }
            GlobalScopeKind::DedicatedWorker {
                name,
                script_url,
                is_secure_context,
                // `credentials` is read at `importScripts` time from
                // `global_scope_kind`, not during globals setup.
                credentials: _,
            } => {
                self.register_worker_global_scope_prototype();
                self.get_object_mut(self.global_object).prototype = self.worker_scope_prototype;
                // `navigator` — WorkerNavigator (WHATWG HTML §10.3.2).
                self.register_worker_navigator_global();
                // `performance` — HR-Time §9.1, shared with the Window path.
                self.register_performance_global();
                // `location` — WorkerLocation over the worker script URL
                // (WHATWG HTML §10.3.3).
                self.register_worker_location_global(&script_url);
                // `self` / `name` / `isSecureContext` (WHATWG HTML §10.2.1.1),
                // `origin` / `crossOriginIsolated`.
                self.register_worker_shared_members(is_secure_context, &self.document_origin());
                self.register_dedicated_worker_name(&name);
            }
            GlobalScopeKind::ServiceWorker {
                scope_url,
                script_url,
                // `credentials` is read at `importScripts` time from
                // `global_scope_kind`, not during globals setup.
                is_secure_context,
                credentials: _,
            } => {
                // `ServiceWorkerGlobalScope.prototype` (SW §4.1) — chains to
                // `EventTarget.prototype`; carries `skipWaiting` /
                // `importScripts`.  The handler attributes go on the global
                // object.  The `clients` singleton + the SW event /
                // `Client` interface prototypes need `Event.prototype` /
                // `Object.prototype` (registered after this match), so they
                // are installed by `register_service_worker_globals` below.
                self.register_service_worker_global_scope_prototype();
                self.get_object_mut(self.global_object).prototype =
                    self.service_worker_scope_prototype;
                // `navigator` — WorkerNavigator (SW realms are
                // `WorkerGlobalScope`s, WHATWG HTML §10.3.2).
                self.register_worker_navigator_global();
                // `performance` — HR-Time §9.1, shared with the Window path.
                self.register_performance_global();
                // `location` — WorkerLocation over the SW *scope* URL
                // (SW §4.1 / WHATWG HTML §10.3.3).
                self.register_worker_location_global(&scope_url);
                // `self === globalThis` + `isSecureContext` (SW §4.1; no
                // `name` — `ServiceWorkerGlobalScope` has no `name` member),
                // `origin` / `crossOriginIsolated`.
                self.register_worker_shared_members(
                    is_secure_context,
                    &elidex_plugin::SecurityOrigin::from_url(&script_url),
                );
            }
        }

        // `Event.prototype` + `Event` / `CustomEvent` globals (WebIDL §2.2
        // / §2.3).  `event_prototype` is set under the `engine` feature
        // only; without engine there are no DOM events to dispatch and
        // the methods are unused.  The spec constructors (`Event` /
        // `CustomEvent`) are installed by
        // [`VmInner::register_event_global`] and
        // [`VmInner::register_custom_event_global`].
        #[cfg(feature = "engine")]
        {
            self.register_event_prototype();
            self.register_event_global();
            self.register_custom_event_global();
            // UIEvent family.  Each descendant's prototype chains
            // through `UIEvent.prototype → Event.prototype`, so
            // UIEvent must register first.
            self.register_ui_event_global();
            self.register_mouse_event_global();
            self.register_keyboard_event_global();
            self.register_focus_event_global();
            self.register_input_event_global();
            // Non-UIEvent specialized ctors — chain directly to
            // Event.prototype, no UIEvent prefix.
            self.register_promise_rejection_event_global();
            self.register_error_event_global();
            self.register_hash_change_event_global();
            self.register_pop_state_event_global();
            // M4-12 slot #11a: CSS Animations / Transitions / WebSocket
            // close events.  Same Event-prototype chain pattern as the
            // four siblings above.
            self.register_animation_event_global();
            self.register_transition_event_global();
            self.register_close_event_global();
            // StorageEvent — chains to Event.prototype, paired with
            // the `Storage` interface above.  WHATWG HTML §12.2.4.
            //
            // Seam-2: part of the Web Storage surface — same single
            // `web_storage_spec_level()` source as the `Storage` install above
            // (Codex R7), so the whole family flips as one unit in A2.
            //
            // Window-scope only: `StorageEvent` is `[Exposed=Window]` (HTML
            // §12.2.4) — paired with the `Storage` realm gate above.
            // `compat-webapi`-gated (A2) with the rest of the family.
            #[cfg(feature = "compat-webapi")]
            if matches!(self.global_scope_kind, GlobalScopeKind::Window)
                && self.installs(web_storage_spec_level())
            {
                self.register_storage_event_global();
            }
            // M4-12 slot `#11-events-misc` (D-10) — 10 NEW Event
            // constructor classes.  8 chain to Event.prototype, 1
            // chains to UIEvent.prototype (CompositionEvent), 1 chains
            // to MouseEvent.prototype (WheelEvent).  All registered
            // after their respective parent prototypes (above).
            self.register_submit_event_global();
            self.register_formdata_event_global();
            self.register_toggle_event_global();
            self.register_composition_event_global();
            self.register_clipboard_event_global();
            self.register_progress_event_global();
            self.register_before_unload_event_global();
            self.register_message_event_global();
            self.register_wheel_event_global();
            self.register_page_transition_event_global();
            // M4-12 slot `#11-events-modern-input` (D-9) — 5 NEW
            // Event-family ctors + 3 NEW standalone interfaces
            // (DataTransfer + Touch + TouchList).  Registration order
            // matters: `register_pointer_event_global` /
            // `register_drag_event_global` require
            // `mouse_event_prototype`; `register_touch_event_global`
            // requires `ui_event_prototype`; Touch / TouchList /
            // DataTransfer family chain to `Object.prototype` so
            // they can register before or after the Event family.
            super::host::events_modern::register_pointer_event_global(self);
            super::host::events_modern::register_drag_event_global(self);
            super::host::events_modern::register_touch_global(self);
            super::host::events_modern::register_touch_list_global(self);
            super::host::events_modern::register_touch_event_global(self);
            super::host::events_modern::register_data_transfer_global(self);
            super::host::events_modern::register_data_transfer_item_global(self);
            super::host::events_modern::register_data_transfer_item_list_global(self);
        }

        // `DOMException` constructor + prototype (WebIDL §3.14).
        // Must run after `register_error_constructors`
        // (`dom_exception_prototype.[[Prototype]]` is %Error.prototype%).
        // Engine-gated because every caller (insertAdjacent*,
        // ChildNode / ParentNode mixins, removeChild, AbortSignal,
        // location) is itself engine-only.
        #[cfg(feature = "engine")]
        self.register_dom_exception_global();

        // `DOMRectReadOnly` + `DOMRect` value-type interfaces (W3C
        // Geometry Interfaces §3).  Both prototypes chain to
        // `object_prototype`, so this must run after it is populated.
        #[cfg(feature = "engine")]
        self.register_dom_rect_globals();

        // `AbortController` constructor + `AbortSignal` global +
        // `AbortSignal.prototype` (WHATWG DOM §3.1 Interface AbortController /
        // §3.2 Interface AbortSignal).  Must run after
        // `register_event_target_prototype` (the prototype chains
        // there) and after `register_error_constructors` (the default
        // abort reason allocates against %Error.prototype%).
        #[cfg(feature = "engine")]
        self.register_abort_signal_global();

        // `MediaQueryList` global + prototype (CSSOM-View §4.2). WebIDL
        // `[Exposed=Window]` — Window realm ONLY (instances come from the
        // Window `matchMedia()` extension; worker realms have neither the
        // global nor `matchMedia`, Codex R1). Must run after
        // `register_event_target_prototype` (the MQL prototype chains to
        // `EventTarget.prototype`).
        #[cfg(feature = "engine")]
        if matches!(self.global_scope_kind, GlobalScopeKind::Window) {
            self.register_media_query_list_global();
        }

        // S5-2 minor-window-parity — `screen` (CSSOM-View §4.3) +
        // `visualViewport` / `VisualViewport` (CSSOM-View §12.1). Both
        // `[Exposed=Window]`. The `VisualViewport` EventTarget singleton chains
        // to `EventTarget.prototype`, so this must run after
        // `register_event_target_prototype`; `screen` chains to
        // `Object.prototype` (post-`register_prototypes`). (`cookieStore` is
        // carved to its own structured / spec-faithful slice — slot
        // `#11-cookiestore-structured-spec-faithful`.)
        #[cfg(feature = "engine")]
        if matches!(self.global_scope_kind, GlobalScopeKind::Window) {
            self.register_screen_global();
            self.register_visual_viewport_global();
        }

        // IndexedDB: the `indexedDB` global + `IDBKeyRange` + every IDB
        // interface prototype (W3C Indexed Database API 3.0, slot
        // `#11-indexed-db-vm`).  Must run after
        // `register_event_target_prototype` (the IDB EventTargets chain to
        // `EventTarget.prototype`) and after the base `Event` prototype
        // (`IDBVersionChangeEvent.prototype` chains to `Event.prototype`,
        // registered with the Event family above).
        #[cfg(feature = "engine")]
        self.register_indexeddb_global();

        // `Headers` constructor + `Headers.prototype` (WHATWG Fetch
        // §5.2).  Chains to `Object.prototype` (no EventTarget /
        // Node ancestry), so order-wise anywhere after
        // `register_prototypes` is fine.  Engine-gated because the
        // Fetch surface is itself engine-only.
        #[cfg(feature = "engine")]
        self.register_headers_global();
        #[cfg(feature = "engine")]
        self.register_pair_iterators();

        // `Request` / `Response` constructors + prototypes (WHATWG
        // Fetch §5.3 / §5.5).  Must run after
        // `register_headers_global` because both ctors allocate a
        // companion Headers instance in their fill path.
        #[cfg(feature = "engine")]
        {
            self.register_request_global();
            self.register_response_global();
        }

        // `ArrayBuffer` (ECMA-262 §25.1) + `Blob` (File API §3) +
        // Body-mixin methods (WHATWG Fetch §5 Body).  Must run
        // after `register_request_global` / `register_response_global`
        // so the `request_prototype` / `response_prototype`
        // pointers exist when the Body-mixin install pass runs.
        // `Blob.prototype.arrayBuffer()` also depends on
        // `array_buffer_prototype`, so register ArrayBuffer first.
        #[cfg(feature = "engine")]
        {
            let array_buffer = self.register_array_buffer_global();
            self.register_blob_global();
            // D-14 `#11-file-api` Phase 0b scaffolding — `File` /
            // `FileList` / `FileReader` prototype install + constructor
            // expose.  Stubs in Phase 0b (no behaviour change); real
            // ctor + accessors land in Phase 1 / 2 / 4 of the slot.
            // Must run after `register_blob_global` so File's prototype
            // can chain on `blob_prototype`.
            self.register_file_global();
            self.register_file_list_global();
            self.register_dom_string_list_global();
            self.register_file_reader_global();
            // `%TypedArray%.prototype` + 11 subclass ctors.  Must
            // land after `register_array_buffer_global` (ArrayBuffer
            // backs the TypedArray's bytes).  C2 installs the
            // abstract prototype + 11 concrete subclass ctors.
            self.register_typed_array_prototype_global();
            // `DataView` — independent sibling of TypedArray,
            // installed here for registration locality (both view
            // types over ArrayBuffer).  PR5-typed-array §C5.
            self.register_data_view_global();
            // `ArrayBuffer.isView` static — must run AFTER both
            // TypedArray and DataView prototypes exist, so the
            // isView function body's brand check observes real
            // instances rather than an always-false universe.
            // PR5-typed-array §C6.
            self.install_array_buffer_is_view(array_buffer);
            // `TextEncoder` / `TextDecoder` (WHATWG Encoding §8).
            // Must run after `register_typed_array_prototype_global`
            // because `TextEncoder.encode` allocates `Uint8Array`
            // instances and reads the `uint8_array_prototype`.
            // PR5a-fetch2.
            self.register_text_encoder_global();
            self.register_text_decoder_global();
            // `DOMParser` (HTML §8.5.1) + `XMLSerializer` (HTML §8.5.8).
            // Both are `[Exposed=Window]` (webref-verified) — Window realm
            // ONLY. A worker realm has no document surface, so installing
            // them there would hand worker code DOM `Document` wrappers
            // (`DOMParser.parseFromString` returns a `Document`) despite the
            // realm having no document at all (Codex R4). Gated like
            // `MediaQueryList` / the `customElements` registry above. Both
            // prototypes chain only on `Object.prototype`; the
            // `DOMParser.parseFromString` Document wrapper needs
            // `node_prototype` (set earlier in `register_globals` by
            // `register_node_prototype`, host/node_proto.rs). S5-1.
            if matches!(self.global_scope_kind, GlobalScopeKind::Window) {
                self.register_dom_parser_global();
                self.register_xml_serializer_global();
            }
            let request_proto = self
                .request_prototype
                .expect("request_prototype populated by register_request_global");
            self.install_body_mixin_methods(request_proto);
            let response_proto = self
                .response_prototype
                .expect("response_prototype populated by register_response_global");
            self.install_body_mixin_methods(response_proto);
        }

        // `caches` global + `CacheStorage` / `Cache` prototypes (WHATWG
        // Service Workers §5; slot `#11-cache-api-vm` / D-19 PR-1).  Must
        // run after `register_request_global` / `register_response_global`
        // + `install_body_mixin_methods` so `request_prototype` /
        // `response_prototype` exist (the `caches` natives build Response /
        // Request wrappers) and `cache.match(...)` Responses already carry
        // `.text()` / `.json()`.
        #[cfg(feature = "engine")]
        self.register_cache_api_global();

        // Service Worker realm interfaces (WHATWG SW §4; slot
        // `#11-service-workers-vm` / D-19 PR-2): the `ExtendableEvent` /
        // `FetchEvent` / `Clients` / `Client` prototypes + the `clients`
        // singleton.  SW-realm only, and ordered after `register_event_*`
        // (the SW events chain to `Event.prototype`) + `register_request_*`
        // / `register_response_*` (`FetchEvent.request` is a `Request`,
        // `respondWith` consumes a `Response`).  The scope prototype itself
        // was installed in the scope-kind match above.
        #[cfg(feature = "engine")]
        if self.is_service_worker() {
            self.register_service_worker_globals();
        }

        // `URLSearchParams` + `FormData` (WHATWG URL §6 / XHR §4).
        // Both rely only on `Object.prototype` (URLSearchParams) +
        // `Blob.prototype` (FormData reads `ObjectKind::Blob` in its
        // append fast path), so they land after both are installed.
        // Fetch body extraction (`BodyInit::extract`) consults
        // their states, but the wiring stays static (variant pattern
        // match), so registration order with `register_fetch_global`
        // does not matter.
        #[cfg(feature = "engine")]
        {
            self.register_url_search_params_global();
            self.register_form_data_global();
            // `URL` follows `URLSearchParams` because the URL ctor
            // eagerly allocates a `URLSearchParams` instance for its
            // `searchParams` IDL attribute (Phase 4 of slot #9.5).
            self.register_url_global();
        }

        // `ReadableStream` + `ReadableStreamDefaultController` +
        // `ReadableStreamDefaultReader` (WHATWG Streams §4).
        // Registered after `Object.prototype` is up; the body
        // integration in `request_response_accessors` /
        // `blob.rs::stream()` then references the prototypes
        // installed here.  The reader registration follows in a
        // separate call so the stream / controller pair can land
        // first (Stage 1a) and the reader chains onto the existing
        // stream prototype (Stage 1b's `install_native_method` for
        // `getReader`).
        #[cfg(feature = "engine")]
        {
            self.register_readable_stream_global();
            self.register_readable_stream_reader_global();
            self.register_queuing_strategy_globals();
        }

        // `fetch()` global (WHATWG Fetch §5.1).  Must run after
        // `register_response_global` so `response_prototype`
        // exists when the first fetched Response is constructed
        // on the broker response path.
        #[cfg(feature = "engine")]
        self.register_fetch_global();

        // HTML §2.7.11 structuredClone uses serialization and deserialization with transfer.
        // Must run after `register_blob_global` / `register_array_buffer_global`
        // because the clone path allocates fresh ArrayBuffer / Blob
        // instances that read the target-realm prototypes from
        // `array_buffer_prototype` / `blob_prototype`.
        #[cfg(feature = "engine")]
        self.register_structured_clone_global();

        // `btoa` / `atob` (HTML §8.3).
        #[cfg(feature = "engine")]
        self.register_base64_utility_methods();

        // `WebAssembly` namespace (WASM JS API §5, slot `#11-wasm-vm`
        // / D-16).  Stage 2 ships the namespace shell + `Module` ctor
        // + 3 error classes + `validate` + `compile`; Stage 3 will
        // bolt on `instantiate` + `Instance` ctor; Stage 4 adds
        // `Memory` / `Table` / `Global` ctors.  Must run AFTER:
        // - `register_error_constructors` (the 3 wasm error subclass
        //   prototypes chain to %Error.prototype%)
        // - `register_array_buffer_global` (`extract_buffer_source_bytes`
        //   reads from `body_data` reachable through the
        //   ArrayBuffer / TypedArray / DataView wrappers)
        #[cfg(feature = "engine")]
        self.register_wasm_namespace();

        // A1 gate proof (test-only): `Legacy`-classified probes routed through the
        // **same** general `installs(level)` predicate the real seams use, so each
        // VM install seam is shown to honor the gate end-to-end (the A0 acceptance
        // row requires Legacy exclusion through **all four** seams). Present under
        // `BrowserCompat` (+`compat-webapi`), withheld under `BrowserCore`/`App`.
        // These are the ONLY `Legacy`-classified VM entries and exist ONLY under
        // `cfg(test)`; real APIs stay `Modern` in A1 (no behavior change in
        // production builds).
        //   • seam-2 (direct `register_*_global`): `__a1LegacyProbe` via
        //     `define_global_property` (F9's "direct table/global installs").
        //   • seam-1 (method/accessor **table** install): `__a1LegacyAccessorProbe`
        //     via `install_ro_accessors` — the property-absence lever the
        //     window-storage / `document.cookie` / live-collection installs use.
        // (seam-3 = the event-handler-attr install is proven in
        // `install_handler_attr_family`; seam-4 = the `DomApiHandler` registry in
        // `elidex-dom-api::registry`.)
        #[cfg(all(test, feature = "engine"))]
        if self.installs(WebApiSpecLevel::Legacy) {
            let probe = self.strings.intern("__a1LegacyProbe");
            self.define_global_property(
                probe,
                PropertyValue::Data(JsValue::Boolean(true)),
                PropertyAttrs::DATA,
            );
            let global_obj = self.global_object;
            self.install_ro_accessors(
                global_obj,
                &[("__a1LegacyAccessorProbe", native_a1_legacy_probe_getter)],
            );
        }
    }
}
