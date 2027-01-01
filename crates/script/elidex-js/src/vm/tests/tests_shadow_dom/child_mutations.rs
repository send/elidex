//! Mutations of a shadow root's own children (WHATWG DOM §4.2.3 *insert* and
//! *remove*), seen through everything that reacts to them.

#![cfg(feature = "engine")]

use elidex_ecs::EcsDom;
use elidex_script_session::SessionCore;

use super::super::super::test_helpers::bind_vm;
use super::super::super::value::JsValue;
use super::super::super::Vm;
use super::{build_doc, run};

/// A connected host and its shadow root, as `host` and `sr`.
const PRELUDE: &str = "globalThis.host = document.createElement('div'); \
     document.body.appendChild(host); \
     globalThis.sr = host.attachShadow({mode: 'open'}); ";

/// Run each of `steps` as its own script, so that the custom element
/// reactions of one have run before the next, then read `log`.
fn log_after(steps: &[&str]) -> String {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = build_doc(&mut dom);
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    vm.eval(PRELUDE).unwrap();
    for step in steps {
        vm.eval(step).unwrap();
    }
    let result = vm.eval("log.join()").unwrap();
    let JsValue::String(sid) = result else {
        panic!("expected string, got {result:?}")
    };
    let out = vm.inner.strings.get_utf8(sid);
    vm.unbind();
    out
}

const LOGGING_ELEMENT: &str = "globalThis.log = []; \
     customElements.define('x-log', class extends HTMLElement { \
         constructor() { super(); log.push('new'); } \
         connectedCallback() { log.push('in'); } \
         disconnectedCallback() { log.push('out'); } }); ";

#[test]
fn custom_element_under_shadow_root_is_connected_and_disconnected() {
    // DOM §4.2.3 *insert* step 7.7.1.2 and *remove* step 12.
    let out = log_after(&[
        LOGGING_ELEMENT,
        "globalThis.e = document.createElement('x-log');",
        "sr.appendChild(e);",
        "sr.removeChild(e);",
    ]);
    assert_eq!(out, "new,in,out");
}

#[test]
fn undefined_element_under_shadow_root_is_upgraded_on_insertion() {
    // DOM §4.2.3 *insert* step 7.7.1.3: created before the definition.
    let out = log_after(&[
        "globalThis.e = document.createElement('x-log');",
        LOGGING_ELEMENT,
        "sr.appendChild(e);",
    ]);
    assert_eq!(out, "new,in");
}

#[test]
fn custom_element_under_disconnected_shadow_root_gets_no_callback() {
    let out = log_after(&[
        LOGGING_ELEMENT,
        "host.remove(); globalThis.e = document.createElement('x-log');",
        "sr.appendChild(e);",
        "sr.removeChild(e);",
    ]);
    assert_eq!(out, "new");
}

#[test]
fn range_on_shadow_root_follows_its_children() {
    // DOM §4.2.3 *insert* step 5 and *remove* step 3.
    let out = run(&format!(
        "{PRELUDE} sr.append(document.createElement('a'), document.createElement('b')); \
         var r = document.createRange(); r.setStart(sr, 1); r.setEnd(sr, 2); \
         var seen = []; \
         sr.insertBefore(document.createElement('i'), sr.firstChild); \
         seen.push(r.startOffset + '-' + r.endOffset); \
         sr.removeChild(sr.firstChild); \
         seen.push(r.startOffset + '-' + r.endOffset); \
         sr.removeChild(sr.lastChild); \
         seen.push(r.startOffset + '-' + r.endOffset); \
         seen.join()"
    ));
    assert_eq!(out, "2-3,1-2,1-1");
}

#[test]
fn range_inside_removed_child_of_shadow_root_collapses_to_the_root() {
    let out = run(&format!(
        "{PRELUDE} var p = document.createElement('p'); p.textContent = 'abc'; \
         sr.append(document.createElement('a'), p); \
         var r = document.createRange(); r.setStart(p.firstChild, 1); r.setEnd(p.firstChild, 2); \
         sr.removeChild(p); \
         [r.startContainer === sr, r.startOffset, r.endContainer === sr, r.endOffset].join()"
    ));
    assert_eq!(out, "true,1,true,1");
}

#[test]
fn range_in_shadow_tree_stays_when_the_host_is_removed() {
    // DOM §5.6 live range pre-remove steps: they concern the inclusive
    // descendants of the removed node, and a shadow tree is not among them.
    let out = run(&format!(
        "{PRELUDE} var p = document.createElement('p'); p.textContent = 'abc'; \
         sr.append(p); \
         var r = document.createRange(); r.setStart(p.firstChild, 1); r.setEnd(sr, 1); \
         host.remove(); \
         [r.startContainer === p.firstChild, r.startOffset, \
          r.endContainer === sr, r.endOffset].join()"
    ));
    assert_eq!(out, "true,1,true,1");
}

#[test]
fn node_iterator_leaves_a_removed_child_of_shadow_root() {
    // DOM §6.1 NodeIterator pre-remove steps.
    let out = run(&format!(
        "{PRELUDE} var a = document.createElement('a'); var b = document.createElement('b'); \
         sr.append(a, b); \
         var it = document.createNodeIterator(sr); \
         it.nextNode(); it.nextNode(); it.nextNode(); \
         sr.removeChild(b); \
         [it.referenceNode === a, it.pointerBeforeReferenceNode].join()"
    ));
    assert_eq!(out, "true,false");
}

#[test]
fn handler_attribute_of_markup_placed_under_shadow_root_runs() {
    let out = run(&format!(
        "{PRELUDE} globalThis.hits = 0; \
         sr.innerHTML = '<p onclick=\"hits++\"></p>'; \
         sr.firstChild.dispatchEvent(new Event('click')); \
         String(hits)"
    ));
    assert_eq!(out, "1");
}

#[test]
fn control_placed_by_markup_under_shadow_root_has_its_value() {
    let out = run(&format!(
        "{PRELUDE} sr.innerHTML = '<input value=\"a\">'; \
         var i = sr.firstChild; var first = i.value; i.value = 'b'; \
         [first, i.value, i.getAttribute('value')].join()"
    ));
    assert_eq!(out, "a,b,a");
}

#[test]
fn declarative_reuse_removes_children_in_order_through_normal_mutations() {
    let out = run(r"
        document.body.setHTMLUnsafe('<div><template shadowrootmode=open><i></i><b></b></template></div>');
        var h=document.body.firstChild, s=h.shadowRoot, a=s.firstChild, b=s.lastChild;
        var r=document.createRange(); r.setStart(b,0); r.setEnd(s,2);
        var it=document.createNodeIterator(s); it.nextNode(); it.nextNode(); it.nextNode();
        var mo=new MutationObserver(()=>{}); mo.observe(s,{childList:true});
        var same=h.attachShadow({mode:'open'})===s;
        var records=mo.takeRecords();
        [same,s.firstChild===null,a.parentNode===null,b.parentNode===null,
         records.length,records[0].removedNodes[0]===a,records[0].nextSibling===b,
         records[1].removedNodes[0]===b,records[1].previousSibling===null,
         r.startContainer===s,r.startOffset,r.endOffset,it.referenceNode===s].join()
    ");
    assert_eq!(
        out,
        "true,true,true,true,2,true,true,true,true,true,0,0,true"
    );
}

#[test]
fn declarative_reuse_disconnects_custom_elements() {
    let out = log_after(&[
        LOGGING_ELEMENT,
        "host.setHTMLUnsafe('<div><template shadowrootmode=open></template></div>');",
        "host.firstChild.shadowRoot.appendChild(document.createElement('x-log'));",
        "host.firstChild.attachShadow({mode:'open'});",
    ]);
    assert_eq!(out, "new,in,out");
}

#[test]
fn declarative_reuse_preserves_settings_and_is_independent_on_a_clone() {
    let out = run(r"
        document.body.setHTMLUnsafe('<div><template shadowrootmode=open shadowrootclonable shadowrootserializable shadowrootdelegatesfocus shadowrootslotassignment=manual><i></i></template></div>');
        var h=document.body.firstChild, s=h.shadowRoot, c=h.cloneNode(true), t=c.shadowRoot;
        function refused(host,mode) {
            try {host.attachShadow({mode});} catch(e) {return e.name==='NotSupportedError';}
            return false;
        }
        [refused(h,'closed'),s.childNodes.length,c.attachShadow({mode:'open'})===t,
         t!==s,t.childNodes.length,s.childNodes.length,refused(c,'open'),
         h.attachShadow({mode:'open',customElementRegistry:null})===s,s.childNodes.length,
         s.clonable,s.serializable,s.delegatesFocus,s.slotAssignment,refused(h,'open'),refused(h.cloneNode(false),'open')].join()
    ");
    assert_eq!(
        out,
        "true,1,true,true,0,1,true,true,0,true,true,true,manual,true,true"
    );
}

#[test]
fn declarative_reuse_of_closed_root_does_not_expose_it() {
    let out = run(r"
        document.body.setHTMLUnsafe('<div><template shadowrootmode=closed><b></b></template></div>');
        var h=document.body.firstChild, before=h.shadowRoot;
        var root=h.attachShadow({mode:'closed'});
        [before===null,root.mode,root.firstChild===null,h.shadowRoot===null].join()
    ");
    assert_eq!(out, "true,closed,true,true");
}

#[test]
fn declarative_reuse_defers_disconnection_between_promises() {
    let out = log_after(&[
        r"globalThis.log=[];
        host.setHTMLUnsafe('<div><template shadowrootmode=open></template></div>');
        var h=host.firstChild, s=h.shadowRoot;
        var added=document.createElement('b');
        customElements.define('x-add',class extends HTMLElement {
            disconnectedCallback(){log.push('out');s.appendChild(added);}
        });
        s.appendChild(document.createElement('x-add'));",
        r"new MutationObserver(()=>log.push('observer')).observe(s,{childList:true});
        Promise.resolve().then(()=>log.push('before'));
        log.push(h.attachShadow({mode:'open'}).firstChild===null);
        Promise.resolve().then(()=>log.push(s.firstChild===added));",
    ]);
    assert_eq!(out, "true,before,out,observer,true");
}

#[test]
fn declarative_reuse_observer_can_precede_the_first_reaction() {
    let out = log_after(&[
        LOGGING_ELEMENT,
        r"host.setHTMLUnsafe('<div><template shadowrootmode=open><i></i></template></div>');
        var h=host.firstChild, s=h.shadowRoot;
        s.appendChild(document.createElement('x-log'));",
        r"new MutationObserver(()=>log.push('observer')).observe(s,{childList:true});
        h.attachShadow({mode:'open'});log.push('returned');",
    ]);
    assert_eq!(out, "new,in,returned,observer,out");
}

#[test]
fn declarative_reuse_during_a_backup_reaction_drains_the_new_batch() {
    let out = log_after(&[
        LOGGING_ELEMENT,
        r"host.setHTMLUnsafe('<div><template shadowrootmode=open></template></div><div><template shadowrootmode=open></template></div>');
        var a=host.firstChild,b=host.lastChild;
        customElements.define('x-other',class extends HTMLElement {
            static get observedAttributes(){return ['title'];}
            attributeChangedCallback(){log.push('attribute');}
            disconnectedCallback(){b.attachShadow({mode:'open'});log.push('nested');}
        });
        var other=document.createElement('x-other');
        a.shadowRoot.appendChild(other);
        b.shadowRoot.appendChild(document.createElement('x-log'));",
        r"other.setAttribute('title','one');log.push('set');
        a.attachShadow({mode:'open'});log.push('returned');
        Promise.resolve().then(()=>log.push('promise'));",
    ]);
    assert_eq!(out, "new,in,attribute,set,returned,nested,out,promise");
}

#[test]
fn shadow_root_is_not_a_child_argument() {
    for mode in ["open", "closed"] {
        for populated in [false, true] {
            let mut dom = EcsDom::new();
            let doc = build_doc(&mut dom);
            let mut vm = Vm::new();
            let mut session = SessionCore::new();
            #[allow(unsafe_code)]
            unsafe {
                bind_vm(&mut vm, &mut session, &mut dom, doc);
            }
            vm.eval(&PRELUDE.replace("open", mode)).unwrap();
            vm.eval(
                "globalThis.s=document.createElement('slot');
                sr.appendChild(s);
                globalThis.x=document.createElement('span');
                host.setAttribute('x','');
                globalThis.other=document.createElement('div').attachShadow({mode:'open'});",
            )
            .unwrap();
            if populated {
                vm.eval("host.appendChild(x);").unwrap();
            }
            vm.eval(
                "globalThis.fired=0;
                s.addEventListener('slotchange',()=>fired++);
                new MutationObserver(()=>fired++).observe(host,{childList:true});",
            )
            .unwrap();
            let result = vm.eval(
                "(() => {
                const n=document.createElement('i');
                for(const op of [()=>host.removeChild(sr),()=>host.insertBefore(n,sr),()=>host.replaceChild(n,sr)]){
                    try {op(); return 'accepted';} catch(e){if(e.name!=='NotFoundError')return e.name;}
                }
                if (x.parentNode===host) {
                    const attr=host.getAttributeNode('x');
                    for(const child of [sr,other,attr]){
                        for(const op of [()=>host.replaceChild(child,sr),()=>host.insertBefore(child,sr)]){
                            try {op(); return 'moved';} catch(e){}
                            if(sr.host!==host || !sr.isConnected)return 'detached';
                        }
                    }
                }
                return 'ok';
            })()",
            ).unwrap();
            let JsValue::String(id) = result else {
                panic!("{result:?}")
            };
            assert_eq!(vm.inner.strings.get_utf8(id), "ok");
            let expected = if populated {
                "x.parentNode===host && s.assignedNodes().length===1 && s.assignedNodes()[0]===x"
            } else {
                "x.parentNode===null && s.assignedNodes().length===0"
            };
            let observed = vm
                .eval(&format!(
                    "fired===0 && sr.host===host && sr.isConnected && {expected}"
                ))
                .unwrap();
            vm.unbind();
            assert!(matches!(observed, JsValue::Boolean(true)));
        }
    }
}

#[test]
fn parsed_cloned_and_imported_hosts_use_their_own_first_slot() {
    use elidex_html_parser::{parse_html, parse_strict, ParseDocumentOptions};
    let html = "<!DOCTYPE html><html><head></head><body><div id=source><template shadowrootmode=open shadowrootclonable><slot name=n></slot><slot name=n></slot></template><span slot=n></span></div></body></html>";
    for parsed in [
        parse_strict(ParseDocumentOptions::PAGE, html).unwrap(),
        parse_html(ParseDocumentOptions::PAGE, html),
    ] {
        let mut dom = parsed.dom;
        let doc = parsed.document;
        let mut vm = Vm::new();
        let mut session = SessionCore::new();
        #[allow(unsafe_code)]
        unsafe {
            bind_vm(&mut vm, &mut session, &mut dom, doc);
        }
        vm.eval(
            "const original = document.getElementById('source');
            const copy = original.cloneNode(true);
            const imported = document.importNode(original, true);
            copy.id = 'copy'; imported.id = 'imported';
            document.body.appendChild(copy); document.body.appendChild(imported);",
        )
        .unwrap();
        vm.unbind();
        let source = dom.find_by_id(doc, "source").unwrap();
        let root = dom.get_shadow_root(source).unwrap();
        let first = dom.children(root)[0];
        for renamed in [false, true] {
            if renamed {
                dom.set_attribute(first, "name", "other");
            }
            for id in ["source", "copy", "imported"] {
                let host = dom.find_by_id(doc, id).unwrap();
                let shadow = dom.get_shadow_root(host).unwrap();
                let slots = dom.children(shadow);
                assert_eq!(slots.len(), 2);
                assert_eq!(slots[0] == first, host == source);
                let member = dom.children(host)[0];
                let index = usize::from(renamed && host == source);
                let expected = slots[index];
                dom.retire_root_projection_fixture(shadow);
                assert_eq!(dom.current_assigned_slot(member, true), Some(expected));
                assert_eq!(dom.historical_assigned_slot(member), Some(expected));
                assert_eq!(dom.assigned_nodes(expected, false), [member]);
                assert!(dom.assigned_nodes(slots[1 - index], false).is_empty());
            }
        }
    }
}

#[test]
fn named_slot_reads_follow_reentrant_changes_across_checkpoints() {
    // DOM §§4.2.2.4, 4.3. A listener can change the first slot before
    // the next notification. A previously returned list stays a snapshot.
    for warm in ["", "a.assignedNodes(); b.assignedNodes();"] {
        let log = log_after(&[
            "globalThis.log = [];
             globalThis.a = document.createElement('slot');
             globalThis.b = document.createElement('slot');
             globalThis.x = document.createElement('i');
             sr.appendChild(a);
             sr.appendChild(b);
             host.appendChild(x);",
            warm,
            "a.addEventListener('slotchange', () => {
                 const before = a.assignedNodes();
                 log.push(before.length);
                 if (before.length === 0) {
                     a.removeAttribute('name');
                     log.push(before.length, a.assignedNodes()[0] === x,
                              b.assignedNodes().length, x.assignedSlot === a);
                 }
             });
             a.setAttribute('name', 'other');
             log.push(x.assignedSlot === b);",
            "log.push(a.assignedElements()[0] === x);",
        ]);
        assert_eq!(log, "true,0,0,true,0,true,1,true");
    }
}
