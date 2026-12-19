use super::run_with_css;

#[test]
fn child_positions_keep_source_across_insert_and_reparse() {
    let selector = r#"p:nth-child(2 of [data-x="a,b"], .g > :nth-last-child(odd of .a,.b))"#;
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
        String(original === '{selector}' && source.includes(original) &&
            sheet.cssRules[2].selectorText === original && sheet.cssRules.length === 3 &&
            error === 'SyntaxError');
    "
        ),
    );
    assert_eq!(out, "true");
}

#[test]
fn selector_is_and_selector_where_preserve_discarded_source_on_reparse() {
    for name in ["is", "where"] {
        let selector = format!(r#"p:{name}(.hit, :unknown(a,b), [title="x,y"], ::slotted(*))"#);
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
        String(original === '{selector}' && source.includes(original) &&
            sheet.cssRules[2].selectorText === original && sheet.cssRules.length === 3 &&
            error === 'SyntaxError');
    "
            ),
        );
        assert_eq!(out, "true");
    }
}
