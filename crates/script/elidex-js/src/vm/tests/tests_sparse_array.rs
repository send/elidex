//! Tests for sparse array support (JsValue::Empty).

use crate::vm::value::{JsValue, VmError};
use crate::vm::Vm;

fn eval(source: &str) -> Result<JsValue, VmError> {
    let mut vm = Vm::new();
    vm.eval(source)
}

fn eval_number(source: &str) -> f64 {
    match eval(source).unwrap() {
        JsValue::Number(n) => n,
        other => panic!("expected number, got {other:?}"),
    }
}

fn eval_bool(source: &str) -> bool {
    match eval(source).unwrap() {
        JsValue::Boolean(b) => b,
        other => panic!("expected bool, got {other:?}"),
    }
}

fn eval_str(source: &str) -> String {
    let mut vm = Vm::new();
    let result = vm.eval(source).unwrap();
    match result {
        JsValue::String(id) => vm.get_string(id),
        other => panic!("expected string, got {other:?}"),
    }
}

// ── Elision ─────────────────────────────────────────────────────────────

#[test]
fn elision_length() {
    assert_eq!(eval_number("[1,,3].length;"), 3.0);
}

#[test]
fn elision_hole_reads_as_undefined() {
    assert!(matches!(eval("[1,,3][1];"), Ok(JsValue::Undefined)));
}

#[test]
fn elision_trailing_hole() {
    // [1,2,] has length 2 (trailing comma is not an elision per spec)
    // [1,2,,] has length 3 (trailing elision)
    assert_eq!(eval_number("[1,2,,].length;"), 3.0);
}

// ── Hole vs Undefined ───────────────────────────────────────────────────

#[test]
fn hole_not_in_array() {
    // Hole: `1 in [1,,3]` → false
    assert!(!eval_bool("1 in [1,,3];"));
}

#[test]
fn undefined_in_array() {
    // Explicit undefined: `1 in [1,undefined,3]` → true
    assert!(eval_bool("1 in [1,undefined,3];"));
}

#[test]
fn filled_index_in_array() {
    assert!(eval_bool("0 in [1,,3];"));
    assert!(eval_bool("2 in [1,,3];"));
}

// ── delete ──────────────────────────────────────────────────────────────

#[test]
fn delete_creates_hole() {
    assert!(eval_bool("var a = [1,2,3]; delete a[1]; !(1 in a);"));
}

#[test]
fn delete_preserves_length() {
    assert_eq!(eval_number("var a = [1,2,3]; delete a[1]; a.length;"), 3.0);
}

#[test]
fn delete_reads_undefined() {
    assert!(matches!(
        eval("var a = [1,2,3]; delete a[1]; a[1];"),
        Ok(JsValue::Undefined)
    ));
}

// ── Array(n) constructor ────────────────────────────────────────────────

#[test]
fn array_constructor_length() {
    assert_eq!(eval_number("Array(3).length;"), 3.0);
}

#[test]
fn array_constructor_sparse() {
    // Indices in Array(3) should be holes
    assert!(!eval_bool("0 in Array(3);"));
}

#[test]
fn array_constructor_with_elements() {
    assert_eq!(eval_number("Array(1,2,3).length;"), 3.0);
    assert_eq!(eval_number("Array(1,2,3)[0];"), 1.0);
}

#[test]
fn array_constructor_single_non_number() {
    assert_eq!(eval_number("Array('hello').length;"), 1.0);
    assert_eq!(eval_str("Array('hello')[0];"), "hello");
}

#[test]
fn array_constructor_invalid_length() {
    assert!(eval("Array(-1);").is_err());
    assert!(eval("Array(1.5);").is_err());
}

#[test]
fn array_constructor_is_array() {
    assert!(eval_bool("Array.isArray(Array(3));"));
}

// ── for-in (skips holes) ────────────────────────────────────────────────

#[test]
fn for_in_skips_holes() {
    assert_eq!(
        eval_str("var r = ''; for (var k in [1,,3]) { r += k; } r;"),
        "02",
    );
}

#[test]
fn for_in_skips_deleted_holes() {
    assert_eq!(
        eval_str("var a = [1,2,3]; delete a[1]; var r = ''; for (var k in a) { r += k; } r;"),
        "02",
    );
}

// ── for-of (yields undefined for holes) ─────────────────────────────────

#[test]
fn for_of_yields_undefined_for_hole() {
    // for-of visits all indices; holes become undefined
    assert_eq!(
        eval_number("var s = 0; for (var x of [1,,3]) { s += (x === undefined ? 10 : x); } s;"),
        14.0, // 1 + 10 + 3
    );
}

// ── set_element resize fills with holes ─────────────────────────────────

#[test]
fn resize_creates_holes() {
    // arr[5] = 'x' on empty array creates holes at indices 0-4
    assert!(!eval_bool("var a = []; a[3] = 'x'; 0 in a;"));
    assert!(!eval_bool("var a = []; a[3] = 'x'; 1 in a;"));
    assert!(!eval_bool("var a = []; a[3] = 'x'; 2 in a;"));
    assert!(eval_bool("var a = []; a[3] = 'x'; 3 in a;"));
}

#[test]
fn resize_preserves_length() {
    assert_eq!(eval_number("var a = []; a[5] = 1; a.length;"), 6.0);
}

// ── JSON ────────────────────────────────────────────────────────────────

#[test]
fn json_stringify_holes_to_null() {
    assert_eq!(eval_str("JSON.stringify([1,,3]);"), "[1,null,3]");
}

#[test]
fn json_stringify_deleted_hole() {
    assert_eq!(
        eval_str("var a = [1,2,3]; delete a[1]; JSON.stringify(a);"),
        "[1,null,3]",
    );
}

// ── Abstract equality with holes ────────────────────────────────────────

#[test]
fn hole_abstract_eq_null() {
    // Hole reads as undefined, and undefined == null is true.
    assert!(eval_bool("[1,,3][1] == null;"));
}

#[test]
fn hole_abstract_eq_undefined() {
    assert!(eval_bool("[1,,3][1] == undefined;"));
}

#[test]
fn hole_strict_eq_undefined() {
    assert!(eval_bool("[1,,3][1] === undefined;"));
}

// ECMA-262 §§14.7.5.9 and 14.7.5.10.2.1.
#[test]
fn for_in_live_hidden_index_shadows_inherited() {
    assert_eq!(
        eval_str(
            "const a=[];Object.setPrototypeOf(a,{0:7});
        Object.defineProperty(a,'0',{value:1,enumerable:false});
        let out='';for(const k in a)out+=k;out;"
        ),
        ""
    );
}

#[test]
fn for_in_live_hidden_descriptor_over_dense() {
    assert_eq!(
        eval_str(
            "const a=[1];Object.defineProperty(a,'0',{enumerable:false});
        let out='';for(const k in a)out+=k;out;"
        ),
        ""
    );
}

#[test]
fn for_in_live_array_length_shadows_inherited() {
    assert_eq!(
        eval_str(
            "const a=[];Object.setPrototypeOf(a,{length:7});
        let out='';for(const k in a)out+=k;out;"
        ),
        ""
    );
}

#[test]
fn for_in_live_inherited_dense_index() {
    assert_eq!(
        eval_str(
            "const a=Object.create([3,,5]);a.x=1;
        let out='';for(const k in a)out+=k;out;"
        ),
        "x02"
    );
}

#[test]
fn for_in_live_numeric_order_per_prototype() {
    assert_eq!(
        eval_str(
            "const p={x:0};p[10]=1;p[2]=1;
        const a=Object.create(p);a.y=1;
        let out='';for(const k in a)out+=k+',';out;"
        ),
        "y,2,10,x,"
    );
}

#[test]
fn for_in_live_delete_pending_index_across_gc() {
    let mut vm = Vm::new();
    let gc = vm.inner.create_native_function("gc", |ctx, _, _| {
        ctx.vm.collect_garbage();
        Ok(JsValue::Undefined)
    });
    vm.set_global("gc", JsValue::Object(gc));
    let JsValue::String(out) = vm
        .eval(
            "const a=[1,2,3];let out='';
        for(const k in a){out+=k;if(k==='0'){delete a[1];gc();}}out;",
        )
        .unwrap()
    else {
        panic!()
    };
    assert_eq!(vm.get_string(out), "02");
}

#[test]
fn for_in_live_no_get_or_duplicate() {
    assert_eq!(
        eval_str(
            "const a=[1,,3];Object.setPrototypeOf(a,{0:4});
        Object.defineProperty(a,'1',{get(){throw 1;},enumerable:true});
        let out='';for(const k in a)out+=k;out;"
        ),
        "012"
    );
}

#[test]
fn for_in_live_ordinary_shadows_and_deletions() {
    assert_eq!(
        eval_str(
            "const o=Object.create({a:1,b:2});
        Object.defineProperty(o,'a',{value:9,enumerable:false});
        let out='';for(const k in o)out+=k;out;"
        ),
        "b"
    );
    assert_eq!(
        eval_str(
            "const o={a:1,b:2};let out='';
        for(const k in o){out+=k;delete o.b;}out;"
        ),
        "a"
    );
    assert_eq!(
        eval_str(
            "const o=Object.create({a:1});o.a=2;let out='';
        for(const k in o){out+=k;delete o.a;}out;"
        ),
        "a"
    );
    assert_eq!(
        eval_str(
            "const o={[Symbol('s')]:1,a:2};let out='';
        for(const k in o)out+=k;out;"
        ),
        "a"
    );
}

#[test]
fn for_in_live_primitives() {
    assert_eq!(
        eval_str(
            "let out='';for(const k in null)out+='n';
        for(const k in undefined)out+='u';for(const k in 'ab')out+=k;out;"
        ),
        "01"
    );
    assert_eq!(
        eval_str(
            "Number.prototype.visible=1;let out='';
        for(const k in 42)out+=k;out;"
        ),
        "visible"
    );
}

#[test]
fn for_in_live_arguments() {
    assert_eq!(
        eval_str(
            "(function(){let out='';arguments.tag=1;
        for(const k in arguments)out+=k;return out;})(2,3);"
        ),
        "01tag"
    );
}

#[cfg(feature = "engine")]
#[test]
fn for_in_live_typed_array() {
    assert_eq!(
        eval_str(
            "const a=new Uint8Array(2);a.tag=1;let out='';
        for(const k in a)out+=k;out;"
        ),
        "01tag"
    );
}

#[test]
fn for_in_live_cursor_gc_and_exit() {
    use crate::vm::value::ObjectKind;
    for action in ["", "break;", "throw 42;"] {
        let mut vm = Vm::new();
        let gc = vm.inner.create_native_function("gc", |ctx, _, _| {
            ctx.vm.collect_garbage();
            Ok(JsValue::Undefined)
        });
        vm.set_global("gc", JsValue::Object(gc));
        vm.inner.gc_enabled = true;
        vm.inner.gc_threshold = 1;
        let result = vm
            .eval(&format!(
                "let out = '';
             try {{
                 for (const k in Object.assign(Object.create({{a:1,c:2}}), {{a:3,b:4}})) {{
                     out += k;
                     gc();
                     {action}
                 }}
             }} catch (e) {{ if (e !== 42) throw e; }}
             out;"
            ))
            .unwrap();
        let JsValue::String(s) = result else { panic!() };
        assert_eq!(
            vm.get_string(s),
            if action.is_empty() { "abc" } else { "a" }
        );
        vm.inner.collect_garbage();
        assert!(!vm
            .inner
            .objects
            .iter()
            .flatten()
            .any(|obj| matches!(obj.kind, ObjectKind::ForInIterator(_))));
    }
}

#[test]
fn for_in_live_iterator_roots_only_until_exhaustion() {
    let mut vm = Vm::new();
    let inner = &mut vm.inner;
    let source = inner.create_array_object(vec![JsValue::Boolean(true)]);
    inner.stack.push(JsValue::Object(source));
    inner.gc_enabled = true;
    inner.force_gc_before_next_alloc = true;
    inner.op_for_in_iterator().unwrap();
    assert!(!inner.force_gc_before_next_alloc);
    inner.collect_garbage();
    assert!(inner.objects[source.0 as usize].is_some());
    inner.op_for_in_next().unwrap();
    assert_eq!(inner.stack.pop(), Some(JsValue::Boolean(false)));
    inner.stack.pop();
    inner.op_for_in_next().unwrap();
    assert_eq!(inner.stack.pop(), Some(JsValue::Boolean(true)));
    inner.stack.pop();
    inner.collect_garbage();
    assert!(inner.objects[source.0 as usize].is_none());
}

#[test]
fn for_in_live_rechecks_pending_names_and_prototype() {
    assert_eq!(
        eval_str(
            "const o = {a: 1, b: 2, c: 3, d: 4};
             let out = '';
             for (const k in o) {
                 out += k;
                 if (k === 'a') {
                     delete o.b;
                     Object.defineProperty(o, 'c', {enumerable: false});
                     Object.setPrototypeOf(o, {b: 5, c: 6, e: 7});
                 }
             }
             out;"
        ),
        "adbe"
    );
}
