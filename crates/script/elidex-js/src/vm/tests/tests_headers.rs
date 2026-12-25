//! `Headers` interface tests (WHATWG Fetch §5.2).
//!
//! Covers construction forms, mutation methods, iteration (sort +
//! combine with `set-cookie` exception), name/value validation,
//! and `[Symbol.iterator]` identity.

#![cfg(feature = "engine")]

use super::super::value::JsValue;
use super::super::Vm;

fn eval_bool(vm: &mut Vm, source: &str) -> bool {
    match vm.eval(source).unwrap() {
        JsValue::Boolean(b) => b,
        other => panic!("expected bool, got {other:?}"),
    }
}

fn eval_string(vm: &mut Vm, source: &str) -> String {
    match vm.eval(source).unwrap() {
        JsValue::String(id) => vm.get_string(id),
        other => panic!("expected string, got {other:?}"),
    }
}

fn eval_number(vm: &mut Vm, source: &str) -> f64 {
    match vm.eval(source).unwrap() {
        JsValue::Number(n) => n,
        other => panic!("expected number, got {other:?}"),
    }
}

#[test]
fn ctor_empty_produces_empty_list() {
    let mut vm = Vm::new();
    // `entries().next().done === true` for an empty Headers.
    assert!(eval_bool(
        &mut vm,
        "var h = new Headers(); h.entries().next().done;"
    ));
}

#[test]
fn ctor_from_record_lowercases_name() {
    let mut vm = Vm::new();
    // Record<string, string> init: `"Content-Type": "text/plain"`
    // → stored as `content-type`.
    assert_eq!(
        eval_string(
            &mut vm,
            "var h = new Headers({'Content-Type': 'text/plain'}); h.get('content-type');"
        ),
        "text/plain"
    );
}

#[test]
fn ctor_from_array_of_pairs() {
    let mut vm = Vm::new();
    assert_eq!(
        eval_string(
            &mut vm,
            "var h = new Headers([['X-A', '1'], ['X-B', '2']]); h.get('x-a') + ',' + h.get('x-b');"
        ),
        "1,2"
    );
}

#[test]
fn ctor_from_other_headers_copies_entries() {
    let mut vm = Vm::new();
    assert_eq!(
        eval_string(
            &mut vm,
            "var a = new Headers({'x-a': '1'}); var b = new Headers(a); b.get('x-a');"
        ),
        "1"
    );
}

#[test]
fn ctor_rejects_non_object_primitive() {
    let mut vm = Vm::new();
    // Passing a string primitive → TypeError (WebIDL record coercion).
    assert!(eval_bool(
        &mut vm,
        "var r = false; try { new Headers('str'); } catch (e) { r = e instanceof TypeError; } r;"
    ));
}

#[test]
fn append_multiple_values_joins_with_comma_space() {
    let mut vm = Vm::new();
    assert_eq!(
        eval_string(
            &mut vm,
            "var h = new Headers(); h.append('x-a', '1'); h.append('x-a', '2'); h.get('x-a');"
        ),
        "1, 2"
    );
}

#[test]
fn set_replaces_existing_entries() {
    let mut vm = Vm::new();
    // After two appends + one set, `get` returns only the set value.
    assert_eq!(
        eval_string(
            &mut vm,
            "var h = new Headers(); \
             h.append('x-a', '1'); \
             h.append('x-a', '2'); \
             h.set('x-a', '3'); \
             h.get('x-a');"
        ),
        "3"
    );
}

#[test]
fn delete_removes_every_occurrence() {
    let mut vm = Vm::new();
    // `get` returns null after delete (WHATWG §5.2 "get a header").
    // Compare with `== null` since JsValue::Null serialises to a
    // typeof check below.
    assert_eq!(
        eval_string(
            &mut vm,
            "var h = new Headers(); \
             h.append('x-a', '1'); \
             h.append('x-a', '2'); \
             h.delete('x-a'); \
             typeof h.get('x-a') === 'object' && h.get('x-a') === null ? 'null' : 'not-null';"
        ),
        "null"
    );
}

#[test]
fn has_is_case_insensitive() {
    let mut vm = Vm::new();
    assert!(eval_bool(
        &mut vm,
        "var h = new Headers({'Content-Type': 'x'}); h.has('CONTENT-TYPE');"
    ));
}

#[test]
fn get_set_cookie_returns_each_value_separately() {
    let mut vm = Vm::new();
    // Two separate `Set-Cookie` entries should surface as two
    // array elements (WHATWG §5.2 "get set-cookie"): unlike `get`
    // they are not joined.
    assert_eq!(
        eval_number(
            &mut vm,
            "var h = new Headers(); \
             h.append('set-cookie', 'a=1'); \
             h.append('set-cookie', 'b=2'); \
             h.getSetCookie().length;"
        ),
        2.0
    );
}

#[test]
fn iteration_sorts_by_lowercase_name() {
    let mut vm = Vm::new();
    // Insertion order x-b, x-a, x-c → iteration order x-a, x-b, x-c
    // (sort-and-combine).
    assert_eq!(
        eval_string(
            &mut vm,
            "var h = new Headers(); \
             h.append('x-b', 'B'); \
             h.append('x-a', 'A'); \
             h.append('x-c', 'C'); \
             var names = []; \
             for (var pair of h.entries()) { names.push(pair[0]); } \
             names.join(',');"
        ),
        "x-a,x-b,x-c"
    );
}

#[test]
fn foreach_receives_value_name_headers_args() {
    let mut vm = Vm::new();
    // WHATWG §5.2 `forEach(callback, thisArg)` — callback arity
    // is `(value, name, headers)` per WebIDL §3.7.9 forEach step 8.2.
    assert_eq!(
        eval_string(
            &mut vm,
            "var h = new Headers({'x-a': 'v1'}); \
             var out = ''; \
             h.forEach(function(value, name, headers) { \
                 out = name + '=' + value + ',' + (headers === h); \
             }); \
             out;"
        ),
        "x-a=v1,true"
    );
}

#[test]
fn append_rejects_invalid_name() {
    let mut vm = Vm::new();
    // CR/LF inside a name violates RFC 7230 token.
    assert!(eval_bool(
        &mut vm,
        "var h = new Headers(); var r = false; \
         try { h.append('X\\r\\nY', '1'); } catch (e) { r = e instanceof TypeError; } \
         r;"
    ));
}

#[test]
fn append_rejects_invalid_value_with_nul() {
    let mut vm = Vm::new();
    assert!(eval_bool(
        &mut vm,
        "var h = new Headers(); var r = false; \
         try { h.append('x-a', 'v\\0'); } catch (e) { r = e instanceof TypeError; } \
         r;"
    ));
}

#[test]
fn symbol_iterator_aliases_entries() {
    let mut vm = Vm::new();
    // Per WHATWG §5.2: `Headers.prototype[@@iterator] ===
    // Headers.prototype.entries`.
    assert!(eval_bool(
        &mut vm,
        "Headers.prototype[Symbol.iterator] === Headers.prototype.entries;"
    ));
}

#[test]
fn ctor_consumes_user_iterable_as_sequence() {
    let mut vm = Vm::new();
    // WebIDL `HeadersInit` union (Copilot R17.1): any object whose
    // `[Symbol.iterator]` is callable must be consumed as
    // `sequence<sequence<ByteString>>`, not silently dropped to
    // the record branch.  Custom iterable yields two 2-tuples.
    assert_eq!(
        eval_string(
            &mut vm,
            "var src = { [Symbol.iterator]() { \
                 var i = 0; \
                 var pairs = [['X-A', '1'], ['X-B', '2']]; \
                 return { next() { \
                     return i < pairs.length \
                         ? { value: pairs[i++], done: false } \
                         : { value: undefined, done: true }; \
                 } }; \
             } }; \
             var h = new Headers(src); h.get('x-a') + ',' + h.get('x-b');"
        ),
        "1,2"
    );
}

#[test]
fn ctor_iterable_yielding_non_pair_throws() {
    let mut vm = Vm::new();
    // Inner element must be a length-2 array; a 3-tuple must be
    // rejected (WebIDL `sequence<sequence<ByteString>>` inner
    // arity check routed through `validate_pair_entry`).
    assert!(eval_bool(
        &mut vm,
        "var src = { [Symbol.iterator]() { \
             var done = false; \
             return { next() { \
                 if (done) return { value: undefined, done: true }; \
                 done = true; \
                 return { value: ['a', 'b', 'c'], done: false }; \
             } }; \
         } }; \
         var r = false; try { new Headers(src); } \
         catch (e) { r = e instanceof TypeError; } r;"
    ));
}

#[test]
fn ctor_symbol_iterator_null_falls_through_to_record() {
    let mut vm = Vm::new();
    // `[Symbol.iterator]: null` matches `GetMethod`'s
    // "null/undefined ⇒ no method" rule (ECMA-262 §7.3.10) and must
    // therefore be interpreted as a plain record.
    assert_eq!(
        eval_string(
            &mut vm,
            "var src = { 'x-a': '1' }; \
             Object.defineProperty(src, Symbol.iterator, {value: null, enumerable: false}); \
             var h = new Headers(src); h.get('x-a');"
        ),
        "1"
    );
}

#[test]
fn ctor_symbol_iterator_non_callable_throws() {
    let mut vm = Vm::new();
    // A non-null, non-callable `@@iterator` is a TypeError — the
    // WebIDL union resolution picks the sequence branch and then
    // fails the IsCallable check.
    assert!(eval_bool(
        &mut vm,
        "var src = { [Symbol.iterator]: 42 }; \
         var r = false; try { new Headers(src); } \
         catch (e) { r = e instanceof TypeError; } r;"
    ));
}

#[test]
fn ctor_inner_pair_accepts_custom_iterable() {
    let mut vm = Vm::new();
    // WebIDL `sequence<sequence<ByteString>>`: the inner pair may
    // be any iterable yielding exactly two items — not only a
    // literal two-element Array (R22.1).  Here the outer is an
    // Array, the inner is a user `[Symbol.iterator]` object.
    assert_eq!(
        eval_string(
            &mut vm,
            "var inner = { [Symbol.iterator]() { \
                 var step = 0; \
                 return { next() { \
                     step++; \
                     if (step === 1) return { value: 'X-A', done: false }; \
                     if (step === 2) return { value: '1', done: false }; \
                     return { value: undefined, done: true }; \
                 } }; \
             } }; \
             var h = new Headers([inner]); h.get('x-a');"
        ),
        "1"
    );
}

#[test]
fn ctor_inner_pair_arity_three_throws() {
    let mut vm = Vm::new();
    // Fetch §5.2 checks pair length after Web IDL consumes the sequence.
    assert!(eval_bool(
        &mut vm,
        "globalThis.returnCalled = false; \
         var inner = { [Symbol.iterator]() { \
             var step = 0; \
             return { \
                 next() { \
                     step++; \
                     if (step === 1) return { value: 'a', done: false }; \
                     if (step === 2) return { value: 'b', done: false }; \
                     if (step === 3) return { value: 'c', done: false }; return { done: true }; \
                 }, \
                 return() { \
                     globalThis.returnCalled = true; \
                     return { value: undefined, done: true }; \
                 } \
             }; \
         } }; \
         var threw = false; \
         try { new Headers([inner]); } \
         catch (e) { threw = e instanceof TypeError; } \
         threw && !globalThis.returnCalled;"
    ));
}

#[test]
fn ctor_inner_pair_arity_one_throws() {
    let mut vm = Vm::new();
    // Inner iterable yielding only one item (then done) is also a
    // TypeError.  No IteratorClose here — `done` is normal
    // completion per §7.4.11.
    assert!(eval_bool(
        &mut vm,
        "var inner = { [Symbol.iterator]() { \
             var step = 0; \
             return { next() { \
                 step++; \
                 if (step === 1) return { value: 'only', done: false }; \
                 return { value: undefined, done: true }; \
             } }; \
         } }; \
         var r = false; try { new Headers([inner]); } \
         catch (e) { r = e instanceof TypeError; } r;"
    ));
}

#[test]
fn ctor_honours_array_iterator_override() {
    // WebIDL §3.2.21 step 2 reads the iterator method, including an
    // Array instance's override.
    let mut vm = Vm::new();
    assert!(eval_bool(
        &mut vm,
        "var arr = [['a','1'], ['b','2'], ['c','3']]; \
         arr[Symbol.iterator] = function() { \
             var done = false; \
             return { next: function() { \
                 if (done) return { value: undefined, done: true }; \
                 done = true; \
                 return { value: ['x', '9'], done: false }; \
             } }; \
         }; \
         var h = new Headers(arr); \
         /* override yields only one entry; dense walk would yield three */ \
         h.get('x') === '9' && h.get('a') === null && h.get('b') === null;"
    ));
}

#[test]
fn ctor_validates_pair_length_after_iteration() {
    let mut vm = Vm::new();
    assert!(eval_bool(
        &mut vm,
        "globalThis.returnCalled = false; \
         var src = { [Symbol.iterator]() { \
             var step = 0; \
             return { \
                 next() { \
                     step++; \
                     if (step === 1) return { value: ['a', '1'], done: false }; \
                     if (step === 2) return { value: ['b', 'c', 'd'], done: false }; return { done: true }; \
                 }, \
                 return() { \
                     globalThis.returnCalled = true; \
                     return { value: undefined, done: true }; \
                 } \
             }; \
         } }; \
         var threw = false; \
         try { new Headers(src); } \
         catch (e) { threw = e instanceof TypeError; } \
         threw && !globalThis.returnCalled;"
    ));
}

#[test]
fn headers_ctor_requires_new() {
    super::assert_ctor_requires_new("Headers()", "Headers");
}
#[test]
fn record_rechecks_own_descriptors_in_snapshot_order() {
    let mut vm = Vm::new();
    assert!(eval_bool(&mut vm, "var input = { get a() { delete this.b; Object.defineProperty(this, 'c', {enumerable:true}); this.late = 'late'; return 'A'; }, b:'B' };
        Object.defineProperty(input, 'c', {configurable:true, enumerable:false, value:'C'});
        var h = new Headers(input);
        h.get('a') === 'A' && !h.has('b') && h.get('c') === 'C' && !h.has('late');"));
}

#[test]
fn record_includes_typed_array_indices_and_skips_sparse_array_holes() {
    let mut vm = Vm::new();
    assert!(eval_bool(
        &mut vm,
        "
        function asRecord(input) {
            Object.defineProperty(input, Symbol.iterator, {value: null});
            return new Headers(input);
        }
        var typed = asRecord(new Uint8Array([65, 66]));
        var sparse = asRecord(['a', , 'c']);
        typed.get('0') === '65' && typed.get('1') === '66' &&
            sparse.get('0') === 'a' && !sparse.has('1') && sparse.get('2') === 'c';
    "
    ));
}

#[test]
fn headers_record_omits_argument_deleted_before_construction() {
    let mut vm = Vm::new();
    assert!(eval_bool(
        &mut vm,
        "
        function build(value) {
            'use strict';
            Object.defineProperty(arguments, Symbol.iterator, {value: null});
            delete arguments[0];
            return new Headers(arguments);
        }
        !build('removed').has('0');
    "
    ));
}

#[test]
fn headers_record_omits_argument_deleted_during_value_conversion() {
    let mut vm = Vm::new();
    assert!(eval_bool(
        &mut vm,
        "
        function build(first, second) {
            'use strict';
            var args = arguments;
            Object.defineProperty(args, Symbol.iterator, {value: null});
            first.toString = function() { delete args[1]; return 'kept'; };
            Object.defineProperty(args, '0', {value: first, enumerable: true, configurable: true});
            Object.defineProperty(args, '1', {value: second, enumerable: true, configurable: true});
            return new Headers(args);
        }
        var headers = build({}, 'removed');
        headers.get('0') === 'kept' && !headers.has('1');
    "
    ));
}

#[test]
fn record_rejects_enumerable_symbol_before_reading_its_value() {
    let mut vm = Vm::new();
    assert!(eval_bool(
        &mut vm,
        "var key = Symbol(), reads = 0, rejected = false, input = {};
        Object.defineProperty(input, key, {enumerable:true, get() { reads++; return 'v'; }});
        try { new Headers(input); } catch(e) { rejected = e instanceof TypeError; }
        rejected && reads === 0;"
    ));
}

#[test]
fn headers_init_captures_next_once_at_both_sequence_levels() {
    let mut vm = Vm::new();
    assert!(eval_bool(&mut vm, "var reads = 0;
        function sequence(values) { return { [Symbol.iterator]() { var i = 0, seen = false; return {
            get next() { if (seen) throw new Error('second read'); seen = true; reads++;
                return function() { return i < values.length ? {value:values[i++]} : {done:true}; }; }
        }; } }; }
        new Headers(sequence([sequence(['x','v'])])).get('x') === 'v' && reads === 2;"));
}

#[test]
fn record_stops_materializing_dense_names_at_first_throw() {
    let mut vm = Vm::new();
    assert!(vm.inner.strings.lookup("4137").is_none());
    assert!(eval_bool(
        &mut vm,
        "var input = [], marker = {}, caught = false;
         for (var i = 0; i < 4200; ++i) input.push('ok');
         Object.defineProperty(input, Symbol.iterator, {value:null});
         Object.defineProperty(input, '0', {enumerable:true, get(){ throw marker; }});
         try { new Headers(input); } catch (e) { caught = e === marker; }
         caught;"
    ));
    assert!(vm.inner.strings.lookup("4137").is_none());
}

#[test]
fn record_rechecks_dense_indices_after_byte_string_conversion() {
    let mut vm = Vm::new();
    assert!(eval_bool(
        &mut vm,
        "var input = [{toString() {
            delete input[1];
            Object.defineProperty(input, '2', {enumerable:true, value:'changed'});
            input[3] = 'late';
            return 'first';
        }}, 'removed', 'old'];
        Object.defineProperty(input, Symbol.iterator, {value:null});
        var h = new Headers(input);
        h.get('0') === 'first' && !h.has('1') && h.get('2') === 'changed' && !h.has('3');"
    ));
}

#[test]
fn record_rejects_invalid_byte_string_key_before_get() {
    let mut vm = Vm::new();
    assert!(eval_bool(
        &mut vm,
        "var input = {}, calls = 0, rejected = false;
         Object.defineProperty(input, 'Ā', {enumerable:true, get(){ calls++; return 'x'; }});
         try { new Headers(input); } catch(e) { rejected = e instanceof TypeError; }
         rejected && calls === 0;"
    ));
}

#[test]
fn record_keeps_source_across_gc_during_value_conversion() {
    use super::super::{coerce, value::NativeContext, webidl_record::convert_string_record};

    // Native dispatch disables GC. Exercise the shared converter directly.
    let mut vm = Vm::new();
    let JsValue::Object(source) = vm
        .eval(
            "({
                get a() { return {toString() { return ({value:'A'}).value; }}; },
                get b() { return this.last; },
                last: 'B'
            })",
        )
        .unwrap()
    else {
        panic!("expected a record");
    };
    vm.inner.gc_enabled = true;
    let before = vm.inner.stack.len();
    let entries = convert_string_record(
        &mut NativeContext::new_call(&mut vm.inner),
        source,
        |ctx, value| {
            if matches!(value, JsValue::Object(_)) {
                ctx.vm.force_gc_before_next_alloc = true;
                let result = coerce::to_string(ctx.vm, value)?;
                assert!(!ctx.vm.force_gc_before_next_alloc);
                return Ok(result);
            }
            coerce::to_string(ctx.vm, value)
        },
    )
    .unwrap();
    assert_eq!(vm.inner.stack.len(), before);
    assert_eq!(entries.len(), 3);
    assert_eq!(vm.get_string(entries[0].1), "A");
    assert_eq!(vm.get_string(entries[1].1), "B");
}

#[test]
fn record_includes_boxed_string_indices() {
    let mut vm = Vm::new();
    assert!(eval_bool(
        &mut vm,
        "var input = new String('ab');
         Object.defineProperty(input, Symbol.iterator, {value:null});
         var h = new Headers(input);
         h.get('0') === 'a' && h.get('1') === 'b' && !h.has('length');"
    ));
}

#[test]
fn header_normalization_trims_http_whitespace() {
    // Fetch §2.2.2 #concept-header-value-normalize.
    assert!(eval_bool(
        &mut Vm::new(),
        r"
        const value = '\n \t\rvalue\r\n \t';
        const record = new Headers({x:value});
        const pairs = new Headers([['x', value]]);
        const request = new Request('http://example.com/', {headers:{x:value}});
        const response = new Response(null, {headers:{x:value}});
        const h = new Headers();
        h.append('x', value);
        h.set('y', '\t\n \r');
        h.set('z', '\fvalue\f');
        [record,pairs,request.headers,response.headers,h].every(obj => obj.get('x') === 'value')
            && h.get('y') === '' && h.get('z') === '\fvalue\f';
    "
    ));
}

#[test]
fn header_normalization_rejects_internal_newlines_and_nul() {
    assert!(eval_bool(
        &mut Vm::new(),
        r"
        const h = new Headers({x:'original'});
        ['a\rb','a\nb','a\r\nb','\x00a','a\x00'].every(value => {
            try { h.set('x', value); } catch (e) {
                return e instanceof TypeError && h.get('x') === 'original';
            }
            return false;
        });
    "
    ));
}

#[test]
fn header_record_includes_token_list_indices() {
    // Web IDL §3.2.23 steps 3–4 and §3.9.6 step 2.
    super::super::test_helpers::with_page(|vm| {
        assert!(eval_bool(
            vm,
            r"
            const element = document.createElement('div');
            element.className = 'a b';
            const tokens = element.classList;
            const proto = Object.getPrototypeOf(tokens);
            Object.defineProperty(proto, Symbol.iterator, {value:null});
            proto[2] = 'inherited';
            const headers = new Headers(tokens);
            headers.get('0') === 'a' && headers.get('1') === 'b' && !headers.has('2');
        "
        ));
    });
}
