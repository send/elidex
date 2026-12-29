//! `node.cloneNode(deep?)` — marshalling-only thin wrapper over
//! [`clone_node_with_shadow_honor`], the engine-indep WHATWG DOM §4.4
//! "clone a node" algorithm built on [`elidex_ecs::EcsDom::clone_subtree`]
//! (deep) and [`elidex_ecs::EcsDom::clone_node_shallow`] (shallow).
//!
//! Algorithmic concerns (per-NodeKind payload copy, descendant
//! traversal, AssociatedDocument propagation, ShadowRoot exclusion)
//! live in `elidex-ecs` so layout / parser / WPT runner consumers
//! see the same WHATWG §4.4 semantics through one entry point.  This
//! module owns the four per-pair post-passes the ECS cloner cannot
//! perform itself (see the clone-policy table in
//! `elidex_ecs`'s `tree_clone` module): `CustomElementState` identity
//! propagation, `ClonedFrom` marking for the form-control cloning
//! steps, `<template>` content-fragment replication, and
//! clonable-shadow-root replication.

use elidex_custom_elements::{CustomElementState, RegistryAssociation};
use elidex_ecs::{
    CloneScope, CreationCause, EcsDom, Entity, NewNodeOwner, NodeKind, ShadowInit, ShadowRoot,
};
use elidex_plugin::JsValue;
use elidex_script_session::{
    ComponentKind, DomApiError, DomApiErrorKind, DomApiHandler, SessionCore,
};

/// Transient clone-provenance marker for the **form-control cloning steps**
/// (HTML §4.10.5 `<input>` / §4.10.11 `<textarea>`, invoked by DOM §4.4
/// "clone a node" step 3).
///
/// The cloning-step *value copy* (live value / dirty value flag / checkedness /
/// indeterminateness) is an `elidex-form` concern, and the cloner here does not
/// perform it. `FormControlState` itself lives in the leaf crate
/// `elidex-form-core`, so reading it is not the constraint; the form cloning
/// steps need `elidex-form`'s `create_form_control_state` (the canonical
/// single-entity init, `init.rs`), and `elidex-form-core` is chartered as pure
/// derivations with no `&mut EcsDom` systems (its `lib.rs` module doc). So the
/// cloner only records the src→dst *link* here; `FormControlReconciler`'s
/// `MutationEvent::SubtreeCreated` arm (run at dispatch before the cloner entry
/// returns) resolves it synchronously, reads the source's
/// `FormControlState`, materializes the copy on `dst`, and **removes this
/// marker in the same pass**.
///
/// Design notes:
/// - **Not a persistent component** (unlike [`CustomElementState`], which the
///   cloner writes as real identity state). It is scratch provenance, consumed
///   and removed within the one synchronous clone operation.
/// - **Attached only on `<input>` / `<textarea>` clones** (the two elements that
///   define cloning steps — `propagate_ce_identity`-style gated attach), so a
///   subtree clone does not churn a marker onto every node.
/// - **Generation-safe**: `source` is a `hecs::Entity` carrying a generation, so
///   even a stale read (source despawned) yields a `get::<&FormControlState>`
///   `Err`, never a mis-resolved alias.
/// - **Why a persisted marker, not a `(src, dst)` pairs list in the event**:
///   the pairs worklist is not in the consumers' visit order (siblings are
///   appended as a group, so a pairs list would run the passes in a different
///   order from the one walk both `Clone` arms share), so the event
///   names only the root and the scope and that walk defines the set and
///   order. The per-entity src link the walk cannot recover is this marker.
/// - **A clone made with no dispatcher installed leaves the marker.** A clone
///   from this crate's own unit tests, or on an unbound `EcsDom`, never runs
///   the `SubtreeCreated` arm (and `elidex-dom-api` can't even build an
///   FCS-bearing source — it doesn't depend on `elidex-form`, I1). A left-behind
///   marker is harmless: generation-safe (above), never re-copied (a shallow
///   re-clone does not propagate it), and auto-removed when its entity despawns.
/// - **Never in the clone-policy copy-set** (`elidex_ecs`'s `tree_clone` module):
///   a subsequent clone of a still-marked entity does not propagate it.
/// - The consumer's sweep is `EcsDom::for_each_clone_created` **plus**
///   `for_each_uncapped_shadow_inclusive(…, TemplateContentsWalk::Include)` over
///   every `<template>`'s content fragment, so every marker attached here —
///   light-tree, shadow-encapsulated, and template-encapsulated — is read and
///   removed in the same synchronous pass. Template contents must be included:
///   a JS-created `<input>`/`<textarea>` moved into `template.content` keeps the
///   `FormControlState` it got at creation, so a deep clone of that template has
///   a live value to copy (the clone walk alone does not reach the detached
///   content fragment). A `SelfOnly` clone deliberately leaves markers on the
///   root's light children alone: that walk never visits them (no step 5 ran,
///   so none of them is a clone).
#[derive(Clone, Copy, Debug)]
pub struct ClonedFrom {
    /// The source entity `dst` was cloned from — the node whose live
    /// `FormControlState` the cloning steps propagate onto `dst`.
    pub source: Entity,
}

/// `node.cloneNode(deep?)` — clone a node (optionally deep).
pub struct CloneNode;

impl DomApiHandler for CloneNode {
    fn method_name(&self) -> &str {
        "cloneNode"
    }

    fn invoke(
        &self,
        this: Entity,
        args: &[JsValue],
        session: &mut SessionCore,
        dom: &mut EcsDom,
    ) -> Result<JsValue, DomApiError> {
        // Reject up front any node whose payload the ECS cloners do
        // not handle.  `clone_node_shallow_unchecked` snapshots only
        // the components in the clone-policy copy-set (TagType /
        // TextContent / CommentData / DocTypeData / Attributes /
        // Namespace / InlineStyle / IframeData) — so dispatching an unsupported node
        // would yield a structurally invalid clone (NodeKind set,
        // payload missing).  ShadowRoot is rejected by spec (WHATWG
        // DOM §4.4 explicitly excludes shadow trees) and would
        // otherwise produce a fragment-shaped clone because the
        // cloner does NOT copy the `ShadowRoot` component — neither
        // the structural-invalid path nor the spec-error path is
        // acceptable, so refuse early with the spec-named
        // DOMException.
        if dom.world().get::<&ShadowRoot>(this).is_ok() {
            return Err(DomApiError {
                kind: DomApiErrorKind::NotSupportedError,
                message: "cloneNode: ShadowRoot cannot be cloned".into(),
            });
        }
        match dom.node_kind(this) {
            Some(NodeKind::Attribute | NodeKind::ProcessingInstruction) => {
                return Err(DomApiError {
                    kind: DomApiErrorKind::NotSupportedError,
                    message: "cloneNode: unsupported node kind".into(),
                });
            }
            Some(NodeKind::Window) => {
                // Window is NOT a Node per WHATWG DOM (no nodeType,
                // EventTarget mixin only), so an explicit
                // `Node.prototype.cloneNode.call(window)` from JS is
                // a receiver-type mismatch.  Per WebIDL §3.7.7
                // Operations (the receiver does not implement the
                // interface) that must surface as a plain
                // TypeError, not a DOMException — DOMException is
                // reserved for Node receivers whose operation can't
                // be performed (e.g. ProcessingInstruction
                // above) rather than for "this isn't a Node at all".
                return Err(DomApiError {
                    kind: DomApiErrorKind::TypeError,
                    message: "cloneNode: Window is not a Node".into(),
                });
            }
            _ => {}
        }

        let deep = matches!(args.first(), Some(JsValue::Bool(true)));
        // ECS cloners return `None` when `this` no longer exists in the
        // world or is not a node (no `NodeKind`) (per their `#[must_use]`
        // contract), so map that to NotFoundError rather than
        // NotSupportedError.
        let Some(cloned) = clone_node_with_shadow_honor(this, dom, deep) else {
            return Err(DomApiError {
                kind: DomApiErrorKind::NotFoundError,
                message: "cloneNode: source is not a live node".into(),
            });
        };

        // A clone always copies its source's `NodeKind`, so a missing kind
        // is unreachable; report it like the source check rather than
        // guessing a kind.
        let Some(cloned_kind) = dom.node_kind(cloned) else {
            return Err(DomApiError {
                kind: DomApiErrorKind::NotFoundError,
                message: "cloneNode: source is not a live node".into(),
            });
        };
        let kind = ComponentKind::from_node_kind(cloned_kind);
        let obj_ref = session.get_or_create_wrapper(cloned, kind);
        Ok(JsValue::ObjectRef(obj_ref.to_raw()))
    }
}

/// Engine-indep `Node.cloneNode(deep?)` algorithm — WHATWG DOM §4.4
/// "clone a node" with the four per-pair post-passes layered over the
/// ECS cloners:
///
/// 1. **`CustomElementState` identity propagation** ("clone a single
///    node" step 2.4 passes the source's *is value* to *create an
///    element*): for every `(src, dst)` pair whose source carries a
///    `CustomElementState`, the clone receives a fresh
///    `Undefined(definition_name)` — identity (which custom-element
///    name) propagates, lifecycle state does not (`Custom` / `Failed`
///    never carry over; the reset-to-`Undefined` clone gets its DOM §4.4
///    clone-time upgrade reaction enqueued by the custom-element
///    consumer's `MutationEvent::SubtreeCreated` arm (Codex PR331 R13/R14),
///    so it does not linger `Undefined` until a later insertion or
///    `define()` walk).  No tag inspection, `is=` attribute parsing,
///    or namespace guard happens here — those are creation-path
///    concerns (`CustomElementState::for_created_element`), and the
///    component's existence on the source already proves them.  An
///    element whose `is` attribute was set *after* creation has a
///    null is value per spec — and, matching that, no source
///    component — so its clone is correctly left unmarked.
///
/// 2. **`ClonedFrom` marking for the form-control cloning steps**
///    (DOM §4.4 step 3, dispatching to HTML §4.10.5 `<input>` /
///    §4.10.11 `<textarea>`): tag-gated, so a large deep clone does not
///    spray a marker onto every node.  Each cloned form control receives
///    a transient `ClonedFrom` recording its source, which the
///    `elidex-form` consumer (`FormControlReconciler`'s `SubtreeCreated`
///    arm) resolves and removes within the *same* synchronous clone
///    operation.  This crate records the src→dst *link* rather than
///    copying the value itself (rationale: the `ClonedFrom` doc).
///
/// 3. **`<template>` content-fragment replication** (HTML §4.12.3
///    cloning steps): a `<template>` clone gets its own *fresh* content
///    fragment — never the source's, which a verbatim copy would alias —
///    populated from the source fragment's children only when the pair's
///    own clone-children flag (`subtree`) is set.
///
/// 4. **Clonable-shadow-root replication** (step 6, which step 5's
///    per-child re-entry applies to *every* cloned node, not just the
///    root): for each pair whose source is a shadow host with
///    `clonable = true`, attach a fresh shadow root on the clone with
///    the same `ShadowInit` and clone the shadow children into it.
///    Per step 6.7 the shadow children are cloned with `subtree` **true**
///    at every pair (the spec's literal), regardless of the operation's
///    own flag — so a shallow clone of a shadow host still replicates its
///    shadow tree, each shadow child *with* its descendants, while the
///    host's light-tree children are skipped entirely.
///
/// All four passes run off one worklist of `(src, dst)` pairs seeded by
/// the ECS cloner; shadow children cloned by pass 4 push their own
/// pairs onto the same worklist, so arbitrarily nested shadow trees
/// converge without recursion.
///
/// After the whole copy exists (worklist drained), fires
/// `MutationEvent::SubtreeCreated` with the cause `Clone(scope)` once, from this entry only:
/// the custom-element and form-control consumers run their clone-time passes
/// at dispatch, before this returns.
///
/// Returns `None` when `src` does not exist in the ECS or is not a node (no
/// `NodeKind`) — matching the `clone_subtree` / `clone_node_shallow` contract
/// so the caller can map that to `NotFoundError` once at the boundary.
#[must_use = "returns None when src does not exist or is not a node (no NodeKind)"]
pub fn clone_node_with_shadow_honor(src: Entity, dom: &mut EcsDom, deep: bool) -> Option<Entity> {
    clone_into(dom, src, deep, dom.node_document_for_new_nodes(src), None)
}

/// DOM §4.5. The binding supplies registry identity after Web IDL conversion.
/// Attributes have no tree entity and use the same check before wrapper copy.
///
/// # Errors
/// A supplied global registry must belong to the destination document.
pub fn check_import_registry(active: bool, current: Option<bool>) -> Result<(), DomApiError> {
    if current.is_some_and(|same| !same || !active) {
        return Err(DomApiError {
            kind: DomApiErrorKind::NotSupportedError,
            message:
                "importNode: the provided registry is not the document's custom element registry"
                    .into(),
        });
    }
    Ok(())
}

/// DOM §4.5 Document.importNode. Arguments are a node reference, deep,
/// optional registry identity and the binding's browsing-context flag.
/// Without a binding override the ECS document root owns the global registry.
pub struct ImportNode;

impl DomApiHandler for ImportNode {
    fn method_name(&self) -> &str {
        "importNode"
    }

    fn invoke(
        &self,
        this: Entity,
        args: &[JsValue],
        session: &mut SessionCore,
        dom: &mut EcsDom,
    ) -> Result<JsValue, DomApiError> {
        use crate::util::{not_found_error, require_object_ref_arg};
        use elidex_script_session::JsObjectRef;
        let invalid = || DomApiError {
            kind: DomApiErrorKind::TypeError,
            message: "importNode: invalid document or source".into(),
        };
        if dom.node_kind(this) != Some(NodeKind::Document) {
            return Err(invalid());
        }
        let reference = require_object_ref_arg(args, 0)?;
        let (entity, kind) = session
            .identity_map()
            .get(JsObjectRef::from_raw(reference))
            .ok_or_else(|| not_found_error("importNode: node not found"))?;
        let node = dom.node_kind(entity).ok_or_else(invalid)?;
        if !node.is_node()
            || kind != ComponentKind::from_node_kind(node)
            || node == NodeKind::Attribute
        {
            return Err(invalid());
        }
        if node == NodeKind::Document || dom.is_shadow_root(entity) {
            return Err(DomApiError {
                kind: DomApiErrorKind::NotSupportedError,
                message: "importNode: cannot import a document or shadow root".into(),
            });
        }
        let deep = matches!(args.get(1), Some(JsValue::Bool(true)));
        let registry = match args.get(2) {
            None | Some(JsValue::Undefined) => None,
            Some(JsValue::Bool(current)) => Some(*current),
            _ => return Err(invalid()),
        };
        let active = match args.get(3) {
            Some(JsValue::Bool(value)) => *value,
            None => dom.is_document_root(this),
            _ => return Err(invalid()),
        };
        check_import_registry(active, registry)?;
        let fallback = if active {
            RegistryAssociation::Document
        } else {
            RegistryAssociation::Null
        };
        let cloned = clone_into(
            dom,
            entity,
            deep,
            dom.node_document_for_new_nodes(this),
            Some(fallback),
        )
        .ok_or_else(invalid)?;
        let wrapper = session.get_or_create_wrapper(cloned, kind);
        Ok(JsValue::ObjectRef(wrapper.to_raw()))
    }
}

fn clone_into(
    dom: &mut EcsDom,
    src: Entity,
    deep: bool,
    document: NewNodeOwner,
    destination_registry: Option<RegistryAssociation>,
) -> Option<Entity> {
    let mut pairs = Vec::new();
    let cloned = clone_recording(dom, src, deep, document, &mut pairs)?;
    // DOM §4.4 steps 5 and 6.7. Only the initial light tree inherits
    // fallbackRegistry. Shadow and template children join the list later.
    let light_end = pairs.len();
    // Index-based worklist: passes 3 and 4 append pairs while we iterate
    // (`replicate_template_contents` pushes the content fragment's deep-clone
    // pairs; the shadow-replication block pushes the shadow children's).
    let mut idx = 0;
    while idx < pairs.len() {
        let (s, d) = pairs[idx];
        idx += 1;
        // The document this pair's copy was made with, read back from the
        // copy (`pair_owner`): the operation's document for the root pair and
        // the light tree the ECS cloner copied with it (a Document clone: the
        // clone itself, DOM §4.4 *clone a single node* step 7), and for a pair
        // inside copied template contents the copy's contents' node document
        // (HTML §4.12.3 template *cloning steps* step 2). Every later pass for
        // the pair (its own contents, its shadow children) creates its nodes
        // in that document, so nothing is created in one document and adopted
        // into another at its link.
        let pair_owner = dom.node_document_for_new_nodes(d);
        let effective = destination_registry.map(|registry| {
            if pair_owner.document() == document.document() {
                registry
            } else {
                RegistryAssociation::Null
            }
        });
        let fallback = if idx <= light_end {
            effective.unwrap_or(RegistryAssociation::Null)
        } else {
            RegistryAssociation::Null
        };
        propagate_ce_identity(s, d, dom, effective, fallback, false);
        // Form-control cloning steps (HTML §4.10.5 / §4.10.11): record the
        // src→dst link on `<input>` / `<textarea>` clones so the engine-indep
        // `elidex-form` `SubtreeCreated` consumer can copy the live form
        // state at clone time (why the copy is not done here: the
        // [`ClonedFrom`] doc).
        mark_cloned_form_control(s, d, dom);
        // Pass 3 (HTML §4.12.3 cloning steps): a cloned `<template>` gets its
        // own fresh content fragment, deep-cloned from the source's only when
        // the clone-children flag (`subtree`) of *this pair* is set: the
        // operation's flag for the light tree, but true for every pair under a
        // shadow child (step 6.7 clones those with subtree true); the root
        // pair is the only one with `d == cloned`. Pushes the deep-clone's
        // pairs onto this same worklist, so templates nested inside template
        // content converge here too.
        let subtree = deep || d != cloned;
        replicate_template_contents(s, d, dom, subtree, pair_owner, &mut pairs);
        // Pass 4 (DOM §4.4 "clone a node" step 6): a clonable shadow host's
        // shadow root is replicated onto the clone. Pushes the shadow children's
        // pairs onto this same worklist, so nested shadow trees converge here.
        let Some((init, src_shadow_root, declarative)) = read_clonable_shadow_init(s, dom) else {
            continue;
        };
        // `attach_shadow_with_init` can refuse (e.g. clone is a tag
        // outside the shadow-host allowlist) — fall through with the
        // base clone in that case, matching the silent-fallback shape
        // used by the declarative-shadow parser hook.
        let Ok(cloned_shadow) = dom.attach_shadow_with_init(d, init) else {
            continue;
        };
        // DOM §4.4 clone a node step 6.5.
        if declarative {
            dom.mark_shadow_declarative(cloned_shadow);
        }
        // The replicated shadow root takes its host's node document at
        // attach (*attach a shadow root* step 5), and the cloned host was
        // made with `pair_owner`, so the shadow tree shares the pair's
        // document.
        let source_shadow_children: Vec<Entity> = dom.children(src_shadow_root);
        for child in source_shadow_children {
            // Step 6.7: shadow children clone with subtree **true** (the
            // spec's literal, at every pair) and the same document: the
            // pair's.
            let Some(child_clone) = clone_recording(dom, child, true, pair_owner, &mut pairs)
            else {
                continue;
            };
            let _ = dom.append_child(cloned_shadow, child_clone);
        }
    }
    let scope = if deep {
        CloneScope::Subtree
    } else {
        CloneScope::SelfOnly
    };
    dom.fire_subtree_created(cloned, CreationCause::Clone(scope));
    Some(cloned)
}

/// Clone `node` (deep or shallow per `deep`) recording every `(src,
/// dst)` pair into `pairs` — the one place the "clone + record" shape
/// is spelled, so the worklist can never silently lose a subtree's
/// pairs (which would drop CE propagation and nested shadow honor for
/// it with no error).
fn clone_recording(
    dom: &mut EcsDom,
    node: Entity,
    deep: bool,
    document: NewNodeOwner,
    pairs: &mut Vec<(Entity, Entity)>,
) -> Option<Entity> {
    if deep {
        dom.clone_subtree(node, pairs, document)
    } else {
        let cloned = dom.clone_node_shallow(node, document)?;
        pairs.push((node, cloned));
        Some(cloned)
    }
}

/// Pass 1 of [`clone_node_with_shadow_honor`]: propagate the custom
/// element *identity* (the is-value slot materialized as
/// `CustomElementState.definition_name`) from `src` to `dst`, resetting
/// the lifecycle state to `Undefined`.
///
/// This is the registry-INDEPENDENT half. The custom-element consumer's
/// `MutationEvent::SubtreeCreated` arm runs the registry-dependent half over the
/// finished clone — `elidex_custom_elements`'s
/// `apply_clone_creation_ce_semantics` — which
/// applies DOM §4.9 step 5.2's async-autonomous null-is rule (a clone
/// made while the autonomous definition is registered drops the
/// retained is value) and enqueues the §4.4 clone-time upgrade
/// reactions (Codex PR331 R13+R14).  No-op when the source carries
/// no `CustomElementState` — non-elements, ordinary built-ins, and
/// elements whose `is` attribute appeared only after creation (null is
/// value per spec).
fn propagate_ce_identity(
    src: Entity,
    dst: Entity,
    dom: &mut EcsDom,
    effective: Option<RegistryAssociation>,
    fallback: RegistryAssociation,
    keep_null: bool,
) {
    let (name, is_value, registry) = match dom.world().get::<&CustomElementState>(src) {
        Ok(state) => (
            state.definition_name.clone(),
            state.is_value.clone(),
            state.registry,
        ),
        Err(_) => return,
    };
    let _ = dom.world_mut().insert_one(
        dst,
        CustomElementState {
            state: elidex_custom_elements::CEState::Undefined,
            definition_name: name,
            is_value,
            // DOM §4.4 clone a single node, steps 2.2–3. The scoped
            // registry keep-null flag is not yet stored by the parser.
            registry: match registry {
                RegistryAssociation::Null if !keep_null => fallback,
                RegistryAssociation::Document => effective.unwrap_or(registry),
                RegistryAssociation::Null => RegistryAssociation::Null,
            },
            reactions: std::collections::VecDeque::new(),
        },
    );
}

/// Pass 2 of [`clone_node_with_shadow_honor`]: record the src→dst link for the
/// form-control cloning steps by attaching a
/// [`ClonedFrom`] marker on `dst` — but only when `src` is an `<input>` or
/// `<textarea>` (the two elements HTML defines cloning steps for). The gate
/// mirrors [`propagate_ce_identity`]'s "attach only when it applies" shape, so a
/// large `cloneNode(true)` does not spray a marker onto every cloned node.
///
/// Only the *tag* is inspected here (the value copy is `elidex-form`'s — why:
/// [`ClonedFrom`]'s doc);
/// the real work — checking the source actually has form state, honouring the
/// HTML-namespace gate, and copying the cloning-step fields — is the
/// `elidex-form` consumer's, which no-ops (and still sweeps the marker) when the
/// source carries no `FormControlState` (a foreign-namespace `<input>`, or a
/// never-materialized control).
fn mark_cloned_form_control(src: Entity, dst: Entity, dom: &mut EcsDom) {
    let is_cloning_step_element =
        dom.with_tag_name(src, |t| matches!(t, Some("input" | "textarea")));
    if is_cloning_step_element {
        let _ = dom.world_mut().insert_one(dst, ClonedFrom { source: src });
    }
}

/// Pass 3 of [`clone_node_with_shadow_honor`]: HTML §4.12.3 "cloning steps"
/// for a `<template>` element.
///
/// Per the spec every template clone has its own associated content
/// `DocumentFragment` (never the source's — the `TemplateContents` component
/// is in `tree_clone`'s deliberate-non-copy row precisely so a shallow clone
/// cannot alias it). The contents are cloned **only when the clone-children
/// flag is set** (`subtree`): a shallow `cloneNode(false)` of a template still
/// gets a *fresh empty* fragment, while a deep clone deep-copies the source
/// fragment's children into it. The fragment is established with the pair's
/// document (`pair_owner`, the document `dst` was made with): HTML §4.12.3
/// establishing steps map it to its *appropriate template contents owner
/// document* inside [`EcsDom::attach_template_contents`]. Cloning steps
/// step 2 clones each child "with document set to copy's template
/// contents's node document", so the children, and every pass for their
/// pairs, use the new fragment's node document, not the operation's.
/// `subtree` is the *pair's* flag (see the loop in
/// [`clone_node_with_shadow_honor`]), not always the operation's.
///
/// No-op when `src` is not a template (no `TemplateContents` link). Cloned
/// fragment children are recorded onto `pairs` via [`clone_recording`], so a
/// template nested inside template content is itself replicated when its pair
/// is reached.
fn replicate_template_contents(
    src: Entity,
    dst: Entity,
    dom: &mut EcsDom,
    subtree: bool,
    pair_owner: NewNodeOwner,
    pairs: &mut Vec<(Entity, Entity)>,
) {
    let Some(src_fragment) = dom.template_contents_fragment(src) else {
        return;
    };
    // Establishing steps with the pair's document (mapped inside the helper).
    let new_fragment = dom.attach_template_contents(dst, pair_owner);
    if !subtree {
        return;
    }
    // Cloning steps step 2: document = copy's template contents's node document.
    let contents_owner = dom.node_document_for_new_nodes(new_fragment);
    for child in dom.children(src_fragment) {
        if let Some(child_clone) = clone_recording(dom, child, subtree, contents_owner, pairs) {
            let _ = dom.append_child(new_fragment, child_clone);
        }
    }
}

/// Extract the `ShadowInit` for `entity`'s shadow root if it is a
/// shadow host whose root opts into cloning. Returns the init and the
/// source shadow root entity so the caller can also enumerate its
/// children.
fn read_clonable_shadow_init(entity: Entity, dom: &EcsDom) -> Option<(ShadowInit, Entity, bool)> {
    let shadow_root = dom.get_shadow_root(entity)?;
    let sr = dom.world().get::<&ShadowRoot>(shadow_root).ok()?;
    if !sr.clonable {
        return None;
    }
    Some((
        ShadowInit {
            mode: sr.mode,
            delegates_focus: sr.delegates_focus,
            slot_assignment: sr.slot_assignment,
            clonable: sr.clonable,
            serializable: sr.serializable,
            // DOM §4.4 clone-a-node step 6.4 attaches the clone's
            // shadow with the source root's registry — a
            // null-registry shadow tree clones to a null-registry
            // shadow tree.
            null_registry: sr.null_registry,
        },
        shadow_root,
        sr.declarative,
    ))
}
