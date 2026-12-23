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
         [attr,moved,own,r.parentStyleSheet===null,r!==sheet.cssRules[0],d.color,sheet.cssRules[0].style.color].join(',');");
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
