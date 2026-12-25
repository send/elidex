use super::run_with_css;

#[test]
fn child_positions_keep_source_across_insert_and_reparse() {
    let selector = r#"p:nth-child(2 of [data-x="a,b"], .g > :nth-last-child(odd of .a,.b))"#;
    let expected = r#"p:nth-child(2 of [data-x="a,b"], .g > :nth-last-child(2n+1 of .a, .b))"#;
    let out = run_with_css(
        "p {color:blue}",
        &format!(
            r"
        const sheet = document.getElementsByTagName('style')[0].sheet;
        sheet.insertRule('{selector} {{color:red}}', 1);
        const rule = sheet.cssRules[1];
        const source = rule.cssText;
        const original = rule.selectorText;
        sheet.insertRule(source, 2);
        let error = '';
        try {{ sheet.insertRule('p:nth-child(2 of .a,) {{color:red}}', 0); }}
        catch (e) {{ error = e.name; }}
        String(sheet.ownerNode.textContent.includes('{selector}') && original === '{expected}' && source.includes(original) &&
            sheet.cssRules[2].selectorText === original && sheet.cssRules.length === 3 &&
            error === 'SyntaxError');
    "
        ),
    );
    assert_eq!(out, "true");
}

#[test]
fn selector_is_and_selector_where_keep_discarded_branches_only_in_owner_source() {
    for name in ["is", "where"] {
        let selector = format!(r#"p:{name}(.hit, :unknown(a,b), [title="x,y"], ::slotted(*))"#);
        let expected = format!(r#"p:{name}(.hit, [title="x,y"])"#);
        let out = run_with_css(
            "p {color:blue}",
            &format!(
                r"
        const sheet = document.getElementsByTagName('style')[0].sheet;
        sheet.insertRule('{selector} {{color:red}}', 1);
        const rule = sheet.cssRules[1];
        const source = rule.cssText;
        const original = rule.selectorText;
        sheet.insertRule(source, 2);
        let error = '';
        try {{ sheet.insertRule(':{name}(p), :unknown {{color:red}}', 0); }}
        catch (e) {{ error = e.name; }}
        String(sheet.ownerNode.textContent.includes('{selector}') && original === '{expected}' && source.includes(original) &&
            sheet.cssRules[2].selectorText === original && sheet.cssRules.length === 3 &&
            error === 'SyntaxError');
    "
            ),
        );
        assert_eq!(out, "true");
    }
}

#[test]
fn selector_serialization_group_and_leaf_use_the_same_prelude() {
    let out = run_with_css(
        "@media all{DIV>.x{color:red;bad:0}}",
        "const group = document.styleSheets[0].cssRules[0], leaf = group.cssRules[0];
         String(leaf.selectorText === 'DIV > .x' &&
             leaf.cssText === 'DIV > .x { color:red;bad:0 }' &&
             group.cssText.includes('DIV > .x {') && !group.cssText.includes('bad:0'));",
    );
    assert_eq!(out, "true");
}
