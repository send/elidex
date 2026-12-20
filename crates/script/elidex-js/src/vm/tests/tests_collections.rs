use super::super::{value::JsValue, Vm};

fn check(source: &str) {
    let mut vm = Vm::new();
    assert_eq!(vm.eval(source).unwrap(), JsValue::Boolean(true), "{source}");
}

#[test]
fn collections_publish_with_iterables() {
    check(
        "var m = new Map([[1,2],[1,3]]), s = new Set([4,4,5]);
           var copied = new Map(m), values = new Set(s), sum = 0;
           copied.forEach(function(v) { sum += v; });
           for (var x of values) sum += x;
           copied.size === 1 && copied.get(1) === 3 && values.size === 2 && sum === 12;",
    );
    check(
        "Number.prototype[Symbol.iterator] = function() { return [7].values(); };
           new Set(1).has(7);",
    );
}

#[test]
fn collections_keys_and_returns() {
    check(
        "var m = new Map(), s = new Set(), a = {}, b = {};
        var x = Symbol('s'), y = Symbol('s');
        m.set(a, 1).set(b, 2).set(x, 3).set(y, 4).set(NaN, 5).set(-0, -0);
        s.add(a).add(b).add(x).add(y).add(NaN).add(NaN).add(-0).add(0);
        m.size === 6 && m.get(a) === 1 && m.get(b) === 2 && m.get(x) === 3 &&
        m.get(y) === 4 && m.get(NaN) === 5 && 1/m.get(0) === -Infinity &&
        s.size === 6 && s.has(NaN) && s.has(0) && s.add(a) === s &&
        m.set(undefined, undefined) === m && m.has(undefined) &&
        m.delete(undefined) && !m.delete(undefined) && !m.has(undefined) &&
        s.delete(x) && !s.has(x) && s.has(y) &&
        s.clear() === undefined && m.clear() === undefined && !s.size && !m.size;",
    );
    check(
        "var m = new Map(null), s = new Set(undefined);
        var p = 'ab'; m.set(p + 'c', 1); m.set('abc', 2);
        s.add(1).add(1n).add(true).add(null).add(undefined).add('1');
        m.size === 1 && m.get('abc') === 2 && s.size === 6 && s.has(1n);",
    );
}

#[test]
fn collections_brands_and_properties() {
    check(
        "var m = new Map(), s = new Set();
        var size = Object.getOwnPropertyDescriptor(Map.prototype,'size');
        m.extra = 1; m.set('hidden', 2);
        m.constructor === Map && s.constructor === Set && Map[Symbol.species] === Map &&
        Set[Symbol.species] === Set && Map.prototype.set.length === 2 &&
        Set.prototype.add.length === 1 && !size.enumerable && size.configurable &&
        size.set === undefined && size.get.call(m) === 1 &&
        Object.prototype.toString.call(m) === '[object Map]' &&
        JSON.stringify(m) === '{\"extra\":1}' && JSON.stringify(s) === '{}';",
    );
    for expr in [
        "Map()",
        "Set()",
        "Map.prototype.get(1)",
        "Set.prototype.has(1)",
        "Map.prototype.clear.call(new Set())",
        "Set.prototype.delete.call(new Map(),1)",
    ] {
        check(&format!("var caught=false; try {{ {expr}; }} catch(e) {{ caught=e instanceof TypeError; }} caught;"));
    }
}

#[cfg(feature = "engine")]
#[test]
fn collections_clone_preserves_graph() {
    // Add a nested getter that changes the source collection when
    // #11-structured-clone-accessor-get closes.
    check(
        "var m=new Map(), s=new Set(), k={};
        m.set(k, s).set(m, k); s.add(s).add(k); m.extra=1;
        var c=structuredClone(m), key=c.get(c), t=c.get(key);
        c !== m && key !== k && t !== s && t.has(t) && t.has(key) &&
        c.size === 2 && t.size === 2 && !c.has(k) && !('extra' in c);",
    );
    check(
        "var caught=false;
        try { structuredClone(new Map().set(1, function(){})); }
        catch (e) { caught = e.name === 'DataCloneError'; } caught;",
    );
}

#[test]
fn collections_strong_edges_until_removal() {
    use super::super::{collections::Brand, value::ObjectKind};
    for brand in [Brand::Map, Brand::Set] {
        let mut vm = Vm::new();
        let inner = &mut vm.inner;
        let owner = inner.alloc_keyed_collection(brand, brand.prototype(inner));
        inner.stack.push(JsValue::Object(owner));
        let key = inner.create_array_object(vec![JsValue::Boolean(true)]);
        inner.stack.push(JsValue::Object(key));
        let value =
            (brand == Brand::Map).then(|| inner.create_array_object(vec![JsValue::Boolean(false)]));
        inner
            .insert_keyed_entry(
                JsValue::Object(owner),
                JsValue::Object(key),
                value.map(JsValue::Object),
            )
            .unwrap();
        inner.stack.pop();
        assert!(inner.gc_enabled);
        inner.force_gc_before_next_alloc = true;
        let _ = inner.create_array_object(vec![]);
        assert!(!inner.force_gc_before_next_alloc);
        for (id, sentinel) in [(Some(key), true), (value, false)] {
            if let Some(id) = id {
                let ObjectKind::Array { elements, .. } = &inner.get_object(id).kind else {
                    panic!()
                };
                assert_eq!(elements.as_slice(), [JsValue::Boolean(sentinel)]);
            }
        }
        let ObjectKind::Collection(store) = &mut inner.get_object_mut(owner).kind else {
            panic!()
        };
        if brand == Brand::Map {
            assert!(store.delete(JsValue::Object(key)));
        } else {
            store.clear();
        }
        inner.collect_garbage();
        for id in [Some(key), value].into_iter().flatten() {
            assert!(inner.objects[id.0 as usize].is_none());
        }
    }
}

#[test]
fn collections_general_bigints_wtf16_and_species() {
    check(
        r"new Set().add(42n).add(41n+1n).size === 1 &&
        new Set().add('\uD800').add('\uD801').size === 2 &&
        Object.getOwnPropertyDescriptor(Map, Symbol.species).get.call(7) === 7 &&
        Object.getOwnPropertyDescriptor(Set, Symbol.species).get.call(8) === 8;",
    );
}

#[test]
fn collections_alternate_new_target() {
    use super::super::value::VmErrorKind;
    for name in ["Map", "Set"] {
        let mut vm = Vm::new();
        let JsValue::Object(ctor) = vm.eval(name).unwrap() else {
            panic!()
        };
        let JsValue::Object(proto) = vm
            .eval("globalThis.custom = {}; globalThis.custom;")
            .unwrap()
        else {
            panic!()
        };
        let fallback = if name == "Map" {
            vm.inner.map_prototype
        } else {
            vm.inner.set_prototype
        };
        for (expr, expected) in [
            ("({prototype:globalThis.custom})", Some(proto)),
            ("({prototype:17})", fallback),
        ] {
            let JsValue::Object(target) = vm.eval(expr).unwrap() else {
                panic!()
            };
            let JsValue::Object(out) = vm
                .inner
                .call_construct_native(ctor, JsValue::Undefined, &[], target)
                .unwrap()
            else {
                panic!()
            };
            assert_eq!(vm.inner.get_object(out).prototype, expected);
        }
        let JsValue::Object(target) = vm
            .eval("({get prototype(){throw globalThis.custom;}})")
            .unwrap()
        else {
            panic!()
        };
        let err = vm
            .inner
            .call_construct_native(ctor, JsValue::Undefined, &[], target)
            .unwrap_err();
        assert!(matches!(err.kind,VmErrorKind::ThrowValue(JsValue::Object(v)) if v==proto));
    }
}

#[test]
fn collections_new_entries_drive_collection() {
    use super::super::collections::Brand;
    let mut vm = Vm::new();
    let vm = &mut vm.inner;
    for _ in 0..3 {
        vm.collect_garbage();
        let id = vm.alloc_keyed_collection(Brand::Map, vm.map_prototype);
        let map = JsValue::Object(id);
        let before = vm.gc_bytes_since_last;
        for i in 0..8192 {
            vm.insert_keyed_entry(map, JsValue::Number(f64::from(i)), Some(JsValue::Undefined))
                .unwrap();
        }
        let after = vm.gc_bytes_since_last;
        assert!(after > before && after >= vm.gc_threshold);
        vm.insert_keyed_entry(map, JsValue::Number(0.0), Some(JsValue::Null))
            .unwrap();
        assert_eq!(vm.gc_bytes_since_last, after);
        // Leave the map unrooted. The next allocation must trigger a collection.
        let _ = vm.create_array_object(Vec::new());
        assert!(vm.gc_bytes_since_last < after);
    }
}

#[cfg(feature = "engine")]
#[test]
fn collections_clone_stack_limit() {
    std::thread::Builder::new()
        .stack_size(2 * 1024 * 1024)
        .spawn(|| {
            for node in [
                "new Set().add(x)",
                "new Map().set(1,x)",
                "({child:x})",
                "[x]",
            ] {
                let mut vm = Vm::new();
                let err = vm
                    .eval(&format!(
                        "var x=null; for(var i=0;i<16384;i++) x={node}; structuredClone(x);"
                    ))
                    .unwrap_err();
                assert!(err.is_resource_limit(), "{node}: {err:?}");
                assert_eq!(
                    vm.eval("var a={}; a.self=a; var b=structuredClone(a); b !== a && b.self===b;")
                        .unwrap(),
                    JsValue::Boolean(true)
                );
            }
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn collections_live_callbacks() {
    check(
        "var m = new Map(), seen = '', ctx = {};
        m.set(1,'a').set(2,'b').set(3,'c');
        m.forEach(function(v,k,o) {
          if (o !== m || this !== ctx) throw 1;
          seen += k + v;
          if (k === 1) { m.delete(2); m.set(3,'z'); m.set(4,'d'); }
          if (k === 3) { m.clear(); m.set(5,'e'); }
        },ctx);
        seen === '1a3z5e';",
    );
    check(
        "var s = new Set(), seen = '', first = true;
        s.add(1).add(2);
        s.forEach(function(v,k,o) {
          if (o !== s || v !== k) throw 1;
          seen += v;
          if (first) { first=false; s.delete(1); s.add(1); }
        });
        seen === '121';",
    );
    for init in ["new Map().set(1,2)", "new Set().add(1)"] {
        check(&format!("var e={{}}, caught=false; try {{ ({init}).forEach(function(){{throw e;}}); }} catch(x) {{caught=x===e;}} caught;"));
    }
}

#[test]
fn collections_live_cursors() {
    check(
        "var m = new Map(), it = m.entries();
        m.set(-0,1).set(2,3);
        var a = it.next().value;
        m.clear(); m.set(4,5);
        var b = it.next().value, done = it.next().done;
        m.set(6,7);
        a !== b && 1/a[0] === Infinity && a[1]===1 && b[0]===4 && b[1]===5 &&
        done && it.next().done && m.entries === m[Symbol.iterator] &&
        m.keys().next().value === 4 && m.values().next().value === 5;",
    );
    check(
        "var s = new Set().add(-0).add(2), it = s[Symbol.iterator]();
        var first = it.next().value;
        s.delete(2); s.add(3);
        var pair = s.entries().next().value;
        s.keys === s.values && s.values === s[Symbol.iterator] &&
        1/first === Infinity && pair.length===2 && pair[0]===0 && pair[1]===0 &&
        it.next().value === 3 && it.next().done;",
    );
}

#[test]
fn collections_iterator_prototypes_and_brands() {
    check(
        "var m=new Map().entries(), s=new Set().values();
        var mp=Object.getPrototypeOf(m), sp=Object.getPrototypeOf(s);
        var ap=Object.getPrototypeOf([].values()), common=Object.getPrototypeOf(ap);
        var bad=false;
        try { mp.next.call(s); } catch(e) { bad=e instanceof TypeError; }
        bad && mp!==sp && mp!==ap && sp!==ap && common!==Object.prototype &&
        Object.getPrototypeOf(mp)===common && Object.getPrototypeOf(sp)===common &&
        !mp.hasOwnProperty(Symbol.iterator) && !sp.hasOwnProperty(Symbol.iterator) &&
        m[Symbol.iterator]()===m && s[Symbol.iterator]()===s &&
        Object.prototype.toString.call(m)==='[object Map Iterator]' &&
        Object.prototype.toString.call(s)==='[object Set Iterator]';",
    );
}

#[cfg(feature = "engine")]
#[test]
fn collections_iterator_clone_rejected() {
    for expr in ["new Map().keys()", "new Set().entries()"] {
        check(&format!("var caught=false; try {{ structuredClone({expr}); }} catch(e) {{ caught=e.name==='DataCloneError'; }} caught;"));
    }
}

#[test]
fn collections_capture_next_and_adder_once() {
    for (ctor, adder, item, result) in [
        ("Map", "set", "[i,i+1]", "out.get(2)===3"),
        ("Set", "add", "i", "out.has(2)"),
    ] {
        check(&format!("var log='', i=0, add={ctor}.prototype.{adder};
            Object.defineProperty({ctor}.prototype,'{adder}',{{get:function() {{
                log+='a'; return add;
            }}}});
            var input = {{[Symbol.iterator]:function() {{
                log+='i';
                return {{get next() {{
                    log+='n';
                    return function() {{
                        log+='s'; ++i;
                        Object.defineProperty(this,'next',{{value:function(){{throw 1;}},configurable:true}});
                        return {{done:i>2,value:{item}}};
                    }};
                }}}};
            }}}};
            new {ctor}(null);
            var out=new {ctor}(input);
            log==='ainsss' && out.size===2 && {result};"));
    }
}

#[test]
fn collections_constructor_closes_only_after_a_successful_step() {
    for ctor in ["Map", "Set"] {
        for (failure, expected) in [("next", 0), ("done", 0), ("value", 0), ("adder", 1)] {
            check(&format!(
                "var first={{}}, second={{}}, caught, closes=0, steps=0, point='{failure}';
                function fail(at) {{if (point===at) throw first;}}
                {ctor}.prototype.{adder}=function() {{fail('adder');}};
                var it={{[Symbol.iterator]:function(){{return this;}},
                  next:function(){{fail('next');if (++steps>1) return {{done:true}};return {{
                    get done(){{fail('done');return false;}},
                    get value(){{fail('value');return [1,2];}}
                  }};}},
                  return:function(){{++closes;throw second;}}
                }};
                try {{new {ctor}(it);}} catch(e) {{caught=e;}}
                caught===first && closes==={expected};",
                adder = if ctor == "Map" { "set" } else { "add" }
            ));
        }
    }
}

#[test]
fn collections_entry_access_and_return_precedence() {
    check(
        "var order='', err={}, caught, read=false, item={
           get '0'(){order+='k';return 1;},get '1'(){order+='v';throw err;}};
           var it={[Symbol.iterator]:function(){return this;},next:function(){if(read)return {done:true};read=true;return {value:item};},
             get return(){order+='r';throw 2;}};
           try {new Map(it);} catch(e) {caught=e;}
           caught===err && order==='kvr';",
    );
    check(
        "var closed=0, caught=false, read=false, it={[Symbol.iterator]:function(){return this;},
           next:function(){if(read)return {done:true};read=true;return {value:1};},return:function(){++closed;throw 2;}};
           try {new Map(it);} catch(e){caught=e instanceof TypeError;}
           caught && closed===1;",
    );
}

#[test]
fn collections_gc_during_reentrant_callbacks() {
    use super::super::value::{NativeContext, VmError};

    fn collect(
        ctx: &mut NativeContext<'_>,
        _this: JsValue,
        _args: &[JsValue],
    ) -> Result<JsValue, VmError> {
        ctx.vm.collect_garbage();
        Ok(JsValue::Undefined)
    }

    let mut vm = Vm::new();
    let gc = vm.inner.create_native_function("gc", collect);
    vm.set_global("gc", JsValue::Object(gc));
    let result = vm
        .eval(
            "var seen = '';
             new Map().set({n:1},{n:2}).forEach(function(v,k,m) {
               m.clear();
               gc();
               seen += this.prefix + k.n + v.n;
               if (k.n === 1) m.set({n:3},{n:4});
             }, {prefix:'m'});
             new Set().add({n:5}).forEach(function(v,k,s) {
               s.delete(k);
               gc();
               seen += this.prefix + v.n;
               if (k.n === 5) s.add({n:6});
             }, {prefix:'s'});
             seen === 'm12m34s5s6';",
        )
        .unwrap();
    assert_eq!(result, JsValue::Boolean(true));
}

#[test]
fn map_insertion_hits_and_validation() {
    check(
        "const m = new Map([[NaN,undefined]]);
         let calls=0, rejected=false;
         try { m.getOrInsertComputed(NaN, null); } catch(e) { rejected=e.name==='TypeError'; }
         rejected && m.getOrInsert(NaN,42)===undefined &&
         m.getOrInsertComputed(NaN,()=>++calls)===undefined && calls===0 &&
         m.getOrInsert('new',7)===7 && m.get('new')===7 &&
         m.getOrInsert.length===2 && m.getOrInsertComputed.length===2;",
    );
}

#[test]
fn map_insertion_reentrant_and_abrupt() {
    check(
        "const m = new Map();
         let zero=false;
         const value=m.getOrInsertComputed(-0,function(k){
             zero=1/k===Infinity;
             m.set(k,1).set('b',2);
             return 3;
         });
         const token={};
         let caught;
         try { m.getOrInsertComputed('c',k=>{ m.set(k,4); throw token; }); }
         catch(e) { caught=e; }
         zero && value===3 && m.get(0)===3 && m.get('c')===4 &&
         caught===token && [...m.keys()].join()==='0,b,c';",
    );
}

#[test]
fn set_operations_record_order_and_errors() {
    check(
        "const s=new Set([1,2]); let log='';
         const other={
           get size(){log+='s'; return {valueOf(){log+='n';return 2;}}},
           get has(){log+='h';return function(k){if(this!==other) throw 0;log+=k;return k===1;};},
           get keys(){log+='k';return function(){throw 7;};}
         };
         [...s.intersection(other)].join()==='1' && log==='snhk12';",
    );
    check(
        "const s=new Set();
         function error(size,has,keys){
           try { s.union({size,has,keys}); } catch(e){return e.name;}
         }
         const f=()=>[].values();
         error(NaN,f,f)==='TypeError' && error(-1,f,f)==='RangeError' &&
         error(-0.5,f,f)===undefined && error(Infinity,null,f)==='TypeError' &&
         error(0,f,1)==='TypeError';",
    );
}

#[test]
fn set_operations_select_live_or_copied_receiver() {
    check(
        "function run(op){
           const s=new Set([1,2]);
           const other={size:2,keys(){throw 7;},has(x){
             if(x===1){s.delete(2);s.add(3);}
             return x!==2;
           }};
           return [...s[op](other)].join();
         }
         run('difference')==='2' && run('intersection')==='1,3';",
    );
    check(
        "function run(op){
           const s=new Set([1,2,3]);
           const other={size:1,has(){throw 7;},keys(){
             s.add(4);
             return [3,3,2,5,5].values();
           }};
           return [...s[op](other)].join();
         }
         run('difference')==='1' && run('intersection')==='3,2' &&
         run('union')==='1,2,3,4,5' && run('symmetricDifference')==='1,4,5';",
    );
}

#[test]
fn set_operations_cache_next_and_use_intrinsic_result() {
    check(
        "const s=new Set([1,2]);
         const proto=Set.prototype;
         const add=proto.add;
         let reads=0;
         const other={size:1,has(){},keys(){
           return {get next(){
             reads++; add.call(s,3); let i=0;
             return function(){
               if(i++===0){s.delete(2);return {value:2};}
               return {done:true};
             };
           }};
         }};
         Set.prototype.add=function(){throw 9;};
         globalThis.Set=function(){throw 8;};
         const result=s.symmetricDifference(other);
         result!==s && Object.getPrototypeOf(result)===proto &&
         [...result].join()==='1,2,3' && reads===1;",
    );
}

#[test]
fn map_group_by_intrinsics_and_order() {
    check(
        "const group=Map.groupBy, proto=Map.prototype;
        const a={toString(){throw 7;}}, b={}, sym=Symbol('s');
        const keys=[a,b,a,-0,+0,NaN,NaN,sym,'1',1];
        let log='';
        proto.set=()=>{throw 8;};
        globalThis.Map=function(){throw 9;};
        const m=group.call(null,keys,function(v,i){
            'use strict';
            if(this!==undefined || !Object.is(v,keys[i]))throw 4;
            log+=i;
            return v;
        });
        const order=[...m.keys()];
        group.length===2 && group.name==='groupBy' && log==='0123456789' &&
        Object.getPrototypeOf(m)===proto && m.size===7 &&
        order[0]===a && order[1]===b && 1/order[2]===Infinity &&
        Number.isNaN(order[3]) && order[4]===sym && order[5]==='1' && order[6]===1 &&
        m.get(a).length===2 && m.get(a)[1]===a && m.get(a)!==m.get(b) &&
        1/m.get(0)[0]===-Infinity && m.get(NaN).length===2;",
    );
}

#[test]
fn map_group_by_iterates_once_and_checks_callback_first() {
    check(
        "let reads=0;
        const items={}; Object.defineProperty(items,Symbol.iterator,{get(){reads++; return function(){
            let i=0;return {get next(){reads++;return function(){
               return i===4?{done:true}:{value:++i};
            };}};
        };}});
        let bad=false;
        try{Map.groupBy(items,null);}catch(e){bad=e instanceof TypeError;}
        const m=Map.groupBy(items,x=>x%2);
        bad && reads===2 && m.get(1).join()==='1,3' && m.get(0).join()==='2,4';",
    );
    check("Map.groupBy([],()=>0).size===0;");
    check("Map.groupBy('aba',x=>x).get('a').join('')==='aa';");
}

#[test]
fn map_group_by_abrupt_close() {
    check(
        "let closed=0;
        const token={};
        function run(step){
            const items={[Symbol.iterator](){return {
                next(){if(step)throw token;return {value:1};},
                return(){closed++;throw 7;}
            };}};
            try{Map.groupBy(items,()=>{throw token;});}catch(e){return e===token;}
        }
        run(true) && closed===0 && run(false) && closed===1;",
    );
}

#[test]
fn map_group_by_roots_transient_keys_and_values() {
    let mut vm = Vm::new();
    let gc = vm.inner.create_native_function("gc", |ctx, _, _| {
        ctx.vm.collect_garbage();
        Ok(JsValue::Undefined)
    });
    vm.set_global("gc", JsValue::Object(gc));
    assert_eq!(
        vm.eval(
            "let i=0;
        const items={[Symbol.iterator](){return {next(){
            gc();return i===3?{done:true}:{value:{n:++i}};
        }};}};
        const groups=Map.groupBy(items,v=>{gc();return {key:v.n};});
        gc();
        const pairs=[...groups];
        pairs.length===3 && pairs[0][0].key===1 && pairs[0][1][0].n===1 &&
        pairs[2][0].key===3 && pairs[2][1][0].n===3;"
        )
        .unwrap(),
        JsValue::Boolean(true)
    );
}

#[test]
fn object_group_by_own_data_properties() {
    check(
        "const group=Object.groupBy;
        const result=group(['__proto__',10,'constructor',2,'2','__proto__'],x=>x);
        const desc=Object.getOwnPropertyDescriptor(result,'__proto__');
        group.name==='groupBy' && group.length===2 &&
        Object.getPrototypeOf(result)===null &&
        Object.getPrototypeOf(group([],x=>x))===null &&
        Object.keys(result).join(',')==='2,10,__proto__,constructor' &&
        desc.enumerable && desc.writable && desc.configurable &&
        Array.isArray(desc.value) && desc.value.join(',')==='__proto__,__proto__' &&
        result.constructor[0]==='constructor' && result[2][0]===2 && result[2][1]==='2';",
    );
}

#[test]
fn object_group_by_property_keys_coerce_and_close() {
    check(
        "const key=Symbol('k'), other=Symbol('k');
        const result=Object.groupBy([key,other,key],x=>({
            [Symbol.toPrimitive](hint){if(hint!=='string')throw 1;return x;}
        }));
        Object.keys(result).length===0 && Object.getOwnPropertySymbols(result).length===2 &&
        result[key].length===2 && result[other][0]===other;",
    );
    check(
        "let closed=0, caught=false;
        const source={[Symbol.iterator](){return {
            next(){return {value:1};},return(){closed++;throw 2;}
        };}};
        try{Object.groupBy(source,()=>({toString(){throw 1;}}));}
        catch(e){caught=e===1;}
        caught && closed===1;",
    );
}

#[test]
fn set_predicates_membership_and_brand() {
    check(
        "const a=new Set([NaN,-0]), b=new Set([0,NaN,3]), c=new Set([4]);
        let branded=false;
        try{Set.prototype.isSubsetOf.call({}, {get size(){throw 1;}});}
        catch(e){branded=e instanceof TypeError;}
        branded && a.isSubsetOf.length===1 && a.isSupersetOf.length===1 &&
        a.isDisjointFrom.length===1 && a.isSubsetOf(b) && b.isSupersetOf(a) &&
        !a.isSupersetOf(b) && !b.isSubsetOf(a) && !a.isDisjointFrom(b) &&
        b.isDisjointFrom(c) && c.isDisjointFrom(b) && new Set().isSubsetOf(a);",
    );
}

#[test]
fn set_predicates_size_shortcuts_and_live_has() {
    check(
        "const s=new Set([1,2]);let log='';
        const other={get size(){log+='s';return 1;},
          get has(){log+='h';return ()=>{throw 1;};},
          get keys(){log+='k';return ()=>{throw 2;};}};
        !s.isSubsetOf(other) && !new Set().isSupersetOf(other) && log==='shkshk';",
    );
    check(
        "function test(method,want) {
            const s=new Set([1,2]);let log='';
            const other={size:2,keys(){throw 1;},has(k){
                if(this!==other)throw 2;
                log+=k;if(k===1){s.delete(2);s.add(3);}
                return k===1?want:!want;
            }};
            return !s[method](other) && log==='13';
        }
        test('isSubsetOf',true) && test('isDisjointFrom',false);",
    );
}

#[test]
fn set_predicates_iterator_close() {
    check(
        "const s=new Set([1,2]);let closed=0;
        function test(name,key,finish) {
            const other={size:1,has(){throw 1;},keys(){
                if(this!==other)throw 2;
                let once=false;
                return {next(){if(once)return {done:true};once=true;return {value:key};},
                        return(){closed++;return finish();}};
            }};
            try{return s[name](other);}catch(e){return e;}
        }
        test('isSupersetOf',1,()=>{})===true && test('isDisjointFrom',3,()=>{})===true &&
        closed===0 && test('isSupersetOf',3,()=>({}))===false &&
        test('isDisjointFrom',1,()=>({}))===false &&
        test('isSupersetOf',3,()=>{throw 42;})===42 &&
        test('isDisjointFrom',1,()=>0) instanceof TypeError && closed===4;",
    );
}
