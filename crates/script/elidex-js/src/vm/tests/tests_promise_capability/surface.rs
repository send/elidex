//! ECMA-262 §§27.5.4.8–9 and 27.5.5.3.
use super::check;

#[test]
fn finally_uses_species_then_invoke_even_for_noncallables() {
    check("out='';const o={get constructor(){out+='C';return {get [Symbol.species](){out+='S';return Promise}}},get then(){out+='T';return function(a,b){out+=this===o&&a===7&&b===7?'Y':'N';return 3}}};out=Promise.prototype.finally.call(o,7)+out","3CSTY");
    check("out='';const p=Promise.resolve(1);Object.defineProperty(p,'constructor',{get(){out+='C';return Promise}});p.finally(null)","CC");
    check(
        "const p=Promise.resolve(1);p.then=(a,b)=>a===b?0:42;out=p.finally(()=>1)",
        "42",
    );
}

#[test]
fn finally_waits_and_replaces_both_outcomes() {
    check(
        "out='';let release;const wait=new Promise(r=>release=r);
        Promise.resolve(4).finally(()=>wait).then(x=>out+=x);
        Promise.resolve().then(()=>{out+='a';release(7)}).then(()=>out+='b')",
        "ab4",
    );
    check(
        "Promise.reject(1).finally(()=>Promise.reject(8)).catch(x=>out=x)",
        "8",
    );
    check(
        "Promise.resolve(1).finally(()=>({then(_,r){gc();r(9)}})).catch(x=>out=x)",
        "9",
    );
    check(
        "Promise.reject(3).finally(()=>({get then(){gc();throw 6}})).catch(x=>out=x)",
        "6",
    );
    check(
        "out='';Promise.resolve(1).finally(()=>out+='F').then(x=>out+=x);
        Promise.resolve().then(()=>out+='A').then(()=>out+='B')",
        "FAB1",
    );
}

#[test]
fn finally_escaped_steps_keep_species_and_payload() {
    check("let f,t;function C(e){e(()=>{},()=>{});return {then(thunk){gc();t=thunk;return 8}}}
        const o={constructor:{[Symbol.species]:C},then(a,b){gc();f=b}};
        Promise.prototype.finally.call(o,function(){'use strict';if(this!==undefined||arguments.length)throw 0;gc()});
        o.constructor=null;gc();const n=f({x:9});gc();try{t()}catch(e){out=[n,e.x,f.name,f.length,t.name,t.length].join()}","8,9,,1,,0");
    check("class P extends Promise{};const p=P.resolve(3);const q=p.finally(()=>7);q.then(x=>out=(q instanceof P)+':'+x)","true:3");
}

#[test]
fn promise_try_calls_before_resolving() {
    check("out='';function C(e){out+='C';e(x=>out+=x,()=>{});return {n:2}}
        const q=Promise.try.call(C,function(a,b){'use strict';gc();if(this===undefined)out+='F';return a+b},3,4);out+=q.n","FC72");
    check(
        "const p=Promise.resolve(3);out=Promise.try(()=>p)===p",
        "true",
    );
    check("out='';for(const c of [1,{}]){try{Promise.try.call(c,()=>{out+='F'})}catch(e){out+=e.name}}","TypeErrorFTypeError");
    check("Promise.try(null).catch(e=>out=e.name)", "TypeError");
    check("function C(e){e(()=>{},x=>{gc();throw x+1})}try{Promise.try.call(C,()=>{throw 3})}catch(e){out=e}","4");
}

#[test]
fn with_resolvers_preserves_custom_pair_and_builtin_guard() {
    check("const o={},f=()=>{},r=()=>{};function C(e){e(f,r);gc();return o}
        const p=Promise.withResolvers.call(C);gc();
        out=[Object.keys(p).join('-'),Object.getPrototypeOf(p)===Object.prototype,p.promise===o,p.resolve===f,p.reject===r].join()","promise-resolve-reject,true,true,true,true");
    check("class P extends Promise{};const {promise,resolve,reject}=P.withResolvers();gc();resolve(4);reject(5);promise.then(x=>out=(promise instanceof P)+':'+x)","true:4");
    check(
        "try{Promise.withResolvers.call(function(e){e(1,2)})}catch(e){out=e.name}",
        "TypeError",
    );
    check("const p=Promise.withResolvers();out=[Promise.try.length,Promise.withResolvers.length,Promise.prototype.finally.length,...Object.keys(p).map(k=>{const d=Object.getOwnPropertyDescriptor(p,k);return d.enumerable&&d.writable&&d.configurable})].join()","1,0,1,true,true,true");
}

#[test]
fn finally_getters_and_inner_invoke_are_observable() {
    check(
        "out='';const o={get constructor(){throw 4},get then(){out+='T'}};
        try{Promise.prototype.finally.call(o,null)}catch(e){out+=e}",
        "4",
    );
    check("const o={then(f,r){return f({x:3})}};
        const p=Promise.resolve(2);p.then=function(t){gc();return [arguments.length,t().x,this===p].join()};
        out=Promise.prototype.finally.call(o,()=>p)","1,3,true");
    check(
        "const o={then(f,r){return f(9)}};const p=Promise.resolve(1);
        Object.defineProperty(p,'then',{get(){gc();throw 4}});
        try{Promise.prototype.finally.call(o,()=>p)}catch(e){out=e}",
        "4",
    );
    check("const o={then(a,b){return a===x&&b===x}};const x={};out=Promise.prototype.finally.call(o,x)","true");
}

#[test]
fn try_and_with_resolvers_generic_receivers() {
    check(
        "const c={};const p=Promise.resolve(1);p.constructor=c;out=Promise.try.call(c,()=>p)===p",
        "true",
    );
    check("class P extends Promise{};const p=P.try(()=>({then(f){gc();f(8)}}));p.then(v=>out=[p instanceof P,v].join())","true,8");
    check("const {promise,resolve,reject}=Promise.withResolvers();promise.then(x=>out=x);resolve({then(f){gc();f(9)}});reject(5);gc()","9");
    check("const C=Promise.bind(null);const {promise,resolve}=Promise.withResolvers.call(C);gc();resolve(8);promise.then(x=>out=x)","8");
    check("out='';for(const f of [Promise.try,Promise.withResolvers]){try{new f()}catch(e){out+=e.name}}","TypeErrorTypeError");
}
