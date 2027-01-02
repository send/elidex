//! DOM→cascade stylesheet re-collection (S5-6 §4.2) — the DOM-as-truth
//! replacement for the shell's stylesheet shadow-sync: assembles the
//! cascade-input stylesheets every frame from the live DOM's `<style>` /
//! loaded `<link rel="stylesheet">` owners, re-parsing only changed owners
//! via the per-owner [`CollectedStylesheet`] version-stamp component.
//!
//! Split from [`cssom_sheet`](crate::cssom_sheet) at touch-time (the
//! CLAUDE.md 1000-line discipline — the re-collection is a distinct
//! cohesion unit from the CSSOM API surface): `cssom_sheet` keeps the
//! session sheet cache, the rule handlers, and the `document.styleSheets`
//! walker. This module caches document order and asks elidex-style to
//! reuse or parse each owner, sharing source identity with shadow scopes.

use std::sync::Arc;

use elidex_css::Stylesheet;
use elidex_ecs::{EcsDom, Entity};

use crate::cssom_sheet::{can_own_sheet, owns_sheet};
pub use elidex_style::sheets::CollectedStylesheet;

/// On a document: its elements that can own a sheet, in tree order, as of a version of the
/// tree. Which of them has one is asked at each collection, because the load of a `<link>`
/// moves no version. Derived data, written like [`CollectedStylesheet`].
struct SheetElements {
    /// [`EcsDom::inclusive_descendants_version`] of the document.
    version: u64,
    elements: Arc<[Entity]>,
}

#[cfg(test)]
thread_local! {
    /// Nodes that [`sheet_elements`] visited on this thread.
    static VISITS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

fn sheet_elements(document: Entity, dom: &mut EcsDom) -> Arc<[Entity]> {
    let version = dom.inclusive_descendants_version(document);
    if let Ok(last) = dom.world().get::<&SheetElements>(document) {
        if last.version == version {
            return Arc::clone(&last.elements);
        }
    }
    let mut elements = Vec::new();
    dom.traverse_descendants(document, |entity| {
        #[cfg(test)]
        VISITS.set(VISITS.get() + 1);
        if can_own_sheet(entity, dom) {
            elements.push(entity);
        }
        true
    });
    let elements: Arc<[Entity]> = elements.into();
    let _ = dom.world_mut().insert_one(
        document,
        SheetElements {
            version,
            elements: Arc::clone(&elements),
        },
    );
    elements
}

/// Assemble the document's cascade-input stylesheets from the DOM —
/// the DOM-as-truth replacement for the shell's stylesheet shadow-sync
/// (S5-6 §4.2): a document-order, connectedness-filtered tree walk from
/// `document` enumerating every stylesheet owner (`<style>` + loaded
/// `<link rel="stylesheet">` — the same owner set this engine walks for
/// `document.styleSheets`), re-parsing via the caller-supplied `parse_fn`
/// only owners whose version, source identity, final href or registry
/// differs from the [`CollectedStylesheet`] stamp.
///
/// `parse_fn` is a **dependency-injected** parser (S5-6 §4.2 F3): the shell
/// passes its compat/registry parser so vendor-prefix normalisation +
/// `transition-*`/`animation-*` handler dispatch survive a script CSSOM
/// re-parse, while this crate stays engine/compat-agnostic (no
/// `elidex-dom-compat` dependency). It returns an `Arc<Stylesheet>` so a
/// cache miss shares the parsed sheet between the cascade-input `Vec` and the
/// per-owner stamp with a single allocation.
///
/// Designed to be called every frame and at every style read of a new element: the no-change
/// path is O(#owners) stamp checks (including href text) plus `Arc` bumps, and the walk only
/// after the tree has changed. The returned sheets
/// are `Arc`-shared with the per-owner stamps, so assembly is pointer
/// copies and the S5-6b caller can take a fresh `Vec` on every `re_render`
/// without deep-cloning a stylesheet. Removal needs no dedicated signal —
/// a script-removed owner is detached, not despawned
/// (`EcsDom::remove_child` only detaches; the sole `despawn_subtree`
/// caller is document teardown), so it simply stops being reachable from
/// `document` and drops out of the walk while remaining a live entity.
#[must_use]
pub fn collect_document_stylesheets(
    document: Entity,
    dom: &mut EcsDom,
    registry: Option<&Arc<elidex_plugin::CssPropertyRegistry>>,
    parse_fn: impl Fn(&str) -> Arc<Stylesheet>,
) -> Vec<elidex_style::sheets::OwnerSheet> {
    let elements = sheet_elements(document, dom);
    let mut sheets = Vec::with_capacity(elements.len());
    for &owner in &*elements {
        if !owns_sheet(owner, dom) {
            continue;
        }
        sheets.push(elidex_style::sheets::collect_document_owner(
            owner, dom, registry, &parse_fn,
        ));
    }
    sheets
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use elidex_css::{parse_stylesheet, Origin, Stylesheet};
    use elidex_ecs::{Attributes, EcsDom, Entity, LinkStylesheet};
    use elidex_script_session::SessionCore;

    use super::CollectedStylesheet;
    use crate::cssom_sheet::{flush_sheet_mutation, sync_and_get_state};
    use elidex_style::sheets::sheet_version;

    // Only tests inspecting raw parses can discard the owner conditions.
    fn parsed_sheets(
        document: Entity,
        dom: &mut EcsDom,
        parse_fn: impl Fn(&str) -> Arc<Stylesheet>,
    ) -> Vec<Arc<Stylesheet>> {
        super::collect_document_stylesheets(document, dom, None, parse_fn)
            .into_iter()
            .map(|sheet| sheet.parsed)
            .collect()
    }

    /// The injected parser the tests use: the bare `elidex_css` author parser
    /// wrapped in the `Arc` `parsed_sheets` returns. Production
    /// injects the shell's compat/registry parser instead (S5-6 §4.2 F3); the
    /// re-collection logic under test is parser-agnostic.
    fn parse_author(css: &str) -> Arc<Stylesheet> {
        Arc::new(parse_stylesheet(css, Origin::Author))
    }

    fn dom_with_root() -> (EcsDom, Entity) {
        let mut dom = EcsDom::new();
        let root = dom.create_document_root();
        (dom, root)
    }

    /// Append a connected `<style>` with the given CSS text.
    fn append_style(dom: &mut EcsDom, parent: Entity, css: &str) -> Entity {
        let style = dom.create_element_ownerless_fixture("style", Attributes::default());
        let text = dom.create_text_ownerless_fixture(css);
        assert!(dom.append_child(style, text));
        assert!(dom.append_child(parent, style));
        style
    }

    /// Append a connected `<link rel="stylesheet">` whose sheet has
    /// "loaded" (a `LinkStylesheet` component, as the loader attaches it).
    fn append_loaded_link(dom: &mut EcsDom, parent: Entity, css: &str) -> Entity {
        let link = dom.create_element_ownerless_fixture("link", Attributes::default());
        assert!(dom.append_child(parent, link));
        let _ = dom.world_mut().insert_one(
            link,
            LinkStylesheet {
                origin_clean: true,
                source: css.into(),
                href: "https://example.test/sheet.css".to_string(),
                version: 1,
            },
        );
        link
    }

    #[test]
    fn owner_media_changes_without_reparsing_the_rules() {
        use elidex_css::media::{MediaEnvironment, Medium};
        use elidex_plugin::Size;

        for append in [append_style, append_loaded_link] {
            let (mut dom, document) = dom_with_root();
            let html = dom.create_element_ownerless_fixture("html", Attributes::default());
            assert!(dom.append_child(document, html));
            let owner = append(&mut dom, html, "p { background-color: red }");
            let initial =
                super::collect_document_stylesheets(document, &mut dom, None, parse_author);
            assert_eq!(initial.len(), 1);
            for (attr, expected) in [
                (Some("   "), [true; 3]),
                (Some("ALL"), [true; 3]),
                (Some("not unknown"), [true; 3]),
                (Some("ScReEn"), [true, false, true]),
                (Some("screen and, screen"), [true, false, true]),
                (Some("screen and, print"), [false, true, false]),
                (Some("unknown"), [false; 3]),
                (Some("not (unknown)"), [false; 3]),
                (Some("screen and"), [false; 3]),
                (Some("print"), [false, true, false]),
                (Some("screen"), [true, false, true]),
                (Some("screen and (min-width:600px)"), [true, false, false]),
                (Some("???"), [false; 3]),
                (Some("???, print, (max-width: 400px)"), [false, true, true]),
                (Some(""), [true; 3]),
                (Some("not all"), [false; 3]),
                (None, [true; 3]),
            ] {
                if let Some(value) = attr {
                    dom.set_attribute(owner, "media", value);
                } else {
                    dom.remove_attribute(owner, "media");
                }
                let sheets = super::collect_document_stylesheets(document, &mut dom, None, |_| {
                    panic!("reparsed for {attr:?}")
                });
                assert_eq!(sheets.len(), 1);
                assert!(Arc::ptr_eq(&sheets[0].parsed, &initial[0].parsed));
                let matches = [
                    (800., Medium::Screen),
                    (800., Medium::Print),
                    (400., Medium::Screen),
                ]
                .map(|(width, medium)| {
                    let env = MediaEnvironment::for_viewport(Size::new(width, 600.), medium);
                    sheets[0].applies(&env)
                });
                assert_eq!(matches, expected, "{attr:?}");
            }
        }
    }

    #[test]
    fn owner_and_nested_media_must_both_match() {
        use elidex_css::media::{MediaEnvironment, Medium};
        use elidex_plugin::{ComputedStyle, CssColor, EdgeSizes, PageGeometry, Size};

        let size = Size::new(800., 600.);
        let screen = MediaEnvironment::for_viewport(size, Medium::Screen);
        let device = PageGeometry {
            sheet: size,
            margins: EdgeSizes::uniform(10.),
        };
        for append in [append_style, append_loaded_link] {
            for inner in ["screen", "print"] {
                let (mut dom, document) = dom_with_root();
                let html = dom.create_element_ownerless_fixture("html", Attributes::default());
                assert!(dom.append_child(document, html));
                let css = format!("@media {inner} {{ html {{ background-color: red }} }}");
                let owner = append(&mut dom, html, &css);
                let red = |dom: &EcsDom| {
                    dom.world()
                        .get::<&ComputedStyle>(html)
                        .unwrap()
                        .background_color
                        == CssColor::RED
                };
                for outer in [Some("screen"), Some("print"), None] {
                    if let Some(attr) = outer {
                        dom.set_attribute(owner, "media", attr);
                    } else {
                        dom.remove_attribute(owner, "media");
                    }
                    let sheets =
                        super::collect_document_stylesheets(document, &mut dom, None, parse_author);
                    let refs = elidex_style::sheets::applicable(&sheets, &screen);
                    elidex_style::resolve_styles(&mut dom, &refs, size);
                    assert_eq!(red(&dom), inner == "screen" && outer != Some("print"));
                    let _ = elidex_style::page::prepare_owner_print_style(
                        &mut dom,
                        &sheets,
                        &[],
                        &|_, _| Vec::new(),
                        device,
                        1.,
                    );
                    assert_eq!(red(&dom), inner == "print" && outer != Some("screen"));
                }
            }
        }
    }

    #[test]
    fn adopted_style_uses_its_new_documents_viewport() {
        use elidex_css::media::{MediaEnvironment, Medium};
        use elidex_plugin::{ComputedStyle, CssColor, Size};

        // Only the active document gets a full walk. Run with each side active.
        for active_first in [true, false] {
            let (mut dom, active) = dom_with_root();
            let other = dom.create_document_node();
            let [a, b] = if active_first {
                [active, other]
            } else {
                [other, active]
            };
            let [first, second] = [a, b].map(|doc| {
                let html = dom.create_element_ownerless_fixture("html", Attributes::default());
                assert!(dom.append_child(doc, html));
                html
            });
            let owner = append_style(&mut dom, first, "html { background-color: red }");
            dom.set_attribute(owner, "media", "(min-width: 600px)");
            let check = |dom: &mut EcsDom, parent: Option<Entity>, width| {
                for (doc, html) in [(a, first), (b, second)] {
                    let sheets = super::collect_document_stylesheets(doc, dom, None, parse_author);
                    let present = parent == Some(html);
                    assert_eq!(sheets.len(), usize::from(present));
                    let size = Size::new(width, 600.);
                    let media = MediaEnvironment::for_viewport(size, Medium::Screen);
                    let refs = elidex_style::sheets::applicable(&sheets, &media);
                    let applied = present && width >= 600.;
                    assert_eq!(refs.len(), usize::from(applied));
                    if doc == active {
                        elidex_style::resolve_styles(dom, &refs, size);
                        let style = dom.world().get::<&ComputedStyle>(html).unwrap();
                        assert_eq!(style.background_color == CssColor::RED, applied);
                    }
                }
            };
            check(&mut dom, Some(first), 800.);
            for (doc, html) in [(b, second), (a, first)] {
                assert!(dom.adopt(owner, doc));
                check(&mut dom, None, 800.);
                assert!(dom.append_child(html, owner));
                check(&mut dom, Some(html), 400.);
                check(&mut dom, Some(html), 800.);
            }
        }
    }

    #[test]
    fn style_owner_moves_between_shadow_roots_and_into_document() {
        use elidex_ecs::ShadowRootMode;
        use elidex_plugin::{ComputedStyle, CssColor, Size};

        let (mut dom, document) = dom_with_root();
        let mut append = |parent, name: &str| {
            let node = dom.create_element_ownerless_fixture(name, Attributes::default());
            assert!(dom.append_child(parent, node));
            node
        };
        let html = append(document, "html");
        let hosts = [append(html, "div"), append(html, "div")];
        let light = append(html, "p");
        let [a, b] = hosts.map(|host| dom.attach_shadow(host, ShadowRootMode::Open).unwrap());
        let [first, second] = [a, b].map(|root| {
            let node = dom.create_element_ownerless_fixture("p", Attributes::default());
            assert!(dom.append_child(root, node));
            node
        });
        let owner = append_style(&mut dom, a, "p { background-color: red }");
        dom.set_attribute(owner, "media", "(min-width: 600px)");
        for (parent, target) in [(a, first), (b, second), (html, light), (a, first)] {
            if dom.get_parent(owner) != Some(parent) {
                assert!(dom.append_child(parent, owner));
            }
            let sheets =
                super::collect_document_stylesheets(document, &mut dom, None, parse_author);
            assert_eq!(sheets.len(), usize::from(parent == html));
            for width in [600., 599., 800.] {
                use elidex_css::media::{MediaEnvironment, Medium};
                let size = Size::new(width, 600.);
                let media = MediaEnvironment::for_viewport(size, Medium::Screen);
                let refs = elidex_style::sheets::applicable(&sheets, &media);
                elidex_style::resolve_styles(&mut dom, &refs, size);
                for node in [first, second, light] {
                    let style = dom.world().get::<&ComputedStyle>(node).unwrap();
                    assert_eq!(
                        style.background_color == CssColor::RED,
                        node == target && width >= 600.,
                        "owner under {parent:?}, subject {node:?}, width {width}"
                    );
                }
            }
        }
    }

    #[test]
    fn a_loaded_sheet_requires_the_exact_html_link_name() {
        let (mut dom, root) = dom_with_root();
        let uppercase = dom.create_element_ownerless_fixture("LINK", Attributes::default());
        assert!(dom.append_child(root, uppercase));
        dom.world_mut()
            .insert_one(
                uppercase,
                LinkStylesheet {
                    origin_clean: true,
                    source: "ignored{}".into(),
                    href: String::new(),
                    version: 1,
                },
            )
            .unwrap();
        append_loaded_link(&mut dom, root, "included{}");
        let sheets = parsed_sheets(root, &mut dom, parse_author);
        assert_eq!(sheets.len(), 1);
        assert_eq!(sheets[0].rules()[0].selector_text, "included");
    }

    /// Read again and again, a tree is walked once for each of its versions. The list follows
    /// an owner that is added, moved or removed, and a link whose sheet arrives.
    #[test]
    fn the_tree_is_walked_once_for_a_version() {
        let (mut dom, root) = dom_with_root();
        let html = dom.create_element_ownerless_fixture("html", Attributes::default());
        assert!(dom.append_child(root, html));
        for _ in 0..500 {
            let node = dom.create_element_ownerless_fixture("p", Attributes::default());
            assert!(dom.append_child(html, node));
        }
        let first = append_style(&mut dom, html, "a{}");
        let link = dom.create_element_ownerless_fixture("link", Attributes::default());
        assert!(dom.append_child(html, link));
        let read = |dom: &mut EcsDom, visits: usize| {
            super::VISITS.set(0);
            let mut names = Vec::new();
            for _ in 0..100 {
                names = parsed_sheets(root, dom, parse_author)
                    .iter()
                    .map(|sheet| sheet.rules()[0].selector_text.clone())
                    .collect();
            }
            assert_eq!(super::VISITS.get(), visits);
            names
        };
        // `html`, the paragraphs, `style` with its text, and the link.
        assert_eq!(read(&mut dom, 504), ["a"]);
        dom.set_attribute(link, "media", "print");
        assert_eq!(read(&mut dom, 504), ["a"]);
        let sheet = LinkStylesheet {
            origin_clean: true,
            source: "b{}".into(),
            href: String::new(),
            version: 1,
        };
        dom.world_mut().insert_one(link, sheet).unwrap();
        assert_eq!(read(&mut dom, 0), ["a", "b"]);
        let sheets = super::collect_document_stylesheets(root, &mut dom, None, parse_author);
        let screen = elidex_css::media::MediaEnvironment::default();
        assert_eq!(elidex_style::sheets::applicable(&sheets, &screen).len(), 1);
        assert!(dom.append_child(html, first));
        assert_eq!(read(&mut dom, 504), ["b", "a"]);
        append_style(&mut dom, html, "c{}");
        assert_eq!(read(&mut dom, 506), ["b", "a", "c"]);
        assert!(dom.remove_child(html, first));
        assert_eq!(read(&mut dom, 504), ["b", "c"]);
    }

    /// The walk keeps its own stack.
    #[test]
    fn a_deep_tree_is_walked() {
        let (mut dom, root) = dom_with_root();
        let mut top = dom.create_element_ownerless_fixture("p", Attributes::default());
        append_style(&mut dom, top, "a{}");
        for _ in 0..9_000 {
            let node = dom.create_element_ownerless_fixture("p", Attributes::default());
            assert!(dom.append_child(node, top));
            top = node;
        }
        assert!(dom.append_child(root, top));
        assert_eq!(parsed_sheets(root, &mut dom, parse_author).len(), 1);
    }

    fn set_selector(
        owner: Entity,
        id: u64,
        text: &str,
        session: &mut SessionCore,
        dom: &mut EcsDom,
    ) {
        use elidex_plugin::JsValue;
        use elidex_script_session::DomApiHandler;
        #[allow(clippy::cast_precision_loss)]
        let args = [JsValue::Number(id as f64), JsValue::String(text.into())];
        crate::cssom_sheet::SetRuleSelectorText
            .invoke(owner, &args, session, dom)
            .unwrap();
    }

    #[test]
    fn selector_set_same_version_link_replacement() {
        let (mut dom, root) = dom_with_root();
        let owner = append_loaded_link(&mut dom, root, "p{}");
        let mut session = SessionCore::new();
        let old = sync_and_get_state(owner, &mut session, &mut dom)
            .parsed
            .rules()[0]
            .rule_id;
        let first = parsed_sheets(root, &mut dom, parse_author);
        dom.world_mut()
            .get::<&mut LinkStylesheet>(owner)
            .unwrap()
            .source = "a{}".into();
        let next = parsed_sheets(root, &mut dom, parse_author);
        assert!(!Arc::ptr_eq(&first[0], &next[0]));
        set_selector(owner, old, ".stale", &mut session, &mut dom);
        assert_eq!(sheet_version(owner, &dom), 1);
        let latest = &sync_and_get_state(owner, &mut session, &mut dom)
            .parsed
            .rules()[0];
        assert_ne!(latest.rule_id, old);
        assert_eq!(latest.selector_text, "a");
    }

    #[test]
    fn selector_set_recollects_only_real_changes() {
        for append in [append_style, append_loaded_link] {
            let (mut dom, root) = dom_with_root();
            let html = dom.create_element_ownerless_fixture("html", Attributes::default());
            assert!(dom.append_child(root, html));
            let owner = append(&mut dom, html, "p{color:red}");
            let targets = ["p", "span"].map(|tag| {
                let node = dom.create_element_ownerless_fixture(tag, Attributes::default());
                assert!(dom.append_child(html, node));
                node
            });
            let mut session = SessionCore::new();
            let id = sync_and_get_state(owner, &mut session, &mut dom)
                .parsed
                .rules()[0]
                .rule_id;
            let colors = |dom: &mut EcsDom, sheet: &Stylesheet| {
                elidex_style::resolve_styles(dom, &[sheet], elidex_plugin::Size::new(800., 600.));
                targets.map(|node| {
                    dom.world()
                        .get::<&elidex_plugin::ComputedStyle>(node)
                        .unwrap()
                        .color
                })
            };
            let before = parsed_sheets(root, &mut dom, parse_author);
            let [red, other] = colors(&mut dom, &before[0]);
            assert_ne!(red, other);
            let key = sheet_version(owner, &dom);
            let version = dom.inclusive_descendants_version(root);
            for input in [" p ", "a, :unknown", ""] {
                set_selector(owner, id, input, &mut session, &mut dom);
                assert_eq!(sheet_version(owner, &dom), key);
                assert_eq!(dom.inclusive_descendants_version(root), version);
            }
            let same = parsed_sheets(root, &mut dom, parse_author);
            assert!(Arc::ptr_eq(&before[0], &same[0]));
            set_selector(owner, id, "span", &mut session, &mut dom);
            assert!(sheet_version(owner, &dom) > key);
            assert!(dom.inclusive_descendants_version(root) > version);
            assert_eq!(
                sync_and_get_state(owner, &mut session, &mut dom)
                    .parsed
                    .rules()[0]
                    .rule_id,
                id
            );
            let after = parsed_sheets(root, &mut dom, parse_author);
            assert!(!Arc::ptr_eq(&before[0], &after[0]));
            assert_eq!(colors(&mut dom, &after[0]), [other, red]);
        }
    }

    #[test]
    fn shared_parse_keeps_link_locations_separate_and_reparses_only_changed_owners() {
        use std::cell::Cell;
        let (mut dom, root) = dom_with_root();
        let html = dom.create_element_ownerless_fixture("html", Attributes::default());
        assert!(dom.append_child(root, html));
        let css = "html{background-image:url(x)}";
        let parse = Arc::new(elidex_css::parse_stylesheet_with_registry(
            css,
            Origin::Author,
            elidex_style::default_css_property_registry(),
        ));
        let source: Arc<str> = css.into();
        let [a, b] = ["a", "b"].map(|dir| {
            let owner = append_loaded_link(&mut dom, html, css);
            let mut link = dom.world_mut().get::<&mut LinkStylesheet>(owner).unwrap();
            link.source = Arc::clone(&source);
            link.href = format!("https://example.test/{dir}/t.css");
            owner
        });
        let count = Cell::new(0);
        let collect = |dom: &mut EcsDom| {
            parsed_sheets(root, dom, |_| {
                count.set(count.get() + 1);
                Arc::clone(&parse)
            })
        };
        let first = collect(&mut dom);
        assert_eq!(count.get(), 2);
        assert!(parse.location.is_none());
        assert_eq!(first.len(), 2);
        for (sheet, dir) in first.iter().zip(["a", "b"]) {
            elidex_style::resolve_styles(&mut dom, &[sheet], elidex_plugin::Size::new(800., 600.));
            let style = dom
                .world()
                .get::<&elidex_plugin::ComputedStyle>(html)
                .unwrap();
            assert_eq!(
                elidex_style::get_computed("background-image", &style),
                elidex_plugin::CssValue::Url(format!("https://example.test/{dir}/x"))
            );
        }
        for _ in 0..2 {
            dom.world_mut().get::<&mut LinkStylesheet>(a).unwrap().href =
                "https://example.test/b/t.css".into();
            let changed = collect(&mut dom);
            assert_eq!(count.get(), 3);
            assert!(Arc::ptr_eq(&first[1], &changed[1]));
            assert_eq!(changed[0].location(), changed[1].location());
        }
        assert!(dom.remove_child(html, a));
        let remaining = collect(&mut dom);
        assert_eq!(remaining.len(), 1);
        assert!(Arc::ptr_eq(&remaining[0], &first[1]));
        dom.world_mut().get::<&mut LinkStylesheet>(b).unwrap().href = "bad".into();
        assert!(collect(&mut dom)[0].location.is_none());
        assert_eq!(count.get(), 4);
    }

    /// Make a re-parse observable: swap each owner's cached `parsed` for an
    /// empty sentinel `Arc` while keeping the version stamp. A cache hit
    /// returns the sentinel; a re-parse would return the real rules again.
    fn sentinel_swap_cached(dom: &mut EcsDom, owners: &[Entity]) {
        for &owner in owners {
            dom.world_mut()
                .get::<&mut CollectedStylesheet>(owner)
                .expect("stamped by a prior collect")
                .parsed = Arc::new(Stylesheet::default());
        }
    }

    /// Simulate a script CSSOM mutation on `owner`: fill the session cache,
    /// replace the parsed sheet, then flush it back to the owner source —
    /// the same sync → mutate → flush sequence the `InsertRule` handler runs.
    fn write_back(owner: Entity, css: &str, session: &mut SessionCore, dom: &mut EcsDom) {
        let state = sync_and_get_state(owner, session, dom);
        state.parsed = parse_stylesheet(css, Origin::Author);
        flush_sheet_mutation(owner, session, dom);
    }

    #[test]
    fn collect_picks_up_written_back_style() {
        let (mut dom, root) = dom_with_root();
        let style = append_style(&mut dom, root, "div { color: red }");
        let mut session = SessionCore::new();

        let sheets = parsed_sheets(root, &mut dom, parse_author);
        assert_eq!(sheets.len(), 1);
        assert_eq!(sheets[0].rules().len(), 1);

        write_back(
            style,
            "div { color: red } p { color: blue }",
            &mut session,
            &mut dom,
        );
        let sheets = parsed_sheets(root, &mut dom, parse_author);
        assert_eq!(sheets.len(), 1);
        assert_eq!(
            sheets[0].rules().len(),
            2,
            "the <style> write-back must be re-collected into cascade input"
        );
    }

    #[test]
    fn collect_picks_up_written_back_link() {
        let (mut dom, root) = dom_with_root();
        let link = append_loaded_link(&mut dom, root, "div { color: red }");
        let mut session = SessionCore::new();

        let sheets = parsed_sheets(root, &mut dom, parse_author);
        assert_eq!(sheets.len(), 1);
        assert_eq!(sheets[0].rules().len(), 1);

        write_back(
            link,
            "div { color: red } p { color: blue }",
            &mut session,
            &mut dom,
        );
        let sheets = parsed_sheets(root, &mut dom, parse_author);
        assert_eq!(sheets.len(), 1);
        assert_eq!(
            sheets[0].rules().len(),
            2,
            "the LinkStylesheet write-back must be re-collected into cascade input"
        );
    }

    /// Idle-frame pin (E11 false-positive direction): a no-change collect
    /// does zero re-parse and zero stamp-key movement, and the stamp write
    /// itself (the raw `insert_one`) moves NO tree version — the collect
    /// cannot feed the very change signal that would re-trigger it.
    #[test]
    fn idle_collect_zero_reparse_zero_stamp_movement() {
        let (mut dom, root) = dom_with_root();
        let s1 = append_style(&mut dom, root, "div { color: red }");
        let s2 = append_loaded_link(&mut dom, root, "p { color: blue }");

        let root_before = dom.inclusive_descendants_version(root);
        let first = parsed_sheets(root, &mut dom, parse_author);
        assert_eq!(first.len(), 2);
        assert_eq!(
            dom.inclusive_descendants_version(root),
            root_before,
            "the stamp write is a raw component insert and must not bump the root version"
        );

        sentinel_swap_cached(&mut dom, &[s1, s2]);
        let idle = parsed_sheets(root, &mut dom, parse_author);
        assert_eq!(idle.len(), 2);
        assert!(
            idle.iter().all(|s| s.rules().is_empty()),
            "an idle collect must hit the cache (zero re-parse), got: {idle:?}"
        );
        for owner in [s1, s2] {
            assert_eq!(
                dom.world()
                    .get::<&CollectedStylesheet>(owner)
                    .expect("stamp survives an idle collect")
                    .version,
                sheet_version(owner, &dom),
                "zero stamp-key movement on the idle path"
            );
        }
    }

    /// Only the changed owner re-parses; the untouched owner stays cached.
    #[test]
    fn collect_reparses_only_the_changed_owner() {
        let (mut dom, root) = dom_with_root();
        let changed = append_style(&mut dom, root, "div { color: red }");
        let untouched = append_style(&mut dom, root, "p { color: blue }");

        let _ = parsed_sheets(root, &mut dom, parse_author);
        // Sentinel-swap both caches so a re-parse is observable per owner.
        sentinel_swap_cached(&mut dom, &[changed, untouched]);

        // Edit the first <style>'s text through the instrumented mutation
        // path (a script `textContent` write shape): its subtree version
        // moves, the sibling's does not.
        let text = dom.create_text_ownerless_fixture("div { color: green } span { color: red }");
        assert!(dom.append_child(changed, text));

        let sheets = parsed_sheets(root, &mut dom, parse_author);
        assert_eq!(sheets.len(), 2);
        assert!(
            !sheets[0].rules().is_empty(),
            "the changed owner must re-parse"
        );
        assert!(
            sheets[1].rules().is_empty(),
            "the untouched owner must stay cached (sentinel returned, no re-parse)"
        );
    }

    /// Removal drop-out (I1): a script-removed `<style>` is a DETACH, not a
    /// despawn — the entity stays live and keeps its stamp, but the
    /// connectedness filter (the tree walk from `document`) drops it from
    /// the cascade input.
    #[test]
    fn detached_style_drops_out_of_collection() {
        let (mut dom, root) = dom_with_root();
        let removed = append_style(&mut dom, root, "div { color: red }");
        let _kept = append_style(&mut dom, root, "p { color: blue } em { color: blue }");

        assert_eq!(parsed_sheets(root, &mut dom, parse_author).len(), 2);

        assert!(dom.remove_child(root, removed));
        let sheets = parsed_sheets(root, &mut dom, parse_author);
        assert_eq!(sheets.len(), 1, "the detached owner drops out");
        // The survivor is `_kept`'s two-rule sheet, not the removed one-rule one.
        assert_eq!(sheets[0].rules().len(), 2);
        assert!(
            dom.world().get::<&CollectedStylesheet>(removed).is_ok(),
            "detach keeps the entity (and its stamp) alive — reclaimed only at teardown"
        );
    }

    /// I2 option-A pin (E11 false-negative direction): the `<link>` arm of
    /// `flush_sheet_mutation` must move the document-root
    /// `inclusive_descendants_version` (the change signal an async turn's
    /// render gating reads) WITHOUT dirtying the owner's re-collection
    /// compare key (the `LinkStylesheet` counter).
    #[test]
    fn link_flush_bumps_root_version_without_dirtying_compare() {
        let (mut dom, root) = dom_with_root();
        let link = append_loaded_link(&mut dom, root, "div { color: red }");
        let mut session = SessionCore::new();

        let _ = parsed_sheets(root, &mut dom, parse_author);
        let key_before = sheet_version(link, &dom);
        let root_before = dom.inclusive_descendants_version(root);

        write_back(
            link,
            "div { color: red } p { color: blue }",
            &mut session,
            &mut dom,
        );

        assert!(
            dom.inclusive_descendants_version(root) > root_before,
            "the link-arm write-back must move the root version delta"
        );
        assert_eq!(
            sheet_version(link, &dom),
            key_before + 1,
            "the compare key moves ONLY by the LinkStylesheet counter's own \
             increment — the added rev_version bump must not dirty it"
        );
    }
    #[test]
    fn stylesheet_and_normalize_preserve_only_current_slot_evidence() {
        use elidex_script_session::DomApiHandler;
        let (mut dom, document) = dom_with_root();
        let [(host, slot), (other, other_slot)] = [0, 1].map(|_| {
            let host = dom.create_element_ownerless_fixture("section", Attributes::default());
            assert!(dom.append_child(document, host));
            let root = dom
                .attach_shadow(host, elidex_ecs::ShadowRootMode::Open)
                .unwrap();
            let slot = dom.create_element_ownerless_fixture("slot", Attributes::default());
            assert!(dom.append_child(root, slot));
            (host, slot)
        });
        let link = append_loaded_link(&mut dom, host, "p {color:red}");
        let a = dom.create_text_ownerless_fixture("a");
        let b = dom.create_text_ownerless_fixture("b");
        let peer = dom.create_text_ownerless_fixture("peer");
        assert!(dom.append_child(host, a));
        assert!(dom.append_child(host, b));
        assert!(dom.append_child(other, peer));
        dom.prepare_slot_projections();
        let before = dom.slot_reader_work_fixture();
        let builds = dom.slot_projection_work_fixture()[0];
        write_back(link, "p {color:blue}", &mut SessionCore::new(), &mut dom);
        assert_eq!(
            dom.checked_composed_children(slot),
            (vec![link, a, b], Ok(()))
        );
        assert_eq!(
            dom.checked_composed_children(other_slot),
            (vec![peer], Ok(()))
        );
        assert_eq!(dom.slot_reader_work_fixture(), before);
        assert_eq!(dom.slot_projection_work_fixture()[0], builds);

        crate::node_methods::Normalize
            .invoke(
                host,
                &[],
                &mut elidex_script_session::SessionCore::new(),
                &mut dom,
            )
            .unwrap();
        assert_eq!(dom.slot_reader_work_fixture(), before);
        assert_eq!(dom.slot_projection_work_fixture()[0], builds);
        assert_eq!(
            dom.checked_composed_children(other_slot),
            (vec![peer], Ok(()))
        );
        assert_eq!(dom.slot_reader_work_fixture(), before);
        // A one-off shared read cannot install the changed host's projection.
        let [installs, temporary] = before;
        assert_eq!(dom.checked_composed_children(slot), (vec![link, a], Ok(())));
        assert_eq!(dom.slot_reader_work_fixture(), [installs, temporary + 1]);
        assert_eq!(dom.slot_projection_work_fixture()[0], builds + 1);

        // Repeated shared readers prepare once, as in the style pass.
        dom.prepare_slot_projections();
        for _ in 0..2 {
            assert_eq!(dom.checked_composed_children(slot), (vec![link, a], Ok(())));
            assert_eq!(
                dom.checked_composed_children(other_slot),
                (vec![peer], Ok(()))
            );
            assert_eq!(
                dom.slot_reader_work_fixture(),
                [installs + 1, temporary + 1]
            );
            assert_eq!(dom.slot_projection_work_fixture()[0], builds + 2);
        }
        dom.rev_version(host);
        assert_eq!(dom.checked_composed_children(slot), (vec![link, a], Ok(())));
    }
    #[test]
    fn inline_css_joins_units_before_projection() {
        let mut dom = EcsDom::new();
        let doc = dom.create_document_root();
        let style = dom.create_element_ownerless_fixture("style", Attributes::default());
        assert!(dom.append_child(doc, style));
        for unit in [0xd83d, 0xde00, 0xd800] {
            let text =
                dom.create_text_ownerless_fixture(elidex_plugin::DomString::from_units(vec![unit]));
            assert!(dom.append_child(style, text));
        }
        assert_eq!(
            elidex_style::sheets::with_owner_source(style, &dom, str::to_owned),
            "😀�"
        );
    }
}
