//! Element (and more generally, DOM) wrapper creation.
//!
//! `create_element_wrapper(entity)` is the single entry point used by
//! every host-side DOM API that needs to surface an Entity as a JS
//! object.  It enforces two invariants:
//!
//! 1. **Identity** — `el === el` across repeated lookups.  The
//!    wrapper `ObjectId` is cached in `HostData::wrapper_cache`, keyed
//!    by `Entity::to_bits().get()`.  A cache hit returns the existing
//!    ObjectId without allocating.
//! 2. **Prototype chain dispatched by node kind** —
//!    `HostData::prototype_kind_for` routes each entity (by its
//!    `NodeKind`) to one of these prototype chains:
//!    - Element (`NodeKind::Element`) →
//!      `Element.prototype → Node.prototype → EventTarget.prototype`
//!    - Text (`NodeKind::Text`) →
//!      `Text.prototype → CharacterData.prototype → Node.prototype`
//!    - CDATASection → `CDATASection.prototype → Text.prototype`
//!    - Other CharacterData (Comment / PI) →
//!      `CharacterData.prototype → Node.prototype`
//!    - DocumentType → `DocumentType.prototype → Node.prototype`
//!    - DocumentFragment → `DocumentFragment.prototype → Node.prototype`
//!      (a ShadowRoot entity → `ShadowRoot.prototype →
//!      DocumentFragment.prototype → Node.prototype`)
//!    - Document → `Document.prototype → Node.prototype`
//!    - Other Node (a `NodeKind` with no dedicated prototype, e.g.
//!      Window / Worker / OffscreenCanvas) → `Node.prototype` directly.
//!      An entity with no `NodeKind` at all is unreachable
//!      (debug-asserted in `prototype_kind_for`).
//!
//!    All chains terminate at `Object.prototype` via `Node.prototype
//!    → EventTarget.prototype`, so Node-level members (`parentNode`,
//!    `nodeType`, `textContent`, …) are visible on every DOM wrapper.
//!    Window is wrapped independently (see `vm/globals.rs`) and does
//!    *not* chain through `Node.prototype` — Window is an
//!    EventTarget but not a Node per WHATWG.
//!
//! The wrapper carries only `ObjectKind::HostObject { entity_bits }`
//! and its prototype slot — no properties are installed at creation.
//! Per-interface methods (e.g. `getAttribute`, `textContent`) are
//! installed on the shared prototypes rather than duplicated onto
//! each wrapper.

#[cfg(feature = "engine")]
use super::super::shape;
#[cfg(feature = "engine")]
use super::super::value::{Object, ObjectId, ObjectKind, PropertyStorage};
#[cfg(feature = "engine")]
use super::super::VmInner;
#[cfg(feature = "engine")]
use super::super::{host_data::PrototypeKind, wrapper_intern::WrapperKind};

#[cfg(feature = "engine")]
impl VmInner {
    /// Return the shared JS wrapper ObjectId for `entity`, allocating a
    /// new `HostObject` on the first call and reusing the cached one on
    /// every subsequent call.
    ///
    /// # Panics
    ///
    /// Panics if `HostData` has not been *installed* via
    /// `Vm::install_host_data` (the cache lives on `HostData`), or if
    /// `event_target_prototype` has not been initialised
    /// (`register_globals` not yet run — impossible after `Vm::new`).
    ///
    /// **Invariant: allocation happens only while bound.**  A *cache miss*
    /// while unbound panics (hard `assert!`, also in release).  The
    /// prototype is chosen from `NodeKind` exactly once, at first
    /// allocation; unbound, `NodeKind` is unreadable, so any answer would
    /// be a silent, permanent wrong prototype cached for the VM's life.  A
    /// loud failure is fail-safe; "do not cache while unbound" is rejected
    /// because a later bound wrap would return a different object and
    /// break SameObject (C1-pre D-3 / R-4).  A cache *hit* while unbound
    /// is allowed: wrappers retained across `Vm::unbind()` keep working.
    /// Calling methods on the returned wrapper that touch `dom()` still
    /// requires a bound HostData; see the per-native checks in
    /// `vm/host/event_target.rs`.
    ///
    /// # GC safety
    ///
    /// `alloc_object` may trigger a collection before the new object
    /// is installed.  The caller must not hold any `&Object` references
    /// across this call.  The freshly-returned `ObjectId` is rooted by
    /// `wrapper_cache` immediately after allocation; until that point
    /// the only reference is the local — no GC-traceable structure
    /// points at it, and no intervening allocation happens, so GC
    /// cannot run in that window.
    pub(crate) fn create_element_wrapper(&mut self, entity: elidex_ecs::Entity) -> ObjectId {
        // Fast path: identity cache hit.  `HostData` borrow is scoped
        // to this block so the subsequent `alloc_object` call (which
        // needs `&mut self`) is unblocked on miss.
        if let Some(existing) = self
            .host_data
            .as_deref()
            .and_then(|hd| hd.primary_wrapper(entity))
        {
            return existing;
        }
        // Pick the prototype based on the entity's DOM node kind.
        // `prototype_kind_for` centralises the Element / Text /
        // Comment / other-Node dispatch for wrapper creation:
        //
        // - Element             → `Element.prototype`
        //                         (→ Node.prototype → EventTarget.prototype).
        // - Text                → `Text.prototype`
        //                         (→ CharacterData.prototype → Node.prototype).
        // - CDATASection        → `CDATASection.prototype → Text.prototype`.
        // - Comment / PI        → `CharacterData.prototype`
        //                         (→ Node.prototype).
        // - Document            → `Document.prototype`
        //                         (→ Node.prototype), the one place a
        //                         Document wrapper's shape is decided.
        // - other node kinds    → `Node.prototype` directly.
        //
        // Allocation is bound-only (asserted below); there is no
        // unbound fallback.
        //
        // `Window` is NOT wrapped via this path — it gets an
        // independent `HostObject` allocated in `register_globals`
        // whose prototype chain skips `Node.prototype` so Node
        // members do not appear on `window` (WHATWG: Window is an
        // EventTarget but not a Node).
        assert!(
            self.host_data
                .as_deref()
                .is_some_and(super::super::host_data::HostData::is_bound),
            "create_element_wrapper allocates only while bound; the prototype is chosen from \
             NodeKind once, at first allocation (C1-pre D-3)"
        );
        let kind = self
            .host_data
            .as_deref()
            .expect("create_element_wrapper requires installed HostData")
            .prototype_kind_for(entity);
        let proto = self.node_wrapper_prototype(kind, entity);
        let obj = self.alloc_object(Object {
            kind: ObjectKind::HostObject {
                entity_bits: entity.to_bits().get(),
            },
            storage: PropertyStorage::shaped(shape::ROOT_SHAPE),
            prototype: Some(proto),
            extensible: true,
        });

        // Register in the wrapper cache so the next lookup for this
        // Entity returns the same ObjectId (and the object stays
        // rooted via `HostData::gc_root_object_ids`).
        let cache_kind = match kind {
            PrototypeKind::Text
            | PrototypeKind::CdataSection
            | PrototypeKind::OtherCharacterData => WrapperKind::CharacterDataNode,
            _ => WrapperKind::Node,
        };
        self.host_data
            .as_deref_mut()
            .expect("create_element_wrapper requires installed HostData")
            .cache_primary_node(entity, obj, cache_kind);
        if Some(proto) == self.document_prototype {
            self.define_document_unforgeables(obj);
        }
        obj
    }

    /// The prototype of the wrapper of `entity`, a node of this `kind`.
    fn node_wrapper_prototype(
        &self,
        kind: super::super::host_data::PrototypeKind,
        entity: elidex_ecs::Entity,
    ) -> ObjectId {
        match kind {
            super::super::host_data::PrototypeKind::Element => {
                let host = self.host_data.as_deref().expect("bound element");
                match host.dom_shared().namespace_of(entity) {
                    elidex_ecs::Namespace::Html => self.html_interface_prototype(entity),
                    elidex_ecs::Namespace::MathMl => self.mathml_element_prototype,
                    elidex_ecs::Namespace::Svg => {
                        host.dom_shared().with_tag_name(entity, |tag| match tag {
                            Some("svg") => self.svg_svg_prototype,
                            Some("a") => self.svg_a_prototype,
                            Some("style") => self.svg_style_prototype,
                            Some("script") => self.svg_script_prototype,
                            _ => self.svg_element_prototype,
                        })
                    }
                }
                .or(self.element_prototype)
                .expect("element prototype registered")
            }
            super::super::host_data::PrototypeKind::Text => {
                // Text wrappers chain `Text.prototype →
                // CharacterData.prototype`; fall back to
                // `CharacterData.prototype` during the narrow
                // bootstrap window after CharacterData is registered
                // but before `register_text_prototype` runs.
                self.text_prototype
                    .or(self.character_data_prototype)
                    .expect(
                        "create_element_wrapper called before register_character_data_prototype",
                    )
            }
            super::super::host_data::PrototypeKind::CdataSection => self
                .cdata_section_prototype
                .expect("create_element_wrapper called before register_text_prototype"),
            super::super::host_data::PrototypeKind::OtherCharacterData => self
                .character_data_prototype
                .expect("create_element_wrapper called before register_character_data_prototype"),
            super::super::host_data::PrototypeKind::DocumentType => self
                .document_type_prototype
                .or(self.node_prototype)
                .expect("create_element_wrapper called before register_node_prototype"),
            super::super::host_data::PrototypeKind::DocumentFragment => self
                .document_fragment_prototype
                .or(self.node_prototype)
                .expect("create_element_wrapper called before register_node_prototype"),
            super::super::host_data::PrototypeKind::ShadowRoot => self
                .shadow_root_prototype
                .or(self.document_fragment_prototype)
                .or(self.node_prototype)
                .expect("create_element_wrapper called before register_shadow_root_prototype"),
            // Scope rule (not a silent fallback): `Document.prototype` is
            // `[Exposed=Window]`, so only the Window global scope has one.
            // A worker / SW VM binds an internal Document entity that
            // script must not see as a Document; its wrapper keeps
            // `Node.prototype` so no Document members (`cookie`,
            // `createElement`, ...) reach a worker (slot
            // `#11-worker-scope-exposes-window-only-interfaces`).  On
            // Window the prototype MUST be registered (no fallback).
            super::super::host_data::PrototypeKind::Document
                if !matches!(
                    self.global_scope_kind,
                    super::super::GlobalScopeKind::Window
                ) =>
            {
                self.node_prototype
                    .expect("create_element_wrapper called before register_node_prototype")
            }
            super::super::host_data::PrototypeKind::Document => self
                .document_prototype
                .expect("create_element_wrapper called before register_document_prototype"),
            super::super::host_data::PrototypeKind::OtherNode => self
                .node_prototype
                .expect("create_element_wrapper called before register_node_prototype"),
        }
    }

    /// The prototype of an element in the HTML namespace: that of the element
    /// interface of its local name (HTML §3.2.2).  An interface for which the
    /// VM has no prototype has `HTMLElement.prototype`, by name, so that it is
    /// never taken for an unknown element.
    fn html_interface_prototype(&self, entity: elidex_ecs::Entity) -> Option<ObjectId> {
        use elidex_dom_api::HtmlElementInterface as I;

        let host = self.host_data.as_deref().expect("bound element");
        let interface = host
            .dom_shared()
            .with_tag_name(entity, |tag| {
                tag.map(elidex_dom_api::html_element_interface)
            })
            .unwrap_or(I::Element);
        match interface {
            I::Element
            | I::Audio
            | I::Directory
            | I::Embed
            | I::Font
            | I::Frame
            | I::FrameSet
            | I::Marquee
            | I::Mod
            | I::Object
            | I::Param
            | I::SelectedContent
            | I::Source
            | I::Track
            | I::Video => self.html_element_prototype,
            I::Unknown => self.html_unknown_element_prototype,
            I::Anchor => self.html_anchor_prototype,
            I::Area => self.html_area_prototype,
            I::Base => self.html_base_prototype,
            I::Body => self.html_body_prototype,
            I::Br => self.html_br_prototype,
            I::Button => self.html_button_prototype,
            I::Canvas => self.html_canvas_prototype,
            I::TableCaption => self.html_table_caption_prototype,
            I::Quote => self.html_quote_prototype,
            I::TableCol => self.html_table_col_prototype,
            I::Data => self.html_data_prototype,
            I::DataList => self.html_datalist_prototype,
            I::Details => self.html_details_prototype,
            I::Dialog => self.html_dialog_prototype,
            I::Div => self.html_div_prototype,
            I::DList => self.html_dlist_prototype,
            I::FieldSet => self.html_fieldset_prototype,
            I::Form => self.html_form_prototype,
            I::Heading => self.html_heading_prototype,
            I::Head => self.html_head_prototype,
            I::Hr => self.html_hr_prototype,
            I::Html => self.html_html_prototype,
            I::IFrame => self.html_iframe_prototype,
            I::Image => self.html_image_prototype,
            I::Input => self.html_input_prototype,
            I::Label => self.html_label_prototype,
            I::Legend => self.html_legend_prototype,
            I::Li => self.html_li_prototype,
            I::Link => self.html_link_prototype,
            I::Map => self.html_map_prototype,
            I::Menu => self.html_menu_prototype,
            I::Meta => self.html_meta_prototype,
            I::Meter => self.html_meter_prototype,
            I::OList => self.html_olist_prototype,
            I::OptGroup => self.html_optgroup_prototype,
            I::Option => self.html_option_prototype,
            I::Output => self.html_output_prototype,
            I::Paragraph => self.html_p_prototype,
            I::Picture => self.html_picture_prototype,
            I::Pre => self.html_pre_prototype,
            I::Progress => self.html_progress_prototype,
            I::Script => self.html_script_prototype,
            I::Select => self.html_select_prototype,
            I::Slot => self.html_slot_prototype,
            I::Span => self.html_span_prototype,
            I::Style => self.html_style_prototype,
            I::Table => self.html_table_prototype,
            I::TableSection => self.html_table_section_prototype,
            I::TableCell => self.html_table_cell_prototype,
            I::Template => self.html_template_prototype,
            I::TextArea => self.html_textarea_prototype,
            I::Time => self.html_time_prototype,
            I::Title => self.html_title_prototype,
            I::TableRow => self.html_table_row_prototype,
            I::UList => self.html_ulist_prototype,
        }
        .or(self.html_element_prototype)
    }
}

/// D-T11. The body receiver checks the same namespace and local name
/// as wrapper allocation (HTML §3.2.2 and §4.3.1).
///
/// The tag test comes first: it is false for an unbound host, and `dom_shared`
/// asserts a bound one.
///
/// **Deviation:** step 4 matches the local name exactly, and
/// `HostData::tag_matches_ascii_case` compares ASCII-case-insensitively, so an
/// HTML-namespace element whose local name is `BODY` would pass. No production
/// path creates one yet; it becomes creatable with `createElementNS`
/// (`#11-vm-create-element-ns-missing`); the case issue is recorded under
/// `#11-html-element-type-tests-without-namespace`.
#[cfg(feature = "engine")]
pub(super) fn is_html_body_element(
    host: &super::super::host_data::HostData,
    entity: elidex_ecs::Entity,
) -> bool {
    host.tag_matches_ascii_case(entity, "body") && host.dom_shared().is_html_namespace(entity)
}

/// Whether `entity` is an `SVGSVGElement`: the namespace and local name that
/// wrapper allocation gives that prototype.
#[cfg(feature = "engine")]
pub(super) fn is_svg_svg_element(
    host: &super::super::host_data::HostData,
    entity: elidex_ecs::Entity,
) -> bool {
    let dom = host.dom_shared();
    dom.namespace_of(entity) == elidex_ecs::Namespace::Svg
        && dom.with_tag_name(entity, |tag| tag == Some("svg"))
}
