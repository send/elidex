//! Ordinary object storage across shape and dictionary representations.
use super::{eval_bool, Vm};
use crate::vm::value::JsValue;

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
