//! `URLSearchParams` tests (WHATWG URL §6).
//!
//! Covers ctor (string / array-of-pairs / iterable / record /
//! URLSearchParams clone), `append` / `delete` / `get` / `getAll`
//! / `has` / `set` / `sort` / `toString`, iteration, and the size
//! getter.

#![cfg(feature = "engine")]

use super::super::value::JsValue;
use super::super::Vm;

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

fn eval_bool(vm: &mut Vm, source: &str) -> bool {
    match vm.eval(source).unwrap() {
        JsValue::Boolean(b) => b,
        other => panic!("expected bool, got {other:?}"),
    }
}

#[test]
fn ctor_empty() {
    let mut vm = Vm::new();
    assert_eq!(eval_number(&mut vm, "new URLSearchParams().size;"), 0.0);
}

#[test]
fn ctor_from_string_strips_leading_question_mark() {
    let mut vm = Vm::new();
    assert_eq!(
        eval_string(&mut vm, "new URLSearchParams('?a=1&b=2').toString();"),
        "a=1&b=2"
    );
}

#[test]
fn ctor_from_string_decodes_percent_and_plus() {
    let mut vm = Vm::new();
    assert_eq!(
        eval_string(
            &mut vm,
            "new URLSearchParams('q=hello+world&n=%E2%9C%93').get('q');"
        ),
        "hello world"
    );
    assert_eq!(
        eval_string(
            &mut vm,
            "new URLSearchParams('q=hello+world&n=%E2%9C%93').get('n');"
        ),
        "✓"
    );
}

#[test]
fn ctor_from_array_of_pairs() {
    let mut vm = Vm::new();
    assert_eq!(
        eval_string(
            &mut vm,
            "new URLSearchParams([['a', '1'], ['b', '2']]).toString();"
        ),
        "a=1&b=2"
    );
}

#[test]
fn ctor_from_record_object() {
    let mut vm = Vm::new();
    assert_eq!(
        eval_string(&mut vm, "new URLSearchParams({a: '1', b: '2'}).toString();"),
        "a=1&b=2"
    );
}

#[test]
fn ctor_clone_from_url_search_params() {
    let mut vm = Vm::new();
    assert_eq!(
        eval_string(
            &mut vm,
            "let a = new URLSearchParams('x=1&y=2'); \
             let b = new URLSearchParams(a); \
             a.append('x', '3'); b.toString();"
        ),
        "x=1&y=2"
    );
}

#[test]
fn ctor_pair_arity_error() {
    let mut vm = Vm::new();
    let result = vm.eval("new URLSearchParams([['a']]);");
    assert!(result.is_err());
}

#[test]
fn ctor_honours_array_iterator_override() {
    // WebIDL §3.2.21 step 2 reads the iterator method, including an
    // Array instance's override.
    let mut vm = Vm::new();
    assert_eq!(
        eval_string(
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
             new URLSearchParams(arr).toString();"
        ),
        "x=9"
    );
}

#[test]
fn append_adds_in_insertion_order() {
    let mut vm = Vm::new();
    assert_eq!(
        eval_string(
            &mut vm,
            "let p = new URLSearchParams(); p.append('a', '1'); p.append('a', '2'); \
             p.append('b', '3'); p.toString();"
        ),
        "a=1&a=2&b=3"
    );
}

#[test]
fn delete_removes_all_with_name() {
    let mut vm = Vm::new();
    assert_eq!(
        eval_string(
            &mut vm,
            "let p = new URLSearchParams('a=1&a=2&b=3'); p.delete('a'); p.toString();"
        ),
        "b=3"
    );
}

#[test]
fn delete_with_value_removes_only_matching() {
    let mut vm = Vm::new();
    assert_eq!(
        eval_string(
            &mut vm,
            "let p = new URLSearchParams('a=1&a=2&a=3'); p.delete('a', '2'); p.toString();"
        ),
        "a=1&a=3"
    );
}

#[test]
fn get_returns_first_value_or_null() {
    let mut vm = Vm::new();
    assert_eq!(
        eval_string(&mut vm, "new URLSearchParams('a=1&a=2').get('a');"),
        "1"
    );
    let result = vm.eval("new URLSearchParams('a=1').get('b');").unwrap();
    assert!(matches!(result, JsValue::Null));
}

#[test]
fn get_all_returns_array_of_matches() {
    let mut vm = Vm::new();
    assert_eq!(
        eval_string(
            &mut vm,
            "JSON.stringify(new URLSearchParams('a=1&a=2&b=3').getAll('a'));"
        ),
        "[\"1\",\"2\"]"
    );
}

#[test]
fn has_value_filter() {
    let mut vm = Vm::new();
    assert!(eval_bool(
        &mut vm,
        "new URLSearchParams('a=1&a=2').has('a', '2');"
    ));
    assert!(!eval_bool(
        &mut vm,
        "new URLSearchParams('a=1&a=2').has('a', '3');"
    ));
}

#[test]
fn set_replaces_first_and_drops_rest() {
    let mut vm = Vm::new();
    assert_eq!(
        eval_string(
            &mut vm,
            "let p = new URLSearchParams('a=1&b=2&a=3'); p.set('a', '9'); p.toString();"
        ),
        "a=9&b=2"
    );
}

#[test]
fn set_appends_when_absent() {
    let mut vm = Vm::new();
    assert_eq!(
        eval_string(
            &mut vm,
            "let p = new URLSearchParams('a=1'); p.set('b', '2'); p.toString();"
        ),
        "a=1&b=2"
    );
}

#[test]
fn sort_is_stable_by_name() {
    let mut vm = Vm::new();
    // Same-name entries preserve insertion order.
    assert_eq!(
        eval_string(
            &mut vm,
            "let p = new URLSearchParams('b=1&a=2&b=3&a=4'); p.sort(); p.toString();"
        ),
        "a=2&a=4&b=1&b=3"
    );
}

#[test]
fn to_string_percent_encodes_special_chars() {
    let mut vm = Vm::new();
    assert_eq!(
        eval_string(
            &mut vm,
            "let p = new URLSearchParams(); p.append('q', 'hello world'); p.toString();"
        ),
        "q=hello+world"
    );
}

#[test]
fn for_each_invokes_callback_in_order() {
    let mut vm = Vm::new();
    assert_eq!(
        eval_string(
            &mut vm,
            "let p = new URLSearchParams('a=1&b=2'); let acc = ''; \
             p.forEach((value, name) => { acc += name + '=' + value + ';'; }); acc;"
        ),
        "a=1;b=2;"
    );
}

#[test]
fn entries_iterator_yields_pairs() {
    let mut vm = Vm::new();
    assert_eq!(
        eval_string(
            &mut vm,
            "let p = new URLSearchParams('a=1&b=2'); let acc = ''; \
             for (let [k, v] of p) { acc += k + '=' + v + ';'; } acc;"
        ),
        "a=1;b=2;"
    );
}

#[test]
fn keys_iterator() {
    let mut vm = Vm::new();
    assert_eq!(
        eval_string(
            &mut vm,
            "let p = new URLSearchParams('a=1&b=2'); let acc = ''; \
             for (let k of p.keys()) { acc += k + ';'; } acc;"
        ),
        "a;b;"
    );
}

#[test]
fn values_iterator() {
    let mut vm = Vm::new();
    assert_eq!(
        eval_string(
            &mut vm,
            "let p = new URLSearchParams('a=1&b=2'); let acc = ''; \
             for (let v of p.values()) { acc += v + ';'; } acc;"
        ),
        "1;2;"
    );
}

#[test]
fn iterator_alias_to_entries() {
    let mut vm = Vm::new();
    assert!(eval_bool(
        &mut vm,
        "URLSearchParams.prototype[Symbol.iterator] === URLSearchParams.prototype.entries;"
    ));
}

#[test]
fn size_getter_reflects_entry_count() {
    let mut vm = Vm::new();
    assert_eq!(
        eval_number(
            &mut vm,
            "let p = new URLSearchParams('a=1&b=2'); p.append('c', '3'); p.size;"
        ),
        3.0
    );
}

#[test]
fn brand_check_throws_on_alien_receiver() {
    let mut vm = Vm::new();
    let result = vm.eval("URLSearchParams.prototype.toString.call({});");
    assert!(result.is_err());
}

#[test]
fn ctor_requires_new() {
    super::assert_ctor_requires_new("URLSearchParams('a=1')", "URLSearchParams");
}

#[test]
fn prototype_survives_gc_after_global_removal() {
    // Regression for R2 GC-roots finding: even if user code severs
    // the `URLSearchParams` global binding, the cached
    // `VmInner::url_search_params_prototype` `ObjectId` is still
    // an intrinsic root, so the prototype object must survive a
    // forced GC cycle and a freshly constructed instance must keep
    // its method dispatch intact.
    let mut vm = Vm::new();
    vm.eval(
        "globalThis.SavedUSP = URLSearchParams; \
         delete globalThis.URLSearchParams;",
    )
    .unwrap();
    vm.inner.collect_garbage();
    let result = match vm.eval("new SavedUSP('a=1&b=2').toString();").unwrap() {
        JsValue::String(id) => vm.get_string(id),
        other => panic!("expected string, got {other:?}"),
    };
    assert_eq!(result, "a=1&b=2");
}

// Web IDL §3.2.25 and §3.2.21.1. The union and each nested sequence
// acquire their own method and cache next on the resulting iterator.
#[test]
fn ctor_honors_overrides_at_both_levels() {
    assert!(eval_bool(
        &mut Vm::new(),
        "let reads = 0, calls = 0, nextReads = 0;
         function wrap(obj, items) {
             Object.defineProperty(obj, Symbol.iterator, {get() {
                 reads++;
                 return function() {
                     if (this !== obj) throw 42;
                     calls++;
                     let i = 0;
                     return {get next() {
                         nextReads++;
                         return function() {
                             return i < items.length ? {value: items[i++]} : {done:true};
                         };
                     }};
                 };
             }});
             return obj;
         }
         const pair = wrap(['bad','0'], ['ok','1']);
         const p = wrap(new URLSearchParams('old=2'), [pair]);
         new URLSearchParams(p).toString() === 'ok=1' &&
         reads === 2 && calls === 2 && nextReads === 2;"
    ));
    assert!(eval_bool(
        &mut Vm::new(),
        "const pair = ['bad','0'];
         pair[Symbol.iterator] = function(){return ['ok','1'].values()};
         new URLSearchParams([pair]).toString() === 'ok=1';"
    ));
}

#[test]
fn ctor_record_rechecks_descriptors() {
    assert!(eval_bool(
        &mut Vm::new(),
        "const r = { get a() {
             delete this.b;
             Object.defineProperty(this,'c',{enumerable:true});
             this.d = 4;
             return 1;
         }, b:2 };
         Object.defineProperty(r,'c',{configurable:true,value:3});
         Object.defineProperty(r,Symbol.iterator,{value:null});
         new URLSearchParams(r).toString() === 'a=1&c=3';"
    ));
}

#[test]
fn ctor_record_rejects_symbol_before_get() {
    assert!(eval_bool(
        &mut Vm::new(),
        "let reads = 0;
         function rejects(r) {
             try { new URLSearchParams(r); } catch(e) { return e instanceof TypeError; }
         }
         const input = {};
         Object.defineProperty(input, Symbol(), {
             enumerable:true, get(){reads++; return 1;}
         });
         rejects(input) && reads === 0 &&
         rejects({a:1,[Symbol.iterator]:null});"
    ));
}

#[test]
fn ctor_record_usv_collision_preserves_first_position() {
    assert!(eval_bool(
        &mut Vm::new(),
        r"const p = new URLSearchParams({'\uD800':'a',x:'1','\uDC00':'\uD800'});
          p.size === 2 && p.get('\uFFFD') === '\uFFFD' &&
          p.keys().next().value === '\uFFFD';"
    ));
}

#[test]
fn ctor_converts_sequence_to_scalar_values_before_serialization() {
    assert!(eval_bool(
        &mut Vm::new(),
        r"new URLSearchParams([['\uD800','\uDC00']]).get('\uFFFD') === '\uFFFD';"
    ));
}

#[test]
fn ctor_string_union_and_boxed_rows() {
    assert!(eval_bool(
        &mut Vm::new(),
        "new URLSearchParams(new String('')).size === 0 &&
         new URLSearchParams([new String('ab')]).get('a') === 'b' &&
         new URLSearchParams(undefined).size === 0 &&
         new URLSearchParams(null).toString() === 'null=';"
    ));
}

#[test]
fn ctor_later_throw_precedes_short_row_error() {
    assert!(eval_bool(
        &mut Vm::new(),
        "let err;
         try { new URLSearchParams([[],[{toString(){throw 7}}]]); } catch(e){err=e;}
         err === 7;"
    ));
}

// Web IDL §3.2.21.1 step 3 converts before advancing either iterator.
// URL §6.2 initialize step 1.1 rejects arity only after conversion.
#[test]
fn ctor_nested_conversion_order_and_no_close() {
    let source = "
        let log = '', closed = 0, err;
        function iterable(values, marker) {
            return {[Symbol.iterator]() {
                let i = 0;
                return {
                    next() {
                        log += marker;
                        if (FAIL === 'next' && log === 'oiaibioi') throw 9;
                        return i < values.length ? {value:values[i++]} : {done:true};
                    },
                    return() { closed++; throw 8; }
                };
            }};
        }
        function item(s) {
            return {toString() { log += s; if (s === FAIL) throw 7; return s; }};
        }
        const rows = [iterable([item('a'),item('b')],'i'),
                      iterable([item('c'),item('d'),item('e')],'i'),
                      iterable([item('f'),item('g')],'i')];
        if (FAIL === 'valid') rows.splice(1,1);
        try {
            err = new URLSearchParams(iterable(rows,'o')).toString();
        } catch (e) { err = e instanceof TypeError ? 'arity' : e; }
        log + ':' + err + ':' + closed;";
    for (mode, expected) in [
        ("none", "oiaibioicidieioifigio:arity:0"),
        ("f", "oiaibioicidieioif:7:0"),
        ("next", "oiaibioi:9:0"),
        ("valid", "oiaibioifigio:a=b&f=g:0"),
    ] {
        let script = source.replace("FAIL", &format!("'{mode}'"));
        assert_eq!(eval_string(&mut Vm::new(), &script), expected, "{mode}");
    }
}

#[test]
fn methods_convert_usv_names_and_values_like_constructor() {
    assert!(eval_bool(
        &mut Vm::new(),
        r"const high='\uD800', low='\uDC00', replacement='\uFFFD';
          const p=new URLSearchParams([[high,'x']]);
          const found=p.get(high)==='x' && p.has(low,undefined);
          p.append(low,high);
          const both=p.getAll(high).join()==='x,'+replacement && p.has(replacement,low);
          p.delete(high,low);
          const removed=p.size===1 && p.get(low)==='x';
          p.set(low,high);
          const updated=p.size===1 && p.get(replacement)===replacement;
          p.delete(high,undefined);
          found && both && removed && updated && p.size===0;"
    ));
}

#[test]
fn methods_preserve_surrogate_pairs_and_convert_once_in_order() {
    assert!(eval_bool(
        &mut Vm::new(),
        r"const p=new URLSearchParams({'\uD800':'x'});
          const pair='\uD800\uDC00';
          let log='';
          p.set({toString(){log+='n'; return '\uDC00';}},
                {toString(){log+='v'; return pair;}});
          p.append(pair,pair);
          log==='nv' && p.size===2 && p.get('\uD800')===pair && p.get(pair)===pair;"
    ));
}
