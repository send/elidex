//! Slot `#11-tags-T1-v2` Phase 7 — `HTMLSelectElement.prototype` +
//! options live collection (Options variant) +
//! form.elements / fieldset.elements (FormControls variant) coverage.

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

// ---------------------------------------------------------------------------
// HTMLSelectElement basic surface
// ---------------------------------------------------------------------------

#[test]
fn select_type_default_select_one() {
    let out = run("var s = document.createElement('select'); s.type;");
    assert_eq!(out, "select-one");
}

#[test]
fn select_type_select_multiple_when_multiple_set() {
    let out = run("var s = document.createElement('select'); \
         s.multiple = true; \
         s.type;");
    assert_eq!(out, "select-multiple");
}

#[test]
fn select_size_default_zero() {
    let out = run("var s = document.createElement('select'); '' + s.size;");
    assert_eq!(out, "0");
}

#[test]
fn select_size_round_trip() {
    let out = run("var s = document.createElement('select'); \
         s.size = 5; \
         '' + s.size;");
    assert_eq!(out, "5");
}

#[test]
fn select_disabled_round_trip() {
    let out = run("var s = document.createElement('select'); \
         s.disabled = true; \
         '' + s.hasAttribute('disabled');");
    assert_eq!(out, "true");
}

#[test]
fn select_required_round_trip() {
    let out = run("var s = document.createElement('select'); \
         s.required = true; \
         '' + s.hasAttribute('required');");
    assert_eq!(out, "true");
}

#[test]
fn select_name_round_trip() {
    let out = run("var s = document.createElement('select'); \
         s.name = 'choice'; \
         s.name;");
    assert_eq!(out, "choice");
}

#[test]
fn select_form_resolves_via_form_ancestor() {
    let out = run("var f = document.createElement('form'); \
         var s = document.createElement('select'); \
         f.appendChild(s); \
         (s.form === f) ? 'same' : 'diff';");
    assert_eq!(out, "same");
}

// ---------------------------------------------------------------------------
// options live collection
// ---------------------------------------------------------------------------

#[test]
fn select_options_returns_collection() {
    let out = run("var s = document.createElement('select'); \
         (s.options != null && typeof s.options.length === 'number') ? 'ok' : 'bad';");
    assert_eq!(out, "ok");
}

#[test]
fn select_options_same_object() {
    let out = run("var s = document.createElement('select'); \
         (s.options === s.options) ? 'same' : 'diff';");
    assert_eq!(out, "same");
}

#[test]
fn select_options_length_reflects_children() {
    let out = run("var s = document.createElement('select'); \
         s.appendChild(document.createElement('option')); \
         s.appendChild(document.createElement('option')); \
         s.appendChild(document.createElement('option')); \
         '' + s.options.length;");
    assert_eq!(out, "3");
}

#[test]
fn select_length_mirrors_options_length() {
    let out = run("var s = document.createElement('select'); \
         s.appendChild(document.createElement('option')); \
         s.appendChild(document.createElement('option')); \
         '' + s.length;");
    assert_eq!(out, "2");
}

#[test]
fn select_options_traverses_optgroup() {
    let out = run("var s = document.createElement('select'); \
         var g = document.createElement('optgroup'); \
         g.appendChild(document.createElement('option')); \
         g.appendChild(document.createElement('option')); \
         s.appendChild(g); \
         s.appendChild(document.createElement('option')); \
         '' + s.options.length;");
    assert_eq!(out, "3");
}

#[test]
fn select_item_returns_option_by_index() {
    let out = run("var s = document.createElement('select'); \
         var o1 = document.createElement('option'); \
         var o2 = document.createElement('option'); \
         s.appendChild(o1); s.appendChild(o2); \
         (s.item(0) === o1 && s.item(1) === o2) ? 'ok' : 'bad';");
    assert_eq!(out, "ok");
}

#[test]
fn select_named_item_finds_by_name_attribute() {
    let out = run("var s = document.createElement('select'); \
         var o = document.createElement('option'); \
         o.setAttribute('name', 'foo'); \
         s.appendChild(o); \
         (s.namedItem('foo') === o) ? 'same' : 'diff';");
    assert_eq!(out, "same");
}

#[test]
fn select_named_item_finds_by_id() {
    let out = run("var s = document.createElement('select'); \
         var o = document.createElement('option'); \
         o.setAttribute('id', 'bar'); \
         s.appendChild(o); \
         (s.namedItem('bar') === o) ? 'same' : 'diff';");
    assert_eq!(out, "same");
}

#[test]
fn select_add_appends_option() {
    let out = run("var s = document.createElement('select'); \
         var o = document.createElement('option'); \
         s.add(o); \
         '' + s.options.length + '/' + (s.options.item(0) === o);");
    assert_eq!(out, "1/true");
}

#[test]
fn select_add_with_before_inserts_at_position() {
    let out = run("var s = document.createElement('select'); \
         var o1 = document.createElement('option'); \
         var o2 = document.createElement('option'); \
         var o3 = document.createElement('option'); \
         s.add(o1); s.add(o2); s.add(o3, o2); \
         (s.item(0) === o1 && s.item(1) === o3 && s.item(2) === o2) ? 'ok' : 'bad';");
    assert_eq!(out, "ok");
}

#[test]
fn select_add_rejects_non_option_element() {
    // B1.2b-2-select: the WebIDL `(HTMLOptionElement or HTMLOptGroupElement)`
    // union-conversion failure is a **TypeError**, not a HierarchyRequestError
    // (the pre-convergence VM mis-mapped this).
    let out = run("var s = document.createElement('select'); \
         var d = document.createElement('div'); \
         try { s.add(d); 'no-throw'; } \
         catch (e) { (e.name === 'TypeError') ? 'ok' : 'other:' + e.name; }");
    assert_eq!(out, "ok");
}

#[test]
fn select_add_accepts_optgroup() {
    // The WebIDL union accepts `<optgroup>` (pre-convergence the VM threw
    // HierarchyRequestError for any non-option arg).
    let out = run("var s = document.createElement('select'); \
         var g = document.createElement('optgroup'); \
         s.add(g); \
         (s.firstChild === g) ? 'ok' : 'bad';");
    assert_eq!(out, "ok");
}

#[test]
fn select_add_with_fractional_numeric_before_truncates_via_to_int32() {
    // F6 regression — numeric `before` is coerced through WebIDL
    // ToInt32 (HTML §4.10.7.5).  Fractional → trunc-toward-zero,
    // so 1.7 → 1, meaning insert before options[1].
    let out = run("var s = document.createElement('select'); \
         var o1 = document.createElement('option'); \
         var o2 = document.createElement('option'); \
         var o3 = document.createElement('option'); \
         s.add(o1); s.add(o2); \
         s.add(o3, 1.7); \
         (s.item(0) === o1 && s.item(1) === o3 && s.item(2) === o2) ? 'ok' : 'bad';");
    assert_eq!(out, "ok");
}

#[test]
fn select_add_with_out_of_range_numeric_before_appends() {
    // F6 regression — index >= options.length resolves to no
    // `before` reference and appends.  Pre-fix this used a raw
    // `as i64` cast which behaves consistently for in-range values
    // but loses the ToInt32 wrap semantics for very large numbers.
    let out = run("var s = document.createElement('select'); \
         var o1 = document.createElement('option'); \
         var o2 = document.createElement('option'); \
         s.add(o1); \
         s.add(o2, 999); \
         (s.item(0) === o1 && s.item(1) === o2) ? 'ok' : 'bad';");
    assert_eq!(out, "ok");
}

#[test]
fn select_selected_options_is_live_across_mutation() {
    // HTML §4.10.7: selectedOptions filters by current selectedness.
    // Neither option is dirty, so removing the selected attribute clears
    // o1's selectedness (§4.10.10, attribute change steps 4–7). With
    // multiple, the retained collection's length falls from one to zero.
    // This exercises attribute removal, without calling the option.selected setter.
    let out = run("var s = document.createElement('select'); \
         s.setAttribute('multiple', ''); \
         var o1 = document.createElement('option'); \
         o1.setAttribute('selected', ''); \
         var o2 = document.createElement('option'); \
         s.appendChild(o1); s.appendChild(o2); \
         var so = s.selectedOptions; \
         var before = so.length; \
         o1.removeAttribute('selected'); \
         var after = so.length; \
         '' + before + '/' + after;");
    assert_eq!(out, "1/0");
}

#[test]
fn select_add_with_text_node_before_falls_to_long_branch() {
    // R16 F3 regression — WebIDL overload `(HTMLElement or long)`:
    // a non-Element host wrapper (e.g. Text node) must NOT enter
    // the HTMLElement arm; it falls through to ToInt32, which on
    // a Text wrapper yields 0 → insert before options[0].
    let out = run("var s = document.createElement('select'); \
         var o1 = document.createElement('option'); \
         var o2 = document.createElement('option'); \
         s.add(o1); \
         var t = document.createTextNode('not-an-element'); \
         s.add(o2, t); \
         (s.item(0) === o2 && s.item(1) === o1) ? 'ok' : 'bad';");
    assert_eq!(out, "ok");
}

#[test]
fn select_add_with_string_before_coerces_via_to_int32() {
    // R4 F1 regression — WebIDL overload resolution: any non-null /
    // non-Element argument flows to ToInt32; string "1" → 1.
    let out = run("var s = document.createElement('select'); \
         var o1 = document.createElement('option'); \
         var o2 = document.createElement('option'); \
         var o3 = document.createElement('option'); \
         s.add(o1); s.add(o2); \
         s.add(o3, '1'); \
         (s.item(0) === o1 && s.item(1) === o3 && s.item(2) === o2) ? 'ok' : 'bad';");
    assert_eq!(out, "ok");
}

#[test]
fn select_add_with_boolean_before_coerces_via_to_int32() {
    // R4 F1 regression — boolean true → 1, false → 0.
    let out = run("var s = document.createElement('select'); \
         var o1 = document.createElement('option'); \
         var o2 = document.createElement('option'); \
         var o3 = document.createElement('option'); \
         s.add(o1); s.add(o2); \
         s.add(o3, true); \
         (s.item(0) === o1 && s.item(1) === o3 && s.item(2) === o2) ? 'ok' : 'bad';");
    assert_eq!(out, "ok");
}

#[test]
fn select_add_with_negative_numeric_before_appends() {
    // F6 regression — negative `before` index appends per spec.
    let out = run("var s = document.createElement('select'); \
         var o1 = document.createElement('option'); \
         var o2 = document.createElement('option'); \
         s.add(o1); \
         s.add(o2, -5); \
         (s.item(0) === o1 && s.item(1) === o2) ? 'ok' : 'bad';");
    assert_eq!(out, "ok");
}

#[test]
fn select_add_before_option_in_optgroup_inserts_into_optgroup() {
    // R2 F1 regression — HTML §4.10.7.5 only requires `before` to
    // be a descendant of the select; `before`'s immediate parent
    // (the optgroup) is the actual insertion target.  Pre-fix this
    // threw NotFoundError because the check insisted on a direct
    // child of the select.
    let out = run("var s = document.createElement('select'); \
         var g = document.createElement('optgroup'); \
         var o1 = document.createElement('option'); \
         var o2 = document.createElement('option'); \
         g.appendChild(o1); \
         s.appendChild(g); \
         s.add(o2, o1); \
         var optgroup_first = g.firstChild; \
         (optgroup_first === o2 && o2.parentNode === g) ? 'ok' : 'bad';");
    assert_eq!(out, "ok");
}

#[test]
fn select_add_before_not_descendant_throws_not_found() {
    // R2 F1 regression — `before` outside the select's subtree
    // must still throw NotFoundError per spec.
    let out = run("var s = document.createElement('select'); \
         var stray = document.createElement('option'); \
         try { s.add(document.createElement('option'), stray); 'no-throw'; } \
         catch (e) { (e.name === 'NotFoundError') ? 'ok' : 'other:' + e.name; }");
    assert_eq!(out, "ok");
}

#[test]
fn select_remove_with_index_drops_option() {
    let out = run("var s = document.createElement('select'); \
         var o1 = document.createElement('option'); \
         var o2 = document.createElement('option'); \
         s.add(o1); s.add(o2); \
         s.remove(0); \
         '' + s.options.length + '/' + (s.options.item(0) === o2);");
    assert_eq!(out, "1/true");
}

// ---------------------------------------------------------------------------
// selectedIndex / value
// ---------------------------------------------------------------------------

#[test]
fn select_selected_index_default_first_for_size_one() {
    let out = run("var s = document.createElement('select'); \
         s.appendChild(document.createElement('option')); \
         '' + s.selectedIndex;");
    assert_eq!(out, "0");
}

#[test]
fn select_selected_index_minus_one_when_multiple() {
    let out = run("var s = document.createElement('select'); \
         s.multiple = true; \
         s.appendChild(document.createElement('option')); \
         '' + s.selectedIndex;");
    assert_eq!(out, "-1");
}

#[test]
fn select_selected_index_setter_selects_the_option_and_writes_no_attribute() {
    let out = run("var s = document.createElement('select'); \
         var o1 = document.createElement('option'); \
         var o2 = document.createElement('option'); \
         s.add(o1); s.add(o2); \
         s.selectedIndex = 1; \
         [o2.selected, o1.selected, o2.hasAttribute('selected'), s.selectedIndex].join();");
    assert_eq!(out, "true,false,false,1");
}

#[test]
fn select_selected_index_default_skips_options_in_disabled_optgroup() {
    // HTML §4.10.7, selectedness setting algorithm: skip disabled options.
    // Here the direct optgroup parent disables its option (HTML §4.10.10).
    let out = run("var s = document.createElement('select'); \
         var g = document.createElement('optgroup'); g.disabled = true; \
         var inGroup = document.createElement('option'); \
         var outside = document.createElement('option'); \
         g.appendChild(inGroup); \
         s.appendChild(g); \
         s.appendChild(outside); \
         '' + s.selectedIndex + '/' + (s.options.item(s.selectedIndex) === outside);");
    assert_eq!(out, "1/true");
}

#[test]
fn selected_index_uses_first_html_optgroup_for_disabledness() {
    // A foreign optgroup is an ordinary wrapper in the select's list of options.
    let out = run("var s = document.createElement('select'); \
        var group = document.createElement('optgroup'); \
        var box = document.createElement('div'); box.innerHTML = '<svg><optgroup></optgroup></svg>'; \
        var wrapper = box.firstChild.firstChild; \
        wrapper.setAttribute('disabled', ''); \
        var o = document.createElement('option'); \
        s.appendChild(wrapper); wrapper.appendChild(o); var foreignOnly = s.selectedIndex; \
        wrapper.appendChild(group); group.appendChild(o); \
        var enabled = s.selectedIndex; group.disabled = true; var kept = s.selectedIndex; \
        o.remove(); group.appendChild(document.createElement('option')); \
        [foreignOnly, enabled, kept, s.selectedIndex, o.disabled].join('/');");
    assert_eq!(out, "0/0/0/-1/false");
}

#[test]
fn select_value_default_skips_options_in_disabled_optgroup() {
    // R7 F4 regression — the implicit-default value getter must
    // also skip optgroup-disabled options.
    let out = run("var s = document.createElement('select'); \
         var g = document.createElement('optgroup'); g.disabled = true; \
         var inGroup = document.createElement('option'); \
         inGroup.value = 'group-val'; \
         var outside = document.createElement('option'); \
         outside.value = 'free-val'; \
         g.appendChild(inGroup); \
         s.appendChild(g); \
         s.appendChild(outside); \
         s.value;");
    assert_eq!(out, "free-val");
}

#[test]
fn select_selected_index_setter_negative_one_deselects() {
    // Per HTML §4.10.7: setting any out-of-range index clears all
    // selectedness; -1 is the canonical "deselect everything" call.
    let out = run("var s = document.createElement('select'); \
         s.setAttribute('multiple', ''); \
         var o1 = document.createElement('option'); \
         o1.setAttribute('selected', ''); \
         s.add(o1); \
         s.selectedIndex = -1; \
         [o1.selected, o1.hasAttribute('selected'), s.selectedIndex].join();");
    assert_eq!(out, "false,true,-1");
}

#[test]
fn select_selected_index_setter_out_of_range_clears() {
    // The setter does not run the selectedness setting algorithm, so no option is
    // selected in its place (HTML §4.10.7).
    let out = run("var s = document.createElement('select'); \
         var o1 = document.createElement('option'); \
         var o2 = document.createElement('option'); \
         o2.setAttribute('selected', ''); \
         s.add(o1); s.add(o2); \
         s.selectedIndex = 999; \
         [o2.selected, s.selectedIndex, s.value, s.selectedOptions.length].join();");
    assert_eq!(out, "false,-1,,0");
}

#[test]
fn select_selected_index_setter_large_negative_clears() {
    let out = run("var s = document.createElement('select'); \
         s.setAttribute('multiple', ''); \
         var o = document.createElement('option'); \
         o.setAttribute('selected', ''); \
         s.add(o); \
         s.selectedIndex = -2147483648; \
         [o.selected, s.selectedIndex].join();");
    assert_eq!(out, "false,-1");
}

#[test]
fn select_value_returns_selected_option_value() {
    let out = run("var s = document.createElement('select'); \
         var o1 = document.createElement('option'); o1.value = 'a'; \
         var o2 = document.createElement('option'); o2.value = 'b'; \
         o2.setAttribute('selected', ''); \
         s.add(o1); s.add(o2); \
         s.value;");
    assert_eq!(out, "b");
}

#[test]
fn select_value_setter_selects_matching_option() {
    let out = run("var s = document.createElement('select'); \
         var o1 = document.createElement('option'); o1.value = 'a'; \
         var o2 = document.createElement('option'); o2.value = 'b'; \
         s.add(o1); s.add(o2); \
         s.value = 'b'; \
         [s.value, o2.selected, o2.hasAttribute('selected')].join();");
    assert_eq!(out, "b,true,false");
}

#[test]
fn the_setters_leave_the_selected_attribute_as_it_is() {
    for set in [
        "s.selectedIndex = 1",
        "s.value = 'b'",
        "s.options[1].selected = true",
    ] {
        let out = run(&format!(
            "var s = document.createElement('select'); \
             s.innerHTML = '<option value=a selected>A</option><option value=b>B</option>'; \
             var before = s.options[0].getAttributeNode('selected'); \
             {set}; \
             [s.selectedIndex, s.options[0].getAttributeNode('selected') === before, \
              s.options[0].defaultSelected, s.options[1].defaultSelected].join();"
        ));
        assert_eq!(out, "1,true,true,false", "{set}");
    }
}

/// The collection that a script keeps follows a write that changes no node.
#[test]
fn a_kept_collection_of_the_selected_options_follows_the_setters() {
    let out = run("var s = document.createElement('select'); \
         s.innerHTML = '<option>A</option><option>B</option><option>C</option>'; \
         var chosen = s.selectedOptions, seen = []; \
         function see() { seen.push(chosen.length ? chosen[0].text : '-'); } \
         see(); s.selectedIndex = 2; see(); s.value = 'B'; see(); \
         s.options[0].selected = true; see(); s.selectedIndex = -1; see(); \
         seen.join('');");
    assert_eq!(out, "ACBA-");
}

/// The same where only the first of several was read.
#[test]
fn a_collection_of_selected_options_read_in_part_follows_the_setters() {
    let out = run(
        "var s = document.createElement('select'); s.multiple = true; \
         s.innerHTML = '<option selected>A</option><option selected>B</option><option>C</option>'; \
         var chosen = s.selectedOptions, seen = []; \
         function see() { seen.push(chosen.item(0) ? chosen.item(0).text : '-'); } \
         see(); s.options[0].selected = false; see(); s.value = 'C'; see(); \
         s.selectedIndex = 0; see(); s.selectedIndex = -1; see(); \
         seen.join('');",
    );
    assert_eq!(out, "ABCA-");
}

#[test]
fn a_kept_collection_follows_a_choice_made_in_another_document() {
    for read in ["c.length", "c.item(0)"] {
        for multiple in ["", "s.multiple = true;"] {
            let out = run(&format!(
                "var s = document.createElement('select'), \
                     d = new DOMParser().parseFromString('<body></body>', 'text/html'); {multiple} \
                 s.innerHTML = '<option selected>A</option><option>B</option>'; \
                 var c = s.selectedOptions; {read}; \
                 d.adoptNode(s); s.selectedIndex = 1; document.adoptNode(s); \
                 s.value + c.item(0).text;"
            ));
            assert_eq!(out, "BB", "{read} {multiple}");
        }
    }
}

#[test]
fn the_setters_write_no_attribute() {
    let out = run("var s = document.createElement('select'); \
         s.innerHTML = '<option selected>A</option><option>B</option>'; \
         var observer = new MutationObserver(function() {}), seen = []; \
         observer.observe(s, { attributes: true, subtree: true }); \
         function see() { seen.push(observer.takeRecords().length); } \
         s.selectedIndex = 1; see(); s.value = 'A'; see(); \
         s.options[1].selected = true; see(); s.options[1].selected = false; see(); \
         s.options[0].setAttribute('selected', 'x'); see(); \
         seen.join('');");
    assert_eq!(out, "00001");
}

#[test]
fn a_select_is_settled_however_its_options_were_made() {
    let options = "<option>A</option><option>B</option>";
    for (make, expected) in [
        (format!("s.innerHTML = '{options}'"), "0"),
        (
            format!(
                "var d = document.createElement('div'); d.innerHTML = '<select>{options}</select>'; \
                 s = d.firstChild"
            ),
            "0",
        ),
        (
            format!(
                "s = new DOMParser().parseFromString('<select>{options}</select>', 'text/html') \
                 .querySelector('select')"
            ),
            "0",
        ),
        (
            format!(
                "var t = document.createElement('template'); \
                 t.innerHTML = '<select>{options}</select>'; s = t.content.firstChild"
            ),
            "0",
        ),
        (
            format!("s.innerHTML = '{options}'; s.selectedIndex = 1; s = s.cloneNode(true)"),
            "0",
        ),
        (
            "s.innerHTML = '<optgroup><option>A</option></optgroup><option>B</option>'; \
             s = document.importNode(s, true)"
                .to_owned(),
            "0",
        ),
        (
            "s.innerHTML = '<option selected>A</option><option selected>B</option>'".to_owned(),
            "1",
        ),
    ] {
        let out = run(&format!(
            "var s = document.createElement('select'); {make}; '' + s.selectedIndex;"
        ));
        assert_eq!(out, expected, "{make}");
    }
}

#[test]
fn select_brand_check_throws_on_non_select_receiver() {
    let out = run("var d = document.createElement('div'); \
         var s = document.createElement('select'); \
         var getter = Object.getOwnPropertyDescriptor(\
             Object.getPrototypeOf(s), 'options').get; \
         try { getter.call(d); 'no-throw'; } \
         catch (e) { e instanceof TypeError ? 'type' : 'other'; }");
    assert_eq!(out, "type");
}

// ---------------------------------------------------------------------------
// form.elements / fieldset.elements (FormControls variant)
// ---------------------------------------------------------------------------

#[test]
fn form_elements_includes_listed_descendants() {
    // These listed descendants all have this form as owner and none
    // is an Image Button (HTML §§4.10.2 and 4.10.3). A descendant walk
    // therefore gives the expected count for this fixture.
    let out = run("var f = document.createElement('form'); \
         var i = document.createElement('input'); \
         var b = document.createElement('button'); \
         var t = document.createElement('textarea'); \
         f.appendChild(i); f.appendChild(b); f.appendChild(t); \
         '' + f.elements.length;");
    assert_eq!(out, "3");
}

#[test]
fn form_elements_excludes_non_listed_descendants() {
    let out = run("var f = document.createElement('form'); \
         var d = document.createElement('div'); \
         var i = document.createElement('input'); \
         d.appendChild(i); \
         f.appendChild(d); \
         '' + f.elements.length;");
    assert_eq!(out, "1");
}

#[test]
fn form_length_mirrors_elements_length() {
    // HTML §4.10.3 defines length through form.elements. This assertion
    // checks the expected count without reading the collection itself.
    let out = run("var f = document.createElement('form'); \
         f.appendChild(document.createElement('input')); \
         f.appendChild(document.createElement('select')); \
         '' + f.length;");
    assert_eq!(out, "2");
}

#[test]
fn fieldset_elements_includes_listed_descendants() {
    // HTML §4.10.15 includes the listed input even without a form owner.
    let out = run("var fs = document.createElement('fieldset'); \
         var i = document.createElement('input'); \
         fs.appendChild(i); \
         '' + fs.elements.length;");
    assert_eq!(out, "1");
}

// ---------------------------------------------------------------------------
// R26 regressions — `selectedOptions` consistency with
// `selectedIndex` / `value` (HTML §4.10.7 selectedness setting algorithm).
// ---------------------------------------------------------------------------

#[test]
fn select_selected_options_includes_implicit_default_for_size_one() {
    // `<select><option>A</option></select>` — no explicit `selected`
    // attribute.  Spec: the first non-disabled option is the
    // implicit selected (matches `selectedIndex == 0` and
    // `value == "A"`); `selectedOptions[0]` must be that option.
    let out = run("var s = document.createElement('select'); \
         var o = document.createElement('option'); \
         o.text = 'A'; \
         s.appendChild(o); \
         '' + s.selectedOptions.length + '/' + (s.selectedOptions.item(0) === o);");
    assert_eq!(out, "1/true");
}

#[test]
fn select_selected_options_implicit_default_skips_disabled() {
    // First option is disabled → implicit default falls through to
    // the second.  `selectedOptions` matches `selectedIndex`
    // (which already does this skip per the existing implementation).
    let out = run("var s = document.createElement('select'); \
         var o1 = document.createElement('option'); \
         o1.disabled = true; \
         var o2 = document.createElement('option'); \
         s.appendChild(o1); s.appendChild(o2); \
         '' + s.selectedOptions.length + '/' + (s.selectedOptions.item(0) === o2);");
    assert_eq!(out, "1/true");
}

#[test]
fn select_selected_options_multiple_no_implicit_default() {
    // For `<select multiple>`, no implicit default applies — an
    // empty selection means `selectedOptions.length === 0`.
    let out = run("var s = document.createElement('select'); \
         s.setAttribute('multiple', ''); \
         s.appendChild(document.createElement('option')); \
         '' + s.selectedOptions.length;");
    assert_eq!(out, "0");
}

#[test]
fn select_selected_options_consistency_with_selected_index() {
    // Cross-check: a `<select>` with one option and no explicit
    // `selected` attribute reports `selectedIndex == 0` AND
    // `selectedOptions.length == 1`.  The two surfaces must
    // not diverge — this test pins the consistency invariant.
    let out = run("var s = document.createElement('select'); \
         s.appendChild(document.createElement('option')); \
         '' + s.selectedIndex + '/' + s.selectedOptions.length;");
    assert_eq!(out, "0/1");
}

#[test]
fn select_listbox_size_gt_one_selected_index_minus_one() {
    // R28 regression — `<select size="3">` is a listbox-style select
    // (HTML §4.10.7, display size).  No explicit `selected`
    // means selectedIndex == -1, value == "", and selectedOptions is
    // empty.  Listbox selects do NOT pick up the implicit default
    // that single-line selects use.
    let out = run("var s = document.createElement('select'); \
         s.setAttribute('size', '3'); \
         var o1 = document.createElement('option'); \
         o1.text = 'A'; \
         s.appendChild(o1); \
         '' + s.selectedIndex + '/' + s.value + '/' + s.selectedOptions.length;");
    assert_eq!(out, "-1//0");
}

#[test]
fn select_listbox_size_gt_one_explicit_selected_still_works() {
    // Listbox-style select with an explicit `selected` attribute
    // still surfaces the option through all three IDL surfaces —
    // only the implicit default is suppressed when size > 1.
    let out = run("var s = document.createElement('select'); \
         s.setAttribute('size', '3'); \
         var o1 = document.createElement('option'); \
         o1.text = 'A'; \
         var o2 = document.createElement('option'); \
         o2.text = 'B'; \
         o2.setAttribute('selected', ''); \
         s.appendChild(o1); s.appendChild(o2); \
         '' + s.selectedIndex + '/' + s.value + '/' + s.selectedOptions.length;");
    assert_eq!(out, "1/B/1");
}

#[test]
fn select_size_one_keeps_implicit_default() {
    // Explicit `size="1"` is the default for non-multiple selects;
    // implicit default still applies.
    let out = run("var s = document.createElement('select'); \
         s.setAttribute('size', '1'); \
         s.appendChild(document.createElement('option')); \
         '' + s.selectedIndex + '/' + s.selectedOptions.length;");
    assert_eq!(out, "0/1");
}

#[test]
fn select_selected_options_explicit_selected_overrides_implicit() {
    // If any option has an explicit `selected` attribute, the
    // implicit-default rule does NOT apply — only the explicitly
    // marked options surface in `selectedOptions`.
    let out = run("var s = document.createElement('select'); \
         var o1 = document.createElement('option'); \
         var o2 = document.createElement('option'); \
         o2.setAttribute('selected', ''); \
         s.appendChild(o1); s.appendChild(o2); \
         '' + s.selectedOptions.length + '/' + (s.selectedOptions.item(0) === o2);");
    assert_eq!(out, "1/true");
}

// -------------------------------------------------------------------
// HTMLOptionsCollection mutable surface (HTML §2.6.4.3 — B-2).
// -------------------------------------------------------------------

#[test]
fn options_collection_add_appends_when_no_before() {
    let out = run("var s = document.createElement('select'); \
         var o = document.createElement('option'); \
         s.options.add(o); \
         '' + s.options.length + '/' + (s.options.item(0) === o);");
    assert_eq!(out, "1/true");
}

#[test]
fn options_collection_remove_at_index() {
    let out = run("var s = document.createElement('select'); \
         var o1 = document.createElement('option'); \
         var o2 = document.createElement('option'); \
         s.appendChild(o1); s.appendChild(o2); \
         s.options.remove(0); \
         '' + s.options.length + '/' + (s.options.item(0) === o2);");
    assert_eq!(out, "1/true");
}

#[test]
fn options_collection_length_setter_extends_with_bare_options() {
    let out = run("var s = document.createElement('select'); \
         s.options.length = 3; \
         '' + s.options.length;");
    assert_eq!(out, "3");
}

#[test]
fn options_collection_length_setter_truncates_from_end() {
    let out = run("var s = document.createElement('select'); \
         var o1 = document.createElement('option'); \
         var o2 = document.createElement('option'); \
         var o3 = document.createElement('option'); \
         s.appendChild(o1); s.appendChild(o2); s.appendChild(o3); \
         s.options.length = 1; \
         '' + s.options.length + '/' + (s.options.item(0) === o1);");
    assert_eq!(out, "1/true");
}

#[test]
fn options_collection_length_setter_over_cap_is_noop() {
    // HTML §2.6.4.3 length setter step 2.1 returns for a target above
    // 100,000. The value 2³² − 1 must leave the count unchanged.
    let out = run("var s = document.createElement('select'); \
         s.options.length = 4294967295; \
         '' + s.options.length;");
    assert_eq!(out, "0");
}

#[test]
fn options_collection_length_setter_extended_options_inherit_owner_document() {
    // New options created via `options.length = N` inherit the
    // `<select>`'s owner document so `optionsCollection.item(0).ownerDocument`
    // matches `document` (WHATWG DOM §4.4 "node document").
    let out = run("var s = document.createElement('select'); \
         s.options.length = 1; \
         (s.options.item(0).ownerDocument === document) ? 'same' : 'diff';");
    assert_eq!(out, "same");
}

#[test]
fn options_collection_selected_index_round_trips() {
    let out = run("var s = document.createElement('select'); \
         var o1 = document.createElement('option'); \
         var o2 = document.createElement('option'); \
         s.appendChild(o1); s.appendChild(o2); \
         s.options.selectedIndex = 1; \
         '' + s.selectedIndex;");
    assert_eq!(out, "1");
}

#[test]
fn options_collection_subclass_of_html_collection() {
    // HTMLOptionsCollection.prototype chains to HTMLCollection.prototype.
    // The wrapper exposes the inherited `length` (read) / `item` /
    // `namedItem` getters via the prototype chain.
    let out = run("var s = document.createElement('select'); \
         var p = Object.getPrototypeOf(s.options); \
         var hcp = Object.getPrototypeOf(p); \
         (typeof p.add === 'function' && typeof hcp.item === 'function') ? 'ok' : 'bad';");
    assert_eq!(out, "ok");
}

#[test]
fn options_collection_unbound_fallback_methods_no_op() {
    // Regression: after R2, `cached_form_collection`'s unbound
    // fallback wrapper carries the OptionsCollection prototype, so
    // `unbound.add` / `unbound.remove` / etc. are reachable.  But
    // the backing `LiveCollection` has `CollectionFilter::Snapshot`
    // (no `<select>` root), so the brand check must accept Snapshot
    // as inert and the method bodies must no-op rather than throw.
    let out = run("var s = document.createElement('select'); \
         var optionsGetter = Object.getOwnPropertyDescriptor(\
             Object.getPrototypeOf(s), 'options').get; \
         var unbound = optionsGetter.call({}); \
         try { \
           unbound.add(document.createElement('option')); \
           unbound.remove(0); \
           unbound.length = 5; \
           unbound.selectedIndex = 0; \
           'no-throw'; \
         } catch (e) { 'threw:' + e.message; }");
    assert_eq!(out, "no-throw");
}

#[test]
fn options_collection_unbound_fallback_uses_options_prototype() {
    // Regression: `cached_form_collection`'s unbound fallback (when
    // `require_select_receiver` returns `None`) must allocate the
    // OptionsCollection prototype, not the bare HTMLCollection
    // prototype, so `Object.getPrototypeOf(unbound_options).add`
    // remains defined.  Exercise via the `options` getter `.call()`
    // on a non-select element, which lands in the unbound branch.
    let out = run("var s = document.createElement('select'); \
         var optionsGetter = Object.getOwnPropertyDescriptor(\
             Object.getPrototypeOf(s), 'options').get; \
         var unbound = optionsGetter.call({}); \
         (typeof Object.getPrototypeOf(unbound).add === 'function') \
             ? 'options-proto' : 'bare-html-proto';");
    assert_eq!(out, "options-proto");
}

#[test]
fn options_collection_methods_no_op_when_state_cleared() {
    // An HTMLOptionsCollection wrapper held across `unbind` is inert while
    // the VM stays unbound: its row is kept, and is not read (VM-defined).
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = build_doc(&mut dom);
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    // Allocate the options wrapper into a global, then unbind.
    vm.eval(
        "globalThis.s = document.createElement('option'); \
         globalThis.sel = document.createElement('select'); \
         globalThis.opts = sel.options;",
    )
    .unwrap();
    vm.unbind();
    // Each method should land in the inert branch and return its
    // default (Undefined) without throwing.  Test all four mutable
    // members (add / remove / length= / selectedIndex=).
    let result = vm
        .eval(
            "try { \
               opts.add(s); \
               opts.remove(0); \
               opts.length = 5; \
               opts.selectedIndex = 0; \
               'no-throw'; \
             } catch (e) { 'threw:' + e.message; }",
        )
        .unwrap();
    let JsValue::String(sid) = result else {
        panic!("expected string, got {result:?}");
    };
    let out = vm.inner.strings.get_utf8(sid);
    assert_eq!(out, "no-throw");
}

#[test]
fn options_collection_add_brand_check_rejects_non_options_collection() {
    // `HTMLOptionsCollection.prototype.add.call(otherHtmlCollection, ...)`
    // throws TypeError because the receiver isn't an Options-filter
    // collection.
    let out = run("var s = document.createElement('select'); \
         var addFn = Object.getPrototypeOf(s.options).add; \
         var generic = document.getElementsByTagName('div'); \
         try { addFn.call(generic, document.createElement('option')); 'no-throw'; } \
         catch (e) { e instanceof TypeError ? 'type' : 'other'; }");
    assert_eq!(out, "type");
}
