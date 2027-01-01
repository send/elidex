//! WPT test harness — runs test cases and reports results.

use std::collections::HashMap;

use elidex_css::{parse_selector_from_str, parse_stylesheet_with_registry, Origin};
use elidex_ecs::{EcsDom, Entity, TagType};
use elidex_html_parser::parse_html;
use elidex_plugin::ComputedStyle;
use elidex_style::{resolve_styles, resolved_value_for_element, Ancestors};

/// A single WPT-style test case.
#[derive(Debug, Clone, serde::Deserialize)]
pub struct WptTestCase {
    /// Human-readable test name.
    pub name: String,
    /// HTML source to parse.
    pub html: String,
    /// CSS source to apply.
    pub css: String,
    /// Expected computed values: selector → (property → expected CSS string).
    pub expected: HashMap<String, HashMap<String, String>>,
}

/// Result of running a single test case.
#[derive(Debug)]
pub struct WptTestResult {
    /// Test case name.
    pub name: String,
    /// Whether the test passed.
    pub passed: bool,
    /// Failure details (empty if passed).
    pub failures: Vec<String>,
}

/// Run a single test case and return the result.
#[must_use]
pub fn run_test_case(test: &WptTestCase) -> WptTestResult {
    let mut parsed = parse_html(elidex_html_parser::ParseDocumentOptions::PAGE, &test.html);
    run_on_document(test, &mut parsed.dom, parsed.document)
}

fn run_on_document(test: &WptTestCase, dom: &mut EcsDom, document: Entity) -> WptTestResult {
    let stylesheet = parse_stylesheet_with_registry(
        &test.css,
        Origin::Author,
        elidex_style::default_css_property_registry(),
    );
    resolve_styles(dom, &[&stylesheet], elidex_plugin::Size::new(1280.0, 720.0));

    let needs_layout = test.expected.values().any(|props| {
        props
            .keys()
            .any(|prop| elidex_style::needs_screen_geometry(prop))
    });
    if needs_layout {
        elidex_layout::layout_tree(
            dom,
            elidex_plugin::Size::new(1280., 720.),
            elidex_text::FontDatabase::system(),
        );
    }
    let mut failures = Vec::new();

    for (selector_str, props) in &test.expected {
        let entity = find_element_by_selector(dom, document, selector_str);
        let Some(entity) = entity else {
            failures.push(format!("selector '{selector_str}' matched no element"));
            continue;
        };

        let style = dom
            .world()
            .get::<&ComputedStyle>(entity)
            .ok()
            .map(|s| (*s).clone());
        let Some(style) = style else {
            failures.push(format!("no ComputedStyle on '{selector_str}'"));
            continue;
        };

        for (prop, expected_str) in props {
            // Serialize exactly as the getComputedStyle DOM API does — the
            // harness is a thin mirror of production so it tests what the
            // engine actually returns to script (incl. `currentcolor`
            // used-value resolution + the rgb()/rgba() resolved-value form).
            //
            // NOTE: list-valued resolved values therefore comma-join (via
            // `CssValue::to_css_string`), which is wrong for space-separated
            // list properties (e.g. `text-decoration-line`) — the tracked
            // production gap `#11-cssvalue-list-separator-fidelity`
            // (`CssValue::List` carries no separator, and the correct
            // separator is property-specific). That gap is fixed in
            // production, not worked around here; a list-property test will
            // then correctly fail until it lands. No list-property test
            // cases exist today.
            let computed_str = resolved_value_for_element(
                prop,
                &style,
                dom,
                entity,
                needs_layout.then(|| elidex_layout::geometry_applies(dom, entity, prop)),
                Ancestors::Published,
            );
            if computed_str != *expected_str {
                failures.push(format!(
                    "{selector_str} {{ {prop}: expected '{expected_str}', got '{computed_str}' }}"
                ));
            }
        }
    }

    WptTestResult {
        name: test.name.clone(),
        passed: failures.is_empty(),
        failures,
    }
}

/// Run all test cases in a suite and return results.
#[must_use]
pub fn run_test_suite(tests: &[WptTestCase]) -> Vec<WptTestResult> {
    tests.iter().map(run_test_case).collect()
}

/// Maximum recursion depth for DOM tree searches.
const MAX_FIND_DEPTH: usize = 10_000;

/// Find an element matching a CSS selector string in the DOM.
///
/// Per Selectors Level 4 §16.1, a selector string may be a comma-separated
/// list. All selectors in the list are tried and the first element in
/// document order (pre-order DFS) that matches any of them is returned.
fn find_element_by_selector(dom: &EcsDom, root: Entity, selector_str: &str) -> Option<Entity> {
    let selectors = parse_selector_from_str(selector_str).ok()?;
    if selectors.is_empty() {
        return None;
    }
    find_matching(dom, root, &selectors, 0)
}

/// Recursively find the first element matching any selector in the list.
fn find_matching(
    dom: &EcsDom,
    entity: Entity,
    selectors: &[elidex_css::Selector],
    depth: usize,
) -> Option<Entity> {
    if depth > MAX_FIND_DEPTH {
        return None;
    }
    // Check entity itself (only elements).
    if dom.world().get::<&TagType>(entity).is_ok()
        && selectors.iter().any(|sel| sel.matches(entity, dom))
    {
        return Some(entity);
    }
    // Recurse into children.
    for child in dom.children_iter(entity) {
        if let Some(found) = find_matching(dom, child, selectors, depth + 1) {
            return Some(found);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn case(name: &str, html: &str, css: &str, expectations: &[(&str, &str, &str)]) -> WptTestCase {
        let mut expected: HashMap<String, HashMap<String, String>> = HashMap::new();
        for &(sel, prop, val) in expectations {
            expected
                .entry(sel.to_string())
                .or_default()
                .insert(prop.to_string(), val.to_string());
        }
        WptTestCase {
            name: name.to_string(),
            html: html.to_string(),
            css: css.to_string(),
            expected,
        }
    }

    // css/css-flexbox/getcomputedstyle/flexbox_computedstyle_min-auto-size.html
    #[test]
    fn automatic_minimum_follows_the_box_tree() {
        for container in ["flex", "grid"] {
            let test = case(
                "automatic minimum",
                r#"<div class="parent"><div id="direct"></div><div id="none"></div>
                <div id="contents"><div id="item"></div></div><div id="abs"></div></div>
                <div hidden><div class="parent"><div id="hidden"></div></div></div>"#,
                &format!(
                    ".parent {{ display:{container} }} #none, [hidden] {{ display:none }}
                    #contents {{ display:contents }} #abs {{ position:absolute }}
                    #item {{ overflow:hidden; min-width:auto; min-height:auto }}"
                ),
                &[
                    ("#direct", "min-width", "auto"),
                    ("#direct", "min-height", "auto"),
                    ("#item", "min-width", "auto"),
                    ("#item", "min-height", "auto"),
                    ("#none", "min-width", "0px"),
                    ("#none", "min-height", "0px"),
                    ("#hidden", "min-width", "0px"),
                    ("#hidden", "min-height", "0px"),
                    ("#contents", "min-height", "0px"),
                    ("#abs", "min-width", "0px"),
                ],
            );
            let result = run_test_case(&test);
            assert!(result.passed, "{container}: {:?}", result.failures);
        }
    }

    #[test]
    fn single_test_pass() {
        let test = case(
            "color-red",
            "<div id=\"t\">text</div>",
            "#t { color: red; }",
            &[("#t", "color", "rgb(255, 0, 0)")],
        );
        let result = run_test_case(&test);
        assert!(result.passed, "failures: {:?}", result.failures);
    }

    #[test]
    fn single_test_fail() {
        let test = case(
            "color-wrong",
            "<div id=\"t\">text</div>",
            "#t { color: red; }",
            &[("#t", "color", "rgb(0, 0, 255)")],
        );
        let result = run_test_case(&test);
        assert!(!result.passed);
        assert!(!result.failures.is_empty());
    }

    #[test]
    fn selector_matching() {
        let test = case(
            "class-selector",
            "<div class=\"c\" id=\"t\">text</div>",
            ".c { display: block; }",
            &[(".c", "display", "block")],
        );
        let result = run_test_case(&test);
        assert!(result.passed, "failures: {:?}", result.failures);
    }

    #[test]
    fn inheritance_test() {
        let test = case(
            "inherit-color",
            "<div id=\"p\" style=\"color: green;\"><span id=\"c\">text</span></div>",
            "",
            &[("#c", "color", "rgb(0, 128, 0)")],
        );
        let result = run_test_case(&test);
        assert!(result.passed, "failures: {:?}", result.failures);
    }

    #[test]
    fn currentcolor_resolved_to_used_value() {
        // Regression (Codex R1): the harness must serialize via the SAME
        // resolved-value path as the getComputedStyle DOM API, so a residual
        // `currentcolor` (text-decoration-color default = None) resolves to
        // the element's used-value `color` (CSSOM-1 §9) — `rgb(0, 0, 255)`,
        // NOT the unresolved `currentcolor` keyword a value-only serializer
        // would emit.
        let test = case(
            "text-decoration-color-currentcolor",
            "<div id=\"t\" style=\"color: blue;\">text</div>",
            "",
            &[("#t", "text-decoration-color", "rgb(0, 0, 255)")],
        );
        let result = run_test_case(&test);
        assert!(result.passed, "failures: {:?}", result.failures);
    }

    // NOTE: no list-valued resolved-value test here. The harness mirrors the
    // production getComputedStyle serializer (`serialize_resolved_value`),
    // whose `CssValue::List` arm comma-joins regardless of property — the
    // tracked `#11-cssvalue-list-separator-fidelity` gap. List-property
    // resolved-value tests are added once that production gap is fixed (a
    // property-aware separator fixes production and this harness together),
    // not against a harness-local list serializer.

    #[test]
    fn geometry_uses_the_laid_out_target() {
        let test = case(
            "resolved geometry",
            "<div><p></p></div>",
            "div {width:300px} p {width:50%;height:40px;transform-origin:25% 50%}",
            &[
                ("p", "width", "150px"),
                ("p", "transform-origin", "37.5px, 20px"),
            ],
        );
        let result = run_test_case(&test);
        assert!(result.passed, "{:?}", result.failures);
    }

    #[test]
    fn moving_the_same_box_preserves_local_origin() {
        use elidex_plugin::BoxModel;
        let mut test = case(
            "local origin",
            "<div></div>",
            "",
            &[("div", "transform-origin", "25px, 20px")],
        );
        let mut parsed = parse_html(elidex_html_parser::ParseDocumentOptions::PAGE, &test.html);
        let target = find_element_by_selector(&parsed.dom, parsed.document, "div").unwrap();
        for (x, y) in [(11., 13.), (31., 7.)] {
            test.css = format!("div{{position:absolute;left:{x}px;top:{y}px;width:100px;height:40px;transform-origin:25% 50%;transform:scale(2)}}");
            let result = run_on_document(&test, &mut parsed.dom, parsed.document);
            assert!(result.passed, "{:?}", result.failures);
            let rect = parsed
                .dom
                .screen_geometry()
                .unwrap()
                .principal_fragment(target)
                .unwrap()
                .border_box();
            assert_eq!((rect.origin.x, rect.origin.y), (x, y));
        }
    }

    #[test]
    fn empty_suite() {
        let results = run_test_suite(&[]);
        assert!(results.is_empty());
    }

    #[test]
    fn pseudo_class_admission_rejects_invalid_target_lists() {
        let doc = parse_html(
            elidex_html_parser::ParseDocumentOptions::PAGE,
            "<div><span>text</span></div>",
        );
        for selector in [
            "span:first-child, :x-unknown",
            "span:first-child:not(:x-unknown)",
        ] {
            assert!(
                find_element_by_selector(&doc.dom, doc.document, selector).is_none(),
                "{selector}"
            );
        }
        assert!(find_element_by_selector(&doc.dom, doc.document, "span:first-child").is_some());
    }

    #[test]
    fn no_matching_selector() {
        let test = case(
            "missing",
            "<div>text</div>",
            "",
            &[("#nonexistent", "color", "red")],
        );
        let result = run_test_case(&test);
        assert!(!result.passed);
    }
}
