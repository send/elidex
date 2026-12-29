//! DOM §4.5 Document.importNode and Web IDL §3.2.25.
use super::{eval_str, with_page, JsValue};

#[test]
fn import_node_operation_and_argument_order() {
    with_page(|vm| {
        let got = eval_str(
            vm,
            r"
            const desc = Object.getOwnPropertyDescriptor(Object.getPrototypeOf(document), 'importNode');
            const op = desc.value, t = document.createTextNode('hello');
            const ok = op.call(document,t);
            const opts = {get selfOnly(){throw new RangeError();}};
            [desc.enumerable,desc.configurable,desc.writable,op.length,ok!==t,ok.data,
             T(()=>new op(t)),T(()=>op.call({},t)),T(()=>document.importNode()),
             T(()=>document.importNode(window,opts)),T(()=>document.importNode({},opts)),
             T(()=>document.importNode(document,opts)),T(()=>document.importNode(document)),
             T(()=>document.importNode(t,{customElementRegistry:null,get selfOnly(){throw new RangeError();}}))
            ].join('|')
        ",
        );
        assert_eq!(got, "true|true|true|1|true|hello|throws:TypeError|throws:TypeError|throws:TypeError|throws:TypeError|throws:TypeError|throws:RangeError|throws:NotSupportedError|throws:TypeError");
    });
}

#[test]
fn import_node_union_and_reentrant_conversion() {
    with_page(|vm| {
        let got = eval_str(
            vm,
            r"
            const a = document.createElement('a');
            a.appendChild(document.createComment('child'));
            const deep = o => document.importNode(a,o).firstChild !== null;
            let order = '';
            const opts = Object.create({
                get customElementRegistry(){order+='r';return customElements;},
                get selfOnly(){order+='s';a.setAttribute('title','after');return true;}
            });
            const b = document.importNode(a,opts);
            [order,b.title || b.getAttribute('title'),b.firstChild===null,
             document.importNode(a).firstChild===null,
             [undefined,false,true,{},null,new Boolean(false),{selfOnly:1},0,1,'','false'].map(deep).join(','),
             document.importNode(a,true).firstChild.data].join('|')
        ",
        );
        assert_eq!(
            got,
            "rs|after|true|true|false,false,true,true,true,true,false,false,true,false,true|child"
        );
    });
}

#[test]
fn import_node_template_content_and_document_ownership() {
    with_page(|vm| {
        let got = eval_str(
            vm,
            r"
            const t = document.createElement('template');
            t.innerHTML = '<b>first</b><template><i>nested</i></template>';
            const f = t.content, old = f.firstChild, inert = f.ownerDocument;
            const obs = new MutationObserver(()=>{});
            obs.observe(f,{childList:true,subtree:true});
            obs.observe(document,{childList:true,subtree:true});
            const x = document.importNode(f,true), y = document.importNode(f,true);
            const last = x.lastChild, nested = last.content;
            const d = document.cloneNode(false), other = d.importNode(t,true);
            const checks = [x!==y,x!==f,x.firstChild!==old,x.parentNode===null,
              x.ownerDocument===document,x.firstChild.ownerDocument===document,
              nested!==f.lastChild.content,nested.firstChild.ownerDocument===inert,
              other.ownerDocument===d,other.content.ownerDocument!==inert,
              other.content.firstChild.ownerDocument===other.content.ownerDocument,
              obs.takeRecords().length];
            document.body.appendChild(x);
            checks.concat([x.firstChild===null,document.body.lastChild===last,last.tagName,nested.firstChild.textContent,
              old.parentNode===f,old.ownerDocument===inert,old.textContent]).join('|')
        ",
        );
        assert_eq!(got,"true|true|true|true|true|true|true|true|true|true|true|0|true|true|TEMPLATE|nested|true|true|first");
    });
}

#[test]
fn import_node_attribute_snapshot_and_document_after_reattach() {
    with_page(|vm| {
        let got = eval_str(
            vm,
            r"
            const d = document.cloneNode(false);
            const a = document.createElement('div'), b = document.createElement('span');
            a.setAttribute('key','old');
            const src = a.getAttributeNode('key');
            const copy = d.importNode(src,{get selfOnly(){src.value='now';return false;}});
            const before = [src!==copy,copy.ownerElement===null,copy.ownerDocument===d,copy.value];
            const detached = document.importNode(copy);
            copy.value='changed'; b.setAttributeNode(copy);
            before.push(copy.ownerDocument===document,copy.ownerElement===b,b.getAttribute('key'));
            b.removeAttributeNode(copy); d.adoptNode(b);
            before.concat([copy.ownerDocument===document,copy.ownerElement===null,
                src.ownerElement===a,src.value,detached.ownerDocument===document,detached.value]).join('|')
        ",
        );
        assert_eq!(
            got,
            "true|true|true|now|true|true|changed|true|true|true|now|true|now"
        );
    });
}

#[test]
fn import_node_shadow_and_registry_selection() {
    with_page(|vm| {
        let got = eval_str(
            vm,
            r"
            const text = document.importNode(document.createTextNode('ok'));
            const host = document.createElement('div');
            const sr = host.attachShadow({mode:'open',clonable:true});
            sr.appendChild(text);
            host.appendChild(document.createTextNode('light'));
            const shallow = document.importNode(host);
            const d = document.cloneNode(false);
            let calls = 0;
            customElements.define('x-copy', class extends HTMLElement {
                constructor(){ super(); calls++; document.importNode(text); }
            });
            const src = document.createElement('x-copy'); calls=0;
            const foreign = d.importNode(src);
            const results = [text.data,shallow.firstChild===null,shallow.shadowRoot.firstChild.data,
              T(()=>document.importNode(sr)),foreign.ownerDocument===d,calls,
              T(()=>d.importNode(src,{customElementRegistry:customElements})),
              T(()=>d.importNode(src,{customElementRegistry:customElements,get selfOnly(){throw new RangeError();}}))];
            const copy = document.importNode(src,{customElementRegistry:customElements});
            results.concat([copy!==src,calls]).join('|')
        ",
        );
        assert_eq!(got,"ok|true|ok|throws:NotSupportedError|true|0|throws:NotSupportedError|throws:RangeError|true|1");
    });
}

#[test]
fn import_node_is_a_window_document_operation() {
    super::super::tests_worker::with_worker_vm(
        "",
        super::super::tests_worker::WORKER_URL,
        true,
        |vm| {
            assert_eq!(
                eval_str(vm, "typeof Document + ':' + typeof importNode"),
                "undefined:undefined"
            );
        },
    );
}

#[test]
fn import_node_uses_the_tree_after_conversion_and_keeps_temporary_wrappers() {
    with_page(|vm| {
        super::super::tests_eval_result_root_gc::install_arm_gc(vm);
        let got = eval_str(
            vm,
            r"
            let tree = document.createElement('p');
            tree.appendChild(document.createTextNode('moved'));
            let moved;
            const copy = document.cloneNode(false).importNode(tree, {
                get selfOnly() {
                    moved = tree.removeChild(tree.firstChild);
                    tree = null;
                    __armGc(); const junk = [];
                    return false;
                }
            });
            [copy.firstChild===null,copy.ownerDocument!==document,copy.ownerDocument.nodeType,
             moved.data,moved.parentNode===null].join('|')
        ",
        );
        assert_eq!(got, "true|true|9|moved|true");
    });
}

#[test]
fn import_node_template_upgrades_parent_before_child_before_insertion() {
    with_page(|vm| {
        let got = eval_str(
            vm,
            r#"
            const t=document.createElement("template");
            let order="";
            t.innerHTML='<x-a id="a"><x-a id="b"></x-a></x-a>';
            customElements.define("x-a",class extends HTMLElement {
                constructor(){super();order+=this.id;}
            });
            order="";
            document.importNode(t.content,true);
            order
        "#,
        );
        assert_eq!(got, "ab");
    });
}

#[test]
fn import_node_attr_inherits_node_accessors() {
    with_page(|vm| {
        let got = eval_str(
            vm,
            r#"
            const e=document.createElement("div");
            e.setAttribute("x","first");
            const a=e.getAttributeNode("x"), b=document.importNode(a);
            const p=Object.getPrototypeOf, node=p(p(document));
            const get=Object.getOwnPropertyDescriptor(node,"ownerDocument").get;
            function check(x) {
                return p(p(x))===node && !Object.prototype.hasOwnProperty.call(p(x),"ownerDocument")
                  && get.call(x)===document && x.nodeType===2 && x.nodeName==="x"
                  && x.parentNode===null && x.parentElement===null && !x.isConnected
                  && x.firstChild===null && x.lastChild===null && x.nextSibling===null
                  && x.previousSibling===null && x.childNodes.length===0 && x.baseURI===document.baseURI
                  && x.nodeValue==="first" && x.textContent==="first";
            }
            const ok=[check(a),check(b)];
            a.nodeValue="second";
            b.textContent=null;
            ok.concat([e.getAttribute("x"),b.nodeValue===""]).join("|")
        "#,
        );
        assert_eq!(got, "true|true|second|true");
    });
}

#[test]
fn import_node_owner_document_checks_receiver_before_unbound_fallback() {
    with_page(|vm| {
        vm.eval(r#"
            var e=document.createElement("div");
            e.setAttribute("x","1");
            var a=document.importNode(e.getAttributeNode("x"));
            var getOwner=Object.getOwnPropertyDescriptor(Object.getPrototypeOf(Object.getPrototypeOf(a)), "ownerDocument").get;
            var owners=()=>L(()=>Object.create(a).ownerDocument,()=>getOwner.call({}),()=>getOwner.call(window),()=>a.ownerDocument===document,()=>e.ownerDocument===document);
        "#).unwrap();
        assert_eq!(
            eval_str(vm, "owners()"),
            "throws:TypeError|throws:TypeError|throws:TypeError|true|true"
        );
        vm.unbind();
        assert_eq!(
            eval_str(
                vm,
                "L(()=>Object.create(a).ownerDocument,()=>a.ownerDocument,()=>e.ownerDocument)"
            ),
            "throws:TypeError|null|null"
        );
    });
}

#[test]
fn import_node_attribute_relations_and_cloning() {
    with_page(|vm| {
        let result = eval_str(
            vm,
            r"
            const e=document.createElement('div'), child=document.createElement('i');
            e.appendChild(child);
            e.setAttribute('x','a'); e.setAttribute('y','a');
            const a=e.getAttributeNode('x'), b=e.getAttributeNode('y');
            const c=a.cloneNode(true), d=document.cloneNode(false), f=d.importNode(a);
            const g=f.cloneNode();
            const check=[
                a.getRootNode({composed:true})===a, c.getRootNode()===c,
                a.isSameNode(a),a.isEqualNode(a),a.contains(a),
                !a.contains(null), !a.contains(e),!e.contains(a),
                !a.isSameNode(c),!a.isEqualNode(b),!a.isEqualNode(e),!e.isEqualNode(a),!e.isSameNode(a),
                c.ownerDocument===document,c.ownerElement===null,c.isEqualNode(a),
                g.ownerDocument===d,g.ownerElement===null,g.isEqualNode(a),g!==f
            ];
            c.value='changed';
            check.push(!a.isEqualNode(c),a.value==='a');
            [check.every(Boolean),a.compareDocumentPosition(a),
             a.compareDocumentPosition(b),b.compareDocumentPosition(a),
             e.compareDocumentPosition(a),a.compareDocumentPosition(e),
             child.compareDocumentPosition(a),a.compareDocumentPosition(child),
             (c.compareDocumentPosition(g)&33)===33,
             (c.compareDocumentPosition(g)^g.compareDocumentPosition(c))===6,
             T(()=>a.contains({})),T(()=>a.compareDocumentPosition(null)),
             T(()=>a.getRootNode({get composed(){throw new RangeError();}}))].join('|')
        ",
        );
        assert_eq!(
            result,
            "true|0|36|34|20|10|2|4|true|true|throws:TypeError|throws:TypeError|throws:RangeError"
        );
    });
}

#[test]
fn import_node_attribute_order_without_cloning() {
    with_page(|vm| {
        let result = eval_str(
            vm,
            r"
            const e=document.createElement('p'), t=document.createTextNode('t');
            e.appendChild(t);
            e.setAttribute('x','old');
            const a=e.getAttributeNode('x');
            const before=[t.compareDocumentPosition(a),a.compareDocumentPosition(t)];
            e.removeAttribute('x');
            e.setAttribute('x','new');
            const b=e.getAttributeNode('x');
            before.concat([a.value,b.value,a.ownerElement===null,!a.isSameNode(b),!a.isEqualNode(b),
                (a.compareDocumentPosition(e)&33)===33,
                (a.compareDocumentPosition(b)^b.compareDocumentPosition(a))===6]).join('|')
        ",
        );
        assert_eq!(result, "2|4|old|new|true|true|true|true|true");
    });
}

#[test]
fn import_node_required_nullable_and_dictionary_arguments() {
    with_page(|vm| {
        let result = eval_str(
            vm,
            r"
            const e=document.createElement('p'); e.id='x';
            const a=e.getAttributeNode('id');
            [a,e].every(n=>['contains','isSameNode','isEqualNode'].every(k=>
                T(()=>n[k]())==='throws:TypeError' && !n[k](undefined) && !n[k](null))
                && T(()=>n.getRootNode(1))==='throws:TypeError'
                && n.getRootNode(null)===n && n.getRootNode(undefined)===n).toString()
        ",
        );
        assert_eq!(result, "true");
    });
}

#[test]
fn import_node_attr_child_nodes_identity() {
    with_page(|vm| {
        let got = eval_str(
            vm,
            r"
            var e=document.createElement('div');
            e.setAttribute('x','1');
            var a=e.getAttributeNode('x');
            (()=>{
                const list=a.childNodes;
                e.removeAttribute('x');
                const detached=a.childNodes===list;
                e.setAttributeNode(a);
                return [detached,a.childNodes===list,list.length,
                    document.importNode(a).childNodes!==list,
                    a.cloneNode().childNodes!==list].join('|');
            })()
        ",
        );
        assert_eq!(got, "true|true|0|true|true");
        vm.eval("var copy=a.cloneNode(); copy.childNodes;").unwrap();
        let Some(JsValue::Object(attr)) = vm.get_global("a") else {
            panic!("missing Attr")
        };
        let Some(JsValue::Object(copy)) = vm.get_global("copy") else {
            panic!("missing clone")
        };
        let list = vm.inner.attr_states[&attr].child_nodes.unwrap();
        let discarded = vm.inner.attr_states[&copy].child_nodes.unwrap();
        vm.eval("copy=null;").unwrap();
        vm.inner.collect_garbage();
        assert!(!vm.inner.attr_states.contains_key(&copy));
        assert!(!vm.inner.live_collection_states.contains_key(&discarded));
        assert!(vm.inner.live_collection_states.contains_key(&list));
        assert_eq!(vm.eval("a.childNodes").unwrap(), JsValue::Object(list));
    });
}

#[test]
fn import_node_attr_rejects_child_mutations_after_conversion() {
    with_page(|vm| {
        let got = eval_str(
            vm,
            r"
            const e=document.createElement('div');
            e.setAttribute('x','1');
            const a=document.importNode(e.getAttributeNode('x'));
            L(()=>a.appendChild(e),()=>a.insertBefore(a,null),()=>a.replaceChild(e,a),
              ()=>a.removeChild(e),()=>a.appendChild({}),()=>a.insertBefore(e),
              ()=>a.replaceChild(e,{}),()=>a.removeChild(null))
        ",
        );
        assert_eq!(got, "throws:HierarchyRequestError|throws:HierarchyRequestError|throws:HierarchyRequestError|throws:NotFoundError|throws:TypeError|throws:TypeError|throws:TypeError|throws:TypeError");
    });
}
