use super::{assert_true, bound_vm};

fn check(source: &str) {
    let (mut vm, _session, _dom) = bound_vm();
    assert_true(&mut vm, source);
    vm.unbind();
}

#[test]
fn x1_xml_serializer_nbsp_raw() {
    let (mut vm, _session, _dom) = bound_vm();
    vm.eval(
        r"
        var div=document.createElement('div');
        div.setAttribute('title','x\u00a0y');
        div.textContent='p\u00a0q';
        var output=new XMLSerializer().serializeToString(div);
    ",
    )
    .unwrap();
    assert_true(
        &mut vm,
        "output.slice(0,output.indexOf('>')).indexOf('&nbsp;') === -1",
    );
    assert_true(
        &mut vm,
        "output.slice(output.indexOf('>')).indexOf('&nbsp;') === -1",
    );
    assert_true(
        &mut vm,
        r#"output === '<div title="x\u00a0y">p\u00a0q</div>'"#,
    );
    vm.unbind();
}

#[test]
fn x2_xml_serializer_attr_lt_escaped() {
    check(
        r#"
        var div=document.createElement('div');
        div.setAttribute('title','a<b');
        var frag=document.createDocumentFragment();
        frag.appendChild(div);
        new XMLSerializer().serializeToString(frag) === '<div title="a&lt;b"></div>';
    "#,
    );
}

#[test]
fn x3_xml_serializer_attr_gt_raw() {
    check(
        r#"
        var div=document.createElement('div');
        div.setAttribute('title','a>b');
        new XMLSerializer().serializeToString(div) === '<div title="a>b"></div>';
    "#,
    );
}

#[test]
fn x4_xml_serializer_raw_text_parent_text_escaped() {
    for name in ["script", "style"] {
        check(&format!(
            r"
            var parentNode=document.createElement('{name}');
            parentNode.textContent='</{name}><i>sample</i>';
            var frag=document.createDocumentFragment();
            frag.appendChild(parentNode);
            var output=new XMLSerializer().serializeToString('{name}' === 'style' ? frag : parentNode);
            var host=document.createElement('div');
            host.innerHTML=output;
            output === '<{name}>&lt;/{name}&gt;&lt;i&gt;sample&lt;/i&gt;</{name}>' &&
                host.querySelector('i') === null;
        "
        ));
    }
}

#[test]
fn x5_xml_serializer_noscript_attr_lt_escaped() {
    check(
        r#"
        var ns=document.createElement('noscript');
        var p=document.createElement('p');
        p.setAttribute('title','</noscript><i>sample</i>');
        ns.appendChild(p);
        var output=new XMLSerializer().serializeToString(ns);
        var host=document.createElement('div');
        host.innerHTML=output;
        output === '<noscript><p title="&lt;/noscript>&lt;i>sample&lt;/i>"></p></noscript>' &&
            host.querySelector('i') === null;
    "#,
    );
}

#[test]
fn xc2_html_fragment_attr_tab_raw() {
    check(
        r#"
        var div=document.createElement('div');
        div.setAttribute('title','a\tb');
        div.outerHTML === '<div title="a\tb"></div>';
    "#,
    );
}
