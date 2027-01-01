use elidex_ecs::LinkStylesheet;

use super::links::build_doc_with_link;
use super::{bind_vm, EcsDom, JsValue, SessionCore, Vm};

#[test]
fn stylesheet_rules_follow_the_associated_sheet() {
    let mut dom = EcsDom::new();
    let (doc, owner) = build_doc_with_link(
        &mut dom,
        "a{color:red} @media screen { p {color:blue} } b{display:block}",
        "https://example.com/a.css",
    );
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut evaluate = |dom: &mut EcsDom, session: &mut SessionCore, script: &str| {
        // SAFETY: unbind before returning either borrow to the caller.
        #[allow(unsafe_code)]
        unsafe {
            bind_vm(&mut vm, session, dom, doc);
        }
        let value = vm.eval(script);
        vm.unbind();
        match value.unwrap() {
            JsValue::String(s) => vm.inner.strings.get_utf8(s),
            other => panic!("{other:?}"),
        }
    };
    assert_eq!(
        evaluate(
            &mut dom,
            &mut session,
            r"
        var sheet = document.styleSheets[0], rules = sheet.cssRules;
        var a = rules[0], d = a.style, g = rules[1], list = g.cssRules, m = g.media;
        var removed = rules[2];
        sheet.deleteRule(2);
        [rules.length, list.length, m.length, a.selectorText].join(',');
    "
        ),
        "2,1,1,a"
    );
    let original = (*dom.world().get::<&LinkStylesheet>(owner).unwrap()).clone();
    let next = session.cssom_next_rule_id;
    dom.world_mut()
        .insert_one(
            owner,
            LinkStylesheet {
                origin_clean: false,
                ..original.clone()
            },
        )
        .unwrap();
    let result = evaluate(
        &mut dom,
        &mut session,
        r"
        var failed = [];
        function expect(name, action) {
            try {action(); failed.push('returned: ' + action);}
            catch(e) {if(e.name !== name) failed.push(e.name);}
        }
        for (const op of [
            ()=>sheet.cssRules, ()=>sheet.insertRule('a{}'), ()=>sheet.insertRule('{',999),
            ()=>sheet.deleteRule(0), ()=>sheet.deleteRule(999),
            ()=>rules.length, ()=>rules.item(0), ()=>rules[0], ()=>rules[99],
            ()=>Object.keys(rules), ()=>Object.getOwnPropertyDescriptor(rules, '0'),
            ()=>a.cssText, ()=>a.selectorText, ()=>a.selectorText='p', ()=>a.style,
            ()=>a.parentStyleSheet, ()=>a.parentRule, ()=>d.parentRule,
            ()=>d.length, ()=>d.item(0), ()=>d[0], ()=>d.color, ()=>d.cssText,
            ()=>d.getPropertyValue('color'), ()=>d.getPropertyPriority('color'),
            ()=>g.media, ()=>g.conditionText, ()=>g.matches, ()=>g.cssRules,
            ()=>g.insertRule('p{}'), ()=>g.deleteRule(0), ()=>list[0],
            ()=>m.length, ()=>m.mediaText, ()=>m.item(0), ()=>m[0],
            ()=>m.appendMedium('print'), ()=>m.deleteMedium('screen'),
            ()=>m.mediaText='all', ()=>g.media='print'
        ]) expect('SecurityError', op);
        expect('TypeError', ()=>sheet.insertRule());
        expect('TypeError', ()=>sheet.deleteRule());
        expect('RangeError', ()=>sheet.insertRule({toString(){throw new RangeError()}}));
        expect('RangeError', ()=>sheet.deleteRule({valueOf(){throw new RangeError()}}));
        sheet.ownerNode.setAttribute('href','/changed.css');
        expect('SecurityError', ()=>sheet.ownerNode.sheet.cssRules);
        [failed.join(';'), document.styleSheets[0]===sheet, removed.parentStyleSheet===null,
         removed.selectorText, removed.style.display].join(',');
    ",
    );
    assert_eq!(result, ",true,true,b,block");
    assert_eq!(next, session.cssom_next_rule_id);
    {
        let current = dom.world().get::<&LinkStylesheet>(owner).unwrap();
        assert_eq!(current.version, original.version);
        assert!(std::sync::Arc::ptr_eq(&current.source, &original.source));
    }
    dom.world_mut().insert_one(owner, original).unwrap();
    assert_eq!(
        evaluate(
            &mut dom,
            &mut session,
            r"
        a.selectorText='span';
        [sheet.cssRules===rules, rules[0]===a, a.selectorText, m.mediaText].join(',');
    "
        ),
        "true,true,span,screen"
    );
}
