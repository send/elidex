use super::shadow::VALID_SHADOW_HOST_TAGS;
use super::*;
use crate::components::{
    Attributes, CommentData, DocTypeData, Namespace, NodeKind, ShadowHost, ShadowRoot,
    ShadowRootMode, SlotAssignmentMode, TextContent, TreeRelation,
};
use crate::dom::shadow::{ShadowAttachError, ShadowInit, SlotAssignError};

/// A `div` over `depth` nested `span`s, linked leaf first: an insertion walks up
/// to the root, so linking root first costs the square of the depth.
fn deep_tree_root(dom: &mut EcsDom, depth: usize) -> Entity {
    let mut top = elem(dom, "span");
    for _ in 1..depth {
        let parent = elem(dom, "span");
        assert!(dom.append_child(parent, top));
        top = parent;
    }
    let root = elem(dom, "div");
    assert!(dom.append_child(root, top));
    root
}

fn elem(dom: &mut EcsDom, tag: &'static str) -> Entity {
    dom.create_element_ownerless_fixture(tag, Attributes::default())
}

mod adopt_notification;
mod adopt_on_insert;
mod associated_document;
mod attribute_reconcile;
mod checked_membership;
mod clone;
mod connectivity;
mod creation;
mod destroy;
mod dispatch_guard;
mod equality;
mod id_lookup;
mod light_tree_steps;
mod mutation_hook;
mod mutation_hook_batch;
mod mutation_hook_fire_helpers;
mod mutation_hook_specialised;
mod mutation_index;
mod namespace;
mod node_kind;
mod shadow_dom;
mod slot_attachment;
mod slot_discovery;
mod slot_lifetime;
mod splice_utf16;
mod structural_edges;
mod teardown_window;
mod template_owner;
mod traversal;
mod tree_ops;
mod user_activation;
mod version;
mod wide_children;
