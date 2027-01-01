//! Shadow DOM methods for [`EcsDom`].

use crate::components::{
    NodeKind, ShadowHost, ShadowRoot, ShadowRootMode, SlotAssignmentMode, TagType, TreeRelation,
};
use crate::dom::tree::SiblingIndex;
use hecs::Entity;

use super::EcsDom;

/// Initializer for [`EcsDom::attach_shadow_with_init`], mirroring the
/// WebIDL `ShadowRootInit` dictionary (WHATWG DOM §4.9 "Interface
/// Element").
#[derive(Clone, Copy, Debug)]
#[allow(clippy::struct_excessive_bools)] // mirrors the WebIDL dictionary's boolean members
pub struct ShadowInit {
    pub mode: ShadowRootMode,
    pub delegates_focus: bool,
    pub slot_assignment: SlotAssignmentMode,
    pub clonable: bool,
    pub serializable: bool,
    /// `ShadowRootInit.customElementRegistry` was an explicit `null`
    /// — the shadow root's custom element registry is null (DOM
    /// `attachShadow` step 2). Stored on [`super::super::components::ShadowRoot`];
    /// per-context registry lookup for fragment parsing inside the
    /// shadow tree is deferred with scoped registries, slot
    /// `#11-shadow-scoped-custom-element-registry`.
    pub null_registry: bool,
}

impl Default for ShadowInit {
    fn default() -> Self {
        Self {
            mode: ShadowRootMode::Open,
            delegates_focus: false,
            slot_assignment: SlotAssignmentMode::Named,
            clonable: false,
            serializable: false,
            null_registry: false,
        }
    }
}

/// Error variants for [`EcsDom::attach_shadow_with_init`] per WHATWG
/// DOM §4.9 *attach a shadow root* (`#concept-attach-a-shadow-root`)
/// validation steps.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ShadowAttachError {
    /// Host entity doesn't exist or has no `TagType` component.
    InvalidEntity,
    /// Host is outside the HTML namespace or has an unsupported local name.
    InvalidTag,
    /// Creation requires a host without a shadow root.
    AlreadyAttached,
}

/// Error variants for [`EcsDom::slot_assign`] per WHATWG DOM §4.2.2.5
/// "manually assignable" validation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SlotAssignError {
    /// Target entity is not a `<slot>` element.
    NotASlot,
    /// One of the nodes is not an Element or Text (Comment / Document not slottable).
    InvalidNodeKind,
}

/// Tags allowed as shadow hosts per WHATWG DOM §4.9 *valid shadow host name* (`#valid-shadow-host-name`).
/// Custom elements (valid custom element names) are also valid shadow hosts.
pub(super) const VALID_SHADOW_HOST_TAGS: &[&str] = &[
    "article",
    "aside",
    "blockquote",
    "body",
    "div",
    "footer",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "header",
    "main",
    "nav",
    "p",
    "section",
    "span",
];

/// The custom element names that `attach_shadow` accepts today on a shadow
/// host: the names that HTML §4.13.3 allows
/// ([`crate::is_valid_custom_element_name`]), of which only those whose ASCII
/// characters are lowercase letters, digits, `-`, `_` and `.`, until
/// `#11-custom-element-name-acceptance-narrow`.
fn is_accepted_custom_element_name(name: &str) -> bool {
    crate::is_valid_custom_element_name(name)
        && name.chars().all(|c| {
            c.is_ascii_lowercase()
                || c.is_ascii_digit()
                || matches!(c, '-' | '_' | '.')
                || !c.is_ascii()
        })
}

/// Check if a tag name is valid as a shadow host (custom element or WHATWG whitelist).
fn is_valid_shadow_host(tag: &str) -> bool {
    is_accepted_custom_element_name(tag) || VALID_SHADOW_HOST_TAGS.contains(&tag)
}

// InsertionFinished may unwind after the physical append but before the
// host names the hidden child. From then on the stored count cannot be
// used as the length of the exposed list until all links are verified.
struct Attaching<'a> {
    dom: &'a mut EcsDom,
    registered: bool,
}

impl Drop for Attaching<'_> {
    fn drop(&mut self) {
        if !self.registered {
            self.dom.sibling_index = SiblingIndex::WalkOnly;
        }
    }
}

impl EcsDom {
    /// Attach a shadow root to the given host element with default init.
    ///
    /// Convenience wrapper around [`Self::attach_shadow_with_init`] for
    /// the simple two-arg case (mode only, all other init fields default).
    /// Retained for callers (CSS / style / test fixtures) that don't need
    /// to specify the full init.
    ///
    /// Returns `Err(ShadowAttachError)` per the same validation rules as
    /// [`Self::attach_shadow_with_init`].
    pub fn attach_shadow(
        &mut self,
        host: Entity,
        mode: ShadowRootMode,
    ) -> Result<Entity, ShadowAttachError> {
        self.attach_shadow_with_init(
            host,
            ShadowInit {
                mode,
                ..Default::default()
            },
        )
    }

    /// Attach a shadow root to the given host element with full init.
    ///
    /// Creates a new shadow root entity as a child of `host` and marks
    /// `host` with a `ShadowHost` component. Returns the shadow root entity.
    /// The shadow root's node document is the host's (WHATWG DOM §4.9
    /// *attach a shadow root* step 5, "given element's node document").
    ///
    /// Returns `Err(ShadowAttachError)` per WHATWG DOM §4.9 *attach a
    /// shadow root* validation:
    /// - [`ShadowAttachError::InvalidEntity`]: host doesn't exist or has no `TagType`
    /// - [`ShadowAttachError::InvalidTag`]: unsupported namespace or local name
    /// - [`ShadowAttachError::AlreadyAttached`]: host already has a shadow root
    pub fn attach_shadow_with_init(
        &mut self,
        host: Entity,
        init: ShadowInit,
    ) -> Result<Entity, ShadowAttachError> {
        let tag = self
            .world
            .get::<&TagType>(host)
            .map_err(|_| ShadowAttachError::InvalidEntity)?
            .0
            .clone();
        if !self.is_html_namespace(host) || !is_valid_shadow_host(&tag) {
            return Err(ShadowAttachError::InvalidTag);
        }
        if self.world.get::<&ShadowHost>(host).is_ok() {
            return Err(ShadowAttachError::AlreadyAttached);
        }

        // *Attach a shadow root* step 5: the shadow root is created "given
        // element's node document" (WHATWG DOM §4.9).
        let owner = self.node_document_for_new_nodes(host);
        let shadow_root = (
            ShadowRoot {
                declarative: false,
                mode: init.mode,
                host,
                delegates_focus: init.delegates_focus,
                slot_assignment: init.slot_assignment,
                clonable: init.clonable,
                serializable: init.serializable,
                null_registry: init.null_registry,
            },
            TreeRelation::default(),
        );
        let shadow_root_entity = self.spawn_node(NodeKind::DocumentFragment, shadow_root, owner);

        {
            let mut guard = Attaching {
                dom: self,
                registered: false,
            };
            if !guard.dom.append_child(host, shadow_root_entity) {
                guard.dom.despawn_with_link_revision(shadow_root_entity);
                return Err(ShadowAttachError::InvalidEntity);
            }
            // A reentrant attachment may already have installed a different
            // root. The count omits both, but the walk skips only one.
            if guard.dom.world.get::<&ShadowHost>(host).is_ok() {
                guard.dom.sibling_index = SiblingIndex::WalkOnly;
            }
            if !guard.dom.set_shadow_link(host, Some(shadow_root_entity)) {
                return Err(ShadowAttachError::InvalidEntity);
            }
            guard.registered = true;
        }

        self.initialize_named_slots(shadow_root_entity);
        self.mark_projection_dirty(shadow_root_entity);
        Ok(shadow_root_entity)
    }

    /// HTML §13.2.6.4.4 and DOM §4.4 clone step 6.5. Only parsers and
    /// cloning can set this flag on a newly attached root.
    ///
    /// # Panics
    /// Panics if `root` is not a live shadow root.
    pub fn mark_shadow_declarative(&mut self, root: Entity) {
        self.world
            .get::<&mut ShadowRoot>(root)
            .expect("freshly attached shadow root")
            .declarative = true;
    }

    /// Returns the shadow root entity for the given host, if any.
    ///
    /// Returns `None` if the shadow root entity has been destroyed (stale reference).
    #[must_use]
    pub fn get_shadow_root(&self, host: Entity) -> Option<Entity> {
        self.world
            .get::<&ShadowHost>(host)
            .ok()
            .map(|sh| sh.shadow_root())
            .filter(|&sr| self.world.contains(sr))
    }

    /// Install an intentionally invalid host redirect for structural-integrity fixtures.
    #[cfg(any(test, feature = "fixtures"))]
    pub fn set_shadow_redirect_fixture(&mut self, host: Entity, root: Entity) {
        self.edit_slot_topology_fixture(host, |world| {
            world
                .insert_one(host, ShadowHost::fixture(root))
                .expect("fixture host exists");
        });
    }

    /// Returns the host element of a `ShadowRoot` entity (WHATWG DOM
    /// `ShadowRoot.host`), or `None` if `entity` is not a shadow root.
    ///
    /// The inverse of [`Self::get_shadow_root`]. Used by the
    /// `ShadowRoot.innerHTML` fragment-parse path (§8.5.4 ShadowRoot-innerHTML
    /// step 2: "Let context be this's host") so the fragment is parsed in the
    /// host element's context, not the shadow root's. A single-component query
    /// (`ShadowRoot.host`) so callers in engine-independent crates need not
    /// reach into the component directly.
    #[must_use]
    pub fn shadow_host(&self, entity: Entity) -> Option<Entity> {
        self.world
            .get::<&ShadowRoot>(entity)
            .ok()
            .map(|sr| sr.host)
            .filter(|&host| self.world.contains(host))
    }

    /// Verified child prefix after shadow-host redirection, before slot substitution.
    pub fn checked_structural_children(
        &self,
        owner: Entity,
    ) -> (Vec<Entity>, Result<(), super::tree::StructuralStop>) {
        match self.checked_shadow_root(owner) {
            Ok(root) => self.visible_child_prefix(owner, root.unwrap_or(owner)),
            Err(stop) => (Vec::new(), Err(stop)),
        }
    }

    /// Verified physical children in tree order, excluding internal shadow-root edges.
    pub fn checked_physical_children(
        &self,
        parent: Entity,
    ) -> (Vec<Entity>, Result<(), super::tree::StructuralStop>) {
        self.visible_child_prefix(parent, parent)
    }

    fn visible_child_prefix(
        &self,
        owner: Entity,
        parent: Entity,
    ) -> (Vec<Entity>, Result<(), super::tree::StructuralStop>) {
        let mut children = Vec::new();
        let result = self.walk_structural_children(owner, parent, |child| {
            if !self.is_shadow_root(child) {
                children.push(child);
            }
        });
        (children, result)
    }

    /// Validate the host redirect before reading data owned by its shadow tree.
    pub fn checked_shadow_root(
        &self,
        host: Entity,
    ) -> Result<Option<Entity>, super::tree::StructuralStop> {
        let Ok(link) = self.world.get::<&ShadowHost>(host) else {
            return Ok(None);
        };
        let root = link.shadow_root();
        self.verify_attachment(host, root)?;
        Ok(Some(root))
    }

    pub(super) fn checked_shadow_host(
        &self,
        root: Entity,
    ) -> Result<Option<Entity>, super::tree::StructuralStop> {
        let Ok(link) = self.world.get::<&ShadowRoot>(root) else {
            return Ok(None);
        };
        let host = link.host;
        self.verify_attachment(host, root)?;
        Ok(Some(host))
    }

    pub(super) fn verify_attachment(
        &self,
        host: Entity,
        root: Entity,
    ) -> Result<(), super::tree::StructuralStop> {
        // A stop after the root was admitted belongs to the light-child list.
        self.walk_attached_host(host, root, |_| {}).map(|_| ())
    }

    pub(super) fn reciprocal_shadow_links(&self, host: Entity, root: Entity) -> bool {
        host != root
            && self.get_shadow_root(host) == Some(root)
            && self.shadow_host(root) == Some(host)
    }

    /// The host/root edge itself needs a verified incoming prefix. The
    /// remaining light-child edges carry independent completion evidence.
    pub(super) fn walk_attached_host(
        &self,
        host: Entity,
        root: Entity,
        mut admit: impl FnMut(Entity),
    ) -> Result<Result<(), super::StructuralStop>, super::StructuralStop> {
        let invalid = super::StructuralStop::InvalidRedirect(root);
        if !self.reciprocal_shadow_links(host, root) {
            return Err(invalid);
        }
        let mut attached = false;
        let completion = self.walk_structural_children(host, host, |child| {
            attached |= child == root;
            admit(child);
        });
        if attached {
            Ok(completion)
        } else {
            Err(invalid)
        }
    }

    /// Returns the composed children for layout/render traversal.
    ///
    /// - Shadow host -> shadow root's children (skip shadow root entity itself)
    /// - `<slot>` with `SlotAssignment` -> assigned nodes (or fallback: slot's own children)
    /// - Otherwise -> normal `children()`
    #[must_use]
    pub fn composed_children(&self, entity: Entity) -> Vec<Entity> {
        self.projected_children(entity)
            .unwrap_or_else(|| self.children(entity))
    }

    /// Direct children replacing the physical list, or `None` to iterate it in place.
    /// A shadow root can replace the list even when the root itself is empty.
    #[must_use]
    pub fn projected_children(&self, entity: Entity) -> Option<Vec<Entity>> {
        if let Some(root) = self.get_shadow_root(entity) {
            return Some(self.children(root));
        }
        if self.is_slot_element(entity) {
            let (members, status) = self.direct_slot_children(entity);
            if !members.is_empty() || status.is_err() {
                return Some(members);
            }
        }
        None
    }
}
