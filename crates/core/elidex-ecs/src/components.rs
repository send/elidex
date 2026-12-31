//! DOM component types stored on ECS entities.

use std::sync::Arc;

use hecs::Entity;
use indexmap::IndexMap;
use linebender_resource_handle::Blob;

use elidex_plugin::{DomString, Size, Vector};

mod attribute_key;
pub use attribute_key::AttributeKey;

/// The HTML tag name of an element (e.g., "div", "span", "a").
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct TagType(pub String);

/// The namespace of an element, stored as a sparse ECS component.
///
/// HTML is the overwhelming default, so the component is attached **only**
/// to foreign (SVG / MathML) elements: an element with no `Namespace`
/// component is in the [`Html`](Namespace::Html) namespace by construction.
/// Read namespace via [`EcsDom::namespace_of`](crate::EcsDom::namespace_of)
/// (which resolves absence to `Html`), and create foreign elements via
/// [`EcsDom::create_element_ns`](crate::EcsDom::create_element_ns).
///
/// The three namespace URI constants are defined in the WHATWG Infra
/// Standard §8 "Namespaces".
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Namespace {
    /// The HTML namespace, `http://www.w3.org/1999/xhtml`.
    #[default]
    Html,
    /// The SVG namespace, `http://www.w3.org/2000/svg`.
    Svg,
    /// The MathML namespace, `http://www.w3.org/1998/Math/MathML`.
    MathMl,
}

impl Namespace {
    /// The namespace URI string (WHATWG Infra Standard §8 "Namespaces").
    #[must_use]
    pub const fn uri(self) -> &'static str {
        match self {
            Namespace::Html => "http://www.w3.org/1999/xhtml",
            Namespace::Svg => "http://www.w3.org/2000/svg",
            Namespace::MathMl => "http://www.w3.org/1998/Math/MathML",
        }
    }
}

/// Key-value attribute map for an element.
///
/// Uses `IndexMap` to preserve insertion order, matching the WHATWG DOM spec
/// requirement that `getAttributeNames()` returns attributes in insertion order.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Attributes {
    map: IndexMap<DomString, DomString>,
}

impl Attributes {
    /// Borrow the exact attribute value, including isolated UTF-16 units.
    #[must_use]
    pub fn get<'a>(&self, name: impl Into<AttributeKey<'a>>) -> Option<&DomString> {
        self.map.get(&name.into())
    }

    /// Set an attribute, returning the previous value if present.
    pub fn set(
        &mut self,
        name: impl Into<DomString>,
        value: impl Into<DomString>,
    ) -> Option<DomString> {
        self.map.insert(name.into(), value.into())
    }

    /// Remove an attribute without reordering the remaining entries.
    pub fn remove<'a>(&mut self, name: impl Into<AttributeKey<'a>>) -> Option<DomString> {
        self.map.shift_remove(&name.into())
    }

    /// Whether the attribute exists, including present-empty values.
    #[must_use]
    pub fn contains<'a>(&self, name: impl Into<AttributeKey<'a>>) -> bool {
        self.map.contains_key(&name.into())
    }

    /// Iterate over names and exact values in insertion order.
    pub fn iter(&self) -> impl Iterator<Item = (&DomString, &DomString)> {
        self.map.iter()
    }

    /// Returns the number of attributes.
    #[must_use]
    pub fn len(&self) -> usize {
        self.map.len()
    }

    /// Returns `true` if there are no attributes.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }

    /// Returns attribute names in insertion order.
    #[must_use]
    pub fn keys(&self) -> Vec<&DomString> {
        self.map.keys().collect()
    }
}

// ---------------------------------------------------------------------------
// Base URL state (HTML §2.4.3 + §4.2.3)
// ---------------------------------------------------------------------------

/// Frozen base URL per WHATWG HTML §4.2.3 — set on each `<base>`
/// element at mutation time.
///
/// Absent (component not attached) when the element has no `href`
/// attribute. When the `href` attribute IS present, the component is
/// ALWAYS attached — per HTML §4.2.3 step 3 "if any of the following
/// are true" disjunction, the fallback case still SETS the frozen URL
/// to fallback (the only absent case is "no href attribute").
#[derive(Debug, Clone)]
pub struct BaseFrozenUrl(pub url::Url);

/// On an element that the parser of a document created before the `<base>` element that
/// gives the document its base URL ([`crate::EcsDom::first_base_with_href`]). The parser
/// was at the element when that `<base>` did not exist yet.
///
/// Written by `elidex_html_parser_strict::mark_created_before_base` when the parse has
/// ended. It tells of the parse, so no later change of the tree writes it and no clone
/// copies it.
#[derive(Debug, Clone, Copy)]
pub struct CreatedBeforeBase;

/// Derived document base URL — first `<base>`'s frozen URL OR the
/// fallback URL when no qualifying `<base>` exists.
///
/// Always present on Document entities (eager populate at
/// [`crate::EcsDom::create_document_root`]). Maintained by
/// `elidex_dom_api::BaseUrlMaintainer`.
#[derive(Debug, Clone)]
pub struct DocumentBaseUrl(pub url::Url);

/// A Document's about base URL (HTML §3.1.1), present where it is non-null.
///
/// Only an `about:blank` or `about:srcdoc` document has one. It is a snapshot
/// that does not change for the life of the document.
///
/// Written by `elidex_dom_api::finish_parsed_document` and copied to a clone of the
/// Document.
#[derive(Debug, Clone)]
pub struct AboutBaseUrl(pub url::Url);

/// The CSP list of a Document's policy container (HTML §7.1.7).
///
/// The writer that makes the document root of a navigation writes it with the
/// root: the policies of the response, or the copy that a local document takes. It
/// is there also without a policy. `elidex_dom_api::finish_parsed_document` adds the
/// policies of the `meta` elements.
#[derive(Debug, Clone)]
pub struct DocumentCspList(pub elidex_plugin::CspList);

/// The top-level creation URL of a frame's Document (HTML §8.1.3.1
/// environments), which its settings object takes at creation (§7.5.1 *create and
/// initialize a Document object* steps 11.7 and 11.9.2).
///
/// Present on the Document of every frame, its error document included, and on
/// no top-level Document, whose own URL is used. A navigation of the frame
/// carries it to the new Document.
///
/// Written by `elidex_dom_api::set_top_level_creation_url`. No clone copies it.
#[derive(Debug, Clone)]
pub struct TopLevelCreationUrl(pub url::Url);

/// The referrer source of an iframe `srcdoc` document (Referrer Policy §8.3
/// *Determine request's Referrer* step 3, "client", steps 2.3 and 2.4): the URL
/// of its nearest container document that is not `srcdoc`, so never
/// `about:srcdoc`.
///
/// Present on the Document of an iframe `srcdoc` document only. It is the value
/// as the navigation of the frame started.
///
/// Written by `elidex_dom_api::set_srcdoc_referrer_source`. No clone copies it.
#[derive(Debug, Clone)]
pub struct SrcdocReferrerSource(pub url::Url);

/// Tree structure relationships linking entities into a DOM tree.
///
/// Fields are `pub(crate)` to ensure tree mutations go through [`EcsDom`]
/// methods, which enforce invariants (no cycles, consistent sibling links).
///
/// **Warning:** `Clone` is derived for internal snapshotting only. Inserting a
/// cloned `TreeRelation` as a component on a different entity will break tree
/// invariants. Always use [`EcsDom`] mutation methods instead.
///
/// [`EcsDom`]: crate::EcsDom
#[derive(Debug, Default)]
pub struct TreeRelation {
    pub(crate) parent: Option<Entity>,
    pub(crate) first_child: Option<Entity>,
    pub(crate) last_child: Option<Entity>,
    // hecs uses u32 entity IDs. A parent takes one ID itself, so even
    // a world with every other ID as a direct child fits both counters.
    /// Direct children exposed by childNodes, excluding internal shadow roots.
    pub(crate) exposed_child_count: u32,
    /// Direct element children for ParentNode.children and childElementCount.
    pub(crate) child_element_count: u32,
    pub(crate) next_sibling: Option<Entity>,
    pub(crate) prev_sibling: Option<Entity>,
    /// Monotonically increasing version counter for live collection cache invalidation.
    /// Bumped on any mutation (child add/remove, attribute change) that affects
    /// the subtree rooted at this entity. Propagated to ancestors via `rev_version()`.
    pub(crate) inclusive_descendants_version: u64,
    // These are only hints derived from sibling order. Concurrent readers
    // of the same tree find and publish the same endpoint in each direction.
    element_ends: once_cell::race::OnceBox<element_ends::ElementEnds>,
}

mod element_ends;

impl Clone for TreeRelation {
    fn clone(&self) -> Self {
        Self {
            parent: self.parent,
            first_child: self.first_child,
            last_child: self.last_child,
            exposed_child_count: self.exposed_child_count,
            child_element_count: self.child_element_count,
            next_sibling: self.next_sibling,
            prev_sibling: self.prev_sibling,
            inclusive_descendants_version: self.inclusive_descendants_version,
            element_ends: once_cell::race::OnceBox::default(),
        }
    }
}

/// Text content for text nodes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextContent(pub DomString);

// The inline-layout persistence family lives in its own submodule, same reason
// and same shape as `inline_style` below; re-exported so `components::InlineFlow`
// (and friends) still resolve.
mod inline_flow;
pub use inline_flow::{
    ColumnFlowSlice, InlineBoxStart, InlineBoxStarts, InlineFlow, InlineFlowLine, InlineFlowRun,
    InlineFragment, NonAtomicInlineBox,
};

// `InlineStyle` (the CSSOM inline-declaration block) lives in its own
// submodule to keep this shared component-definition file under the
// 1000-line limit; re-exported so `components::InlineStyle` still resolves.
mod inline_style;
pub use inline_style::InlineStyle;

mod layout_records;
pub use layout_records::InColumn;

/// Marker component for pseudo-element entities (`::before`, `::after`).
///
/// Pseudo-element entities are generated during style resolution and
/// inserted as children of the originating element. They carry a
/// `ComputedStyle` and `TextContent` but are not real DOM elements.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PseudoElementMarker {
    /// Generated before the originating element's content.
    Before,
    /// Generated after the originating element's content.
    After,
}

/// Resolved list-item marker text (CSS Lists 3 §4.6 implicit `list-item`
/// counter, §4.7 `counter()` formatting) for a `display: list-item` element.
///
/// Written by the pre-layout generated-content pass (`elidex-style`) as the
/// single source of marker text (One-issue-one-way: render no longer runs the
/// counter machine to derive it), read by render's marker paint. The pass
/// **reconciles** this component every resolve — inserting it on a visible-type
/// list-item, removing it otherwise — so a stale value never survives an element
/// that stops being a list-item (the same explicit-clear discipline as
/// [`InlineFlow`]; element entities persist across re-resolves, unlike pseudo
/// entities which are regenerated). Render owns the `visibility` paint guard, so
/// this is written independently of the element's visibility.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListItemMarker(pub String);

/// Dynamic element state flags for CSS pseudo-class matching.
///
/// Tracks whether an element is hovered, focused or active.
/// Used by the selector engine to match `:hover`, `:focus`, `:active`,
/// `:visited`, and form-related pseudo-classes.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub struct ElementState(pub u16);

impl ElementState {
    pub const HOVER: u16 = 0x0001;
    pub const FOCUS: u16 = 0x0002;
    pub const ACTIVE: u16 = 0x0004;
    pub const VISITED: u16 = 0x0010;
    pub const DISABLED: u16 = 0x0020;
    pub const REQUIRED: u16 = 0x0080;
    pub const VALID: u16 = 0x0100;
    pub const INVALID: u16 = 0x0200;
    pub const READ_ONLY: u16 = 0x0400;

    /// Returns `true` if the given flag is set.
    #[must_use]
    pub fn contains(self, flag: u16) -> bool {
        self.0 & flag != 0
    }

    /// Set the given flag.
    pub fn insert(&mut self, flag: u16) {
        self.0 |= flag;
    }

    /// Clear the given flag.
    pub fn remove(&mut self, flag: u16) {
        self.0 &= !flag;
    }

    /// Set or clear the given flag based on `value`.
    pub fn set(&mut self, flag: u16, value: bool) {
        if value {
            self.insert(flag);
        } else {
            self.remove(flag);
        }
    }

    /// Returns `true` if no flags are set.
    #[must_use]
    pub fn is_empty(self) -> bool {
        self.0 == 0
    }
}

/// Shadow root mode (WHATWG DOM §4.8).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ShadowRootMode {
    /// Shadow root is accessible via `element.shadowRoot`.
    Open,
    /// Shadow root is not accessible via `element.shadowRoot`.
    Closed,
}

/// Slot assignment mode for shadow roots (WHATWG DOM §4.8).
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum SlotAssignmentMode {
    /// Slots are assigned by matching `<slot name>` attributes (default).
    #[default]
    Named,
    /// Slots are assigned manually via `slot.assign()`.
    Manual,
}

/// Marker: this entity is a shadow root.
///
/// A shadow root is a document fragment attached to a host element.
/// It provides style encapsulation and DOM isolation (WHATWG DOM §4.8).
#[derive(Clone, Copy, Debug)]
#[allow(clippy::struct_excessive_bools)] // mirrors ShadowRootInit's boolean members
pub struct ShadowRoot {
    /// DOM §4.8. A parser-created root may be claimed once by attachShadow.
    pub declarative: bool,
    /// Open or closed mode.
    pub mode: ShadowRootMode,
    /// The host element that owns this shadow root.
    pub host: Entity,
    /// Whether focus is delegated to the first focusable element in the shadow tree.
    pub delegates_focus: bool,
    /// How slots are assigned to light DOM children.
    pub slot_assignment: SlotAssignmentMode,
    /// Whether the shadow root is cloned by `Node.cloneNode` (WHATWG DOM §4.8).
    /// Behavior propagation through cloneNode is deferred to slot
    /// `#11-shadow-clone-serialize-propagation`; the field stores the
    /// init-time flag for feature-detection round-trip.
    pub clonable: bool,
    /// Whether the shadow root is serialized by HTML fragment serialization
    /// algorithms when `serializableShadowRoots=true` (WHATWG HTML §2.7.3).
    /// Behavior propagation is deferred to slot
    /// `#11-shadow-clone-serialize-propagation`; the field stores the
    /// init-time flag for feature-detection round-trip.
    pub serializable: bool,
    /// The shadow root's custom element registry is null (created
    /// with `attachShadow({customElementRegistry: null})`, DOM
    /// `attachShadow` step 2). Per-context registry lookup for
    /// fragment parsing inside the shadow tree is deferred with
    /// scoped registries (slot
    /// `#11-shadow-scoped-custom-element-registry`); the field stores
    /// the association so the spec slot is modeled and clones / init
    /// round-trips preserve it.
    pub null_registry: bool,
}

/// Marker: this element hosts a shadow root.
///
/// Attached to elements that have had `attachShadow()` called on them.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ShadowHost {
    /// The shadow root entity.
    pub shadow_root: Entity,
}

/// Forward-link from a `<template>` element to its associated **template
/// contents** `DocumentFragment` (HTML §4.12.3, slot
/// `#11-template-parser-content`).
///
/// Per §4.12.3 every `<template>` element has an associated
/// `DocumentFragment` ("created when the template element is created") into
/// which the parser inserts the template's children and which JS reads as
/// `template.content`.  `fragment` is that fragment entity — a
/// [`NodeKind::DocumentFragment`] held
/// **only** by this component, i.e. *detached* (never `append_child`'d into
/// the template, unlike [`ShadowRoot`], which is in-tree-but-skipped). Being
/// detached means no walk from the
/// [`document_root`](crate::EcsDom::document_root) (style, layout, paint, hit test,
/// `child_nodes`) reaches it, so none needs a skip-filter.
///
/// The despawn / adopt traversal
/// ([`despawn_subtree`](crate::EcsDom::despawn_subtree) /
/// [`adopt`](crate::EcsDom::adopt)'s walk) reaches the fragment
/// out-of-band (like a shadow root) so teardown leaves no orphan and DOM
/// §4.5 *adopt* step 3.4 runs the template's adopting steps: HTML §4.12.3
/// template *adopting steps* 1–2 adopt the contents into the *appropriate
/// template contents owner document* of the template's new node document,
/// not into that document itself. `clone a node`
/// (DOM §4.4 + §4.12.3 cloning steps) relinks a freshly-cloned fragment —
/// this component is in the deliberate-non-copy row, so a shallow clone
/// never aliases the source fragment.
#[derive(Clone, Copy, Debug)]
pub(crate) struct TemplateContents {
    /// The associated content `DocumentFragment` entity.
    pub fragment: Entity,
}

/// Owning template of a contents fragment.
#[derive(Clone, Copy, Debug)]
pub(crate) struct TemplateHost(pub Entity);

/// Forward-link from a Document to its **associated inert template
/// document** (HTML §4.12.3 *associated inert template document*,
/// `#associated-inert-template-document`): the Document that owns the
/// template contents of every `<template>` whose node document is this one.
///
/// Set once, by
/// [`appropriate_template_contents_owner_document`](crate::EcsDom::appropriate_template_contents_owner_document)
/// on first need (step 1.1.3). Its target carries [`InertTemplateDocument`].
/// No back-link: the spec defines no query from the inert document to its
/// document, and the lifetime runs from this side (destroying the Document
/// destroys its inert document, [`destroy_entity`](crate::EcsDom::destroy_entity)).
/// Not copied by a clone (a cloned Document gets its own on first need).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct AssociatedInertTemplateDocument(pub Entity);

/// Marks a Document "created by this algorithm" (HTML §4.12.3 *appropriate
/// template contents owner document* step 1.1.1): an inert template document,
/// whose browsing context is null. Read through
/// [`is_inert_template_document`](crate::EcsDom::is_inert_template_document).
/// Not copied by a clone (a clone of it is an ordinary Document).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct InertTemplateDocument(pub Entity);

/// Marker set on `<dialog>` entities by `dialog.showModal()`, cleared
/// by `dialog.close()` (HTML §4.11.4, slot `#11-tags-T2d-interactive`).
///
/// Render-side top-layer / focus-management consumption is deferred to
/// slot `#11-dialog-top-layer` (Phase 4 shell pairing).
#[derive(Clone, Copy, Debug)]
pub struct IsModalDialog;

/// Per-`<dialog>` return-value state (HTML §4.11.4).  Defaults to the
/// empty string; updated by `dialog.returnValue` setter or by the
/// optional argument to `dialog.close(returnValue?)`.  Slot
/// `#11-tags-T2d-interactive`.
#[derive(Clone, Debug, Default)]
pub struct DialogReturnValue(pub DomString);

/// Per-`<output>` default-value state (HTML §4.10.12).  Stored separately
/// from the rendered text so that form reset can restore the displayed
/// content from the default snapshot.  Slot `#11-tags-T2d-interactive`.
#[derive(Clone, Debug, Default)]
pub struct OutputDefaultValue(pub elidex_plugin::DomString);

/// Per-`<output>` value-mode override (HTML §4.10.12).  `None` means
/// the element is in default mode and reads/writes go through
/// `textContent`; `Some(_)` means the `value` IDL setter has been
/// called and the explicit override is the source of truth.  Cleared
/// by form reset.  Slot `#11-tags-T2d-interactive`.
#[derive(Clone, Debug, Default)]
pub struct OutputValueOverride(pub Option<elidex_plugin::DomString>);

/// RGBA8 bitmap owned by a document image entry or directly by a canvas.
#[derive(Debug, Clone)]
pub struct ImageData {
    /// RGBA8 pixel data (width × height × 4 bytes).
    ///
    /// The display list and the renderer share the buffer. Its id names the
    /// contents, so new pixels need a new `Blob`.
    pub pixels: Blob<u8>,
    /// Image width in pixels.
    pub width: u32,
    /// Image height in pixels.
    pub height: u32,
}

/// External CSS loaded for a `<link rel="stylesheet">` element
/// (HTML §4.6.8.23 — a `<link>` whose resource is successfully fetched and
/// parsable has an *associated CSS style sheet*; that association is what
/// includes the sheet in `document.styleSheets`, CSSOM §§6.2 and 6.2.3).
///
/// Attached by the resource loader after a successful fetch. The element
/// is the source of truth for its loaded sheet: the CSSOM stylesheet
/// walker, the per-entity stylesheet cache, and `link.sheet` all read it.
/// Absent when the link is not a stylesheet, has no href, or the fetch
/// failed — so component presence == "associated CSS style sheet exists".
#[derive(Clone, Debug)]
pub struct LinkStylesheet {
    /// CSSOM §6.1 origin-clean flag of this fetched sheet.
    pub origin_clean: bool,
    /// Raw CSS source text as fetched (parsed lazily by the CSSOM cache,
    /// mirroring how `<style>` text content is parsed lazily).
    pub source: Arc<str>,
    /// Resolved absolute URL of the linked sheet (CSSOM §6.2
    /// `StyleSheet.href`).
    pub href: String,
    /// Monotonic version, bumped on each write (loader attach +
    /// CSSOM `insertRule`/`deleteRule` flush). The per-entity stylesheet
    /// cache uses it as the O(1) divergence key, since a void `<link>`
    /// has no `inclusive_descendants_version` child-mutation signal.
    pub version: u64,
}

/// The kind of DOM node (WHATWG DOM §4.4 Node.nodeType).
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum NodeKind {
    /// Element node (nodeType = 1).
    Element,
    /// Attribute node (nodeType = 2). No entity of this kind is created.
    Attribute,
    /// Text node (nodeType = 3).
    Text,
    /// CDATA section node (nodeType = 4).
    CdataSection,
    /// Processing instruction node (nodeType = 7).
    ProcessingInstruction,
    /// Comment node (nodeType = 8).
    Comment,
    /// Document node (nodeType = 9).
    Document,
    /// Document type node (nodeType = 10).
    DocumentType,
    /// Document fragment node (nodeType = 11).
    DocumentFragment,
    /// Window object (WHATWG HTML §7.2).
    ///
    /// Not a Node per WHATWG DOM — has no `nodeType` — but tracked as a
    /// `NodeKind` so that the scripting layer can distinguish the global
    /// `window` entity from DOM tree entities with a uniform component query.
    /// Window entities carry only this component (no `TreeRelation`,
    /// `Attributes`, etc.) and never participate in tree traversal.
    Window,
    /// Dedicated worker global scope (WHATWG HTML §10.2.1.1
    /// `WorkerGlobalScope`).
    ///
    /// Like [`NodeKind::Window`], this is not a Node and has no `nodeType`.
    /// It marks two distinct (non-tree) entities the scripting layer attaches
    /// `EventListeners` to: on a **worker** `Vm`, the single worker-global-scope
    /// entity (the realm's Window analog); and on the **main** `Vm`, one entity
    /// per main-side `Worker` object (the parent's handle, brand-keyed by a
    /// `WorkerRef` component). So a worker VM has exactly one, but a main VM may
    /// have many. Such entities carry no `TreeRelation` and never participate in
    /// tree traversal.
    Worker,
    /// `OffscreenCanvas` object (WHATWG HTML §4.12.5.3 "The OffscreenCanvas
    /// interface").
    ///
    /// Like [`NodeKind::Window`] and [`NodeKind::Worker`], this is not a Node
    /// and has no `nodeType`. It marks an entity that hosts a detached 2D
    /// rendering target: one entity per `new OffscreenCanvas(w, h)` call OR per
    /// `HTMLCanvasElement.transferControlToOffscreen()` invocation. Such
    /// entities carry no `TreeRelation`, never participate in tree traversal,
    /// and (in v1, main-thread-only scope) live in the main `EcsDom`. The
    /// scripting layer brand-checks via `(NodeKind::OffscreenCanvas + HostObject
    /// over the entity)`, mirror of the `NodeKind::Worker` brand pattern.
    OffscreenCanvas,
}

impl NodeKind {
    /// Returns the WHATWG `Node.nodeType` numeric value.
    ///
    /// Returns `0` for [`NodeKind::Window`], which has no `nodeType`
    /// (Window is not a Node per WHATWG). `from_node_type(0)` is therefore
    /// `None`, i.e. Window is deliberately excluded from the round-trip.
    #[must_use]
    pub fn node_type(self) -> u32 {
        match self {
            Self::Element => 1,
            Self::Attribute => 2,
            Self::Text => 3,
            Self::CdataSection => 4,
            Self::ProcessingInstruction => 7,
            Self::Comment => 8,
            Self::Document => 9,
            Self::DocumentType => 10,
            Self::DocumentFragment => 11,
            Self::Window | Self::Worker | Self::OffscreenCanvas => 0,
        }
    }

    /// Whether this kind is a Node per WHATWG DOM (has a `nodeType`).
    ///
    /// `false` for [`NodeKind::Window`], [`NodeKind::Worker`], and
    /// [`NodeKind::OffscreenCanvas`] — all three are EventTargets but **not**
    /// Nodes (`nodeType == 0`). Node-argument coercion (`appendChild` /
    /// `insertBefore` / `ChildNode` / `ParentNode` etc.) must reject non-Node
    /// kinds so a `window` / `Worker` / `OffscreenCanvas` object cannot be
    /// inserted into the DOM tree.
    #[must_use]
    pub fn is_node(self) -> bool {
        self.node_type() != 0
    }

    /// Create a `NodeKind` from a WHATWG `Node.nodeType` numeric value.
    #[must_use]
    pub fn from_node_type(node_type: u32) -> Option<Self> {
        match node_type {
            1 => Some(Self::Element),
            2 => Some(Self::Attribute),
            3 => Some(Self::Text),
            4 => Some(Self::CdataSection),
            7 => Some(Self::ProcessingInstruction),
            8 => Some(Self::Comment),
            9 => Some(Self::Document),
            10 => Some(Self::DocumentType),
            11 => Some(Self::DocumentFragment),
            _ => None,
        }
    }
}

/// Data for a comment node (`<!-- ... -->`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommentData(pub DomString);

/// Data for a document type node (`<!DOCTYPE ...>`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DocTypeData {
    /// The `name` part of the doctype (e.g. `"html"`).
    pub name: String,
    /// The `publicId` part of the doctype.
    pub public_id: String,
    /// The `systemId` part of the doctype.
    pub system_id: String,
}

/// WHATWG DOM §4.4 *node document* (`#concept-node-document`) — the stored
/// fact for every non-Document node.
///
/// Written at creation (every creator takes a [`crate::NewNodeOwner`], so the
/// component is in the spawn tuple), by the cloners, and by DOM §4.5 *adopt*
/// ([`crate::EcsDom::adopt`], which every insertion runs); read only through
/// [`crate::EcsDom::node_document`]. Its absence means the node has no node
/// document — no position is consulted. Crate-private: no code outside
/// `elidex-ecs` can write or read it directly.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct AssociatedDocument(pub(crate) Entity);

/// Marks the root of a WHATWG HTML §13.4 fragment build
/// (*HTML fragment parsing algorithm*, `#html-fragment-parsing-algorithm`):
/// *initialize an HTML fragment parser* (`#initialize-an-html-fragment-parser`)
/// step 15 sets the parser's *insertion target redirection map*\[root\] to the
/// insertion location (fragment, null), and the algorithm's step 2 creates
/// that fragment in the target's node document. elidex keeps root as the build container and has no separate
/// fragment object, so root stands for the redirect target: a node created on
/// behalf of root, or linked under it, receives `redirect_document`
/// ([`crate::EcsDom::node_document_for_new_nodes`]).
///
/// Transient: inserted by `begin_detached_fragment` and despawned with root by
/// either teardown. Crate-private so no code outside `elidex-ecs` can write it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct FragmentParseRoot {
    /// The fragment's node document: the context's node document, or `None`
    /// for a documentless context.
    pub(crate) redirect_document: Option<Entity>,
}

/// Physical displacements from the initial scroll position, including zero.
/// Keep both endpoints exact: subtracting a fractional client size from a
/// rounded total can turn a wheel at the edge into a small movement.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ScrollRange {
    min: Vector,
    max: Vector,
}

impl ScrollRange {
    /// Each edge must include the initial position. An invalid or non-finite
    /// edge contributes no travel on its side.
    #[must_use]
    pub fn new(min: Vector, max: Vector) -> Self {
        let finite = |edge: f32| if edge.is_finite() { edge } else { 0. };
        Self {
            min: Vector::new(finite(min.x).min(0.), finite(min.y).min(0.)),
            max: Vector::new(finite(max.x).max(0.), finite(max.y).max(0.)),
        }
    }

    /// Leftmost and topmost offsets.
    #[must_use]
    pub fn min(self) -> Vector {
        self.min
    }

    /// Rightmost and bottommost offsets.
    #[must_use]
    pub fn max(self) -> Vector {
        self.max
    }

    /// A range starting at zero, as for the viewport.
    #[must_use]
    pub fn from_sizes(content: Size, client: Size) -> Self {
        Self::new(
            Vector::<f32>::ZERO,
            Vector::new(content.width - client.width, content.height - client.height),
        )
    }
}

/// Scroll state for elements with `overflow: scroll | auto | hidden`.
///
/// Tracks the current scroll position and content/client dimensions
/// for scroll containers (CSS Overflow L3 §3).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ScrollState {
    /// Bounds of the committed displacement.
    pub range: ScrollRange,
    /// Current scroll offset in CSS pixels (displacement from origin).
    pub scroll_offset: Vector,
    /// Visible client area size (padding box minus scrollbar).
    pub client_size: Size,
}

impl ScrollState {
    /// Create a new `ScrollState` with the given dimensions.
    #[must_use]
    pub fn new(
        scroll_width: f32,
        scroll_height: f32,
        client_width: f32,
        client_height: f32,
    ) -> Self {
        let client_size = Size::new(client_width, client_height);
        Self {
            range: ScrollRange::from_sizes(Size::new(scroll_width, scroll_height), client_size),
            scroll_offset: Vector::<f32>::ZERO,
            client_size,
        }
    }

    /// Scrollable extent, including the visible part.
    #[must_use]
    pub fn scroll_size(&self) -> Size {
        let span = self.range.max - self.range.min;
        Size::new(
            self.client_size.width + span.x,
            self.client_size.height + span.y,
        )
    }

    /// Clamp requests to the range. NaN means zero and infinities
    /// select the corresponding finite endpoint.
    pub fn clamp_scroll(&mut self) {
        let clamp = |x: f32, min, max| if x.is_nan() { 0. } else { x.clamp(min, max) };
        self.scroll_offset.x = clamp(self.scroll_offset.x, self.range.min.x, self.range.max.x);
        self.scroll_offset.y = clamp(self.scroll_offset.y, self.range.min.y, self.range.max.y);
    }
}

/// Marker for anonymous table objects (CSS 2.1 §17.2.1).
///
/// Re-layout reuses existing entities with this marker to prevent
/// duplicate anonymous box generation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AnonymousTableMarker;

/// Lazy loading attribute states used by `<iframe>` and `<img>` (HTML §2.5.7).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum LoadingAttribute {
    /// Load immediately (default).
    #[default]
    Eager,
    /// Defer loading until near the viewport (lazy loading).
    Lazy,
}

/// Data for an `<iframe>` element (WHATWG HTML §4.8.5).
///
/// Stored as an ECS component on iframe entities. Used by layout for
/// intrinsic sizing (replaced element model) and by the shell for
/// iframe lifecycle management.
#[derive(Debug, Clone)]
#[allow(clippy::struct_excessive_bools)]
pub struct IframeData {
    /// URL to load (`src` attribute).
    pub src: Option<DomString>,
    /// Inline HTML content (`srcdoc` attribute).
    pub srcdoc: Option<DomString>,
    /// Raw sandbox attribute value.
    pub sandbox: Option<DomString>,
    /// Iframe width in CSS pixels (HTML attribute, default 300).
    pub width: u32,
    /// Iframe height in CSS pixels (HTML attribute, default 150).
    pub height: u32,
    /// Frame name for targeting (`name` attribute).
    pub name: Option<DomString>,
    /// Loading strategy.
    pub loading: LoadingAttribute,
    /// Whether fullscreen is allowed (`allowfullscreen` attribute).
    pub allow_fullscreen: bool,
    /// Referrer policy (`referrerpolicy` attribute).
    pub referrer_policy: Option<DomString>,
    /// Permissions policy (`allow` attribute).
    pub allow: Option<DomString>,
    /// Whether credentials are suppressed (`credentialless` attribute).
    pub credentialless: bool,
}

impl IframeData {
    /// Create `IframeData` from HTML attributes.
    ///
    /// Production callers: the parser's `element_init` derivation pass
    /// and the ecs cloner, which re-derives from the *cloned*
    /// attributes (clone-policy "derived re-derive", see
    /// `dom::tree_clone` — a verbatim copy would propagate a component
    /// gone stale against its attributes).  A *generic* `setAttribute`
    /// → `IframeData` re-derivation path now runs at the
    /// `EcsDom::set_attribute` / mutation-flush reconcile seam
    /// (`EcsDom::reconcile_attribute_derived_components`), which closed
    /// the `IframeData` half of slot
    /// `#11-derived-component-attr-maintenance` — the shell iframe
    /// lifecycle re-derives through that seam too.  (Per-property eager
    /// IDL-setter maintenance survives only boa-side, slated for
    /// deletion in D-26 PR7 and consistent because each setter records
    /// the corresponding attribute mutation.)
    #[must_use]
    pub fn from_attributes(attrs: &Attributes) -> Self {
        Self {
            src: attrs.get("src").cloned(),
            srcdoc: attrs.get("srcdoc").cloned(),
            sandbox: attrs.get("sandbox").cloned(),
            width: attrs
                .get("width")
                .and_then(DomString::as_scalar)
                .and_then(|v| v.parse().ok())
                .unwrap_or(300),
            height: attrs
                .get("height")
                .and_then(DomString::as_scalar)
                .and_then(|v| v.parse().ok())
                .unwrap_or(150),
            name: attrs.get("name").cloned(),
            loading: if attrs
                .get("loading")
                .and_then(DomString::as_scalar)
                .is_some_and(|v| v.eq_ignore_ascii_case("lazy"))
            {
                LoadingAttribute::Lazy
            } else {
                LoadingAttribute::Eager
            },
            allow_fullscreen: attrs.contains("allowfullscreen"),
            referrer_policy: attrs.get("referrerpolicy").cloned(),
            allow: attrs.get("allow").cloned(),
            credentialless: attrs.contains("credentialless"),
        }
    }
}

impl Default for IframeData {
    fn default() -> Self {
        Self {
            src: None,
            srcdoc: None,
            sandbox: None,
            width: 300,
            height: 150,
            name: None,
            loading: LoadingAttribute::Eager,
            allow_fullscreen: false,
            referrer_policy: None,
            allow: None,
            credentialless: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scroll_state_new_and_defaults() {
        let s = ScrollState::new(500.0, 1000.0, 300.0, 400.0);
        assert_eq!(s.scroll_offset, Vector::<f32>::ZERO);
        assert_eq!(s.scroll_size().width, 500.0);
        assert_eq!(s.scroll_size().height, 1000.0);
        assert_eq!(s.client_size.width, 300.0);
        assert_eq!(s.client_size.height, 400.0);

        let d = ScrollState::default();
        assert_eq!(d.scroll_offset, Vector::<f32>::ZERO);
        assert_eq!(d.scroll_size().width, 0.0);
    }

    #[test]
    fn scroll_state_clamp() {
        let mut s = ScrollState::new(500.0, 1000.0, 300.0, 400.0);
        s.scroll_offset = Vector::new(999.0, -10.0);
        s.clamp_scroll();
        assert!((s.scroll_offset.x - 200.0).abs() < f32::EPSILON);
        assert_eq!(s.scroll_offset.y, 0.0);
    }

    #[test]
    fn scroll_state_max_scroll_zero_content() {
        let s = ScrollState::new(100.0, 50.0, 200.0, 100.0);
        assert_eq!(s.range.max.x, 0.0);
        assert_eq!(s.range.max.y, 0.0);
    }
}
