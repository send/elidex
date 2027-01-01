use super::links::run_with_link;
use super::{bind_vm, build_doc_with_style, run_with_css, EcsDom, JsValue, SessionCore, Vm};
use crate::vm::value::{NativeContext, VmError};

#[test]
fn identity_and_source_across_edits() {
    let script = r#"
        const sheet = document.styleSheets[0], r = sheet.cssRules[0], d = r.style;
        try { sheet.insertRule('a, :unknown {}'); } catch (_) {}
        r.selectorText = '[x="{"]';
        const first = r.cssText;
        r.selectorText = 'DIV>.x,É';
        sheet.insertRule('b{}', 0);
        sheet.deleteRule(0);
        r === sheet.cssRules[0] && d === r.style && r.parentStyleSheet === sheet &&
        first === '[x="{"] { color:red;bad:0 }' &&
        r.cssText === 'DIV > .x, É { color:red;bad:0 }' && d.color === '#ff0000' &&
        sheet.cssRules[1].selectorText === '.a\\9 ';
    "#;
    let css = "é{color:red;bad:0}.a\\\t{}";
    assert_eq!(run_with_css(css, script), "true");
    assert_eq!(run_with_link(css, "a.css", script), "true");
}

#[test]
fn no_op_keeps_owner_node_and_conversion_resolves_by_identity() {
    let result = run_with_css(
        "p{} q{}",
        r"
        const s=document.styleSheets[0], r=s.cssRules[1], node=s.ownerNode.firstChild;
        r.selectorText='a,:unknown';
        r.selectorText=' q ';
        const same=node===s.ownerNode.firstChild && r.selectorText==='q';
        let calls=0;
        r.selectorText={toString(){
            calls++;
            s.deleteRule(0);
            r.selectorText='inner';
            return 'outer';
        }};
        same && calls===1 && r===s.cssRules[0] && r.selectorText==='outer' &&
          s.ownerNode.textContent.includes('outer');
    ",
    );
    assert_eq!(result, "true");
}

#[test]
fn conversion_can_detach_leaf_or_parent() {
    for nested in [false, true] {
        let css = if nested { "@media all{p{}}" } else { "p{}" };
        assert_eq!(
            run_with_css(
                css,
                r"
            const s=document.styleSheets[0], rootRule=s.cssRules[0];
            const r=rootRule.cssRules ? rootRule.cssRules[0] : rootRule;
            r.selectorText={toString(){s.deleteRule(0);s.insertRule('b{}');return 'a';}};
            r.selectorText==='a' && r.parentStyleSheet===null && r.style.parentRule===r &&
              r.parentRule===(r===rootRule ? null : rootRule) && s.cssRules[0].selectorText==='b' &&
              !s.ownerNode.textContent.includes('a');
        "
            ),
            "true"
        );
    }
}

#[test]
fn old_generation_after_conversion() {
    for outcome in ["throw 42", "return 'a, :unknown'", "return 'b'"] {
        let js = format!(
            r"
            const s=document.styleSheets[0], r=s.cssRules[0];
            let caught=false;
            try {{
                r.selectorText={{toString(){{s.ownerNode.textContent='p{{}}'; {outcome};}}}};
            }} catch(e) {{caught=e===42;}}
            const next=s.cssRules[0];
            r.selectorText='c';
            caught==={} && next!==r && next.selectorText==='p' && s.ownerNode.textContent==='p{{}}';
        ",
            outcome.starts_with("throw")
        );
        assert_eq!(run_with_css("p{}", &js), "true", "{outcome}");
    }
}

#[test]
fn receiver_survives_collection_during_conversion() {
    fn collect(ctx: &mut NativeContext<'_>, _: JsValue, _: &[JsValue]) -> Result<JsValue, VmError> {
        ctx.vm.collect_garbage();
        Ok(JsValue::Undefined)
    }
    let mut vm = Vm::new();
    let gc = vm.inner.create_native_function("gc", collect);
    vm.set_global("gc", JsValue::Object(gc));
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = build_doc_with_style(&mut dom, "@media all{p{}}");
    // SAFETY: each binding holds exclusive access until unbind.
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    vm.eval(
        "const s=document.styleSheets[0];let r=s.cssRules[0].cssRules[0];
        r.selectorText={toString(){s.deleteRule(0);r=null;gc();return 'a';}};0;",
    )
    .unwrap();
    vm.unbind();
    let (&(owner, id), _) = session.detached_rules.roots().iter().next().unwrap();
    assert_eq!(
        session.detached_rules.get(owner, id).unwrap().rules()[0].selector_text,
        "a"
    );
    // SAFETY: the preceding binding ended and neither input is borrowed.
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    vm.inner.collect_garbage();
    vm.unbind();
    assert!(session.detached_rules.roots().is_empty());
}

#[test]
fn observer_and_brand() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = build_doc_with_style(&mut dom, "@media all{p{}}");
    // SAFETY: VM has exclusive access until unbind.
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    vm.eval(
        "let seen=false,brand=false;
        const s=document.styleSheets[0],g=s.cssRules[0],r=g.cssRules[0];
        new MutationObserver(()=>{seen=true;}).observe(s.ownerNode,{childList:true});
        const setter=Object.getOwnPropertyDescriptor(CSSStyleRule.prototype,'selectorText').set;
        try{setter.call(g,{toString(){seen=true;}});}catch(e){brand=e instanceof TypeError;}
        r.selectorText='*:host';",
    )
    .unwrap();
    let result=vm.eval("brand && !seen && r===g.cssRules[0] && g.cssText.includes('*:host') && s.ownerNode.textContent.includes('*:host')").unwrap();
    vm.unbind();
    assert!(matches!(result, JsValue::Boolean(true)));
}
