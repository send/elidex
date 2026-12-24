//! SVG 2 §5.13 and MathML Core §2.2.3.
#![cfg(feature = "engine")]

use super::super::test_helpers::{eval_str, with_page};

const PAGE: &str = r#"
    globalThis.eq=function(x,y){ if(x!==y) throw Error(x+' != '+y) };
    el.innerHTML='<svg id="s"><a id="a"></a><style id="st">a{color:red}</style><script id="sc" type="text/plain"></script><title id="t">name</title></svg><math id="m"><a id="ma"></a><style id="ms"></style><script id="mc"></script></math>';
    globalThis.byId=function(id){return document.getElementById(id)};
    for (var key of ['s','a','st','sc','m']) globalThis[key]=byId(key);
"#;

#[test]
fn foreign_interfaces_and_mixins_survive_collection() {
    with_page(|vm| {
        vm.eval(PAGE).unwrap();
        vm.inner.collect_garbage();
        let result = eval_str(
            vm,
            r"
        (function(){ try {
        var base=Object.getPrototypeOf(HTMLElement.prototype);
        eq(Object.getPrototypeOf(SVGElement.prototype),base);
        eq(Object.getPrototypeOf(MathMLElement.prototype),base);
        for (var pair of [[s,SVGElement],[a,SVGAElement],[a,SVGGraphicsElement],
                          [st,SVGStyleElement],[sc,SVGScriptElement],[m,MathMLElement]]) {
            var C=pair[1], rejected=false;
            eq(pair[0] instanceof C,true);
            eq(pair[0] instanceof HTMLElement,false);
            try { new C() } catch(e) { rejected=e instanceof TypeError }
            eq(rejected,true);
        }
        for (var id of ['ma','ms','mc']) {
            var child=byId(id);
            eq(Object.getPrototypeOf(child),MathMLElement.prototype);
            eq(child.href,undefined);
            eq(child.sheet,undefined);
            eq(child.type,undefined);
        }
        eq(byId('t').text,undefined);
        for(var node of [s,m]){
            node.dataset.x='yes';
            eq(node.getAttribute('data-x'),'yes');
            node.nonce='n'; eq(node.nonce,'n');
            node.autofocus=true; eq(node.autofocus,true);
            node.tabIndex=1; eq(node.tabIndex,1);
            node.focus(); node.blur();
            node.style.display='block'; eq(node.style.display,'block');
            var fired=0;
            node.onclick=function(){ fired++ };
            node.dispatchEvent(new Event('click')); eq(fired,1);
        }
        var all=document.querySelectorAll('*');
        for(var i=0;i<all.length;i++) {
            for(var name of Object.getOwnPropertyNames(HTMLElement.prototype)) {
                void all[i][name];
            }
        }
        return 'ok';
        } catch(e) { return String(e) } })()
        ",
        );
        assert_eq!(result, "ok");
    });
}

#[test]
fn svg_members_keep_their_values_and_html_specific_members_are_absent() {
    with_page(|vm| {
        vm.eval(PAGE).unwrap();
        vm.eval(
            r"
        a.href='https://example.org:8080/p?q#h';
        eq(a.href,'https://example.org:8080/p?q#h');
        eq(a.origin,'https://example.org:8080');
        eq(a.host,'example.org:8080');
        eq(a.hostname,'example.org');
        eq(a.port,'8080'); eq(a.protocol,'https:');
        eq(a.pathname,'/p'); eq(a.search,'?q'); eq(a.hash,'#h');
        eq(a.username,''); eq(a.password,'');
        for(var key of ['target','download','ping','hreflang','type']) {
            a[key]='x'; eq(a.getAttribute(key),'x'); eq(a[key],'x');
        }
        for(var link of [a,document.createElement('a'),document.createElement('area'),
                         document.createElement('link'),document.createElement('form')]) {
            link.rel='external'; eq(link.getAttribute('rel'),'external');
            eq(link.rel,'external');
        }
        eq(a.relList.contains('external'),true);
        for(var resource of [a,sc]){
            resource.referrerPolicy='no-referrer'; eq(resource.referrerPolicy,'no-referrer');
        }
        st.media='screen'; eq(st.media,'screen');
        st.title='main'; eq(st.title,'main');
        st.type='text/css'; eq(st.type,'text/css');
        eq(st.sheet.cssRules.length,1);
        sc.type='text/plain'; eq(sc.type,'text/plain');
        sc.crossOrigin='anonymous'; eq(sc.crossOrigin,'anonymous');
        eq(sc.src,undefined); eq(a.text,undefined); eq(s.hidden,undefined);
        ",
        )
        .unwrap();
    });
}
