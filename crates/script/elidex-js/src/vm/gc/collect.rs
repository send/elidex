//! `VmInner::collect_garbage` orchestrator — composes the mark /
//! trace / sweep phases into a single GC cycle.
//!
//! The phase algorithms live in the sibling files (`roots.rs`,
//! `trace.rs`, `sweep.rs`, `keepalive.rs`, `prune.rs`); this file
//! keeps only the wiring.  It stays over 1000 lines because of the
//! flat `proto_roots: [...]` literal, which is most of the file.  The
//! literal stays inline rather than pulled into a helper because
//! every entry reads a `VmInner` field directly and the cfg-gated
//! `None` placeholders are easier to scan top-to-bottom in one
//! place than across a `fn collect_proto_roots(&self)` indirection.

#[cfg(feature = "engine")]
use super::super::value::ObjectId;
use super::super::VmInner;

use super::modules::ModuleMarker;
use super::roots::{mark_roots, GcRoots};
use super::sweep::{invalidate_ics, sweep_objects, sweep_upvalues};
use super::trace::trace_work_list;
use super::{clear_marks, resize_marks};

impl VmInner {
    /// Run a full GC cycle: mark, sweep, invalidate ICs.
    #[allow(clippy::too_many_lines)]
    pub(crate) fn collect_garbage(&mut self) {
        #[cfg(feature = "engine")]
        if let Some(host) = self.host_data.as_deref_mut() {
            host.retire_removed_handlers();
        }
        // 1. Resize and clear mark bit-vectors.
        resize_marks(&mut self.gc_object_marks, self.objects.len());
        resize_marks(&mut self.gc_upvalue_marks, self.upvalues.len());
        clear_marks(&mut self.gc_object_marks);
        clear_marks(&mut self.gc_upvalue_marks);
        let mut module_marks = self.modules.take_marks();

        // Snapshot live CSSOM rule_ids (per `<style>` entity) from the
        // bound session so the mark-roots fan-out for the rule-keyed
        // wrapper caches can gate on rule_id liveness — stale rule_ids
        // (deleted via `deleteRule` or reissued after textContent
        // rewrite) become unmarked → swept → pruned by the sweep-tail
        // `retain`.  Without this gate, insertRule/deleteRule cycles
        // would accumulate permanently-pinned cache entries (Copilot
        // R9 finding).  Between turns, keep wrappers by owner until the next bound GC.
        #[cfg(feature = "engine")]
        let active_cssom_rule_ids = match self.host_data.as_deref_mut() {
            Some(hd) if hd.is_bound() => hd.session().active_cssom_rule_ids(),
            _ => std::collections::HashMap::new(),
        };

        #[cfg(feature = "engine")]
        let mut cssom = super::cssom::CssomEdges::snapshot(
            self.host_data.as_deref_mut(),
            &self.objects,
            &active_cssom_rule_ids,
        );

        // 2. Mark phase — split borrow: mark bits are &mut, everything else is &.
        let roots = GcRoots {
            stack: &self.stack,
            frames: &self.frames,
            completion_value: self.completion_value,
            saved_completion_stack: &self.saved_completion_stack,
            current_exception: self.current_exception.0,
            regexp_protocols: &self.regexp_protocols,
            regexp_flag_getters: &self.regexp_flag_getters,
            error_proto_roots: &self.error_prototypes,
            proto_roots: [
                self.string_prototype,
                self.symbol_prototype,
                self.object_prototype,
                self.array_prototype,
                self.number_prototype,
                self.date_prototype,
                self.boolean_prototype,
                self.function_prototype,
                self.bigint_prototype,
                self.regexp_prototype,
                self.regexp_constructor,
                self.regexp_exec,
                self.map_iterator_prototype,
                self.set_iterator_prototype,
                self.map_prototype,
                self.set_prototype,
                self.weak_map_prototype,
                self.weak_set_prototype,
                self.iterator_prototype,
                self.async_iterator_prototype,
                self.async_from_sync_prototype,
                self.array_iterator_prototype,
                self.string_iterator_prototype,
                self.regexp_iterator_prototype,
                self.promise_species,
                self.promise_resolve,
                self.promise_then,
                self.promise_constructor,
                self.promise_prototype,
                self.generator_prototype,
                self.event_target_prototype,
                #[cfg(all(feature = "engine", feature = "compat-webapi"))]
                self.xhr.upload_prototype,
                #[cfg(not(all(feature = "engine", feature = "compat-webapi")))]
                None,
                self.node_prototype,
                self.element_prototype,
                self.window_prototype,
                self.event_prototype,
                self.event_trust_getter,
                #[cfg(feature = "engine")]
                self.abort_signal_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                // `MediaQueryList.prototype` (CSSOM-View §4.2) — rooted like
                // every cached interface prototype so a severed
                // `globalThis.MediaQueryList` + GC can't sweep it out from
                // under the `media_query_list_prototype` cache (Codex R1).
                #[cfg(feature = "engine")]
                self.media_query_list_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.media_query_list_event_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.character_data_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.cdata_section_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.text_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                // 23 (PR4e post-CharacterData/Text) + 1 (DocumentType) = 24.
                #[cfg(feature = "engine")]
                self.document_type_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                // 24 + 1 (HTMLIFrameElement, PR4f C8) = 25.
                #[cfg(feature = "engine")]
                self.html_iframe_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                // 25 + 1 (HTMLElement, PR5b §C1) = 26.  Spliced in
                // between HTMLIFrameElement.prototype and
                // Element.prototype so `iframe instanceof HTMLElement`
                // holds true (WHATWG §3.2.8).  Follow-up tag-specific
                // prototypes (HTMLDivElement, HTMLAnchorElement, …)
                // will chain here via the same pattern.
                #[cfg(feature = "engine")]
                self.html_element_prototype,
                #[cfg(feature = "engine")]
                self.svg_element_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.svg_animated_string_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.svg_graphics_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.svg_svg_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.svg_a_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.svg_style_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.svg_script_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.mathml_element_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(not(feature = "engine"))]
                None,
                // 26 + 1 (DOMException) = 27.
                #[cfg(feature = "engine")]
                self.dom_exception_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                // 27 + 1 (CustomEvent) = 28.
                #[cfg(feature = "engine")]
                self.custom_event_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                // 28 + 5 (UIEvent family) = 33.
                #[cfg(feature = "engine")]
                self.ui_event_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.mouse_event_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.keyboard_event_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.focus_event_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.input_event_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                // 33 + 4 (non-UIEvent specialized ctors) = 37.
                #[cfg(feature = "engine")]
                self.promise_rejection_event_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.error_event_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.hash_change_event_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.pop_state_event_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                // 37 + 5 (Fetch surface: Headers / Request / Response
                // / ArrayBuffer / Blob) = 42.  Slots past
                // `headers_prototype` are `None` placeholders until
                // the later Fetch prototypes install; the
                // `.iter().flatten()` pattern in `mark_roots` skips
                // them safely, so the array can grow in one step
                // here without committing dead arms piecemeal.
                // Every new trace entry added to a placeholder slot
                // **must** keep the flatten pattern — direct
                // indexing at a `None` slot would mark
                // `ObjectId(0)` erroneously.
                #[cfg(feature = "engine")]
                self.headers_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                // [39] request_prototype / [40] response_prototype
                // land together with the Request / Response ctors.
                #[cfg(feature = "engine")]
                self.request_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.response_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                // [41] array_buffer_prototype / [42] blob_prototype
                // land together with the ArrayBuffer + Blob ctors
                // (follow-up commit in the same tranche).
                #[cfg(feature = "engine")]
                self.array_buffer_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.blob_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.file_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                // 42 + 2 (HTMLCollection + NodeList, PR5b §C3) = 44.
                #[cfg(feature = "engine")]
                self.html_collection_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.node_list_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                // 44 + 2 (NamedNodeMap + Attr, PR5b §C4 / §C4.5) = 46.
                #[cfg(feature = "engine")]
                self.named_node_map_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.attr_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                // D-15 #11-shadow-dom-surface — DocumentFragment.prototype +
                // ShadowRoot.prototype + HTMLSlotElement.prototype.  Same
                // invariant as the prototype roots above: without marking,
                // GC would reclaim the prototype slots between register-time
                // and the next wrapper-creation, leaving subsequent
                // `create_element_wrapper` calls binding fresh wrappers to
                // recycled slots of unrelated types (observed during D-15
                // bring-up — sr.prototype showed up as `createElement`
                // function until this fix landed).
                #[cfg(feature = "engine")]
                self.document_fragment_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.document_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.document_unforgeables,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.shadow_root_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.html_slot_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                // 46 + 2 (DOMTokenList + DOMStringMap) = 48.  Both
                // chain directly to Object.prototype.  Without
                // marking, the prototype gets collected while
                // `dom_token_list_prototype` / `dom_string_map_prototype`
                // retain a stale id; the next `el.classList` /
                // `el.dataset` then binds a fresh wrapper to a
                // recycled slot of an unrelated type.  Same invariant
                // as every other intrinsic prototype in this list.
                #[cfg(feature = "engine")]
                self.dom_token_list_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.dom_string_map_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                // 48 + 2 (PR5-typed-array §C1/C2: %TypedArray% abstract
                // + DataView) = 50.  The 11 concrete subclass
                // prototypes used to live here as cfg-gated slots; SP14
                // moved them into the chained
                // `subclass_array_proto_roots` slice below so adding a
                // 12th subclass is a single `VmInner::subclass_array_prototypes`
                // array bump rather than 22 lines of cfg-gating.
                #[cfg(feature = "engine")]
                self.typed_array_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.data_view_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                // 50 + 2 (PR5a-fetch2: TextEncoder + TextDecoder) = 52.
                // WHATWG Encoding §8 surface; both chain directly to
                // Object.prototype (no shared abstract parent).
                #[cfg(feature = "engine")]
                self.text_encoder_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.text_decoder_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                // 52 + 2 (M4-12 PR-form-url: URLSearchParams + FormData) = 54.
                // Both chain directly to Object.prototype.  Without
                // marking these intrinsic prototypes here, user code
                // that severs the global binding (e.g. `delete
                // globalThis.URLSearchParams`) could let the
                // prototype be collected while `VmInner::
                // url_search_params_prototype` retains a stale id;
                // the next `new URLSearchParams()` would then bind
                // its instance to a recycled slot of an unrelated
                // type.  Same invariant as every other intrinsic
                // prototype in this list.
                #[cfg(feature = "engine")]
                self.url_search_params_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.form_data_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                // 54 + 5 (M4-12 PR5-streams: ReadableStream +
                // DefaultReader + DefaultController + 2 queuing
                // strategies) = 59.  All chain to Object.prototype.
                #[cfg(feature = "engine")]
                self.readable_stream_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.readable_stream_default_reader_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.readable_stream_default_controller_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.count_queuing_strategy_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.byte_length_queuing_strategy_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                // 59 + 1 (M4-12 slot #9.5: URL) = 60.  Chains to
                // `Object.prototype`.  Same invariant as
                // `url_search_params_prototype` above — `delete
                // globalThis.URL` must not let the prototype be
                // collected while `VmInner::url_prototype` retains
                // a stale id.
                #[cfg(feature = "engine")]
                self.url_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                // 60 + 3 (M4-12 slot #11a: AnimationEvent /
                // TransitionEvent / CloseEvent) = 63.  All three
                // chain to `Event.prototype` (sibling subclasses of
                // Event, not UIEvent).  Same `delete globalThis.<X>`
                // invariant as the non-UIEvent specialised ctors at
                // [33..37] — `VmInner::<x>_event_prototype` retains a
                // stale id if the prototype is collected behind a
                // severed global binding.
                #[cfg(feature = "engine")]
                self.animation_event_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.transition_event_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.close_event_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                // 63 + 1 (M4-12 slot #11-mutation-observer:
                // MutationObserver) = 64.  Chains to
                // `Object.prototype`.  Same `delete
                // globalThis.MutationObserver` invariant as the URL
                // prototype above — the
                // `VmInner::mutation_observer_prototype` field
                // retains a stale id otherwise.
                #[cfg(feature = "engine")]
                self.mutation_observer_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                // 64 + 1 (M4-12 slot #11-storage-web:
                // Storage.prototype, WHATWG HTML §12.2.1). Chains to
                // `Object.prototype`. Cached `localStorage` /
                // `sessionStorage` instances are rooted via separate
                // slots below.
                #[cfg(feature = "engine")]
                self.storage_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                // 65 + 1 = 66 (M4-12 slot #11-storage-web:
                // StorageEvent.prototype, WHATWG HTML §12.2.4).
                // Chains to `Event.prototype`.
                #[cfg(feature = "engine")]
                self.storage_event_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                // 66 + 1 = 67 — the Document roots its localStorage holder
                // between script turns even when no script retains it.
                #[cfg(feature = "engine")]
                self.storage_local_instance,
                #[cfg(not(feature = "engine"))]
                None,
                // 67 + 1 = 68 — cached `sessionStorage` Storage
                // instance.  Same lifecycle as
                // `storage_local_instance`.
                #[cfg(feature = "engine")]
                self.storage_session_instance,
                #[cfg(not(feature = "engine"))]
                None,
                // 68 + 4 (M4-12 slot #11-crypto-subtle-min:
                // Crypto.prototype + SubtleCrypto.prototype + cached
                // `crypto` singleton + cached `crypto.subtle` singleton).
                // Prototypes follow the same `delete globalThis.<X>`
                // invariant as every other intrinsic prototype above
                // (`VmInner::crypto_prototype` / `subtle_crypto_prototype`
                // retain stale ids otherwise).  Both instance singletons
                // are rooted here rather than via a wrapper-cache entry
                // because, like Storage, they have no owner Entity to
                // weak-anchor on.  Cleared on `Vm::unbind` to avoid
                // cross-bind leakage.
                #[cfg(feature = "engine")]
                self.crypto_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.subtle_crypto_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                // `CryptoKey.prototype` (`#11-crypto-subtle-full`).
                // Rooted so retained `CryptoKey` instances keep a live
                // prototype; instances are not singletons, so only the
                // prototype is a root.
                #[cfg(feature = "engine")]
                self.crypto_key_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.crypto_instance,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.subtle_crypto_instance,
                #[cfg(not(feature = "engine"))]
                None,
                // 72 + 4 = 76 (S5-2 window-parity): `Screen.prototype` +
                // `VisualViewport.prototype` follow the same `delete
                // globalThis.<X>` invariant as every intrinsic prototype above
                // (the constructor-prototype linkage must not let the prototype
                // collect behind a severed `Screen` / `VisualViewport` global).
                // The two cached singleton instances are rooted here rather than
                // through the global object because `window.screen` /
                // `window.visualViewport` are accessors whose getters return
                // the cached singleton: no property holds the instances, so
                // they need an explicit root.
                // Both SURVIVE `Vm::unbind` (the BATCH-BIND model — `unbind`
                // closes every batch, not only a navigation — so clearing would
                // break `[SameObject]` + drop VisualViewport listeners across
                // batches, Codex R4-B); this explicit root keeps them alive while
                // cached. The document continues from bracket to bracket; a new
                // document in another World has a new `Vm` (the
                // wrapper-lifetime taxonomy in `vm/lifecycle.rs`).
                #[cfg(feature = "engine")]
                self.screen_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.screen_instance,
                #[cfg(not(feature = "engine"))]
                None,
                // The Window's `location`, `document` and `clientInformation`
                // getters answer from these three; no property has to hold the
                // objects.
                #[cfg(feature = "engine")]
                self.location_instance,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.navigator_instance,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.associated_document,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.visual_viewport_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.visual_viewport_instance,
                #[cfg(not(feature = "engine"))]
                None,
                // 76 + 2 = 78 (D-17 `#11-custom-elements-vm`):
                // `customElements` singleton prototype + instance. Same
                // rationale as the crypto pair above: retained because
                // `delete globalThis.customElements` must not collect
                // the prototype that retained registered constructors
                // chain to via their own prototype slot.
                #[cfg(feature = "engine")]
                self.custom_element_registry_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.custom_element_registry_instance,
                #[cfg(not(feature = "engine"))]
                None,
                // 78 + 13 = 91 — slot `#11-tags-T1-v2` HTML form-control
                // prototypes (HTML §4.10).  10 per-tag prototypes + 2
                // live-collection prototypes (HTMLFormControlsCollection
                // / HTMLOptionsCollection) + ValidityState.prototype.
                // All chain through HTMLElement.prototype except the
                // collection prototypes (HTMLCollection.prototype) and
                // ValidityState (Object.prototype).  Same `delete
                // globalThis.<X>` invariant as every other intrinsic
                // prototype above — the matching `VmInner::<x>_prototype`
                // slot retains a stale id otherwise.
                #[cfg(feature = "engine")]
                self.html_label_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.html_optgroup_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.html_legend_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.html_option_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.html_fieldset_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.html_form_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.html_button_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.html_textarea_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.html_select_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.html_input_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.html_form_controls_collection_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.html_options_collection_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.validity_state_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                // 91 + 1 = 92 (M4-12 slot #11-style-declaration:
                // CSSStyleDeclaration.prototype, CSSOM §6.6).  Chains
                // to `Object.prototype`.  Same `delete globalThis.<X>`
                // invariant as every other intrinsic prototype above
                // — `VmInner::css_style_declaration_prototype` retains
                // a stale id if the prototype is collected behind a
                // severed global binding.  PR-A only ships Inline /
                // Computed sources; PR-B's Rule source shares the
                // same prototype, so the entry covers both.
                #[cfg(feature = "engine")]
                self.css_style_declaration_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                // 92 + 4 = 96 (M4-12 slot #11-style-declaration PR-B:
                // CSSStyleSheet / CSSRuleList / CSSStyleRule /
                // StyleSheetList prototypes).  Each chains to
                // `Object.prototype`.  Without these entries the
                // freshly-allocated prototype objects can be collected
                // before the first JS access reaches them through the
                // wrapper chain (the wrapper's `prototype: Some(id)`
                // is not a strong root by itself when the wrapper
                // itself isn't yet referenced).
                #[cfg(feature = "engine")]
                self.css_stylesheet_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.css_rule_list_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.css_style_rule_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.css_media_rule_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.css_supports_rule_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.css_media_list_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.style_sheet_list_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                // 96 + 5 = 101 (M4-12 slot #11-tags-T2a-url-bearing:
                // HTMLAnchorElement / HTMLAreaElement /
                // HTMLImageElement / HTMLScriptElement /
                // HTMLLinkElement prototypes).  Each chains to
                // `HTMLElement.prototype`.
                #[cfg(feature = "engine")]
                self.html_anchor_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.html_area_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.html_image_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.html_script_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.html_link_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                // +3 (M4-12 slot #11-canvas-2d-vm: HTMLCanvasElement /
                // CanvasRenderingContext2D / ImageData prototypes).
                // HTMLCanvasElement.prototype is looked up per canvas-
                // wrapper creation, the context prototype on every
                // getContext, and the ImageData prototype on every
                // getImageData / createImageData / `new ImageData` — so
                // each is read at arbitrary times and must stay rooted
                // here (same `delete globalThis.<X>` invariant as every
                // other intrinsic prototype: the matching
                // `VmInner::<x>_prototype` field retains a stale id
                // otherwise).
                #[cfg(feature = "engine")]
                self.html_canvas_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.canvas_rendering_context_2d_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.image_data_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.offscreen_canvas_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.offscreen_canvas_rendering_context_2d_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                // 101 + 24 = 125 (M4-12 slot #11-tags-T2b-passive:
                // 7 head + 17 grouping prototypes — h1-h6 share one
                // HTMLHeadingElement prototype and blockquote+q
                // share one HTMLQuoteElement prototype, so the field
                // count is 24 rather than 25).  All chain to
                // `HTMLElement.prototype`.
                #[cfg(feature = "engine")]
                self.html_html_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.html_head_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.html_body_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.html_title_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.html_base_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.html_meta_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.html_style_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.html_div_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.html_span_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.html_br_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.html_hr_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.html_pre_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.html_p_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.html_heading_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.html_quote_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.html_olist_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.html_ulist_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.html_li_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.html_dlist_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.html_menu_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.html_map_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.html_picture_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.html_unknown_element_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.html_data_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.html_time_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                // 125 + 6 = 131 (M4-12 slot #11-tags-T2c-table:
                // HTMLTableElement / HTMLTableSectionElement (shared
                // thead/tbody/tfoot) / HTMLTableRowElement /
                // HTMLTableCellElement (shared td/th) /
                // HTMLTableCaptionElement / HTMLTableColElement
                // (shared col/colgroup) prototypes).  Each chains to
                // `HTMLElement.prototype`.
                #[cfg(feature = "engine")]
                self.html_table_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.html_table_section_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.html_table_row_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.html_table_cell_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.html_table_caption_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.html_table_col_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                // 131 + 7 = 138 (slot `#11-tags-T2d-interactive`:
                // HTMLDialogElement / HTMLDetailsElement /
                // HTMLTemplateElement / HTMLDataListElement /
                // HTMLOutputElement / HTMLProgressElement /
                // HTMLMeterElement) = 138.  Each chains to
                // `HTMLElement.prototype`.
                #[cfg(feature = "engine")]
                self.html_dialog_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.html_details_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.html_template_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.html_datalist_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.html_output_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.html_progress_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.html_meter_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                // 138 + 10 = 148 (M4-12 slot `#11-events-misc`:
                // SubmitEvent / FormDataEvent / ToggleEvent /
                // CompositionEvent / ClipboardEvent / ProgressEvent /
                // BeforeUnloadEvent / MessageEvent / WheelEvent /
                // PageTransitionEvent prototypes).  Same `delete
                // globalThis.<X>` invariant as every other intrinsic
                // prototype in this list — the matching
                // `VmInner::<x>_event_prototype` field retains a stale
                // id otherwise.
                #[cfg(feature = "engine")]
                self.submit_event_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.formdata_event_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.toggle_event_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.composition_event_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.clipboard_event_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.progress_event_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.before_unload_event_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.message_event_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.wheel_event_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.page_transition_event_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                // D-9 events-modern-input (slot
                // `#11-events-modern-input`).  148 + 8 = 156.  Eight
                // new prototypes — PointerEvent / DragEvent / Touch /
                // TouchList / TouchEvent / DataTransfer /
                // DataTransferItem / DataTransferItemList.  Without
                // marking, a freshly-allocated wrapper after GC could
                // bind a recycled slot of an unrelated type.
                #[cfg(feature = "engine")]
                self.pointer_event_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.drag_event_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.touch_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.touch_list_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.touch_event_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.data_transfer_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.data_transfer_item_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.data_transfer_item_list_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                // M4-12 slot #11-traversal-and-range-pr-a2-bindings:
                // Range / StaticRange / TreeWalker / NodeIterator
                // prototypes.  Each chains to `Object.prototype`.
                // Without these entries, `delete globalThis.Range`
                // (etc.) can let the prototype be swept while
                // `VmInner::range_prototype` (etc.) retains a stale
                // id — the next `cloneRange()` /
                // `document.createTreeWalker()` would bind its
                // wrapper to a recycled slot of an unrelated type.
                // Copilot R14: NodeFilter is a constants-namespace
                // object, not a constructable interface, so no
                // matching `node_filter_prototype` field exists.
                #[cfg(feature = "engine")]
                self.range_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.static_range_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.tree_walker_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.node_iterator_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                // 160 + 1 (D-8 PR-B `#11-traversal-and-range-pr-b-selection`:
                // `Selection.prototype`) = 161.  The wrapper and its
                // current range are roots of `HostData::gc_root_object_ids`.
                #[cfg(feature = "engine")]
                self.selection_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                // 161 + 2 = 163 (slot `#11-net-ws-sse`:
                // `WebSocket.prototype` + `EventSource.prototype`).
                // Each chains to `EventTarget.prototype` (since
                // `#11-realtime-event-listeners`, so `addEventListener`
                // / `removeEventListener` / `dispatchEvent` are
                // inherited).  Per-instance listeners (on* handlers +
                // every `addEventListener` registration) live in the
                // unified `VmInner::vm_event_listeners` home, traced through
                // `HostData::listener_store`; the prototypes themselves
                // are rooted here because the matching
                // `VmInner::<x>_prototype` slot retains a stale id
                // otherwise (same `delete globalThis.WebSocket`
                // invariant as every other intrinsic prototype above).
                #[cfg(feature = "engine")]
                self.websocket_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.event_source_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                // M4-12 slot #11-dom-rect-readonly: DOMRectReadOnly /
                // DOMRect prototypes (W3C Geometry §3).  Both chain to
                // `Object.prototype`.  Rooted here because the
                // `VmInner::dom_rect_*_prototype` slots retain a stale
                // id if the prototype is collected behind a severed
                // global binding (same `delete globalThis.DOMRect`
                // invariant as every other intrinsic prototype above) —
                // load-bearing once a host-side allocator (D-22) mints
                // DOMRects without a live global ctor.
                #[cfg(feature = "engine")]
                self.dom_rect_readonly_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.dom_rect_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                // M4-12 slot #11-resize-observer-vm: ResizeObserver.prototype
                // (W3C Resize Observer §2.1).  Chains to `Object.prototype`.
                // Same `delete globalThis.ResizeObserver` invariant as
                // every other intrinsic prototype above — the
                // `VmInner::resize_observer_prototype` slot retains a
                // stale id if the prototype is collected behind a
                // severed global binding.
                #[cfg(feature = "engine")]
                self.resize_observer_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                // M4-12 slot #11-intersection-observer-vm:
                // IntersectionObserver.prototype (W3C Intersection
                // Observer §2.2).  Same rationale as
                // `resize_observer_prototype` above.
                #[cfg(feature = "engine")]
                self.intersection_observer_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                // M4-12 slot #11-indexed-db-vm: the 12 IndexedDB interface
                // prototypes are cached in `VmInner` and reused for every
                // host-created IDB object, so they must be rooted here —
                // otherwise deleting/severing a global IDB constructor could
                // let its cached prototype be swept while `VmInner` still hands
                // out its (now-recycled) `ObjectId` to later
                // `indexedDB.open()` results.
                #[cfg(feature = "engine")]
                self.idb_factory_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.idb_request_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.idb_open_db_request_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.idb_database_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.idb_object_store_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.idb_transaction_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.idb_key_range_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.idb_record_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.idb_index_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.idb_cursor_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.idb_cursor_with_value_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.idb_version_change_event_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                // Cache API (D-19 PR-1): root the cached `CacheStorage` /
                // `Cache` interface prototypes so `delete globalThis.caches`
                // / `delete globalThis.Cache` cannot let them be swept while
                // `VmInner::cache_*_prototype` still hands the (recycled)
                // `ObjectId` to the next `caches.open()` — same defensive
                // invariant as the IDB / intrinsic prototype slots above.
                #[cfg(feature = "engine")]
                self.cache_storage_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.cache_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                // Service Worker realm (D-19 PR-2): root the SW scope + event
                // (`ExtendableEvent`/`FetchEvent`) + `Clients`/`Client`
                // interface prototypes so `delete globalThis.FetchEvent` etc.
                // cannot sweep a prototype while `VmInner` still hands its
                // (recycled) `ObjectId` to the next UA-built SW event/client.
                #[cfg(feature = "engine")]
                self.service_worker_scope_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.extendable_event_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.fetch_event_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.clients_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.client_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.headers_iterator_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.params_iterator_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.form_iterator_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                // Builtin prototypes and host objects the VM keeps using by
                // id, whatever script has done to the global bindings.
                self.function_has_instance,
                #[cfg(feature = "engine")]
                self.worker_scope_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.wasm_module_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.wasm_instance_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.wasm_memory_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.wasm_table_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.wasm_global_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.file_list_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.dom_string_list_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.sw_registration_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.sw_worker_prototype,
                #[cfg(not(feature = "engine"))]
                None,
                #[cfg(feature = "engine")]
                self.sw_container,
                #[cfg(not(feature = "engine"))]
                None,
            ],
            #[cfg(feature = "engine")]
            subclass_array_proto_roots: &self.subclass_array_prototypes,
            #[cfg(not(feature = "engine"))]
            subclass_array_proto_roots: &[],
            #[cfg(feature = "engine")]
            subclass_array_ctor_roots: &self.subclass_array_ctors,
            #[cfg(not(feature = "engine"))]
            subclass_array_ctor_roots: &[],
            global_object: self.global_object,
            global_declarative: &self.global_declarative,
            html_element_constructor: self.html_element_constructor,
            object_constructor: self.object_constructor,
            upvalues: &self.upvalues,
            objects: &self.objects,
            host_data: self.host_data.as_deref(),
            microtask_queue: &self.microtask_queue,
            current_microtask: self.current_microtask.as_ref(),
            pending_rejections: &self.pending_rejections,
            timer_queue: &self.timer_queue,
            current_timer: self.current_timer.as_ref(),
            #[cfg(feature = "engine")]
            navigation: &self.navigation,
            #[cfg(feature = "engine")]
            abort_signal_states: &self.abort_signal_states,
            #[cfg(feature = "engine")]
            request_states: &self.request_states,
            #[cfg(feature = "engine")]
            attr_states: &self.attr_states,
            #[cfg(feature = "engine")]
            response_states: &self.response_states,
            #[cfg(feature = "engine")]
            form_data_states: &self.form_data_states,
            #[cfg(feature = "engine")]
            readable_stream_states: &self.readable_stream_states,
            #[cfg(feature = "engine")]
            readable_stream_reader_states: &self.readable_stream_reader_states,
            #[cfg(feature = "engine")]
            body_streams: &self.body_streams,
            #[cfg(feature = "engine")]
            url_states: &self.url_states,
            #[cfg(feature = "engine")]
            usp_parent_url: &self.usp_parent_url,
            #[cfg(feature = "engine")]
            data_transfer_states: &self.data_transfer_states,
            #[cfg(feature = "engine")]
            touch_states: &self.touch_states,
            #[cfg(feature = "engine")]
            touch_list_states: &self.touch_list_states,
            #[cfg(feature = "engine")]
            pending_tasks: &self.pending_tasks,
            #[cfg(feature = "engine")]
            deferred_tasks: &self.deferred_tasks,
            #[cfg(feature = "engine")]
            active_cssom_rule_ids: &active_cssom_rule_ids,
            #[cfg(feature = "engine")]
            pending_fetches: &self.pending_fetches,
            #[cfg(feature = "engine")]
            idb_unfinished: &self.idb_unfinished,
            #[cfg(feature = "engine")]
            idb_transaction_states: &self.idb_transaction_states,
            #[cfg(feature = "engine")]
            idb_request_states: &self.idb_request_states,
            #[cfg(feature = "engine")]
            dispatched_events: &self.dispatched_events,
        };

        self.gc_work_list.clear();
        let mut modules =
            ModuleMarker::new(&self.modules, &self.compiled_functions, &mut module_marks);

        mark_roots(
            &roots,
            &mut self.gc_object_marks,
            &mut self.gc_upvalue_marks,
            &mut modules,
            &mut self.gc_work_list,
        );

        // Service Worker realm (D-19 PR-2): root the in-flight `respondWith` /
        // `waitUntil` promises.  They live ONLY in these side-stores during a
        // single event's dispatch+pump window (`sw_thread::run_fetch` /
        // `run_lifecycle` remove the entry afterward), and the
        // `respondWith`/`waitUntil` native returns control to the listener
        // body (which runs with GC enabled) before the SW loop reads them
        // back — so a GC mid-listener would otherwise sweep a promise still
        // owed to the loop.  A no-op (empty maps) outside that window.  The
        // event objects themselves are `ObjectKind::Event`, rooted via the
        // operand stack + `dispatched_events`; only their side-store promises
        // need this explicit root.
        #[cfg(feature = "engine")]
        {
            let marks = &mut self.gc_object_marks;
            let work = &mut self.gc_work_list;
            for state in self.fetch_event_states.values() {
                if let Some(promise) = state.response_promise {
                    super::mark_object(promise, marks, work);
                }
            }
            for state in self.extendable_event_states.values() {
                for &promise in &state.lifetime_promises {
                    super::mark_object(promise, marks, work);
                }
            }
            // `navigator.serviceWorker` client (D-19 PR-3) — a pending
            // `register()` / `unregister()` / `ready` promise is reachable
            // ONLY through these side-stores until it settles, so force-mark
            // them (the `pending_fetches` discipline; never value-swept,
            // drained on settle).
            for promises in self.pending_registration_promises.values() {
                for &promise in promises {
                    super::mark_object(promise, marks, work);
                }
            }
            for promises in self.pending_unregister_promises.values() {
                for &promise in promises {
                    super::mark_object(promise, marks, work);
                }
            }
            if let Some(promise) = self.sw_ready_promise {
                super::mark_object(promise, marks, work);
            }
            // Live SW registrations keep their interned `ServiceWorkerRegistration`
            // / `ServiceWorker` wrappers alive (so identity survives GC): the
            // seam mark loop deliberately SKIPS the `Scope`-owned wrappers
            // (`NoProactiveMark`), so walk the registry and mark each live
            // (scope, kind) wrapper directly via the wrapper store (R2-3; the
            // `fetch_event_states` precedent above).  `get_wrapper` is a `&self`
            // method that would conflict with the `marks`/`work` borrows, so the
            // store is read field-wise.
            if let Some(hd) = self.host_data.as_deref() {
                for entry in self.sw_registrations.values() {
                    for kind in [
                        super::super::wrapper_intern::WrapperKind::ServiceWorkerRegistration,
                        super::super::wrapper_intern::WrapperKind::ServiceWorker,
                    ] {
                        let key =
                            super::super::wrapper_intern::WrapperKey::scope(entry.scope_sid, kind);
                        if let Some(&id) = hd.wrapper_store.get(&key) {
                            super::mark_object(id, marks, work);
                        }
                    }
                }
            }
        }

        // Keepalive seam (`#11-eventtarget-listener-keepalive-rooting`): mark
        // every non-Node `EventTarget` whose spec keepalive rule holds (a
        // `MediaQueryList` with a live `change` listener; the
        // `AbortSignal.timeout` signals, routed here from the former
        // `mark_roots` pass (j)).  `keepalive_survivors` reads `&self` and
        // returns the owned survivor set (see it for the two-phase borrow split
        // that lets this coexist with the live `roots` snapshot); the mark then
        // runs under the disjoint `&mut` bit-vectors, like the SW-realm block
        // above.  Before `trace_work_list` so a marked signal's
        // `abort_signal_states` fan-out is traced.
        #[cfg(feature = "engine")]
        let dependent_candidates = {
            let (keep, candidates) = super::keepalive::keepalive_survivors(self);
            let marks = &mut self.gc_object_marks;
            let work = &mut self.gc_work_list;
            for id in keep {
                super::mark_object(id, marks, work);
            }
            candidates
        };

        // Copilot R8: empty fallbacks when HostData is absent — the
        // TreeWalker / NodeIterator trace fan-out arms can never
        // fire in that case (instances are stored only in HostData),
        // so the empty maps are observably dead.
        #[cfg(feature = "engine")]
        let empty_tree_walker_states = std::collections::HashMap::new();
        #[cfg(feature = "engine")]
        let empty_walker_instances: std::collections::HashMap<u64, ObjectId> =
            std::collections::HashMap::new();
        #[cfg(feature = "engine")]
        let empty_iter_shared: std::sync::Arc<
            std::sync::Mutex<std::collections::HashMap<u64, elidex_dom_api::NodeIteratorState>>,
        > = std::sync::Arc::new(std::sync::Mutex::new(std::collections::HashMap::new()));
        #[cfg(feature = "engine")]
        let empty_iter_instances: std::collections::HashMap<u64, ObjectId> =
            std::collections::HashMap::new();

        #[cfg(feature = "engine")]
        let (tw_states, tw_instances, iter_shared, iter_instances) = match self.host_data.as_deref()
        {
            Some(hd) => (
                hd.tree_walker_states_ref(),
                hd.tree_walker_instances_ref(),
                hd.node_iterator_states_shared_ref(),
                hd.node_iterator_instances_ref(),
            ),
            None => (
                &empty_tree_walker_states,
                &empty_walker_instances,
                &empty_iter_shared,
                &empty_iter_instances,
            ),
        };

        // D-12 `#11-net-ws-sse` — WebSocket / EventSource handler

        // `#11-wrapper-identity-seam` — the `<input>.files` FileList
        // `[SameObject]` cache is now interned in `hd.wrapper_store`
        // (keyed by `WrapperKey::object(input_id, FileList)`).  The
        // `<input>` `HostObject` trace arm marks the cached FileList
        // through this store (`MarkAgent::ViaOwnerTrace`).  Empty
        // fallback when HostData is unbound — no input wrapper can
        // exist then.
        #[cfg(feature = "engine")]
        let empty_wrapper_store: std::collections::HashMap<
            super::super::wrapper_intern::WrapperKey,
            ObjectId,
        > = std::collections::HashMap::new();
        #[cfg(feature = "engine")]
        let wrapper_store_ref = match self.host_data.as_deref() {
            Some(hd) => &hd.wrapper_store,
            None => &empty_wrapper_store,
        };

        // S5-3c — observer `(callback, instance)` binding maps.  The
        // `ObjectKind::Observer` trace arm marks a reachable observer instance's
        // `binding.callback` (ownership edge) so the callback survives while the
        // instance is reachable.  Empty fallback when unbound (no observer
        // wrapper can be reachable then — the binding maps live on HostData).
        #[cfg(feature = "engine")]
        let empty_observer_bindings: std::collections::HashMap<
            u64,
            super::super::host::observer_common::ObserverBinding,
        > = std::collections::HashMap::new();
        #[cfg(feature = "engine")]
        let (mo_bindings_ref, ro_bindings_ref, io_bindings_ref) = match self.host_data.as_deref() {
            Some(hd) => (
                &hd.mutation_observer_bindings,
                &hd.resize_observer_bindings,
                &hd.intersection_observer_bindings,
            ),
            None => (
                &empty_observer_bindings,
                &empty_observer_bindings,
                &empty_observer_bindings,
            ),
        };

        let weak = trace_work_list(
            roots.objects,
            #[cfg(test)]
            self.gc_every_allocation,
            roots.upvalues,
            &self.private_elements,
            #[cfg(feature = "engine")]
            roots.abort_signal_states,
            #[cfg(feature = "engine")]
            &dependent_candidates,
            #[cfg(feature = "engine")]
            &self.vm_event_listeners,
            #[cfg(feature = "engine")]
            self.host_data.as_deref(),
            #[cfg(feature = "engine")]
            roots.request_states,
            #[cfg(feature = "engine")]
            roots.attr_states,
            #[cfg(feature = "engine")]
            roots.response_states,
            #[cfg(feature = "engine")]
            roots.form_data_states,
            #[cfg(feature = "engine")]
            roots.readable_stream_states,
            #[cfg(feature = "engine")]
            roots.readable_stream_reader_states,
            #[cfg(feature = "engine")]
            roots.body_streams,
            #[cfg(feature = "engine")]
            roots.url_states,
            #[cfg(feature = "engine")]
            roots.usp_parent_url,
            #[cfg(feature = "engine")]
            roots.data_transfer_states,
            #[cfg(feature = "engine")]
            roots.touch_states,
            #[cfg(feature = "engine")]
            roots.touch_list_states,
            #[cfg(feature = "engine")]
            tw_states,
            #[cfg(feature = "engine")]
            tw_instances,
            #[cfg(feature = "engine")]
            iter_shared,
            #[cfg(feature = "engine")]
            iter_instances,
            #[cfg(feature = "engine")]
            &self.file_list_data,
            #[cfg(feature = "engine")]
            &self.file_reader_data,
            #[cfg(feature = "engine")]
            wrapper_store_ref,
            #[cfg(feature = "engine")]
            &mut cssom,
            #[cfg(feature = "engine")]
            &self.wasm_instance_storage,
            #[cfg(feature = "engine")]
            &self.wasm_memory_storage,
            #[cfg(feature = "engine")]
            &self.wasm_table_storage,
            #[cfg(feature = "engine")]
            &self.wasm_global_storage,
            #[cfg(feature = "engine")]
            &self.wasm_exported_func_storage,
            #[cfg(feature = "engine")]
            &self.wasm_backed_buffers,
            #[cfg(feature = "engine")]
            &self.idb_request_states,
            #[cfg(feature = "engine")]
            &self.idb_transaction_states,
            #[cfg(feature = "engine")]
            &self.idb_object_store_states,
            #[cfg(feature = "engine")]
            &self.idb_index_states,
            #[cfg(feature = "engine")]
            &self.idb_cursor_states,
            #[cfg(feature = "engine")]
            &self.idb_record_states,
            #[cfg(feature = "engine")]
            &self.crypto_key_js_cache,
            #[cfg(feature = "engine")]
            mo_bindings_ref,
            #[cfg(feature = "engine")]
            ro_bindings_ref,
            #[cfg(feature = "engine")]
            io_bindings_ref,
            &mut self.gc_object_marks,
            &mut self.gc_upvalue_marks,
            &mut modules,
            &mut self.gc_work_list,
        );

        // Remove dead weak keys at the fixed point before IDs can be reused.
        weak.prune(&mut self.objects, &self.gc_object_marks);
        #[cfg(feature = "engine")]
        if let Some(hd) = self.host_data.as_deref_mut().filter(|hd| hd.is_bound()) {
            hd.session().detached_rules.retain(&cssom.live_removed);
        }

        self.outstanding_rejections
            .retain(|id| super::bit_get(&self.gc_object_marks, id.0));

        // 3. Sweep phase.
        let live_count = sweep_objects(
            &mut self.objects,
            &mut self.free_objects,
            &mut self.private_elements,
            &self.gc_object_marks,
        );
        sweep_upvalues(
            &mut self.upvalues,
            &mut self.free_upvalues,
            &self.gc_upvalue_marks,
        );
        self.modules.sweep(module_marks);

        // 4. Side-store prune (`prune.rs`).
        #[cfg(feature = "engine")]
        {
            let connections = self.idb_database_states.len();
            self.prune_side_stores();
            if self.idb_database_states.len() < connections {
                self.idb_recheck_queues();
            }
        }

        // 5. IC invalidation.
        invalidate_ics(&mut self.compiled_functions, &self.gc_object_marks);

        // 6. Reset allocation counter and adjust threshold.
        self.gc_bytes_since_last = 0;
        self.gc_threshold = (live_count * 128).max(32768);
    }
}
