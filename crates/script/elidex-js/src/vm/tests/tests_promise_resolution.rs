//! ECMA-262 §§27.5.4.7.1, 27.5.1.3, 27.5.2.2 and 27.10.5.3.
use super::{eval_global_string, Vm};
use crate::vm::value::JsValue;
use crate::vm::CompileOptions;

fn trace(script: &str, expected: &str) {
    let source = format!("globalThis.log = ''; {script}");
    assert_eq!(eval_global_string(&source, "log"), expected, "{script}");
}

#[test]
fn constructor_lookup_is_synchronous_and_await_throws_in_its_own_frame() {
    trace(
        r"
        const p=Promise.resolve(1);
        Object.defineProperty(p,'constructor',{get(){log+='G'; throw 9}});
        try { Promise.resolve(p) } catch(e) { log+=e }
        (async()=>{try {await p} catch(e) {log+=e} finally {log+='F'}})();
        log+='S';
    ",
        "G9G9FS",
    );
}

#[test]
fn native_identity_reads_constructor_once_and_skips_then() {
    trace(
        r"
        const p=Promise.resolve(7);
        Object.defineProperty(p,'constructor',{get(){log+='C'; return Promise}});
        Object.defineProperty(p,'then',{get(){log+='X'; throw 3}});
        const same=Promise.resolve(p)===p; log+=String(same);
        (async()=>{const x=await p; log+=x})();
        queueMicrotask(()=>log+='Q');
    ",
        "CtrueC7Q",
    );
}

#[test]
fn constructor_mismatch_wraps_and_reads_then() {
    trace(
        r"
        const p=Promise.resolve(1);
        p.constructor={};
        Object.defineProperty(p,'then',{get(){log+='G'; throw 8}});
        const q=Promise.resolve(p);
        log+=String(q!==p);
        q.catch(e=>log+=e);
    ",
        "Gtrue8",
    );
}

#[test]
fn synchronous_get_then_one_job_then_reaction() {
    trace(
        r"
        const t={get then(){log+='G';return function(resolve){
            log+=this===t?'J':'X';resolve(7)
        }}};
        Promise.resolve(t).then(x=>log+=x);
        log+='S';
        queueMicrotask(()=>log+='Q');
    ",
        "GSJQ7",
    );
}

#[test]
fn thenable_job_runs_before_plain_reaction_but_fulfillment_runs_after() {
    trace(
        r"
        Promise.resolve({then(r){r(1)}}).then(()=>log+='T');
        Promise.resolve().then(()=>log+='A').then(()=>log+='B');
    ",
        "ATB",
    );
}

#[test]
fn resolver_claim_precedes_reentrant_getter_and_each_job_has_a_fresh_pair() {
    trace(
        r"
        let resolve,reject;
        const p=new Promise((r,j)=>{resolve=r;reject=j});
        p.then(v=>log+=v,e=>log+='wrong'+e);
        resolve({get then(){
            reject(9);
            return (r,j)=>{r({then(k){k(7)}});j(8);throw 4}
        }});
        resolve(2);
    ",
        "7",
    );
}

#[test]
fn direct_resolver_observes_even_a_native_promises_then() {
    trace(
        r"
        const p=Promise.resolve(1);
        Object.defineProperty(p,'then',{get(){log+='G';throw 6}});
        new Promise(r=>r(p)).catch(e=>log+=e);
        log+='S';
    ",
        "GS6",
    );
}

#[test]
fn noncallable_then_and_self_resolution() {
    trace(
        r"
        const t={then:1};
        Promise.resolve(t).then(v=>log+=String(v===t));
        let resolve;
        const p=new Promise(r=>{resolve=r});
        resolve(p);
        p.catch(e=>log+=String(e instanceof TypeError));
    ",
        "truetrue",
    );
}

#[test]
fn queued_job_traces_receiver_callback_and_destination() {
    let mut vm = Vm::new();
    let script = crate::compiler::compile_script(
        r"
        Promise.resolve({n:7,get then(){return function(r){r(this.n)}}})
            .then(x=>{globalThis.out=x});
    ",
        CompileOptions::not_installed(),
    )
    .unwrap();
    vm.run_script(script).unwrap();
    assert!(vm.get_global("out").is_none());
    vm.inner.collect_garbage();
    // The second allocation creates reject while resolve is held by the job.
    vm.inner.gc_enabled = true;
    super::arm_gc_at_alloc(&mut vm, 2);
    vm.inner.drain_microtasks();
    assert!(super::armed_gc_fired(&vm, 2));
    assert_eq!(vm.get_global("out").unwrap(), JsValue::Number(7.0));
}

#[test]
fn static_resolve_checks_receiver_before_get_and_uses_it_for_identity() {
    trace(
        r"
        class P extends Promise {}
        const p=Promise.resolve(1);
        Object.defineProperty(p,'constructor',{get(){log+='G'; return P}});
        try { Promise.resolve.call(42,p) } catch(e) { log+=String(e instanceof TypeError) }
        const same=P.resolve(p)===p;
        log+=String(same);
        ",
        "trueGtrue",
    );
}

#[test]
fn absent_fulfillment_handlers_resolve_again_at_delivery() {
    trace(
        r"
        const x={};
        const p=Promise.resolve(x);
        p.then().then(v=>log+=v);
        p.catch(()=>0).then(v=>log+=v);
        p.finally(null).then(v=>log+=v);
        x.then=r=>r(7);
        ",
        "777",
    );
}

#[test]
fn async_from_sync_next_abrupt_resolution_closes_once_before_returning() {
    trace(
        r"
        const p=Promise.resolve(1);
        Object.defineProperty(p,'constructor',{get(){log+='G';throw 9}});
        const xs={
            [Symbol.iterator](){return this},
            next(){return {value:p,done:false}},
            return(){log+='C';throw 8}
        };
        (async()=>{try {for await (const x of xs) break} catch(e){log+=e}})();
        log+='S';
        ",
        "GCS9",
    );
}

#[test]
#[cfg(feature = "engine")]
fn releasing_reader_from_then_getter_observes_closed_before_reads() {
    trace(
        r"
        let c;
        const r=new ReadableStream({start(x){c=x}}).getReader();
        r.closed.then(()=>log+='C',()=>log+='E');
        r.read();
        Object.defineProperty(Object.prototype,'then',{configurable:true,get(){
            delete Object.prototype.then;
            r.releaseLock();
            queueMicrotask(()=>log+='Q');
        }});
        c.close();
        ",
        "CQ",
    );
}

#[test]
#[cfg(feature = "engine")]
fn stream_error_rejects_closed_before_pending_reads() {
    trace(
        r"
        let c;
        const r=new ReadableStream({start(x){c=x}}).getReader();
        r.closed.catch(()=>log+='C');
        r.read().catch(()=>log+='R');
        c.error(1);
        ",
        "CR",
    );
}

#[test]
fn retained_resolver_keeps_the_pending_destination_and_its_reactions_alive() {
    let mut vm = Vm::new();
    vm.eval("Promise.resolve({then(r){globalThis.saved=r}}).then(v=>globalThis.out=v)")
        .unwrap();
    vm.inner.collect_garbage();
    let script = crate::compiler::compile_script(
        "saved(7); saved(8); globalThis.saved=null",
        CompileOptions::not_installed(),
    )
    .unwrap();
    vm.run_script(script).unwrap();
    vm.inner.collect_garbage();
    vm.inner.drain_microtasks();
    assert_eq!(vm.get_global("out").unwrap(), JsValue::Number(7.0));
}

#[test]
fn deep_finite_thenables_do_not_consume_the_call_stack() {
    trace(
        r"
        let n=4096;
        const t={then(r){r(--n ? t : 7)}};
        Promise.resolve(t).then(v=>log+=v);
        ",
        "7",
    );
}

#[test]
fn job_can_collect_before_using_its_receiver_and_resolvers() {
    let mut vm = Vm::new();
    let gc = vm.inner.create_native_function("gc", |ctx, _, _| {
        ctx.vm.collect_garbage();
        Ok(JsValue::Undefined)
    });
    vm.set_global("gc", JsValue::Object(gc));
    vm.eval(
        "Promise.resolve({n:7,then(r,j){gc();r(this.n);j(9)}})
         .then(v=>globalThis.out=v)",
    )
    .unwrap();
    assert_eq!(vm.get_global("out").unwrap(), JsValue::Number(7.0));
}

#[test]
fn then_throw_rejects_once_even_if_the_pair_escapes() {
    trace(
        r"
        let resolve;
        Promise.resolve({then(r){resolve=r;throw 4}}).catch(e=>log+=e);
        queueMicrotask(()=>resolve(9));
        ",
        "4",
    );
}

#[test]
fn realm_constructor_survives_global_replacement() {
    trace(
        r"
        const p=Promise.resolve(1);
        Object.defineProperty(p,'then',{get(){log+='X';throw 9}});
        globalThis.Promise=function Fake(){};
        (async()=>{const v=await p;log+=v})();
        queueMicrotask(()=>log+='Q');
        ",
        "1Q",
    );
}

#[cfg(feature = "engine")]
#[test]
fn released_reader_closed_is_handled_and_only_replaced_when_final() {
    let mut vm = Vm::new();
    vm.eval(
        "globalThis.a=new ReadableStream().getReader();
         globalThis.b=new ReadableStream({start(c){c.close()}}).getReader();
         globalThis.oldA=a.closed;globalThis.oldB=b.closed;
         a.releaseLock();b.releaseLock()",
    )
    .unwrap();
    assert_eq!(
        vm.eval("oldA===a.closed && oldB!==b.closed").unwrap(),
        JsValue::Boolean(true)
    );
    for expr in ["a.closed", "b.closed"] {
        let JsValue::Object(id) = vm.eval(expr).unwrap() else {
            panic!("missing reader promise")
        };
        let crate::vm::value::ObjectKind::Promise(state) = &vm.inner.get_object(id).kind else {
            panic!("not a promise")
        };
        assert!(state.handled);
    }
}

#[test]
fn await_reads_the_live_prototype_constructor_slot() {
    trace(
        r"
        const p=Promise.resolve(1);
        Promise.prototype.constructor=function Other(){};
        Promise.prototype.then=function(r){log+='T';r(7)};
        (async()=>{const x=await p;log+=x})();
        log+='S';
        ",
        "ST7",
    );
}

#[test]
fn await_uses_the_promise_as_receiver_for_inherited_accessors() {
    trace(
        r"
        const p=Promise.resolve(2);
        Object.defineProperty(Promise.prototype,'constructor',{get(){
            log+=this===p?'G':'X'; return Promise
        }});
        (async()=>{const x=await p;log+=x})();
        log+='S';
        ",
        "GS2",
    );
}

#[test]
fn executor_throw_cannot_override_a_claimed_pending_thenable() {
    trace(
        r"
        new Promise(r=>{r({then(resolve){resolve(8)}});throw 3})
            .then(v=>log+=v,e=>log+=e);
        ",
        "8",
    );
}

#[cfg(feature = "engine")]
#[test]
fn queued_last_read_closes_before_result_getter_releases_reader() {
    trace(
        r"
        const r=new ReadableStream({start(c){c.enqueue(1);c.close()}}).getReader();
        r.closed.then(()=>log+='C',()=>log+='E');
        Object.defineProperty(Object.prototype,'then',{configurable:true,get(){
            delete Object.prototype.then; r.releaseLock();
        }});
        r.read().then(x=>log+=x.value);
    ",
        "C1",
    );
}

#[test]
fn combinators_resolve_before_next_can_add_then() {
    for (method, expression, expected) in [
        ("all", "a[0]===x", "Qtrue"),
        ("allSettled", "a[0].value===x", "Qtrue"),
        ("race", "a", "QT1"),
        ("any", "a", "QT1"),
    ] {
        // race and any resolve the outer promise with x again, after the
        // mutation. The first subscription wins even against a ready 2.
        trace(
            &format!(
                r"
            const x={{}};
            function* items() {{
                yield x;
                x.then = resolve => {{log+='T';resolve(1)}};
                queueMicrotask(()=>log+='Q');
                yield 2;
            }}
            Promise.{method}(items()).then(a=>log+=String({expression}));
        "
            ),
            expected,
        );
    }
}

#[test]
fn combinators_reject_next_failure_after_two_subscriptions() {
    for method in ["all", "allSettled", "race", "any"] {
        trace(
            &format!(
                r"
            function* items() {{
                yield {{get then(){{log+='A'}}}};
                yield {{get then(){{log+='B'}}}};
                throw 9;
            }}
            Promise.{method}(items()).catch(e=>log+=e);
        "
            ),
            "AB9",
        );
    }
}

#[test]
fn combinators_root_state_and_item_across_observable_steps() {
    let mut vm = Vm::new();
    let gc = vm.inner.create_native_function("gc", |ctx, _, _| {
        ctx.vm.collect_garbage();
        Ok(JsValue::Undefined)
    });
    vm.set_global("gc", JsValue::Object(gc));
    vm.eval(
        r"
        globalThis.log='';
        function* items(){
            gc();
            const p=Promise.resolve(1);
            Object.defineProperty(p,'constructor',{get(){gc();log+='C';return Promise}});
            Object.defineProperty(p,'then',{get(){gc();log+='T';return r=>{r({n:4});r(0)}}});
            yield p;
            gc();log+='N';
            yield {get then(){gc();log+='G';return r=>r(3)}};
            gc();
        }
        Promise.all(items()).then(a=>log+=a[0].n+a[1]);
    ",
    )
    .unwrap();
    assert_eq!(vm.eval("log==='CTNG7'").unwrap(), JsValue::Boolean(true));
}

#[test]
fn combinators_wait_for_exhaustion_even_with_synchronous_then() {
    trace(
        r"
        const p=Promise.resolve(0);
        p.then=(ok,no)=>{ok(undefined); no(8); ok(9)};
        function* xs(){yield p; yield 2}
        Promise.allSettled(xs()).then(a=>log+=a.length+','+a[0].status+','+a[0].value+','+a[1].value);
    ",
        "2,fulfilled,undefined,2",
    );
}

#[test]
fn combinators_reject_abrupt_get_before_the_next_item() {
    for key in ["constructor", "then"] {
        trace(
            &format!(
                r"
            const p=Promise.resolve(0);
            Object.defineProperty(p,'{key}',{{get(){{log+='G';throw 6}}}});
            function* xs(){{yield p; log+='X'}}
            Promise.all(xs()).catch(e=>log+=e);
            log+='S';
        "
            ),
            "GS6",
        );
    }
}

#[cfg(feature = "engine")]
#[test]
fn queued_read_pulls_before_observing_result_then() {
    let mut vm = Vm::new();
    vm.eval(
        "globalThis.log='';globalThis.r=new ReadableStream({
        start(c){c.enqueue(1)},pull(){log+='P'}
    }).getReader()",
    )
    .unwrap();
    vm.eval(
        "Object.defineProperty(Object.prototype,'then',{configurable:true,get(){
        delete Object.prototype.then; log+='G'
    }});r.read()",
    )
    .unwrap();
    assert_eq!(vm.eval("log==='PG'").unwrap(), JsValue::Boolean(true));
}
