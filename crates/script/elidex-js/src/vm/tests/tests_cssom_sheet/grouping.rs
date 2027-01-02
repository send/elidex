//! CSSOM §6.4 and CSS Conditional 3 §7. Exercise actual script-visible lists.
use super::links::run_with_link;
use super::run_with_css;

#[test]
fn grouping_sheet_lists_and_media_survive_unbound_gc() {
    super::generations::check_cssom_edge(
        "s.insertRule('@media screen{a{}}',0);
         const m=s.cssRules[0];
         keys.set(s,1); keys.set(s.cssRules,2); keys.set(m,3); keys.set(m.cssRules,4);
         keys.set(m.media,5); globalThis.q=m.media;",
        "(function(s){const m=s.cssRules[0]; return keys.get(s)===1 &&
          keys.get(s.cssRules)===2 && keys.get(m)===3 && keys.get(m.cssRules)===4 &&
          q===m.media && keys.get(q)===5;})(document.styleSheets[0])",
        true,
    );
}

#[test]
fn grouping_nested_inactive_rules_are_live_and_branded() {
    let out = run_with_css(
        "@supports (unknown:x){@media screen{p{color:red}}} @media print{@supports (display:grid){}}",
        "var s=document.styleSheets[0], list=s.cssRules, g=list.item(0), m=g.cssRules[0], p=m.cssRules[0];
         [list.length,list===s.cssRules,g===list[0],g.type,m.type,p.type,
          CSSRule.SUPPORTS_RULE,CSSRule.MEDIA_RULE,g instanceof CSSSupportsRule,
          m instanceof CSSMediaRule,m instanceof CSSConditionRule,g instanceof CSSGroupingRule,
          p instanceof CSSRule,g.parentRule===null,m.parentRule===g,p.parentRule===m,
          p.parentStyleSheet===s,m.parentStyleSheet===s,g.matches,m.matches,
          list[1].matches,list[1].cssRules[0].matches,list[1].cssRules[0].cssRules.length,
          m.cssRules.item(1)===null,m.cssRules[1]===undefined,Object.keys(m.cssRules).includes('0')].join(',');",
    );
    assert_eq!(out, "2,true,true,12,4,1,12,4,true,true,true,true,true,true,true,true,true,true,false,true,false,true,0,true,true,true");
}

#[test]
fn grouping_link_edits_preserve_held_rules_and_declarations() {
    let out = run_with_link(
        "@media print{a{color:red}}",
        "https://example.com/a.css",
        "var s=document.styleSheets[0], g=s.cssRules[0], l=g.cssRules, a=l[0], d=a.style;
         var i=g.insertRule('@supports (display:grid){b{}}');
         s.insertRule('p{}',0);
         var ok=g===s.cssRules[1] && l===g.cssRules && l[1]===a && d===l[1].style;
         g.deleteRule(0);
         [i,ok,l.length,l[0]===a,d.color,a.parentRule===g,g.parentStyleSheet===s].join(',');",
    );
    assert_eq!(out, "0,true,1,true,#ff0000,true,true");
}

#[test]
fn grouping_supports_prelude_and_media_list_follow_edits() {
    let out = run_with_css(
        "@supports ((display:grid) or future(x)){@media print{a{}}}",
        "var g=document.styleSheets[0].cssRules[0], m=g.cssRules[0], q=m.media;
         var keep=g.conditionText.includes('future(x)') && g.conditionText.startsWith('((');
         m.media='screen, print'; q.appendMedium('PRINT');
         var before=[q.length,q[0],q.item(1),q.item(2)===null,m.matches];
         q.deleteMedium('screen');
         var missing=''; try { q.deleteMedium('screen') } catch(e) { missing=e.name }
         var after=[m.media===q,String(q),m.conditionText,m.matches,missing];
         q.mediaText=null;
         [keep,g.matches,before.join('/'),after.join('/'),q.length,m.conditionText===''].join(',');",
    );
    assert_eq!(
        out,
        "true,true,2/screen/print/true/true,true/print/print/false/NotFoundError,0,true"
    );
}

#[test]
fn grouping_insert_delete_reparse_and_stale_references() {
    let out = run_with_css(
        "a{} @page{size:A4} @keyframes k{to{opacity:0}} b{}",
        "var s=document.styleSheets[0], owner=s.ownerNode, l=s.cssRules;
         var i=s.insertRule('@media screen{@supports (unknown:x){p{}}}',1);
         var m=l[1], g=m.cssRules[0], children=g.cssRules;
         g.insertRule('i{color:blue}',1);
         var old=children[1], first=owner.textContent;
         var ordered=first.indexOf('@page')<first.indexOf('@keyframes') &&
             first.indexOf('@keyframes')<first.indexOf('@media');
         owner.textContent=first+' ';
         var fresh=l[1], f=fresh.cssRules[0];
         var ok=f.cssRules.length===2 && f.cssRules[1].selectorText==='i' &&
             fresh!==m && old!==f.cssRules[1] && m.parentStyleSheet===s;
         s.deleteRule(1); s.insertRule('@media print{}',1);
         [i,ordered,ok,fresh.parentStyleSheet===null,fresh!==l[1],l[2].selectorText].join(',');",
    );
    assert_eq!(out, "1,true,true,true,true,b");
}

#[test]
fn grouping_errors_are_atomic_and_check_receiver_and_index() {
    let out = run_with_css(
        "@media screen{a{}}",
        "var s=document.styleSheets[0], m=s.cssRules[0], before=s.ownerNode.textContent;
         function error(f){try{f();return '-'}catch(e){return e.name}}
         [error(()=>m.insertRule('?',2)),error(()=>m.deleteRule(-1)),
          error(()=>m.insertRule('@media print{} b{}')),
          error(()=>m.insertRule('@supports (display:grid) and {}')),
          error(()=>CSSGroupingRule.prototype.deleteRule.call(s,0)),
          error(()=>new CSSMediaRule()),before===s.ownerNode.textContent,m.cssRules.length].join(',');",
    );
    assert_eq!(
        out,
        "IndexSizeError,IndexSizeError,SyntaxError,SyntaxError,TypeError,TypeError,true,1"
    );
}

#[test]
fn grouping_reentrant_index_conversion_targets_the_original_group() {
    let out = run_with_css(
        "@media screen{a{}}",
        "var s=document.styleSheets[0], g=s.cssRules[0];
         var idx={valueOf(){s.insertRule('@media print{}');return 0}};
         g.insertRule('b{}',idx);
         [s.cssRules[0].cssRules.length,s.cssRules[1]===g,g.cssRules[0].selectorText].join(',');",
    );
    assert_eq!(out, "0,true,b");
}

#[test]
fn grouping_gc_keeps_live_lists_and_retires_deleted_children() {
    use super::{
        bind_vm, build_doc_with_style, count_wrapper_kind, EcsDom, JsValue, SessionCore, Vm,
        WrapperKind,
    };
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let mut vm = Vm::new();
    let doc = build_doc_with_style(&mut dom, "@media screen{p{color:red}}");
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    vm.eval(
        "globalThis.g=document.styleSheets[0].cssRules[0];
             globalThis.l=g.cssRules; globalThis.d=l[0].style; g.insertRule('a{}');",
    )
    .unwrap();
    vm.inner.collect_garbage();
    assert!(matches!(
        vm.eval("l===g.cssRules && l[1].style===d && l[1].parentRule===g")
            .unwrap(),
        JsValue::Boolean(true)
    ));
    vm.eval("globalThis.d=null; globalThis.g=null; document.styleSheets[0].deleteRule(0);")
        .unwrap();
    vm.inner.collect_garbage();
    assert!(matches!(
        vm.eval("l.length===2 && l[1].parentRule.parentStyleSheet===null && l[1].style.color==='#ff0000'")
            .unwrap(),
        JsValue::Boolean(true)
    ));
    vm.eval("globalThis.l=null;").unwrap();
    vm.inner.collect_garbage();
    assert_eq!(count_wrapper_kind(&vm, WrapperKind::CssStyleRule), 0);
    vm.unbind();
}

#[test]
fn grouping_depth_and_css_text_roundtrip() {
    let out=run_with_css(
        "@supports (display:grid){@media screen{a{}}}",
        "var s=document.styleSheets[0], g=s.cssRules[0], before=g.cssText;
         g.cssText='b{}'; var same=g.cssText===before;
         var deep='@media screen{'.repeat(32)+'p{}'+'}'.repeat(32);
         var error=''; try{g.insertRule(deep)}catch(e){error=e.name}
         var i=s.insertRule(before,1);
         [same,error,g.cssRules.length,i,s.cssRules[1].cssRules[0].cssRules[0].selectorText].join(',');",
    );
    assert_eq!(out, "true,SyntaxError,1,1,a");
}

#[test]
fn grouping_detached_subtree_is_editable_in_isolation() {
    let out = run_with_css(
        "@media screen{@supports (display:grid){p{color:red}}} a{}",
        "var s=document.styleSheets[0], m=s.cssRules[0], g=m.cssRules[0], p=g.cssRules[0];
         s.deleteRule(0);
         var after=s.ownerNode.textContent;
         g.insertRule('b{}'); m.media='all';
         [m.parentRule===null,m.parentStyleSheet===null,m.matches,g.matches,
          g.parentRule===m,p.parentRule===g,p.parentStyleSheet===null,g.cssRules[1]===p,
          p.style.color,m.media.mediaText,after===s.ownerNode.textContent].join(',');",
    );
    assert_eq!(
        out,
        "true,true,false,true,true,true,true,true,#ff0000,all,true"
    );
}

#[test]
fn grouping_attribute_and_move_keep_identities() {
    let out=run_with_css(
        "@media screen{a{}}",
        "var s=document.styleSheets[0], owner=s.ownerNode, g=s.cssRules[0], l=g.cssRules, q=g.media, d=l[0].style;
         owner.setAttribute('data-x','1');
         var same=s.cssRules[0]===g;
         document.body.appendChild(owner);
         [same,g===owner.sheet.cssRules[0],g.cssRules===l,g.media===q,l[0].style===d].join(',');",
    );
    assert_eq!(out, "true,true,true,true,true");
}

#[test]
fn grouping_media_bad_eof_cannot_consume_following_rules() {
    let out = run_with_css(
        "@media print{a{}} b{}",
        "var s=document.styleSheets[0], q=s.cssRules[0].media;
         q.mediaText='future('; q.appendMedium('print');
         var written=s.ownerNode.textContent;
         s.ownerNode.textContent=written+' ';
         [s.cssRules.length,s.cssRules[0].media.length,s.cssRules[0].cssRules[0].selectorText,
          s.cssRules[1].selectorText].join(',');",
    );
    assert_eq!(out, "2,2,a,b");
}

#[test]
fn grouping_list_webidl_arguments_and_indices() {
    let out = run_with_css(
        "@media screen{a{}}",
        "function check(l){
            var error=''; try{ l.item() } catch(e){error=e.name}
            l.extra=1;
            return [error,l.item(undefined)===l[0],l[Symbol.iterator]===Array.prototype.values,
                    Object.keys(l).join('/')].join(',');
         }
         var m=document.styleSheets[0].cssRules[0];
         check(m.cssRules)+'|'+check(m.media);",
    );
    assert_eq!(
        out,
        "TypeError,true,true,0/extra|TypeError,true,true,0/extra"
    );
}

#[test]
fn grouping_owner_keeps_expandos_across_collection() {
    use super::{bind_vm, build_doc_with_style, EcsDom, JsValue, SessionCore, Vm};
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let mut vm = Vm::new();
    let doc = build_doc_with_style(&mut dom, "@media screen{a{}}");
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    vm.eval("globalThis.owner=document.getElementsByTagName('style')[0];
             (function(g){g.mark=1;g.media.mark=2;g.cssRules.mark=3;g.cssRules[0].style.mark=4;})(owner.sheet.cssRules[0]);").unwrap();
    vm.inner.collect_garbage();
    assert!(matches!(
        vm.eval(
            "(function(g){return g.mark===1 && g.media.mark===2 &&
        g.cssRules.mark===3 && g.cssRules[0].style.mark===4;})(owner.sheet.cssRules[0])"
        )
        .unwrap(),
        JsValue::Boolean(true)
    ));
    vm.unbind();
}

#[test]
fn grouping_media_single_query_operations() {
    let out = run_with_css(
        "@media print, print{a{}}",
        "var m=document.styleSheets[0].cssRules[0], q=m.media;
         q.appendMedium('screen, print'); q.deleteMedium('screen, print');
         var before=q.length;
         q.deleteMedium('PRINT'); var empty=q.length;
         q.appendMedium('???'); q.appendMedium('not all');
         var bad=q.mediaText;
         m.media=null;
         [before,empty,bad,q.length].join(',');",
    );
    assert_eq!(out, "2,0,not all,0");
}

#[test]
fn grouping_window_prototypes_expose_webidl_operations() {
    let out = run_with_css(
        "@media screen{a{}}",
        "var g=document.styleSheets[0].cssRules[0], proto=CSSGroupingRule.prototype;
         [Object.getPrototypeOf(CSSMediaRule)===CSSConditionRule,
          Object.getPrototypeOf(CSSConditionRule)===CSSGroupingRule,
          Object.getPrototypeOf(CSSGroupingRule)===CSSRule,
          Object.prototype.toString.call(g),Object.prototype.toString.call(g.media),
          Object.getOwnPropertyDescriptor(proto,'insertRule').enumerable,
          Object.getOwnPropertyDescriptor(proto,'deleteRule').enumerable].join(',');",
    );
    assert_eq!(
        out,
        "true,true,true,[object CSSMediaRule],[object MediaList],true,true"
    );
}

#[test]
fn grouping_compares_serialized_queries() {
    let out = run_with_css(
        "@media (color){a{}}",
        "var q=document.styleSheets[0].cssRules[0].media;
         q.appendMedium('all and (color)');
         var n=q.length;
         q.deleteMedium('all and (color)');
         [n,q.length].join(',');",
    );
    assert_eq!(out, "1,0");
}

#[test]
fn grouping_priority_survives_css_text_reinsertion() {
    let out = run_with_css(
        "p{}",
        "var s=document.styleSheets[0];
         s.insertRule('@media all {p{color:green!important;color:red!important;color:blue}}',0);
         var original=s.cssRules[0].cssRules[0].style;
         var before=original.getPropertyValue('color')+'/'+original.getPropertyPriority('color');
         var t=s.cssRules[0].cssText;
         s.deleteRule(0); s.insertRule(t,0);
         var d=s.cssRules[0].cssRules[0].style;
         [before,d.length,d.item(0),d.getPropertyValue('color'),d.getPropertyPriority('color'),
          d.cssText.includes('!important')].join(',');",
    );
    assert_eq!(out, "#ff0000/important,1,color,#ff0000,important,true");
}

#[test]
fn grouping_put_forwards_observes_get_and_set() {
    let out = run_with_css(
        "@media screen{}",
        "var g=document.styleSheets[0].cssRules[0], q=g.media, seen, v={};
         Object.defineProperty(q,'mediaText',{set(x){seen=x}});
         g.media=v;
         var setter=Object.getOwnPropertyDescriptor(CSSMediaRule.prototype,'media').set;
         var other={};
         Object.defineProperty(g,'media',{get(){return other}});
         setter.call(g, 'print');
         Object.defineProperty(other,'mediaText',{writable:false});
         setter.call(g,'screen');
         [seen===v,g.conditionText,other.mediaText].join(',');",
    );
    assert_eq!(out, "true,screen,print");
}

#[test]
fn grouping_put_forwards_silently_rejects_read_only_global() {
    let out = run_with_css(
        "@media screen{}",
        "var g=document.styleSheets[0].cssRules[0];
         var setter=Object.getOwnPropertyDescriptor(CSSMediaRule.prototype,'media').set;
         Object.defineProperty(globalThis,'mediaText',{value:'original',writable:false});
         Object.defineProperty(g,'media',{get(){return globalThis}});
         setter.call(g,'print');
         [globalThis.mediaText,mediaText].join(',');",
    );
    assert_eq!(out, "original,original");
}

#[test]
fn grouping_operation_lengths() {
    let out = run_with_css(
        "@media screen{}",
        "var g=document.styleSheets[0].cssRules[0], q=g.media;
         [g.insertRule,g.deleteRule,q.item,q.appendMedium,q.deleteMedium,q.toString]
          .map(f=>Object.getOwnPropertyDescriptor(f,'length').value).join(',');",
    );
    assert_eq!(out, "1,1,1,1,1,0");
}

#[test]
fn group_declarations_preserve_literal_names_and_eof_on_reinsertion() {
    let out = run_with_css(
        r#"@media all{a{--a\+b:1!important;--x\;color:red;--end:"open"#,
        "const s = document.styleSheets[0], group = s.cssRules[0];
           const text = group.cssText, before = group.cssRules[0].style.cssText;
           s.insertRule(text, 1);
           const copy = s.cssRules[1].cssRules[0].style;
           [before, copy.cssText === before, copy.length,
            copy.getPropertyValue('--a+b'), copy.getPropertyPriority('--a+b'),
            copy.getPropertyValue('--x;color'), copy.getPropertyValue('color'),
            copy.getPropertyValue('--end')].join('|');",
    );
    assert_eq!(
        out,
        r#"--a\+b: 1 !important; --x\;color: red; --end: "open"|true|3|1|important|red||"open""#
    );
}

#[test]
fn put_forwards_preserves_identity_and_invokes_the_current_setter() {
    let mut failed = Vec::new();
    for (receiver, key, forward, value, check) in [
        ("div", "style", "cssText", "width:12px", "q.width==='12px'"),
        ("div", "classList", "value", "a b", "e.className==='a b'"),
        ("a", "relList", "value", "next", "e.rel==='next'"),
        ("area", "relList", "value", "next", "e.rel==='next'"),
        ("link", "relList", "value", "next", "e.rel==='next'"),
        (
            "link",
            "sizes",
            "value",
            "16x16",
            "e.getAttribute('sizes')==='16x16'",
        ),
        (
            "output",
            "htmlFor",
            "value",
            "a b",
            "e.getAttribute('for')==='a b'",
        ),
        // Rule declarations remain read-only until #11-css-rule-mutation.
        (
            "rule",
            "style",
            "cssText",
            "width:12px",
            "received==='width:12px'",
        ),
        (
            "media",
            "media",
            "mediaText",
            "print",
            "q.mediaText==='print'",
        ),
    ] {
        let object = match receiver {
            "rule" => "document.styleSheets[0].cssRules[0]".to_owned(),
            "media" => "document.styleSheets[0].cssRules[1]".to_owned(),
            tag => format!("document.createElement('{tag}')"),
        };
        let setup = if receiver == "rule" {
            "var received; Object.defineProperty(q,'cssText',{configurable:true,set(v){received=v;}});"
        } else {
            ""
        };
        let out = run_with_css(
            "div{} @media screen{}",
            &format!(
                r"
            'use strict';
            var e={object}, q=e.{key}, p=e, desc, result='ok';
            while(p && !(desc=Object.getOwnPropertyDescriptor(p,'{key}'))) p=Object.getPrototypeOf(p);
            try {{
                {setup}
                e.{key}='{value}';
                if (e.{key}!==q || !({check})) throw 'write:'+q.{forward};
                var seen, token={{}};
                Object.defineProperty(q,'{forward}',{{set(v){{seen=v;}}}});
                e.{key}=token;
                if (seen!==token) throw 'setter';
                var bad={{}}, reads=0;
                Object.defineProperty(bad,'{key}',{{get(){{reads++;return q;}}}});
                try {{ desc.set.call(bad,token); throw 'accepted'; }}
                catch(ex) {{ if (ex.name!=='TypeError' || reads!==0) throw 'receiver'; }}
            }} catch(ex) {{ result=String(ex); }}
            result;
        "
            ),
        );
        if out != "ok" {
            failed.push((receiver, key, out));
        }
    }
    assert!(failed.is_empty(), "{failed:?}");
}
