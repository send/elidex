use super::{
    bind_vm, build_doc_with_style, count_wrapper_kind, run_with_css, EcsDom, JsValue, SessionCore,
    Vm, WrapperKind,
};

#[test]
fn source_generations_ignore_attributes_moves_and_cssom_writeback() {
    let out = run_with_css("a{color:red}",
        "var owner=document.getElementsByTagName('style')[0], sheet=owner.sheet, r=sheet.cssRules[0], d=r.style;
         owner.setAttribute('data-x','1');
         var attr=r===sheet.cssRules[0];
         document.body.appendChild(owner);
         var moved=r===owner.sheet.cssRules[0];
         sheet.insertRule('b{}',1);
         owner.setAttribute('title','other');
         var own=r===sheet.cssRules[0] && d===r.style;
         owner.textContent='a{color:blue}';
         [attr,moved,own,r.parentStyleSheet===sheet,r!==sheet.cssRules[0],d.color,sheet.cssRules[0].style.color].join(',');");
    assert_eq!(out, "true,true,true,true,true,,#0000ff");
}

#[test]
fn detached_rule_keeps_its_declarations_and_loses_sheet() {
    let out = run_with_css("p{color:red!important} a{}",
        "var sheet=document.styleSheets[0], r=sheet.cssRules[0], d=r.style;
         sheet.deleteRule(0);
         sheet.insertRule('p{color:blue}');
         var after=sheet.ownerNode.textContent;
         d.setProperty('color','green');
         [r.parentStyleSheet===null,d.parentRule===r,r.style===d,r.selectorText,d.color,d.getPropertyPriority('color'),
          r!==sheet.cssRules[0],after===sheet.ownerNode.textContent,sheet.cssRules[0].style.color].join(',');");
    assert_eq!(out, "true,true,true,p,#ff0000,important,true,true,#0000ff");
}

#[test]
fn declaration_alone_keeps_detached_rule_through_collection() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = build_doc_with_style(&mut dom, "p{color:red}");
    // SAFETY: the VM exclusively borrows the DOM and session until unbind.
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    vm.eval(
        "globalThis.owner=document.getElementsByTagName('style')[0];
             owner.sheet.cssRules[0].style.extra=42;",
    )
    .unwrap();
    vm.inner.collect_garbage();
    assert!(matches!(
        vm.eval("owner.sheet.cssRules[0].style.extra===42").unwrap(),
        JsValue::Boolean(true)
    ));
    vm.eval(
        "globalThis.d=document.styleSheets[0].cssRules[0].style;
             document.styleSheets[0].deleteRule(0);",
    )
    .unwrap();
    vm.inner.collect_garbage();
    assert_eq!(count_wrapper_kind(&vm, WrapperKind::CssStyleRule), 1);
    assert_eq!(count_wrapper_kind(&vm, WrapperKind::RuleStyle), 1);
    assert!(matches!(
        vm.eval("d.parentRule.style===d && d.color==='#ff0000'")
            .unwrap(),
        JsValue::Boolean(true)
    ));
    vm.eval("globalThis.d=null;").unwrap();
    vm.inner.collect_garbage();
    assert_eq!(count_wrapper_kind(&vm, WrapperKind::CssStyleRule), 0);
    assert_eq!(count_wrapper_kind(&vm, WrapperKind::RuleStyle), 0);
    vm.unbind();
    assert!(session.detached_rules.roots().is_empty());
}

#[test]
fn child_list_alone_traces_detached_descendants() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = build_doc_with_style(&mut dom, "@media screen{p{color:red}}");
    let owner = dom.query_by_tag("style")[0];
    // SAFETY: the VM exclusively borrows the DOM and session until unbind.
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    vm.eval("document.styleSheets[0].cssRules.length").unwrap();
    // Group interfaces are not exposed yet. Exercise their storage and
    // wrapper edges directly, keeping only the child list on the VM stack.
    let (root, child) = {
        let session = vm.inner.host_data.as_deref_mut().unwrap().session();
        let sheet = &mut session.cssom_sheets.get_mut(&owner).unwrap().parsed;
        let tree = sheet.remove_rule_at(None, 0).unwrap();
        let child = tree.rules[0].rule_id;
        let root = tree.rule_ids().find(|&id| id != child).unwrap();
        session.detached_rules.insert(owner, root, tree);
        let ids = &mut session.cssom_next_rule_id;
        let added = session
            .detached_rules
            .edit(owner, root, |subtree| {
                subtree.insert_rule_at(Some(root), 0, "b{}", ids).unwrap();
                subtree.rules[0].rule_id
            })
            .unwrap();
        assert!(session.detached_rules.get(owner, added).is_some());
        assert!(session.cssom_sheets[&owner].parsed.rules.is_empty());
        (root, child)
    };
    let list = vm.inner.alloc_css_rule_list(owner, Some(root));
    {
        let mut guard = vm.inner.push_temp_root(JsValue::Object(list));
        let rule = guard.alloc_or_cached_css_style_rule(owner, child);
        let decl = guard.alloc_or_cached_rule_style(owner, child);
        guard.collect_garbage();
        assert_eq!(guard.alloc_css_rule_list(owner, Some(root)), list);
        assert_eq!(guard.alloc_or_cached_css_style_rule(owner, child), rule);
        assert_eq!(guard.alloc_or_cached_rule_style(owner, child), decl);
        let session = guard.host_data.as_deref_mut().unwrap().session();
        assert!(session.detached_rules.get(owner, child).is_some());
    }
    vm.inner.collect_garbage();
    for kind in [
        WrapperKind::ChildRuleList,
        WrapperKind::CssStyleRule,
        WrapperKind::RuleStyle,
    ] {
        assert_eq!(count_wrapper_kind(&vm, kind), 0);
    }
    vm.unbind();
    assert!(session.detached_rules.roots().is_empty());
}

#[test]
fn identical_character_data_is_a_new_generation() {
    let out = run_with_css(
        "p{color:red}",
        "const s=document.styleSheets[0], t=s.ownerNode.firstChild, r=s.cssRules[0];
        t.data=t.data; r!==s.cssRules[0];",
    );
    assert_eq!(out, "true");
}

#[test]
fn identical_text_replacement_is_a_new_generation() {
    let out = run_with_css(
        "p{color:red}",
        "const s=document.styleSheets[0], e=s.ownerNode, r=s.cssRules[0];
        r.style.extra=42; e.textContent=e.textContent;
        [r===e.sheet.cssRules[0],typeof e.sheet.cssRules[0].style.extra].join(',');",
    );
    assert_eq!(out, "false,undefined");
}

#[test]
fn replaced_rule_keeps_its_sheet() {
    let out = run_with_css(
        "p{color:red}",
        "const s=document.styleSheets[0], e=s.ownerNode, r=s.cssRules[0];
        e.textContent='b{}'; r.parentStyleSheet===s;",
    );
    assert_eq!(out, "true");
}

#[test]
fn detached_declaration_survives_rebind_and_gc() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = build_doc_with_style(&mut dom, "p{color:red}");
    // SAFETY: both bindings end before the DOM and session are used again.
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    vm.eval("globalThis.d=document.styleSheets[0].cssRules[0].style;document.styleSheets[0].deleteRule(0);").unwrap();
    vm.unbind();
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    // Exercise the object edge independently of the weak interner.
    let key = *vm
        .inner
        .host_data
        .as_deref()
        .unwrap()
        .wrapper_store
        .keys()
        .find(|key| key.kind == WrapperKind::RuleStyle)
        .unwrap();
    assert!(vm.inner.remove_wrapper_keyed(key).is_some());
    vm.inner.collect_garbage();
    assert!(matches!(
        vm.eval("d.color==='#ff0000'").unwrap(),
        JsValue::Boolean(true)
    ));
    vm.unbind();
}

#[test]
fn retained_declaration_cannot_read_a_different_document() {
    let mut vm = Vm::new();
    for (css,script) in [
        ("p{color:red}", "globalThis.firstSheet=document.styleSheets[0];globalThis.d=firstSheet.cssRules[0].style;true"),
        ("p{color:blue}", "globalThis.other=document.styleSheets[0].cssRules[0].style;document.styleSheets[0].deleteRule(0); firstSheet!==document.styleSheets[0] && d.color==='' && other.color==='#0000ff'")
    ] {
        let mut session=SessionCore::new();
        let mut dom=EcsDom::new();
        let doc=build_doc_with_style(&mut dom,css);
        // SAFETY: exclusive access until unbind.
        #[allow(unsafe_code)]
        unsafe { bind_vm(&mut vm,&mut session,&mut dom,doc); }
        let result=vm.eval(script);
        vm.unbind();
        assert!(matches!(result.unwrap(),JsValue::Boolean(true)));
    }
}

#[test]
fn untouched_link_rules_do_not_accumulate_between_collections() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let (doc, _) = super::build_doc_with_link(&mut dom, "p{}", "https://example.com/a.css");
    // SAFETY: exclusive access until unbind.
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    vm.eval("const l=document.styleSheets[0]; for(let i=0;i<100;i++){l.insertRule('p{}',0);l.deleteRule(0)}").unwrap();
    vm.unbind();
    assert_eq!(session.detached_rules.roots().len(), 0);
}

#[test]
fn parent_sheet_does_not_visit_rule_ids() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = build_doc_with_style(&mut dom, "p{color:red}");
    // SAFETY: exclusive access until unbind.
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    vm.eval("const s=document.styleSheets[0]; s.ownerNode.textContent='p{}'.repeat(50000); globalThis.t=s.cssRules[49999];").unwrap();
    let _ = elidex_css::Stylesheet::take_rule_id_visits();
    vm.eval("t.parentStyleSheet").unwrap();
    let visits = elidex_css::Stylesheet::take_rule_id_visits();
    assert_eq!(visits, 0);
    vm.eval("for(let i=0;i<50000;i++) t.parentStyleSheet")
        .unwrap();
    vm.unbind();
}

// CSSOM §6.4.2. Weak keys distinguish wrapper identity without rooting
// the object whose reachability is being tested.
pub(super) fn check_cssom_edge(setup: &str, check: &str, unbound: bool) {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = build_doc_with_style(&mut dom, "p{color:red}");
    // SAFETY: each binding owns the DOM and session exclusively until unbind.
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    vm.eval(&format!("globalThis.keys=new WeakMap(); (function(s){{const r=s.cssRules[0]; {setup} }})(document.styleSheets[0]);0;")).unwrap();
    if unbound {
        vm.unbind();
    }
    vm.inner.collect_garbage();
    if unbound {
        // SAFETY: the previous binding ended before GC.
        #[allow(unsafe_code)]
        unsafe {
            bind_vm(&mut vm, &mut session, &mut dom, doc);
        }
    }
    let ok = vm.eval(check).unwrap();
    vm.unbind();
    assert!(
        matches!(ok, JsValue::Boolean(true)),
        "{setup} -> {check}, unbound {unbound}"
    );
}

#[test]
fn unbound_detached_declaration_keeps_rule() {
    check_cssom_edge(
        "keys.set(r,42);globalThis.d=r.style;s.deleteRule(0);",
        "keys.get(d.parentRule)===42",
        true,
    );
}
#[test]
fn unbound_detached_rule_keeps_declaration() {
    check_cssom_edge(
        "keys.set(r.style,42);globalThis.kept=r;s.deleteRule(0);",
        "keys.get(kept.style)===42",
        true,
    );
}
#[test]
fn attached_rule_keeps_sheet() {
    for unbound in [false, true] {
        check_cssom_edge(
            "keys.set(s,42);globalThis.kept=r;",
            "keys.get(kept.parentStyleSheet)===42",
            unbound,
        );
    }
}
#[test]
fn attached_sheet_keeps_rule() {
    for unbound in [false, true] {
        check_cssom_edge(
            "keys.set(r,42);globalThis.kept=s;",
            "keys.get(kept.cssRules[0])===42",
            unbound,
        );
    }
}
#[test]
fn attached_declaration_keeps_sheet() {
    for unbound in [false, true] {
        check_cssom_edge(
            "keys.set(s,42);globalThis.d=r.style;",
            "keys.get(d.parentRule.parentStyleSheet)===42",
            unbound,
        );
    }
}
#[test]
fn unbound_ephemeron_keeps_deleted_rule() {
    check_cssom_edge(
        "keys.set(r,42);globalThis.k={};keys.set(k,r.style);s.deleteRule(0);",
        "keys.get(keys.get(k).parentRule)===42",
        true,
    );
}

#[test]
fn fresh_rule_lists_do_not_accumulate_on_a_live_sheet() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = build_doc_with_style(&mut dom, "p{}");
    // SAFETY: the VM borrows the session and DOM exclusively until unbind.
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    vm.eval("globalThis.kept=document.styleSheets[0];for(let i=0;i<100;i++) kept.cssRules;0;")
        .unwrap();
    vm.inner.collect_garbage();
    assert!(
        vm.inner
            .objects
            .iter()
            .flatten()
            .filter(|o| matches!(o.kind, crate::vm::value::ObjectKind::CSSRuleList { .. }))
            .count()
            <= 1
    );
    vm.unbind();
}

#[test]
fn bound_gc_releases_unbound_survivors() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = build_doc_with_style(&mut dom, "p{}");
    // SAFETY: each binding borrows both values exclusively until unbind.
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    vm.eval(
        "globalThis.s=document.styleSheets[0];globalThis.d=s.cssRules[0].style;s.deleteRule(0);",
    )
    .unwrap();
    vm.unbind();
    vm.inner.collect_garbage();
    assert_eq!(count_wrapper_kind(&vm, WrapperKind::CssStyleRule), 1);
    assert_eq!(session.detached_rules.roots().len(), 1);
    // SAFETY: the previous binding ended before GC.
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    vm.eval("globalThis.d=null;0;").unwrap();
    vm.inner.collect_garbage();
    assert_eq!(count_wrapper_kind(&vm, WrapperKind::CssStyleRule), 0);
    vm.unbind();
    assert!(session.detached_rules.roots().is_empty());
}
