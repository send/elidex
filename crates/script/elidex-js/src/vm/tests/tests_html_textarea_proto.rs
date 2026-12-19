//! Slot `#11-tags-T1-v2` Phase 6 — `HTMLTextAreaElement.prototype`
//! coverage (incl. Selection API mixin folded in for B-1).

#![cfg(feature = "engine")]

use elidex_ecs::EcsDom;
use elidex_script_session::SessionCore;

use super::super::test_helpers::bind_vm;
use super::super::value::JsValue;
use super::super::Vm;

fn build_doc(dom: &mut EcsDom) -> elidex_ecs::Entity {
    let doc = dom.create_document_root();
    let html = dom.create_element_ownerless_fixture("html", elidex_ecs::Attributes::default());
    let body = dom.create_element_ownerless_fixture("body", elidex_ecs::Attributes::default());
    assert!(dom.append_child(doc, html));
    assert!(dom.append_child(html, body));
    doc
}

fn run(script: &str) -> String {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = build_doc(&mut dom);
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

#[test]
fn textarea_type_returns_textarea() {
    let out = run("var t = document.createElement('textarea'); t.type;");
    assert_eq!(out, "textarea");
}

#[test]
fn textarea_cols_default_20() {
    let out = run("var t = document.createElement('textarea'); '' + t.cols;");
    assert_eq!(out, "20");
}

#[test]
fn textarea_rows_default_2() {
    let out = run("var t = document.createElement('textarea'); '' + t.rows;");
    assert_eq!(out, "2");
}

#[test]
fn textarea_cols_round_trip() {
    let out = run("var t = document.createElement('textarea'); \
         t.cols = 80; \
         '' + t.cols + '/' + t.getAttribute('cols');");
    assert_eq!(out, "80/80");
}

#[test]
fn textarea_rows_getter_reflects_microsyntax() {
    // FIX 3: the `rows` getter reflects via the shared
    // `parse_positive_with_fallback` (HTML §2.6.1 "…positive numbers with
    // fallback"), agreeing with FormControlState / layout instead of the old
    // whole-string `i32::parse` in `long_get`. `rows="5px"` → 5 (leading digit
    // run), not the default 2 the whole-string parse fell back to.
    let out = run("var t = document.createElement('textarea'); \
         t.setAttribute('rows', '5px'); \
         '' + t.rows;");
    assert_eq!(out, "5");
}

#[test]
fn textarea_rows_getter_zero_falls_back_to_default() {
    // `rows="0"` is outside the [1, 2147483647] range → the getter returns the
    // default 2, matching the rendered row count (layout applies the same
    // positive-with-fallback rule via the reconciler arm). Previously the
    // `long_get` whole-string parse returned 0, diverging from layout.
    let out = run("var t = document.createElement('textarea'); \
         t.setAttribute('rows', '0'); \
         '' + t.rows;");
    assert_eq!(out, "2");
}

#[test]
fn textarea_max_length_default_minus_one() {
    let out = run("var t = document.createElement('textarea'); '' + t.maxLength;");
    assert_eq!(out, "-1");
}

#[test]
fn textarea_disabled_round_trip() {
    let out = run("var t = document.createElement('textarea'); \
         t.disabled = true; \
         '' + t.hasAttribute('disabled');");
    assert_eq!(out, "true");
}

#[test]
fn textarea_readonly_round_trip() {
    let out = run("var t = document.createElement('textarea'); \
         t.readOnly = true; \
         '' + t.hasAttribute('readonly');");
    assert_eq!(out, "true");
}

#[test]
fn textarea_required_round_trip() {
    let out = run("var t = document.createElement('textarea'); \
         t.required = true; \
         '' + t.hasAttribute('required');");
    assert_eq!(out, "true");
}

#[test]
fn textarea_name_round_trip() {
    let out = run("var t = document.createElement('textarea'); \
         t.name = 'msg'; \
         t.name;");
    assert_eq!(out, "msg");
}

#[test]
fn textarea_placeholder_round_trip() {
    let out = run("var t = document.createElement('textarea'); \
         t.placeholder = 'enter…'; \
         t.placeholder;");
    assert_eq!(out, "enter…");
}

#[test]
fn textarea_wrap_round_trip() {
    let out = run("var t = document.createElement('textarea'); \
         t.wrap = 'soft'; \
         t.wrap;");
    assert_eq!(out, "soft");
}

#[test]
fn textarea_form_resolves_via_form_ancestor() {
    let out = run("var f = document.createElement('form'); \
         var t = document.createElement('textarea'); \
         f.appendChild(t); \
         (t.form === f) ? 'same' : 'diff';");
    assert_eq!(out, "same");
}

#[test]
fn textarea_default_value_reflects_text_content() {
    let out = run("var t = document.createElement('textarea'); \
         t.defaultValue = 'hello'; \
         t.defaultValue + '/' + t.textContent;");
    assert_eq!(out, "hello/hello");
}

#[test]
fn textarea_value_round_trip_state_backed() {
    // Setting `.value` writes into FormControlState and is observable
    // independently of `defaultValue` / `textContent`.
    let out = run("var t = document.createElement('textarea'); \
         t.value = 'hi'; \
         t.value;");
    assert_eq!(out, "hi");
}

#[test]
fn textarea_default_value_setter_updates_value_when_not_dirty() {
    let out = run("var t = document.createElement('textarea'); \
         t.defaultValue = 'init'; \
         t.value;");
    assert_eq!(out, "init");
}

#[test]
fn textarea_default_value_setter_does_not_overwrite_dirty_value() {
    let out = run("var t = document.createElement('textarea'); \
         t.value = 'user-typed'; \
         t.defaultValue = 'reset-target'; \
         t.value;");
    assert_eq!(out, "user-typed");
}

#[test]
fn textarea_default_value_via_retained_mirror_0b() {
    // Slice 0b DOCUMENTATION test: `textarea.defaultValue = "x"` updates
    // `FCS.value` (observable as `t.value`) via the RETAINED
    // `native_textarea_set_default_value` mirror.  This passes BECAUSE Slice
    // 0b deliberately KEEPS the textarea mirror — `textarea.defaultValue`
    // reflects child text (HTML §4.10.11 raw value), which the
    // AttributeChange-only reconciler cannot reach (unlike the two input
    // mirrors, which 0b deletes).  Deleting this mirror awaits slot
    // `#11-textarea-defaultvalue-textcontent-reconciliation`; if a future
    // "delete all mirrors" sweep removes it, THIS TEST FAILS — keeping the
    // deferred gap visible.
    let out = run("var t = document.createElement('textarea'); \
         t.defaultValue = 'x'; \
         t.value + '/' + t.defaultValue;");
    assert_eq!(out, "x/x");
}

#[test]
fn textarea_text_length_counts_utf16() {
    let out = run("var t = document.createElement('textarea'); \
         t.value = 'abcd'; \
         '' + t.textLength;");
    assert_eq!(out, "4");
}

#[test]
fn textarea_brand_check_throws_on_non_textarea_receiver() {
    let out = run("var d = document.createElement('div'); \
         var t = document.createElement('textarea'); \
         var getter = Object.getOwnPropertyDescriptor(\
             Object.getPrototypeOf(t), 'rows').get; \
         try { getter.call(d); 'no-throw'; } \
         catch (e) { e instanceof TypeError ? 'type' : 'other'; }");
    assert_eq!(out, "type");
}

// ---------------------------------------------------------------------------
// Selection API mixin (B-1) — same surface as HTMLInputElement
// ---------------------------------------------------------------------------

#[test]
fn textarea_selection_default_zero() {
    let out = run("var t = document.createElement('textarea'); \
         '' + t.selectionStart + '/' + t.selectionEnd;");
    assert_eq!(out, "0/0");
}

#[test]
fn textarea_selection_direction_default_none() {
    let out = run("var t = document.createElement('textarea'); \
         t.selectionDirection;");
    assert_eq!(out, "none");
}

#[test]
fn textarea_select_method_marks_full_range() {
    let out = run("var t = document.createElement('textarea'); \
         t.value = 'hello'; \
         t.select(); \
         '' + t.selectionStart + '/' + t.selectionEnd;");
    assert_eq!(out, "0/5");
}

#[test]
fn textarea_set_selection_range_updates_state() {
    let out = run("var t = document.createElement('textarea'); \
         t.value = 'abcdef'; \
         t.setSelectionRange(2, 5); \
         '' + t.selectionStart + '/' + t.selectionEnd;");
    assert_eq!(out, "2/5");
}

#[test]
fn textarea_set_selection_range_with_direction() {
    let out = run("var t = document.createElement('textarea'); \
         t.value = 'abcdef'; \
         t.setSelectionRange(1, 4, 'backward'); \
         t.selectionDirection;");
    assert_eq!(out, "backward");
}

#[test]
fn textarea_selection_start_setter_round_trip() {
    let out = run("var t = document.createElement('textarea'); \
         t.value = 'abcdef'; \
         t.selectionStart = 3; \
         '' + t.selectionStart;");
    assert_eq!(out, "3");
}

#[test]
fn textarea_selection_end_setter_round_trip() {
    let out = run("var t = document.createElement('textarea'); \
         t.value = 'abcdef'; \
         t.selectionEnd = 4; \
         '' + t.selectionEnd;");
    assert_eq!(out, "4");
}

#[test]
fn textarea_negative_length_setters_preserve_attribute() {
    // HTML §2.6.1 long setter step 1 throws before step 2 writes.
    for (property, attr) in [("maxLength", "maxlength"), ("minLength", "minlength")] {
        let out = run(&format!(
            "var c = document.createElement('textarea'); c.setAttribute('{attr}', '003');
             var error = 'none'; try {{ c.{property} = -1; }} catch (e) {{ error = e.name; }}
             error + '/' + c.getAttribute('{attr}') + '/' + c.{property};"
        ));
        assert_eq!(out, "IndexSizeError/003/3", "{property}");
    }
}

#[test]
fn textarea_set_range_text_coerces_boolean_start_end() {
    // R19 F2 regression — WebIDL `unsigned long` coercion:
    // boolean true → 1 / false → 0 via ToNumber → ToInt32, not
    // the old "non-Number defaults to 0" fallback.
    let out = run("var t = document.createElement('textarea'); \
         t.value = 'abcdef'; \
         t.setRangeText('Z', true, true); \
         t.value;");
    // start=1 (true→1), end=1 (true→1) → insertion point at 1, no chars replaced
    assert_eq!(out, "aZbcdef");
}

#[test]
fn textarea_set_range_text_replaces_selection() {
    let out = run("var t = document.createElement('textarea'); \
         t.value = 'abcdef'; \
         t.setSelectionRange(1, 4); \
         t.setRangeText('XYZ'); \
         t.value;");
    assert_eq!(out, "aXYZef");
}

#[test]
fn textarea_set_range_text_with_explicit_bounds() {
    let out = run("var t = document.createElement('textarea'); \
         t.value = 'abcdef'; \
         t.setRangeText('Q', 2, 4); \
         t.value;");
    assert_eq!(out, "abQef");
}

#[test]
fn textarea_selection_brand_check_throws_on_non_textarea_receiver() {
    let out = run("var d = document.createElement('div'); \
         var t = document.createElement('textarea'); \
         try { t.setSelectionRange.call(d, 0, 0); 'no-throw'; } \
         catch (e) { e instanceof TypeError ? 'type' : 'other'; }");
    assert_eq!(out, "type");
}

// ---------------------------------------------------------------------------
// R25 regressions — WebIDL `unsigned long` (ToUint32) coercion for
// the Selection API mixin on textarea, mirroring
// `tests_html_input_proto::input_*_negative_wraps_then_clamps_*`.
// ---------------------------------------------------------------------------

#[test]
fn textarea_set_selection_range_negative_wraps_then_clamps_to_length() {
    let out = run("var t = document.createElement('textarea'); \
         t.value = 'hello'; \
         t.setSelectionRange(-1, -1); \
         t.selectionStart + '/' + t.selectionEnd;");
    assert_eq!(out, "5/5");
}

#[test]
fn textarea_selection_start_setter_negative_wraps_then_clamps() {
    let out = run("var t = document.createElement('textarea'); \
         t.value = 'abc'; \
         t.setSelectionRange(0, 3); \
         t.selectionStart = -1; \
         '' + t.selectionStart;");
    assert_eq!(out, "3");
}

#[test]
fn textarea_set_range_text_negative_start_wraps_then_clamps() {
    // -1 → ToUint32 = u32::MAX → clamps to len = 3 → empty range
    // [3,3) replaced by "X" → "abcX".  See input_set_range_text_*.
    let out = run("var t = document.createElement('textarea'); \
         t.value = 'abc'; \
         t.setRangeText('X', -1, -1); \
         t.value;");
    assert_eq!(out, "abcX");
}

// ---------------------------------------------------------------------------
// UTF-16 code-unit selection offsets (HTML §4.10.20) — same shared
// `selection_api.rs` boundary as `<input>`, exercised through the textarea
// wrappers to confirm both routes apply the byte↔UTF-16 conversion.
// ---------------------------------------------------------------------------

#[test]
fn textarea_selection_getter_returns_utf16_units_bmp() {
    // "café" = 5 bytes / 4 UTF-16 units; caret at end is unit 4.
    let out = run("var t = document.createElement('textarea'); \
         t.value = 'café'; \
         t.setSelectionRange(4, 4); \
         '' + t.selectionStart + '/' + t.selectionEnd;");
    assert_eq!(out, "4/4");
}

#[test]
fn textarea_selection_range_astral_surrogate_pair_units() {
    // "𠮷" (U+20BB7) = 4 bytes / 2 UTF-16 units.
    let out = run("var t = document.createElement('textarea'); \
         t.value = '𠮷'; \
         t.setSelectionRange(0, 2); \
         '' + t.selectionStart + '/' + t.selectionEnd;");
    assert_eq!(out, "0/2");
}

#[test]
fn textarea_set_range_text_splices_at_utf16_offsets() {
    // Replace unit range [3,4) ('é') of "café" with "X" → "cafX".
    let out = run("var t = document.createElement('textarea'); \
         t.value = 'café'; \
         t.setRangeText('X', 3, 4); \
         t.value + '|' + t.selectionStart + '/' + t.selectionEnd;");
    assert_eq!(out, "cafX|4/4");
}

// ---------------------------------------------------------------------------
// API value newline normalization (HTML §4.10.11) — the `value` getter,
// `textLength`, and the shared selection conversion observe the API value =
// raw value with newlines normalized (CRLF→LF, lone CR→LF).  `defaultValue`
// (child text content) stays un-normalized.
// ---------------------------------------------------------------------------

#[test]
fn textarea_value_getter_returns_api_value_crlf_normalized() {
    // "a\r\nb" raw → API value "a\nb"; the CR is collapsed.
    let out = run("var t = document.createElement('textarea'); \
         t.value = 'a\\r\\nb'; \
         (t.value === 'a\\nb') + ':' + t.value.length;");
    assert_eq!(out, "true:3");
}

#[test]
fn textarea_value_getter_normalizes_lone_cr() {
    let out = run("var t = document.createElement('textarea'); \
         t.value = 'a\\rb'; \
         (t.value === 'a\\nb') + ':' + t.value.length;");
    assert_eq!(out, "true:3");
}

#[test]
fn textarea_text_length_counts_api_value() {
    // textLength = code-unit length of the API value: "a\r\nb" → 3, not 4.
    let out = run("var t = document.createElement('textarea'); \
         t.value = 'a\\r\\nb'; \
         '' + t.textLength;");
    assert_eq!(out, "3");
}

#[test]
fn textarea_default_value_stays_unnormalized() {
    // defaultValue reflects child text content (un-normalized); value is the
    // normalized API value.  Setting defaultValue (not dirty) mirrors to value.
    let out = run("var t = document.createElement('textarea'); \
         t.defaultValue = 'x\\r\\ny'; \
         (t.defaultValue === 'x\\r\\ny') + '/' + (t.value === 'x\\ny');");
    assert_eq!(out, "true/true");
}

#[test]
fn textarea_selection_offsets_over_api_value() {
    // Selection offsets (§4.10.20, #362) operate on the API value: "a\r\nb"
    // → "a\nb" (3 units); an over-length caret clamps to 3, not 4.
    let out = run("var t = document.createElement('textarea'); \
         t.value = 'a\\r\\nb'; \
         t.setSelectionRange(99, 99); \
         '' + t.selectionStart + '/' + t.selectionEnd;");
    assert_eq!(out, "3/3");
}

#[test]
fn textarea_set_range_text_normalizes_newlines() {
    // setRangeText inserts via replace_selection (bypasses settle_value); for
    // a textarea the inserted CR/CRLF must fold to LF so value / textLength
    // observe the API value (HTML §4.10.11).
    let out = run("var t = document.createElement('textarea'); \
         t.value = 'ab'; \
         t.setRangeText('x\\r\\ny', 1, 1); \
         (t.value === 'ax\\nyb') + ':' + t.value.indexOf('\\r');");
    assert_eq!(out, "true:-1");
}

#[test]
fn textarea_set_value_equal_api_value_preserves_selection() {
    // §4.10.11 value setter step 4: cursor moves only if the NEW API value
    // differs from the OLD API value.  Setting "a\nb" when the stored API
    // value is already "a\nb" (from raw "a\r\nb") must NOT move/reset the
    // selection — the comparison is API-vs-API, not raw-vs-raw.
    let out = run("var t = document.createElement('textarea'); \
         t.value = 'a\\r\\nb'; \
         t.setSelectionRange(1, 2); \
         t.value = 'a\\nb'; \
         '' + t.selectionStart + '/' + t.selectionEnd;");
    assert_eq!(out, "1/2");
}

#[test]
fn textarea_set_range_text_dirties_even_when_text_is_unchanged() {
    let out = run("var t = document.createElement('textarea'); \
         t.setRangeText('', 0, 0); \
         t.defaultValue = 'new'; \
         t.value;");
    assert_eq!(out, "");
}
