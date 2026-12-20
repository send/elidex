//! Web IDL §3.7.9 and §3.7.9.2 read the current list at each index.
use super::{eval_bool, Vm};
use crate::vm::value::JsValue;

#[test]
fn live_pairs_mutation_matrix() {
    let mut failures = Vec::new();
    for interface in ["Headers", "URLSearchParams", "FormData"] {
        for method in ["entries", "keys", "values", "iterator", "forEach"] {
            for (mutation, expected) in [
                ("p.append('d','4')", "a1b2c3d4"),
                ("p.delete('b')", "a1c3"),
                ("p.set('b','9')", "a1b9c3"),
            ] {
                let source = "
                    const p = new INTERFACE();
                    p.append('a','1'); p.append('b','2'); p.append('c','3');
                    const mode = 'METHOD';
                    let log = '';
                    function note(k,v) {
                        log += mode === 'keys' ? k : mode === 'values' ? v : k+v;
                        if (k === 'a' || v === '1') { MUTATE; }
                    }
                    if (mode === 'forEach') {
                        p.forEach(function(v,k,obj) { if (obj !== p) throw 7; note(k,v); });
                    } else {
                        const it = mode === 'iterator' ? p[Symbol.iterator]() : p[mode]();
                        for (const x of it) {
                            if (mode === 'keys') note(x,'');
                            else if (mode === 'values') note('',x);
                            else note(x[0],x[1]);
                        }
                    }
                    log === 'EXPECTED';";
                let want: String = match method {
                    "keys" => expected.chars().step_by(2).collect(),
                    "values" => expected.chars().skip(1).step_by(2).collect(),
                    _ => expected.to_owned(),
                };
                if !eval_bool(
                    &source
                        .replace("INTERFACE", interface)
                        .replace("METHOD", method)
                        .replace("MUTATE", mutation)
                        .replace("EXPECTED", &want),
                ) {
                    failures.push((interface, method, mutation));
                }
            }
        }
    }
    assert!(failures.is_empty(), "{failures:?}");
}

#[test]
fn live_pairs_headers_reorder_and_refresh_combined_values() {
    assert!(eval_bool(
        "const h = new Headers({b:'1',d:'2'});
         const it = h.entries();
         const first = it.next().value;
         h.append('a','0'); h.append('b','3');
         const second = it.next().value;
         first.join() === 'b,1' && second.join() === 'b,1, 3' &&
         it.next().value.join() === 'd,2' && it.next().done;"
    ));
}

#[test]
fn live_pairs_do_not_latch_done_or_cross_brands() {
    assert!(eval_bool(
        "const p = new URLSearchParams();
         const it = p.values();
         let rejected = false;
         try { it.next.call(new Headers().entries()); }
         catch (e) { rejected = e instanceof TypeError; }
         const done = it.next().done;
         p.append('k','v');
         rejected && done && it.next().value === 'v' && it[Symbol.iterator]() === it;"
    ));
}

#[test]
fn live_pairs_iterator_keeps_form_and_blob_alive() {
    let mut vm = Vm::new();
    vm.eval(
        "globalThis.it = (function(){
            const f = new FormData(); f.append('file',new Blob(['abc']));
            return f.values();
         })();",
    )
    .unwrap();
    vm.inner.collect_garbage();
    assert_eq!(
        vm.eval("it.next().value.size").unwrap(),
        JsValue::Number(3.0)
    );
}

#[test]
fn live_pairs_prototypes_survive_gc_before_first_use() {
    let mut vm = Vm::new();
    vm.inner.collect_garbage();
    assert_eq!(
        vm.eval(
            "const base = Object.getPrototypeOf(Object.getPrototypeOf([].values()));
         function check(p, name) {
             const proto = Object.getPrototypeOf(p.keys());
             const d = Object.getOwnPropertyDescriptor(proto, 'next');
             return Object.getPrototypeOf(proto) === base &&
                Object.getPrototypeOf(p.entries()) === proto &&
                proto[Symbol.toStringTag] === name + ' Iterator' &&
                d.enumerable && d.writable && d.configurable && d.value.length === 0;
         }
         check(new Headers(),'Headers') &&
         check(new FormData(),'FormData') &&
         check(new URLSearchParams(),'URLSearchParams');"
        )
        .unwrap(),
        JsValue::Boolean(true)
    );
}

#[test]
fn live_pairs_constructor_rechecks_source_after_inner_iterator() {
    assert!(eval_bool(
        "const p = new URLSearchParams('a=1&b=2');
         const original = Array.prototype[Symbol.iterator];
         Array.prototype[Symbol.iterator] = function() {
             Array.prototype[Symbol.iterator] = original;
             p.delete('b');
             return original.call(this);
         };
         new URLSearchParams(p).toString() === 'a=1';"
    ));
}
