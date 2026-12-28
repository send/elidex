//! Event-handler content attributes processed once per origin element
//! (umbrella `docs/plans/2026-10-event-handler-attrs-at-creation.md`,
//! slice a; per-PR plan `docs/plans/2026-10-eh-attrs-slice-a.md`).
//!
//! The realisation of *synchronize event handlers* (WHATWG HTML §8.1.8.1
//! Event handlers), run by the attribute change steps (HTML §2.1.4 DOM trees),
//! for event-handler content attributes, at four timings
//! ([`ProcessingTiming`]): the bound document's first bind, the creation of a
//! subtree by a clone or a fragment parse, insertion, and the first handler
//! write. *Determine the target of an event handler* is
//! [`determine_event_handler_target`], which the VM's IDL accessors call too.
//! The consumer's arms (`event_handler_consumer.rs`) and the VM's IDL setters
//! call into here.

use elidex_ecs::{
    Attributes, CreationCause, EcsDom, Entity, Namespace, TagType, TemplateContentsWalk,
};
use elidex_plugin::SpecLevelPolicy;

use crate::event_handler_consumer::{
    event_handler_attr_spec_level, HandlerScope, EVENT_HANDLER_ATTRS,
};
use crate::EventListeners;

/// The active document and its relevant global object while the VM is
/// bound (HTML §7.3.2 and §8.1.3.3.4). Both entities belong to one world.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ActiveDocument {
    /// The document with the browsing context.
    pub document: Entity,
    /// The Window associated with this document.
    pub window: Entity,
}

/// The origin element's creation-time event-handler content attributes have
/// been processed (umbrella D-1). Unit, `Send + Sync`, sparse: inserted only
/// on an element that carries at least one handler content attribute of its own
/// (`event_handler_content_attribute_row`) of an
/// ordinary pair.
///
/// WHATWG DOM §4.9 Interface Element, *append an attribute* step 4 (each
/// creation-time attribute runs the attribute change steps once); WHATWG HTML
/// §8.1.8.1 Event handlers, *synchronize event handlers*.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct HandlerAttrsProcessed;

/// The bound Document's pre-bind shadow-including tree, and the template
/// contents in it, nested ones included, have had their handler content
/// attributes processed by the bind pass (umbrella D-5). Unit, on the Document
/// entity.
///
/// WHATWG HTML §13.2.6.1 Creating and inserting nodes, *create an element for
/// a token* step 25 (the parser appended the attributes before any bind).
/// The once-per-document bind point itself has no spec step: it is an elidex
/// mechanism (D-5).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PreBindHandlerAttrsProcessed;

/// WHATWG HTML §8.1.8.2 Event handlers on elements, Document objects, and
/// Window objects (`#window-reflecting-body-element-event-handler-set`).
pub const WINDOW_REFLECTING_BODY_ELEMENT_EVENT_HANDLER_SET: [&str; 6] = [
    "onblur", "onerror", "onfocus", "onload", "onresize", "onscroll",
];

/// The timing at which [`process_handler_content_attributes`] runs (umbrella
/// K-0's T-a1 / T-a2 / T-a3, and creation). Only [`Self::Creation`] is the
/// spec's own point; the others are an elidex mechanism, recorded by slot
/// `#11-eh-attrs-creation-time-call-sites`.
///
/// A Window-delegating pair is delivered at bind and creation, never at
/// insertion or at the first write.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ProcessingTiming {
    /// T-a1: the bound document's first bind.
    Bind,
    /// The creation of the element by a clone or a fragment parse: WHATWG DOM
    /// §4.4 Interface Node, *clone a single node* step 2.6; WHATWG HTML
    /// §13.2.6.1 Creating and inserting nodes, *create an element for a token*
    /// step 25.
    Creation,
    /// T-a2: the consumer's Insert arm.
    Insertion,
    /// T-a3: the first handler write that passes the D-8 restriction.
    HandlerWrite,
}

/// Run *synchronize event handlers* (WHATWG HTML §8.1.8.1 Event handlers, steps
/// 1–3, 8 and 9) for each of `element`'s event-handler content attributes
/// (umbrella D-2), in `Attributes` order: the attribute change steps (HTML
/// §2.1.4 DOM trees, step 12, whose name test is
/// [`event_handler_content_attribute_row`]) that WHATWG DOM §4.9 Interface
/// Element, *append an attribute* step 4 runs for each.
///
/// Not realised: HTML §2.1.4 step 1 (no attribute namespace is modelled; slot
/// `#11-attribute-namespace-model`) and *synchronize event handlers* step 4
/// (CSP is not modelled).
///
/// Every handler content attribute is delivered at
/// [`ProcessingTiming::Creation`], to
/// [`determine_event_handler_target`]'s target; a null target gets nothing.
/// At the other timings an ordinary pair is delivered once (K-1: not when
/// `element` is already marked), and a Window-delegating pair at
/// [`ProcessingTiming::Bind`] only: DOM §4.2.3 Mutation algorithms, *insert*
/// runs no step that sets a handler, so an insertion leaves the Window's
/// handlers alone. `element` is marked iff it carries at least one ordinary
/// handler content attribute of its own, policy-excluded or not.
pub(crate) fn process_handler_content_attributes(
    dom: &mut EcsDom,
    element: Entity,
    policy: SpecLevelPolicy,
    timing: ProcessingTiming,
    active: Option<ActiveDocument>,
) {
    let marked = is_processed(dom, element);
    // Neither timing delivers a Window-delegating pair, and a marked element's
    // ordinary pairs are skipped at both.
    if marked
        && matches!(
            timing,
            ProcessingTiming::Insertion | ProcessingTiming::HandlerWrite
        )
    {
        return;
    }
    // Snapshot (name, event_type, value); no `Attributes` → nothing to do
    // (Document, Window, text nodes, shadow-root entities).
    let snapshot: Vec<(String, &'static str, elidex_plugin::DomString)> = {
        let Ok(attrs) = dom.world().get::<&Attributes>(element) else {
            return;
        };
        attrs
            .iter()
            .filter_map(|(name, value)| Some((name.as_scalar()?, value)))
            .filter_map(|(name, value)| {
                event_handler_content_attribute_row(dom, element, name)
                    .map(|(event_type, _)| (name.to_owned(), event_type, value.to_owned()))
            })
            .collect()
    };
    let mut carries_ordinary = false;
    for (name, event_type, value) in snapshot {
        let window_delegating = is_window_delegating_pair(dom, element, &name);
        if !window_delegating {
            // Counted before the policy filter: an element whose only ordinary
            // attributes are policy-excluded is still marked.
            carries_ordinary = true;
        }
        if !policy.installs(event_handler_attr_spec_level(&name)) {
            continue;
        }
        let deliver = match (window_delegating, timing) {
            (_, ProcessingTiming::Creation) | (true, ProcessingTiming::Bind) => true,
            (true, ProcessingTiming::Insertion | ProcessingTiming::HandlerWrite) => false,
            (false, _) => !marked,
        };
        if !deliver {
            continue;
        }
        if let Some(target) = determine_event_handler_target(dom, element, &name, active) {
            set_inline_handler(target, event_type, value, dom);
        }
    }
    if carries_ordinary && !marked {
        let _ = dom.world_mut().insert_one(element, HandlerAttrsProcessed);
    }
}

/// *Determine the target of an event handler* (WHATWG HTML §8.1.8.1 Event
/// handlers), given `target` (the element or other `EventTarget` that exposes
/// the handler) and `name` (with its `on`). `None` is the spec's null.
///
/// - Steps 1–2 (`is_window_delegating_pair` is false): `target` itself.
/// - Step 3: null unless `target`'s node document ([`EcsDom::node_document`])
///   is an active document. The engine holds one browsing context, so that is
///   `active.document`. A node without a resolvable node document (test-built)
///   counts as in it, as the compile gate treats it.
/// - Step 4: that document's relevant global object, `active.window`.
///
/// `active` is `None` where the engine has no active document (a worker): it is
/// read only after steps 1–2, so a worker's global still targets itself.
#[must_use]
pub fn determine_event_handler_target(
    dom: &EcsDom,
    target: Entity,
    name: &str,
    active: Option<ActiveDocument>,
) -> Option<Entity> {
    if !is_window_delegating_pair(dom, target, name) {
        return Some(target);
    }
    let active = active?;
    let node_document = dom.node_document(target).unwrap_or(active.document);
    (node_document == active.document).then_some(active.window)
}

/// Process the elements of a [`elidex_ecs::MutationEvent::SubtreeCreated`] at
/// their creation: every pair class, each element marked
/// ([`ProcessingTiming::Creation`]).
///
/// - [`CreationCause::Clone`]: the nodes the clone call created, in WHATWG DOM
///   §4.4 Interface Node, *clone a node*'s order (light children, step 5, before
///   shadow children, step 6.7), then the contents of each cloned `template`
///   among them (HTML §4.12.3 The template element, cloning steps).
/// - [`CreationCause::FragmentParse`]: every element reachable from `root`,
///   shadow trees and template contents included. Wherever two of them write
///   one handler (`body` and `frameset` elements of the light tree) the walk's
///   order is the parser's creation order (T3 memo §4.5).
///
/// In a document without a browsing context the same processing runs: an
/// ordinary pair's raw value is set on the element and reads null until the
/// element's node document has one (HTML §8.1.8.1, *get the current value of
/// the event handler* step 3.2), and a Window-delegating pair's target is null.
pub(crate) fn process_created_subtree(
    dom: &mut EcsDom,
    root: Entity,
    cause: CreationCause,
    policy: SpecLevelPolicy,
    active: Option<ActiveDocument>,
) {
    let mut created = Vec::new();
    match cause {
        CreationCause::Clone(scope) => {
            dom.for_each_clone_created(root, scope, &mut |e| created.push(e));
            // `for_each_clone_created` does not enter template contents; from a
            // first-level fragment the walk reaches the nested ones itself.
            let fragments: Vec<Entity> = created
                .iter()
                .filter_map(|&e| dom.template_contents_fragment(e))
                .collect();
            for fragment in fragments {
                dom.for_each_uncapped_shadow_inclusive(
                    fragment,
                    TemplateContentsWalk::Include,
                    &mut |e| created.push(e),
                );
            }
        }
        CreationCause::FragmentParse => {
            dom.for_each_uncapped_shadow_inclusive(root, TemplateContentsWalk::Include, &mut |e| {
                created.push(e);
            });
        }
    }
    for node in created {
        process_handler_content_attributes(dom, node, policy, ProcessingTiming::Creation, active);
    }
}

/// Write-side entry, called before a handler write (umbrella D-4 / D-8): by
/// the consumer's AttributeChange arm after its lookup and policy check, and
/// by both VM element setters, each after target determination (D-6).
///
/// Processes `element` only if it is unmarked, the written pair is not
/// Window-delegating, and `name` is `element`'s only deliverable ordinary
/// handler content attribute (D-8 (a)). The restriction is recorded by slot
/// `#11-eh-attrs-creation-time-call-sites`. No spec step defines this entry: an
/// elidex mechanism (D-8), recorded by the same slot.
pub fn process_before_handler_write(
    dom: &mut EcsDom,
    element: Entity,
    name: &str,
    policy: SpecLevelPolicy,
    active: Option<ActiveDocument>,
) {
    if is_processed(dom, element) {
        return;
    }
    if is_window_delegating_pair(dom, element, name) {
        return;
    }
    if !is_only_deliverable_ordinary_name(dom, element, name, policy) {
        return;
    }
    process_handler_content_attributes(
        dom,
        element,
        policy,
        ProcessingTiming::HandlerWrite,
        active,
    );
}

/// The bind pass (umbrella D-5 / D-11): process every element of the bound
/// `document`'s shadow-including tree, uncapped, template contents included
/// (WHATWG HTML §4.12.3 The template element), once per document.
///
/// The contents' node document is the inert template document, so a raw value
/// written there reads null and does not run while its node document is not the
/// bound document (C1 INV-C; HTML §8.1.8.1, *get the current value of the event
/// handler* step 3.2); an insertion, or `adoptNode` of the element or of the
/// contents fragment, ends that.
pub(crate) fn process_bound_document(
    dom: &mut EcsDom,
    document: Entity,
    policy: SpecLevelPolicy,
    active: Option<ActiveDocument>,
) {
    if !dom.contains(document)
        || dom
            .world()
            .get::<&PreBindHandlerAttrsProcessed>(document)
            .is_ok()
    {
        return;
    }
    let mut nodes = Vec::new();
    dom.for_each_uncapped_shadow_inclusive(document, TemplateContentsWalk::Include, &mut |e| {
        nodes.push(e);
    });
    for node in nodes {
        process_handler_content_attributes(dom, node, policy, ProcessingTiming::Bind, active);
    }
    let _ = dom
        .world_mut()
        .insert_one(document, PreBindHandlerAttrsProcessed);
}

fn is_processed(dom: &EcsDom, element: Entity) -> bool {
    dom.world().get::<&HandlerAttrsProcessed>(element).is_ok()
}

/// The row of [`EVENT_HANDLER_ATTRS`] for `name`, as (event type, scope), iff
/// `name` is "the name of an event handler content attribute on element" (WHATWG
/// HTML §2.1.4 DOM trees, attribute change steps for the HTML Standard, step
/// 12). `None` for a name that is not in the table, for a row that is not
/// `element`'s, and for an entity that is not an element. The only function that
/// returns a row for a name.
///
/// Which names an element has: HTML §8.1.8.2 (lists (i) and
/// (ii), the `GlobalEventHandlers` names, on every HTML element; list (iii),
/// the `WindowEventHandlers` names, on `body` and `frameset` only; list (iv),
/// Document objects, on no element), and, for the `HandlerScope::Global` rows
/// that are not in HTML's lists, the partial `GlobalEventHandlers` mixins of
/// Pointer Events §5 Extensions to the GlobalEventHandlers mixin and CSS
/// Transitions §6.3 Event handlers on elements, Document objects, and Window
/// objects; SVG2 §15.8 Event attributes (every name on every SVG element);
/// MathML Core §2.1.4 ("as defined in the MathMLElement IDL") and §2.2.3 DOM and
/// JavaScript (`MathMLElement includes GlobalEventHandlers`: the
/// `GlobalEventHandlers` names only).
///
/// Every reader of "the handler content attributes of this element" calls it
/// (the snapshot of [`process_handler_content_attributes`], the count of
/// [`is_only_deliverable_ordinary_name`], the consumer's AttributeChange arm),
/// and [`is_window_delegating_pair`] reads its scope from it.
/// No wildcard: a new `Namespace` or `HandlerScope` does not compile until it
/// is placed. Linear scan, off the hot path.
///
/// Not realised: HTML §2.1.4 step 1 (no attribute namespace is modelled;
/// slot `#11-attribute-namespace-model`).
pub(crate) fn event_handler_content_attribute_row(
    dom: &EcsDom,
    element: Entity,
    name: &str,
) -> Option<(&'static str, HandlerScope)> {
    // Every row's name starts with `on`; most attributes stop here.
    if !name.starts_with("on") || !dom.is_element(element) {
        return None;
    }
    let &(attr, scope) = EVENT_HANDLER_ATTRS.iter().find(|(attr, _)| *attr == name)?;
    let applicable = match (dom.namespace_of(element), scope) {
        // SVG2 §15.8: every name on every SVG element; G: HTML §8.1.8.2 lists (i) and
        // (ii), the partial mixins, MathML Core §2.2.3.
        (
            Namespace::Svg,
            HandlerScope::Global
            | HandlerScope::DocumentElement
            | HandlerScope::Window
            | HandlerScope::DocumentOnly,
        )
        | (
            Namespace::Html | Namespace::MathMl,
            HandlerScope::Global | HandlerScope::DocumentElement,
        ) => true,
        // W: HTML list (iii), body and frameset only.
        (Namespace::Html, HandlerScope::Window) => is_body_or_frameset(dom, element),
        // W on MathML; D (HTML list (iv): Document objects) on HTML and MathML.
        (Namespace::MathMl, HandlerScope::Window)
        | (Namespace::Html | Namespace::MathMl, HandlerScope::DocumentOnly) => false,
    };
    // The event type is the name minus `on`.
    applicable.then_some((&attr[2..], scope))
}

/// `true` iff `name` is the one and only event handler content attribute of
/// `element` (per [`event_handler_content_attribute_row`]) that is ordinary
/// (not Window-delegating) and installed by `policy`. Stops at the first
/// mismatch or second hit.
fn is_only_deliverable_ordinary_name(
    dom: &EcsDom,
    element: Entity,
    name: &str,
    policy: SpecLevelPolicy,
) -> bool {
    let Ok(attrs) = dom.world().get::<&Attributes>(element) else {
        return false;
    };
    let mut deliverable = attrs.iter().filter_map(|(n, _)| n.as_scalar()).filter(|n| {
        event_handler_content_attribute_row(dom, element, n).is_some()
            && policy.installs(event_handler_attr_spec_level(n))
            && !is_window_delegating_pair(dom, element, n)
    });
    deliverable.next() == Some(name) && deliverable.next().is_none()
}

/// Steps 1–2 of *determine the target of an event handler* (WHATWG HTML
/// §8.1.8.1 Event handlers): `true` iff those steps do not return the
/// element. Reads the element's class and the name only; the
/// `WindowEventHandlers` names are the [`HandlerScope::Window`] rows of
/// [`event_handler_content_attribute_row`].
pub(crate) fn is_window_delegating_pair(dom: &EcsDom, element: Entity, name: &str) -> bool {
    is_body_or_frameset(dom, element)
        && (matches!(
            event_handler_content_attribute_row(dom, element, name),
            Some((_, HandlerScope::Window))
        ) || WINDOW_REFLECTING_BODY_ELEMENT_EVENT_HANDLER_SET.contains(&name))
}

/// `true` if `element` is a `body` element or a `frameset` element of the HTML
/// namespace, its tag compared ASCII-case-insensitively: step 1 of *determine
/// the target of an event handler* (WHATWG HTML §8.1.8.1 Event handlers).
fn is_body_or_frameset(dom: &EcsDom, element: Entity) -> bool {
    dom.is_html_namespace(element)
        && dom
            .world()
            .get::<&TagType>(element)
            .is_ok_and(|t| t.0.eq_ignore_ascii_case("body") || t.0.eq_ignore_ascii_case("frameset"))
}

/// Ensure an event-handler listener exists for `(entity, event_type)` and
/// record its uncompiled inline source.
pub(crate) fn set_inline_handler(
    entity: Entity,
    event_type: &str,
    source: elidex_plugin::DomString,
    dom: &mut EcsDom,
) {
    ensure_event_listeners(entity, dom);
    if let Ok(mut listeners) = dom.world_mut().get::<&mut EventListeners>(entity) {
        let id = listeners
            .find_event_handler(event_type)
            .unwrap_or_else(|| listeners.add_event_handler(event_type.to_string()));
        listeners.set_uncompiled(id, source);
    }
}

/// HTML §8.1.8.1 *synchronize event handlers* step 3: a removal deactivates the
/// handler.
pub(crate) fn clear_inline_handler(
    entity: Entity,
    event_type: &str,
    dom: &mut EcsDom,
) -> Option<crate::ListenerId> {
    dom.world_mut()
        .get::<&mut EventListeners>(entity)
        .ok()?
        .deactivate_handler(event_type)
}

/// Attach an empty [`EventListeners`] component if absent (so the
/// subsequent `&mut` borrow succeeds).
fn ensure_event_listeners(entity: Entity, dom: &mut EcsDom) {
    if dom.world().get::<&EventListeners>(entity).is_err() {
        let _ = dom.world_mut().insert_one(entity, EventListeners::new());
    }
}

/// Shared harness for the unit cells (plan §4.1 "Unit (session)").
#[cfg(test)]
mod test_support {
    use elidex_ecs::{
        Attributes, EcsDom, Entity, MutationDispatcher, MutationEvent, Namespace, NewNodeOwner,
    };
    use elidex_plugin::SpecLevelPolicy;

    use super::ActiveDocument;
    use crate::{EventHandlerAttributeConsumer, EventListeners};

    /// Test-local [`MutationDispatcher`] wrapping only the consumer under test.
    struct ConsumerHook(EventHandlerAttributeConsumer);

    impl MutationDispatcher for ConsumerHook {
        fn dispatch(&mut self, event: &MutationEvent<'_>, dom: &mut EcsDom) {
            self.0.handle(event, dom);
        }
    }

    /// Install a dispatcher holding a fresh consumer built with `policy` and
    /// `active`.
    pub(super) fn install(
        dom: &mut EcsDom,
        policy: SpecLevelPolicy,
        active: Option<ActiveDocument>,
    ) {
        let displaced = dom.set_mutation_dispatcher(Box::new(ConsumerHook(
            EventHandlerAttributeConsumer::with_policy(policy, active),
        )));
        assert!(displaced.is_none(), "one dispatcher per test DOM");
    }

    /// Run the bind pass over `active`'s document with a **fresh** consumer, as
    /// production rebuilds the consumer at every bind (umbrella H13).
    pub(super) fn init_fresh(dom: &mut EcsDom, policy: SpecLevelPolicy, active: ActiveDocument) {
        EventHandlerAttributeConsumer::with_policy(policy, Some(active))
            .initialize_from_tree(dom, active.document);
    }

    /// `document` with a new Window: the pair a bind has.
    pub(super) fn activate(dom: &mut EcsDom, document: Entity) -> ActiveDocument {
        ActiveDocument {
            document,
            window: dom.create_window_root(),
        }
    }

    /// Spawn `tag` with `attrs` baked into `Attributes` (no `AttributeChange`,
    /// the parser / clone shape), not inserted.
    pub(super) fn elem(dom: &mut EcsDom, tag: &str, attrs: &[(&str, &str)]) -> Entity {
        foreign_elem(dom, tag, Namespace::Html, attrs)
    }

    /// Spawn `tag` in `namespace` with `attrs` baked into `Attributes` (the
    /// parser's foreign-content shape), ownerless, not inserted.
    pub(super) fn foreign_elem(
        dom: &mut EcsDom,
        tag: &str,
        namespace: Namespace,
        attrs: &[(&str, &str)],
    ) -> Entity {
        let mut a = Attributes::default();
        for (name, value) in attrs {
            a.set(*name, *value);
        }
        dom.create_element_ns(tag, namespace, a, NewNodeOwner::ownerless_fixture())
    }

    /// Append, asserting the tree operation succeeded.
    pub(super) fn append(dom: &mut EcsDom, parent: Entity, child: Entity) {
        assert!(dom.append_child(parent, child), "append_child failed");
    }

    /// Pre-bind page: `document_root()` → `html` → `body`, built with no
    /// dispatcher installed. Returns `(document, body)`.
    pub(super) fn page(dom: &mut EcsDom) -> (Entity, Entity) {
        let doc = dom.create_document_root();
        let html = elem(dom, "html", &[]);
        let body = elem(dom, "body", &[]);
        append(dom, doc, html);
        append(dom, html, body);
        (doc, body)
    }

    /// A handler entry's store state, as the unit oracles read it.
    #[derive(Debug, PartialEq, Eq)]
    pub(super) enum Entry {
        /// No handler entry for the event type on the target.
        Absent,
        /// The entry exists with no uncompiled source (compiled or IDL-written).
        NoSource,
        /// The entry holds this raw uncompiled source.
        Raw(elidex_plugin::DomString),
    }

    pub(super) fn raw(src: &str) -> Entry {
        Entry::Raw(src.into())
    }

    /// The `event_type` handler entry's store state on `target`.
    pub(super) fn entry(dom: &EcsDom, target: Entity, event_type: &str) -> Entry {
        let Ok(listeners) = dom.world().get::<&EventListeners>(target) else {
            return Entry::Absent;
        };
        let Some(id) = listeners.find_event_handler(event_type) else {
            return Entry::Absent;
        };
        listeners
            .uncompiled_source(id)
            .map_or(Entry::NoSource, |s| Entry::Raw(s.to_owned()))
    }

    /// Drop the entry's uncompiled source (the lazy compile's store effect).
    pub(super) fn take_uncompiled(dom: &mut EcsDom, target: Entity, event_type: &str) {
        let mut listeners = dom
            .world_mut()
            .get::<&mut EventListeners>(target)
            .expect("target has EventListeners");
        let id = listeners
            .find_event_handler(event_type)
            .expect("handler entry exists");
        assert!(
            listeners.take_uncompiled(id).is_some(),
            "entry had a source"
        );
    }

    pub(super) fn is_marked(dom: &EcsDom, e: Entity) -> bool {
        super::is_processed(dom, e)
    }

    pub(super) fn compat() -> SpecLevelPolicy {
        elidex_plugin::EngineMode::BrowserCompat.spec_level_policy()
    }
}

#[cfg(test)]
mod tests_applicability;
#[cfg(test)]
mod tests_bind;
#[cfg(test)]
mod tests_insertion_and_write;
#[cfg(test)]
mod tests_target;
#[cfg(test)]
mod tests_wide_children;
