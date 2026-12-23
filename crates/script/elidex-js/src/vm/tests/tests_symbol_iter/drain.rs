//! ECMA-262 §7.4.2–3 and §7.4.10. Each acquisition owns its next method.

use super::super::{eval_string, tests_eval_result_root_gc::install_arm_gc, Vm};
use crate::vm::value::JsValue;

fn check_stack(source: &str, expected: &str) {
    let mut vm = Vm::new();
    install_arm_gc(&mut vm);
    let base = vm.inner.stack.len();
    let JsValue::String(id) = vm.eval(source).unwrap() else {
        panic!("expected string");
    };
    assert_eq!(vm.get_string(id), expected);
    assert_eq!(vm.inner.stack.len(), base);
    assert!(!vm.inner.force_gc_before_next_alloc);
}

#[test]
fn spread_keeps_iterator_and_fresh_method_through_getters() {
    for getter in ["done", "value"] {
        let source = r"
            var reads = 0, calls = 0, collections = 0;
            function probe(where) {
                if (where === 'GETTER' && calls === 1) {
                    __armGc();
                    var junk = [];
                    for (var j = 0; j < 32; j++) junk.push({j:j});
                    collections++;
                }
            }
            var source = {
                [Symbol.iterator]() {
                    return {
                        tag: 42,
                        get next() {
                            if (++reads !== 1) throw 'second read';
                            return function() {
                                if (this.tag !== 42 || ++calls > 3) throw 'receiver';
                                return {
                                    get done() { probe('done'); return calls === 3; },
                                    get value() {
                                        if (calls === 3) throw 'exhausted';
                                        probe('value');
                                        return calls;
                                    }
                                };
                            };
                        }
                    };
                }
            };
            "
        .replace("GETTER", getter);
        for consume in [
            "var a = [...source];",
            "function f(x,y) { return [x,y]; } var a = f(...source);",
            "var a; class Base { constructor(x,y) { a = [x,y]; } }
             class Derived extends Base { constructor() { super(...source); } }
             new Derived();",
        ] {
            check_stack(
                &format!("{source} {consume} [a.join('-'), reads, calls, collections].join(',');"),
                "1-2,1,3,1",
            );
        }
    }
}

#[test]
fn spread_failure_skips_return_lookup_later_arguments_and_constructor() {
    for step in [
        "throw 'step';",
        "return { get done() { throw 'step'; } };",
        "return { get value() { throw 'step'; } };",
    ] {
        for consume in [
            "[...it, log.push('later')];",
            "new Derived();",
            "function f(){ log.push('body'); } f(...it, log.push('later'));",
            "new Base(...it, log.push('later'));",
        ] {
            let source = format!(
                "var log = [];
                 var it = {{
                    [Symbol.iterator]() {{ return this; }},
                    next() {{ log.push('next'); {step} }},
                    get return() {{ log.push('lookup'); throw 'close'; }}
                 }};
                 class Base {{ constructor() {{ log.push('base'); }} }}
                 class Derived extends Base {{
                    constructor() {{ super(...it, log.push('later')); }}
                 }}
                 try {{ {consume} }} catch(e) {{ log.push(e); }}
                 log.join(',');"
            );
            check_stack(&source, "next,step");
        }
    }
}

const SOURCE: &str = r"
    var reads = 0;
    var source = {
        [Symbol.iterator]() { return this; },
        get next() {
            var id = ++reads, count = 0;
            if (reads > 2) throw 'extra read';
            return function() {
                if (this !== source) throw 'receiver';
                return {value: 10 * id + ++count, done: count > 3};
            };
        }
    };
";

#[test]
fn each_acquisition_has_an_independent_method() {
    for body in [
        "var a = Array.from(source), b = Array.from(source);",
        "var [x,...rest] = source; var a = [x,...rest], b = [...source];",
        "function* g() { for (var x of source) yield x; }
         var outer = g(), first = outer.next().value, b = [...source];
         var a = [first,...outer];",
        "function* g() { yield* source; }
         var outer = g(), first = outer.next().value, b = [...source];
         var a = [first,...outer];",
    ] {
        let code = format!("{SOURCE} {body} [a.join('-'), b.join('-'), reads].join(',');");
        assert_eq!(eval_string(&code), "11-12-13,21-22-23,2", "{body}");
    }
}

#[test]
fn replacing_next_does_not_change_the_record_and_break_closes_once() {
    check_stack(
        r"
        var closes = 0, values = [];
        var it = {
            [Symbol.iterator]() { return this; },
            next() {
                this.next = function() { throw 'replacement'; };
                return {value: values.length + 1, done: false};
            },
            return() { if (this === it) closes++; return {}; }
        };
        for (var x of it) {
            values.push(x);
            if (x >= 2) break;
        }
        [values.join('-'), closes].join(',');
        ",
        "1-2,1",
    );
}

#[test]
fn abrupt_steps_restore_stack_and_preserve_exception_identity() {
    for (factory, expected) in [
        ("0", "type"),
        ("{get next(){throw marker;}}", "same"),
        ("{next(){throw marker;}}", "same"),
        ("{next(){return 1;}}", "type"),
        ("{next(){return {get done(){throw marker;}};}}", "same"),
        ("{next(){return {get value(){throw marker;}};}}", "same"),
    ] {
        for drain in ["[...src]", "Array.from(src)", "var [x,...r] = src"] {
            check_stack(
                &format!(
                    "var marker = {{}}, result = 'miss';
                     var src = {{[Symbol.iterator]() {{ return {factory}; }}}};
                     try {{ {drain}; }} catch(e) {{
                         result = e === marker ? 'same' : e.name === 'TypeError' ? 'type' : 'other';
                     }}
                     result;"
                ),
                expected,
            );
        }
    }
}

#[test]
fn aggregate_error_collects_with_one_lookup() {
    let code = format!(
        "{SOURCE} var e = new AggregateError(source); [e.errors.join('-'),reads].join(',');"
    );
    assert_eq!(eval_string(&code), "11-12-13,1");
}

#[cfg(feature = "engine")]
#[test]
fn typed_array_constructor_and_from_capture_separate_methods() {
    let code = format!(
        "{SOURCE} var a = new Uint8Array(source), b = Uint8Array.from(source);
                       [a[0],a[2],b[0],b[2],reads].join(',');"
    );
    assert_eq!(eval_string(&code), "11,13,21,23,2");
}

#[cfg(feature = "engine")]
#[test]
fn url_search_params_inner_pair_reads_next_once() {
    check_stack(
        r"
        var reads = 0;
        var pair = {
            [Symbol.iterator]() { return this; },
            get next() {
                if (++reads > 1) throw 'second read';
                var i = 0;
                return function() { return {value: ++i, done:i > 2}; };
            }
        };
        new URLSearchParams([pair]).toString() + ':' + reads;
        ",
        "1=2:1",
    );
}

#[test]
fn mapped_values_survive_collection() {
    use crate::vm::natives_array_hof::drain_iterator;
    use crate::vm::value::{NativeContext, PropertyKey};

    let mut vm = Vm::new();
    install_arm_gc(&mut vm);
    let mapper = vm
        .eval(
            r"
        (function(value) {
            if (value === 2) {
                __armGc();
                var junk = [];
                for (var i = 0; i < 32; i++) junk.push({i:i});
            }
            return {item:value};
        })
    ",
        )
        .unwrap();
    let JsValue::Object(map_fn) = mapper else {
        panic!("missing mapper");
    };
    vm.set_global("mapper", mapper);
    let iter = vm.eval("[1, 2][Symbol.iterator]()").unwrap();
    let base = vm.inner.stack.len();
    // Bypass the native call boundary, which disables GC for Array.from.
    let values = drain_iterator(
        &mut NativeContext::new_call(&mut vm.inner),
        iter,
        Some(map_fn),
        JsValue::Undefined,
    )
    .unwrap();
    assert!(!vm.inner.force_gc_before_next_alloc);
    assert_eq!(vm.inner.stack.len(), base);
    assert_eq!(values.len(), 2);
    let key = PropertyKey::String(vm.inner.strings.intern("item"));
    for (value, expected) in values.into_iter().zip([1.0, 2.0]) {
        let JsValue::Object(id) = value else {
            panic!("missing mapped value");
        };
        assert_eq!(
            vm.inner.get_property_value(id, key).unwrap().as_number(),
            Some(expected)
        );
    }
}

#[test]
fn suspended_for_of_keeps_the_same_next_method_across_gc() {
    let mut vm = Vm::new();
    let first = vm
        .eval(
            r"
        globalThis.reads = 0;
        function* g() {
            for (var item of {
                [Symbol.iterator]() {
                    return {
                        marker: 42,
                        get next() {
                            if (++reads > 1) throw 'second lookup';
                            var step = 0;
                            return function() {
                                if (this.marker !== 42) throw 'wrong receiver';
                                return {value: ++step, done: step > 2};
                            };
                        }
                    };
                }
            }) {
                yield item;
            }
        }
        globalThis.it = g();
        it.next().value;
        ",
        )
        .unwrap();
    assert_eq!(first.as_number(), Some(1.0));

    // Only the suspended loop retains the iterator and its stateful method.
    vm.inner.collect_garbage();
    let JsValue::String(id) = vm
        .eval(
            r"
        var junk = [];
        for (var j = 0; j < 32; j++) junk.push({j:j});
        [it.next().value, it.next().done, reads].join(',');
        ",
        )
        .unwrap()
    else {
        panic!("expected string");
    };
    assert_eq!(vm.get_string(id), "2,true,1");
}

#[test]
fn native_drain_restores_the_callers_stack_even_on_getter_errors() {
    for (source, success) in [
        ("({next(){return {done:true};}})", true),
        ("({get next(){throw 1;}})", false),
        ("({next(){throw 1;}})", false),
        ("({next(){return {get done(){throw 1;}};}})", false),
        ("({next(){return {get value(){throw 1;}};}})", false),
    ] {
        let mut vm = Vm::new();
        let iter = vm.eval(source).unwrap();
        let base = vm.inner.stack.len();
        vm.inner.stack.push(JsValue::Number(42.0));
        let result = vm.inner.collect_iterator(iter);
        assert_eq!(result.is_ok(), success, "{source}");
        assert_eq!(vm.inner.stack.len(), base + 1, "{source}");
        assert_eq!(vm.inner.stack.pop().unwrap().as_number(), Some(42.0));
    }
}

#[test]
fn acquisition_getter_can_collect_before_returning_the_method() {
    check_stack(
        r"
        var reads = 0;
        var a = [...{
            [Symbol.iterator]() {
                return {
                    n: 0,
                    get next() {
                        if (++reads > 1) throw 'second read';
                        __armGc();
                        var junk = [];
                        for (var i = 0; i < 32; i++) junk.push({i:i});
                        return function() {
                            if (this.n !== 0 && this.n !== 1) throw 'lost iterator';
                            return {value: ++this.n, done: this.n === 2};
                        };
                    }
                };
            }
        }];
        [a.length, a[0], reads].join(',');
        ",
        "1,1,1",
    );
}

#[test]
fn primitive_iterator_across_consumers() {
    for (body, expected) in [
        ("for (const x of 7) return x", "5"),
        ("return [...7][0]", "5"),
        ("return (x => x)(...7)", "5"),
        ("const [x] = 7; return x", "5"),
        ("return new Set(7).has(5)", "true"),
        ("return new Map(8).get('key')", "5"),
        ("return (function*(){yield* 7})().next().value", "5"),
        ("return Array.from(7)[0]", "5"),
    ] {
        let src = r"
            Number.prototype[Symbol.iterator] = function(){
                'use strict';
                return (this === 8 ? [['key',5]] : [5])[Symbol.iterator]();
            };
            String((function(){BODY})());
        "
        .replace("BODY", body);
        assert_eq!(eval_string(&src), expected, "{body}");
    }
}

#[test]
fn primitive_iterator_preserves_getter_and_method_receivers() {
    check_stack(
        r"
        const log = [];
        for (const [C, value] of [[Number,7],[Boolean,false],[String,'s'],[BigInt,2n],[Symbol,Symbol()]]) {
            Object.defineProperty(C.prototype, Symbol.iterator, {
                configurable:true,
                get:function(){
                    'use strict';
                    __armGc(); const garbage = {};
                    log.push(this === value ? 'G' : 'g');
                    return function(){
                        'use strict';
                        log.push(this === value ? 'M' : 'm');
                        return [5][Symbol.iterator]();
                    }
                }
            });
            log.push([...value][0]);
        }
        log.join('');
    ",
        "GM5GM5GM5GM5GM5",
    );
}

#[test]
fn primitive_iterator_in_all_promise_combinators() {
    assert_eq!(
        eval_string(
            r"
        let calls = 0;
        Number.prototype[Symbol.iterator] = function(){
            'use strict';
            if (this === 7) calls++;
            return [5][Symbol.iterator]();
        };
        for (const f of [Promise.all,Promise.allSettled,Promise.any,Promise.race])
            f.call(Promise,7).catch(() => {});
        String(calls);
    "
        ),
        "4"
    );
}

#[test]
fn primitive_iterator_errors_and_absent_method() {
    assert_eq!(
        eval_string(
            r"
        const log = [];
        for (const m of [null,undefined,42,()=>1]) {
            Number.prototype[Symbol.iterator] = m;
            try { [...7] } catch(e){ log.push(e.name) }
            if (m == null) log.push(Array.from(7).length);
        }
        Object.defineProperty(Number.prototype,Symbol.iterator,{get(){throw 'abrupt'}});
        try { [...7] } catch(e){ log.push(e) }
        log.join(',');
    "
        ),
        "TypeError,0,TypeError,0,TypeError,TypeError,abrupt"
    );
}

#[test]
fn array_from_reads_iterator_once_before_array_like_fallback() {
    assert_eq!(
        eval_string(
            r"
        let reads = 0;
        const input = {
            get [Symbol.iterator]() {
                if (++reads > 1) throw 'second lookup';
                return () => [7][Symbol.iterator]();
            }
        };
        const result = Array.from(input);
        result.push(Array.from({[Symbol.iterator]: null, length:1, 0:8})[0]);
        for (const x of [undefined,null,{[Symbol.iterator]:0,length:1}]) {
            try { Array.from(x) } catch (e) { result.push(e.name) }
        }
        result.join(',');
    "
        ),
        "7,8,TypeError,TypeError,TypeError"
    );
}

#[test]
fn array_from_rejects_mapper_before_number_iterator_getter() {
    assert_eq!(
        eval_string(
            r"
        let n = 0, error;
        Object.defineProperty(Number.prototype, Symbol.iterator, {get(){ n++; throw 7 }});
        try { Array.from(1, {}) } catch (e) { n += e === 7 ? 10 : 0; error = e.name }
        n + ':' + error;
    "
        ),
        "0:TypeError"
    );
}

#[test]
fn array_from_rejects_mapper_even_without_string_iterator() {
    assert_eq!(
        eval_string(
            r"
        String.prototype[Symbol.iterator] = null;
        let error;
        try { Array.from('x', {}) } catch(e) { error = e.name }
        String(error);
    "
        ),
        "TypeError"
    );
}

#[test]
fn array_from_boxes_string_when_iterator_is_null() {
    assert_eq!(
        eval_string(
            r#"
        String.prototype[Symbol.iterator] = null;
        JSON.stringify(Array.from("x"));
    "#
        ),
        r#"["x"]"#
    );
}

#[test]
fn array_from_roots_wrapper_and_mapped_values() {
    let mut vm = Vm::new();
    let gc = vm.inner.create_native_function("gc", |ctx, _, _| {
        ctx.vm.collect_garbage();
        Ok(JsValue::Undefined)
    });
    vm.set_global("gc", JsValue::Object(gc));
    let JsValue::String(id) = vm
        .eval(
            r"
        Object.defineProperty(Number.prototype, 'length', {get(){
            'use strict'; this.flag = 42; return 2;
        }});
        Object.defineProperty(Number.prototype, 0, {get(){
            'use strict'; gc(); return typeof this + ':' + this.flag;
        }});
        Object.defineProperty(Number.prototype, 1, {get(){
            gc(); return this.valueOf();
        }});
        const a = Array.from(7, (v, i) => ({ v, i }));
        a[0].v + ':' + a[1].v + ':' + a[1].i;
    ",
        )
        .unwrap()
    else {
        panic!()
    };
    assert_eq!(vm.get_string(id), "object:42:7:1");
}
