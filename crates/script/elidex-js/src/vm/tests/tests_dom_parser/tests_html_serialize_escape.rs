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

#[test]
fn noscript_serialization_uses_each_parents_document() {
    check(
        r"
        var host=document.createElement('div');
        host.innerHTML='<noscript></noscript><template><noscript></noscript></template>';
        var page=host.firstChild;
        var inert=host.lastChild.content.firstChild;
        var parsed=new DOMParser().parseFromString('<body><noscript></noscript>', 'text/html').querySelector('noscript');
        page.textContent=inert.textContent=parsed.textContent='<b>&';
        var raw='<noscript><b>&</noscript>';
        var escaped='<noscript>&lt;b&gt;&amp;</noscript>';
        page.innerHTML==='<b>&' && page.outerHTML===raw &&
        inert.innerHTML==='&lt;b&gt;&amp;' && inert.outerHTML===escaped &&
        parsed.innerHTML==='&lt;b&gt;&amp;' && parsed.outerHTML===escaped &&
        host.innerHTML===raw+'<template>'+escaped+'</template>' &&
        host.getHTML()===host.innerHTML &&
        new XMLSerializer().serializeToString(page)===escaped;
    ",
    );
}

#[test]
fn noscript_fragment_context_selects_tokenizer() {
    for (sandboxed, target, expected_type) in [
        (false, "document.createElement('noscript')", 3),
        (false, "new DOMParser().parseFromString('<body><noscript></noscript>', 'text/html').querySelector('noscript')", 1),
        (true, "document.createElement('noscript')", 1),
    ] {
        let (mut vm, _session, _dom) = bound_vm();
        if sandboxed {
            // Exercise the DOM bindings directly with the frame settings.
            vm.host_data().unwrap().set_sandbox_flags(
                elidex_plugin::parse_sandboxing_directive("allow-same-origin"),
            );
        }
        vm.eval(&format!("globalThis.ns = {target};")).unwrap();
        for op in [
            "ns.innerHTML='<b>x</b>';",
            "ns.innerHTML=ns.innerHTML;",
            "ns.textContent=''; ns.insertAdjacentHTML('beforeend','<b>x</b>');",
            "ns.textContent=''; ns.appendChild(document.createElement('i')); ns.firstChild.outerHTML='<b>x</b>';",
        ] {
            assert_true(&mut vm, &format!(
                "{op} ns.firstChild.nodeType==={expected_type} && ns.innerHTML==='<b>x</b>' &&
                 ({expected_type}===3 ? ns.firstChild.data==='<b>x</b>' : ns.firstChild.tagName==='B')"
            ));
        }
        if sandboxed {
            assert_true(&mut vm, "ns.textContent='<b>&';
                ns.innerHTML==='&lt;b&gt;&amp;' &&
                ns.outerHTML==='<noscript>&lt;b&gt;&amp;</noscript>' &&
                ns.getHTML()===ns.innerHTML");
        }
        vm.unbind();
    }
}

#[test]
fn v2_parsed_noscript_text() {
    check(
        r"
        var doc=new DOMParser().parseFromString('<body><noscript></noscript></body>', 'text/html');
        var ns=doc.querySelector('noscript');
        ns.textContent='<p id=x></p>';
        ns.innerHTML==='&lt;p id=x&gt;&lt;/p&gt;' &&
        new XMLSerializer().serializeToString(doc).indexOf('<noscript>&lt;p id=x&gt;&lt;/p&gt;</noscript>')>=0;
    ",
    );
}

#[test]
fn v4_parsed_noscript_text_round_trip() {
    check(
        r"
        var doc=new DOMParser().parseFromString('<body><noscript></noscript></body>', 'text/html');
        var ns=doc.querySelector('noscript');
        ns.textContent='</noscript><i>sample</i>';
        var host=document.createElement('div');
        host.innerHTML=ns.outerHTML;
        ns.outerHTML==='<noscript>&lt;/noscript&gt;&lt;i&gt;sample&lt;/i&gt;</noscript>' &&
        host.querySelector('i')===null;
    ",
    );
}

#[test]
fn v5_parsed_noscript_attribute_round_trip() {
    check(
        r#"
        var doc=new DOMParser().parseFromString('<body><noscript><p></p></noscript></body>', 'text/html');
        var ns=doc.querySelector('noscript');
        ns.firstChild.setAttribute('title','</noscript><i>sample</i>');
        var host=document.createElement('div');
        host.innerHTML=ns.outerHTML;
        ns.outerHTML==='<noscript><p title="&lt;/noscript&gt;&lt;i&gt;sample&lt;/i&gt;"></p></noscript>' &&
        host.querySelector('i')===null;
    "#,
    );
}

#[test]
fn v6_html_nbsp() {
    check(
        r#"
        var p=document.createElement('p');
        p.textContent='a\u00a0b';
        p.setAttribute('title','a\u00a0b');
        p.innerHTML==='a&nbsp;b' && p.outerHTML==='<p title="a&nbsp;b">a&nbsp;b</p>';
    "#,
    );
}

#[test]
fn v7_html_plaintext() {
    check("var p=document.createElement('plaintext'); p.textContent='<b>'; p.innerHTML==='<b>';");
}

#[test]
fn html_void_get_html() {
    check(
        r"
        var br=document.createElement('br');
        br.appendChild(document.createTextNode('x'));
        br.getHTML()==='' && br.innerHTML==='' && br.outerHTML==='<br>' && br.firstChild.data==='x';
    ",
    );
}

const PAGE: &str = "document.createElement('div')";
const PARSED: &str="new DOMParser().parseFromString('<body><div id=h></div></body>', 'text/html').querySelector('#h')";

fn inner_round_trip(host: &str) {
    check(&format!(
        r"
        var d={host};
        d.innerHTML='<noscript><p></p></noscript>';
        var first=d.innerHTML;
        d.innerHTML=first;
        first==='<noscript><p></p></noscript>' &&
        d.innerHTML==='<noscript><p></p></noscript>';
    "
    ));
}

fn outer_round_trip(host: &str) {
    check(&format!(
        r"
        var d={host};
        d.innerHTML='<section><noscript><p></p></noscript></section>';
        var first=d.innerHTML;
        d.firstChild.outerHTML=d.firstChild.outerHTML;
        first==='<section><noscript><p></p></noscript></section>' &&
        d.innerHTML==='<section><noscript><p></p></noscript></section>';
    "
    ));
}

#[test]
fn v10_inner_html_round_trip_scripting_enabled() {
    inner_round_trip(PAGE);
}

#[test]
fn v11_inner_html_round_trip_scripting_disabled() {
    inner_round_trip(PARSED);
}

#[test]
fn v12_outer_html_round_trip_scripting_enabled() {
    outer_round_trip(PAGE);
}

#[test]
fn v13_outer_html_round_trip_scripting_disabled() {
    outer_round_trip(PARSED);
}
