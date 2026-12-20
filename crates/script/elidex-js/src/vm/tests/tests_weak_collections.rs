use super::super::{value::JsValue, Vm};

fn check(code: &str) {
    let mut vm = Vm::new();
    assert_eq!(vm.eval(code).unwrap(), JsValue::Boolean(true), "{code}");
}

#[test]
fn weak_collections_keys_and_methods() {
    check(
        "const a={}, b=Symbol('b'), c=Symbol.for('c'), d=Symbol.iterator;
    const m=new WeakMap([[a,1],[b,2]]), s=new WeakSet([a,b]);
    function fails(fn){try{fn();}catch(e){return e instanceof TypeError;}}
    m.set(d,3)===m && s.add(d)===s && m.get(a)===1 && m.get(b)===2 && m.has(d) &&
    s.has(a) && s.has(b) && s.has(d) && !s.has(c) && !m.delete(c) && m.get(3)===undefined &&
    fails(()=>m.set(c,1)) && fails(()=>s.add(3)) && fails(()=>m.get.call(s,a)) &&
    fails(()=>WeakMap()) && fails(()=>WeakSet()) && m.delete(a) && !m.has(a) &&
    s.delete(b) && !s.delete(b) && m.size===undefined && !s[Symbol.iterator] &&
    Object.prototype.toString.call(m)==='[object WeakMap]' && WeakSet.length===0 &&
    m.getOrInsert.length===2 && m.getOrInsertComputed.length===2;",
    );
}

#[test]
fn weak_collections_callback_reentry_and_close() {
    check(
        "const m=new WeakMap(), a={}, b={}, c={};
    let caught=0, closed=0;
    m.getOrInsert(a,undefined);
    try{m.getOrInsertComputed(a,0);}catch(e){if(e instanceof TypeError)caught++;}
    try{m.getOrInsertComputed(b,k=>{m.set(k,3);throw b;});}catch(e){if(e===b)caught++;}
    try{new WeakSet({[Symbol.iterator](){return {next(){return {value:0,done:false};},
         return(){closed++;return {};}};}});}catch(e){if(e instanceof TypeError)caught++;}
    caught===3 && closed===1 && m.getOrInsert(a,5)===undefined && m.get(b)===3 &&
    m.getOrInsertComputed(c,k=>{m.set(k,4);return 5;})===5 && m.get(c)===5;",
    );
}

#[test]
fn weak_collections_fixed_point_and_dead_cycles() {
    let mut vm = Vm::new();
    vm.eval(
        "globalThis.m=new WeakMap();globalThis.n=new WeakMap();globalThis.s=new WeakSet();
    globalThis.start={};globalThis.sym=Symbol();
    (function(){
        const mid={}, last={answer:42};
        n.set(mid,last);m.set(start,{mid});m.set(mid,{extra:7});s.add(last);m.set(sym,{tag:8});
    })(); undefined;",
    )
    .unwrap();
    vm.inner.collect_garbage();
    assert_eq!(
        vm.eval(
            "n.get(m.get(start).mid).answer===42 && m.get(m.get(start).mid).extra===7 &&
        s.has(n.get(m.get(start).mid)) && m.get(sym).tag===8;"
        )
        .unwrap(),
        JsValue::Boolean(true)
    );
    let JsValue::Object(id) = vm
        .eval("(function(){const key={};s.add(key);m.set(key,{key});return key;})();")
        .unwrap()
    else {
        panic!()
    };
    vm.eval("undefined").unwrap();
    vm.inner.collect_garbage();
    assert!(vm.inner.objects[id.0 as usize].is_none());
    while vm.inner.free_objects.contains(&id.0) {
        let fresh = vm.inner.create_object_with_methods(&[]);
        if fresh == id {
            vm.set_global("reused", JsValue::Object(fresh));
            assert_eq!(
                vm.eval("!s.has(reused) && !m.has(reused)").unwrap(),
                JsValue::Boolean(true)
            );
            return;
        }
    }
    panic!("expected recycled key");
}

#[test]
fn weak_collections_dead_owner_and_reverse_chain() {
    let mut vm = Vm::new();
    let JsValue::Object(dead) = vm
        .eval(
            "globalThis.key={};
        (function(){let v={};new WeakMap([[key,v]]);return v;})()",
        )
        .unwrap()
    else {
        panic!()
    };
    // Check the slot before the chain allocations can trigger GC and reuse it.
    vm.inner.collect_garbage();
    assert!(vm.inner.objects[dead.0 as usize].is_none());

    vm.eval(
        "globalThis.rootMap=new WeakMap();globalThis.edges=new WeakMap();
        (function(){
            let next={answer:42};
            for(let i=0;i<64;i++){const k={};edges.set(k,next);next=k;}
            rootMap.set(key,{next});
        })();undefined;",
    )
    .unwrap();
    vm.inner.collect_garbage();
    assert_eq!(
        vm.eval(
            "let node=rootMap.get(key).next;
        for(let i=0;i<64;i++){node=edges.get(node);}
        node.answer;"
        )
        .unwrap(),
        JsValue::Number(42.0)
    );
}

#[test]
fn weak_collections_gc_in_initializer() {
    let mut vm = Vm::new();
    let gc = vm.inner.create_native_function("gc", |ctx, _, _| {
        ctx.vm.collect_garbage();
        Ok(JsValue::Undefined)
    });
    vm.set_global("gc", JsValue::Object(gc));
    assert_eq!(
        vm.eval(
            "const m=new WeakMap();
        m.getOrInsertComputed({}, k=>{m.set(k,{n:41});gc();return m.get(k).n+1;});"
        )
        .unwrap(),
        JsValue::Number(42.0)
    );
}

#[cfg(feature = "engine")]
#[test]
fn weak_collections_keep_host_data_and_reject_cloning() {
    let mut vm = Vm::new();
    vm.eval("globalThis.key={};globalThis.m=new WeakMap([[key,new Blob(['abc'])]]);undefined;")
        .unwrap();
    vm.inner.collect_garbage();
    assert_eq!(
        vm.eval(
            "let failures=0;
        for(const v of [m,new WeakSet()]){
            try{structuredClone(v);}catch(e){if(e.name==='DataCloneError')failures++;}
        }
        failures===2 && m.get(key).size===3;"
        )
        .unwrap(),
        JsValue::Boolean(true)
    );
}
