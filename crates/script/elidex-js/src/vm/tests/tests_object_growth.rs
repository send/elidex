//! Ordinary object storage across shape and dictionary representations.
use super::{eval_bool, Vm};
use crate::vm::value::JsValue;

/// Inspect storage before any later operation (especially delete) can migrate it.
pub(super) fn install_dictionary_probe(vm: &mut Vm) {
    let probe = vm
        .inner
        .create_native_function("assertDictionary", |ctx, _, args| {
            let [JsValue::Object(id)] = args else {
                panic!("expected one object")
            };
            assert!(ctx.vm.get_object(*id).storage.shape_id().is_none());
            Ok(JsValue::Undefined)
        });
    vm.set_global("assertDictionary", JsValue::Object(probe));
}

#[test]
fn integrity_levels_apply_after_deletion() {
    // ECMA-262 #sec-setintegritylevel changes each live descriptor.
    assert!(eval_bool(
        "const m={drop:0, keep:1}; delete m.drop;
         Object.seal(m); m.keep=2;
         const sealed=Object.isSealed(m) && !Object.isFrozen(m);
         Object.freeze(m);
         sealed && Object.isFrozen(m) && m.keep===2 &&
         !Object.getOwnPropertyDescriptor(m,'keep').writable;"
    ));
}

#[test]
fn ordered_keys_survive_compaction_and_reinsertion() {
    // ECMA-262 §10.1.11.1 OrdinaryOwnPropertyKeys.
    assert!(eval_bool(
        "const a=Symbol('a'), b=Symbol('a'), m={first:0,drop:0}; delete m.drop;
         m[a]=1; m['01']=1; m['4294967295']=2; m[10]=10; m[b]=2;
         m[2]=2; m['4294967294']=3; m['-0']=4;
         for(let i=0;i<512;i++){m['k'+i]=i;}
         for(let i=0;i<510;i++){delete m['k'+i];}
         delete m[a]; m[a]=3; delete m.first; m.first=4; delete m['01']; m['01']=8;
         Object.defineProperty(m,'k510',{value:8,enumerable:true});
         const syms=Object.getOwnPropertySymbols(m);
         Object.keys(m).join(',')==='2,10,4294967294,4294967295,-0,k510,k511,first,01' &&
         syms.length===2 && syms[0]===b && syms[1]===a &&
         m[a]===3 && m.k510===8 && m.k511===511;"
    ));
}

#[test]
fn deleting_before_integrity_changes_preserves_the_distinct_restrictions() {
    assert!(eval_bool(
        "const o={drop:1, k0:0}; delete o.drop; Object.freeze(o);
         let rejected=false; try{o.k0=9;}catch(e){rejected=e instanceof TypeError;}
         rejected && o.k0===0 && Object.isFrozen(o);"
    ));
    assert!(eval_bool(
        "const o={drop:1, k0:0}; delete o.drop; Object.seal(o);
         try{delete o.k0;}catch(e){} o.k0=9;
         o.k0===9 && Object.isSealed(o) && !Object.isFrozen(o);"
    ));
    assert!(eval_bool(
        "const o={drop:1, k0:0}; delete o.drop; Object.preventExtensions(o);
         o.k0=1; let updated=o.k0===1; delete o.k0;
         try{o.k0=9;}catch(e){} updated && !('k0' in o);"
    ));
}

#[test]
fn generic_descriptor_and_freeze_preserve_accessors_across_gc() {
    let mut vm = Vm::new();
    let root = vm
        .eval(
            "var saved=7, o={drop:1, get x(){return saved;}, set x(v){saved=v;}};
             delete o.drop; Object.defineProperty(o,'x',{enumerable:false});
             Object.freeze(o);",
        )
        .unwrap();
    vm.set_global("o", root);
    vm.inner.collect_garbage();
    let result = vm
        .eval(
            "const before=o.x; o.x=9;
        before===7 && o.x===9 && Object.isFrozen(o) && Object.keys(o).length===0;",
        )
        .unwrap();
    assert!(matches!(result, JsValue::Boolean(true)));
}

#[test]
fn failed_definition_does_not_publish_a_global() {
    assert!(eval_bool(
        "globalThis.drop=1; delete globalThis.drop; Object.preventExtensions(globalThis);
         (function(){try{Object.defineProperty(globalThis,'zzNew',{value:1});}
         catch(e){return typeof zzNew==='undefined' && !('zzNew' in globalThis);}
         return false;})();"
    ));
}

#[test]
fn duplicate_json_names_update_in_place_and_delete_once() {
    assert!(eval_bool(
        r#"const o=JSON.parse('{"k0":0,"k1":1,"k0":42}');
           const ok=o.k0===42 && Object.keys(o).join(',')==='k0,k1';
           delete o.k0;
           ok && JSON.stringify(o)==='{"k1":1}' && Object.keys(o).join(',')==='k1';"#
    ));
}

#[test]
fn deleted_dictionary_value_is_not_traced() {
    let mut vm = Vm::new();
    let root = vm
        .eval("var o={drop:1,live:{n:1},a:2,b:3,c:4}; delete o.drop; o;")
        .unwrap();
    vm.set_global("o", root);
    let JsValue::Object(id) = vm.eval("o.gone={}; o.gone;").unwrap() else {
        panic!("expected an object")
    };
    vm.eval("delete o.gone; 0;").unwrap();
    vm.inner.collect_garbage();
    assert!(vm.inner.objects[id.0 as usize].is_none());
    assert!(matches!(
        vm.eval("o.live.n===1;").unwrap(),
        JsValue::Boolean(true)
    ));
}

#[test]
fn reviver_ignores_refused_data_definitions_and_deletions() {
    // ECMA-262 §25.5.2.4, steps 5.c.ii.3–4: either operation can return false.
    for drop in ["", "if(k==='drop')return undefined;"] {
        for replacement in ["v", "9", "undefined"] {
            assert!(eval_bool(&format!(
                r#"
                let visited=false;
                const o=JSON.parse('{{"drop":0,"x":1,"tail":2}}',function(k,v){{
                    {drop}
                    if(k==='x'){{Object.freeze(this);return {replacement};}}
                    if(k==='tail')visited=true;
                    return v;
                }});
                visited && o.x===1 && o.tail===2 && Object.isFrozen(o);"#
            )));
        }
    }
}

#[test]
fn reviver_replaces_configurable_accessor_without_calling_its_setter() {
    for drop in ["", "if(k==='drop')return undefined;"] {
        assert!(eval_bool(&format!(
            r#"
            let called=false;
            const o=JSON.parse('{{"drop":0,"x":1}}',function(k,v){{
                {drop}
                if(k==='x'){{
                    Object.defineProperty(this,'x',{{configurable:true,enumerable:false,
                        set(v){{called=true;}}}});
                    return 42;
                }}
                return v;
            }});
            const d=Object.getOwnPropertyDescriptor(o,'x');
            !called && d.value===42 && d.enumerable && d.writable && d.configurable;"#
        )));
    }
}

#[test]
fn reviver_updates_nested_value_once_after_parent_enters_dictionary() {
    assert!(eval_bool(
        r#"
        const o=JSON.parse('{"drop":0,"x":{"k":1},"tail":2}',function(k,v){
            if(k==='drop')return undefined;
            if(k==='x')return {k:v.k+1};
            return v;
        });
        const ok=Object.keys(o).join(',')==='x,tail' && o.x.k===2;
        delete o.x; ok && JSON.stringify(o)==='{"tail":2}';"#
    ));
}

#[test]
fn invalid_get_stops_before_reading_set() {
    assert!(eval_bool(
        "const o={drop:0,x:1}; delete o.drop;
         let rejected=false;
         try{Object.defineProperty(o,'x',{get:0,get set(){delete o.x;}});}
         catch(e){rejected=e instanceof TypeError;}
         rejected && o.x===1;"
    ));
}

#[test]
fn create_data_property_publishes_global_data_only_on_success() {
    use crate::vm::value::PropertyKey;
    let mut vm = Vm::new();
    let global = vm.inner.global_object;
    let name = PropertyKey::String(vm.inner.strings.intern("created"));
    let missing = PropertyKey::String(vm.inner.strings.intern("missing"));
    assert!(vm
        .inner
        .create_data_property(global, name, JsValue::Boolean(true))
        .unwrap());
    vm.eval("Object.defineProperty(globalThis,'created',{configurable:false}); Object.preventExtensions(globalThis);").unwrap();
    assert!(!vm
        .inner
        .create_data_property(global, name, JsValue::Boolean(false))
        .unwrap());
    assert!(!vm
        .inner
        .create_data_property(global, missing, JsValue::Boolean(true))
        .unwrap());
    assert!(matches!(
        vm.get_global("created"),
        Some(JsValue::Boolean(true))
    ));
    assert!(vm.get_global("missing").is_none());
}

#[test]
fn distinct_keys_and_reconfigurations_stop_creating_shapes() {
    for change in [
        "m['k'+i]=i;",
        "Object.defineProperty(m,'x',{enumerable:i%2===1});",
    ] {
        let mut vm = Vm::new();
        let m = vm.eval("({x:0});").unwrap();
        vm.set_global("m", m);
        for start in [0, 256] {
            let before = vm.inner.shapes.len();
            vm.eval(&format!(
                "for(let i={start};i<{};i++){{{change}}}",
                start + 256
            ))
            .unwrap();
            if start != 0 {
                assert_eq!(before, vm.inner.shapes.len(), "{change}");
            }
        }
    }
}

#[test]
fn call_site_rechecks_receiver_and_direct_prototype_after_growth_and_gc() {
    for setup in [
        "const a=p,b=q;",
        "const a=Object.create(p),b=Object.create(q);",
    ] {
        let mut vm = Vm::new();
        install_dictionary_probe(&mut vm);
        let check = vm
            .eval(&format!(
                "(function(){{
            const p={{m(){{return 1;}}}},q={{m(){{return 2;}}}};
            {setup}
            function f(o){{return o.m();}}
            if(f(a)!==1 || f(b)!==2 || f(a)!==1) throw 0;
            for(let i=0;i<256;i++) p['k'+i]=i;
            assertDictionary(p);
            p.m=function(){{return 3;}};
            return function(){{return f(a)===3 && f(b)===2 && f(a)===3;}};
        }})();"
            ))
            .unwrap();
        vm.set_global("check", check);
        vm.inner.collect_garbage();
        assert!(matches!(
            vm.eval("check();").unwrap(),
            JsValue::Boolean(true)
        ));
    }
}

#[test]
fn transition_budget_counts_changes_not_value_updates_or_intrinsic_slots() {
    use crate::vm::shape::TRANSITION_LIMIT;
    for init in ["({})", "Array.prototype"] {
        let mut vm = Vm::new();
        let JsValue::Object(id) = vm.eval(init).unwrap() else {
            panic!("expected object")
        };
        vm.set_global("receiver", JsValue::Object(id));
        let initial = vm
            .inner
            .get_object(id)
            .storage
            .iter_keys(&vm.inner.shapes)
            .count();
        vm.eval(&format!(
            "for(let i=0;i<{TRANSITION_LIMIT};i++) receiver['extra'+i]=i;
                         for(let i=0;i<100;i++) receiver.extra0=i;"
        ))
        .unwrap();
        let storage = &vm.inner.get_object(id).storage;
        assert!(storage.shape_id().is_some());
        assert_eq!(
            storage.iter_keys(&vm.inner.shapes).count(),
            initial + usize::from(TRANSITION_LIMIT)
        );
        let result = vm
            .eval(
                "Object.defineProperty(receiver,'extra0',{enumerable:false});
             const d=Object.getOwnPropertyDescriptor(receiver,'extra0');
             receiver.extra0===99 && !d.enumerable;",
            )
            .unwrap();
        assert!(matches!(result, JsValue::Boolean(true)));
        assert!(vm.inner.get_object(id).storage.shape_id().is_none());
    }
}

#[test]
fn json_duplicate_at_the_limit_does_not_spend_a_transition() {
    use crate::vm::shape::TRANSITION_LIMIT;
    for count in [TRANSITION_LIMIT - 1, TRANSITION_LIMIT, TRANSITION_LIMIT + 1] {
        let mut vm = Vm::new();
        let src = format!(
            r#"(function(){{
            const o={{}};for(let i=0;i<{count};i++)o['k'+i]=i;
            return JSON.parse(JSON.stringify(o).slice(0,-1)+',"k0":42}}');
        }})();"#
        );
        let JsValue::Object(id) = vm.eval(&src).unwrap() else {
            panic!("expected object")
        };
        assert_eq!(
            vm.inner.get_object(id).storage.shape_id().is_some(),
            count <= TRANSITION_LIMIT
        );
        vm.set_global("parsed", JsValue::Object(id));
        let check = format!(
            "const keys=Object.keys(parsed);
             const ok=parsed.k0===42 && keys[0]==='k0' && keys.length==={count};
             delete parsed.k0;
             ok && Object.keys(parsed).length==={count}-1 &&
             JSON.stringify(parsed).indexOf('k0')===-1;"
        );
        assert!(matches!(vm.eval(&check).unwrap(), JsValue::Boolean(true)));
    }
}

#[test]
fn getter_can_migrate_and_compact_its_receiver_before_the_next_ic_read() {
    let mut vm = Vm::new();
    install_dictionary_probe(&mut vm);
    let read = vm
        .eval(
            "(function(){
        let calls=0;
        const o={get x(){
            if(++calls===2){
                for(let i=0;i<256;i++) this['k'+i]=i;
                assertDictionary(this);
                for(let i=0;i<250;i++) delete this['k'+i];
            }
            return calls;
        }};
        function f(){return o.x;}
        if(f()!==1 || f()!==2) throw 0;
        return function(){return f()===3 && o.k255===255 && !('k0' in o);};
    })();",
        )
        .unwrap();
    vm.set_global("read", read);
    vm.inner.collect_garbage();
    assert!(matches!(
        vm.eval("read();").unwrap(),
        JsValue::Boolean(true)
    ));
}

#[test]
fn key_beyond_u16_does_not_alias_the_first_slot() {
    let mut vm = Vm::new();
    let JsValue::Object(id) = vm
        .eval("const o={}; for(let i=0;i<256;i++)o['k'+i]=i; o;")
        .unwrap()
    else {
        panic!("expected object")
    };
    // Fail cheaply if the shared chain is ever left unbounded again.
    assert!(vm.inner.get_object(id).storage.shape_id().is_none());
    vm.set_global("large", JsValue::Object(id));
    let ok = vm
        .eval(
            "for(let i=256;i<=65536;i++)large['k'+i]=i;
         const keys=Object.keys(large);
         const distinct=large.k0===0 && large.k65536===65536;
         large.k65536=-1;
         const first=large.k0;
         large.k0=-2;
         distinct && first===0 && large.k65536===-1 &&
         keys.length===65537 && keys[0]==='k0' && keys[65536]==='k65536';",
        )
        .unwrap();
    assert!(matches!(ok, JsValue::Boolean(true)));
}
