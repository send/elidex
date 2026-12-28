use super::run;

#[test]
fn reflected_removals_preserve_the_held_attribute() {
    let cases = [
        ("details", "open", "e.open=false"),
        ("dialog", "open", "e.open=false"),
        ("dialog", "open", "e.close()"),
        ("img", "ismap", "e.isMap=false"),
        ("link", "disabled", "e.disabled=false"),
        ("ol", "reversed", "e.reversed=false"),
        ("script", "async", "e.async=false"),
        ("script", "defer", "e.defer=false"),
        ("script", "nomodule", "e.noModule=false"),
        ("div", "data-a-b", "delete e.dataset.aB"),
        ("details", "open", "e.name='g'; dst.name='g'; dst.open=true"),
    ];
    let mut failures = Vec::new();
    for (tag, name, remove) in cases {
        let out = run(&format!(
            r"
            var e=document.body.appendChild(document.createElement('{tag}'));
            var dst=document.body.appendChild(document.createElement('{tag}'));
            e.setAttribute('{name}','old');
            var a=e.getAttributeNode('{name}');
            {remove};
            var ok=!e.hasAttribute('{name}') && a.ownerElement===null && a.value==='old';
            e.setAttribute('{name}','new');
            dst.removeAttribute('{name}');
            String(ok && dst.setAttributeNode(a)===null && a.value==='old' &&
                dst.getAttributeNode('{name}')===a && e.getAttributeNode('{name}')!==a)
        "
        ));
        if out != "true" {
            failures.push((tag, remove));
        }
    }
    assert!(failures.is_empty(), "{failures:?}");
}

#[test]
fn append_and_invalid_arguments() {
    for method in [
        "e.setAttributeNode",
        "e.setAttributeNodeNS",
        "e.attributes.setNamedItem",
        "e.attributes.setNamedItemNS",
    ] {
        assert_eq!(
            run(&format!(
                r"
            var e=document.createElement('div'), n=0;
            try {{ {method}(); }} catch(ex) {{ if(ex.name==='TypeError') n++; }}
            try {{ {method}(e); }} catch(ex) {{ if(ex.name==='TypeError') n++; }}
            e.setAttribute('x','v');
            var a=e.attributes.removeNamedItem('x');
            String(n===2 && {method}(a)===null && e.getAttributeNode('x')===a)
        "
            )),
            "true",
            "{method}"
        );
    }
}
