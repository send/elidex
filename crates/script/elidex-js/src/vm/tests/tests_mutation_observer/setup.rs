//! Phase C2 / C3 — constructor, brand checks, and `observe()` init
//! parsing (including TypeError shape for invalid args).
//!
//! Companion to [`super::delivery`] (C4 + later additions, where the
//! actual `MutationRecord` plumbing is exercised) and
//! [`super::lifecycle`] (C5 unbind + rebind).

use super::super::super::value::JsValue;
use super::super::super::Vm;
use super::{run, run_throws};

// --- C2 — prototype + constructor brand check -----------------------

#[test]
fn mutation_observer_prototype_installed() {
    let mut vm = Vm::new();
    assert!(
        vm.inner.mutation_observer_prototype.is_some(),
        "MutationObserver.prototype must be allocated during register_globals"
    );
    // Global binding present.  `typeof X === 'function'` evaluates
    // to `false` (not a ReferenceError) for an undeclared `X`, so
    // `.is_ok()` alone would pass even if `MutationObserver` were
    // never installed — assert the returned value is `true`
    // instead (Copilot R3 PR #168).
    let result = vm
        .eval("typeof MutationObserver === 'function'")
        .expect("typeof expression must not throw");
    assert_eq!(
        result,
        JsValue::Boolean(true),
        "`MutationObserver` global binding must be installed by register_globals"
    );
}

#[test]
fn mutation_observer_constructor_creates_instance() {
    let out = run("var mo = new MutationObserver(function(){}); typeof mo;");
    assert_eq!(out, "object");
}

#[test]
fn mutation_observer_constructor_without_host_data_throws() {
    // Regression: prior implementation called `ctx.host()`
    // unconditionally, panicking when JS executed before
    // `Vm::install_host_data` (e.g. embedder ergonomics tests or
    // any pre-bind `vm.eval`).  The constructor must surface a
    // TypeError instead so `try { new MutationObserver(...) }
    // catch (e) {}` works pre-init.
    let mut vm = Vm::new();
    let err = vm
        .eval("new MutationObserver(function(){})")
        .expect_err("constructor must error pre-install_host_data");
    let err_text = format!("{err:?}");
    assert!(
        err_text.contains("host environment is not initialised"),
        "expected pre-init TypeError, got: {err_text}"
    );
}

#[test]
fn mutation_observer_constructor_requires_callable() {
    let err = run_throws("new MutationObserver(123);");
    assert!(
        err.contains("not of type 'Function'"),
        "expected MutationObserver callable TypeError, got: {err}"
    );
}

#[test]
fn mutation_observer_constructor_bare_call_throws() {
    let err = run_throws("MutationObserver(function(){});");
    assert!(
        err.contains("'new' operator"),
        "expected bare-call TypeError, got: {err}"
    );
}

#[test]
fn mutation_observer_instanceof_works() {
    let out = run("var mo = new MutationObserver(function(){}); \
         (mo instanceof MutationObserver) ? 'yes' : 'no';");
    assert_eq!(out, "yes");
}

#[test]
fn mutation_observer_method_brand_check_disconnect() {
    let err = run_throws("MutationObserver.prototype.disconnect.call({});");
    assert!(
        err.contains("Illegal invocation"),
        "expected brand-check TypeError, got: {err}"
    );
}

#[test]
fn mutation_observer_method_brand_check_take_records() {
    let err = run_throws("MutationObserver.prototype.takeRecords.call({});");
    assert!(
        err.contains("Illegal invocation"),
        "expected brand-check TypeError, got: {err}"
    );
}

#[test]
fn mutation_observer_method_brand_check_observe() {
    let err =
        run_throws("MutationObserver.prototype.observe.call({}, document, {childList:true});");
    assert!(
        err.contains("Illegal invocation"),
        "expected brand-check TypeError, got: {err}"
    );
}

#[test]
fn mutation_observer_take_records_initially_empty() {
    let out = run("var mo = new MutationObserver(function(){}); \
         var r = mo.takeRecords(); \
         Array.isArray(r) + ':' + r.length;");
    assert_eq!(out, "true:0");
}

#[test]
fn mutation_observer_disconnect_returns_undefined() {
    let out = run("var mo = new MutationObserver(function(){}); \
         typeof mo.disconnect();");
    assert_eq!(out, "undefined");
}

// --- C3 — observe / init parsing / TypeErrors ----------------------

#[test]
fn mutation_observer_observe_returns_undefined() {
    let out = run("var mo = new MutationObserver(function(){}); \
         typeof mo.observe(document, {childList:true});");
    assert_eq!(out, "undefined");
}

#[test]
fn mutation_observer_observe_requires_at_least_one_flag() {
    // DOM §4.3.1 observe step 3 rejects options with no enabled mutation type.
    let err = run_throws(
        "var mo = new MutationObserver(function(){}); \
         mo.observe(document, {});",
    );
    assert!(
        err.contains("at least one"),
        "expected 'at least one' TypeError, got: {err}"
    );
}

#[test]
fn mutation_observer_observe_target_must_be_node() {
    let err = run_throws(
        "var mo = new MutationObserver(function(){}); \
         mo.observe({}, {childList:true});",
    );
    assert!(
        err.contains("not of type 'Node'"),
        "expected non-Node TypeError, got: {err}"
    );
}

#[test]
fn mutation_observer_observe_requires_two_arguments() {
    // Deviation: the IDL has `optional MutationObserverInit options = {}`, but
    // both required.  Match Chrome/Firefox arg-count error message
    // before falling through to per-argument coercion errors.
    let err_zero = run_throws("var mo = new MutationObserver(function(){}); mo.observe();");
    assert!(
        err_zero.contains("2 arguments required") && err_zero.contains("only 0 present"),
        "expected '2 arguments required, but only 0 present', got: {err_zero}"
    );
    let err_one = run_throws("var mo = new MutationObserver(function(){}); mo.observe(document);");
    assert!(
        err_one.contains("2 arguments required") && err_one.contains("only 1 present"),
        "expected '2 arguments required, but only 1 present', got: {err_one}"
    );
}

#[test]
fn mutation_observer_observe_attributes_implicit_via_old_value() {
    // DOM §4.3.1 observe step 1 enables omitted attributes for attributeOldValue.
    let out = run("var mo = new MutationObserver(function(){}); \
         try { mo.observe(document, {attributeOldValue:true}); 'ok' } \
         catch(e) { 'threw: ' + e.message; }");
    assert_eq!(out, "ok");
}

#[test]
fn mutation_observer_observe_character_data_implicit_via_old_value() {
    // DOM §4.3.1 observe step 2 enables omitted characterData for characterDataOldValue.
    let out = run("var mo = new MutationObserver(function(){}); \
         try { mo.observe(document, {characterDataOldValue:true}); 'ok' } \
         catch(e) { 'threw: ' + e.message; }");
    assert_eq!(out, "ok");
}

#[test]
fn mutation_observer_observe_explicit_attributes_false_with_old_value_throws() {
    // Steps 4–6 require a TypeError. The field names in the messages are VM-defined.
    // DOM §4.3.1 observe step 4 rejects attributeOldValue: true with attributes: false.
    let err = run_throws(
        "var mo = new MutationObserver(function(){}); \
         mo.observe(document, {childList:true, attributes:false, attributeOldValue:true});",
    );
    assert!(
        err.contains("'attributeOldValue'") && err.contains("'attributes'"),
        "expected attributeOldValue/attributes mismatch TypeError, got: {err}"
    );
}

#[test]
fn mutation_observer_observe_explicit_attributes_false_with_filter_throws() {
    // DOM §4.3.1 observe step 5 rejects attributeFilter with attributes: false.
    let err = run_throws(
        "var mo = new MutationObserver(function(){}); \
         mo.observe(document, {childList:true, attributes:false, attributeFilter:['class']});",
    );
    assert!(
        err.contains("'attributeFilter'") && err.contains("'attributes'"),
        "expected attributeFilter/attributes mismatch TypeError, got: {err}"
    );
}

#[test]
fn mutation_observer_observe_explicit_character_data_false_with_old_value_throws() {
    // DOM §4.3.1 observe step 6 rejects characterDataOldValue: true with characterData: false.
    let err = run_throws(
        "var mo = new MutationObserver(function(){}); \
         mo.observe(document, {childList:true, characterData:false, characterDataOldValue:true});",
    );
    assert!(
        err.contains("'characterDataOldValue'") && err.contains("'characterData'"),
        "expected characterDataOldValue/characterData mismatch TypeError, got: {err}"
    );
}

#[test]
fn mutation_observer_observe_attribute_filter_non_iterable_throws() {
    // WebIDL §3.2.21 sequence conversion: a non-iterable
    // `attributeFilter` must TypeError, not silently fall through to
    // a stale-empty filter.
    let err = run_throws(
        "var mo = new MutationObserver(function(){}); \
         mo.observe(document, {attributeFilter: 'class'});",
    );
    assert!(
        err.contains("'attributeFilter' is not iterable"),
        "expected attributeFilter non-iterable TypeError, got: {err}"
    );
    let err = run_throws(
        "var mo = new MutationObserver(function(){}); \
         mo.observe(document, {attributeFilter: 42});",
    );
    assert!(
        err.contains("'attributeFilter' is not iterable"),
        "expected attributeFilter non-iterable TypeError, got: {err}"
    );
}

#[test]
fn attribute_filter_rejects_array_like_without_reading_length() {
    // Web IDL §3.2.21 steps 2–3. Even hostile lengths are irrelevant.
    assert_eq!(
        run(r"
        var mo = new MutationObserver(function(){});
        var count = 0;
        for (var filter of [{length:-1}, {length:NaN}, {length:4294967296},
                           {get length(){throw 1;}}, {[Symbol.iterator]:null},
                           {[Symbol.iterator]:1}, {[Symbol.iterator](){return 1;}}]) {
            try { mo.observe(document, {attributeFilter:filter}); }
            catch(e) { if (e instanceof TypeError) count++; }
        }
        String(count)
    "),
        "7"
    );
}

#[test]
fn attribute_filter_honors_array_iterator_and_converts_before_next() {
    assert_eq!(
        run(r"
        var el = document.createElement('div');
        var mo = new MutationObserver(function(){});
        var filter = ['id'], trace = '';
        filter[Symbol.iterator] = function() {
            trace += this === filter ? 'i' : 'x';
            var done = false;
            return {next() {
                trace += 'n';
                if (done) return {done:true};
                done = true;
                return {value:{toString(){ trace += 's'; return 'title'; }}};
            }};
        };
        mo.observe(el, {attributeFilter:filter, get attributes(){trace += 'a'; return true;}});
        el.setAttribute('id', 'x');
        el.setAttribute('title', 'y');
        var q = mo.takeRecords();
        trace + ':' + q.length + ':' + (q.length && q[0].attributeName)
    "),
        "insna:1:title"
    );
}

#[test]
fn attribute_filter_conversion_failure_preserves_registration() {
    // Web IDL §3.2.21.1 step 3.3 propagates the conversion error directly.
    assert_eq!(
        run(r"
        var el = document.createElement('div');
        var mo = new MutationObserver(function(){});
        mo.observe(el, {attributeFilter:['id']});
        var token = {}, trace = '';
        var filter = {[Symbol.iterator]() { return {
            next(){ trace += 'n'; return {value:{toString(){throw token;}}}; },
            return(){ trace += 'r'; return {}; }
        }; }};
        try { mo.observe(el, {attributeFilter:filter, get attributes(){ trace += 'a'; }}); }
        catch(e) { if (e === token) trace += 't'; }
        el.setAttribute('id', 'x');
        trace + mo.takeRecords().length
    "),
        "nt1"
    );
}

#[test]
fn attribute_filter_caps_yielded_items_and_closes_iterator() {
    assert_eq!(
        run(r"
        var mo = new MutationObserver(function(){});
        var count = 0, closed = 0, filter = {get length(){throw 1;}};
        filter[Symbol.iterator] = function(){ return {
            next(){ return {value:'id', done:++count > 65537}; },
            return(){ closed++; return {}; }
        }; };
        var result = 'no error';
        try { mo.observe(document, {attributeFilter:filter}); }
        catch(e) { result = e.name + ':' + count + ':' + closed; }
        result
    "),
        "TypeError:65537:1"
    );
}

#[test]
fn mutation_observer_observe_attribute_filter_implies_attributes() {
    let out = run("var mo = new MutationObserver(function(){}); \
         try { mo.observe(document, {attributeFilter: ['class']}); 'ok' } \
         catch(e) { 'threw: ' + e.message; }");
    assert_eq!(out, "ok");
}

// --- Argument validation edge cases ----------------------------------

#[test]
fn mutation_observer_observe_null_target_throws() {
    let err = run_throws(
        "var mo = new MutationObserver(function(){}); \
         mo.observe(null, {childList:true});",
    );
    assert!(
        err.contains("not of type 'Node'"),
        "expected null-target TypeError, got: {err}"
    );
}

#[test]
fn mutation_observer_observe_null_options_uses_defaults() {
    // WebIDL §3.2.17: null and undefined both yield the default-init
    // dictionary; the subsequent at-least-one-flag check then fires.
    let err = run_throws(
        "var mo = new MutationObserver(function(){}); \
         mo.observe(document, null);",
    );
    assert!(
        err.contains("at least one"),
        "null options should default-init then fail at-least-one-flag, got: {err}"
    );
}

#[test]
fn mutation_observer_ctor_requires_new() {
    super::super::assert_ctor_requires_new("MutationObserver(function(){})", "MutationObserver");
}

// DOM §4.3.1 observe steps 1–2 use member presence to enable the type.
// §4.3.2 queue a mutation record step 3.2.3 uses its value for oldValue.
fn check_old_value_option(target: &str, kind: &str, options: &str, expected: &str) {
    let script = format!(
        r"
        var el = document.createElement('div');
        el.setAttribute('title', 'before');
        var text = document.createTextNode('before');
        var mo = new MutationObserver(function() {{}});
        mo.observe({target}, {{{options}}});
        el.setAttribute('title', 'after');
        text.data = 'after';
        var q = mo.takeRecords();
        q.length === 1 && q[0].target === {target} && q[0].type === '{kind}' &&
            q[0].oldValue === {expected} ? 'ok' : 'wrong record'
    "
    );
    assert_eq!(run(&script), "ok", "{kind}, {options}");
}

#[test]
fn observe_attribute_old_value_false_enables_omitted_attributes() {
    check_old_value_option("el", "attributes", "attributeOldValue:false", "null");
}

#[test]
fn observe_character_data_old_value_false_enables_omitted_character_data() {
    check_old_value_option(
        "text",
        "characterData",
        "characterDataOldValue:false",
        "null",
    );
}

#[test]
fn observe_child_list_does_not_mask_implicit_attributes() {
    check_old_value_option(
        "el",
        "attributes",
        "childList:true, attributeOldValue:false",
        "null",
    );
}

#[test]
fn observe_child_list_does_not_mask_implicit_character_data() {
    check_old_value_option(
        "text",
        "characterData",
        "childList:true, characterDataOldValue:false",
        "null",
    );
}

#[test]
fn observe_true_old_value_delivers_the_previous_value() {
    check_old_value_option("el", "attributes", "attributeOldValue:true", "'before'");
    check_old_value_option(
        "text",
        "characterData",
        "characterDataOldValue:true",
        "'before'",
    );
}

#[test]
fn observe_explicit_false_type_stays_disabled() {
    assert_eq!(
        run(r"
        var el = document.createElement('div');
        var text = document.createTextNode('before');
        var mo = new MutationObserver(function(){});
        mo.observe(el, {childList:true, attributes:false, attributeOldValue:false});
        mo.observe(text, {childList:true, characterData:false, characterDataOldValue:false});
        el.setAttribute('title', 'after');
        text.data = 'after';
        mo.takeRecords().length === 0 ? 'ok' : 'unexpected record'
    "),
        "ok"
    );
}

#[test]
fn observe_empty_filter_enables_attributes_but_matches_no_names() {
    assert_eq!(
        run(r"
        var el = document.createElement('div');
        var mo = new MutationObserver(function(){});
        mo.observe(el, {attributeFilter:[]});
        el.setAttribute('title', 'after');
        mo.takeRecords().length === 0 ? 'ok' : 'unexpected record'
    "),
        "ok"
    );
}

#[test]
fn observe_reads_each_member_once_and_treats_undefined_as_absent() {
    assert_eq!(
        run(r"
        var a = 0, c = 0, f = 0, attrs = 0, data = 0, children = 0, subtree = 0;
        var mo = new MutationObserver(function(){});
        var options = {
            get attributes() { attrs++; return undefined; },
            get characterData() { data++; return undefined; },
            get childList() { children++; return undefined; },
            get subtree() { subtree++; return undefined; },
            get attributeOldValue() { a++; return undefined; },
            get characterDataOldValue() { c++; return undefined; },
            get attributeFilter() { f++; return undefined; }
        };
        var rejected = false;
        try { mo.observe(document, options); } catch (e) { rejected = e instanceof TypeError; }
        rejected && a === 1 && c === 1 && f === 1 &&
            attrs === 1 && data === 1 && children === 1 && subtree === 1 ? 'ok' : 'wrong conversion'
    "),
        "ok"
    );
}

// Web IDL §3.2.17 step 4.1 interleaves each Get with its conversion.
#[test]
fn observe_converts_members_in_lexicographical_order() {
    assert_eq!(
        run(r"
        var trace = '';
        new MutationObserver(function(){}).observe(document, {
            get subtree() { trace += 's'; },
            get childList() { trace += 'l'; return true; },
            get characterDataOldValue() { trace += 'o'; },
            get characterData() { trace += 'c'; },
            get attributes() { trace += 'a'; },
            get attributeOldValue() { trace += 'v'; },
            get attributeFilter() {
                trace += 'f';
                return [{ toString: function() { trace += 't'; return 'id'; } }];
            }
        });
        trace
    "),
        "ftvacols"
    );
}

#[test]
fn observe_failed_filter_conversion_stops_before_later_getters() {
    assert_eq!(
        run(r"
        var trace = '';
        try {
            new MutationObserver(function(){}).observe(document, {
                get attributeFilter() { trace += 'filter'; return null; },
                get attributeOldValue() { trace += 'old'; },
                get childList() { throw 'late'; }
            });
        } catch (e) { trace += e instanceof TypeError ? ':TypeError' : ':wrong'; }
        trace
    "),
        "filter:TypeError"
    );
}

#[test]
fn observe_undefined_type_is_absent_and_null_old_value_is_present() {
    for options in [
        "attributes:undefined, attributeOldValue:false",
        "attributeOldValue:null",
    ] {
        check_old_value_option("el", "attributes", options, "null");
    }
    for options in [
        "characterData:undefined, characterDataOldValue:false",
        "characterDataOldValue:null",
    ] {
        check_old_value_option("text", "characterData", options, "null");
    }
}

#[test]
fn observe_null_type_is_explicit_false_and_undefined_filter_is_absent() {
    assert_eq!(
        run(r"
        var el = document.createElement('div');
        var text = document.createTextNode('before');
        var mo = new MutationObserver(function(){});
        mo.observe(el, {childList:true, attributes:null, attributeOldValue:false, attributeFilter:undefined});
        mo.observe(text, {childList:true, characterData:null, characterDataOldValue:false});
        el.setAttribute('title', 'after');
        text.data = 'after';
        mo.takeRecords().length === 0 ? 'ok' : 'unexpected record'
    "),
        "ok"
    );
}

#[test]
fn observe_null_filter_throws_even_with_child_list() {
    assert_eq!(
        run(r"
        var result = 'accepted';
        try {
            new MutationObserver(function(){}).observe(document, {childList:true, attributeFilter:null});
        } catch (e) { result = e instanceof TypeError ? 'TypeError' : 'wrong error'; }
        result
    "),
        "TypeError"
    );
}
