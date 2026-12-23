//! ECMA-262 §27.5.1.5 and §27.5.5.4.
use super::Vm;
use crate::vm::value::JsValue;

fn check(source: &str, want: &str) {
    let mut vm = Vm::new();
    let gc = vm.inner.create_native_function("gc", |ctx, _, _| {
        ctx.vm.collect_garbage();
        Ok(JsValue::Undefined)
    });
    vm.set_global("gc", JsValue::Object(gc));
    vm.eval(&format!("globalThis.out='pending';{source}"))
        .unwrap();
    let JsValue::String(id) = vm.eval("String(out)").unwrap() else {
        panic!()
    };
    assert_eq!(vm.get_string(id), want, "{source}");
}
#[test]
fn static_and_derived_capabilities() {
    check("class P extends Promise{};const p=P.resolve(3);out=(p instanceof P)+','+(p.then(x=>x) instanceof P)", "true,true");
    check("const p=Promise.resolve(1);p.constructor={get [Symbol.species](){throw 3}};try{p.then()}catch(e){out=e}", "3");
    check(
        "out=Promise.prototype.catch.call({then(a,b){return b(1)}},x=>x+1)",
        "2",
    );
    check(
        "try{Promise.resolve.call({},1)}catch(e){out=e instanceof TypeError}",
        "true",
    );
    check(
        "class P extends Promise{};const p=new P(r=>r(1));out=p instanceof P",
        "true",
    );
    check(
        "class P extends Promise{};const p=P.reject(4);out=p instanceof P;p.catch(()=>{})",
        "true",
    );
    check(
        "class P extends Promise{};out=P[Symbol.species]===P",
        "true",
    );
    check(
        "function C(exec){exec(v=>out=v+2,()=>{});return {}};Promise.resolve.call(C,5)",
        "7",
    );
    check(
        "function C(exec){exec(()=>{},v=>out=v+3);return {}};Promise.reject.call(C,5)",
        "8",
    );
    check("function C(exec){exec(()=>{},()=>{});exec(()=>{},()=>{})}try{Promise.resolve.call(C,1)}catch(e){out=e instanceof TypeError}", "true");
    check("function C(exec){exec(()=>{},1)}try{Promise.resolve.call(C,1)}catch(e){out=e instanceof TypeError}", "true");
    check("const p=Promise.resolve(4);function C(exec){exec(v=>out=v*2,()=>{});return {}};p.constructor={[Symbol.species]:C};p.then(x=>x+1)", "10");
    check("const p=Promise.resolve(2);p.constructor={[Symbol.species]:null};out=p.then() instanceof Promise", "true");
    check(
        "const p=Promise.resolve(1);p.then=()=>5;out=p.catch(()=>{})",
        "5",
    );
    check(
        "const p=Promise.resolve(1);const C={};p.constructor=C;out=Promise.resolve.call(C,p)===p",
        "true",
    );
}

#[test]
fn retained_executor_and_callbacks() {
    check("let saved;function C(e){saved=e;gc();e();e(v=>{gc();out=v},()=>{});gc();return {x:1}}const x=Promise.resolve.call(C,4);gc();try{saved()}catch(e){out=out+x.x+(e instanceof TypeError)+saved.length+saved.name}", "8");
    check("class P extends Promise{constructor(e){super(e);return 1}}try{P.resolve(3)}catch(e){out=e instanceof TypeError}","true");
    check(
        "function C(e){e(()=>{throw 12},()=>{})}try{Promise.resolve.call(C,1)}catch(e){out=e}",
        "12",
    );
    check("class P extends Promise{constructor(e){super(e)}}const B=P.bind(null);const p=Promise.resolve.call(B,4);out=p instanceof P && p.then() instanceof P","true");
    check(
        "function C(e){e(()=>{},()=>{})} const x=Promise.reject.call(C,3);out=x instanceof C",
        "true",
    );
}

#[test]
fn reaction_callbacks_survive_gc() {
    for (expr, want) in [
        ("p.then()", "F7"),
        ("p.then(()=>{throw 3})", "R3"),
        ("p.then(x=>{gc();return x+1})", "F8"),
    ] {
        check(
            &format!(
                r"
            let done;
            const p = new Promise(r => done = r);
            p.constructor = {{ get [Symbol.species]() {{
                gc();
                return function(e) {{
                    gc();
                    e(v => {{gc(); out='F'+v}}, r => {{gc(); out='R'+r}});
                    gc();
                    return {{x:1}};
                }}
            }} }};
            const result = {expr};
            gc(); done(7); gc();
            if (result.x !== 1) throw 1;
        "
            ),
            want,
        );
    }
    check("const p=Promise.resolve(1);p.constructor={[Symbol.species]:function(e){e(()=>{out='once';throw 3},()=>out='twice')}};p.then()", "once");
}

#[test]
fn close_on_each_abrupt_item() {
    for method in ["all", "allSettled", "race", "any"] {
        for setup in [
            "Object.defineProperty(p,'constructor',{get(){throw 3}})",
            "Object.defineProperty(p,'then',{get(){throw 3}})",
            "const then=p.then;
             Object.defineProperty(p,'then',{get(){
                 Object.defineProperty(Promise,Symbol.species,{get(){gc();throw 3}});
                 return then;
             }})",
        ] {
            check(
                &format!(
                    r"
                out='';
                const p=Promise.resolve(1);
                const desc=Object.getOwnPropertyDescriptor(Promise,Symbol.species);
                {setup};
                function* items(){{try{{yield p;out+='N'}}finally{{out+='C';throw 4}}}}
                const q=Promise.{method}(items());
                Object.defineProperty(Promise,Symbol.species,desc);
                q.catch(e=>out+=e);
            "
                ),
                "C3",
            );
        }
        check(
            &format!(
                r"
            out='';
            const p=Promise.resolve(1);
            const d=Object.getOwnPropertyDescriptor(Promise,Symbol.species);
            Object.defineProperty(Promise,Symbol.species,{{get(){{
                gc();
                return function(e){{gc();e(()=>out+='F',()=>out+='R')}}
            }}}});
            const q=Promise.{method}([p]);
            Object.defineProperty(Promise,Symbol.species,d);
            q.then(()=>out+='Q');
        "
            ),
            "FQ",
        );
        for next in ["throw 1", "return {done:true}"] {
            check(
                &format!(
                    r"
                out='';
                const it={{[Symbol.iterator](){{return this}},next(){{{next}}},return(){{out+='C'}}}};
                Promise.{method}(it).catch(()=>{{}});
            "
                ),
                "",
            );
        }
    }
}

#[test]
fn species_failure_does_not_register_or_mark_handled() {
    let mut vm = Vm::new();
    let JsValue::Object(id) = vm
        .eval(
            "
        const p=new Promise(()=>{});
        p.constructor={[Symbol.species]:()=>{}};
        try{p.then()}catch(e){if(!(e instanceof TypeError))throw e}
        p",
        )
        .unwrap()
    else {
        panic!()
    };
    let crate::vm::value::ObjectKind::Promise(state) = &vm.inner.get_object(id).kind else {
        panic!()
    };
    assert!(
        !state.handled && state.fulfill_reactions.is_empty() && state.reject_reactions.is_empty()
    );
}

#[test]
fn observable_gets_and_callback_receivers() {
    check(
        "const d=Object.getOwnPropertyDescriptor(Promise,Symbol.species);
           out=d.configurable && !d.enumerable && d.set===undefined &&
               d.get.length===0 && d.get.name==='get [Symbol.species]' && d.get.call(3)===3",
        "true",
    );
    check(
        "out='';const p=Promise.resolve(1);
        Object.defineProperty(p,'constructor',{get(){out+='C';return Promise}});
        Promise.all([p]).then(()=>out+='F')",
        "CCF",
    );
    check(
        "let settle;const p=new Promise(r=>settle=r);
        p.constructor={get [Symbol.species](){settle(8);return null}};
        p.then(x=>out=x)",
        "8",
    );
    check(
        "const p=Promise.reject(1);
        p.constructor={[Symbol.species]:function(e){
            e(()=>{},function(v){'use strict';out=(this===undefined)+','+v})
        }}; p.then()",
        "true,1",
    );
    check(
        "const o={then(a,b){out=this===o && a===undefined && b===3}};
        Promise.prototype.catch.call(o,3)",
        "true",
    );
    check(
        "let saved;function C(e){saved=e;throw 1}
        try{Promise.resolve.call(C,1)}catch(e){} gc(); saved(1);
        try{saved()}catch(e){out=e instanceof TypeError}",
        "true",
    );
}

mod combinators;
mod surface;
