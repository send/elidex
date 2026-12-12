//! B2-Slice-2 — end-to-end `MutationObserver` integration for the
//! **reflected IDL setters** (`el.id` / `el.className` / `el.hidden` /
//! `input.type` / `input.defaultValue` / `input.value` default-mode),
//! `classList` / `dataset` / `style` / hyperlink `href`, driven by REAL JS
//! mutations.
//!
//! These now route through the record-producing `apply_set_attribute` /
//! `apply_remove_attribute` primitives (`elidex-script-session`) — the host
//! `attr_set` / `attr_remove` shims (reflected setters, Part A) and the four
//! engine-independent dom-api write helpers (`set_token_string` /
//! `DatasetSet`+`DatasetDelete` / `sync_to_attribute` / `write_href_attr`,
//! Part B) all converge on the single seam, so every content-attribute write
//! emits one DOM §4.9 "handle attribute changes" step-1 "attributes" record
//! regardless of which IDL surface drove it.
//!
//! Mirrors the Slice-1 [`super::attributes`] harness (same `globalThis.records`
//! capture idiom, same `attributeOldValue` / `attributeFilter` gating). The
//! `input.value` value-mode exclusion (I1) is the load-bearing negative
//! control: a value-mode `value` write is a live-value mutation, NOT a
//! content-attribute write, so it must fire NO record.

use elidex_ecs::EcsDom;
use elidex_script_session::SessionCore;

use super::super::super::value::JsValue;
use super::super::super::Vm;
use super::setup_with_root;

// ===========================================================================
// Reflected string / bool / long IDL setters (Part A — host shims)
// ===========================================================================

/// `el.id = "x"` fires one `attributes` record with `attributeName === 'id'`.
#[test]
fn reflected_id_setter_fires_attributes_record() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let (_doc, _root) = setup_with_root(&mut vm, &mut session, &mut dom);

    vm.eval(
        "globalThis.records = null; \
         var mo = new MutationObserver(function(r){ globalThis.records = r; }); \
         mo.observe(root, {attributes:true, attributeOldValue:true}); \
         root.id = 'x';",
    )
    .unwrap();

    assert_eq!(vm.eval("records.length").unwrap(), JsValue::Number(1.0));
    assert_eq!(
        vm.eval("records[0].type === 'attributes' && records[0].attributeName === 'id'")
            .unwrap(),
        JsValue::Boolean(true)
    );
    assert_eq!(
        vm.eval("records[0].oldValue === null").unwrap(),
        JsValue::Boolean(true),
        "a newly-set id has null oldValue"
    );
    assert_eq!(
        vm.eval("root.getAttribute('id') === 'x'").unwrap(),
        JsValue::Boolean(true)
    );
    vm.unbind();
}

/// `el.className = "a b"` fires one record with `attributeName === 'class'`.
#[test]
fn reflected_class_name_setter_fires_attributes_record() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let (_doc, _root) = setup_with_root(&mut vm, &mut session, &mut dom);

    vm.eval(
        "globalThis.records = null; \
         var mo = new MutationObserver(function(r){ globalThis.records = r; }); \
         mo.observe(root, {attributes:true}); \
         root.className = 'a b';",
    )
    .unwrap();

    assert_eq!(vm.eval("records.length").unwrap(), JsValue::Number(1.0));
    assert_eq!(
        vm.eval("records[0].attributeName === 'class'").unwrap(),
        JsValue::Boolean(true)
    );
    assert_eq!(
        vm.eval("root.getAttribute('class') === 'a b'").unwrap(),
        JsValue::Boolean(true)
    );
    vm.unbind();
}

/// `el.hidden = true` (set) then `el.hidden = false` (remove) — the boolean
/// reflected setter fires one record on set (via `attr_set`) and one on remove
/// (via `attr_remove`).
#[test]
fn reflected_hidden_bool_setter_set_then_remove_fires_records() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let (_doc, _root) = setup_with_root(&mut vm, &mut session, &mut dom);

    vm.eval(
        "globalThis.count = 0; globalThis.last = null; \
         var mo = new MutationObserver(function(r){ globalThis.count += r.length; globalThis.last = r; }); \
         mo.observe(root, {attributes:true}); \
         root.hidden = true;",
    )
    .unwrap();
    assert_eq!(vm.eval("count").unwrap(), JsValue::Number(1.0));
    assert_eq!(
        vm.eval("last[0].attributeName === 'hidden'").unwrap(),
        JsValue::Boolean(true)
    );
    assert_eq!(
        vm.eval("root.hasAttribute('hidden')").unwrap(),
        JsValue::Boolean(true)
    );

    vm.eval("root.hidden = false;").unwrap();
    assert_eq!(
        vm.eval("count").unwrap(),
        JsValue::Number(2.0),
        "hidden=false removes the attribute and fires a second record"
    );
    assert_eq!(
        vm.eval("last[0].attributeName === 'hidden'").unwrap(),
        JsValue::Boolean(true)
    );
    assert_eq!(
        vm.eval("root.hasAttribute('hidden')").unwrap(),
        JsValue::Boolean(false)
    );
    vm.unbind();
}

/// `el.hidden = false` when `hidden` is ALREADY absent performs no mutation, so
/// it fires NO record (I11 — `apply_remove_attribute` of absent → `None`).
#[test]
fn reflected_hidden_remove_when_absent_fires_no_record() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let (_doc, _root) = setup_with_root(&mut vm, &mut session, &mut dom);

    vm.eval(
        "globalThis.records = null; \
         var mo = new MutationObserver(function(r){ globalThis.records = r; }); \
         mo.observe(root, {attributes:true}); \
         root.hidden = false;",
    )
    .unwrap();

    assert_eq!(
        vm.eval("records").unwrap(),
        JsValue::Null,
        "hidden=false on an absent attribute must queue no record (I11)"
    );
    vm.unbind();
}

/// `input.type = "email"` fires one record with `attributeName === 'type'`
/// (reflected string setter on `<input>` routing through `attr_set`).
#[test]
fn reflected_input_type_setter_fires_attributes_record() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let (_doc, _root) = setup_with_root(&mut vm, &mut session, &mut dom);

    vm.eval(
        "globalThis.input = document.createElement('input'); root.appendChild(input); \
         globalThis.records = null; \
         var mo = new MutationObserver(function(r){ globalThis.records = r; }); \
         mo.observe(input, {attributes:true}); \
         input.type = 'email';",
    )
    .unwrap();

    assert_eq!(vm.eval("records.length").unwrap(), JsValue::Number(1.0));
    assert_eq!(
        vm.eval("records[0].attributeName === 'type' && records[0].target === input")
            .unwrap(),
        JsValue::Boolean(true)
    );
    assert_eq!(
        vm.eval("input.getAttribute('type') === 'email'").unwrap(),
        JsValue::Boolean(true)
    );
    vm.unbind();
}

/// `input.defaultValue = "d"` reflects the `value` content attribute → fires one
/// record with `attributeName === 'value'`.
#[test]
fn reflected_input_default_value_setter_fires_attributes_record() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let (_doc, _root) = setup_with_root(&mut vm, &mut session, &mut dom);

    vm.eval(
        "globalThis.input = document.createElement('input'); root.appendChild(input); \
         globalThis.records = null; \
         var mo = new MutationObserver(function(r){ globalThis.records = r; }); \
         mo.observe(input, {attributes:true}); \
         input.defaultValue = 'd';",
    )
    .unwrap();

    assert_eq!(vm.eval("records.length").unwrap(), JsValue::Number(1.0));
    assert_eq!(
        vm.eval("records[0].attributeName === 'value'").unwrap(),
        JsValue::Boolean(true)
    );
    assert_eq!(
        vm.eval("input.getAttribute('value') === 'd'").unwrap(),
        JsValue::Boolean(true)
    );
    vm.unbind();
}

// ===========================================================================
// I1 — value-mode exclusion (load-bearing negative control)
// ===========================================================================

/// I1 — a VALUE-MODE `input.value` write (`type="text"`) is a live-value
/// mutation, NOT a content-attribute write, so it fires NO record. The
/// `type="text"` reflected setter that precedes it DOES record, so observe
/// only AFTER the type is set.
#[test]
fn value_mode_input_value_write_fires_no_record() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let (_doc, _root) = setup_with_root(&mut vm, &mut session, &mut dom);

    vm.eval(
        "globalThis.input = document.createElement('input'); root.appendChild(input); \
         input.type = 'text'; \
         globalThis.records = null; \
         var mo = new MutationObserver(function(r){ globalThis.records = r; }); \
         mo.observe(input, {attributes:true}); \
         input.value = 'x';",
    )
    .unwrap();

    assert_eq!(
        vm.eval("records").unwrap(),
        JsValue::Null,
        "a value-mode input.value write is a live-value mutation, not a \
         content-attribute change — it must queue no record (I1)"
    );
    // The live value did update (the write landed, just not as a content attr).
    assert_eq!(
        vm.eval("input.value === 'x'").unwrap(),
        JsValue::Boolean(true)
    );
    // ...and no `value` content attribute was created.
    assert_eq!(
        vm.eval("input.hasAttribute('value')").unwrap(),
        JsValue::Boolean(false)
    );
    vm.unbind();
}

/// I1 — a DEFAULT-MODE `input.value` write (`type="hidden"`) IS a content-
/// attribute reflection (`ValueSetAction::SetContentAttr`), so it fires one
/// record with `attributeName === 'value'`. The positive half of the negative
/// control above.
#[test]
fn default_mode_input_value_write_fires_record() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let (_doc, _root) = setup_with_root(&mut vm, &mut session, &mut dom);

    vm.eval(
        "globalThis.input = document.createElement('input'); root.appendChild(input); \
         input.type = 'hidden'; \
         globalThis.records = null; \
         var mo = new MutationObserver(function(r){ globalThis.records = r; }); \
         mo.observe(input, {attributes:true}); \
         input.value = 'x';",
    )
    .unwrap();

    assert_eq!(
        vm.eval("records.length").unwrap(),
        JsValue::Number(1.0),
        "a default-mode input.value write reflects the value content attribute \
         and must fire one record (I1 positive half)"
    );
    assert_eq!(
        vm.eval("records[0].attributeName === 'value'").unwrap(),
        JsValue::Boolean(true)
    );
    assert_eq!(
        vm.eval("input.getAttribute('value') === 'x'").unwrap(),
        JsValue::Boolean(true)
    );
    vm.unbind();
}

// ===========================================================================
// classList (I2 — coalescing; Part B dom-api `set_token_string`)
// ===========================================================================

/// I2 — `el.classList.add("a","b")` writes the serialized `class` ONCE (variadic
/// coalescing) → exactly one record with `attributeName === 'class'`, oldValue
/// the prior value.
#[test]
fn class_list_add_variadic_fires_one_record() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let (_doc, _root) = setup_with_root(&mut vm, &mut session, &mut dom);

    vm.eval(
        "root.setAttribute('class', 'pre'); \
         globalThis.count = 0; globalThis.last = null; \
         var mo = new MutationObserver(function(r){ globalThis.count += r.length; globalThis.last = r; }); \
         mo.observe(root, {attributes:true, attributeOldValue:true}); \
         root.classList.add('a', 'b');",
    )
    .unwrap();

    assert_eq!(
        vm.eval("count").unwrap(),
        JsValue::Number(1.0),
        "variadic classList.add coalesces to ONE class write = one record (I2)"
    );
    assert_eq!(
        vm.eval("last[0].attributeName === 'class'").unwrap(),
        JsValue::Boolean(true)
    );
    assert_eq!(
        vm.eval("last[0].oldValue === 'pre'").unwrap(),
        JsValue::Boolean(true)
    );
    assert_eq!(
        vm.eval("root.getAttribute('class') === 'pre a b'").unwrap(),
        JsValue::Boolean(true)
    );
    vm.unbind();
}

/// `el.classList.remove("a")` fires one `class` record.
#[test]
fn class_list_remove_fires_one_record() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let (_doc, _root) = setup_with_root(&mut vm, &mut session, &mut dom);

    vm.eval(
        "root.setAttribute('class', 'a b'); \
         globalThis.count = 0; globalThis.last = null; \
         var mo = new MutationObserver(function(r){ globalThis.count += r.length; globalThis.last = r; }); \
         mo.observe(root, {attributes:true}); \
         root.classList.remove('a');",
    )
    .unwrap();

    assert_eq!(vm.eval("count").unwrap(), JsValue::Number(1.0));
    assert_eq!(
        vm.eval("last[0].attributeName === 'class'").unwrap(),
        JsValue::Boolean(true)
    );
    assert_eq!(
        vm.eval("root.getAttribute('class') === 'b'").unwrap(),
        JsValue::Boolean(true)
    );
    vm.unbind();
}

/// `el.className = "c"` (the reflected setter sibling of classList) fires one
/// `class` record — confirms the host shim and the dom-api token-list helper
/// converge on the same seam.
#[test]
fn class_name_setter_fires_one_record() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let (_doc, _root) = setup_with_root(&mut vm, &mut session, &mut dom);

    vm.eval(
        "globalThis.count = 0; globalThis.last = null; \
         var mo = new MutationObserver(function(r){ globalThis.count += r.length; globalThis.last = r; }); \
         mo.observe(root, {attributes:true}); \
         root.className = 'c';",
    )
    .unwrap();

    assert_eq!(vm.eval("count").unwrap(), JsValue::Number(1.0));
    assert_eq!(
        vm.eval("last[0].attributeName === 'class'").unwrap(),
        JsValue::Boolean(true)
    );
    vm.unbind();
}

// ===========================================================================
// dataset (I4 — data-* name conversion; Part B `DatasetSet`/`DatasetDelete`)
// ===========================================================================

/// I4 — `el.dataset.fooBar = "x"` fires one record whose `attributeName` is the
/// CONVERTED content-attr name `"data-foo-bar"` (NOT the camelCase JS key).
#[test]
fn dataset_set_fires_record_with_converted_name() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let (_doc, _root) = setup_with_root(&mut vm, &mut session, &mut dom);

    vm.eval(
        "globalThis.records = null; \
         var mo = new MutationObserver(function(r){ globalThis.records = r; }); \
         mo.observe(root, {attributes:true}); \
         root.dataset.fooBar = 'x';",
    )
    .unwrap();

    assert_eq!(vm.eval("records.length").unwrap(), JsValue::Number(1.0));
    assert_eq!(
        vm.eval("records[0].attributeName === 'data-foo-bar'")
            .unwrap(),
        JsValue::Boolean(true),
        "dataset record attributeName must be the converted data-* name (I4)"
    );
    assert_eq!(
        vm.eval("root.getAttribute('data-foo-bar') === 'x'")
            .unwrap(),
        JsValue::Boolean(true)
    );
    vm.unbind();
}

/// I4 — `delete el.dataset.fooBar` removes `data-foo-bar` → fires one record
/// (with the converted name) carrying the removed value as oldValue.
#[test]
fn dataset_delete_fires_remove_record() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let (_doc, _root) = setup_with_root(&mut vm, &mut session, &mut dom);

    vm.eval(
        "root.dataset.fooBar = 'bye'; \
         globalThis.records = null; \
         var mo = new MutationObserver(function(r){ globalThis.records = r; }); \
         mo.observe(root, {attributes:true, attributeOldValue:true}); \
         delete root.dataset.fooBar;",
    )
    .unwrap();

    assert_eq!(vm.eval("records.length").unwrap(), JsValue::Number(1.0));
    assert_eq!(
        vm.eval("records[0].attributeName === 'data-foo-bar'")
            .unwrap(),
        JsValue::Boolean(true)
    );
    assert_eq!(
        vm.eval("records[0].oldValue === 'bye'").unwrap(),
        JsValue::Boolean(true)
    );
    assert_eq!(
        vm.eval("root.hasAttribute('data-foo-bar')").unwrap(),
        JsValue::Boolean(false)
    );
    vm.unbind();
}

// ===========================================================================
// style (I3/I10 — CSSOM serialize → style attr; Part B `sync_to_attribute`)
// ===========================================================================

/// I3 — `el.style.setProperty('margin-top','5px')` writes the serialized `style`
/// attribute → one record with `attributeName === 'style'`, oldValue the prior
/// serialization. (`margin-top` avoids the named-color → hex normalization that
/// would make a `color:red` assertion brittle — same idiom as the Slice-1
/// `set_attribute_record_path_preserves_inline_style_reconcile` test.)
#[test]
fn style_set_property_fires_record() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let (_doc, _root) = setup_with_root(&mut vm, &mut session, &mut dom);

    vm.eval(
        "root.setAttribute('style', 'padding-top: 1px'); \
         globalThis.count = 0; globalThis.last = null; \
         var mo = new MutationObserver(function(r){ globalThis.count += r.length; globalThis.last = r; }); \
         mo.observe(root, {attributes:true, attributeOldValue:true}); \
         root.style.setProperty('margin-top', '5px');",
    )
    .unwrap();

    assert_eq!(vm.eval("count").unwrap(), JsValue::Number(1.0));
    assert_eq!(
        vm.eval("last[0].attributeName === 'style'").unwrap(),
        JsValue::Boolean(true)
    );
    // oldValue is the prior serialized style block (before the margin write).
    assert_eq!(
        vm.eval("last[0].oldValue.indexOf('padding-top') !== -1")
            .unwrap(),
        JsValue::Boolean(true),
        "style record oldValue must be the prior serialized style attribute (I3)"
    );
    // I10 — the CSSOM cache stays warm: the new declaration reads back.
    assert_eq!(
        vm.eval("root.style.getPropertyValue('margin-top') === '5px'")
            .unwrap(),
        JsValue::Boolean(true)
    );
    vm.unbind();
}

/// `el.style.removeProperty('margin-top')` writes back the emptied `style` block
/// → one record with `attributeName === 'style'`.
#[test]
fn style_remove_property_fires_record() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let (_doc, _root) = setup_with_root(&mut vm, &mut session, &mut dom);

    vm.eval(
        "root.style.setProperty('margin-top', '5px'); \
         globalThis.count = 0; globalThis.last = null; \
         var mo = new MutationObserver(function(r){ globalThis.count += r.length; globalThis.last = r; }); \
         mo.observe(root, {attributes:true}); \
         root.style.removeProperty('margin-top');",
    )
    .unwrap();

    assert_eq!(vm.eval("count").unwrap(), JsValue::Number(1.0));
    assert_eq!(
        vm.eval("last[0].attributeName === 'style'").unwrap(),
        JsValue::Boolean(true)
    );
    assert_eq!(
        vm.eval("root.style.getPropertyValue('margin-top') === ''")
            .unwrap(),
        JsValue::Boolean(true)
    );
    vm.unbind();
}

// ===========================================================================
// hyperlink (I5 — URL family writes the `href` attr; Part B `write_href_attr`)
// ===========================================================================

/// I5 — `a.href = "http://x/"` fires one record with `attributeName === 'href'`.
#[test]
fn hyperlink_href_setter_fires_record() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let (_doc, _root) = setup_with_root(&mut vm, &mut session, &mut dom);

    vm.eval(
        "globalThis.a = document.createElement('a'); root.appendChild(a); \
         globalThis.records = null; \
         var mo = new MutationObserver(function(r){ globalThis.records = r; }); \
         mo.observe(a, {attributes:true}); \
         a.href = 'http://x/';",
    )
    .unwrap();

    assert_eq!(vm.eval("records.length").unwrap(), JsValue::Number(1.0));
    assert_eq!(
        vm.eval("records[0].attributeName === 'href' && records[0].target === a")
            .unwrap(),
        JsValue::Boolean(true)
    );
    assert_eq!(
        vm.eval("a.getAttribute('href') === 'http://x/'").unwrap(),
        JsValue::Boolean(true)
    );
    vm.unbind();
}

/// I5 — `a.protocol = "https:"` is a URL-decomposition setter that reconstructs
/// and writes the `href` attribute → one record whose `attributeName` is
/// `"href"` (NOT "protocol").
#[test]
fn hyperlink_protocol_setter_fires_href_record() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let (_doc, _root) = setup_with_root(&mut vm, &mut session, &mut dom);

    vm.eval(
        "globalThis.a = document.createElement('a'); root.appendChild(a); \
         a.href = 'http://x/'; \
         globalThis.records = null; \
         var mo = new MutationObserver(function(r){ globalThis.records = r; }); \
         mo.observe(a, {attributes:true}); \
         a.protocol = 'https:';",
    )
    .unwrap();

    assert_eq!(vm.eval("records.length").unwrap(), JsValue::Number(1.0));
    assert_eq!(
        vm.eval("records[0].attributeName === 'href'").unwrap(),
        JsValue::Boolean(true),
        "a URL-decomposition setter writes the href attribute, so the record's \
         attributeName is 'href' (I5)"
    );
    assert_eq!(
        vm.eval("a.getAttribute('href') === 'https://x/'").unwrap(),
        JsValue::Boolean(true)
    );
    vm.unbind();
}

// ===========================================================================
// attributeFilter / attributeOldValue gating on a representative reflected
// setter (confirms the delivery path is unchanged for Slice-2 writers)
// ===========================================================================

/// `attributeFilter` gates a reflected-setter record to the listed names only:
/// `root.id = …` (filtered out) is dropped, `root.className = …` (filtered in)
/// is delivered.
#[test]
fn reflected_setter_attribute_filter_gates_records() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let (_doc, _root) = setup_with_root(&mut vm, &mut session, &mut dom);

    vm.eval(
        "globalThis.count = 0; globalThis.last = null; \
         var mo = new MutationObserver(function(r){ globalThis.count += r.length; globalThis.last = r; }); \
         mo.observe(root, {attributes:true, attributeFilter:['class']}); \
         root.id = 'ignored'; \
         root.className = 'kept';",
    )
    .unwrap();

    assert_eq!(
        vm.eval("count").unwrap(),
        JsValue::Number(1.0),
        "only the filtered 'class' reflected write is delivered, not 'id'"
    );
    assert_eq!(
        vm.eval("last[0].attributeName === 'class'").unwrap(),
        JsValue::Boolean(true)
    );
    vm.unbind();
}

/// Without `attributeOldValue`, a reflected-setter change record's `oldValue` is
/// null even on an existing-attribute change (delivery filter unchanged).
#[test]
fn reflected_setter_no_old_value_when_not_requested() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let (_doc, _root) = setup_with_root(&mut vm, &mut session, &mut dom);

    vm.eval(
        "root.id = 'old'; \
         globalThis.records = null; \
         var mo = new MutationObserver(function(r){ globalThis.records = r; }); \
         mo.observe(root, {attributes:true}); \
         root.id = 'new';",
    )
    .unwrap();

    assert_eq!(vm.eval("records.length").unwrap(), JsValue::Number(1.0));
    assert_eq!(
        vm.eval("records[0].oldValue === null").unwrap(),
        JsValue::Boolean(true),
        "oldValue is null without attributeOldValue:true even for a reflected setter"
    );
    vm.unbind();
}

fn check_attribute_script(source: &str) {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let (_doc, _root) = setup_with_root(&mut vm, &mut session, &mut dom);
    let result = vm.eval(source).unwrap();
    assert_eq!(result, JsValue::Boolean(true), "{source}");
    vm.unbind();
}

#[test]
fn attribute_usv_reflection_converts_both_directions_only_at_idl_boundary() {
    for (tag, property) in [
        ("iframe", "src"),
        ("form", "action"),
        ("input", "formAction"),
        ("button", "formAction"),
        ("input", "src"),
        ("img", "src"),
        ("img", "srcset"),
        ("link", "href"),
        ("link", "imageSrcset"),
        ("script", "src"),
        ("a", "ping"),
        ("area", "ping"),
        ("q", "cite"),
        ("blockquote", "cite"),
    ] {
        let attr = property.to_ascii_lowercase();
        check_attribute_script(&format!(
            r"
            var el = document.createElement('{tag}');
            var raw = String.fromCharCode(0xd800, 0xd83d, 0xde00, 0xdc00);
            var usv = String.fromCharCode(0xfffd, 0xd83d, 0xde00, 0xfffd);
            el.{property} = raw;
            var stored = el.getAttribute('{attr}');
            el.setAttribute('{attr}', raw);
            stored === usv && el.{property} === usv && el.getAttribute('{attr}') === raw
        "
        ));
    }
    for tag in ["a", "area", "base"] {
        check_attribute_script(&format!(
            r"
            var el = document.createElement('{tag}');
            var raw = String.fromCharCode(0xd800);
            el.href = raw;
            var stored = el.getAttribute('href');
            el.setAttribute('href', raw);
            stored === String.fromCharCode(0xfffd) && el.href.indexOf(raw) === -1 &&
                el.getAttribute('href') === raw
        "
        ));
    }
    check_attribute_script(
        r"
        var f = document.createElement('iframe');
        var raw = String.fromCharCode(0xd800);
        f.name = raw;
        f.name === raw && f.getAttribute('name') === raw
    ",
    );
}

#[test]
fn attribute_integer_reflection_uses_the_digits_before_an_isolated_unit() {
    for (tag, property) in [
        ("input", "size"),
        ("input", "width"),
        ("input", "height"),
        ("input", "maxLength"),
        ("input", "minLength"),
        ("textarea", "rows"),
        ("textarea", "cols"),
        ("textarea", "maxLength"),
        ("textarea", "minLength"),
        ("select", "size"),
    ] {
        let attr = property.to_ascii_lowercase();
        check_attribute_script(&format!(
            r"
            var el = document.createElement('{tag}');
            var raw = '7' + String.fromCharCode(0xd800) + '8';
            el.setAttribute('{attr}', raw);
            el.{property} === 7 && el.getAttribute('{attr}') === raw
        "
        ));
    }
}

#[test]
fn attribute_class_name_survives_token_updates_and_collection_matching() {
    check_attribute_script(
        r"
        var high = String.fromCharCode(0xd800);
        var el = document.createElement('span');
        root.appendChild(el);
        el.className = high;
        el.classList.add('other');
        el.className === high + ' other' && el.getAttribute('class') === el.className &&
        root.getElementsByClassName(high + ' other').length === 1 &&
        document.getElementsByClassName(high).length === 1 &&
        root.getElementsByClassName(String.fromCharCode(0xfffd)).length === 0
    ",
    );
}

#[test]
fn attribute_handler_compilation_keeps_original_source_units() {
    check_attribute_script(
        r#"
        var raw = String.fromCharCode(0xd800, 0xd83d, 0xde00);
        var source = "globalThis.hit = '" + raw + "';";
        root.setAttribute('onclick', source);
        var before = root.getAttribute('onclick');
        root.dispatchEvent(new Event('click'));
        before === source && root.getAttribute('onclick') === source &&
            globalThis.hit === String.fromCharCode(0xfffd, 0xd83d, 0xde00)
    "#,
    );
}

#[test]
fn attribute_option_fallback_and_select_match_exact_units() {
    check_attribute_script(
        r"
        var high = String.fromCharCode(0xd800);
        var low = String.fromCharCode(0xdc00);
        var replacement = String.fromCharCode(0xfffd);
        var select = document.createElement('select');
        var a = document.createElement('option');
        var b = document.createElement('option');
        a.value = replacement;
        b.textContent = low;
        var fallback = b.value === low && b.label === low;
        b.value = high;
        b.label = high;
        var explicit = b.value === high && b.label === high &&
            b.getAttribute('value') === high && b.getAttribute('label') === high;
        select.appendChild(a);
        select.appendChild(b);
        select.value = high;
        var second = select.selectedIndex === 1 && select.value === high;
        select.value = replacement;
        fallback && explicit && second && select.selectedIndex === 0 && select.value === replacement
    ",
    );
}
