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
        for (var pair of [[s,SVGSVGElement],[s,SVGGraphicsElement],[s,SVGElement],[a,SVGAElement],[a,SVGGraphicsElement],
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
fn borrowed_details_accessors_require_html_details() {
    with_page(|vm| {
        let out = eval_str(
            vm,
            r"
        var box = document.createElement('div');
        box.innerHTML = '<details></details><svg><details></details></svg>';
        var html = box.firstChild;
        var svg = box.lastChild.firstChild;
        if (!(svg instanceof SVGElement)) throw Error('Expected an SVG receiver');
        var proto = Object.getPrototypeOf(html);
        var openDesc = Object.getOwnPropertyDescriptor(proto, 'open');
        var nameDesc = Object.getOwnPropertyDescriptor(proto, 'name');
        function borrow(desc, receiver, value) {
            try { desc.set.call(receiver, value); } catch (e) { return e.name; }
            return 'ok';
        }
        function read(desc, receiver) {
            try { return desc.get.call(receiver); } catch (e) { return e.name; }
        }
        [borrow(openDesc, html, true), read(openDesc, html),
         borrow(nameDesc, html, 'group'), read(nameDesc, html),
         borrow(openDesc, svg, true), read(openDesc, svg),
         borrow(nameDesc, svg, 'group'), read(nameDesc, svg),
         svg.hasAttribute('open'), svg.hasAttribute('name')].join('/');
        ",
        );
        assert_eq!(
            out,
            "ok/true/ok/group/TypeError/TypeError/TypeError/TypeError/false/false"
        );
    });
}

#[test]
fn svg_root_window_handlers_target_the_element() {
    with_page(|vm| {
        vm.eval(PAGE).unwrap();
        vm.eval(
            r"
            eq(Object.getPrototypeOf(SVGSVGElement), SVGGraphicsElement);
            eq(Object.getPrototypeOf(SVGSVGElement.prototype), SVGGraphicsElement.prototype);
            var html = document.createElement('svg');
            eq(html instanceof SVGSVGElement, false);
            eq('onhashchange' in html, false);
            eq('onhashchange' in a, false);
            for (var name of [
                'onafterprint','onbeforeprint','onbeforeunload','onhashchange','onlanguagechange',
                'onmessage','onmessageerror','onoffline','ononline','onpagehide','onpagereveal',
                'onpageshow','onpageswap','onpopstate','onrejectionhandled','onstorage',
                'onunhandledrejection','onunload'
            ]) {
                var d = Object.getOwnPropertyDescriptor(SVGSVGElement.prototype, name);
                if (name === 'onstorage' && !(name in window)) {
                    eq(d, undefined);
                    continue;
                }
                eq(typeof d.get, 'function');
                eq(typeof d.set, 'function');
            }
            var hits = 0;
            function F() { if (this === s) hits++; }
            s.onhashchange = F;
            eq(s.onhashchange, F);
            s.dispatchEvent(new Event('hashchange'));
            eq(hits, 1);
            eq(window.onhashchange, null);
            ",
        )
        .unwrap();
    });
}

#[test]
fn svg_members_keep_their_values_and_html_specific_members_are_absent() {
    with_page(|vm| {
        vm.eval(PAGE).unwrap();
        vm.eval(
            r"
        a.href.baseVal='https://example.org:8080/p?q#h';
        eq(a.href.animVal,'https://example.org:8080/p?q#h');
        eq(a.origin,'https://example.org:8080');
        eq(a.host,'example.org:8080');
        eq(a.hostname,'example.org');
        eq(a.port,'8080'); eq(a.protocol,'https:');
        eq(a.pathname,'/p'); eq(a.search,'?q'); eq(a.hash,'#h');
        eq(a.username,''); eq(a.password,'');
        for(var key of ['download','ping','hreflang','type']) {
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

#[test]
fn animated_strings_survive_collection_and_track_their_owner() {
    with_page(|vm| {
        vm.eval(PAGE).unwrap();
        vm.eval("globalThis.link=a.href; globalThis.cls=s.className; a.remove()")
            .unwrap();
        vm.inner.collect_garbage();
        assert_eq!(
            eval_str(
                vm,
                r"
          (function(){try{
            eq(cls,s.className); eq(link,a.href);
            eq(link instanceof SVGAnimatedString,true);
            eq(link===a.target,false); eq(link===sc.href,false);
            eq(link.baseVal,''); eq(cls.baseVal,'');
            eq(a.target.baseVal,'_self'); a.target.baseVal='';
            eq(a.target.animVal,''); eq(a.getAttribute('target'),'');
            a.removeAttribute('target'); eq(a.target.animVal,'_self');
            cls.baseVal='one'; eq(s.classList.contains('one'),true);
            s.classList.add('two'); eq(cls.animVal,'one two');
            sc.href.baseVal='next.js'; eq(sc.getAttribute('href'),'next.js');
            link.baseVal='\uD800'; eq(a.getAttribute('href'),'\uD800');
            a.removeAttribute('href'); eq(link.baseVal,'');
            a.setAttribute('href','relative'); eq(link.animVal,'relative'); eq(link,a.href);
            return 'ok';
          }catch(e){return String(e)}})()
        "
            ),
            "ok"
        );
    });
}

#[test]
fn animated_strings_are_readonly_and_brand_checked() {
    with_page(|vm| {
        vm.eval(PAGE).unwrap();
        assert_eq!(
            eval_str(
                vm,
                r"
          (function(){'use strict';try{
            function rejects(f){
              try { f() } catch(e){ eq(e instanceof TypeError,true); return }
              throw Error('expected TypeError: '+f);
            }
            rejects(function(){new SVGAnimatedString()});
            rejects(function(){SVGAnimatedString()});
            rejects(function(){s.className='x'});
            rejects(function(){a.target='x'});
            rejects(function(){a.href='x'});
            rejects(function(){a.href.animVal='x'});
            eq(s.hasAttribute('class'),false); eq(a.hasAttribute('target'),false);
            eq(a.hasAttribute('href'),false);
            rejects(function(){Object.getOwnPropertyDescriptor(SVGElement.prototype,'className').get.call(el)});
            rejects(function(){Object.create(SVGAnimatedString.prototype).baseVal='x'});
            return 'ok';
          }catch(e){return String(e)}})()
        "
            ),
            "ok"
        );
    });
}

#[test]
fn animated_href_selects_attribute_after_conversion_and_notifies_observers() {
    with_page(|vm| {
        vm.eval(PAGE).unwrap();
        assert_eq!(
            eval_str(
                vm,
                r"
          (function(){try{
            var link=a.href;
            a.setAttribute('xlink:href','old'); eq(link.animVal,'old');
            var observer=new MutationObserver(function(){});
            observer.observe(a,{attributes:true,attributeOldValue:true});
            link.baseVal='next';
            var changes=observer.takeRecords();
            eq(changes.length,1); eq(changes[0].attributeName,'xlink:href');
            eq(changes[0].oldValue,'old'); eq(a.getAttribute('xlink:href'),'next');
            eq(a.hasAttribute('href'),false);
            link.baseVal={toString:function(){a.setAttribute('href','');eq(link.baseVal,'');return 'new'}};
            eq(a.getAttribute('href'),'new'); eq(a.getAttribute('xlink:href'),'next');
            a.removeAttribute('href'); eq(link.animVal,'next'); eq(link,a.href);
            return 'ok';
          }catch(e){return String(e)}})()
        "
            ),
            "ok"
        );
    });
}

#[test]
fn html_getters_reject_svg_homonyms() {
    with_page(|vm| {
        let out = eval_str(
            vm,
            r"
        var box = document.createElement('div');
        var results = [];
        for (var pair of [['dialog', 'open'], ['template', 'content'],
                          ['datalist', 'options'], ['output', 'name'],
                          ['progress', 'value'], ['meter', 'value'],
                          ['area', 'alt'], ['base', 'target'], ['data', 'value'],
                          ['button', 'type'], ['fieldset', 'disabled'], ['option', 'label'],
                          ['input', 'disabled'], ['form', 'name'], ['optgroup', 'label'],
                          ['label', 'htmlFor'], ['legend', 'form'], ['select', 'type'],
                          ['textarea', 'disabled']]) {
            var tag = pair[0];
            var html = document.createElement(tag);
            var getter = Object.getOwnPropertyDescriptor(Object.getPrototypeOf(html), pair[1]).get;
            getter.call(html);
            box.innerHTML = '<svg><' + tag + '></' + tag + '></svg>';
            var foreign = box.firstChild.firstChild;
            if (!(foreign instanceof SVGElement)) throw Error(tag);
            try {
                getter.call(foreign);
                results.push(tag);
            } catch (e) {
                if (!(e instanceof TypeError)) throw e;
            }
        }
        results.join(',');
    ",
        );
        assert_eq!(out, "");
    });
}

#[test]
fn html_receivers_reject_svg_including_parser_breakout_names() {
    use super::super::test_helpers::{setup_page, with_bound_vm};
    use super::super::value::JsValue;
    use elidex_ecs::{Attributes, Namespace};

    // Construct these nodes directly: HTML parsing exits SVG at e.g. <table>.
    const CASES: &[(&str, &str)] = &[
        ("meta", "name"),
        ("link", "rel"),
        ("time", "dateTime"),
        ("map", "name"),
        ("iframe", "src"),
        ("title", "text"),
        ("li", "value"),
        ("ol", "start"),
        ("tr", "rowIndex"),
        ("table", "rows"),
        ("img", "alt"),
        ("canvas", "width"),
        ("q", "cite"),
        ("blockquote", "cite"),
        ("td", "cellIndex"),
        ("th", "cellIndex"),
        ("col", "span"),
        ("colgroup", "span"),
        ("thead", "rows"),
        ("tbody", "rows"),
        ("tfoot", "rows"),
    ];
    with_bound_vm(
        |vm, session, dom, doc| {
            let owner = dom.node_document_for_new_nodes(doc);
            let nodes: Vec<_> = CASES
                .iter()
                .map(|&(tag, _)| {
                    let node =
                        dom.create_element_ns(tag, Namespace::Svg, Attributes::default(), owner);
                    assert_eq!(dom.namespace_of(node).uri(), Namespace::Svg.uri());
                    node
                })
                .collect();
            #[allow(unsafe_code)]
            // SAFETY: with_bound_vm retains both inputs until unbind. Only VM
            // access is used after this point.
            unsafe {
                setup_page(vm, session, dom, doc);
            }
            for (i, node) in nodes.into_iter().enumerate() {
                let wrapper = vm.inner.create_element_wrapper(node);
                vm.set_global(&format!("foreign{i}"), JsValue::Object(wrapper));
            }
        },
        |vm| {
            for (i, (tag, member)) in CASES.iter().enumerate() {
                let result = eval_str(
                    vm,
                    &format!(
                        r"
                    (function() {{
                        var html = document.createElement('{tag}');
                        var get = Object.getOwnPropertyDescriptor(Object.getPrototypeOf(html), '{member}').get;
                        get.call(html);
                        try {{ get.call(foreign{i}); }} catch (e) {{ return e.name; }}
                        return 'accepted';
                    }})()
                "
                    ),
                );
                assert_eq!(result, "TypeError", "{tag}.{member}");
            }
        },
    );
}

#[test]
fn select_add_rejects_svg_before_converting_position() {
    with_page(|vm| {
        let result = eval_str(
            vm,
            r"
            var select = document.createElement('select');
            var box = document.createElement('div');
            var converted = false, rejected = 0;
            for (var tag of ['option', 'optgroup']) {
                box.innerHTML = '<svg><' + tag + '></' + tag + '></svg>';
                var foreign = box.firstChild.firstChild;
                if (!(foreign instanceof SVGElement)) throw Error(tag);
                try {
                    select.add(foreign, {valueOf: function() { converted = true; return 0; }});
                } catch (e) {
                    if (!(e instanceof TypeError)) throw e;
                    rejected++;
                }
            }
            [rejected, converted, select.childNodes.length].join('/');
        ",
        );
        assert_eq!(result, "2/false/0");
    });
}

#[test]
fn shared_members_check_the_installing_interface_before_conversion() {
    with_page(|vm| {
        vm.eval(PAGE).unwrap();
        vm.eval(
            r"
          function reject(f, node, key) {
            var converted = false;
            try {
              f.call(node, {toString(){ converted = true; return 'changed' }});
            } catch(e) {
              if (e instanceof TypeError && !converted) return;
              throw e;
            }
            throw Error('accepted '+key);
          }
          function check(left,right,keys) {
            for (var pair of [[left,right],[right,left]]) {
              for (var key of keys) {
                var d = Object.getOwnPropertyDescriptor(Object.getPrototypeOf(pair[0]), key);
                d.get.call(pair[0]);
                reject(d.get,pair[1],key);
                if(d.set) reject(d.set,pair[1],key);
              }
            }
          }
          var htmlA = document.createElement('a');
          check(htmlA, a, ['origin','rel','relList','download','ping','referrerPolicy','href']);
          check(htmlA, document.createElement('area'), ['origin','rel','href']);
          check(a, sc, ['href']);
          check(document.createElement('style'), st, ['media','type','sheet']);
          check(document.createElement('script'), sc, ['type','crossOrigin']);
          eq(a.tagName,'a'); eq(a.nodeName,'a'); eq(htmlA.tagName,'A');
        ",
        )
        .unwrap();
    });
}
