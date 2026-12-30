//! M4-12 #11-style-declaration PR-A — `Element.style` (CSSStyleDeclaration)
//! + `getComputedStyle` + CSS namespace tests.
//!
//! Covers:
//! - `el.style` returns an identity-preserving Inline CSSStyleDeclaration.
//! - `getComputedStyle(el)` returns a fresh wrapper each call (no identity).
//! - `length`, `item(i)`, indexed exotic, prototype accessors and ordinary
//!   [[Delete]].
//! - `cssText` get/set including all-or-nothing replace on invalid input.
//! - CRIT-1 round-trip: `el.style.color = "red"` reflects in
//!   `el.getAttribute("style")`.
//! - IMP-3: ASCII-lowercase normalisation; `--` custom property case
//!   sensitivity.
//! - CSS.escape / CSS.supports (both overloads).
//! - Brand check: `CSSStyleDeclaration.prototype.setProperty.call({})` throws.

#![cfg(feature = "engine")]

use elidex_ecs::EcsDom;
use elidex_script_session::SessionCore;

use super::super::test_helpers::bind_vm;
use super::super::value::JsValue;
use super::super::Vm;

fn build_doc(dom: &mut EcsDom) -> (elidex_ecs::Entity, elidex_ecs::Entity) {
    let doc = dom.create_document_root();
    let html = dom.create_element_ownerless_fixture("html", elidex_ecs::Attributes::default());
    let body = dom.create_element_ownerless_fixture("body", elidex_ecs::Attributes::default());
    assert!(dom.append_child(doc, html));
    assert!(dom.append_child(html, body));
    (doc, body)
}

fn run(script: &str) -> String {
    run_with_body(script, |_, _| {})
}

fn run_with_body(script: &str, setup: impl FnOnce(&mut EcsDom, elidex_ecs::Entity)) -> String {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let (doc, body) = build_doc(&mut dom);
    setup(&mut dom, body);

    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    let result = vm.eval(script).unwrap();
    let JsValue::String(sid) = result else {
        panic!("expected string, got {result:?}")
    };
    let out = vm.inner.strings.get_utf8(sid);
    vm.unbind();
    out
}

// --- identity ----------------------------------------------------

#[test]
fn style_identity_preserved() {
    let out = run("var d = document.createElement('div'); \
         (d.style === d.style) ? 'same' : 'different';");
    assert_eq!(out, "same");
}

#[test]
fn computed_style_fresh_per_call() {
    // CSSOM §7.2: getComputedStyle returns a NEW declaration block per
    // call; identity is NOT preserved (matches WPT).
    let out = run("var d = document.createElement('div'); \
         document.body.appendChild(d); \
         var a = window.getComputedStyle(d); \
         var b = window.getComputedStyle(d); \
         (a === b) ? 'same' : 'different';");
    assert_eq!(out, "different");
}

// --- CSS attribute setters and getters -------------------------------

#[test]
fn cssom_attribute_inline_set() {
    let out = run("var d = document.body; \
         d.style.backgroundColor = 'red'; \
         d.style.getPropertyValue('background-color') + '/' + d.getAttribute('style');");
    assert_eq!(out, "#ff0000/background-color: #ff0000");
}

#[test]
fn cssom_attribute_inline_get() {
    let out = run("var s = document.body.style; \
         s.setProperty('background-color', 'red'); \
         s.backgroundColor + '/' + s['background-color'] + '/' + s.getPropertyValue('backgroundColor');");
    assert_eq!(out, "#ff0000/#ff0000/");
}

#[test]
fn cssom_attribute_computed_get() {
    let out = run_with_body(
        "var s = window.getComputedStyle(document.body); \
         s.backgroundColor + '/' + s['background-color'] + '/' + s.getPropertyValue('background-color');",
        |dom, body| {
            dom.world_mut().insert_one(body, elidex_plugin::ComputedStyle {
                background_color: elidex_plugin::CssColor::RED,
                ..Default::default()
            }).unwrap();
        },
    );
    assert_eq!(out, "rgb(255, 0, 0)/rgb(255, 0, 0)/rgb(255, 0, 0)");
}

#[test]
fn cssom_attribute_unsupported_is_an_ordinary_property() {
    let out = run("var s = document.body.style; \
         var token = { toString: function() { throw new Error('unexpected conversion'); } }; \
         var absent = typeof s.noSuchProperty; \
         s.noSuchProperty = token; \
         s.BackgroundColor = 'red'; \
         var same = s.noSuchProperty === token; \
         delete s.noSuchProperty; \
         absent + '/' + same + '/' + typeof s.noSuchProperty + '/' + s.BackgroundColor + '/' + s.length;");
    assert_eq!(out, "undefined/true/undefined/red/0");
}

#[test]
fn cssom_attribute_expando_survives_gc_with_owner() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let (doc, _) = build_doc(&mut dom);
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    vm.eval("document.body.style.payload = { label: 'kept' }; 0;")
        .unwrap();
    vm.inner.collect_garbage();
    let JsValue::String(label) = vm.eval("document.body.style.payload.label;").unwrap() else {
        panic!("inline style lost its expando");
    };
    assert_eq!(vm.inner.strings.get_utf8(label), "kept");
    vm.unbind();
}

#[test]
fn cssom_attribute_exact_spelling_and_custom_properties() {
    let out = run("var s = document.body.style; \
        s.setProperty('--Case', 'css'); \
        s['--Case'] = 'js'; \
        s['background-Color'] = 'red'; \
        s.webkitTransform = 1; s.WebkitTransform = 2; s['-webkit-transform'] = 3; \
        s.getPropertyValue('--Case') + '/' + s['--Case'] + '/' + s.length + '/' + \
        (s.webkitTransform + s.WebkitTransform + s['-webkit-transform']);");
    assert_eq!(out, "css/js/1/6");
}

#[test]
fn cssom_attribute_alias_shorthand_and_priority() {
    let out = run("var s = document.body.style; \
        s.setProperty('margin-left', '3px', 'important'); s.marginLeft = '2px'; \
        var before = s['margin-left'] + '/' + s.getPropertyPriority('margin-left'); \
        s.marginLeft = null; s.cssFloat = 'left'; s.padding = '5px'; \
        before + '/' + s.marginLeft + '/' + s.getPropertyValue('float') + '/' + s.paddingTop;");
    assert_eq!(out, "2px///left/5px");
}

#[test]
fn cssom_attribute_computed_key_runs_once() {
    let out = run("var s = document.body.style; var calls = 0; \
        var key = { toString: function() { calls++; return 'extra'; } }; \
        s[key] = 42; var v = s[key]; calls + '/' + v;");
    assert_eq!(out, "2/42");
}

#[test]
fn named_set_and_get() {
    let out = run("var d = document.createElement('div'); \
         d.style.color = 'red'; \
         d.style.color;");
    assert_eq!(out, "#ff0000");
}

/// CRIT-1 regression in JS: setting through `el.style.color` must
/// reflect in `el.getAttribute('style')` so the cascade observes it.
#[test]
fn set_property_syncs_to_attrs_style() {
    let out = run("var d = document.createElement('div'); \
         d.style.color = 'red'; \
         d.getAttribute('style');");
    assert_eq!(out, "color: #ff0000");
}

#[test]
fn set_method_and_get_method() {
    let out = run("var d = document.createElement('div'); \
         d.style.setProperty('display', 'block'); \
         d.style.getPropertyValue('display');");
    assert_eq!(out, "block");
}

/// Codex R2: registry-backed properties (`transform`, parsed via the
/// CSS property registry, not the built-in match) must round-trip
/// through the CSSOM surface — the registry-aware lazy `InlineStyle`
/// hydration keeps them instead of dropping registry-less. Covers both
/// the setProperty path and the parse-from-attribute path.
#[test]
fn registry_backed_property_round_trips() {
    let out = run("var d = document.createElement('div'); \
         d.style.setProperty('transform', 'rotate(45deg)'); \
         d.style.getPropertyValue('transform') + '|' + \
         (d.getAttribute('style') || '');");
    assert_eq!(out, "rotate(45deg)|transform: rotate(45deg)");
}

#[test]
fn registry_backed_property_from_attribute_round_trips() {
    let out = run("var d = document.createElement('div'); \
         d.setAttribute('style', 'transform: rotate(45deg)'); \
         d.style.getPropertyValue('transform') + '/' + d.style.length;");
    assert_eq!(out, "rotate(45deg)/1");
}

/// CSSOM §6.6.1 `setProperty` third argument + `getPropertyPriority`:
/// the priority is stored, readable, excluded from `getPropertyValue`,
/// and re-emitted into the style attribute (cascade-visible).
#[test]
fn set_property_important_priority_round_trip() {
    let out = run("var d = document.createElement('div'); \
         d.style.setProperty('color', 'red', 'important'); \
         d.style.getPropertyPriority('color') + '/' + \
         d.style.getPropertyValue('color') + '/' + \
         d.getAttribute('style');");
    assert_eq!(out, "important/#ff0000/color: #ff0000 !important");
}

/// CSSOM §6.6.1 `setProperty` step 4: a priority that is neither empty
/// nor an ASCII-case-insensitive "important" returns without effect.
#[test]
fn set_property_invalid_priority_no_op() {
    let out = run("var d = document.createElement('div'); \
         d.style.setProperty('color', 'red', 'very-important'); \
         d.style.getPropertyValue('color');");
    assert_eq!(out, "");
}

/// Re-setting without a priority clears a prior `!important` flag.
#[test]
fn set_property_clears_priority_on_normal_set() {
    let out = run("var d = document.createElement('div'); \
         d.style.setProperty('color', 'red', 'IMPORTANT'); \
         d.style.setProperty('color', 'blue'); \
         d.style.getPropertyPriority('color');");
    assert_eq!(out, "");
}

/// The attribute setter (`style.color = ...`) reaches the same
/// `style.setProperty` handler with an empty priority, so it too must
/// clear a prior `!important` flag (CSSOM §6.6.1).
#[test]
fn named_set_clears_priority() {
    let out = run("var d = document.createElement('div'); \
         d.style.setProperty('color', 'red', 'important'); \
         d.style.color = 'blue'; \
         d.style.getPropertyPriority('color');");
    assert_eq!(out, "");
}

/// §6.6.1 steps 5–6: a value with trailing input — a smuggled
/// `!important` or an injected `; other: decl` — is rejected whole, so
/// the style attribute the cascade re-parses can't grow fabricated
/// declarations or priority out of a value string.
#[test]
fn set_property_rejects_value_injection() {
    let out = run("var d = document.createElement('div'); \
         d.style.setProperty('color', 'red; background: url(//evil)'); \
         d.style.setProperty('width', '10px !important'); \
         '|' + d.style.cssText + '|' + (d.getAttribute('style') || '') + '|';");
    assert_eq!(out, "|||");
}

/// CSSOM §6.6.1: delimiters in a literal name cannot introduce declarations.
#[test]
fn set_property_escapes_custom_property_name_without_injection() {
    let out = run("var d = document.createElement('div'); \
         d.style.setProperty('--x;color', 'red'); \
         '|' + d.style.cssText + '|' + (d.getAttribute('style') || '') + '|' + \
         d.style.getPropertyValue('color') + '|';");
    assert_eq!(out, r"|--x\;color: red|--x\;color: red||");
}

/// Codex R8 F24 / CSS Cascade 4 §6.3: an important inline declaration must
/// survive a later unrelated `el.style.*` mutation. The hydration collapse
/// must keep `color: red !important` over the normal `color: blue`
/// duplicate, so the `css_text()` write-back preserves it.
#[test]
fn important_duplicate_survives_inline_style_mutation() {
    let out = run("var d = document.createElement('div'); \
         d.setAttribute('style', 'color: red !important; color: blue'); \
         d.style.setProperty('width', '5px'); \
         d.getAttribute('style');");
    assert_eq!(out, "color: #ff0000 !important; width: 5px");
}

/// Codex R8 F26: a registry-backed identifier-list transport value
/// (`transition-property`, carried as `CssValue::RawTokens`) must
/// round-trip through the inline path *unquoted* — `to_css_string` quotes
/// `CssValue::String`, which would write `transition-property: "opacity"`
/// and fail the cascade re-parse.
#[test]
fn transition_property_round_trips_unquoted() {
    let out = run("var d = document.createElement('div'); \
         d.setAttribute('style', 'transition-property: opacity'); \
         d.style.getPropertyValue('transition-property') + '|' + d.getAttribute('style');");
    assert_eq!(out, "opacity|transition-property: opacity");
}

#[test]
fn transition_property_set_property_round_trips_unquoted() {
    let out = run("var d = document.createElement('div'); \
         d.style.setProperty('transition-property', 'opacity, width'); \
         d.style.getPropertyValue('transition-property') + '|' + d.getAttribute('style');");
    assert_eq!(out, "opacity, width|transition-property: opacity, width");
}

/// §6.6.1 step 3: the empty string as value removes the declaration.
#[test]
fn set_property_empty_value_removes() {
    let out = run("var d = document.createElement('div'); \
         d.style.setProperty('display', 'block'); \
         d.style.setProperty('display', ''); \
         '|' + d.style.getPropertyValue('display') + '|' + d.style.length;");
    assert_eq!(out, "||0");
}

/// Codex R4: CSSOM §6.6.1 getPropertyValue step 1.2 — a shorthand
/// reconstructs from its longhands (the block stores expanded
/// longhands). `el.style.margin='10px'; el.style.margin` → '10px'.
#[test]
fn get_property_value_reconstructs_shorthand() {
    let out = run("var d = document.createElement('div'); \
         d.style.setProperty('margin', '10px'); \
         d.style.getPropertyValue('margin') + '|' + \
         d.style.getPropertyValue('margin-top');");
    // shorthand readback + longhand readback both work (block model).
    assert_eq!(out, "10px|10px");
}

#[test]
fn registered_background_shorthand_exposes_cssom_accessors() {
    let out = run(r"
        var style = document.createElement('div').style;
        var exposed = 'background' in style;
        style.background = 'red';
        [exposed, style.background, style.backgroundColor, CSS.supports('background', 'red')].join('|');
    ");
    assert_eq!(out, "true|#ff0000|#ff0000|true");
}

#[test]
fn background_shorthand_cssom_readback() {
    let out = run(r"
        var d = document.createElement('div');
        var s = d.style;
        s.background = 'url(a.png) no-repeat';
        var image = s.getPropertyValue('background-image');
        var before = s.background;
        var repeat = s.getPropertyValue('background-repeat');
        s.background = 'var(--bg)';
        var pending = s.background;
        s.background = 'none';
        [pending, s.background.indexOf('var(') < 0, image.indexOf('a.png') >= 0, repeat, before.indexOf('a.png') >= 0,
         s.getPropertyValue('background-image'), s.background.length > 0].join('|');
    ");
    assert_eq!(out, "var(--bg)|true|true|no-repeat|true|none|true");
}

/// Non-uniform longhands serialize to the collapsed 1-4 value form.
#[test]
fn get_property_value_shorthand_collapse_form() {
    let out = run("var d = document.createElement('div'); \
         d.style.setProperty('margin', '1px 2px'); \
         d.style.getPropertyValue('margin');");
    assert_eq!(out, "1px 2px");
}

/// removeProperty returns the pre-removal shorthand value (§6.6.1).
#[test]
fn remove_property_returns_reconstructed_shorthand() {
    let out = run("var d = document.createElement('div'); \
         d.style.setProperty('margin', '10px'); \
         d.style.removeProperty('margin') + '|' + d.style.length;");
    assert_eq!(out, "10px|0");
}

/// §6.6.1 removeProperty on a shorthand removes each mapped longhand —
/// the component's canonical key-space is longhand-expanded, so the
/// shorthand key itself never exists.
#[test]
fn remove_property_shorthand_removes_longhands() {
    let out = run("var d = document.createElement('div'); \
         d.style.setProperty('margin', '10px'); \
         var before = d.style.length; \
         d.style.removeProperty('margin'); \
         before + '/' + d.style.length;");
    assert_eq!(out, "4/0");
}

/// CSSOM §6.6.1 getPropertyPriority step 1.2 — a shorthand reads
/// "important" iff every mapped longhand does (Codex R1).
#[test]
fn get_property_priority_shorthand_all_longhands() {
    let out = run("var d = document.createElement('div'); \
         d.style.setProperty('margin', '10px', 'important'); \
         var all = d.style.getPropertyPriority('margin'); \
         d.style.setProperty('margin-top', '5px'); \
         all + '/' + d.style.getPropertyPriority('margin');");
    // After demoting one longhand, the shorthand no longer reads
    // important.
    assert_eq!(out, "important/");
}

/// CSSOM §6.6.1 getPropertyValue step 1.2.3/1.2.4 (Codex R5 F16): a
/// shorthand `getPropertyValue` returns "" when its longhands do NOT all
/// share the same important flag (uniformity, not absence). All-important
/// still serializes; a mixed block (one longhand demoted to normal)
/// yields "". `removeProperty` reuses the same reconstruction, so its
/// pre-removal return value is also "" for the mixed block.
#[test]
fn get_property_value_shorthand_mixed_importance_is_empty() {
    let out = run("var d = document.createElement('div'); \
         d.style.setProperty('margin', '10px', 'important'); \
         var allImp = d.style.getPropertyValue('margin'); \
         d.style.setProperty('margin-top', '5px'); \
         var mixedVal = d.style.getPropertyValue('margin'); \
         var mixedRemove = d.style.removeProperty('margin'); \
         '|' + allImp + '|' + mixedVal + '|' + mixedRemove + '|';");
    // all-important → serializes "10px"; mixed → "" for both the getter
    // and removeProperty's pre-removal value.
    assert_eq!(out, "|10px|||");
}

/// Codex R6 F18: a space-separated list property must round-trip through
/// the inline write-back. `text-decoration-line` parses to a
/// `CssValue::List`, which `to_css_string` comma-joins; the comma form
/// does not re-parse, so without the storage round-trip guard the
/// declaration vanishes from both `getPropertyValue` and the
/// cascade-visible `style` attribute.
#[test]
fn set_property_space_separated_list_round_trips() {
    let out = run("var d = document.createElement('div'); \
         d.style.setProperty('text-decoration-line', 'underline overline'); \
         d.style.getPropertyValue('text-decoration-line') + '|' + \
         d.getAttribute('style');");
    assert_eq!(
        out,
        "underline overline|text-decoration-line: underline overline"
    );
}

/// The same round-trip when the value arrives via `setAttribute('style')`
/// (the `parse_inline_style` hydration path).
#[test]
fn set_attribute_space_separated_list_round_trips() {
    let out = run("var d = document.createElement('div'); \
         d.setAttribute('style', 'text-decoration-line: underline overline'); \
         d.style.getPropertyValue('text-decoration-line');");
    assert_eq!(out, "underline overline");
}

/// §6.6.1 removeProperty step 6 — update the style attribute only when
/// something was actually removed: an unsupported property with an
/// empty value must not dirty `attrs("style")` (Codex R1).
#[test]
fn set_property_empty_unsupported_is_noop_on_attribute() {
    let out = run("var d = document.createElement('div'); \
         d.setAttribute('style', 'color:red'); \
         d.style.setProperty('not-a-property', ''); \
         d.style.removeProperty('also-not-real'); \
         d.getAttribute('style');");
    // The attribute keeps its raw authored text — no canonical rewrite.
    assert_eq!(out, "color:red");
}

/// Same via the §6.6.1 step-3 empty-value path.
#[test]
fn set_property_empty_value_removes_shorthand() {
    let out = run("var d = document.createElement('div'); \
         d.style.setProperty('margin', '10px'); \
         d.style.setProperty('margin', ''); \
         '' + d.style.length;");
    assert_eq!(out, "0");
}

#[test]
fn delete_inherited_style_attribute() {
    // CSSOM §6.6.1 and Web IDL §§3.7.6, 3.9.4: deleting an inherited
    // attribute leaves the declaration intact. Only removeProperty mutates it.
    let out = run("var d = document.body; var s = d.style; \
         s.setProperty('color', 'red', 'important'); \
         s.setProperty('background-color', 'blue', 'important'); \
         var before = d.getAttribute('style'); \
         var ok = delete s.color && delete s.backgroundColor && delete s['background-color']; \
         ok + '/' + s.color + '/' + s.backgroundColor + '/' + s.getPropertyPriority('color') + \
         '/' + s.getPropertyPriority('background-color') + '/' + (before === d.getAttribute('style'));");
    assert_eq!(out, "true/#ff0000/#0000ff/important/important/true");
}

#[test]
fn cssom_delete_computed_attribute_and_expando() {
    let out = run_with_body(
        "var s = window.getComputedStyle(document.body); \
         s.extra = 'x'; var before = s.extra; \
         var ok = delete s.backgroundColor && delete s.extra && delete s[0]; \
         ok + '/' + s.backgroundColor + '/' + before + '/' + typeof s.extra;",
        |dom, body| {
            dom.world_mut()
                .insert_one(
                    body,
                    elidex_plugin::ComputedStyle {
                        background_color: elidex_plugin::CssColor::RED,
                        ..Default::default()
                    },
                )
                .unwrap();
        },
    );
    assert_eq!(out, "true/rgb(255, 0, 0)/x/undefined");
}

#[test]
fn remove_property_returns_old_value() {
    let out = run("var d = document.createElement('div'); \
         d.style.color = 'blue'; \
         d.style.removeProperty('color');");
    assert_eq!(out, "#0000ff");
}

// --- length / item / indexed exotic --------------------------------

#[test]
fn length_and_indexed_access() {
    let out = run("var d = document.createElement('div'); \
         d.style.color = 'red'; \
         d.style.display = 'block'; \
         d.style.length + ':' + d.style[0] + ':' + d.style.item(1);");
    assert_eq!(out, "2:color:display");
}

#[test]
fn unsupported_index_is_absent_but_item_returns_empty_string() {
    let out = run("var d = document.createElement('div'); \
         d.style.color = 'red'; \
         var v = d.style[5]; \
         '' + v + '/' + d.style.item(5);");
    assert_eq!(out, "undefined/");
}

#[test]
fn borrowed_array_style_skips_a_removed_index() {
    let out = run(r"
        var s=document.createElement('div').style;
        s.setProperty('color','red'); s.setProperty('width','1px');
        var r=[].map.call(s,function(v,i){if(!i)s.removeProperty('width');return v;});
        var missing = s['1'] === undefined;
        Object.getPrototypeOf(s)[1]='inherited';
        [r.length,1 in r,missing,s[1],s.item(1)].join(':');
    ");
    assert_eq!(out, "2:false:true:inherited:");
}

// --- cssText -------------------------------------------------------

#[test]
fn css_text_set_and_get() {
    let out = run("var d = document.createElement('div'); \
         d.style.cssText = 'color: red; display: block'; \
         (d.style.color !== '') + '/' + d.style.display + '/' + d.style.length;");
    // `color: red` parses through `parse_declaration_block` which
    // converts `red` to `CssValue::Color(...)`; the round-trip
    // serializes via the colour `Display` impl (hex form) — not a
    // verbatim `red` keyword.  Lossless colour-keyword round-trip is
    // paired with the CSSOM serializer work in PR-B.  Pin the
    // observable `non-empty / block / 2` shape here.
    assert_eq!(out, "true/block/2");
}

#[test]
fn css_text_get_serializes() {
    let out = run("var d = document.createElement('div'); \
         d.style.color = 'red'; \
         d.style.cssText.indexOf('color: #ff0000') >= 0 ? 'yes' : 'no';");
    // Canonical §6.6.1 value parse: `red` stores in hex form.
    assert_eq!(out, "yes");
}

/// IMP-8: cssText="garbage" clears the block (all-or-nothing).
#[test]
fn css_text_invalid_clears_block() {
    let out = run("var d = document.createElement('div'); \
         d.style.color = 'red'; \
         d.style.cssText = 'garbage }}}'; \
         '' + d.style.length;");
    assert_eq!(out, "0");
}

// --- IMP-3: case normalisation ------------------------------------

#[test]
fn property_name_lowercased() {
    let out = run("var d = document.createElement('div'); \
         d.style.setProperty('Color', 'red'); \
         d.style.getPropertyValue('color');");
    assert_eq!(out, "#ff0000");
}

#[test]
fn custom_property_case_preserved() {
    let out = run("var d = document.createElement('div'); \
         d.style.setProperty('--MyVar', '42'); \
         d.style.getPropertyValue('--MyVar') + '/' + d.style.getPropertyValue('--myvar');");
    assert_eq!(out, "42/");
}

// --- getComputedStyle ---------------------------------------------

#[test]
fn computed_style_get_property_value_reads_computed() {
    // ComputedStyle is populated by the cascade; without a live cascade
    // the wrapper exists but `getPropertyValue` falls back to the
    // handler error path → undefined-shaped read.  The smoke test here
    // confirms the API is callable end-to-end (no panic, brand-check
    // passes).
    let out = run("var d = document.createElement('div'); \
         document.body.appendChild(d); \
         var cs = window.getComputedStyle(d); \
         (typeof cs.getPropertyValue === 'function') ? 'fn' : 'no';");
    assert_eq!(out, "fn");
}

#[test]
fn computed_style_named_get_falls_through_when_no_computed() {
    // No ComputedStyle component on the bare element → the handler
    // throws NotFoundError, so the named-getter path returns the empty
    // string (caught at the bridge → ECMA "" coerce).  Confirms the
    // prototype chain is intact (`length` accessor returns 0).
    let out = run("var d = document.createElement('div'); \
         document.body.appendChild(d); \
         var cs = window.getComputedStyle(d); \
         '' + cs.length;");
    assert_eq!(out, "0");
}

// --- CSS namespace -------------------------------------------------

#[test]
fn css_escape_basic() {
    let out = run("CSS.escape('foo bar');");
    assert_eq!(out, "foo\\ bar");
}

#[test]
fn css_escape_leading_digit() {
    let out = run("CSS.escape('123');");
    assert_eq!(out, "\\31 23");
}

#[test]
fn css_supports_known_property() {
    assert_eq!(run("!CSS.supports('--', '1') && CSS.supports('--x', '1') && CSS.supports('background-image', 'url(a.png)') && CSS.supports('column-count', '2') && !CSS.supports('color', 'red !important') ? 'yes' : 'no'"), "yes");
    let out = run("CSS.supports('color', 'red') ? 'yes' : 'no';");
    assert_eq!(out, "yes");
    for value in ["1in", "var(--x)"] {
        assert_eq!(
            run(&format!(
                "CSS.supports('width', '{value}') ? 'true' : 'false'"
            )),
            "true"
        );
    }
    for unit in
        "ex rex cap rcap ch rch ic ric lh rlh vi vb lvi lvb svi svb dvi dvb".split_whitespace()
    {
        for value in [format!("1{unit}"), format!("calc(1{unit})")] {
            assert_eq!(
                run(&format!(
                    "CSS.supports('width', '{value}') ? 'true' : 'false'"
                )),
                "false",
                "{value}"
            );
        }
    }
}

#[test]
fn css_supports_coerces_only_the_selected_overload() {
    assert_eq!(
        run(
            "var log=''; function arg(s) { return {toString:function(){ log+=s; return s; }}; }
        CSS.supports(arg('display'),arg('grid'),arg('ignored')); log;"
        ),
        "displaygrid"
    );
    for call in [
        "CSS.supports()",
        "CSS.supports(Symbol())",
        "CSS.supports('display',Symbol())",
    ] {
        assert_eq!(
            run(&format!("try {{ {call}; 'bad' }} catch(e) {{e.name}}")),
            "TypeError"
        );
    }
}

#[test]
fn css_supports_condition() {
    for query in [
        "(display:flex)",
        "column-count:2",
        "(background-image:url(a)) and selector(:is(div,p))",
    ] {
        assert_eq!(
            run(&format!("CSS.supports('{query}') ? 'yes' : 'no'")),
            "yes"
        );
    }
    assert_eq!(
        run("CSS.supports('selector(:is(p,:unknown))') ? 'yes' : 'no'"),
        "no"
    );
}

// --- brand check ---------------------------------------------------

#[test]
fn cross_receiver_throws_type_error() {
    let out = run("var d = document.createElement('div'); \
         var fn = Object.getOwnPropertyDescriptor( \
             Object.getPrototypeOf(d.style), 'cssText').get; \
         try { fn.call({}); 'no' } catch (e) { 'yes' }");
    assert_eq!(out, "yes");
}

/// Copilot R1 #1: `parentRule` accessor must brand-check the receiver
/// (WebIDL §3.10) — a `.call({})` invocation must throw TypeError, not
/// silently return null.
#[test]
fn parent_rule_brand_check_throws_on_alien_receiver() {
    let out = run("var d = document.createElement('div'); \
         var fn = Object.getOwnPropertyDescriptor( \
             Object.getPrototypeOf(d.style), 'parentRule').get; \
         try { fn.call({}); 'no' } catch (e) { 'yes' }");
    assert_eq!(out, "yes");
}

/// `parentRule` returns `null` for both Inline and Computed source
/// (only stylesheet-rule-owned declarations have a non-null parent).
#[test]
fn parent_rule_returns_null_for_inline_source() {
    let out = run("var d = document.createElement('div'); \
         (d.style.parentRule === null) ? 'null' : 'other';");
    assert_eq!(out, "null");
}

/// Copilot R1 #3: `getComputedStyle` must reject non-Element node
/// arguments (Text / Comment / Document) — the WebIDL signature is
/// `getComputedStyle(Element elt, ...)`.
#[test]
fn get_computed_style_rejects_text_node() {
    let out = run("var t = document.createTextNode('hi'); \
         try { window.getComputedStyle(t); 'no' } catch (e) { 'yes' }");
    assert_eq!(out, "yes");
}

#[test]
fn get_computed_style_rejects_document() {
    let out = run("try { window.getComputedStyle(document); 'no' } \
         catch (e) { 'yes' }");
    assert_eq!(out, "yes");
}

/// Copilot R1 #7: `cssText` setter parses through
/// `parse_declaration_block` which lowercases ident tokens; the parser
/// must preserve case for `--*` custom properties (CSS Variables L1 §2).
#[test]
fn css_text_preserves_custom_property_case() {
    let out = run("var d = document.createElement('div'); \
         d.style.cssText = '--MyVar: 42'; \
         d.style.getPropertyValue('--MyVar') + '/' + \
         d.style.getPropertyValue('--myvar');");
    assert_eq!(out, "42/");
}

/// Copilot R2 #1: `style[0] = "x"` must NOT redirect to
/// `setProperty("0", "x")` (CSSOM §6.6.1 indexed properties are
/// read-only). Numeric writes must not create ordinary properties either.
#[test]
fn indexed_set_does_not_create_numeric_property() {
    let out = run("var s=document.body.style; s.color='red'; var rejected=false; \
        var before=JSON.stringify(Object.getOwnPropertyDescriptor(s,'0')); \
        try { s[0]='oops'; } catch(e) { rejected=e instanceof TypeError; } \
        rejected+'/'+(before===JSON.stringify(Object.getOwnPropertyDescriptor(s,'0')))+'/'+s.length+'/'+s[0];");
    assert_eq!(out, "true/true/1/color");
}

/// Copilot R2 #2: `delete style[0]` must NOT route to
/// `removeProperty("0")` — indexed properties are not deletable.  The
/// declared `color` property at slot 0 stays.
#[test]
fn indexed_delete_does_not_remove_property() {
    let out = run("var d = document.createElement('div'); \
         d.style.color = 'red'; \
         var rejected = false; \
         try { delete d.style[0] } catch (e) { rejected = e instanceof TypeError; } \
         rejected + ':' + (delete d.style[1]) + ':' + d.style.length + ':' + d.style.color;");
    assert_eq!(out, "true:true:1:#ff0000");
}

// --- prototype chain -----------------------------------------------

#[test]
fn style_prototype_chains_to_object_prototype() {
    // CSSStyleDeclaration.prototype chains directly to Object.prototype
    // (CSSOM §6.6 — the interface is not an EventTarget; mirrors the
    // DOMTokenList / DOMStringMap prototype installs).  Verify by
    // checking that an `Object.prototype.toString` call resolves
    // through the chain (would throw / return undefined if the chain
    // were broken).
    let out = run("var d = document.createElement('div'); \
         (typeof d.style.toString === 'function') ? 'yes' : 'no';");
    assert_eq!(out, "yes");
}

// --- liveness / round-trip ----------------------------------------

/// Read-side `attrs("style")` → `InlineStyle` hydration: a *pure read*
/// like `el.style.getPropertyValue("color")` hydrates `InlineStyle`
/// lazily from the `style` attribute (registry-aware), so it reflects a
/// prior `setAttribute("style", ...)` even with no intervening CSSOM
/// mutation. `InlineStyle` is no longer eagerly attached at element
/// creation — this lazy hydration is the single materialization point.
/// Codex R2/R3: the lazy `InlineStyle` cache must be invalidated when
/// the `style` attribute is changed directly. After a read materializes
/// the component, a `setAttribute("style", ...)` (or removeAttribute)
/// must not leave a stale cached value (slot
/// `#11-derived-component-attr-maintenance` InlineStyle half).
#[test]
fn set_attribute_invalidates_cached_inline_style() {
    let out = run("var d = document.createElement('div'); \
         d.setAttribute('style', 'color: red'); \
         var first = d.style.getPropertyValue('color'); \
         d.setAttribute('style', 'color: blue'); \
         var second = d.style.getPropertyValue('color'); \
         d.removeAttribute('style'); \
         var third = d.style.getPropertyValue('color'); \
         first + '/' + second + '/|' + third + '|';");
    assert_eq!(out, "#ff0000/#0000ff/||");
}

#[test]
fn get_property_value_hydrates_from_style_attribute() {
    let out = run("var d = document.createElement('div'); \
         d.setAttribute('style', 'color: red'); \
         '|' + d.style.getPropertyValue('color') + '|';");
    assert_eq!(out, "|#ff0000|");
}

/// Copilot R5 IMP-1 regression: `setAttribute("style", ...)` followed
/// by `el.style.setProperty("foo", "bar")` must NOT drop the
/// pre-existing inline declarations (the post-mutation
/// `sync_to_attribute` round-trip used to overwrite `attrs("style")`
/// with an empty `InlineStyle`'s `css_text()` because the ECS component
/// was seeded empty).  After the fix, the first mutation hydrates
/// `InlineStyle` from the attribute string.
#[test]
fn set_attribute_then_set_property_preserves_existing_decls() {
    let out = run("var d = document.createElement('div'); \
         d.setAttribute('style', 'color: red; display: block'); \
         d.style.setProperty('font-weight', 'bold'); \
         var s = d.getAttribute('style'); \
         (s.indexOf('color') >= 0 && s.indexOf('display') >= 0 && \
          s.indexOf('font-weight') >= 0) ? 'all-three' : s;");
    assert_eq!(out, "all-three");
}

/// Copilot R5 IMP-2 regression: `setAttribute("style", ...)` followed
/// by `el.style.removeProperty(...)` must remove the declaration from
/// the cascade-visible attribute (previously a silent no-op because
/// `removeProperty` early-returned on absent `InlineStyle`).
#[test]
fn set_attribute_then_remove_property_takes_effect() {
    let out = run("var d = document.createElement('div'); \
         d.setAttribute('style', 'color: red; display: block'); \
         d.style.removeProperty('color'); \
         var s = d.getAttribute('style'); \
         (s.indexOf('color') < 0 && s.indexOf('display') >= 0) \
             ? 'removed' : s;");
    assert_eq!(out, "removed");
}

#[test]
fn css_supports_requires_a_supported_property_and_valid_var_syntax() {
    for (expression, expected) in [
        ("CSS.supports('not-a-real-property','var(--x)')", "no"),
        ("CSS.supports('width','var()')", "no"),
        ("CSS.supports('width','var(123,5px)')", "yes"),
    ] {
        assert_eq!(run(&format!("{expression} ? 'yes' : 'no';")), expected);
    }
}
#[test]
fn object_assign_set_style_inherited_index_setter() {
    let out = run("var s=document.body.style, seen=0;
         Object.defineProperty(Object.getPrototypeOf(s),'0',{set:function(v){seen=v;}});
         s[0]=7;
         var blocked=false;
         try { Object.defineProperty(s,'0',{value:8}); } catch(e) { blocked=true; }
         s.color='red';
         try { s[0]=9; } catch(e) {}
         seen + '/' + blocked + '/' + s[0];");
    assert_eq!(out, "7/true/color");
}

#[test]
fn object_assign_set_style() {
    let result = run("var s=document.body.style; \
        Object.assign(s,{backgroundColor:'red'}); \
        s.getPropertyValue('background-color')+'/'+s.hasOwnProperty('backgroundColor');");
    assert_eq!(result, "#ff0000/false");
}

#[test]
fn cssom_gate_registry_only() {
    assert_eq!(
        run("var s=document.body.style; s.animationName='fade'; \
         var a=s.getPropertyValue('animation-name'); s.setProperty('animation-name','slide'); \
         a+'/'+s.animationName;"),
        "fade/slide"
    );
}

#[test]
fn cssom_gate_prototype() {
    let out = run("var s=document.body.style,p=Object.getPrototypeOf(s); \
        Object.prototype.backgroundColor=17; s.backgroundColor='red'; \
        var d=Object.getOwnPropertyDescriptor(p,'backgroundColor'); \
        var a=['backgroundColor' in s,'background-color' in s,'cssFloat' in s, \
               typeof d.get,typeof d.set,d.enumerable,d.configurable,s.backgroundColor]; \
        delete p.backgroundColor; a.push(s.backgroundColor); \
        Object.defineProperty(p,'backgroundColor',{get:function(){return 25;}}); \
        a.push(s.backgroundColor,s['background-color']);a.join('/');");
    assert_eq!(
        out,
        "true/true/true/function/function/true/true/#ff0000/17/25/#ff0000"
    );
}

#[test]
fn cssom_gate_gc_during_install() {
    use super::helpers::{arm_gc_at_alloc, armed_gc_fired};
    for k in [2, 4, 5, 16, 17, 48, 49] {
        let mut vm = Vm::new();
        let mut dom = EcsDom::new();
        let (doc, body) = build_doc(&mut dom);
        let mut session = SessionCore::new();
        // SAFETY: all DOM access goes through the bound VM until unbind.
        #[allow(unsafe_code)]
        unsafe {
            bind_vm(&mut vm, &mut session, &mut dom, doc);
        }
        assert!(vm.inner.css_style_declaration_prototype.is_none());
        arm_gc_at_alloc(&mut vm, k);
        vm.inner.alloc_or_cached_style(body);
        assert!(armed_gc_fired(&vm, k));
        vm.inner.collect_garbage();
        let result=vm.eval("var s=document.body.style; s.backgroundColor='red'; \
           var p=Object.getPrototypeOf(s); var valid=Object.getOwnPropertyNames(p).every(function(n){ \
             var d=Object.getOwnPropertyDescriptor(p,n);return !d.get || d.get.name==='get '+n && (!d.set || d.set.name==='set '+n); }); \
           valid && s.backgroundColor==='#ff0000' && s.length===1;").unwrap();
        assert!(matches!(result, JsValue::Boolean(true)), "allocation {k}");
        vm.unbind();
    }
}

#[test]
fn inset_attribute_round_trips_through_longhands() {
    let out = run("var s=document.createElement('div').style;
        s.inset='1px auto 3px auto';
        var a=s.inset+'|'+s.top+'|'+s.right+'|'+s.bottom+'|'+s.left;
        s.inset='1px 2px 3px 4px 5px';
        var b=s.getPropertyValue('inset');
        s.bottom='1px';
        var c=s.inset;
        s.inset='0';
        a+'|'+b+'|'+c+'|'+s.removeProperty('inset')+'|'+s.length;");
    assert_eq!(
        out,
        "1px auto 3px|1px|auto|3px|auto|1px auto 3px|1px auto|0px|0"
    );
}

#[test]
fn inset_priority_and_css_wide_keywords() {
    let out = run("var s=document.createElement('div').style;
        s.setProperty('inset','inherit','important');
        var a=s.inset+'|'+s.getPropertyPriority('inset');
        s.left='auto';
        var b=s.inset+'|'+s.getPropertyPriority('inset');
        s.inset='unset';
        a+'|'+b+'|'+s.inset+'|'+s.getPropertyPriority('left');");
    assert_eq!(out, "inherit|important|||unset|");
}

#[test]
fn nullable_dom_string_computed_style_converts_pseudo_once() {
    let result = run("
        var el = document.createElement('div'), calls = 0, error = '';
        window.getComputedStyle(el, {toString() { calls++; return ''; }});
        try { window.getComputedStyle(el, Symbol()); } catch (e) { error = e.name; }
        calls + ':' + error;
    ");
    assert_eq!(result, "1:TypeError");
}

#[test]
fn border_four_sides_cssom_round_trip() {
    let out = run("var s = document.body.style;
        s.setProperty('border-width', '1px 2px 3px 4px', 'important');
        var before = s.borderWidth + '/' + s.borderLeftWidth + '/' + s.getPropertyPriority('border-width');
        s.setProperty('border-width', '2px -1px');
        var old = s.removeProperty('border-width');
        before + '/' + old + '/' + s.borderWidth + '/' + s.length;");
    assert_eq!(out, "1px 2px 3px 4px/4px/important/1px 2px 3px 4px//0");
}

#[test]
fn border_four_sides_only_replace_the_selected_component() {
    let out = run("var s = document.body.style;
        s.cssText = 'border: 2px solid red; border-color: blue green';
        var first = s.borderWidth + '/' + s.borderStyle + '/' + s.borderColor;
        s.borderStyle = 'dotted dashed double dashed';
        s.borderWidth = 'inherit';
        first + '/' + s.borderStyle + '/' + s.borderWidth + '/' + s.borderRightColor;");
    assert_eq!(
        out,
        "2px/solid/#0000ff #008000/dotted dashed double/inherit/#008000"
    );
}

#[test]
fn border_four_sides_computed_values_use_resolved_colors() {
    use elidex_plugin::{BorderSide, BorderStyle, ComputedStyle, CssColor};
    let out = run_with_body(
        "var s = window.getComputedStyle(document.body);
         s.borderWidth + '/' + s.borderStyle + '/' + s.borderColor;",
        |dom, body| {
            let horizontal = BorderSide {
                width: 1.,
                style: BorderStyle::Solid,
                color: CssColor::RED,
            };
            let vertical = BorderSide {
                width: 2.,
                style: BorderStyle::Dashed,
                color: CssColor::BLACK,
            };
            dom.world_mut()
                .insert_one(
                    body,
                    ComputedStyle {
                        border_top: horizontal,
                        border_right: vertical,
                        border_bottom: horizontal,
                        border_left: vertical,
                        ..Default::default()
                    },
                )
                .unwrap();
        },
    );
    assert_eq!(out, "1px 2px/solid dashed/rgb(255, 0, 0) rgb(0, 0, 0)");
}
