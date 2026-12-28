#![cfg(feature = "engine")]
use super::super::test_helpers::{eval_str, setup_page, with_page};
use super::tests_range::setup;
use elidex_dom_api::node_methods::ClonedFrom;

#[test]
fn partial_upgrade_before_disconnect() {
    with_page(|vm| {
        vm.eval(
            r"
            globalThis.log=[];
            customElements.define('x-clone', class extends HTMLElement {
                constructor(){super();log.push('clone')}
            });
            customElements.define('x-m', class extends HTMLElement {
                constructor(){super();log.push('m')}
                disconnectedCallback(){log.push('disconnect')}
            });
            var p=document.createElement('p'), a=document.createElement('x-clone');
            var moved=document.createElement('x-m');
            document.body.appendChild(p);p.appendChild(a);a.appendChild(moved);
        ",
        )
        .unwrap();
        vm.eval(
            r"
            log.length=0;
            var r=document.createRange();r.setStart(a,0);r.setEnd(p,1);
            var f=r.extractContents();
        ",
        )
        .unwrap();
        assert_eq!(
            eval_str(vm, "log.join(',')+':'+(f.firstChild.firstChild===moved)"),
            "clone,disconnect:true"
        );
    });
}

#[test]
fn ordered_upgrades_exclude_template_contents() {
    with_page(|vm| {
        vm.eval(r"
            globalThis.log=[];
            customElements.define('x-part',class extends HTMLElement {
                constructor(){super();log.push(this.id)}
            });
            function part(id){var x=document.createElement('x-part');x.id=id;return x}
            var p=document.createElement('p'), h=part('host');
            var sr=h.attachShadow({mode:'open',clonable:true});
            sr.appendChild(part('shadow'));
            h.appendChild(part('child')); p.appendChild(h);
            var a=part('a');a.appendChild(part('inner')); p.appendChild(a);
            p.appendChild(part('b'));
            var t=document.createElement('template');t.content.appendChild(part('inert'));p.appendChild(t);
            var z=part('end');z.appendChild(document.createTextNode('xy'));p.appendChild(z);
        ").unwrap();
        vm.eval(
            r"
            log.length=0;
            var r=document.createRange();r.setStart(h,0);r.setEnd(z.firstChild,1);
            var f=r.cloneContents();
        ",
        )
        .unwrap();
        assert_eq!(
            eval_str(vm, "log.join(',')"),
            "host,shadow,child,a,inner,b,end"
        );
        assert_eq!(eval_str(vm,"f.firstChild.shadowRoot.firstChild.id+':'+f.childNodes[3].content.firstChild.id+':'+f.lastChild.textContent"),"shadow:inert:x");
    });
}

#[test]
fn dirty_form_controls_at_each_clone_scope() {
    let (mut vm, mut session, mut dom, doc) = setup();
    // SAFETY: the bound world is stationary and accessed only through the VM until unbind.
    #[allow(unsafe_code)]
    unsafe {
        setup_page(&mut vm, &mut session, &mut dom, doc);
    }
    let got = eval_str(
        &mut vm,
        r"
        function input(v){var i=document.createElement('input');i.value=v;return i}
        var p=document.createElement('div'), first=input('first'), b=document.createElement('b');
        p.appendChild(first);p.appendChild(b);b.appendChild(input('deep'));
        var end=document.createElement('span');end.appendChild(input('partial'));p.appendChild(end);
        var r=document.createRange();r.setStart(first,0);r.setEnd(end,1);
        var f=r.cloneContents();
        var ta=document.createElement('textarea');ta.appendChild(document.createTextNode('ab'));
        p.appendChild(ta);ta.value='v';
        r.setStart(ta.firstChild,1);r.setEnd(p,4);
        var g=r.cloneContents();
        [f.firstChild.value,f.childNodes[1].firstChild.value,f.lastChild.firstChild.value,
          g.firstChild.value,g.firstChild.textContent].join(',')
    ",
    );
    vm.unbind();
    assert_eq!(got, "first,deep,partial,v,b");
    assert!(dom.world().query::<&ClonedFrom>().iter().next().is_none());
}

#[test]
fn document_type_rejection_preserves_selection() {
    let (mut vm, mut session, mut dom, doc) = setup();
    let dt = dom.create_document_type(
        "html",
        "",
        "",
        elidex_ecs::NewNodeOwner::ownerless_fixture(),
    );
    assert!(dom.append_child(doc, dt));
    // SAFETY: the bound world is stationary and accessed only through the VM until unbind.
    #[allow(unsafe_code)]
    unsafe {
        super::tests_range::bind(&mut vm, &mut session, &mut dom, doc);
    }
    vm.eval(
        r"
        var dt=document.doctype, r=document.createRange(), sel=window.getSelection();
        r.selectNodeContents(document); sel.addRange(r);
    ",
    )
    .unwrap();
    vm.eval(
        r"
        globalThis.fired=0;
        document.addEventListener('selectionchange', function(){globalThis.fired++});
        var errors=[];
        try {r.cloneContents()} catch(e){errors.push(e.name)}
        try {r.extractContents()} catch(e){errors.push(e.name)}
    ",
    )
    .unwrap();
    let got = eval_str(
        &mut vm,
        r"
        [errors.join(','),dt!==null,document.doctype===dt,r.startOffset,r.endOffset,
         document.childNodes.length,sel.getRangeAt(0)===r,fired].join(':')
    ",
    );
    vm.unbind();
    assert_eq!(
        got,
        "HierarchyRequestError,HierarchyRequestError:true:true:0:1:1:true:0"
    );
}

#[test]
fn bound_document_and_unchanged_clone() {
    with_page(|vm| {
        let got = eval_str(
            vm,
            r"
            var p=document.createElement('p'),t=document.createTextNode('ab'),i=document.createElement('i');
            p.appendChild(t);p.appendChild(i);
            var r=document.createRange();r.setStart(t,1);r.setEnd(p,2);
            var other=r.cloneRange(), a=r.cloneContents();
            var before=r.startContainer===t && r.startOffset===1 && r.endContainer===p && r.endOffset===2 &&
                t.data==='ab' && i.parentNode===p && a.lastChild!==i;
            var b=r.extractContents();
            function owner(f){return f.ownerDocument===document && f.firstChild.ownerDocument===document && f.lastChild.ownerDocument===document}
            [before,owner(a),owner(b),b.lastChild===i,other.startOffset,other.endOffset].join(':')
        ",
        );
        assert_eq!(got, "true:true:true:true:1:1");
    });
}
