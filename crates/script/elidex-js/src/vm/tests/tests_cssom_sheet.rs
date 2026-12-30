//! M4-12 #11-style-declaration PR-B — CSSStyleSheet / CSSRuleList /
//! CSSStyleRule / CSSRuleStyleDeclaration / StyleSheetList tests.
//!
//! Covers:
//! - `<style>.sheet` returns CSSStyleSheet (`null` for non-style elements,
//!   identity preserved across reads).
//! - `sheet.cssRules` indexed exotic + `length` + `item(i)`.
//! - `sheet.insertRule(text, index)` + stable rule_id across `deleteRule`.
//! - `rule.cssText` / `rule.selectorText` / `rule.parentStyleSheet`.
//! - `rule.style.getPropertyValue(name)` reads declarations.
//! - `rule.style.setProperty` is a silent no-op (Rule source mutation
//!   deferred to slot `#11-css-rule-style-mutation`).
//! - `document.styleSheets` walker enumerates `<style>` descendants.
//! - Brand checks reject foreign receivers.

#![cfg(feature = "engine")]

mod access;
mod child_positions;
mod generations;
mod grouping;
mod selector_set;
mod style_delete;

use elidex_ecs::{Attributes, EcsDom, LinkStylesheet};
use elidex_script_session::SessionCore;

use super::super::test_helpers::{bind_vm, count_wrapper_kind};
use super::super::value::JsValue;
use super::super::wrapper_intern::WrapperKind;
use super::super::Vm;

fn build_doc_with_style(dom: &mut EcsDom, css: &str) -> elidex_ecs::Entity {
    let doc = dom.create_document_root();
    let html = dom.create_element_ownerless_fixture("html", Attributes::default());
    let head = dom.create_element_ownerless_fixture("head", Attributes::default());
    let body = dom.create_element_ownerless_fixture("body", Attributes::default());
    let style = dom.create_element_ownerless_fixture("style", Attributes::default());
    let text = dom.create_text_ownerless_fixture(css.to_string());
    assert!(dom.append_child(style, text));
    assert!(dom.append_child(head, style));
    assert!(dom.append_child(html, head));
    assert!(dom.append_child(html, body));
    assert!(dom.append_child(doc, html));
    doc
}

fn run_with_css(css: &str, script: &str) -> String {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = build_doc_with_style(&mut dom, css);

    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    let result = vm.eval(script).unwrap();
    let out = match result {
        JsValue::String(sid) => vm.inner.strings.get_utf8(sid),
        JsValue::Number(n) => n.to_string(),
        JsValue::Boolean(b) => b.to_string(),
        JsValue::Null => "null".to_string(),
        JsValue::Undefined => "undefined".to_string(),
        _ => format!("{result:?}"),
    };
    vm.unbind();
    out
}

// --- <style>.sheet ------------------------------------------------------

#[test]
fn style_element_sheet_is_css_style_sheet() {
    let out = run_with_css(
        "div { color: red; }",
        "var s = document.getElementsByTagName('style')[0]; \
         (s.sheet !== null && typeof s.sheet === 'object') ? 'sheet' : 'no-sheet';",
    );
    assert_eq!(out, "sheet");
}

#[test]
fn non_style_element_sheet_is_undefined() {
    // T2b moved the `sheet` accessor from the shared
    // `HTMLElement.prototype` (PR-B convenience location) to
    // `HTMLStyleElement.prototype`, matching WebIDL — so non-style
    // elements no longer expose a `sheet` property at all
    // (= `undefined`, not `null`).  Pre-T2b PR-B's getter brand-checked
    // the receiver and returned `null` for non-`<style>` from the
    // shared accessor; that brand-check no-op is now done by the
    // prototype-chain itself (no accessor, no value).
    let out = run_with_css(
        "div {}",
        "var d = document.createElement('div'); (d.sheet === undefined) ? 'undefined' : 'not-undefined';",
    );
    assert_eq!(out, "undefined");
}

#[test]
fn style_sheet_identity_preserved() {
    let out = run_with_css(
        "div {}",
        "var s = document.getElementsByTagName('style')[0]; \
         (s.sheet === s.sheet) ? 'same' : 'different';",
    );
    assert_eq!(out, "same");
}

// --- cssRules -----------------------------------------------------------

#[test]
fn supports_groups_survive_top_level_edits_without_exposing_children() {
    let out = run_with_css(
        "a{} @supports (unknown:x){@media print{p{} @page{size:A4}}} @supports (display:grid){} b{}",
        "var s=document.getElementsByTagName('style')[0], sheet=s.sheet;
         sheet.insertRule('div{}',1); sheet.deleteRule(0);
         [sheet.cssRules.length,sheet.cssRules[0].selectorText,sheet.cssRules[1].type,sheet.cssRules[2].type,sheet.cssRules[3].selectorText,
          s.textContent.includes('@supports (unknown:x)'),s.textContent.includes('@page'),
          s.textContent.includes('@supports (display:grid)')].join(',');");
    assert_eq!(out, "4,div,12,12,b,true,true,true");
}

#[test]
fn supports_eof_inserted_rule_survives_reparse() {
    for css in [
        "a{color:red",
        "@supports (unknown:x){@page{@top-left{content:'foo\\",
        "@media screen{a{--x:foo([url(a\\)",
        "@supports (unknown:x){a{content:'escaped\\'",
        "@media print{a{content:'closed'",
        "@supports (unknown:x){a{color:red/*/",
        "@keyframes k{to{opacity:0",
        "@supports (unknown:x){@keyframes k{to{opacity:0",
        "@supports (unknown:x){a{content:'} ",
        "@supports (unknown:x){a{color:red/* }",
        "@supports (unknown:x){a{background:url(x",
        "@supports (unknown:x){@keyframes k{to{--x:a\\",
    ] {
        let out = run_with_css(
            css,
            r"
            var s=document.getElementsByTagName('style')[0], sheet=s.sheet;
            sheet.insertRule('p{color:red}',sheet.cssRules.length);
            var n=sheet.cssRules.length, written=s.textContent;
            s.textContent=written+' ';
            var p=sheet.cssRules[n-1];
            if(p) {
                sheet.deleteRule(n-1);
                sheet.insertRule('p{color:red}',n-1);
            }
            [sheet.cssRules.length===n,sheet.cssRules[n-1]?.selectorText,
             written===s.textContent].join(',');",
        );
        assert_eq!(out, "true,p,true", "{css}");
    }
}

#[test]
fn supports_stale_rule_cannot_alias_a_reparsed_child() {
    for group in ["@supports (unknown:x)", "@media print"] {
        let out = run_with_css(
            "a{}",
            &format!(
                "
            var s=document.getElementsByTagName('style')[0], r=s.sheet.cssRules[0];
            s.textContent='{group}{{b{{color:red}}}}';
            r.cssText;"
            ),
        );
        assert_eq!(out, "", "{group}");
    }
}

#[test]
fn supports_inserted_rule_stays_removed_across_empty_generations() {
    let out = run_with_css(
        "a{}",
        "var s=document.getElementsByTagName('style')[0], sheet=s.sheet;
         sheet.insertRule('p{color:red}',1);
         var r=sheet.cssRules[1], style=r.style;
         sheet.deleteRule(1);
         s.textContent=''; var n=sheet.cssRules.length;
         s.textContent='b{} c{color:blue}';
         [n,r.cssText,style.getPropertyValue('color'),sheet.cssRules[1].selectorText].join(',');",
    );
    assert_eq!(out, "0,p { color:red },#ff0000,c");
}

#[test]
fn css_rules_length_matches_input() {
    let out = run_with_css(
        "div { color: red; } p { color: blue; } span { display: none; }",
        "var s = document.getElementsByTagName('style')[0]; \
         String(s.sheet.cssRules.length);",
    );
    assert_eq!(out, "3");
}

#[test]
fn css_rules_indexed_returns_css_style_rule() {
    let out = run_with_css(
        "div { color: red; }",
        "var s = document.getElementsByTagName('style')[0]; \
         var r = s.sheet.cssRules[0]; \
         r.selectorText;",
    );
    assert_eq!(out, "div");
}

#[test]
fn css_rules_indexed_unsupported_indices_fall_through_but_item_returns_null() {
    // Web IDL #LegacyPlatformObjectGetOwnProperty only calls the CSSOM
    // indexed getter for supported indices. item() remains nullable.
    let out = run_with_css(
        "div {}",
        "var list = document.getElementsByTagName('style')[0].sheet.cssRules;
         var absent = list[5] === undefined;
         Object.getPrototypeOf(list)[5] = 'inherited';
         [absent, list[5], list.item(5) === null].join(',');",
    );
    assert_eq!(out, "true,inherited,true");
}

#[test]
fn css_rules_item_method_matches_indexed() {
    let out = run_with_css(
        "div {}",
        "var s = document.getElementsByTagName('style')[0]; \
         (s.sheet.cssRules.item(0) === s.sheet.cssRules[0]) ? 'same' : 'different';",
    );
    // CSSRuleList indexed access goes through the same alloc-or-cached
    // path as `item`, so the wrappers compare equal.
    assert_eq!(out, "same");
}

// --- rule cssText / selectorText ----------------------------------------

#[test]
fn rule_css_text_returns_source() {
    let out = run_with_css(
        "div { color: red; }",
        "var s = document.getElementsByTagName('style')[0]; \
         s.sheet.cssRules[0].cssText;",
    );
    // Source-text capture preserves the rule's verbatim form.
    assert!(out.contains("div"));
    assert!(out.contains("color"));
    assert!(out.contains("red"));
}

#[test]
fn rule_selector_text_returns_selector_only() {
    let out = run_with_css(
        ".foo > .bar { color: red; }",
        "var s = document.getElementsByTagName('style')[0]; \
         s.sheet.cssRules[0].selectorText;",
    );
    assert!(out.contains(".foo"));
    assert!(out.contains(".bar"));
    assert!(!out.contains("color"));
    assert!(!out.contains('{'));
}

#[test]
fn rule_parent_style_sheet_returns_owner() {
    let out = run_with_css(
        "div {}",
        "var s = document.getElementsByTagName('style')[0]; \
         (s.sheet.cssRules[0].parentStyleSheet === s.sheet) ? 'same' : 'different';",
    );
    assert_eq!(out, "same");
}

// --- rule.style ---------------------------------------------------------

#[test]
fn cssom_attribute_rule_get() {
    let out = run_with_css(
        "div { background-color: red; }",
        "var s = document.getElementsByTagName('style')[0].sheet.cssRules[0].style; \
         s.backgroundColor + '/' + s['background-color'];",
    );
    assert_eq!(out, "#ff0000/#ff0000");
}

#[test]
fn rule_style_get_property_value() {
    // Returned value passes through `CssValue::to_css_string`
    // which canonicalises colours to hex form (matches the
    // `getComputedStyle` round-trip in PR-A).
    let out = run_with_css(
        "div { color: red; background: blue; }",
        "var s = document.getElementsByTagName('style')[0]; \
         s.sheet.cssRules[0].style.getPropertyValue('color');",
    );
    assert_eq!(out, "#ff0000");
}

#[test]
fn rule_style_get_property_priority() {
    // CSSOM §6.6.1 getPropertyPriority on a rule's declaration block:
    // "important" for flagged declarations, empty string otherwise.
    let out = run_with_css(
        "div { color: red !important; width: 10px; }",
        "var s = document.getElementsByTagName('style')[0]; \
         s.sheet.cssRules[0].style.getPropertyPriority('color') + '/' + \
         s.sheet.cssRules[0].style.getPropertyPriority('width');",
    );
    assert_eq!(out, "important/");
}

/// §6.6.1 getPropertyPriority step 1.2 on rule declarations — the
/// parser stores rules longhand-expanded, so a shorthand query must
/// check every mapped longhand (Codex R1).
/// Codex R4: rule shorthand readback reconstructs from the
/// parser-expanded longhands (the same canonical
/// `serialize_shorthand_value` seam the inline path uses).
#[test]
fn rule_style_get_property_value_reconstructs_shorthand() {
    let out = run_with_css(
        "div { margin: 10px; }",
        "var s = document.getElementsByTagName('style')[0]; \
         s.sheet.cssRules[0].style.getPropertyValue('margin') + '|' + \
         s.sheet.cssRules[0].style.getPropertyValue('margin-top');",
    );
    assert_eq!(out, "10px|10px");
}

#[test]
fn rule_style_get_property_priority_shorthand() {
    let out = run_with_css(
        "div { margin: 10px !important; padding: 4px; }",
        "var s = document.getElementsByTagName('style')[0]; \
         s.sheet.cssRules[0].style.getPropertyPriority('margin') + '/' + \
         s.sheet.cssRules[0].style.getPropertyPriority('padding');",
    );
    assert_eq!(out, "important/");
}

/// CSSOM §6.6.1 getPropertyValue step 1.2.3/1.2.4 on rule declarations
/// (Codex R5 F17): a shorthand whose longhands carry mixed important
/// flags serializes to "" even though `getPropertyPriority` already
/// reports the (absent) shared priority. `margin: 10px` then an
/// important `margin-top: 5px !important` longhand makes the block non-uniform.
#[test]
fn rule_style_get_property_value_shorthand_mixed_importance_is_empty() {
    let out = run_with_css(
        "div { margin: 10px; margin-top: 5px !important; }",
        "var s = document.getElementsByTagName('style')[0]; \
         '|' + s.sheet.cssRules[0].style.getPropertyValue('margin') + '|' + \
         s.sheet.cssRules[0].style.getPropertyPriority('margin') + '|';",
    );
    assert_eq!(out, "|||");
}

#[test]
fn rule_style_named_get() {
    let out = run_with_css(
        "div { color: red; }",
        "var s = document.getElementsByTagName('style')[0]; \
         s.sheet.cssRules[0].style.color;",
    );
    assert_eq!(out, "#ff0000");
}

#[test]
fn rule_style_length() {
    let out = run_with_css(
        "div { color: red; display: block; }",
        "var s = document.getElementsByTagName('style')[0]; \
         String(s.sheet.cssRules[0].style.length);",
    );
    assert_eq!(out, "2");
}

#[test]
fn rule_style_length_dedupes_property_names() {
    // R3 IMP regression: CSSOM §6.6.1 supported-property-name list
    // counts distinct names; `div { color: red; color: blue; }`
    // reports length 1.
    let out = run_with_css(
        "div { color: red; color: blue; }",
        "var s = document.getElementsByTagName('style')[0]; \
         String(s.sheet.cssRules[0].style.length);",
    );
    assert_eq!(out, "1");
}

#[test]
fn rule_style_item_dedupes_and_uses_first_occurrence_order() {
    // R3 IMP regression: indexed access enumerates the supported-name
    // list (deduped, first-occurrence order).
    let out = run_with_css(
        "div { color: red; background: blue; color: green; }",
        "var s = document.getElementsByTagName('style')[0]; \
         var st = s.sheet.cssRules[0].style; \
         st[0] + ',' + st[1];",
    );
    // background expands to many longhands; color appears first so it
    // takes index 0 regardless of which background-* longhand lands at
    // index 1.  Test only that `color` is the first slot (deterministic
    // shorthand expansion ordering is deferred to slot
    // `#11-style-shorthand-expand`).
    assert!(out.starts_with("color,"), "actual: {out}");
}

#[test]
fn rule_style_get_property_value_preserves_custom_property_case() {
    // R3 IMP regression: custom properties (`--*`) are case-sensitive
    // per CSS Variables L1 §2.  The stylesheet parser was unconditionally
    // lowercasing, so `getPropertyValue('--MyVar')` against a rule
    // declaring `--MyVar: blue` was missing.
    let out = run_with_css(
        "div { --MyVar: blue; }",
        "var s = document.getElementsByTagName('style')[0]; \
         s.sheet.cssRules[0].style.getPropertyValue('--MyVar');",
    );
    assert_eq!(out, "blue");
}

#[test]
fn rule_style_set_property_is_silent_noop() {
    // Rule-source mutation is deferred to slot `#11-css-rule-style-mutation`.
    // PR-B accepts the call but does not change the underlying rule.
    let out = run_with_css(
        "div { color: red; }",
        "var s = document.getElementsByTagName('style')[0]; \
         var r = s.sheet.cssRules[0]; \
         r.style.color = 'blue'; \
         r.style.getPropertyValue('color');",
    );
    assert_eq!(out, "#ff0000");
}

#[test]
fn deleted_rule_wrapper_caches_drop_after_gc() {
    // R9 IMP regression: rule-keyed interned wrappers
    // (`WrapperKind::CssStyleRule` / `RuleStyle`)
    // must not pin entries for rule_ids no longer in the parsed
    // sheet.  Mark-roots gates on `active_cssom_rule_ids`, so a
    // wrapper for a `deleteRule`'d rule_id (no live JS reference)
    // becomes collectable after a GC cycle.  Without the gate,
    // insertRule/deleteRule cycles would accumulate permanently-
    // pinned cache entries.
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = build_doc_with_style(&mut dom, "div {} p {} span {}");

    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    // Touch the rule wrappers so the caches populate.
    vm.eval(
        "globalThis.s = document.getElementsByTagName('style')[0]; \
         var _0 = s.sheet.cssRules[0]; var _1 = s.sheet.cssRules[1]; \
         var _2 = s.sheet.cssRules[2];",
    )
    .unwrap();
    let populated_count = count_wrapper_kind(&vm, WrapperKind::CssStyleRule);
    assert_eq!(populated_count, 3, "all three rule wrappers cached");

    // Delete one rule + drop all JS-side references to the rule
    // wrappers; the cache entries should now be unreachable.
    vm.eval("s.sheet.deleteRule(0); _0 = _1 = _2 = undefined;")
        .unwrap();
    vm.inner.collect_garbage();

    // After GC: the wrapper for the deleted rule_id (now stale) plus
    // the wrappers whose JS references we cleared should be
    // collectable.  The mark-roots gate ensures rule_ids absent from
    // the new parsed sheet are not pinned via owner-`<style>`.
    let after_count = count_wrapper_kind(&vm, WrapperKind::CssStyleRule);
    assert!(
        after_count < populated_count,
        "expected wrapper cache to shrink after deleteRule + GC: {populated_count} → {after_count}"
    );
    vm.unbind();
}

#[test]
fn rule_style_set_property_strict_mode_silent_not_throw() {
    // Strict-mode regression for IMP-1: the named-property exotic [[Set]]
    // path in `ops_element` must intercept `CSSRuleStyleDeclaration` so the
    // ordinary [[Set]] (which would TypeError on the non-extensible
    // wrapper in strict mode) never runs.  Without the intercept this
    // expression throws `TypeError: Cannot add property color, object is
    // not extensible`.
    let out = run_with_css(
        "div { color: red; }",
        "'use strict'; \
         var s = document.getElementsByTagName('style')[0]; \
         var r = s.sheet.cssRules[0]; \
         try { r.style.color = 'blue'; 'ok'; } catch (e) { 'threw: ' + e.message; }",
    );
    assert_eq!(out, "ok");
}

#[test]
fn rule_style_identity_preserved() {
    let out = run_with_css(
        "div {}",
        "var s = document.getElementsByTagName('style')[0]; \
         var r = s.sheet.cssRules[0]; \
         (r.style === r.style) ? 'same' : 'different';",
    );
    assert_eq!(out, "same");
}

// --- insertRule / deleteRule --------------------------------------------

#[test]
fn insert_rule_extends_rules() {
    let out = run_with_css(
        "div {}",
        "var s = document.getElementsByTagName('style')[0]; \
         s.sheet.insertRule('p { color: green; }', 1); \
         String(s.sheet.cssRules.length) + ',' + \
         s.sheet.cssRules[1].selectorText;",
    );
    assert_eq!(out, "2,p");
}

#[test]
fn insert_rule_round_trips_through_text_content() {
    // After insertRule, the cascade re-reads <style>.textContent on the
    // next walk; the new rule must appear in the serialised text.
    let out = run_with_css(
        "div {}",
        "var s = document.getElementsByTagName('style')[0]; \
         s.sheet.insertRule('p { color: green; }', 1); \
         (s.textContent.indexOf('p') !== -1) ? 'present' : 'missing';",
    );
    assert_eq!(out, "present");
}

#[test]
fn insert_rule_does_not_deliver_childlist_mutation_record() {
    // B1.2c Codex R2 regression: the engine-internal CSSOM→source re-serialization
    // (flush_sheet_mutation re-writing the <style>'s text after insertRule) must NOT
    // be observed by a MutationObserver on the <style>'s children. CSSOM rule edits
    // are invisible to MutationObserver; only a real Node.textContent / child-tree
    // edit delivers a childList record. `apply_replace_all`'s records are discarded
    // on the cssom path (vs delivered on the public textContent setter).
    //
    // The assertion reads `records` in a SEPARATE eval (Codex R4): the MO microtask
    // drains at the eval tail AFTER the script result is produced, so a same-eval
    // read would always see `null` (a tautology that passes even for a broken impl).
    // Reading in the second eval observes the post-microtask state, so a regression
    // that queued + delivered a childList record fails this test.
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = build_doc_with_style(&mut dom, "div {}");
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    vm.eval(
        "var s = document.getElementsByTagName('style')[0]; \
         globalThis.records = null; \
         var mo = new MutationObserver(function(r){ globalThis.records = r; }); \
         mo.observe(s, {childList:true}); \
         s.sheet.insertRule('p { color: green; }', 1);",
    )
    .unwrap();
    // Post-microtask-checkpoint read: no childList record was delivered.
    let records = vm.eval("String(globalThis.records)").unwrap();
    let JsValue::String(sid) = records else {
        panic!("expected string, got {records:?}");
    };
    assert_eq!(vm.inner.strings.get_utf8(sid), "null");
    vm.unbind();
}

#[test]
fn insert_rule_coerces_string_index() {
    // R1 IMP regression: WebIDL `unsigned long` ToUint32 coercion must
    // run on `index`, so `insertRule(rule, '1')` lands at index 1
    // rather than defaulting to 0 via a non-Number short-circuit.
    let out = run_with_css(
        "div {} span {}",
        "var s = document.getElementsByTagName('style')[0]; \
         s.sheet.insertRule('p { color: green; }', '1'); \
         s.sheet.cssRules[1].selectorText;",
    );
    assert_eq!(out, "p");
}

#[test]
fn delete_rule_missing_arg_is_type_error() {
    // R1 IMP regression: required WebIDL arg → TypeError, not
    // IndexSizeError.
    let out = run_with_css(
        "div {} p {}",
        "var s = document.getElementsByTagName('style')[0]; \
         try { s.sheet.deleteRule(); 'ok'; } catch (e) { e.name; }",
    );
    assert_eq!(out, "TypeError");
}

#[test]
fn delete_rule_coerces_string_index() {
    // R1 IMP regression: ToUint32 coercion lets `deleteRule('1')`
    // succeed (delete the rule at index 1) instead of throwing on the
    // raw non-Number JsValue.
    let out = run_with_css(
        "div {} p {} span {}",
        "var s = document.getElementsByTagName('style')[0]; \
         s.sheet.deleteRule('1'); \
         String(s.sheet.cssRules.length) + ',' + s.sheet.cssRules[1].selectorText;",
    );
    assert_eq!(out, "2,span");
}

#[test]
fn delete_rule_shrinks_rules() {
    let out = run_with_css(
        "div {} p {} span {}",
        "var s = document.getElementsByTagName('style')[0]; \
         s.sheet.deleteRule(1); \
         String(s.sheet.cssRules.length);",
    );
    assert_eq!(out, "2");
}

#[test]
fn rule_id_stable_across_delete() {
    // After deleting rule 0, the wrapper for the originally-second rule
    // (held in JS) still points to that same logical rule via its
    // stable rule_id — selectorText survives unchanged.
    let out = run_with_css(
        "div {} p {} span {}",
        "var s = document.getElementsByTagName('style')[0]; \
         var r = s.sheet.cssRules[1]; \
         s.sheet.deleteRule(0); \
         r.selectorText;",
    );
    assert_eq!(out, "p");
}

// --- document.styleSheets -----------------------------------------------

#[test]
fn document_style_sheets_length() {
    let out = run_with_css("div {}", "String(document.styleSheets.length);");
    assert_eq!(out, "1");
}

#[test]
fn document_style_sheets_indexed_returns_css_style_sheet() {
    let out = run_with_css(
        "div {}",
        "var s = document.getElementsByTagName('style')[0]; \
         (document.styleSheets[0] === s.sheet) ? 'same' : 'different';",
    );
    assert_eq!(out, "same");
}

#[test]
fn style_element_sheet_matches_uppercase_tag_via_ascii_ci() {
    // R5 IMP regression: WHATWG DOM §4.2.6.2 mandates ASCII-CI tag
    // matching for HTML documents.  `<STYLE>` (raw
    // `create_element_ownerless_fixture` with uppercase) must surface a
    // `CSSStyleSheet` via `el.sheet` just like
    // lowercase `<style>` does.  Mirrors `tests_dom_collection.rs::
    // get_elements_by_tag_name_matches_uppercase_element_via_ascii_ci`.
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = build_doc_with_style(&mut dom, "div {}");
    // Inject a sibling `<STYLE>` (uppercase) element under <head>.
    let head = dom
        .first_child_with_tag(dom.first_child_with_tag(doc, "html").unwrap(), "head")
        .unwrap();
    let upper_style = dom.create_element_ownerless_fixture("STYLE", Attributes::default());
    let upper_text = dom.create_text_ownerless_fixture("p { color: red; }".to_string());
    assert!(dom.append_child(upper_style, upper_text));
    assert!(dom.append_child(head, upper_style));

    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    // getElementsByTagName('style') matches both lower + upper via ASCII-CI;
    // the second element is the uppercase one.  Verify its `.sheet` returns
    // a CSSStyleSheet (not null).
    let result = vm
        .eval(
            "var els = document.getElementsByTagName('style'); \
             (els[1].sheet !== null && typeof els[1].sheet === 'object') ? 'ok' : 'null';",
        )
        .unwrap();
    let JsValue::String(sid) = result else {
        panic!("expected string, got {result:?}")
    };
    let out = vm.inner.strings.get_utf8(sid);
    vm.unbind();
    assert_eq!(out, "ok");
}

#[test]
fn document_style_sheets_includes_uppercase_style_via_ascii_ci() {
    // R5 IMP regression: `document.styleSheets` walker must also match
    // `<STYLE>` (mixed-case) per WHATWG DOM §4.2.6.2.
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = build_doc_with_style(&mut dom, "div {}");
    let head = dom
        .first_child_with_tag(dom.first_child_with_tag(doc, "html").unwrap(), "head")
        .unwrap();
    let upper_style = dom.create_element_ownerless_fixture("STYLE", Attributes::default());
    let upper_text = dom.create_text_ownerless_fixture("p { color: red; }".to_string());
    assert!(dom.append_child(upper_style, upper_text));
    assert!(dom.append_child(head, upper_style));

    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    let result = vm.eval("String(document.styleSheets.length);").unwrap();
    let JsValue::String(sid) = result else {
        panic!("expected string, got {result:?}")
    };
    let out = vm.inner.strings.get_utf8(sid);
    vm.unbind();
    assert_eq!(out, "2");
}

#[test]
fn html_element_sheet_getter_foreign_receiver_throws() {
    // R7 IMP regression: WebIDL brand-check semantics — `<style>.sheet`
    // getter called with a non-HostObject receiver (`{}`) must throw
    // `TypeError`, mirroring PR-A's `HTMLElement.style` accessor.
    // Sibling Document accessors (`document.styleSheets`, `head`,
    // `body`) keep the safe-default-null convention; HTMLElement
    // accessors brand-check.
    let out = run_with_css(
        "div {}",
        "var s = document.getElementsByTagName('style')[0]; \
         var getter = Object.getOwnPropertyDescriptor( \
             Object.getPrototypeOf(s), 'sheet').get; \
         try { getter.call({}); 'no-throw'; } catch (e) { e.name; }",
    );
    assert_eq!(out, "TypeError");
}

#[test]
fn insert_rule_rejects_multi_rule_input() {
    // R8 IMP regression: CSSOM §6.4 specifies that `insertRule(text)`
    // must throw `SyntaxError` for input that contains more than one
    // rule.  The previous `parse_single_rule` used `parse_stylesheet`
    // which silently dropped invalid / at-rule content via CSS error
    // recovery, so `insertRule("@media screen {} div {}")` succeeded
    // when it should reject.  Strict variant rejects any input where
    // the StyleSheetParser yields anything other than exactly one
    // qualified rule.
    let out = run_with_css(
        "div {}",
        "var s = document.getElementsByTagName('style')[0]; \
         try { s.sheet.insertRule('@media screen { p {} } span {}', 0); 'no-throw'; } \
         catch (e) { e.name; }",
    );
    assert_eq!(out, "SyntaxError");
}

#[test]
fn insert_rule_rejects_unknown_at_rule_input() {
    let out = run_with_css(
        "div {}",
        "var s = document.getElementsByTagName('style')[0];
         try { s.sheet.insertRule('@unknown screen { p {} }', 0); 'no-throw'; }
         catch (e) { e.name; }",
    );
    assert_eq!(out, "SyntaxError");
}

#[test]
fn rule_selector_text_handles_brace_in_attribute_value() {
    // R7 MIN regression: `selectorText` previously used `split_once('{')`
    // which mis-sliced selectors containing `{` inside an attribute
    // value.  Parser now captures `selector_text` separately; the
    // attribute-string brace is preserved.
    let out = run_with_css(
        "[data-x=\"{\"] { color: red; }",
        "var s = document.getElementsByTagName('style')[0]; \
         s.sheet.cssRules[0].selectorText;",
    );
    assert!(out.contains("[data-x"), "actual: {out}");
    assert!(
        out.contains("\"{\"") || out.contains("'{'"),
        "actual: {out}"
    );
}

#[test]
fn document_style_sheets_non_host_receiver_returns_null() {
    // R2 IMP regression: when `require_receiver` returns `Ok(None)`
    // (the receiver isn't a HostObject — e.g. a plain `{}` after the
    // accessor is rebound, or any post-unbind retained wrapper), the
    // styleSheets getter must surface a safe-default `null` instead
    // of `TypeError`.  `styleSheets` is a DocumentOrShadowRoot
    // shared-interface receiver, not routed via `document_receiver`
    // (plan §7), so `{}` still gives null (unlike `head` / `body`,
    // which throw now).
    let out = run_with_css(
        "div {}",
        "var getter = Object.getOwnPropertyDescriptor(Object.getPrototypeOf(document), 'styleSheets').get; \
         try { var r = getter.call({}); (r === null) ? 'null' : 'not-null'; } \
         catch (e) { 'threw: ' + e.name; }",
    );
    assert_eq!(out, "null");
}

#[test]
fn document_style_sheets_unsupported_indices_fall_through_but_item_returns_null() {
    // Web IDL #LegacyPlatformObjectGetOwnProperty only calls the CSSOM
    // indexed getter for supported indices. item() remains nullable.
    let out = run_with_css(
        "div {}",
        "var list = document.styleSheets;
         var absent = list[5] === undefined;
         Object.getPrototypeOf(list)[5] = 'inherited';
         [absent, list[5], list.item(5) === null].join(',');",
    );
    assert_eq!(out, "true,inherited,true");
}

// --- accessor / IDL ------------------------------------------------------

#[test]
fn sheet_type_is_text_css() {
    let out = run_with_css(
        "div {}",
        "var s = document.getElementsByTagName('style')[0]; s.sheet.type;",
    );
    assert_eq!(out, "text/css");
}

#[test]
fn sheet_href_is_null_for_style_element() {
    let out = run_with_css(
        "div {}",
        "var s = document.getElementsByTagName('style')[0]; \
         (s.sheet.href === null) ? 'null' : 'not-null';",
    );
    assert_eq!(out, "null");
}

#[test]
fn sheet_owner_node_is_style_element() {
    let out = run_with_css(
        "div {}",
        "var s = document.getElementsByTagName('style')[0]; \
         (s.sheet.ownerNode === s) ? 'same' : 'different';",
    );
    assert_eq!(out, "same");
}

// --- <link rel="stylesheet"> (D-27 #11-link-stylesheet-loading) ----------

/// Build a document with a single `<link rel="stylesheet" href>` in
/// `<head>` carrying a `LinkStylesheet` component — emulating the loader
/// attaching the associated CSS style sheet after a successful fetch.
/// Returns `(document, link_entity)`.
fn build_doc_with_link(
    dom: &mut EcsDom,
    css: &str,
    href: &str,
) -> (elidex_ecs::Entity, elidex_ecs::Entity) {
    let doc = dom.create_document_root();
    let html = dom.create_element_ownerless_fixture("html", Attributes::default());
    let head = dom.create_element_ownerless_fixture("head", Attributes::default());
    let body = dom.create_element_ownerless_fixture("body", Attributes::default());
    let mut attrs = Attributes::default();
    attrs.set("rel", "stylesheet");
    attrs.set("href", href);
    let link = dom.create_element_ownerless_fixture("link", attrs);
    assert!(dom.append_child(head, link));
    assert!(dom.append_child(html, head));
    assert!(dom.append_child(html, body));
    assert!(dom.append_child(doc, html));
    dom.world_mut()
        .insert_one(
            link,
            LinkStylesheet {
                origin_clean: true,
                source: css.into(),
                href: href.to_string(),
                version: 1,
            },
        )
        .expect("attach LinkStylesheet");
    (doc, link)
}

fn run_with_link(css: &str, href: &str, script: &str) -> String {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let (doc, _link) = build_doc_with_link(&mut dom, css, href);
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    let result = vm.eval(script).unwrap();
    let out = match result {
        JsValue::String(sid) => vm.inner.strings.get_utf8(sid),
        JsValue::Number(n) => n.to_string(),
        JsValue::Boolean(b) => b.to_string(),
        JsValue::Null => "null".to_string(),
        JsValue::Undefined => "undefined".to_string(),
        _ => format!("{result:?}"),
    };
    vm.unbind();
    out
}

#[test]
fn loaded_link_sheet_is_css_style_sheet() {
    let out = run_with_link(
        "div { color: red; }",
        "https://example.com/a.css",
        "var l = document.getElementsByTagName('link')[0]; \
         (l.sheet !== null && typeof l.sheet === 'object') ? 'sheet' : 'no-sheet';",
    );
    assert_eq!(out, "sheet");
}

#[test]
fn link_sheet_identity_preserved() {
    let out = run_with_link(
        "div {}",
        "https://example.com/a.css",
        "var l = document.getElementsByTagName('link')[0]; \
         (l.sheet === l.sheet) ? 'same' : 'different';",
    );
    assert_eq!(out, "same");
}

#[test]
fn link_sheet_null_without_loaded_component() {
    // A `<link rel="stylesheet">` whose resource has NOT loaded (no
    // `LinkStylesheet` component) has no associated CSS style sheet —
    // `link.sheet` is null (HTML §4.6.8.23 / CSSOM §6.3.2 LinkStyle.sheet).
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let html = dom.create_element_ownerless_fixture("html", Attributes::default());
    let head = dom.create_element_ownerless_fixture("head", Attributes::default());
    let mut attrs = Attributes::default();
    attrs.set("rel", "stylesheet");
    attrs.set("href", "a.css");
    let link = dom.create_element_ownerless_fixture("link", attrs);
    assert!(dom.append_child(head, link));
    assert!(dom.append_child(html, head));
    assert!(dom.append_child(doc, html));

    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    let result = vm
        .eval(
            "var l = document.getElementsByTagName('link')[0]; \
             (l.sheet === null) ? 'null' : 'not-null';",
        )
        .unwrap();
    let JsValue::String(sid) = result else {
        panic!("expected string, got {result:?}")
    };
    let out = vm.inner.strings.get_utf8(sid);
    vm.unbind();
    assert_eq!(out, "null");
}

#[test]
fn link_sheet_href_returns_resolved_url() {
    let out = run_with_link(
        "div {}",
        "https://example.com/styles/main.css",
        "document.getElementsByTagName('link')[0].sheet.href;",
    );
    assert_eq!(out, "https://example.com/styles/main.css");
}

#[test]
fn link_sheet_owner_node_is_link() {
    let out = run_with_link(
        "div {}",
        "https://example.com/a.css",
        "var l = document.getElementsByTagName('link')[0]; \
         (l.sheet.ownerNode === l) ? 'same' : 'different';",
    );
    assert_eq!(out, "same");
}

#[test]
fn link_sheet_css_rules_parsed_from_component() {
    let out = run_with_link(
        "div { color: red; } p { color: blue; }",
        "https://example.com/a.css",
        "var s = document.getElementsByTagName('link')[0].sheet; \
         String(s.cssRules.length) + ':' + s.cssRules[0].selectorText;",
    );
    assert_eq!(out, "2:div");
}

#[test]
fn link_sheet_insert_and_delete_rule_round_trip() {
    // insertRule/deleteRule on a <link> sheet mutate the LinkStylesheet
    // component (no text node) and stay observable through cssRules.
    let out = run_with_link(
        "div { color: red; }",
        "https://example.com/a.css",
        "var s = document.getElementsByTagName('link')[0].sheet; \
         s.insertRule('p { color: blue; }', 1); \
         var afterInsert = s.cssRules.length; \
         s.deleteRule(0); \
         String(afterInsert) + ':' + s.cssRules.length + ':' + s.cssRules[0].selectorText;",
    );
    assert_eq!(out, "2:1:p");
}

#[test]
fn document_style_sheets_includes_loaded_link() {
    let out = run_with_link(
        "div {}",
        "https://example.com/a.css",
        "String(document.styleSheets.length);",
    );
    assert_eq!(out, "1");
}

#[test]
fn document_style_sheets_link_and_style_in_document_order() {
    // <link> precedes <style> in <head>; document.styleSheets must list
    // them in tree order (CSSOM §6.2): [0] = link, [1] = style.
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let html = dom.create_element_ownerless_fixture("html", Attributes::default());
    let head = dom.create_element_ownerless_fixture("head", Attributes::default());
    let mut attrs = Attributes::default();
    attrs.set("rel", "stylesheet");
    attrs.set("href", "https://example.com/a.css");
    let link = dom.create_element_ownerless_fixture("link", attrs);
    assert!(dom.append_child(head, link));
    let style = dom.create_element_ownerless_fixture("style", Attributes::default());
    let text = dom.create_text_ownerless_fixture("p {}".to_string());
    assert!(dom.append_child(style, text));
    assert!(dom.append_child(head, style));
    assert!(dom.append_child(html, head));
    assert!(dom.append_child(doc, html));
    dom.world_mut()
        .insert_one(
            link,
            LinkStylesheet {
                origin_clean: true,
                source: "div {}".into(),
                href: "https://example.com/a.css".to_string(),
                version: 1,
            },
        )
        .expect("attach LinkStylesheet");

    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    let result = vm
        .eval(
            "var ss = document.styleSheets; \
             String(ss.length) + ':' \
             + (ss[0].ownerNode.tagName.toLowerCase()) + ':' \
             + (ss[1].ownerNode.tagName.toLowerCase());",
        )
        .unwrap();
    let JsValue::String(sid) = result else {
        panic!("expected string, got {result:?}")
    };
    let out = vm.inner.strings.get_utf8(sid);
    vm.unbind();
    assert_eq!(out, "2:link:style");
}

#[test]
fn borrowed_array_reads_inherited_sheet_rule_and_style_indices() {
    let out = run_with_css(
        "div { color: red; }",
        r"
            function first(list) {
                var a=Object.create(list);
                Object.defineProperty(a,'length',{value:1});
                return [].slice.call(a)[0];
            }
            var sheet=first(document.styleSheets);
            var rule=first(sheet.cssRules);
            var inline=document.createElement('div').style;
            inline.setProperty('display','block');
            [sheet===document.styleSheets[0],rule===sheet.cssRules[0],
             first(rule.style),first(inline)].join(':');
        ",
    );
    assert_eq!(out, "true:true:color:display");
}

#[test]
fn legacy_own_css_lists_and_declarations() {
    let out = run_with_css(
        "div { color:red; }",
        r"
        const sheets=document.styleSheets,rules=sheets[0].cssRules;
        const style=rules[0].style,inline=document.createElement('div').style;
        inline.setProperty('color','red');
        [sheets,rules,style,inline].map(x=>{
          const d=Object.getOwnPropertyDescriptor(x,'0');
          let rejected=false;try{Object.freeze(x)}catch(e){rejected=e instanceof TypeError}
          return [Object.keys(x).join(),d.value===x[0],d.enumerable,d.writable,
             Object.isExtensible(x),rejected].join();
        }).join('|')
    ",
    );
    assert_eq!(out, ["0,true,true,false,true,true"; 4].join("|"));
}
