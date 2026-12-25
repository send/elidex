use super::super::{
    value::{JsValue, NativeContext, VmError},
    Vm,
};
use super::eval_bool;

#[test]
fn match_all_checks_flags_before_get_method() {
    assert!(eval_bool(
        r"
        let log='';
        const r={
            get [Symbol.match](){log+='m';return true},
            get flags(){log+='f';return 'i'},
            get [Symbol.matchAll](){log+='a';return ()=>0}
        };
        try {'abc'.matchAll(r);false} catch(e){e.name==='TypeError' && log==='mf'}
    "
    ));
    assert!(eval_bool(
        r"
        let log='';
        const receiver={toString(){throw 1}};
        const r={
            get [Symbol.match](){ log+='m'; return false },
            get flags(){ throw 2 },
            [Symbol.matchAll](s){ return this===r && s===receiver }
        };
        String.prototype.matchAll.call(receiver,r) && log==='m'
    "
    ));
}

#[test]
fn match_all_species_laziness_and_index_copy() {
    assert!(eval_bool(
        r"
        let log='', calls=0;
        const result={0:'ok'};
        function Factory(r,f){
            log+='C'+f;
            return {exec(s){calls++;return calls===1 && this.lastIndex===2 && s==='abc' ? result:null}}
        }
        const r={
            get constructor(){log+='c';return {get [Symbol.species](){log+='s';return Factory}}},
            get flags(){log+='f';return 'g'},
            get lastIndex(){log+='i';return 2.7}
        };
        const it=RegExp.prototype[Symbol.matchAll].call(r,'abc');
        log==='csfCgi' && calls===0 && it[Symbol.iterator]()===it &&
        it.next().value===result && it.next().done && it.next().done && calls===2
    "
    ));
}

#[test]
fn match_all_has_independent_unicode_progress() {
    assert!(eval_bool(
        r"
        const r=/(?:)/gu;
        r.lastIndex=1;
        const it='a\uD83D\uDE00'.matchAll(r);
        r.lastIndex=0;
        it.next().value.index===1 && it.next().value.index===3 && it.next().done &&
        r.lastIndex===0 && 'ab'.matchAll('b').next().value.index===1
    "
    ));
}

#[test]
fn split_uses_sticky_clone_and_captures() {
    assert!(eval_bool(
        r"
        const r=/(,)|;/g;
        r.lastIndex=1;
        const a='a;b,c'.split(r,4);
        a.length===4 && a[0]==='a' && a[1]===undefined && a[2]==='b' &&
        a[3]===',' && r.lastIndex===1 && ''.split(/x/).length===1 &&
        ''.split(/(?:)/).length===0 && 'a\uD83D\uDE00'.split(/(?:)/u).length===2
    "
    ));
    assert!(eval_bool(
        r"
        let flags='',log='';
        const r=/,/i;
        r.constructor={ [Symbol.species]:function(rx,f){flags=f;log+='c';return new RegExp(rx,f)} };
        const parts='a,b'.split(r,{valueOf(){log+='l';return 2}});
        log==='cl' && flags==='iy' && parts.join()==='a,b'
    "
    ));
}

#[test]
fn split_observes_limit_conversion_before_separator() {
    assert!(eval_bool(
        r"
        let log='';
        const sep={toString(){log+='s';return ','}};
        'a,b'.split(sep,{valueOf(){log+='l';return 0}}).length===0 && log==='ls' &&
        'undefined'.split(undefined).length===1 && 'a,b'.split(',',-0.5).length===0
    "
    ));
}

#[test]
fn iterator_traces_matcher_through_collection() {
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
        const r=/a/g;
        r.constructor={ [Symbol.species]:function(){
            return {n:0,exec(s){collect();return this.n++===0 ? {0:s}:null}}
        }};
        const it='abc'.matchAll(r);
        collect();
        it.next().value[0]==='abc' && it.next().done
    "
        )
        .unwrap(),
        JsValue::Boolean(true)
    );
}

#[test]
fn split_reloads_exec_after_limit_and_capture_getters() {
    assert!(eval_bool(
        r"
        let calls=0;
        const out='abc'.split(/a/,{valueOf(){
            RegExp.prototype.exec=function(){
                calls++;
                this.lastIndex=1;
                return {length:2,get 1(){
                    RegExp.prototype.exec=function(){calls++;return null};
                    return 'capture'
                }}
            };
            return 4
        }});
        out.join('|')==='|capture|bc' && calls===3
    "
    ));
}

#[test]
fn split_preserves_receiver_and_non_global_iterator_finishes_once() {
    assert!(eval_bool(
        r"
        const receiver={toString(){throw 1}};
        const limit={valueOf(){throw 2}};
        const sep={ [Symbol.split](s,n){return this===sep && s===receiver && n===limit} };
        const it=/a/[Symbol.matchAll]('aa');
        String.prototype.split.call(receiver,sep,limit) &&
        String.prototype.matchAll.length===1 && String.prototype.split.length===2 &&
        it.next().value.index===0 && it.next().done && it.next().done
    "
    ));
}

#[test]
fn split_literal_requires_exact_code_unit_matches() {
    assert!(eval_bool(
        r"
        const sep=/ab/gy;
        sep.lastIndex=7;
        'aababb'.split(sep).join('|')==='a||b' && sep.lastIndex===7 &&
        'aABb'.split(/ab/i).join('|')==='a|b' &&
        'a9b'.split(/\d/).join('|')==='a|b' &&
        'abc'.split(/./).length===4 &&
        'a\uD83D\uDE00b'.split(new RegExp('\uD83D','u')).length===1
    "
    ));
}
