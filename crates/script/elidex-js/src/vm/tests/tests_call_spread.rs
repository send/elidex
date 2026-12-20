//! ArgumentListEvaluation (ECMA-262 §13.3.8.1) through Call and Construct.
use super::{eval_bool, eval_string, tests_eval_result_root_gc::install_arm_gc, Vm};
use crate::vm::value::JsValue;

#[test]
fn evaluate_in_order_across_multiple_spreads() {
    assert_eq!(
        eval_string(
            "var log=[];
         function arg(x) { log.push(x); return x; }
         function* g() { yield arg(2); yield arg(3); }
         function f(...xs) { log.push(xs.join('/')); }
         f(arg(1), ...g(), arg(4), ...'ab', ...[], ...[,6]); log.join(',');"
        ),
        "1,2,3,4,1/2/3/4/a/b//6"
    );
    assert!(eval_bool(
        "Math.max(...[1,8], 3) === 8 && new Array(...[1,2]).length === 2;"
    ));
}

#[test]
fn receiver_and_callee_precede_arguments() {
    assert!(eval_bool(
        "let o = {x:10, m(a,b){return this.x+a+b;}};
         function args(){ o.m = null; return [2,3]; }
         o.m(...args()) === 15;"
    ));
    assert!(eval_bool(
        "let calls=0, nil=null, o={x:2,m(a){return this.x+a;}};
         function args(){calls++;return [3];}
         nil?.m(...args()) === undefined && nil?.(...args()) === undefined &&
         o?.m(...args()) === 5 && calls === 1;"
    ));
}

#[test]
fn drain_before_callability_and_constructor_checks() {
    for call in ["x(...g())", "new x(...g())"] {
        assert_eq!(
            eval_string(&format!(
                "let x=0, log=[];
             function* g() {{ log.push(1); yield 2; log.push(3); }}
             try {{ {call}; }} catch(e) {{ log.push(e.name); }} log.join(',');"
            )),
            "1,3,TypeError"
        );
    }
    assert!(eval_bool("let called=false, caught=false; function f(){called=true;} try {f(...1);} catch(e) { caught=e.name==='TypeError'; } !called && caught;"));
}

#[test]
fn preserve_new_target_and_bound_prefix_order() {
    assert!(eval_bool(
        "class A { constructor(a,b,c) { this.v=[a,b,c].join(','); this.target=new.target; } }
         class B extends A { constructor(...xs) { super(1,...xs); } }
         let b=new B(...[2,3]);
         let Bound=A.bind(null,1).bind(null,2), a=new Bound(...[3]);
         a.target===A && a.v==='1,2,3' && b.target===B && b.v==='1,2,3';"
    ));
    assert!(eval_bool(
        "function f(...xs){return this.v+xs.join(',');}
         let g=f.bind({v:'a'},1).bind({v:'b'},2); g(...[3])==='a1,2,3';"
    ));
}

#[test]
fn flat_count_boundary_and_larger_lists() {
    for n in [255, 256, 300] {
        let args = "1,".repeat(n - 1) + "9";
        let source = format!(
            "function f(){{return arguments.length=== {n} && arguments[{n}-1]===9;}}
             let o={{f:f}}; function C(){{this.n=arguments.length;}}
             class D extends C {{ constructor(){{super({args});}} }}
             f({args}) && o.f({args}) && new C({args}).n === {n} && new D().n === {n};"
        );
        assert!(eval_bool(&source), "{n}");
    }
}

#[test]
fn effective_limit_includes_bound_prefixes() {
    for call in ["f(...tail)", "o.f(...tail)", "new f(...tail)", "new D()"] {
        for prefix in [0, 2] {
            for n in [65_536, 65_537] {
                let bind = if prefix == 0 {
                    "target"
                } else {
                    "target.bind(null,1).bind(null,2)"
                };
                let source = format!(
                    "var count=0, result='none', tail=new Array({});
                     function target() {{ count++; result='n'+arguments.length; }}
                     var f={bind}, o={{f:f}}; if(f!==target) f.prototype=target.prototype;
                     class D extends f {{ constructor(){{ super(...tail); }} }}
                     try {{ {call}; }} catch(e) {{ result=e.name; }}
                     [count,result].join(',');",
                    n - prefix
                );
                let expected = if n == 65_536 {
                    "1,n65536"
                } else {
                    "0,RangeError"
                };
                assert_eq!(eval_string(&source), expected, "{call} {prefix} {n}");
            }
        }
    }
}

#[test]
fn ordinary_call_cache_is_not_updated_by_packed_calls() {
    let mut vm = Vm::new();
    vm.eval("function a(){} function b(){} var obj={m:b}; globalThis.saved=a; a(); b(...[]); obj.m(...[]);").unwrap();
    let a = vm.get_global("saved").unwrap();
    let slots = vm
        .inner
        .compiled_functions
        .iter()
        .flat_map(|f| &f.call_ic_slots)
        .flatten()
        .map(|ic| JsValue::Object(ic.callee))
        .collect::<Vec<_>>();
    assert_eq!(slots, [a]);
}

#[test]
fn generator_creation_keeps_packed_objects_rooted() {
    let mut vm = Vm::new();
    install_arm_gc(&mut vm);
    let answer = vm
        .eval(
            "function* g() { yield arguments[0].n; }
        let it=g(...[{n:42}],__armGc()); it.next().value;",
        )
        .unwrap();
    assert_eq!(answer, JsValue::Number(42.0));
    assert!(!vm.inner.force_gc_before_next_alloc);
}

#[test]
fn flat_tail_can_exceed_limit_through_binding_alone() {
    for call in ["f(1,2)", "o.f(1,2)", "new f(1,2)", "new D()"] {
        let source = format!(
            "let entries=0, error='';
             function target() {{ entries++; }}
             let f=target.bind(null, ...new Array(65535)), o={{f:f}};
             f.prototype=target.prototype;
             class D extends f {{ constructor() {{ super(1,2); }} }}
             try {{ {call}; }} catch(e) {{ error=e.name; }}
             entries===0 && error==='RangeError';"
        );
        assert!(eval_bool(&source), "{call}");
    }
}

#[test]
fn only_explicit_super_spread_uses_array_iterator() {
    assert!(eval_bool(
        "let original=Array.prototype[Symbol.iterator], calls=0;
         class Base { constructor(x){ this.x=x; } }
         class Implicit extends Base {}
         class Explicit extends Base { constructor(...xs){ super(...xs); } }
         Array.prototype[Symbol.iterator]=function(){calls++;return original.call(this);};
         let a=new Implicit(1), before=calls, b=new Explicit(2);
         Array.prototype[Symbol.iterator]=original;
         a.x===1 && before===0 && b.x===2 && calls===1;"
    ));
}

#[test]
fn source_argument_limit_is_independent_of_runtime_count() {
    for count in [65_535, 65_536] {
        let source = format!("f({}0);", "0,".repeat(count - 1));
        assert_eq!(
            crate::parse_script(&source).errors.is_empty(),
            count == 65_535
        );
    }
}

#[test]
fn async_call_keeps_packed_arguments_across_await() {
    let mut vm = Vm::new();
    install_arm_gc(&mut vm);
    vm.eval(
        "globalThis.out=0;
         async function g() { await 0; globalThis.out=arguments[0].n; }
         g(...[{n:42}],__armGc());",
    )
    .unwrap();
    assert!(!vm.inner.force_gc_before_next_alloc);
    assert_eq!(vm.get_global("out"), Some(JsValue::Number(42.0)));
}

fn check_rest_receiver(arguments: &str) {
    let mut vm = Vm::new();
    install_arm_gc(&mut vm);
    let answer = vm
        .eval(&format!(
            "function C(...xs) {{ this.same = this === xs; }}
         new C({arguments}, __armGc()).same;"
        ))
        .unwrap();
    assert!(!vm.inner.force_gc_before_next_alloc);
    assert_eq!(answer, JsValue::Boolean(false));
}

#[test]
fn flat_new_roots_instance_during_rest_allocation() {
    check_rest_receiver("1");
}

#[test]
fn packed_new_roots_instance_during_rest_allocation() {
    check_rest_receiver("...[1]");
}
