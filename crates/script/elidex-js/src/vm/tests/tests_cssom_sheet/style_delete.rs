use super::run_with_css;

#[test]
fn cssom_delete_rule_attribute_and_expando() {
    let out = run_with_css(
        "div { background-color: red !important; }",
        "var s = document.getElementsByTagName('style')[0].sheet.cssRules[0].style; \
         s.extra = 17; var before = s.extra; var rejected = false; \
         try { delete s[0] } catch (e) { rejected = e instanceof TypeError; } \
         var ok = delete s.backgroundColor && delete s['background-color'] && delete s.extra && delete s[1]; \
         ok + '/' + rejected + '/' + s.backgroundColor + '/' + s.getPropertyPriority('background-color') + \
         '/' + before + '/' + typeof s.extra;",
    );
    assert_eq!(out, "true/true/#ff0000/important/17/undefined");
}
fn sources(js: &str) -> String {
    use super::{bind_vm, build_doc_with_style, EcsDom, JsValue, SessionCore, Vm};
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = build_doc_with_style(&mut dom, "div{color:red}");
    let body = dom.query_by_tag("body")[0];
    dom.world_mut()
        .insert_one(body, elidex_plugin::ComputedStyle::default())
        .unwrap();
    // SAFETY: the VM exclusively borrows the live DOM and session until unbind.
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    let script=format!("var r=document.getElementsByTagName('style')[0].sheet.cssRules[0].style; \
        var s=document.body.style; s.color='red'; var c=getComputedStyle(document.body); \
        if(Object.getPrototypeOf(r)!==Object.getPrototypeOf(s)||Object.getPrototypeOf(c)!==Object.getPrototypeOf(s))throw Error('prototype identity'); \
        [r,s,c].map(function(o){{ {js} }}).join(';');");
    let JsValue::String(sid) = vm.eval(&script).unwrap() else {
        panic!("expected string")
    };
    vm.unbind();
    vm.inner.strings.get_utf8(sid)
}

#[test]
fn cssom_gate_own_precedence() {
    let out=sources("var initial=o.color; \
        Object.defineProperty(o,'color',{value:17,configurable:true}); \
        var rejected=false;try{o.color='blue';}catch(e){rejected=e instanceof TypeError;} \
        var a=[o.color,rejected]; var v=1; \
        Object.defineProperty(o,'color',{value:18,writable:true,configurable:true}); \
        o.color=19;a.push(o.color);delete o.color;a.push(o.color===initial); \
        Object.defineProperty(o,'color',{get:function(){return v;},set:function(n){v=n;},configurable:true}); \
        o.color=42;a.push(o.color,v);delete o.color;a.push(o.color===initial);return a.join('/');");
    assert_eq!(out, ["17/true/19/true/42/42/true"; 3].join(";"));
}

#[test]
fn cssom_gate_index_assignment() {
    for key in ["0", "99"] {
        let out=sources(&format!("var before=JSON.stringify(Object.getOwnPropertyDescriptor(o,'{key}')),rejected=false; \
            try{{o[{key}]=17;}}catch(e){{rejected=e instanceof TypeError;}} \
            return rejected+'/'+(before===JSON.stringify(Object.getOwnPropertyDescriptor(o,'{key}')));"));
        assert_eq!(out, ["true/true"; 3].join(";"), "index {key}");
    }
}

#[test]
fn cssom_gate_index_definition() {
    let out=sources("var a=['0','99'].map(function(k){ \
        var before=JSON.stringify(Object.getOwnPropertyDescriptor(o,k)),rejected=false; \
        try{Object.defineProperty(o,k,{value:17,configurable:true});}catch(e){rejected=e instanceof TypeError;} \
        return rejected&&before===JSON.stringify(Object.getOwnPropertyDescriptor(o,k));}); \
        Object.defineProperty(o,'01',{value:21,configurable:true});a.push(o['01'],delete o['01']);return a.join('/');");
    assert_eq!(out, ["true/true/21/true"; 3].join(";"));
}

#[test]
fn object_assign_set_rejects_declaration_indices() {
    let out = sources(
        "return ['0','99'].map(function(k){ \
        var src={}, rejected=false; src[k]=17; \
        var before=JSON.stringify(Object.getOwnPropertyDescriptor(o,k)); \
        try{Object.assign(o,src);}catch(e){rejected=e instanceof TypeError;} \
        return rejected && before===JSON.stringify(Object.getOwnPropertyDescriptor(o,k)); \
        }).join('/');",
    );
    assert_eq!(out, ["true/true"; 3].join(";"));
}

#[test]
fn object_assign_set_declaration_integrity() {
    let out = sources(
        "return ['preventExtensions','seal','freeze'].map(function(method){ \
        var rejected=false; \
        try{Object[method](o);}catch(e){rejected=e instanceof TypeError;} \
        if(!Object.isExtensible(o))return false; \
        o.extra=17; return rejected && o.extra===17 && delete o.extra; \
        }).join('/');",
    );
    assert_eq!(out, ["true/true/true"; 3].join(";"));
}
