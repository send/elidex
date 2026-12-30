//! Default User-Agent (UA) stylesheet.
//!
//! Provides browser default styles per the HTML specification.
//! Parsed once and cached via `OnceLock`.

use std::sync::OnceLock;

use elidex_css::{parse_stylesheet_with_registry, Origin, Stylesheet};

/// The UA stylesheet CSS source.
///
/// Based on the HTML specification's rendering section, covering the
/// Phase 1 property set.
const UA_CSS: &str = r"
html, body, div, p, h1, h2, h3, h4, h5, h6,
ul, ol, dl, dt, dd, blockquote, pre,
form, fieldset, address, article, aside,
details, figcaption, figure, footer, header,
main, nav, section, summary, hr {
    display: block;
}

body {
    margin: 8px;
}

h1, h2, h3, h4, h5, h6 { font-weight: bold; }

h1 { font-size: 2em; margin-top: 0.67em; margin-bottom: 0.67em; }
h2 { font-size: 1.5em; margin-top: 0.83em; margin-bottom: 0.83em; }
h3 { font-size: 1.17em; margin-top: 1em; margin-bottom: 1em; }
h4 { font-size: 1em; margin-top: 1.33em; margin-bottom: 1.33em; }
h5 { font-size: 0.83em; margin-top: 1.67em; margin-bottom: 1.67em; }
h6 { font-size: 0.67em; margin-top: 2.33em; margin-bottom: 2.33em; }

p { margin-top: 1em; margin-bottom: 1em; }

ul, ol {
    margin-top: 1em;
    margin-bottom: 1em;
    padding-left: 40px;
}

ol { list-style-type: decimal; }

dl { margin-top: 1em; margin-bottom: 1em; }
dd { margin-left: 40px; }

pre { white-space: pre; }

/* <tt> is HTML §16.2-obsolete but stays in the CORE sheet (not the compat legacy
   sheet): its monospace rendering is harmless, shared with the conforming
   code/kbd/samp, and must reach shadow trees — where the compat legacy sheet is
   NOT applied (walk.rs builds the shadow list as [ua, shadow_sheet]). Moving it to
   the compat sheet regressed compat shadow <tt> rendering (Codex #408). */
pre, code, kbd, samp, tt { font-family: monospace; }

blockquote {
    margin-top: 1em;
    margin-bottom: 1em;
    margin-left: 40px;
    margin-right: 40px;
}

pre { margin-top: 1em; margin-bottom: 1em; }

hr {
    color: gray;
    border-top-style: solid;
    border-top-width: 1px;
    margin-top: 0.5em;
    margin-bottom: 0.5em;
    margin-left: auto;
    margin-right: auto;
}

a:link {
    color: #0000ee;
    text-decoration-line: underline;
}

a:visited {
    color: #551a8b;
    text-decoration-line: underline;
}

bdi { direction: ltr; }
bdo[dir='ltr'] { direction: ltr; }
bdo[dir='rtl'] { direction: rtl; }

slot { display: contents; }

/* Phrasing-content rendering (WHATWG HTML §15.3.4) — standard, conforming
   elements, part of the modern UA baseline (applied in every engine mode).
   Only obsolete-element rendering (<strike>/<big>/<center>, HTML §16.2) is
   gated to compat mode and lives in elidex-dom-compat's legacy_ua_stylesheet.
   Per §15.3.4: b/strong use `bolder` (relative, not absolute 700); small/sub/sup
   use `smaller` (relative); s/del are conforming (only `strike` is obsolete). */
b, strong { font-weight: bolder; }
i, em, cite, var, dfn, address { font-style: italic; }
u, ins { text-decoration-line: underline; }
s, del { text-decoration-line: line-through; }
small { font-size: smaller; }
sub { font-size: smaller; vertical-align: sub; }
sup { font-size: smaller; vertical-align: super; }
mark { background-color: yellow; color: black; }

/* Form-control default rendering (WHATWG HTML §15.3.10; the fieldset/legend
   rules below are §15.3.12). */
input, textarea, select, button { display: inline-block; text-indent: initial; }
input, button, textarea { letter-spacing: initial; word-spacing: initial; }
input:not([type=checkbox]):not([type=radio]), textarea {
    border-top-width: 1px; border-right-width: 1px;
    border-bottom-width: 1px; border-left-width: 1px;
    border-top-style: solid; border-right-style: solid;
    border-bottom-style: solid; border-left-style: solid;
    border-top-color: #767676; border-right-color: #767676;
    border-bottom-color: #767676; border-left-color: #767676;
    padding-top: 1px; padding-right: 2px;
    padding-bottom: 1px; padding-left: 2px;
    font-size: 13px;
    background-color: #ffffff;
}
button, input[type=submit], input[type=button], input[type=reset] {
    border-top-width: 1px; border-right-width: 1px;
    border-bottom-width: 1px; border-left-width: 1px;
    border-top-style: solid; border-right-style: solid;
    border-bottom-style: solid; border-left-style: solid;
    border-top-color: #767676; border-right-color: #767676;
    border-bottom-color: #767676; border-left-color: #767676;
    padding-top: 1px; padding-right: 6px;
    padding-bottom: 1px; padding-left: 6px;
    font-size: 13px;
    background-color: #efefef;
    text-align: center;
}
input:disabled, textarea:disabled, button:disabled, select:disabled {
    opacity: 0.5;
}
input[type=checkbox], input[type=radio] {
    border-top-width: 1px; border-right-width: 1px;
    border-bottom-width: 1px; border-left-width: 1px;
    border-top-style: solid; border-right-style: solid;
    border-bottom-style: solid; border-left-style: solid;
    border-top-color: #767676; border-right-color: #767676;
    border-bottom-color: #767676; border-left-color: #767676;
}
select {
    border-top-width: 1px; border-right-width: 1px;
    border-bottom-width: 1px; border-left-width: 1px;
    border-top-style: solid; border-right-style: solid;
    border-bottom-style: solid; border-left-style: solid;
    border-top-color: #767676; border-right-color: #767676;
    border-bottom-color: #767676; border-left-color: #767676;
    padding-top: 1px; padding-right: 2px;
    padding-bottom: 1px; padding-left: 2px;
    font-size: 13px;
    background-color: #ffffff;
}
fieldset {
    display: block;
    border-top-width: 2px; border-right-width: 2px;
    border-bottom-width: 2px; border-left-width: 2px;
    border-top-style: solid; border-right-style: solid;
    border-bottom-style: solid; border-left-style: solid;
    border-top-color: #c0c0c0; border-right-color: #c0c0c0;
    border-bottom-color: #c0c0c0; border-left-color: #c0c0c0;
    padding-top: 6px; padding-right: 10px;
    padding-bottom: 6px; padding-left: 10px;
}
legend {
    display: block;
    padding-top: 0; padding-right: 2px;
    padding-bottom: 0; padding-left: 2px;
}
";

/// Document marker for the UA scripting media condition. The embedding
/// pipeline supplies the setting before the first style resolution.
pub struct ScriptingDisabled;

/// HTML §15.3.7 Lists.
const LISTS: &str = "li { display: list-item; text-align: match-parent; }";

/// HTML §15.3.1. The default namespace applies to every subject, including
/// the implicit universal selector of `[hidden]`. CV-core owns the
/// content-visibility property for until-found (2026-10-content-visibility).
const HIDDEN_ELEMENTS: &str = r"
area, base, basefont, datalist, head, link, meta, noembed,
noframes, param, rp, script, style, template, title { display: none; }
[hidden]:not([hidden=until-found i]):not(embed) { display: none; }
embed[hidden] { display: inline; width: 0; height: 0; }
input[type=hidden i] { display: none !important; }
";

/// WHATWG HTML §15.3.3 Flow content. Pair the inline insets with fit-content
/// once both are supported (#11-ua-dialog-rules). Insets alone stretch an
/// auto-width dialog. White and black are the light Canvas and CanvasText
/// defaults pending #11-css-system-colors.
const DIALOG: &str = r"
dialog:not([open]) { display: none; }
dialog {
    display: block;
    position: absolute;
    margin: auto;
    border: solid;
    padding: 1em;
    background-color: white;
    color: black;
}
";

/// HTML §15.3.8. Keep `[hidden]` out of the table until track collapse
/// (#11-table-visibility-collapse-tracks).
const TABLES: &str = r"
table { display: table; text-indent: initial; box-sizing: border-box; border-collapse: separate; border-spacing: 2px; }
caption { display: table-caption; text-align: center; }
thead { display: table-header-group; }
tbody { display: table-row-group; }
tfoot { display: table-footer-group; }
tr { display: table-row; }
td, th { display: table-cell; padding: 1px; }
th { font-weight: bold; }
colgroup { display: table-column-group; }
col { display: table-column; }

thead, tbody, tfoot, table > tr { vertical-align: middle; }
tr, td, th { vertical-align: inherit; }
thead, tbody, tfoot, tr {
    border-top-color: inherit; border-right-color: inherit;
    border-bottom-color: inherit; border-left-color: inherit;
}
table:is([rules=none i], [rules=groups i], [rules=rows i], [rules=cols i], [rules=all i]),
table:is([frame=void i], [frame=above i], [frame=below i], [frame=hsides i],
         [frame=lhs i], [frame=rhs i], [frame=vsides i], [frame=box i], [frame=border i]),
table:is([rules=none i], [rules=groups i], [rules=rows i], [rules=cols i], [rules=all i])
    > tr > :is(td, th),
table:is([rules=none i], [rules=groups i], [rules=rows i], [rules=cols i], [rules=all i])
    > :is(thead, tbody, tfoot) > tr > :is(td, th) {
    border-top-color: black; border-right-color: black;
    border-bottom-color: black; border-left-color: black;
}
:is(table, thead, tbody, tfoot, tr) > form { display: none !important; }
";

pub(crate) fn for_document(dom: &elidex_ecs::EcsDom) -> &'static Stylesheet {
    let disabled = dom
        .document_root()
        .is_some_and(|e| dom.world().get::<&ScriptingDisabled>(e).is_ok());
    stylesheet(disabled)
}

fn stylesheet(disabled: bool) -> &'static Stylesheet {
    static ENABLED: OnceLock<Stylesheet> = OnceLock::new();
    static DISABLED: OnceLock<Stylesheet> = OnceLock::new();
    let cache = if disabled { &DISABLED } else { &ENABLED };
    cache.get_or_init(|| {
        // Evaluate @media (scripting) once for each UA sheet variant.
        let noscript = if disabled {
            ""
        } else {
            "noscript { display: none !important; }"
        };
        // Keep a single UA sheet so shadow and slotted rules share one author index.
        let mut next_rule_id = 0;
        let mut sheet = Stylesheet::parse_with_ids(
            UA_CSS,
            Origin::UserAgent,
            crate::default_css_property_registry(),
            &mut next_rule_id,
        );
        let html = parse_stylesheet_with_registry(
            &format!("{LISTS}{HIDDEN_ELEMENTS}{noscript}{DIALOG}{TABLES}"),
            Origin::UserAgent,
            crate::default_css_property_registry(),
        );
        for mut rule in html.rules().iter().cloned() {
            rule.source_order = u32::try_from(sheet.rules().len()).expect("bounded UA sheet");
            for selector in &mut rule.selectors {
                use elidex_css::SelectorComponent::{Child, HtmlNamespace};
                // Each compound in these HTML rules is joined by a child combinator.
                let parts = &mut selector.components;
                for i in (0..parts.len()).rev() {
                    if parts[i] == Child {
                        parts.insert(i, HtmlNamespace);
                    }
                }
                parts.push(HtmlNamespace);
            }
            sheet.insert_style(sheet.rules().len(), rule, &mut next_rule_id);
        }
        sheet
    })
}

/// Returns the parsed UA stylesheet (lazily initialized, cached).
#[must_use]
pub fn ua_stylesheet() -> &'static Stylesheet {
    stylesheet(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use elidex_css::{CssRule, SelectorComponent};
    use elidex_plugin::{CssColor, CssValue, LengthUnit};

    /// Find a rule that matches a tag and has a declaration for the given property.
    fn find_tag_rule<'a>(ss: &'a Stylesheet, tag: &str, property: &str) -> Option<&'a CssRule> {
        ss.rules().iter().find(|r| {
            r.selectors.iter().any(|sel| {
                sel.components
                    .iter()
                    .any(|c| matches!(c, SelectorComponent::Tag(t) if t == tag))
            }) && r.declarations.iter().any(|d| d.property == property)
        })
    }

    /// Assert a UA rule exists for `tag` with `property: expected_value`.
    fn assert_ua_rule(tag: &str, property: &str, expected: &CssValue) {
        let ss = ua_stylesheet();
        let rule = find_tag_rule(ss, tag, property)
            .unwrap_or_else(|| panic!("{tag} {property} rule not found"));
        let decl = rule
            .declarations
            .iter()
            .find(|d| d.property == property)
            .unwrap();
        assert_eq!(&decl.value, expected, "{tag} {property}");
    }

    /// Assert a UA rule exists for `tag` with `property: keyword_value`.
    fn assert_ua_keyword(tag: &str, property: &str, keyword: &str) {
        assert_ua_rule(tag, property, &CssValue::Keyword(keyword.to_string()));
    }

    /// HTML §15.3.10. The UA resets spacing only on these three controls.
    #[test]
    fn form_control_spacing_follows_the_cascade() {
        use elidex_ecs::{Attributes, EcsDom};
        use elidex_plugin::{ComputedStyle, Size};

        let mut dom = EcsDom::new();
        let document = dom.create_document_root();
        let body = dom.create_element_ownerless_fixture("body", Attributes::default());
        assert!(dom.append_child(document, body));
        assert!(
            dom.set_attribute(body, "style", "letter-spacing:5px;word-spacing:6px")
                .did_set
        );
        let controls = ["input", "button", "textarea", "select", "input"].map(|tag| {
            let element = dom.create_element_ownerless_fixture(tag, Attributes::default());
            assert!(dom.append_child(body, element));
            element
        });
        assert!(
            dom.set_attribute(controls[4], "style", "letter-spacing:2px;word-spacing:3px")
                .did_set
        );
        crate::resolve_styles(&mut dom, &[], Size::new(800., 600.));
        let spacing = controls.map(|element| {
            let style = dom.world().get::<&ComputedStyle>(element).unwrap();
            (style.letter_spacing, style.word_spacing)
        });
        assert_eq!(spacing[..3], [(None, None); 3]);
        assert_eq!(spacing[3], (Some(5.), Some(6.)));
        assert_eq!(spacing[4], (Some(2.), Some(3.)));
    }

    #[test]
    fn ua_parses_without_error() {
        let ss = ua_stylesheet();
        assert!(!ss.rules().is_empty());
        assert_eq!(ss.origin, Origin::UserAgent);
    }

    #[test]
    fn conforming_phrasing_and_form_rendering_in_core() {
        // §15.3.4 phrasing-content + §15.3.10 form-control rendering live in the core
        // UA sheet (moved out of elidex-dom-compat's compat-gated legacy sheet) so
        // BrowserCore/App render standard elements too (Codex #406 P2). bolder /
        // smaller are relative per §15.3.4; only obsolete <strike>/<big>/<center>
        // (§16.2) stay compat-gated.
        assert_ua_keyword("b", "font-weight", "bolder");
        assert_ua_keyword("strong", "font-weight", "bolder");
        assert_ua_keyword("em", "font-style", "italic");
        assert_ua_keyword("i", "font-style", "italic");
        assert_ua_keyword("u", "text-decoration-line", "underline");
        assert_ua_keyword("s", "text-decoration-line", "line-through");
        assert_ua_keyword("small", "font-size", "smaller");
        assert_ua_keyword("sub", "vertical-align", "sub");
        assert_ua_keyword("input", "display", "inline-block");
        assert_ua_rule(
            "mark",
            "background-color",
            &CssValue::Color(CssColor::new(255, 255, 0, 255)),
        );
        assert_ua_rule("mark", "color", &CssValue::Color(CssColor::BLACK));
        assert_ua_keyword("address", "font-style", "italic");
    }

    #[test]
    fn body_has_margin_8px() {
        assert_ua_rule("body", "margin-top", &CssValue::Length(8.0, LengthUnit::Px));
    }

    #[test]
    fn hidden_elements_have_no_display() {
        for tag in [
            "area", "base", "basefont", "datalist", "head", "link", "meta", "noembed", "noframes",
            "param", "rp", "script", "style", "template", "title",
        ] {
            assert_ua_keyword(tag, "display", "none");
        }
    }

    #[test]
    fn li_display_list_item() {
        // Find the dedicated `li` rule (not the group rule with display:block).
        let ss = ua_stylesheet();
        let rule = ss.rules().iter().find(|r| {
            r.selectors.iter().any(|sel| {
                sel.components
                    .iter()
                    .any(|c| matches!(c, SelectorComponent::Tag(t) if t == "li"))
            }) && r.declarations.iter().any(|d| {
                d.property == "display" && d.value == CssValue::Keyword("list-item".to_string())
            })
        });
        assert!(rule.is_some(), "li display: list-item rule not found");
    }

    #[test]
    fn pre_white_space_pre() {
        assert_ua_keyword("pre", "white-space", "pre");
    }

    #[test]
    fn code_has_font_family_monospace() {
        assert_ua_rule(
            "code",
            "font-family",
            &CssValue::List(vec![CssValue::Keyword("monospace".to_string())]),
        );
        // <tt> (HTML §16.2-obsolete) is kept in the CORE sheet, not the compat
        // legacy sheet, so its monospace reaches shadow trees (Codex #408).
        assert_ua_rule(
            "tt",
            "font-family",
            &CssValue::List(vec![CssValue::Keyword("monospace".to_string())]),
        );
    }

    #[test]
    fn a_link_has_blue_color_and_underline() {
        let ss = ua_stylesheet();
        let rule = ss.rules().iter().find(|r| {
            r.selectors.iter().any(|sel| {
                sel.components
                    .iter()
                    .any(|c| matches!(c, SelectorComponent::Tag(t) if t == "a"))
                    && sel.components.contains(&SelectorComponent::PseudoClass(
                        elidex_css::PseudoClass::Link,
                    ))
            }) && r.declarations.iter().any(|d| d.property == "color")
        });
        assert!(rule.is_some(), "a:link color rule not found");
        let decl = rule
            .unwrap()
            .declarations
            .iter()
            .find(|d| d.property == "color")
            .unwrap();
        assert_eq!(decl.value, CssValue::Color(CssColor::new(0, 0, 238, 255)));
    }

    #[test]
    fn a_visited_has_purple_color() {
        let ss = ua_stylesheet();
        let rule = ss.rules().iter().find(|r| {
            r.selectors.iter().any(|sel| {
                sel.components
                    .iter()
                    .any(|c| matches!(c, SelectorComponent::Tag(t) if t == "a"))
                    && sel.components.contains(&SelectorComponent::PseudoClass(
                        elidex_css::PseudoClass::Visited,
                    ))
            }) && r.declarations.iter().any(|d| d.property == "color")
        });
        assert!(rule.is_some(), "a:visited color rule not found");
        let decl = rule
            .unwrap()
            .declarations
            .iter()
            .find(|d| d.property == "color")
            .unwrap();
        assert_eq!(decl.value, CssValue::Color(CssColor::new(85, 26, 139, 255)));
    }

    // --- Table UA styles ---

    #[test]
    fn table_display_table() {
        assert_ua_keyword("table", "display", "table");
    }

    #[test]
    fn tr_display_table_row() {
        assert_ua_keyword("tr", "display", "table-row");
    }

    #[test]
    fn td_th_display_table_cell() {
        assert_ua_keyword("td", "display", "table-cell");
    }

    #[test]
    fn th_font_weight_bold() {
        assert_ua_keyword("th", "font-weight", "bold");
    }

    // --- BiDi UA styles ---

    #[test]
    fn bdi_direction() {
        assert_ua_keyword("bdi", "direction", "ltr");
    }

    #[test]
    fn bdo_dir_ltr_rule() {
        assert_ua_keyword("bdo", "direction", "ltr");
    }

    #[test]
    fn bdo_dir_rtl_rule() {
        let ss = ua_stylesheet();
        let rule = ss.rules().iter().find(|r| {
            r.selectors.iter().any(|sel| {
                sel.components
                    .iter()
                    .any(|c| matches!(c, SelectorComponent::Tag(t) if t == "bdo"))
            }) && r.declarations.iter().any(|d| {
                d.property == "direction" && d.value == CssValue::Keyword("rtl".to_string())
            })
        });
        assert!(rule.is_some(), "bdo direction: rtl rule not found");
    }

    #[test]
    fn slot_display_contents() {
        assert_ua_keyword("slot", "display", "contents");
    }

    #[test]
    fn code_does_not_have_white_space_pre() {
        let ss = ua_stylesheet();
        assert!(
            find_tag_rule(ss, "code", "white-space").is_none(),
            "code should not have white-space in UA stylesheet"
        );
    }
}

#[cfg(test)]
mod indent_tests {
    use elidex_ecs::{Attributes, EcsDom};
    use elidex_plugin::{ComputedStyle, Size, TextIndent};

    #[test]
    fn text_indent_cascade_resets_controls_and_tables() {
        let mut dom = EcsDom::new();
        let document = dom.create_document_root();
        let body = dom.create_element_ownerless_fixture("body", Attributes::default());
        assert!(dom.append_child(document, body));
        assert!(dom.set_attribute(body,"style","font-size:20px;--i:calc(10% - 1em);text-indent:each-line var(--i) hanging !important").did_set);
        let nodes = [
            ("input", ""),
            ("select", ""),
            ("button", ""),
            ("textarea", ""),
            ("table", ""),
            ("div", "text-indent:initial"),
            ("span", "display:inline-block;font-size:10px"),
            ("div", "text-indent:unset"),
            ("button", "text-indent:inherit"),
            ("table", "text-indent:7px"),
            ("input", "text-indent:-2px"),
        ]
        .map(|(tag, style)| {
            let node = dom.create_element_ownerless_fixture(tag, Attributes::default());
            assert!(dom.append_child(body, node));
            if !style.is_empty() {
                assert!(dom.set_attribute(node, "style", style).did_set);
            }
            node
        });
        let td = dom.create_element_ownerless_fixture("td", Attributes::default());
        assert!(dom.append_child(nodes[4], td));
        assert!(dom.set_attribute(td, "style", "text-indent:3px").did_set);
        crate::resolve_styles(&mut dom, &[], Size::new(800., 600.));
        let indent = |node| {
            dom.world()
                .get::<&ComputedStyle>(node)
                .unwrap()
                .text_indent
                .clone()
        };
        let parent = indent(body);
        assert!(parent.hanging && parent.each_line);
        assert_eq!(parent.amount.used_value(Some(100.)), Some(-10.));
        assert_eq!(parent.amount.used_value(Some(200.)), Some(0.));
        for &node in &nodes[..6] {
            assert_eq!(indent(node), TextIndent::default());
        }
        for &node in &nodes[6..9] {
            assert_eq!(indent(node), parent);
        }
        for (node, px) in [(nodes[9], 7.), (nodes[10], -2.), (td, 3.)] {
            assert_eq!(indent(node).amount.used_value(None), Some(px));
        }
    }
}
