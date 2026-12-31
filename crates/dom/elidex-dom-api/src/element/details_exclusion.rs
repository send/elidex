//! `<details>.name` multi-disclosure exclusion algorithm
//! (HTML §4.11.1 — name attribute change steps).
//!
//! When a `<details>` element with a non-empty `name` attribute opens,
//! every other `<details>` in the same tree (document or shadow root)
//! whose `name` attribute is **byte-for-byte equal** to the opening
//! element's name attribute must auto-close.  The opener also fires a
//! `toggle` event on each closed sibling (`oldState="open"`,
//! `newState="closed"`) — that dispatch lives in the VM-side
//! `dispatch_toggle_event` helper; this module only walks the tree
//! and returns the set of siblings to close.
//!
//! ## Layering
//!
//! Pure-read tree walk over `&EcsDom` — no mutation, no script-side
//! API surface.  Engine-bound code (`html_details_proto.rs::details_set_open`)
//! calls this directly + applies attribute mutations + dispatches
//! ToggleEvents on each returned entity.  Per the CLAUDE.md "Layering
//! mandate" DOM tree walking belongs in engine-indep crates.
//!
//! ## Equality semantics (load-bearing)
//!
//! HTML §4.11.1 says the `name` attribute equality is **byte-for-byte**
//! (NOT ASCII-case-insensitive, NOT case-folded).  `name=g` and
//! `name=G` are distinct accordion groups.  Rust `&str` `==` on byte
//! slices already implements this; tests cover the case-distinct
//! requirement explicitly.
//!
//! ## Empty / missing name
//!
//! Per spec, `<details>` with empty or absent `name` does NOT
//! participate in exclusion: any number of nameless `<details>` can
//! be open simultaneously.  The walker exits early when `name` is
//! empty so the caller doesn't need to special-case the no-name path.
//!
//! ## Snapshot semantics
//!
//! The returned `Vec<Entity>` is a snapshot.  The caller iterates the
//! snapshot, removing the `open` attribute and dispatching a
//! ToggleEvent on each sibling.  If a ToggleEvent listener mutates
//! the DOM (e.g. opens another `<details name=X>` from inside the
//! handler), the new opening triggers its own exclusion walk — but
//! the snapshot insulates the in-flight close loop from
//! re-entry on already-collected entities.

use elidex_ecs::{Attributes, EcsDom, ElementNameQuery, Entity};

use crate::subtree_walk::walk_inclusive;

/// Walk the inclusive descendants of `root`, collecting open
/// `<details>` entities whose `name` attribute byte-equals `name` and
/// which are not `exclude` (the opening element itself).
///
/// Returns `Vec::new()` when `name.is_empty()` — empty-named
/// `<details>` do not participate in exclusion per HTML §4.11.1.
///
/// `exclude` lets the caller pass the opening element's own entity so
/// it doesn't appear in the close-list (the caller fires ToggleEvent
/// on itself separately, AFTER closing siblings).
#[must_use]
pub fn collect_open_details_by_name(
    dom: &EcsDom,
    root: Entity,
    name: impl Into<elidex_plugin::DomString>,
    exclude: Entity,
) -> Vec<Entity> {
    let name = name.into();
    if name.is_empty() {
        return Vec::new();
    }
    let mut result = Vec::new();
    walk_inclusive(dom, root, |entity| {
        if entity == exclude || !dom.matches_element_name(entity, ElementNameQuery::Html("details"))
        {
            return;
        }
        let Ok(attrs) = dom.world().get::<&Attributes>(entity) else {
            return;
        };
        // Open siblings only — closed `<details>` carry no `open`
        // attribute per HTML §4.11.1, so absent attribute === closed.
        if attrs.get("open").is_none() {
            return;
        }
        // Byte-for-byte name comparison (NOT ASCII-CI / NOT
        // case-folded).  `name=g` and `name=G` are distinct groups.
        if attrs.get("name") != Some(&name) {
            return;
        }
        result.push(entity);
    });
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use elidex_ecs::{Attributes, EcsDom};

    fn make_details(dom: &mut EcsDom, name: Option<&str>, open: bool) -> Entity {
        let entity = dom.create_element_ownerless_fixture("details", Attributes::default());
        if let Some(n) = name {
            dom.set_attribute(entity, "name", n);
        }
        if open {
            dom.set_attribute(entity, "open", "");
        }
        entity
    }

    fn make_div_parent(dom: &mut EcsDom, children: &[Entity]) -> Entity {
        let parent = dom.create_element_ownerless_fixture("div", Attributes::default());
        for &child in children {
            assert!(dom.append_child(parent, child));
        }
        parent
    }

    #[test]
    fn empty_name_returns_empty_vec() {
        let mut dom = EcsDom::new();
        let opener = make_details(&mut dom, None, false);
        let other = make_details(&mut dom, None, true);
        let parent = make_div_parent(&mut dom, &[opener, other]);
        let result = collect_open_details_by_name(&dom, parent, "", opener);
        assert!(result.is_empty(), "empty name → no exclusion");
    }

    #[test]
    fn exclude_self_from_collection() {
        let mut dom = EcsDom::new();
        let opener = make_details(&mut dom, Some("g"), true);
        let parent = make_div_parent(&mut dom, &[opener]);
        let result = collect_open_details_by_name(&dom, parent, "g", opener);
        assert!(result.is_empty(), "opener itself must not be collected");
    }

    #[test]
    fn collects_open_sibling_with_matching_name() {
        let mut dom = EcsDom::new();
        let opener = make_details(&mut dom, Some("g"), false);
        let sibling = make_details(&mut dom, Some("g"), true);
        let parent = make_div_parent(&mut dom, &[opener, sibling]);
        let result = collect_open_details_by_name(&dom, parent, "g", opener);
        assert_eq!(result, vec![sibling]);
    }

    #[test]
    fn ignores_closed_sibling_with_matching_name() {
        let mut dom = EcsDom::new();
        let opener = make_details(&mut dom, Some("g"), false);
        let closed_sibling = make_details(&mut dom, Some("g"), false);
        let parent = make_div_parent(&mut dom, &[opener, closed_sibling]);
        let result = collect_open_details_by_name(&dom, parent, "g", opener);
        assert!(
            result.is_empty(),
            "closed sibling must not be in the close-list"
        );
    }

    #[test]
    fn ignores_open_sibling_with_different_name() {
        let mut dom = EcsDom::new();
        let opener = make_details(&mut dom, Some("g"), false);
        let other_group = make_details(&mut dom, Some("h"), true);
        let parent = make_div_parent(&mut dom, &[opener, other_group]);
        let result = collect_open_details_by_name(&dom, parent, "g", opener);
        assert!(result.is_empty(), "different-name sibling stays open");
    }

    #[test]
    fn name_equality_is_byte_exact_not_case_insensitive() {
        let mut dom = EcsDom::new();
        let opener = make_details(&mut dom, Some("g"), false);
        let upper_sibling = make_details(&mut dom, Some("G"), true);
        let parent = make_div_parent(&mut dom, &[opener, upper_sibling]);
        let result = collect_open_details_by_name(&dom, parent, "g", opener);
        assert!(
            result.is_empty(),
            "name=G must not match name=g (byte equality, not ASCII-CI)"
        );
    }

    #[test]
    fn ignores_non_details_elements() {
        let mut dom = EcsDom::new();
        let opener = make_details(&mut dom, Some("g"), false);
        // A non-`<details>` element with name=g + open attr should NOT
        // participate.  Tag check guards against grouping/section
        // elements that happen to share the attribute names.
        let div = dom.create_element_ownerless_fixture("div", Attributes::default());
        dom.set_attribute(div, "name", "g");
        dom.set_attribute(div, "open", "");
        let parent = make_div_parent(&mut dom, &[opener, div]);
        let result = collect_open_details_by_name(&dom, parent, "g", opener);
        assert!(result.is_empty(), "non-details elements ignored");
    }

    #[test]
    fn collects_descendant_not_just_sibling() {
        // `<div><div><details name=g open></details></div></div>`
        // — exclusion walk descends through the wrapper.
        let mut dom = EcsDom::new();
        let opener = make_details(&mut dom, Some("g"), false);
        let nested = make_details(&mut dom, Some("g"), true);
        let inner_div = make_div_parent(&mut dom, &[nested]);
        let outer_div = make_div_parent(&mut dom, &[opener, inner_div]);
        let result = collect_open_details_by_name(&dom, outer_div, "g", opener);
        assert_eq!(result, vec![nested]);
    }

    #[test]
    fn deep_nesting_does_not_overflow_stack() {
        // Regression for R4 IMP: pre-fix the walker was recursive and
        // would overflow the thread stack at deep nesting.  Build a
        // 5000-deep `<div>` chain with the opener at the bottom, and
        // assert the walker completes without panic.  5000 is well
        // under MAX_ANCESTOR_DEPTH (10000) but enough to overflow the
        // recursive variant on a default-stack thread.
        let mut dom = EcsDom::new();
        let opener = make_details(&mut dom, Some("g"), false);
        // Wrap opener in 5000 nested divs.
        let mut current = opener;
        for _ in 0..5000 {
            let outer = dom.create_element_ownerless_fixture("div", Attributes::default());
            assert!(dom.append_child(outer, current));
            current = outer;
        }
        let result = collect_open_details_by_name(&dom, current, "g", opener);
        // No matching open siblings — opener is the only details, and
        // it's the exclude.
        assert!(result.is_empty(), "deep walk completed without overflow");
    }

    #[test]
    fn only_exact_html_details_join_the_group() {
        use elidex_ecs::{Namespace, NewNodeOwner};

        let mut dom = EcsDom::new();
        let opener = make_details(&mut dom, Some("g"), false);
        let sibling = make_details(&mut dom, Some("g"), true);
        let mut children = vec![opener];
        for (ns, tag) in [
            (Namespace::Svg, "details"),
            (Namespace::MathMl, "details"),
            (Namespace::Html, "DETAILS"),
        ] {
            let other = dom.create_element_ns(
                tag,
                ns,
                Attributes::default(),
                NewNodeOwner::ownerless_fixture(),
            );
            assert_eq!(dom.namespace_of(other).uri(), ns.uri());
            dom.set_attribute(other, "name", "g");
            dom.set_attribute(other, "open", "");
            children.push(other);
        }
        children.push(sibling);
        let parent = make_div_parent(&mut dom, &children);
        assert_eq!(
            collect_open_details_by_name(&dom, parent, "g", opener),
            [sibling]
        );
    }
}
