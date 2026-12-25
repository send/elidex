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
