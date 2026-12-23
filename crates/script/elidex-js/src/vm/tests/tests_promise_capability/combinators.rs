//! ECMA-262 §§27.5.4.1–3 and 27.5.4.5.
use super::check;

fn each(source: &str, expected: &str) {
    for method in ["all", "allSettled", "any", "race"] {
        check(
            &source
                .replace(".M(", &format!(".{method}("))
                .replace(".M.", &format!(".{method}.")),
            expected,
        );
    }
}

#[test]
fn constructor_and_capture_order() {
    each(
        "class P extends Promise{};out=P.M([1]) instanceof P",
        "true",
    );
    each(
        "try{Promise.M.call({},[])}catch(e){out=e instanceof TypeError}",
        "true",
    );
    each("out='';function C(e){out+='C';e(()=>{},()=>{});return {x:1}}
        Object.defineProperty(C,'resolve',{get(){out+='G';gc();return function(x){gc();out+=this===C?'R':'?';return {get then(){gc();return ()=>{gc();out+='T'}}}}}});
        function* it(){gc();out+='I';yield 1;out+='N';yield 2}
        const q=Promise.M.call(C,it());out+=q.x","CGIRTNRT1");
    each("function C(e){e(()=>{},v=>out=v);return {x:2}}Object.defineProperty(C,'resolve',{get(){throw 7}});const q=Promise.M.call(C,[]);out+=q.x","9");
    each("function C(e){e(()=>{},()=>{throw 4})}C.resolve=3;try{Promise.M.call(C,[])}catch(e){out=e}","4");
}

#[test]
fn abrupt_item_and_close() {
    each("out='';class P extends Promise{static resolve(x){throw 3}}function* it(){try{yield 1;out+='N'}finally{out+='C'}}P.M(it()).catch(e=>out+=e)","C3");
    each(
        "out='';function C(e){e(()=>{},v=>{gc();out+=v.x;throw 9})}
        C.resolve=()=>({get then(){throw {x:4}}});
        function* it(){try{yield 1}finally{gc();out+='C';throw 8}}
        try{Promise.M.call(C,it())}catch(e){out+=e}",
        "C49",
    );
    each("Promise.resolve=()=>({then:Promise.prototype.then});Promise.M([1]).catch(e=>out=e instanceof TypeError)","true");
    each("out='';Promise.resolve=()=>7;Object.defineProperty(Number.prototype,'then',{get:function(){'use strict';out+=this===7?'G':'?';return function(){'use strict';out+=this===7?'T':'?'}}});Promise.M([1])","GT");
}

#[test]
fn callback_identity_and_guards() {
    check("out='';function C(e){e(x=>out+=x,x=>out+=x)}C.resolve=x=>({then(f,r){f(x);r(3);f(x)}});Promise.race.call(C,[1,2])","131232");
    check("function C(e){e(x=>out=JSON.stringify(x),()=>{})}C.resolve=x=>({then(f,r){r(x);f(2);r(3)}});Promise.allSettled.call(C,[1])",r#"[{"status":"rejected","reason":1}]"#);
    check("let saved;function C(e){e(a=>{gc();return a[0]+3},()=>{})}C.resolve=x=>({then(f){saved=f}});Promise.all.call(C,[1]);gc();out=saved(2)","5");
    check("out='';function C(e){e(()=>{},v=>{if(v instanceof AggregateError){out+=v.errors.length;throw 8}out+=v})}C.resolve=()=>{};Promise.any.call(C,[])","08");
}

#[test]
fn discarded_child_and_live_resolve() {
    check("out='';function C(e){e(()=>({get then(){gc();out+='T'}}),()=>{})}C.resolve=x=>Promise.resolve(x);Promise.race.call(C,[1]);gc()","T");
    check("Promise.resolve=()=>({then(f){f(7)}});function* it(){delete Promise.resolve;gc();yield 1;yield 2}Promise.all(it()).then(x=>out=x.join())","7,7");
    check("class P extends Promise{};Object.defineProperty(P.prototype,'then',{value:function(f){f(6)}});Promise.prototype.then.call(P.all([1]),a=>out=a[0])","6");
}

#[test]
fn callback_descriptors() {
    check("out='';function inspect(f){for(const k of ['name','length']){const d=Object.getOwnPropertyDescriptor(f,k);out+=d&&!d.writable&&!d.enumerable&&d.configurable?String(d.value):'?'}}
        new Promise((f,r)=>{inspect(f);inspect(r)});
        Promise.resolve=()=>({then(f,r){inspect(f);inspect(r)}});Promise.race([1]);Promise.allSettled([1])","111111");
}

#[test]
fn abrupt_construction_precedes_iterator_access() {
    each("out='';const it={get [Symbol.iterator](){out+='I'}};for(const C of [()=>{},function(){throw 7},function(e){e(1,2)}]){try{Promise.M.call(C,it)}catch(e){out+=e===7?'7':e.name}}","TypeError7TypeError");
    each("const o={};function C(e){e(()=>{},()=>{});return o}const B=C.bind(null);B.resolve=x=>Promise.resolve(x);out=Promise.M.call(B,[1])===o","true");
    each("out='';function C(e){e(()=>{},function(x){'use strict';out+=this===undefined?x:'?'})}C.resolve=x=>x;
        Promise.M.call(C,{[Symbol.iterator](){return {next(){throw 8},return(){out+='C'}}}})","8");
}

#[test]
fn saved_handlers_and_subscription_errors() {
    each(
        "out='';function C(e){e(()=>{},x=>out+=x.name)}
        for(const val of [null,undefined,{then:1}]){
            C.resolve=()=>val;function* it(){try{yield 1}finally{out+='C'}}Promise.M.call(C,it())
        }",
        "CTypeErrorCTypeErrorCTypeError",
    );
    check(
        "out='';let saved;function C(e){e(a=>out+='wrong',x=>out+=x)}
        C.resolve=x=>({then(f){saved=f}});function* it(){yield 1;throw 'stop'}
        Promise.all.call(C,it());gc();saved(2);gc()",
        "stop",
    );
    check(
        "out='';function C(e){e(()=>{throw 3},x=>out+=x)}C.resolve=x=>x;
        Promise.all.call(C,[]);Promise.race.call(C,[])",
        "3",
    );
    check(
        "out='';const f=x=>out+=x;function C(e){e(f,f)}
        C.resolve=x=>({then(a,b){out+=a===f&&b===f?'Y':'N';a(1);b(2)}});
        Promise.race.call(C,[0,0])",
        "Y12Y12",
    );
    check(
        "out='';function reject(){} function D(e){e(x=>out+=x.join(),reject)}
        D.resolve=x=>({then(f,r){out+=r===reject?'Y':'N';f(x);f(0)}});Promise.all.call(D,[3,4])",
        "YY3,4",
    );
}

#[test]
fn observable_callbacks_keep_identity_and_survive_collection() {
    check(
        "out='';function resolve(x){out+=x}function C(e){e(resolve,()=>{})}
        C.resolve=x=>({then(f,r){out+=f===resolve?'Y':'N';f(x);f(x)}});
        Promise.any.call(C,[1,2])",
        "Y11Y22",
    );
    check(
        "out='';let saved;
        function C(e){e(()=>{},x=>{gc();out+=x.errors[0].n;return 9})}
        C.resolve=x=>({then(f,r){saved=r}});
        Promise.any.call(C,[1]);gc();const value=saved({n:4});out+=value; saved({n:5})",
        "49",
    );
    each(
        "out='';function C(e){e(()=>{},x=>out+=x)}
        C.resolve=()=>({then(){throw 3}});
        function* items(){try{yield 1}finally{gc();out+='C'}}
        Promise.M.call(C,items())",
        "C3",
    );
    check(
        "const saved=Promise.resolve; delete Promise.resolve;gc();Promise.resolve=saved;
        const p=Promise.resolve(8);Object.defineProperty(p,'then',{get(){
           Object.defineProperty(Promise,Symbol.species,{get(){throw 5}});
           return Promise.prototype.then
        }});
        const q=Promise.all([p]);delete Promise[Symbol.species];q.catch(x=>out=x)",
        "5",
    );
}
