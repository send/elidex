//! Inert-document construction — HTML §8.5.1 `DOMParser.parseFromString`
//! (the `text/html` path, which §8.5.1 routes through the §13.2 document
//! parser).
//!
//! [`parse_into_inert_document`] is the engine-independent home for the
//! whole "build an inert Document from a markup string" ALGORITHM, lifted
//! out of `elidex-js`'s `vm/host/dom_parser.rs` (CLAUDE.md Layering
//! mandate — `vm/host/` is marshalling-only; DOM-semantics algorithms,
//! including the *decision of which structural-fact reconcilers to re-run*,
//! live engine-indep). The VM's `parseFromString` native now reduces to:
//! brand-check, ToString the args, validate the MIME, resolve the caller
//! URL, call this primitive, wrap the returned entity.
//!
//! `elidex-form` is the correct crate for this: it is the lowest
//! engine-independent crate that can reach ALL three layers the build
//! touches — `elidex_html_parser::parse_detached_html` (the §11.3
//! strict-first document parse), `elidex_dom_api::initialize_base_url_for_document`
//! (the §2.4.3 base-URL finalizer), and this crate's own
//! [`create_form_control_state`] (the §4.10
//! form-control-state attach). The crate DAG is
//! `form → dom-api → script-session → ecs`, so none of these calls inverts
//! layering (script-session / dom-api do not depend on form — no cycle).

use elidex_ecs::{Attributes, DispatcherTake, EcsDom, Entity, ScriptState};
use elidex_plugin::SandboxingFlagSet;
use elidex_script_session::{apply_set_inner_html, SetInnerHtmlOptions};
use url::Url;

use crate::create_form_control_state;

/// HTML §8.5.1 — create an **inert** Document (no browsing context,
/// scripting disabled) from a `markup` string, finalized with the
/// structural-fact-derived state a real parse would attach, and return the
/// Document entity.
///
/// `caller_base_url` is the calling document's URL (HTML §8.5.1 step 3:
/// "Let document be a new Document, whose … URL is relevantDocument's URL", with
/// relevantDocument from step 2), used as the base-URL fallback when
/// the parsed markup has no `<base href>`: a `<base>`-less DOMParser document
/// then resolves relative URLs against the CALLER's page, not `about:blank`.
///
/// The build runs against the `dom`'s existing world but does NOT clobber the
/// page's cached `document_root` (the throwaway document is a separate
/// `NodeKind::Document` entity from [`EcsDom::create_document_with_type`]). It is
/// performed inside a [`DispatcherTake`] window — see the inert discipline
/// below — so the construction fires no script-activation reactions; the
/// window is closed before returning, so the RETURNED
/// document is live (observers / mutations JS adds *after* `parseFromString`
/// still fire).
///
/// # Inert-document discipline (HTML §8.5.1, §13.2.4.5 scripting disabled)
///
/// A DOMParser document has no browsing context and scripting is disabled,
/// so its construction must fire NO mutation reactions. Tree mutations run
/// against a target rooted at a `NodeKind::Document`
/// (so `is_connected` is true) and would otherwise drive the live page
/// dispatcher that `Vm::bind` installs — firing Insert events, custom-element
/// reactions, and Range side effects for an inert document. This is
/// JS-OBSERVABLE: a custom element in the parsed markup whose name matches a
/// registered definition would be `try-to-upgrade`'d on the connected Insert
/// (constructor runs → connectedCallback fires) — exactly the inert-document
/// violation §8.5.1 forbids. So the whole build runs inside one
/// [`DispatcherTake`] window, including the rollback of a rejected strict tree.
/// A panic in the build drops the guard, which puts the dispatcher back.
///
/// ## Structural-fact reconcilers re-run here vs. script-activation suppressed
///
/// The dispatcher suppression silences ALL seven mutation consumers
/// (`elidex_js::vm::consumer_dispatcher`) for the inert build. One event is not
/// silenced but deferred: the build's `MutationEvent::SubtreeCreated` with the cause
/// `FragmentParse` is queued in the window and dispatched at its close (T3-pre memo
/// §4.4), after the build. The event-handler consumer processes the build's
/// elements then (below); that runs no script. Those consumers
/// split into two classes, and only one class must be re-run document-scoped
/// here — this is the engine-indep home for that DOM-semantics decision (it
/// closes the "host owns the reconciler list" trap):
///
///   * **STRUCTURAL-FACT reconcilers** — DOM facts a real parse would set that
///     are INDEPENDENT of scripting (`.value`, `baseURI`). These MUST run even
///     for an inert §8.5.1 document. Exactly two:
///     `FormControlReconciler` (FCS attach) and `BaseUrlMaintainer`
///     (`<base href>` → `DocumentBaseUrl`). Both are re-run document-scoped
///     below.
///   * **SCRIPT-ACTIVATION reconcilers** — these run scripts / compile handlers
///     and MUST STAY suppressed for an inert document (no browsing context,
///     scripting disabled): `CustomElementReactionConsumer` (constructor +
///     connectedCallback upgrade). `EventHandlerAttributeConsumer` stays off
///     during the build and processes the created elements' `on*` content
///     attributes when the window closes: HTML §8.1.8.1 *synchronize event
///     handlers* has no scripting test, so the raw handler is set at creation.
///     Nothing compiles: the document has no browsing context (HTML §8.5.1
///     `parseFromString` step 4's note: "Since document does not have a browsing
///     context, scripting is disabled."), so *get the current value of the event
///     handler* step 3.2 returns null.
///
/// The remaining three consumers need NO init here: `LiveRangeBridge` /
/// `NodeIteratorAdjuster` track JS-allocated handles that can only exist
/// post-bind (nothing to seed for a fresh document), and `CanvasReconciler`
/// is AttributeChange-only with initial canvas state seeded at element
/// creation. So `{FCS, base-url}` is the COMPLETE structural-fact set for the
/// inert throwaway document — this CLOSES the reconciler class (no per-round
/// reconciler gap left).
///
/// # Deferred — persistent post-return inertness
///
/// The document is inert DURING the build, but the dispatcher is shared with
/// the page and restored on return, so LATER mutations on the returned
/// document run through the page's script-activation consumers. Keeping the
/// returned document permanently inert per §8.5.1 requires an engine-wide
/// inert-document scripting MARKER that every dispatcher consumer gates on —
/// a larger feature deferred to `#11-domparser-full-document-parse-fidelity`
/// (persistent inert-document state). This primitive keeps today's behavior
/// (inert during build only).
///
/// Returns None if a failed strict document could not be reclaimed safely.
/// XML still uses the provisional HTML fragment tree until real XML parsing lands.
#[must_use]
pub fn parse_into_inert_document(
    dom: &mut EcsDom,
    markup: impl Into<elidex_plugin::DomString>,
    caller_base_url: &Url,
    kind: elidex_ecs::DocumentKind,
    content_type: &str,
) -> Option<Entity> {
    let mut window = DispatcherTake::open(dom);
    let markup = markup.into();
    let doc = match kind {
        elidex_ecs::DocumentKind::Html => {
            let options = elidex_html_parser::ParseDocumentOptions {
                scripting_enabled: false,
                allow_declarative_shadow: false,
            };
            let Some(doc) = elidex_html_parser::parse_detached_html(options, &markup, &mut window)
            else {
                window.close();
                return None;
            };
            doc
        }
        elidex_ecs::DocumentKind::Xml => {
            let dom = window.dom();
            let doc = dom.create_document_with_type(kind, content_type);
            let html = dom.create_element_with_owner(
                "html",
                Attributes::default(),
                dom.node_document_for_new_nodes(doc),
            );
            let _ = dom.append_child(doc, html);
            let _ = apply_set_inner_html(
                dom,
                html,
                &markup,
                SetInnerHtmlOptions {
                    scripting: elidex_script_session::ScriptingContext::Inert,
                    whole_document: true,
                    ..SetInnerHtmlOptions::default()
                },
            );
            doc
        }
    };
    let dom = window.dom();

    // HTML §13.2.6.4.8 prepares each script at its end tag. None runs, but one
    // that is empty or of an unknown type does not count as started, so it may
    // run after it has been filled in and moved to another document.
    for entity in crate::init::collect_template_inclusive_descendants(dom, doc) {
        if dom.world().get::<&ScriptState>(entity).is_ok() {
            let prepared =
                elidex_script_element::prepare(dom, entity, None, SandboxingFlagSet::unsandboxed());
            debug_assert!(
                prepared.is_none(),
                "no script runs without a browsing context"
            );
        }
    }

    // === Inert-document STRUCTURAL-FACT finalization (see fn docs) ===

    // --- FormControlReconciler (FCS) ---
    // Attach `FormControlState` to the parsed form controls, SUBTREE-SCOPED to
    // ONLY the throwaway document's descendants (NOT whole-dom
    // `init_form_controls`, which would clobber the shared page document's
    // form-control state — wiping every live page `<input>`/`<select>`/
    // `<textarea>`'s dirty-value flag / user-typed `.value` / checkedness).
    // `create_form_control_state` is a PURE component attach (NO custom-element
    // upgrade / NO script reactions), so doing it inside the suppressed window
    // preserves the inert guarantee. Two-phase (collect-then-mutate): the walker
    // borrows `&self` but `create_form_control_state` needs `&mut dom`, so the
    // entity ids are buffered first to avoid the borrow conflict.
    // Frontier = the document's descendants PLUS every `<template>`'s content
    // fragment (the crate-local helper `collect_template_inclusive_descendants`, `init.rs`): template
    // contents are a detached `DocumentFragment` (HTML §4.12.3) that
    // `for_each_shadow_inclusive_descendant` alone misses, so a control inside a
    // `<template>` would otherwise never receive `FormControlState` (Codex R5).
    // Subtree-scoped (NOT whole-world `init_form_controls`) to avoid clobbering
    // the shared page document.
    for entity in crate::init::collect_template_inclusive_descendants(dom, doc) {
        let _ = create_form_control_state(dom, entity);
    }
    elidex_form_core::settle_created_selects(dom, doc);

    // --- BaseUrlMaintainer (base URL) ---
    // Derive the throwaway document's `DocumentBaseUrl` from any parsed
    // `<base href>` (HTML §2.4.3), document-scoped to `doc`, via the engine-indep
    // base-url finalizer shared with the bind path (one-issue-one-way). The
    // `caller_base_url` fallback (§8.5.1 step 3) is used both to resolve a
    // relative `<base href>` and as the document base URL when there is no
    // `<base href>` at all — so a `<base>`-less parsed document resolves relative
    // URLs against the CALLER's page, not `about:blank`. Like FCS this is a PURE
    // component attach (NO script reactions), safe inside the suppressed window.
    //
    // BOUNDARY (`#11-document-base-url`): `caller_base_url` is a one-shot SEED
    // for `DocumentBaseUrl` only — it is NOT stored as this document's URL fact.
    // This document has no `AboutBaseUrl`, so `fallback_base_url` is
    // `about:blank` for it, and that is what the other readers of the fallback
    // take: the `<base>.href` IDL getter (`href_accessor::href_environment`)
    // and any POST-return `<base>` insert/remove/attribute reconcile (the live
    // `BaseUrlMaintainer` arms). So §8.5.1 step 3 ("the new Document's URL is
    // the caller's") is applied to `baseURI` but only PARTIALLY to those derived
    // paths.
    elidex_dom_api::initialize_base_url_for_document(dom, doc, caller_base_url);

    let advanced = dom.advance_document_loading(doc, elidex_ecs::DocumentLoading::Inert);
    debug_assert!(advanced);
    window.close();
    Some(doc)
}

#[cfg(test)]
mod tests {
    use super::*;
    use elidex_dom_api::element::document_base::document_base_url;
    use elidex_ecs::ElementNameQuery;

    fn parse_html(dom: &mut EcsDom, markup: &str, url: &Url) -> Entity {
        parse_into_inert_document(
            dom,
            markup,
            url,
            elidex_ecs::DocumentKind::Html,
            "text/html",
        )
        .expect("HTML document")
    }

    /// A `<base href>`-less inert document adopts the CALLER URL as its base
    /// (HTML §8.5.1 step 3), NOT `about:blank` — the R3-F1 fix.
    #[test]
    fn parse_into_inert_document_uses_caller_url_as_base_fallback() {
        let mut dom = EcsDom::new();
        let _page = dom.create_document_root();
        let caller = Url::parse("https://example.com/dir/page.html").unwrap();

        let doc = parse_html(&mut dom, "<a href=\"p.html\">x</a>", &caller);

        // No <base> in the markup → the document's base URL is the caller URL.
        assert_eq!(document_base_url(&dom, doc), caller);
    }

    #[test]
    fn inert_readiness_belongs_to_the_parsed_document() {
        use elidex_script_session::{DomApiHandler, SessionCore};

        let mut dom = EcsDom::new();
        let page = dom.create_document_root();
        assert!(dom.advance_document_loading(page, elidex_ecs::DocumentLoading::Building));
        let doc = parse_html(&mut dom, "<p></p>", &elidex_ecs::about_blank_url());
        let mut session = SessionCore::new();
        for (receiver, expected) in [(doc, "interactive"), (page, "loading")] {
            let state = elidex_dom_api::GetReadyState
                .invoke(receiver, &[], &mut session, &mut dom)
                .unwrap();
            assert_eq!(state, elidex_plugin::JsValue::String(expected.into()));
        }
        assert!(!dom.is_completely_loaded(doc));
        assert!(!dom.advance_document_loading(doc, elidex_ecs::DocumentLoading::Waiting));
    }

    /// A parsed `<base href>` overrides the caller-URL fallback (HTML §2.4.3
    /// first-base rule), and a relative `<base href>` resolves against the
    /// caller URL.
    #[test]
    fn parse_into_inert_document_honors_parsed_base_href() {
        let mut dom = EcsDom::new();
        let _page = dom.create_document_root();
        let caller = Url::parse("https://example.com/dir/page.html").unwrap();

        let doc = parse_html(
            &mut dom,
            "<head><base href=\"https://other.example/sub/\"></head><body></body>",
            &caller,
        );
        assert_eq!(
            document_base_url(&dom, doc).as_str(),
            "https://other.example/sub/"
        );
    }

    /// The returned entity is a distinct Document, not the page's
    /// `document_root` (does not clobber it).
    #[test]
    fn parse_into_inert_document_does_not_clobber_page_root() {
        let mut dom = EcsDom::new();
        let page = dom.create_document_root();
        let caller = Url::parse("https://example.com/").unwrap();

        let doc = parse_html(&mut dom, "<div></div>", &caller);

        assert_ne!(doc, page);
        assert_eq!(dom.document_root(), Some(page));
    }

    /// A parsed form control gets `FormControlState` attached (its `.value`
    /// reflects the `value` attribute) — the structural-fact FCS reconciler
    /// ran document-scoped.
    #[test]
    fn parse_into_inert_document_attaches_form_control_state() {
        use crate::FormControlState;
        let mut dom = EcsDom::new();
        let _page = dom.create_document_root();
        let caller = Url::parse("https://example.com/").unwrap();

        let doc = parse_html(&mut dom, "<input value=x>", &caller);

        // Locate the parsed <input> and confirm it carries FormControlState.
        let mut found = None;
        dom.for_each_shadow_inclusive_descendant(doc, &mut |e| {
            if dom.matches_element_name(e, ElementNameQuery::Html("input")) {
                found = Some(e);
            }
        });
        let input = found.expect("parsed <input> present");
        let fcs = dom
            .world()
            .get::<&FormControlState>(input)
            .expect("FormControlState attached to parsed input");
        assert_eq!(fcs.value(), "x");
    }

    /// A panic inside the build leaves the caller's dispatcher installed.
    #[test]
    fn parse_into_inert_document_restores_dispatcher_on_unwind() {
        use std::panic::{catch_unwind, AssertUnwindSafe};
        use std::sync::atomic::{AtomicUsize, Ordering};
        use std::sync::Arc;

        struct CountingDispatcher(Arc<AtomicUsize>);
        impl elidex_ecs::MutationDispatcher for CountingDispatcher {
            fn dispatch(&mut self, _: &elidex_ecs::MutationEvent<'_>, _: &mut EcsDom) {
                self.0.fetch_add(1, Ordering::SeqCst);
            }
        }

        let mut dom = EcsDom::new();
        let page = dom.create_document_root();
        let caller = Url::parse("https://example.com/").unwrap();
        let count = Arc::new(AtomicUsize::new(0));
        dom.set_mutation_dispatcher(Box::new(CountingDispatcher(count.clone())));

        // The first append inside the window links the `<html>` root.
        dom.arm_append_panic_fixture(1);
        let payload = catch_unwind(AssertUnwindSafe(|| {
            parse_html(&mut dom, "<p></p>", &caller)
        }))
        .expect_err("the armed append panics inside the build");
        let message = payload
            .downcast_ref::<&str>()
            .copied()
            .or_else(|| payload.downcast_ref::<String>().map(String::as_str))
            .unwrap_or_default();
        assert!(
            message.contains("append-panic fixture fired"),
            "the unwind comes from the fixture, not another panic: {message:?}"
        );

        assert_eq!(count.load(Ordering::SeqCst), 0, "nothing fired inside");
        let owner = dom.node_document_for_new_nodes(page);
        let extra = dom.create_element_with_owner("div", Attributes::default(), owner);
        assert!(dom.append_child(page, extra));
        assert!(count.load(Ordering::SeqCst) > 0, "the dispatcher is back");
    }

    /// The build's creation events wait for its window to close: they arrive after
    /// the placement, and no other event of the build does.
    #[test]
    fn parse_into_inert_document_dispatches_creation_events_at_its_close() {
        use elidex_ecs::{CreationCause, MutationEvent};
        use std::sync::{Arc, Mutex};

        /// `(root, its cause, its parent at the dispatch)`; `None` for any other event.
        type Seen = Option<(Entity, CreationCause, Option<Entity>)>;
        struct Recorder(Arc<Mutex<Vec<Seen>>>);
        impl elidex_ecs::MutationDispatcher for Recorder {
            fn dispatch(&mut self, event: &MutationEvent<'_>, dom: &mut EcsDom) {
                self.0.lock().unwrap().push(match *event {
                    MutationEvent::SubtreeCreated { root, cause } => {
                        Some((root, cause, dom.get_parent(root)))
                    }
                    _ => None,
                });
            }
        }

        let mut dom = EcsDom::new();
        let page = dom.create_document_root();
        let caller = Url::parse("https://example.com/").unwrap();
        let log = Arc::new(Mutex::new(Vec::new()));
        dom.set_mutation_dispatcher(Box::new(Recorder(log.clone())));

        let version = dom.inclusive_descendants_version(page);
        for tail in ["", "</bad>"] {
            let source = format!(
                "<!DOCTYPE html><html lang=ja><head></head><body>\
                <script src=x></script><div><template shadowrootmode=open><p>x</p></template></div>\
                </body></html>{tail}"
            );
            let doc = parse_html(&mut dom, &source, &caller);
            let [doctype, html] = dom.children(doc)[..] else {
                panic!("the build has a doctype and a document element");
            };
            assert!(dom.is_document_type(doctype));
            assert_eq!(dom.get_attribute(html, "lang").unwrap().to_scalar(), "ja");
            let [head, body] = dom.children(html)[..] else {
                panic!("the build has a head and a body");
            };
            assert!(dom.matches_element_name(head, ElementNameQuery::Html("head")));
            assert!(dom.matches_element_name(body, ElementNameQuery::Html("body")));
            let [script, host] = dom.children(body)[..] else {
                panic!("script and host")
            };
            assert!(dom.get_shadow_root(host).is_none());
            let template = dom.children(host)[0];
            let contents = dom.template_contents_fragment(template).unwrap();
            assert_eq!(dom.children(contents).len(), 1);
            assert_eq!(dom.node_document(script), Some(doc));
            assert_eq!(dom.inclusive_descendants_version(page), version);
            assert_eq!(dom.document_root(), Some(page));
            let events = std::mem::take(&mut *log.lock().unwrap());
            assert_eq!(events, [Some((doc, CreationCause::FragmentParse, None))]);
        }
        assert_eq!(dom.world().query::<&ScriptState>().iter().count(), 2);
    }

    /// No script of the document runs, and one counts as started only if
    /// *prepare the script element* got that far. The others run once they are
    /// complete and in the page.
    #[test]
    fn parse_into_inert_document_prepares_its_scripts() {
        let mut dom = EcsDom::new();
        let page = dom.create_document_root();
        let caller = Url::parse("https://example.com/").unwrap();
        let doc = parse_html(
            &mut dom,
            "<body><script id=full>a</script><script id=empty></script>\
             <script id=unknown type=x>b</script>\
             <template><script id=template>c</script></template></body>",
            &caller,
        );
        let scripts: std::collections::HashMap<String, Entity> =
            crate::init::collect_template_inclusive_descendants(&dom, doc)
                .into_iter()
                .filter(|&e| dom.matches_element_name(e, ElementNameQuery::Html("script")))
                .map(|e| (dom.get_attribute(e, "id").unwrap().to_scalar().into(), e))
                .collect();
        assert_eq!(scripts.len(), 4);
        for (id, &script) in &scripts {
            let state = (*dom.world().get::<&ScriptState>(script).unwrap()).clone();
            if id == "full" {
                assert!(state.already_started);
            } else {
                assert_eq!(state, ScriptState::default(), "{id}");
            }
        }

        let owner = dom.node_document_for_new_nodes(page);
        let text = dom.create_text_with_owner("d", owner);
        assert!(dom.append_child(scripts["empty"], text));
        dom.set_attribute(scripts["unknown"], "type", "");
        for (id, script) in scripts {
            assert!(dom.append_child(page, script));
            let about_blank = elidex_ecs::about_blank_url();
            let environment = elidex_dom_api::url_environment(&dom, page, &about_blank);
            let active = elidex_script_element::ActiveDocument {
                document: page,
                environment: std::sync::Arc::new(environment),
            };
            let prepared = elidex_script_element::prepare(
                &mut dom,
                script,
                Some(active),
                elidex_plugin::SandboxingFlagSet::unsandboxed(),
            );
            assert_eq!(prepared.is_some(), id != "full", "{id}");
        }
    }
}
