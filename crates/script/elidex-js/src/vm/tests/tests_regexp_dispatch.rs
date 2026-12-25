use super::super::{
    value::{JsValue, NativeContext, VmError},
    Vm,
};
use super::eval_bool;

#[test]
fn match_and_search_dispatch_before_coercion() {
    for name in ["match", "search"] {
        assert!(eval_bool(&format!(
            r"
        const key = Symbol.{name}, method = String.prototype.{name};
        const receiver = {{ toString() {{ throw 1 }} }};
        const pattern = {{ [key](s) {{ return this === pattern && s === receiver }} }};
        const desc = Object.getOwnPropertyDescriptor(RegExp.prototype, key);
        let threw = false;
        try {{ method.call(null,pattern) }} catch(e) {{ threw = e.name === 'TypeError' }}
        threw && typeof key === 'symbol' && desc.writable && desc.configurable && !desc.enumerable &&
        desc.value.length === 1 && desc.value.name === '[Symbol.{name}]' && method.call(receiver,pattern)
        "
        )));
        assert!(eval_bool(&format!(
            r"
        const key=Symbol.{name};
        RegExp.prototype[key] = function(s) {{ return this.source === 'x' && s === 'abc' }};
        let threw=false;
        try {{ 'abc'.{name}({{[key]:1}}) }} catch(e) {{ threw=e.name==='TypeError' }}
        threw && 'abc'.{name}('x') && 'abc'.{name}({{[key]:null,toString(){{return 'x'}}}})
        "
        )));
    }
}

#[test]
fn match_exec_and_empty_utf16_progress() {
    assert!(eval_bool(
        r"
        const s='\uD83D\uDE00', r=/x/;
        const result={x:42};
        r.exec=()=>result;
        const raw = 'a'.match(r)===result;
        r.exec=()=>1;
        let threw=false;
        try { 'a'.match(r) } catch(e) { threw=e.name==='TypeError' }
        raw && threw && s.match(/(?:)/gu).length===2 && s.match(/(?:)/g).length===3
    "
    ));
}

#[test]
fn match_getters_can_replace_exec_during_iteration() {
    assert!(eval_bool(
        r"
        const r=/x/g;
        Object.defineProperty(r,'flags',{get(){
            r.exec=()=>({get 0(){ r.exec=()=>null; return 'changed' }});
            return 'g'
        }});
        'x'.match(r).join() === 'changed'
    "
    ));
}

#[test]
fn search_restores_before_index_but_leaves_abrupt_writes() {
    assert!(eval_bool(
        r"
        const r=/x/g, token={};
        r.lastIndex=-0;
        r.exec=function(s){
            if(!Object.is(this.lastIndex,0)) throw 1;
            this.lastIndex=4;
            return {get index(){return Object.is(r.lastIndex,-0) ? token : null}}
        };
        const restored='x'.search(r)===token;
        r.exec=()=>{r.lastIndex=5;throw token};
        let abrupt=false;
        try {'x'.search(r)} catch(e) {abrupt=e===token && r.lastIndex===5}
        restored && abrupt
    "
    ));
}

#[test]
fn search_keeps_temporaries_alive_through_script() {
    fn collect(ctx: &mut NativeContext<'_>, _: JsValue, _: &[JsValue]) -> Result<JsValue, VmError> {
        ctx.vm.collect_garbage();
        Ok(JsValue::Undefined)
    }
    let mut vm = Vm::new();
    let f = vm.inner.create_native_function("collect", collect);
    vm.set_global("collect", JsValue::Object(f));
    assert_eq!(
        vm.eval(
            r"
        const r=/x/;
        r.lastIndex={n:7};
        r.exec=function(s){collect();return {index:s.length}};
        const i='xxx'.search(r);
        i===3 && r.lastIndex.n===7
    "
        )
        .unwrap(),
        JsValue::Boolean(true)
    );
}

#[test]
fn protocol_guard_rechecks_slots_and_descriptors() {
    use super::super::natives_regexp::protocol::ordinary_protocol;
    for change in [
        "RegExp.prototype.exec = () => null",
        "Object.defineProperty(RegExp.prototype,'flags',{get(){return 'g'}})",
        "Object.defineProperty(RegExp.prototype,'global',{get(){return true}})",
        "RegExp.prototype[Symbol.match]=()=>null",
        "RegExp.prototype[Symbol.search]=()=>42",
        "RegExp.prototype[Symbol.split]=()=>42",
        "RegExp.prototype[Symbol.matchAll]=()=>42",
        "RegExp.prototype[Symbol.replace]=()=>42",
        "Object.defineProperty(RegExp,Symbol.species,{get(){return RegExp}})",
        "RegExp.prototype.constructor = function Other(){}",
        "r.lastIndex={valueOf(){return 0}}",
        "Object.freeze(r)",
        "r.exec=()=>null",
    ] {
        let mut vm = Vm::new();
        let JsValue::Object(id) = vm.eval("var r=/a/g; r").unwrap() else {
            panic!()
        };
        assert!(ordinary_protocol(&NativeContext::new_call(&mut vm.inner), id).is_some());
        vm.eval(change).unwrap();
        assert!(
            ordinary_protocol(&NativeContext::new_call(&mut vm.inner), id).is_none(),
            "{change}"
        );
    }
}

#[test]
fn search_custom_exec_observes_saved_value_and_result_order() {
    assert!(eval_bool(
        r"
        let trace='', last=NaN;
        const r={
            get lastIndex(){ trace+='g'; return last },
            set lastIndex(v){ trace+='s'; last=v },
            exec(){trace+='e';return {get index(){trace+='i';return 'position'}}}
        };
        const answer=RegExp.prototype[Symbol.search].call(r,42);
        answer==='position' && Number.isNaN(last) && trace==='gsegsi'
    "
    ));
}

#[test]
fn match_and_search_ignore_primitive_protocol_properties() {
    assert!(eval_bool(
        r"
        String.prototype[Symbol.match]=String.prototype[Symbol.search]=()=>99;
        'abc'.match('b')[0]==='b' && 'abc'.search('b')===1 &&
        'abc'.match(new String('b'))===99 && 'abc'.search(new String('b'))===99
    "
    ));
}
