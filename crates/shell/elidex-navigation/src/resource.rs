//! Extract sub-resource sources from the DOM tree.
//!
//! Walks the DOM in document order to collect `<style>`, `<link rel="stylesheet">`,
//! `<script>`, and `<img>` elements, producing lists of resources to fetch or inline.

use elidex_ecs::{Attributes, EcsDom, Entity, TagType};

/// A stylesheet source found in the document.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StyleSource {
    /// Inline `<style>` element text content.
    Inline(String),
    /// External `<link rel="stylesheet" href="...">` reference. Carries
    /// the `<link>` entity so the loader can attach the loaded sheet as a
    /// component on it (CSSOM §6.3 associated CSS style sheet).
    External {
        /// The `href` attribute value (relative or absolute URL).
        href: String,
        /// The entity of the `<link>` element.
        entity: Entity,
    },
}

/// A script source found in the document.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ScriptSource {
    /// Inline `<script>` element with text content.
    Inline {
        /// The script source code.
        source: elidex_plugin::DomString,
        /// The entity of the `<script>` element.
        entity: Entity,
    },
    /// External `<script src="...">` element.
    External {
        /// The `src` attribute value (relative or absolute URL).
        src: String,
        /// The entity of the `<script>` element.
        entity: Entity,
    },
}

/// Extract all stylesheet sources from the DOM in document order.
///
/// Collects `<style>` elements (inline CSS) and `<link rel="stylesheet" href="...">`
/// elements (external CSS references).
pub fn extract_style_sources(dom: &EcsDom, document: Entity) -> Vec<StyleSource> {
    let mut sources = Vec::new();
    collect_styles(dom, document, &mut sources);
    sources
}

fn collect_styles(dom: &EcsDom, entity: Entity, sources: &mut Vec<StyleSource>) {
    if let Ok(tag) = dom.world().get::<&TagType>(entity) {
        match tag.0.as_str() {
            "style" => {
                let text = dom.child_text_content(entity).to_scalar().into_owned();
                if !text.is_empty() {
                    sources.push(StyleSource::Inline(text));
                }
                return; // Don't recurse into <style> children.
            }
            "link" => {
                if let Ok(attrs) = dom.world().get::<&Attributes>(entity) {
                    let is_stylesheet = attrs.get("rel").is_some_and(|r| {
                        r.ascii_whitespace_tokens().any(|token| {
                            token
                                .as_scalar()
                                .is_some_and(|s| s.eq_ignore_ascii_case("stylesheet"))
                        })
                    });
                    if is_stylesheet {
                        if let Some(href) = attrs.get("href") {
                            if !href.is_empty() {
                                sources.push(StyleSource::External {
                                    href: href.to_scalar().into_owned(),
                                    entity,
                                });
                            }
                        }
                    }
                }
                return; // <link> is void element, no children.
            }
            _ => {}
        }
    }

    for child in dom.children_iter(entity) {
        collect_styles(dom, child, sources);
    }
}

/// Extract all script sources from the DOM in document order.
///
/// Collects inline `<script>` elements and `<script src="...">` elements.
pub fn extract_script_sources(dom: &EcsDom, document: Entity) -> Vec<ScriptSource> {
    let mut sources = Vec::new();
    collect_scripts(dom, document, &mut sources);
    sources
}

/// The mimesniff *JavaScript MIME type* essence strings (MIME Sniffing §4.6
/// MIME type groups, `#javascript-mime-type` — the 16-entry list,
/// webref-verified).
const JAVASCRIPT_MIME_ESSENCES: [&str; 16] = [
    "application/ecmascript",
    "application/javascript",
    "application/x-ecmascript",
    "application/x-javascript",
    "text/ecmascript",
    "text/javascript",
    "text/javascript1.0",
    "text/javascript1.1",
    "text/javascript1.2",
    "text/javascript1.3",
    "text/javascript1.4",
    "text/javascript1.5",
    "text/jscript",
    "text/livescript",
    "text/x-ecmascript",
    "text/x-javascript",
];

/// HTML §4.12.1 (prepare the script element) type classification for the
/// classic-inline seam: the type string, stripped of leading/trailing ASCII
/// whitespace, is a classic script when it is **empty** or a *JavaScript
/// MIME type essence match* (mimesniff `#javascript-mime-type-essence-match`
/// — an ASCII case-insensitive match against one of the 16 essence
/// strings).  An essence match is on the WHOLE string: a value carrying
/// parameters (`text/javascript;charset=utf-8`) is NOT a match and the
/// script is skipped, per the dfn.
fn is_classic_script_type(type_val: &str) -> bool {
    let t = type_val.trim_matches(|c: char| c.is_ascii_whitespace());
    t.is_empty()
        || JAVASCRIPT_MIME_ESSENCES
            .iter()
            .any(|essence| t.eq_ignore_ascii_case(essence))
}

fn collect_scripts(dom: &EcsDom, entity: Entity, sources: &mut Vec<ScriptSource>) {
    if let Ok(tag) = dom.world().get::<&TagType>(entity) {
        if tag.0 == "script" {
            let attrs_ref = dom.world().get::<&Attributes>(entity).ok();

            // Skip scripts whose `type` is not a classic-JavaScript type
            // (HTML §4.12.1; an absent attribute is classic).
            if let Some(type_val) = attrs_ref.as_ref().and_then(|a| a.get("type")) {
                if !type_val.as_scalar().is_some_and(is_classic_script_type) {
                    return;
                }
            }

            let has_src = attrs_ref
                .and_then(|attrs| attrs.get("src").map(|src| src.to_scalar().into_owned()));

            if let Some(src) = has_src {
                if !src.is_empty() {
                    sources.push(ScriptSource::External { src, entity });
                }
            } else {
                // Collect inline text content.
                let source = dom.child_text_content(entity);
                if !source.is_empty() {
                    sources.push(ScriptSource::Inline { source, entity });
                }
            }
            return; // Don't recurse into <script> children.
        }
    }

    for child in dom.children_iter(entity) {
        collect_scripts(dom, child, sources);
    }
}

/// An image source found in the document.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImageSource {
    /// The `src` attribute value (relative or absolute URL).
    pub src: String,
    /// The entity of the `<img>` element in the DOM.
    pub entity: Entity,
}

/// Extract all image sources from the DOM in document order.
///
/// Collects `<img src="...">` elements, skipping those without a `src`
/// attribute or with an empty `src`.
pub fn extract_image_sources(dom: &EcsDom, document: Entity) -> Vec<ImageSource> {
    let mut sources = Vec::new();
    collect_images(dom, document, &mut sources);
    sources
}

fn collect_images(dom: &EcsDom, entity: Entity, sources: &mut Vec<ImageSource>) {
    if let Ok(tag) = dom.world().get::<&TagType>(entity) {
        if tag.0 == "img" {
            if let Ok(attrs) = dom.world().get::<&Attributes>(entity) {
                if let Some(src) = attrs.get("src") {
                    if !src.is_empty() {
                        sources.push(ImageSource {
                            src: src.to_scalar().into_owned(),
                            entity,
                        });
                    }
                }
            }
            return; // <img> is void element, no children.
        }
    }

    for child in dom.children_iter(entity) {
        collect_images(dom, child, sources);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_dom_with_style(css: &str) -> (EcsDom, Entity) {
        let mut dom = EcsDom::new();
        let doc = dom.create_document_root();
        let head = dom.create_element_ownerless_fixture("head", Attributes::default());
        let _ = dom.append_child(doc, head);
        let style = dom.create_element_ownerless_fixture("style", Attributes::default());
        let text = dom.create_text_ownerless_fixture(css);
        let _ = dom.append_child(style, text);
        let _ = dom.append_child(head, style);
        (dom, doc)
    }

    fn make_dom_with_link(href: &str) -> (EcsDom, Entity) {
        let mut dom = EcsDom::new();
        let doc = dom.create_document_root();
        let head = dom.create_element_ownerless_fixture("head", Attributes::default());
        let _ = dom.append_child(doc, head);
        let mut attrs = Attributes::default();
        attrs.set("rel", "stylesheet");
        attrs.set("href", href);
        let link = dom.create_element_ownerless_fixture("link", attrs);
        let _ = dom.append_child(head, link);
        (dom, doc)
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
            extract_style_sources(&dom, doc),
            [StyleSource::Inline("😀�".into())]
        );
    }

    #[test]
    fn extract_inline_style() {
        let (dom, doc) = make_dom_with_style("body { color: red; }");
        let sources = extract_style_sources(&dom, doc);
        assert_eq!(
            sources,
            vec![StyleSource::Inline("body { color: red; }".into())]
        );
    }

    #[test]
    fn extract_external_stylesheet() {
        let (dom, doc) = make_dom_with_link("style.css");
        let sources = extract_style_sources(&dom, doc);
        assert_eq!(sources.len(), 1);
        assert!(matches!(&sources[0], StyleSource::External { href, .. } if href == "style.css"));
    }

    #[test]
    fn extract_mixed_styles() {
        let mut dom = EcsDom::new();
        let doc = dom.create_document_root();
        let head = dom.create_element_ownerless_fixture("head", Attributes::default());
        let _ = dom.append_child(doc, head);

        // <link rel="stylesheet" href="a.css">
        let mut attrs = Attributes::default();
        attrs.set("rel", "stylesheet");
        attrs.set("href", "a.css");
        let link = dom.create_element_ownerless_fixture("link", attrs);
        let _ = dom.append_child(head, link);

        // <style>p { margin: 0; }</style>
        let style = dom.create_element_ownerless_fixture("style", Attributes::default());
        let text = dom.create_text_ownerless_fixture("p { margin: 0; }");
        let _ = dom.append_child(style, text);
        let _ = dom.append_child(head, style);

        let sources = extract_style_sources(&dom, doc);
        assert_eq!(sources.len(), 2);
        assert!(
            matches!(&sources[0], StyleSource::External { href, entity } if href == "a.css" && *entity == link)
        );
        assert_eq!(sources[1], StyleSource::Inline("p { margin: 0; }".into()));
    }

    #[test]
    fn empty_style_ignored() {
        let mut dom = EcsDom::new();
        let doc = dom.create_document_root();
        let style = dom.create_element_ownerless_fixture("style", Attributes::default());
        let _ = dom.append_child(doc, style);
        let sources = extract_style_sources(&dom, doc);
        assert!(sources.is_empty());
    }

    #[test]
    fn link_without_href_ignored() {
        let mut dom = EcsDom::new();
        let doc = dom.create_document_root();
        let mut attrs = Attributes::default();
        attrs.set("rel", "stylesheet");
        let link = dom.create_element_ownerless_fixture("link", attrs);
        let _ = dom.append_child(doc, link);
        let sources = extract_style_sources(&dom, doc);
        assert!(sources.is_empty());
    }

    #[test]
    fn link_non_stylesheet_ignored() {
        let mut dom = EcsDom::new();
        let doc = dom.create_document_root();
        let mut attrs = Attributes::default();
        attrs.set("rel", "icon");
        attrs.set("href", "favicon.ico");
        let link = dom.create_element_ownerless_fixture("link", attrs);
        let _ = dom.append_child(doc, link);
        let sources = extract_style_sources(&dom, doc);
        assert!(sources.is_empty());
    }

    #[test]
    fn extract_inline_script() {
        let mut dom = EcsDom::new();
        let doc = dom.create_document_root();
        let script = dom.create_element_ownerless_fixture("script", Attributes::default());
        let text = dom.create_text_ownerless_fixture("alert(1)");
        let _ = dom.append_child(script, text);
        let _ = dom.append_child(doc, script);

        let sources = extract_script_sources(&dom, doc);
        assert_eq!(sources.len(), 1);
        match &sources[0] {
            ScriptSource::Inline { source, .. } => assert_eq!(*source, "alert(1)"),
            ScriptSource::External { .. } => panic!("expected inline"),
        }
    }

    #[test]
    fn extract_external_script() {
        let mut dom = EcsDom::new();
        let doc = dom.create_document_root();
        let mut attrs = Attributes::default();
        attrs.set("src", "app.js");
        let script = dom.create_element_ownerless_fixture("script", attrs);
        let _ = dom.append_child(doc, script);

        let sources = extract_script_sources(&dom, doc);
        assert_eq!(sources.len(), 1);
        match &sources[0] {
            ScriptSource::External { src, .. } => assert_eq!(src, "app.js"),
            ScriptSource::Inline { .. } => panic!("expected external"),
        }
    }

    #[test]
    fn scripts_document_order() {
        let mut dom = EcsDom::new();
        let doc = dom.create_document_root();
        let body = dom.create_element_ownerless_fixture("body", Attributes::default());
        let _ = dom.append_child(doc, body);

        // Inline script first.
        let s1 = dom.create_element_ownerless_fixture("script", Attributes::default());
        let t1 = dom.create_text_ownerless_fixture("var a = 1;");
        let _ = dom.append_child(s1, t1);
        let _ = dom.append_child(body, s1);

        // External script second.
        let mut attrs = Attributes::default();
        attrs.set("src", "b.js");
        let s2 = dom.create_element_ownerless_fixture("script", attrs);
        let _ = dom.append_child(body, s2);

        let sources = extract_script_sources(&dom, doc);
        assert_eq!(sources.len(), 2);
        assert!(
            matches!(&sources[0], ScriptSource::Inline { source, .. } if *source == "var a = 1;")
        );
        assert!(matches!(&sources[1], ScriptSource::External { src, .. } if src == "b.js"));
    }

    #[test]
    fn empty_script_ignored() {
        let mut dom = EcsDom::new();
        let doc = dom.create_document_root();
        let script = dom.create_element_ownerless_fixture("script", Attributes::default());
        let _ = dom.append_child(doc, script);
        let sources = extract_script_sources(&dom, doc);
        assert!(sources.is_empty());
    }

    #[test]
    fn script_type_module_skipped() {
        let mut dom = EcsDom::new();
        let doc = dom.create_document_root();
        let mut attrs = Attributes::default();
        attrs.set("type", "module");
        let script = dom.create_element_ownerless_fixture("script", attrs);
        let text = dom.create_text_ownerless_fixture("import x from 'y';");
        let _ = dom.append_child(script, text);
        let _ = dom.append_child(doc, script);
        let sources = extract_script_sources(&dom, doc);
        assert!(sources.is_empty());
    }

    #[test]
    fn script_type_text_javascript_allowed() {
        let mut dom = EcsDom::new();
        let doc = dom.create_document_root();
        let mut attrs = Attributes::default();
        attrs.set("type", "text/javascript");
        let script = dom.create_element_ownerless_fixture("script", attrs);
        let text = dom.create_text_ownerless_fixture("var x = 1;");
        let _ = dom.append_child(script, text);
        let _ = dom.append_child(doc, script);
        let sources = extract_script_sources(&dom, doc);
        assert_eq!(sources.len(), 1);
    }

    #[test]
    fn script_type_application_javascript_allowed() {
        let mut dom = EcsDom::new();
        let doc = dom.create_document_root();
        let mut attrs = Attributes::default();
        attrs.set("type", "application/javascript");
        let script = dom.create_element_ownerless_fixture("script", attrs);
        let text = dom.create_text_ownerless_fixture("var x = 1;");
        let _ = dom.append_child(script, text);
        let _ = dom.append_child(doc, script);
        let sources = extract_script_sources(&dom, doc);
        assert_eq!(sources.len(), 1);
    }

    #[test]
    fn script_type_javascript_essence_aliases_allowed() {
        // HTML §4.12.1 step: a *JavaScript MIME type essence match*
        // (mimesniff §4.6 `#javascript-mime-type`, 16 essences) — the full
        // alias family executes, not just the two common types.
        for alias in [
            "application/x-javascript",
            "text/ecmascript",
            "text/jscript",
            "text/livescript",
            "text/javascript1.5",
            "TEXT/JAVASCRIPT", // essence match is ASCII case-insensitive
        ] {
            let mut dom = EcsDom::new();
            let doc = dom.create_document_root();
            let mut attrs = Attributes::default();
            attrs.set("type", alias);
            let script = dom.create_element_ownerless_fixture("script", attrs);
            let text = dom.create_text_ownerless_fixture("var x = 1;");
            let _ = dom.append_child(script, text);
            let _ = dom.append_child(doc, script);
            let sources = extract_script_sources(&dom, doc);
            assert_eq!(sources.len(), 1, "alias {alias:?} must execute");
        }
    }

    #[test]
    fn script_type_non_js_stays_skipped() {
        // A genuinely non-JS type is skipped; so is a JS type carrying
        // parameters (an ESSENCE match is on the whole string per the
        // mimesniff dfn — `text/javascript;charset=utf-8` is not a match).
        for skipped in ["text/template", "text/javascript;charset=utf-8"] {
            let mut dom = EcsDom::new();
            let doc = dom.create_document_root();
            let mut attrs = Attributes::default();
            attrs.set("type", skipped);
            let script = dom.create_element_ownerless_fixture("script", attrs);
            let text = dom.create_text_ownerless_fixture("var x = 1;");
            let _ = dom.append_child(script, text);
            let _ = dom.append_child(doc, script);
            let sources = extract_script_sources(&dom, doc);
            assert!(sources.is_empty(), "type {skipped:?} must be skipped");
        }
    }

    #[test]
    fn script_no_type_allowed() {
        // No type attribute at all should be treated as JavaScript.
        let mut dom = EcsDom::new();
        let doc = dom.create_document_root();
        let script = dom.create_element_ownerless_fixture("script", Attributes::default());
        let text = dom.create_text_ownerless_fixture("var x = 1;");
        let _ = dom.append_child(script, text);
        let _ = dom.append_child(doc, script);
        let sources = extract_script_sources(&dom, doc);
        assert_eq!(sources.len(), 1);
    }

    #[test]
    fn script_type_json_skipped() {
        let mut dom = EcsDom::new();
        let doc = dom.create_document_root();
        let mut attrs = Attributes::default();
        attrs.set("type", "application/json");
        let script = dom.create_element_ownerless_fixture("script", attrs);
        let text = dom.create_text_ownerless_fixture(r#"{"key": "value"}"#);
        let _ = dom.append_child(script, text);
        let _ = dom.append_child(doc, script);
        let sources = extract_script_sources(&dom, doc);
        assert!(sources.is_empty());
    }

    #[test]
    fn link_rel_multi_token_stylesheet() {
        // rel="alternate stylesheet" should still be detected.
        let mut dom = EcsDom::new();
        let doc = dom.create_document_root();
        let mut attrs = Attributes::default();
        attrs.set("rel", "alternate stylesheet");
        attrs.set("href", "alt.css");
        let link = dom.create_element_ownerless_fixture("link", attrs);
        let _ = dom.append_child(doc, link);
        let sources = extract_style_sources(&dom, doc);
        assert_eq!(sources.len(), 1);
        assert!(
            matches!(&sources[0], StyleSource::External { href, entity } if href == "alt.css" && *entity == link)
        );
    }

    // --- Image source extraction tests ---

    #[test]
    fn extract_img_src() {
        let mut dom = EcsDom::new();
        let doc = dom.create_document_root();
        let mut attrs = Attributes::default();
        attrs.set("src", "photo.png");
        let img = dom.create_element_ownerless_fixture("img", attrs);
        let _ = dom.append_child(doc, img);

        let sources = extract_image_sources(&dom, doc);
        assert_eq!(sources.len(), 1);
        assert_eq!(sources[0].src, "photo.png");
        assert_eq!(sources[0].entity, img);
    }

    #[test]
    fn img_without_src_skipped() {
        let mut dom = EcsDom::new();
        let doc = dom.create_document_root();
        let img = dom.create_element_ownerless_fixture("img", Attributes::default());
        let _ = dom.append_child(doc, img);

        let sources = extract_image_sources(&dom, doc);
        assert!(sources.is_empty());
    }

    #[test]
    fn img_empty_src_skipped() {
        let mut dom = EcsDom::new();
        let doc = dom.create_document_root();
        let mut attrs = Attributes::default();
        attrs.set("src", "");
        let img = dom.create_element_ownerless_fixture("img", attrs);
        let _ = dom.append_child(doc, img);

        let sources = extract_image_sources(&dom, doc);
        assert!(sources.is_empty());
    }

    #[test]
    fn multiple_images_document_order() {
        let mut dom = EcsDom::new();
        let doc = dom.create_document_root();
        let body = dom.create_element_ownerless_fixture("body", Attributes::default());
        let _ = dom.append_child(doc, body);

        let mut a1 = Attributes::default();
        a1.set("src", "a.png");
        let img1 = dom.create_element_ownerless_fixture("img", a1);
        let _ = dom.append_child(body, img1);

        let mut a2 = Attributes::default();
        a2.set("src", "b.jpg");
        let img2 = dom.create_element_ownerless_fixture("img", a2);
        let _ = dom.append_child(body, img2);

        let sources = extract_image_sources(&dom, doc);
        assert_eq!(sources.len(), 2);
        assert_eq!(sources[0].src, "a.png");
        assert_eq!(sources[1].src, "b.jpg");
    }

    #[test]
    fn nested_img_in_div() {
        let mut dom = EcsDom::new();
        let doc = dom.create_document_root();
        let div = dom.create_element_ownerless_fixture("div", Attributes::default());
        let _ = dom.append_child(doc, div);
        let mut attrs = Attributes::default();
        attrs.set("src", "nested.png");
        let img = dom.create_element_ownerless_fixture("img", attrs);
        let _ = dom.append_child(div, img);

        let sources = extract_image_sources(&dom, doc);
        assert_eq!(sources.len(), 1);
        assert_eq!(sources[0].src, "nested.png");
    }

    #[test]
    fn non_img_elements_skipped() {
        let mut dom = EcsDom::new();
        let doc = dom.create_document_root();
        let div = dom.create_element_ownerless_fixture("div", Attributes::default());
        let _ = dom.append_child(doc, div);
        let span = dom.create_element_ownerless_fixture("span", Attributes::default());
        let _ = dom.append_child(doc, span);

        let sources = extract_image_sources(&dom, doc);
        assert!(sources.is_empty());
    }
}
