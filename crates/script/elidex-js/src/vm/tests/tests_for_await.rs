//! ECMA-262 §§7.4.4, 14.7.5.7, 7.4.15 and 27.1.5.4.
//! Compare the trace only after the async function has settled.
use super::eval_global_string;
use crate::bytecode::opcode::Op;

fn check(body: &str, expected: &str) {
    let source = format!(
        r"
        const log = [], p = Promise.resolve(7);
        const it = {{
            [Symbol.asyncIterator]() {{ return this }},
            next() {{ return Promise.resolve({{value:p, done:false}}) }},
            return() {{
                log.push('return');
                return Promise.resolve().then(() => {{ log.push('await'); return {{}} }});
            }}
        }};
        async function f() {{ {body} }}
        f().then(
            v => {{ log.push('ok:' + v); globalThis.out = log.join() }},
            e => {{ log.push('err:' + (e instanceof TypeError ? 'type' : e)); globalThis.out = log.join() }}
        );
        "
    );
    assert_eq!(eval_global_string(&source, "out"), expected, "{body}");
}

#[test]
fn async_method_wins() {
    check("for await (const x of { [Symbol.iterator](){throw 1}, [Symbol.asyncIterator](){throw 2} }) {}", "err:2");
}

#[test]
fn null_method_falls_back_to_sync() {
    check("for await (const x of { [Symbol.asyncIterator]:null, [Symbol.iterator](){return [p][Symbol.iterator]()} }) return x === 7", "ok:true");
}

#[test]
fn noncallable_async_method_does_not_fall_back() {
    check(
        "for await (const x of { [Symbol.asyncIterator]:1, [Symbol.iterator](){throw 1} }) {}",
        "err:type",
    );
}

#[test]
fn async_result_keeps_promise_identity() {
    check(
        "for await (const x of it) return x === p",
        "return,await,ok:true",
    );
}

#[test]
fn sync_adapter_unwraps_values_in_order() {
    check(
        "for await (const x of [1,p,3]) log.push(x); return 4",
        "1,7,3,ok:4",
    );
}

#[test]
fn break_waits_for_close() {
    check(
        "for await (const x of it) break; log.push('after'); return 1",
        "return,await,after,ok:1",
    );
}

#[test]
fn rejecting_close_replaces_return_and_break() {
    for exit in ["return 5", "break"] {
        check(
            &format!("it.return=()=>Promise.reject(4); for await(const x of it) {exit}"),
            "err:4",
        );
    }
}

#[test]
fn body_throw_wins_after_rejecting_close() {
    check("it.return=()=>Promise.resolve().then(()=>{log.push('close');throw 4}); for await(const x of it) throw 5", "close,err:5");
}

#[test]
fn next_rejection_skips_close() {
    check(
        "it.next=()=>Promise.reject(3); for await(const x of it) break",
        "err:3",
    );
}

#[test]
fn binding_failure_closes() {
    check("for await(const [x] of it) break", "return,await,err:type");
}

#[test]
fn rejected_sync_value_closes_once() {
    check(
        r"
        const sync = {
            [Symbol.iterator]() {return this},
            next() {return {done:false, value:Promise.reject(3)}},
            return() {log.push('close'); throw 4}
        };
        for await (const x of sync) return 0",
        "close,err:3",
    );
}

#[test]
fn pending_completion_survives_async_close_and_nested_finally() {
    for (exit, end) in [("throw 5", "err:5"), ("return 6", "ok:6")] {
        check(&format!("try {{ {exit} }} finally {{ try {{ for await(const x of it) break }} finally {{ await null; log.push('fin') }} }}"),
              &format!("return,await,fin,{end}"));
    }
}

#[test]
fn ordinary_sync_values() {
    check("for await(const x of [7]) return x", "ok:7");
}

#[test]
fn sync_getters_run_before_the_first_suspension() {
    assert_eq!(
        eval_global_string(
            r"
        const log = [];
        const xs = {
            [Symbol.iterator](){return this},
            next(){return {
                get done(){ log.push('done'); return true },
                get value(){ log.push('value'); return 3 }
            }}
        };
        (async()=>{for await(const x of xs) log.push('body')})()
            .then(()=>{globalThis.out=log.join()});
        log.push('caller');
    ",
            "out"
        ),
        "done,value,caller"
    );
}

#[test]
fn sync_getter_failure_rejects_without_close() {
    for key in ["done", "value"] {
        check(&format!("const xs={{[Symbol.iterator](){{return this}}, next(){{return {{get {key}(){{throw 8}}}}}},return(){{log.push('wrong')}}}}; for await(const x of xs) break"), "err:8");
    }
}

#[test]
fn binding_default_await_rejection_closes() {
    check(
        "it.next=()=>({value:[]}); for await(const [x=await Promise.reject(4)] of it) break",
        "return,await,err:4",
    );
}

#[test]
fn local_continue_retains_one_record_and_cached_next() {
    check(
        r"
        let i=0;
        it.next=function(){this.next=()=>{throw 3};return {value:++i}};
        for await(const x of it) {if(x<3) continue; break}
        return i",
        "return,await,ok:3",
    );
}

#[test]
fn labelled_break_inner_failure_wins() {
    check(
        r"
        const outer={
            [Symbol.asyncIterator](){return this},
            next:it.next,
            return(){log.push('outer');return Promise.reject(2)}
        };
        it.return=()=>{log.push('inner');return Promise.reject(1)};
        out: for await(const x of outer) {for await(const y of it) break out}
    ",
        "inner,outer,err:1",
    );
}

#[test]
fn missing_return_skips_await_but_undefined_result_does_not() {
    for (setup, expected) in [
        ("delete it.return", "after,tick,ok:1"),
        ("it.return=()=>undefined", "tick,err:type"),
    ] {
        check(&format!("{setup}; for await(const x of it) {{Promise.resolve().then(()=>log.push('tick'));break}} log.push('after');return 1"),expected);
    }
}

#[test]
fn unsupported_module_await_fails_before_evaluation() {
    for statement in ["await side()", "for await (const x of side()) {}"] {
        let source=format!("globalThis.called=false; function side(){{globalThis.called=true;return []}} try{{ {statement} }}catch(e){{globalThis.error=e instanceof TypeError}}");
        let module = crate::compiler::compile_module(&source).unwrap();
        assert!(module.declarations.has_top_level_await, "{statement}");
        let code = &module.body.bytecode;
        let mut ops = Vec::new();
        let mut pc = 0;
        while pc < code.len() {
            let op = Op::from_byte(code[pc]).unwrap();
            ops.push(op);
            pc += 1 + op.operand_size();
        }
        let throw = ops
            .iter()
            .position(|&op| op == Op::ThrowTypeError)
            .expect("a TypeError");
        assert!(
            !ops[..throw]
                .iter()
                .any(|op| format!("{op:?}").starts_with("Call")),
            "{statement}: {ops:?}"
        );
    }
}

#[test]
fn adapter_inherits_realm_intrinsic_across_collection() {
    use crate::vm::value::JsValue;
    let mut vm = super::Vm::new();
    let parent = vm.inner.async_iterator_prototype.unwrap();
    let proto = vm.inner.async_from_sync_prototype.unwrap();
    vm.inner.collect_garbage();
    assert_eq!(
        vm.inner.get_object(parent).prototype,
        vm.inner.object_prototype
    );
    assert_eq!(vm.inner.get_object(proto).prototype, Some(parent));
    vm.set_global("proto", JsValue::Object(proto));
    assert!(matches!(
        vm.eval(
            r"
        const p=Object.getPrototypeOf(proto);
        const d=Object.getOwnPropertyDescriptor(p,Symbol.asyncIterator);
        const f=d.value, l=Object.getOwnPropertyDescriptor(f,'length');
        const receiver={};
        d.writable && d.configurable && !d.enumerable &&
        f.call(receiver)===receiver && f.name==='[Symbol.asyncIterator]' &&
        l.value===0 && !l.writable && !l.enumerable && l.configurable &&
        proto.next.length===1 && proto.return.length===1 && proto.throw.length===1
    "
        )
        .unwrap(),
        JsValue::Boolean(true)
    ));
}

#[test]
fn suspended_adapter_keeps_its_record_and_reactions() {
    let mut vm = super::Vm::new();
    vm.eval(
        r"
        const p=new Promise((resolve,reject)=>{globalThis.fail=reject});
        globalThis.closeCount=0;
        async function f(){
            const xs={
                [Symbol.iterator](){return this},
                next(){return {value:p}},
                return(){closeCount++;return {}}
            };
            for await(const x of xs) break
        }
        f().catch(e=>{globalThis.out=e+closeCount});
    ",
    )
    .unwrap();
    vm.inner.collect_garbage();
    vm.eval("fail(4)").unwrap();
    assert_eq!(vm.eval("out").unwrap().as_number(), Some(5.0));
}

/// §27.1.5.2. Script cannot obtain the adapter directly.
#[test]
fn adapter_forwards_present_arguments_and_closes_missing_throw() {
    use crate::bytecode::opcode::Op;
    use crate::vm::value::{JsValue, ObjectKind};
    let mut vm = super::Vm::new();
    let xs = vm
        .eval(
            r"
        globalThis.log=[];
        const xs={
            [Symbol.iterator](){return this},
            next(v){log.push('n'+arguments.length);return {value:v}},
            return(v){log.push('r'+arguments.length);return {value:v, done:true}},
            throw(v){log.push('t'+arguments.length);return {value:v}}
        };
        globalThis.xs=xs;
        xs;
    ",
        )
        .unwrap();
    vm.inner.stack.push(xs);
    vm.inner.async_iterator_op(Op::GetAsyncIterator).unwrap();
    let JsValue::Object(id) = vm.inner.pop().unwrap() else {
        panic!()
    };
    let ObjectKind::IteratorRecord {
        iterator: JsValue::Object(adapter),
        ..
    } = vm.get_object(id).kind
    else {
        panic!()
    };
    assert_eq!(
        vm.get_object(adapter).prototype,
        vm.inner.async_from_sync_prototype
    );
    vm.set_global("a", JsValue::Object(adapter));
    vm.inner.collect_garbage();
    vm.eval(
        r"
        (async()=>{
            await a.next();
            await a.next(undefined);
            log.push((await a.throw(7)).value);
            log.push((await a.return(8)).value);
            delete xs.throw;
            try {await a.throw(9)} catch(e){log.push(e instanceof TypeError)}
            delete xs.return;
            const r=await a.return(10);
            log.push(r.value,r.done);
            globalThis.trace=log.join();
        })();
    ",
    )
    .unwrap();
    let Some(JsValue::String(id)) = vm.get_global("trace") else {
        panic!()
    };
    assert_eq!(vm.get_string(id), "n0,n1,t1,7,r1,8,r0,true,10,true");
}

#[test]
fn async_next_invalid_or_throwing_results_do_not_close() {
    for (result, expected) in [
        ("1", "err:type"),
        ("{get done(){throw 2}}", "err:2"),
        ("{get value(){throw 3}}", "err:3"),
        ("{done:true,get value(){throw 4}}", "ok:1"),
    ] {
        check(
            &format!("it.next=()=>({result}); for await(const x of it) break; return 1"),
            expected,
        );
    }
}

/// §27.5.4.7.1 step 1, §27.1.5.4 steps 6–8, §7.4.15 step 5.
#[test]
fn close_constructor_getter_rejects_without_masking_the_body_throw() {
    check(
        r"
        const pending = new Promise(()=>{});
        Object.defineProperty(pending,'constructor',{get(){log.push('get');throw 9}});
        const xs = {
            [Symbol.iterator]() {return this},
            next() {return {value:1}},
            return() {return {done:true,value:pending}}
        };
        for await (const x of xs) throw 5;
        ",
        "get,err:5",
    );
}
