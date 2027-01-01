//! HTML-fragment DOM mutation setters — the WHATWG HTML §8.5 "DOM parsing and
//! serialization APIs" family (`innerHTML` / `setHTMLUnsafe` / `outerHTML` /
//! `insertAdjacentHTML`).
//!
//! Split out of [`super`] (`mutation/mod.rs`) to keep the §8.5 strict-first
//! fragment-parse + placement slice as a focused, cohesive submodule rather
//! than growing the general mutation module (One-issue-one-way; addresses the
//! elidex-review Axis 5 1000-line-file concern). All of these parse via the
//! §11.3 strict-first dispatcher `elidex_html_parser::parse_fragment_progressive`
//! and place the returned detached nodes.

use elidex_ecs::{EcsDom, Entity};

use super::{replacement_record, MutationRecord};

/// Options controlling [`apply_set_inner_html`] fragment-parse semantics.
///
/// Per HTML §8.5.5 (innerHTML setter) vs §8.5.2 (setHTMLUnsafe), the only
/// behavioural difference is whether `<template shadowrootmode>` children
/// are converted into declarative shadow roots on their parent element (nested
/// templates only; a top-level one is hostIsRoot and stays plain) or left as
/// plain `<template>` elements. The `_unsafe` JS API name refers
/// to Trusted Types sanitization which is unrelated to engine semantics;
/// from the algorithm's perspective the distinction is purely
/// "honour declarative shadow root markup yes/no".
#[derive(Clone, Copy, Debug)]
pub struct SetInnerHtmlOptions {
    /// When true, `<template shadowrootmode="open|closed">` children attach
    /// as a shadow root on their parent element (per HTML §4.12.3 (the
    /// `shadowrootmode` attribute) and the §13.2.6.4.4 template start tag), when
    /// nested. A top-level one (directly under the fragment root) stays a
    /// plain template (hostIsRoot), so the host never gets a shadow root.
    /// When false (the default, matching plain `innerHTML` semantics), the
    /// templates are left as ordinary `<template>` elements.
    pub allow_declarative_shadow: bool,
    /// HTML §13.4 uses the context element's node document.
    pub scripting: crate::ScriptingContext,
    /// When true, `html` is the whole content of the target's document, so the
    /// caller prepares its scripts
    /// ([`ParseFragmentOptions::whole_document`](elidex_html_parser::ParseFragmentOptions::whole_document)).
    /// Only `DOMParser.parseFromString` opts in.
    pub whole_document: bool,
}

impl SetInnerHtmlOptions {
    /// HTML §8.5.6. Parse an ordinary innerHTML fragment.
    #[must_use]
    pub fn new(scripting: crate::ScriptingContext) -> Self {
        Self {
            scripting,
            allow_declarative_shadow: false,
            whole_document: false,
        }
    }
}

/// Apply the `innerHTML` / `setHTMLUnsafe` setter algorithm (§8.5.5): parse
/// `html` as a fragment in the context element, then replace all of the
/// target's children with the parsed nodes. The return value is the record to
/// queue, if any. An empty replacement of an empty target produces none.
///
/// Per the HTML fragment parsing algorithm the fragment-parse **context** is the
/// target if it is an Element, otherwise the target's host ("Let context be target
/// if target is an Element; otherwise target's host"), i.e. the shadow root's
/// **host** for `ShadowRoot.innerHTML` — the parsing rules follow the host's tag/namespace while
/// the parsed nodes still replace the shadow root's own children. The
/// placement **target** is `entity`, except for a `<template>`: "set the inner
/// HTML" redirects the replacement to the template's **content fragment**
/// (HTML §4.12.3 — "if context is a template element, then set context to the
/// template's template contents"), so `template.innerHTML = …` populates
/// `template.content`, not the (always-empty) template light children.
///
/// The single `opts` parameter selects between the two JS-visible APIs:
/// `opts.allow_declarative_shadow = false` (the default) implements
/// `innerHTML`, while `true` implements `setHTMLUnsafe` (which honours
/// `<template shadowrootmode>` markup per HTML §4.12.3).
///
/// `pub` so VM bindings can invoke the algorithm directly (CLAUDE.md
/// layering mandate — DOM mutation logic lives engine-indep, not in
/// `vm/host/`).
pub fn apply_set_inner_html<'a>(
    dom: &mut EcsDom,
    entity: Entity,
    html: impl Into<elidex_html_parser::Markup<'a>>,
    opts: SetInnerHtmlOptions,
) -> Option<MutationRecord> {
    // HTML fragment parsing algorithm ("Let context be target if target is an
    // Element; otherwise target's host"): ShadowRoot.innerHTML parses in the host's
    // context; Element parses in its own. Placement target stays `entity` either
    // way.
    let context = if dom.is_shadow_root(entity) {
        dom.shadow_host(entity).unwrap_or(entity)
    } else {
        entity
    };

    // §11.3 strict-first fragment parse → detached nodes. Parse first (reads
    // only the context's tag/namespace/ancestry, never the target's
    // children), then replace all of the target's children with the result.
    let parse_opts = elidex_html_parser::ParseFragmentOptions {
        allow_declarative_shadow: opts.allow_declarative_shadow,
        scripting_disabled: opts.scripting.disabled_for(dom, context),
        whole_document: opts.whole_document,
    };
    let added =
        elidex_html_parser::parse_fragment_progressive_checked(html, context, dom, parse_opts)?;

    // HTML "set the inner HTML": for a `<template>` the parsed fragment
    // replaces the template's *content* fragment children (§4.12.3), not the
    // template element's (always-empty) light children. Non-templates and
    // shadow roots have no content fragment, so the target stays `entity`.
    let placement_target = dom.template_contents_fragment(entity).unwrap_or(entity);
    // DOM "remove" step-12 `isParentConnected` for the removed old children's
    // disconnectedCallback gate, captured before the clear (unchanged by it).
    let parent_was_connected = dom.is_connected(placement_target);
    let removed: Vec<Entity> = dom.children(placement_target);
    // DOM §4.2.3, replace all, step 7. Test the parsed nodes, since even
    // nonempty markup can leave the fragment empty.
    if removed.is_empty() && added.is_empty() {
        return None;
    }
    for &child in &removed {
        let _ = dom.remove_child(placement_target, child);
    }
    for &node in &added {
        let _ = dom.append_child(placement_target, node);
    }

    Some(MutationRecord {
        added_nodes: added,
        removed_nodes: removed,
        parent_was_connected,
        ..replacement_record(placement_target)
    })
}

fn body_context(dom: &mut EcsDom, parent: Entity) -> Entity {
    let owner = dom.node_document_for_new_nodes(parent);
    dom.create_element_with_owner("body", elidex_ecs::Attributes::default(), owner)
}

fn outer_context(dom: &mut EcsDom, parent: Entity) -> Entity {
    if dom.node_kind(parent) == Some(elidex_ecs::NodeKind::DocumentFragment) {
        body_context(dom, parent)
    } else {
        parent
    }
}

// HTML §§8.5.6–7. Only the parse uses the temporary body.
fn parse_in_context<'a>(
    dom: &mut EcsDom,
    parent: Entity,
    context: Entity,
    html: impl Into<elidex_html_parser::Markup<'a>>,
    scripting: crate::ScriptingContext,
) -> Option<Vec<Entity>> {
    let scripting_disabled = scripting.disabled_for(dom, context);
    let parsed = elidex_html_parser::parse_fragment_progressive_checked(
        html,
        context,
        dom,
        elidex_html_parser::ParseFragmentOptions {
            scripting_disabled,
            ..Default::default()
        },
    );
    if context != parent {
        let _ = dom.destroy_entity(context);
    }
    parsed
}

/// Error variants for [`apply_set_outer_html`] per WHATWG HTML §8.5.6
/// `outerHTML` setter algorithm.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum OuterHtmlError {
    /// The target entity has no parent, or its parent is the Document
    /// (Document children cannot be replaced via `outerHTML`).
    /// Surfaces as `DOMException("NoModificationAllowedError")` in JS.
    NoModificationAllowed,
}

/// Apply the `outerHTML` setter algorithm (HTML §8.5.6): parse `html`
/// in the parent's context, then replace `entity` with the parsed
/// fragment in the parent's child list.
///
/// Returns the resulting `MutationRecord` on success (`ChildList`
/// targeting the parent, with `removed_nodes = [entity]` and
/// `added_nodes` = the freshly parsed fragment roots).
///
/// HTML §8.5.6 step 5 uses a body in the same document for fragment parents.
pub fn apply_set_outer_html<'a>(
    dom: &mut EcsDom,
    entity: Entity,
    html: impl Into<elidex_html_parser::Markup<'a>>,
    scripting: crate::ScriptingContext,
) -> Result<MutationRecord, OuterHtmlError> {
    let parent = dom
        .get_parent(entity)
        .ok_or(OuterHtmlError::NoModificationAllowed)?;
    // Document parent is rejected per spec — the Document's children
    // are the doctype + root element and cannot be replaced wholesale
    // via outerHTML on an arbitrary descendant.
    if matches!(dom.node_kind(parent), Some(elidex_ecs::NodeKind::Document)) {
        return Err(OuterHtmlError::NoModificationAllowed);
    }
    // Capture exposed siblings before placement (the inserts below change
    // `entity`'s previous sibling). The exposed-sibling helpers skip internal
    // `ShadowRoot` entities so `MutationRecord.previousSibling/.nextSibling`
    // never leak a closed shadow across the §4.8 encapsulation boundary.
    let prev_sibling = dom.prev_exposed_sibling(entity);
    let next_sibling = dom.next_exposed_sibling(entity);
    // DOM "remove" step-12 `isParentConnected` for `entity`'s
    // disconnectedCallback gate, captured before the replace (parent's own
    // connectedness is unchanged by it).
    let parent_was_connected = dom.is_connected(parent);
    let context = outer_context(dom, parent);
    let added = parse_in_context(dom, parent, context, html, scripting)
        .ok_or(OuterHtmlError::NoModificationAllowed)?;
    // The parsed roots come back detached; insert them in order before
    // `entity`, then unhook `entity`.
    for &node in &added {
        let _ = dom.insert_before(parent, node, entity);
    }
    let _ = dom.remove_child(parent, entity);
    Ok(MutationRecord {
        added_nodes: added,
        removed_nodes: vec![entity],
        previous_sibling: prev_sibling,
        next_sibling,
        parent_was_connected,
        ..replacement_record(parent)
    })
}

mod adjacent;
pub use adjacent::{apply_insert_adjacent_html, resolve_adjacent_site, AdjacentSite};

#[cfg(test)]
mod tests_context;

#[cfg(test)]
mod tests_creation_event;

#[cfg(test)]
#[allow(unused_must_use)] // Test setup calls dom.append_child() etc. without checking return values
mod tests {
    use super::*;
    use elidex_ecs::Attributes;

    fn bound(document: Entity) -> crate::ScriptingContext {
        crate::ScriptingContext::Bound {
            document,
            flags: elidex_plugin::SandboxingFlagSet::unsandboxed(),
        }
    }

    fn elem(dom: &mut EcsDom, tag: &str) -> Entity {
        dom.create_element_ownerless_fixture(tag, Attributes::default())
    }

    #[test]
    fn inner_html_only_records_actual_additions_or_removals() {
        let mut dom = EcsDom::new();
        let entity = elem(&mut dom, "div");
        for (html, count) in [("", 0), ("</span>", 0), ("x", 1), ("", 1), ("", 0)] {
            let record = apply_set_inner_html(
                &mut dom,
                entity,
                html,
                SetInnerHtmlOptions::new(crate::ScriptingContext::Inert),
            );
            assert_eq!(usize::from(record.is_some()), count, "{html:?}");
        }
    }

    #[test]
    fn direct_adjacent_replay_uses_parent_context_and_original_units() {
        let mut dom = EcsDom::new();
        let parent = elem(&mut dom, "div");
        let anchor = elem(&mut dom, "script");
        assert!(dom.append_child(parent, anchor));
        for (unit, reference) in [(0xd800, "&#xD800;"), (0xdc00, "&#xDC00;")] {
            let source = format!("@�{reference}<!--@{reference}-->");
            let input = elidex_plugin::DomString::from_units(
                source
                    .encode_utf16()
                    .map(|u| if u == 64 { unit } else { u })
                    .collect(),
            );
            let record = apply_insert_adjacent_html(
                &mut dom,
                anchor,
                "afterend",
                &input,
                crate::ScriptingContext::Inert,
            )
            .unwrap()
            .unwrap();
            assert_eq!(record.target, parent);
            assert_eq!(record.added_nodes.len(), 2);
            assert_eq!(dom.children(parent)[1..3], record.added_nodes);
            let text = dom
                .world()
                .get::<&elidex_ecs::TextContent>(record.added_nodes[0])
                .unwrap();
            assert_eq!(text.0.units().collect::<Vec<_>>(), [unit, 0xfffd, 0xfffd]);
            let comment = dom
                .world()
                .get::<&elidex_ecs::CommentData>(record.added_nodes[1])
                .unwrap();
            assert!(comment
                .0
                .units()
                .eq(std::iter::once(unit).chain(reference.encode_utf16())));
        }
    }

    #[test]
    fn wide_inner_html_distinguishes_retained_child_from_stale_assignment() {
        let mut dom = EcsDom::new();
        let target = elem(&mut dom, "section");
        let mut original = Vec::new();
        for _ in 0..elidex_ecs::MAX_ANCESTOR_DEPTH {
            let child = dom.create_comment_ownerless_fixture("");
            assert!(dom.append_child(target, child));
            original.push(child);
        }
        let tail = elem(&mut dom, "b");
        assert!(dom.append_child(target, tail));
        original.push(tail);
        let root = dom
            .attach_shadow(target, elidex_ecs::ShadowRootMode::Open)
            .unwrap();
        let slot = elem(&mut dom, "slot");
        assert!(dom.append_child(root, slot));
        dom.prepare_slot_projections();
        let record = apply_set_inner_html(
            &mut dom,
            target,
            "",
            SetInnerHtmlOptions::new(crate::ScriptingContext::Inert),
        )
        .unwrap();
        let physical = dom.children(target);
        let shared = dom.checked_composed_children(slot);
        dom.retire_root_projection_fixture(root);
        assert_eq!(shared, dom.checked_composed_children(slot));
        assert_eq!(shared, (physical.clone(), Ok(())));
        // The removal record covers the entire original list, including the tail.
        assert!(physical.is_empty());
        assert_eq!(record.removed_nodes, original);
    }

    #[test]
    fn set_inner_html_parses_and_replaces() {
        let mut dom = EcsDom::new();
        let root = dom.create_document_root();
        let e = elem(&mut dom, "div");
        let _ = dom.append_child(root, e);
        let old_child = dom.create_text_ownerless_fixture("old");
        let _ = dom.append_child(e, old_child);

        let record = apply_set_inner_html(
            &mut dom,
            e,
            "<p>new</p>",
            SetInnerHtmlOptions::new(bound(root)),
        )
        .unwrap();
        assert_eq!(record.removed_nodes.len(), 1, "should remove old child");
        assert_eq!(record.added_nodes.len(), 1, "should add <p>");
    }

    // -------------------------------------------------------------
    // D-15 PR-B: declarative shadow root + outerHTML coverage
    // -------------------------------------------------------------

    #[test]
    fn set_inner_html_default_opts_leaves_template_shadowroot_as_plain_element() {
        let mut dom = EcsDom::new();
        let root = dom.create_document_root();
        let host = elem(&mut dom, "div");
        let _ = dom.append_child(root, host);
        // Nested (`<div><template …>`), so hostIsRoot is false and the flag
        // is what is under test.
        let _ = apply_set_inner_html(
            &mut dom,
            host,
            r#"<div><template shadowrootmode="open"><p>x</p></template></div>"#,
            SetInnerHtmlOptions::new(bound(root)),
        );
        // Default opts → no shadow attached, template remains as a
        // child element of the inner <div>.
        assert!(dom.get_shadow_root(host).is_none());
        let kids = dom.children(host);
        assert_eq!(kids.len(), 1);
        assert!(
            dom.get_shadow_root(kids[0]).is_none(),
            "no shadow on the <div> when the flag is off"
        );
        let inner = dom.children(kids[0]);
        assert_eq!(inner.len(), 1);
        let tag = dom
            .world()
            .get::<&elidex_ecs::TagType>(inner[0])
            .expect("template entity should exist")
            .0
            .clone();
        assert_eq!(tag, "template");
    }

    #[test]
    fn set_html_unsafe_pre_existing_shadow_excluded_from_removed() {
        // PR337 Codex R2 (P2) guard, kept after the top-level template became plain:
        // a top-level declarative-shadow template is a plain template
        // (hostIsRoot), so `setHTMLUnsafe` never touches the context's
        // existing shadow root. `EcsDom::children` excludes `ShadowRoot`
        // entities, so the removal loop never detaches the shadow root and it
        // never appears in `removed_nodes`; only the pre-existing light
        // children are removed, and the added node is the plain template.
        let mut dom = EcsDom::new();
        let root = dom.create_document_root();
        let host = elem(&mut dom, "div");
        let _ = dom.append_child(root, host);
        let sr = dom
            .attach_shadow(host, elidex_ecs::ShadowRootMode::Open)
            .expect("pre-attach shadow");
        // Pre-existing light children so the removal loop runs over a non-empty set.
        let old1 = elem(&mut dom, "span");
        let old2 = elem(&mut dom, "b");
        let _ = dom.append_child(host, old1);
        let _ = dom.append_child(host, old2);

        let record = apply_set_inner_html(
            &mut dom,
            host,
            r#"<template shadowrootmode="open"><p>x</p></template>"#,
            SetInnerHtmlOptions {
                allow_declarative_shadow: true,
                scripting: bound(root),
                whole_document: false,
            },
        )
        .expect("record");

        // The existing shadow root is unchanged and empty of the new content.
        assert_eq!(dom.get_shadow_root(host), Some(sr));
        assert!(
            dom.children(sr).is_empty(),
            "the top-level template did not route content into the shadow"
        );
        // The shadow root is NOT reported as removed (children() excludes it);
        // exactly the pre-existing light children were removed.
        assert!(
            !record.removed_nodes.contains(&sr),
            "shadow root must not appear in removed_nodes"
        );
        assert_eq!(
            record.removed_nodes,
            vec![old1, old2],
            "only the pre-existing light children are removed"
        );
        // The added node is the plain template (a light child of the host).
        assert_eq!(record.added_nodes.len(), 1);
        let template = record.added_nodes[0];
        assert!(dom.has_tag(template, "template"));
        assert_eq!(dom.children(host), vec![template]);
    }

    #[test]
    fn set_inner_html_allow_declarative_shadow_top_level_is_plain_template() {
        // The template start tag (§13.2.6.4.4): declarativeShadowHostElement
        // is the current node, and hostIsRoot (the fragment root also has a
        // redirection-map entry) makes a *top-level* `<template
        // shadowrootmode>` a regular template. The context host gets no
        // shadow root; the template is a light child whose content holds <p>.
        let mut dom = EcsDom::new();
        let root = dom.create_document_root();
        let host = elem(&mut dom, "div");
        let _ = dom.append_child(root, host);
        let _ = apply_set_inner_html(
            &mut dom,
            host,
            r#"<template shadowrootmode="open"><p>shadow content</p></template>"#,
            SetInnerHtmlOptions {
                allow_declarative_shadow: true,
                scripting: bound(root),
                whole_document: false,
            },
        );
        assert!(
            dom.get_shadow_root(host).is_none(),
            "a top-level declarative template never attaches to the context host"
        );
        let kids = dom.children(host);
        assert_eq!(kids.len(), 1);
        assert!(dom.has_tag(kids[0], "template"));
        let content = dom
            .template_contents_fragment(kids[0])
            .expect("a plain template has a content fragment");
        assert!(
            dom.children(content).iter().any(|c| dom.has_tag(*c, "p")),
            "template content should hold the parsed <p>"
        );
    }

    #[test]
    fn set_inner_html_allow_declarative_shadow_attaches_open_shadow_root() {
        // A *nested* `<template shadowrootmode>` via setHTMLUnsafe has the
        // `<div>` as its declarativeShadowHostElement (hostIsRoot is false),
        // so the `<div>` gets the open shadow root and the template is consumed.
        let mut dom = EcsDom::new();
        let root = dom.create_document_root();
        let host = elem(&mut dom, "div");
        let _ = dom.append_child(root, host);
        let _ = apply_set_inner_html(
            &mut dom,
            host,
            r#"<div><template shadowrootmode="open"><p>shadow content</p></template></div>"#,
            SetInnerHtmlOptions {
                allow_declarative_shadow: true,
                scripting: bound(root),
                whole_document: false,
            },
        );
        assert!(dom.get_shadow_root(host).is_none());
        let inner_div = dom.children(host)[0];
        let sr = dom
            .get_shadow_root(inner_div)
            .expect("declarative shadow should attach to the inner <div>");
        let sr_component = dom.world().get::<&elidex_ecs::ShadowRoot>(sr).unwrap();
        assert_eq!(sr_component.mode, elidex_ecs::ShadowRootMode::Open);
        // The <template> element itself is consumed; the <div>'s light tree has
        // no surviving template child.
        for kid in dom.children(inner_div) {
            if let Ok(tag) = dom.world().get::<&elidex_ecs::TagType>(kid) {
                assert_ne!(tag.0, "template", "template should be consumed");
            }
        }
        // The shadow tree contains the parsed contents (a <p>).
        let shadow_kids = dom.children(sr);
        assert!(
            shadow_kids.iter().any(|c| dom
                .world()
                .get::<&elidex_ecs::TagType>(*c)
                .is_ok_and(|t| t.0 == "p")),
            "shadow root should hold the parsed <p>"
        );
    }

    #[test]
    fn set_inner_html_allow_declarative_shadow_attaches_closed_shadow_root() {
        // Nested — mode "closed" on the inner <div>.
        let mut dom = EcsDom::new();
        let root = dom.create_document_root();
        let host = elem(&mut dom, "div");
        let _ = dom.append_child(root, host);
        let _ = apply_set_inner_html(
            &mut dom,
            host,
            r#"<div><template shadowrootmode="closed"></template></div>"#,
            SetInnerHtmlOptions {
                allow_declarative_shadow: true,
                scripting: bound(root),
                whole_document: false,
            },
        );
        let inner_div = dom.children(host)[0];
        let sr = dom
            .get_shadow_root(inner_div)
            .expect("should attach to the inner <div>");
        let mode = dom.world().get::<&elidex_ecs::ShadowRoot>(sr).unwrap().mode;
        assert_eq!(mode, elidex_ecs::ShadowRootMode::Closed);
    }

    #[test]
    fn set_inner_html_invalid_shadowrootmode_leaves_template_as_element() {
        let mut dom = EcsDom::new();
        let root = dom.create_document_root();
        let host = elem(&mut dom, "div");
        let _ = dom.append_child(root, host);
        let _ = apply_set_inner_html(
            &mut dom,
            host,
            r#"<div><template shadowrootmode="weird"></template></div>"#,
            SetInnerHtmlOptions {
                allow_declarative_shadow: true,
                scripting: bound(root),
                whole_document: false,
            },
        );
        // Invalid mode → silently no shadow + template remains (nested, so
        // the invalid mode is what is tested, not hostIsRoot).
        assert!(dom.get_shadow_root(host).is_none());
        let kids = dom.children(host);
        assert_eq!(kids.len(), 1);
        assert!(dom.get_shadow_root(kids[0]).is_none());
        let inner = dom.children(kids[0]);
        assert_eq!(inner.len(), 1);
        let tag = dom.world().get::<&elidex_ecs::TagType>(inner[0]).unwrap();
        assert_eq!(tag.0, "template");
    }

    #[test]
    fn set_inner_html_declarative_shadow_already_attached_falls_back_silently() {
        // Top-level: hostIsRoot makes the template plain regardless of the
        // context's existing shadow root.
        let mut dom = EcsDom::new();
        let root = dom.create_document_root();
        let host = elem(&mut dom, "div");
        let _ = dom.append_child(root, host);
        // Pre-attach a shadow root: were an attach attempted it would be rejected.
        let existing = dom
            .attach_shadow(host, elidex_ecs::ShadowRootMode::Open)
            .expect("first attach");
        let _ = apply_set_inner_html(
            &mut dom,
            host,
            r#"<template shadowrootmode="open"><p>x</p></template>"#,
            SetInnerHtmlOptions {
                allow_declarative_shadow: true,
                scripting: bound(root),
                whole_document: false,
            },
        );
        // No attach is attempted (hostIsRoot): the existing shadow root is
        // unchanged and the template is a plain light child of the host.
        assert_eq!(
            dom.get_shadow_root(host),
            Some(existing),
            "pre-existing shadow root must be preserved"
        );
        let kids = dom.children(host);
        assert_eq!(kids.len(), 1, "the template is the host's only light child");
        assert!(dom.has_tag(kids[0], "template"));
        let content = dom
            .template_contents_fragment(kids[0])
            .expect("template content fragment");
        let content_kids = dom.children(content);
        assert_eq!(content_kids.len(), 1);
        assert!(dom.has_tag(content_kids[0], "p"));
    }

    #[test]
    fn set_inner_html_declarative_shadow_second_template_on_same_host_is_plain() {
        // The "Keep" branch's shadow-host condition (declarativeShadowHostElement
        // is already a shadow host): the first nested template attaches to the
        // `<div>`, the second finds the `<div>` already a shadow host and is
        // inserted as a plain light child.
        let mut dom = EcsDom::new();
        let root = dom.create_document_root();
        let host = elem(&mut dom, "div");
        let _ = dom.append_child(root, host);
        let _ = apply_set_inner_html(
            &mut dom,
            host,
            r#"<div><template shadowrootmode="open"><i>a</i></template><template shadowrootmode="open"><i>b</i></template></div>"#,
            SetInnerHtmlOptions {
                allow_declarative_shadow: true,
                scripting: bound(root),
                whole_document: false,
            },
        );
        let inner_div = dom.children(host)[0];
        let sr = dom
            .get_shadow_root(inner_div)
            .expect("first template attaches to the <div>");
        let shadow_kids = dom.children(sr);
        assert_eq!(shadow_kids.len(), 1);
        let text = dom.children(shadow_kids[0])[0];
        assert!(dom
            .world()
            .get::<&elidex_ecs::TextContent>(text)
            .is_ok_and(|t| t.0 == "a"));
        let light = dom.children(inner_div);
        assert_eq!(light.len(), 1, "the second template is a light child");
        assert!(dom.has_tag(light[0], "template"));
    }

    #[test]
    fn set_inner_html_case_insensitive_shadowrootmode() {
        // Nested — `shadowrootmode` is an ASCII-case-insensitive enumerated
        // attribute (HTML §2.3.3).
        let mut dom = EcsDom::new();
        let root = dom.create_document_root();
        let host = elem(&mut dom, "div");
        let _ = dom.append_child(root, host);
        let _ = apply_set_inner_html(
            &mut dom,
            host,
            r#"<div><template shadowrootmode="OPEN"></template></div>"#,
            SetInnerHtmlOptions {
                allow_declarative_shadow: true,
                scripting: bound(root),
                whole_document: false,
            },
        );
        let inner_div = dom.children(host)[0];
        let sr = dom
            .get_shadow_root(inner_div)
            .expect("case-insensitive 'OPEN' should attach to the inner <div>");
        let mode = dom.world().get::<&elidex_ecs::ShadowRoot>(sr).unwrap().mode;
        assert_eq!(mode, elidex_ecs::ShadowRootMode::Open);
    }

    #[test]
    fn set_inner_html_on_shadow_root_parses_in_host_context_and_fills_shadow() {
        // HTML fragment parsing algorithm ("Let context be target if target is an
        // Element; otherwise target's host"): the fragment-parse context is the
        // shadow root's *host*, and the parsed nodes replace the SHADOW ROOT's
        // children (not the host's light tree). Passing the shadow-root entity
        // resolves the context to its host via `EcsDom::shadow_host`.
        let mut dom = EcsDom::new();
        let root = dom.create_document_root();
        let host = elem(&mut dom, "div");
        let _ = dom.append_child(root, host);
        let sr = dom
            .attach_shadow(host, elidex_ecs::ShadowRootMode::Open)
            .expect("attach shadow");
        let _ = apply_set_inner_html(
            &mut dom,
            sr,
            "<p>in shadow</p>",
            SetInnerHtmlOptions::new(bound(root)),
        );
        assert!(
            dom.children(sr).iter().any(|c| dom
                .world()
                .get::<&elidex_ecs::TagType>(*c)
                .is_ok_and(|t| t.0 == "p")),
            "the parsed <p> lands in the shadow root"
        );
        assert!(
            dom.children(host).is_empty(),
            "the host's light tree is unchanged (content went into the shadow root)"
        );
    }

    #[test]
    fn set_inner_html_fires_insert_at_caller_placement() {
        // §11.3 slice 2b: the fragment parser builds in isolation (events
        // suppressed) and returns detached nodes — so the real
        // `MutationEvent::Insert` fires when `apply_set_inner_html` places them
        // (caller-driven), not during the parse. Confirms the suppress-then-
        // re-fire contract end-to-end at the caller layer.
        use elidex_ecs::{MutationDispatcher, MutationEvent, TagType};
        use std::sync::{Arc, Mutex};

        struct InsertProbe(Arc<Mutex<Vec<String>>>);
        impl MutationDispatcher for InsertProbe {
            fn dispatch(&mut self, event: &MutationEvent<'_>, dom: &mut EcsDom) {
                if let MutationEvent::Insert { node, .. } = *event {
                    let tag = dom
                        .world()
                        .get::<&TagType>(node)
                        .map(|t| t.0.clone())
                        .unwrap_or_default();
                    self.0.lock().unwrap().push(tag);
                }
            }
        }

        let mut dom = EcsDom::new();
        let root = dom.create_document_root();
        let host = elem(&mut dom, "div");
        let _ = dom.append_child(root, host);
        let log = Arc::new(Mutex::new(Vec::new()));
        let _ = dom.set_mutation_dispatcher(Box::new(InsertProbe(Arc::clone(&log))));
        let _ = apply_set_inner_html(
            &mut dom,
            host,
            "<span>a</span><b>c</b>",
            SetInnerHtmlOptions::new(bound(root)),
        );
        let tags = log.lock().unwrap();
        assert!(
            tags.iter().any(|t| t == "span") && tags.iter().any(|t| t == "b"),
            "placement of the detached fragment roots fires Insert events, got {tags:?}"
        );
    }

    #[test]
    fn apply_set_outer_html_replaces_element_in_parent() {
        let mut dom = EcsDom::new();
        let root = dom.create_document_root();
        let parent = elem(&mut dom, "div");
        let _ = dom.append_child(root, parent);
        let target = elem(&mut dom, "span");
        let _ = dom.append_child(parent, target);

        let record = apply_set_outer_html(&mut dom, target, "<p>new</p>", bound(root))
            .expect("outer html should apply");
        assert_eq!(record.removed_nodes, vec![target]);
        assert_eq!(record.added_nodes.len(), 1);
        assert_ne!(
            dom.get_parent(target),
            Some(parent),
            "target should be unhooked from parent"
        );
        // The new <p> is now a child of parent.
        let kids = dom.children(parent);
        assert_eq!(kids.len(), 1);
        let tag = dom.world().get::<&elidex_ecs::TagType>(kids[0]).unwrap();
        assert_eq!(tag.0, "p");
    }

    #[test]
    fn apply_set_outer_html_no_parent_returns_error() {
        let mut dom = EcsDom::new();
        let orphan = elem(&mut dom, "div");
        let err = apply_set_outer_html(&mut dom, orphan, "<p></p>", crate::ScriptingContext::Inert)
            .unwrap_err();
        assert_eq!(err, OuterHtmlError::NoModificationAllowed);
    }

    #[test]
    fn apply_set_outer_html_document_fragment_parent_uses_body_context() {
        let mut dom = EcsDom::new();
        let document = dom.create_document_node();
        let owner = dom.node_document_for_new_nodes(document);
        let frag = dom.create_document_fragment_with_owner(owner);
        let context = outer_context(&mut dom, frag);
        assert!(dom.has_tag(context, "body"));
        assert_eq!(dom.owner_document(context), Some(document));
        let _ = dom.destroy_entity(context);
        let html = dom.create_element_with_owner("html", Attributes::default(), owner);
        assert_eq!(outer_context(&mut dom, html), html);
        let target = elem(&mut dom, "span");
        let _ = dom.append_child(frag, target);

        let record = apply_set_outer_html(
            &mut dom,
            target,
            "<p>new</p>",
            crate::ScriptingContext::Inert,
        )
        .expect("outerHTML on a DocumentFragment child should apply");
        assert_eq!(record.removed_nodes, vec![target]);
        assert_eq!(record.added_nodes.len(), 1, "one parsed root expected");
        // Verify the parsed root is a `<p>` element — confirming the
        // fragment-parse context didn't drop or restructure the input.
        let kids = dom.children(frag);
        assert_eq!(kids.len(), 1);
        let tag = dom.world().get::<&elidex_ecs::TagType>(kids[0]).unwrap();
        assert_eq!(tag.0, "p");
    }

    #[test]
    fn apply_set_outer_html_document_parent_returns_error() {
        let mut dom = EcsDom::new();
        let doc = dom.create_document_root();
        let html_elem = elem(&mut dom, "html");
        let _ = dom.append_child(doc, html_elem);
        let err = apply_set_outer_html(
            &mut dom,
            html_elem,
            "<html></html>",
            crate::ScriptingContext::Bound {
                document: doc,
                flags: elidex_plugin::SandboxingFlagSet::unsandboxed(),
            },
        )
        .unwrap_err();
        assert_eq!(err, OuterHtmlError::NoModificationAllowed);
    }

    // -------------------------------------------------------------
    // PR201 Copilot R2: MutationRecord sibling fields must not leak
    // internal ShadowRoot entities (encapsulation lock).
    // -------------------------------------------------------------

    #[test]
    fn apply_set_outer_html_captures_next_sibling_before_parsing() {
        // PR201 Copilot R10 regression lock: `apply_set_outer_html`
        // captures `prev_sibling` / `next_sibling` BEFORE placing the
        // parsed roots. Since §11.3 slice 2b the fragment parser returns
        // detached nodes (it no longer appends to `parent`), so the old
        // "post-parse next-sibling sees the appended output" hazard is
        // gone — but the inserts still change `entity`'s previous sibling,
        // so the capture order still matters. Lock that `MutationRecord`
        // reflects the pre-mutation tree state per the §8.5.6 `outerHTML`
        // replacement algorithm.
        let mut dom = EcsDom::new();
        let root = dom.create_document_root();
        let parent = elem(&mut dom, "div");
        let _ = dom.append_child(root, parent);
        let first = elem(&mut dom, "span");
        let _ = dom.append_child(parent, first);
        // `target` is the LAST child of `parent` — the bug case.
        let target = elem(&mut dom, "p");
        let _ = dom.append_child(parent, target);

        let record = apply_set_outer_html(&mut dom, target, "<b>new</b>", bound(root))
            .expect("outer html should apply");
        assert_eq!(
            record.next_sibling, None,
            "MutationRecord.next_sibling for the last-child case must \
             stay None — must not surface the parser's temporary append"
        );
        assert_eq!(
            record.previous_sibling,
            Some(first),
            "previous_sibling reflects pre-mutation tree"
        );
    }

    #[test]
    fn apply_set_outer_html_does_not_leak_shadow_root_as_previous_sibling() {
        // Scenario: parent is a shadow host; the shadow root entity
        // becomes the FIRST child of the host (attach_shadow appends
        // it before light tree children). Then a light child is
        // appended. When that light child is replaced via outerHTML,
        // its raw `prev_sibling` would be the ShadowRoot entity —
        // surfacing as `MutationRecord.previousSibling` would leak the
        // closed shadow to JS. The fix walks past ShadowRoot entities
        // via `prev_exposed_sibling`.
        let mut dom = EcsDom::new();
        let root = dom.create_document_root();
        let host = elem(&mut dom, "div");
        let _ = dom.append_child(root, host);
        let shadow_root = dom
            .attach_shadow(host, elidex_ecs::ShadowRootMode::Closed)
            .expect("attach closed shadow");
        let target = elem(&mut dom, "span");
        let _ = dom.append_child(host, target);
        // Sanity: raw prev_sibling for `target` IS the shadow root —
        // confirms the helper would leak without the fix.
        assert_eq!(
            dom.get_prev_sibling(target),
            Some(shadow_root),
            "shadow root sits between host and target in the raw sibling chain"
        );
        let record = apply_set_outer_html(&mut dom, target, "<p>new</p>", bound(root))
            .expect("outer html should apply");
        assert_ne!(
            record.previous_sibling,
            Some(shadow_root),
            "MutationRecord.previous_sibling must not leak shadow root"
        );
        assert_eq!(
            record.previous_sibling, None,
            "no exposed prev sibling for target (shadow root skipped)"
        );
    }
}
