//! PR4f C3: `Node.prototype.normalize()` — WHATWG DOM §4.4.

#![cfg(feature = "engine")]

use elidex_ecs::{Attributes, EcsDom};
use elidex_script_session::SessionCore;

use super::super::test_helpers::bind_vm;
use super::super::value::{JsValue, ObjectKind};
use super::super::Vm;

fn empty_doc(dom: &mut EcsDom) -> elidex_ecs::Entity {
    dom.create_document_root()
}

fn entity_of(vm: &Vm, handle: JsValue) -> elidex_ecs::Entity {
    let JsValue::Object(id) = handle else {
        panic!("expected HostObject wrapper")
    };
    let ObjectKind::HostObject { entity_bits } = vm.inner.get_object(id).kind else {
        panic!("expected HostObject")
    };
    elidex_ecs::Entity::from_bits(entity_bits).unwrap()
}

#[test]
fn normalize_merges_adjacent_text_siblings() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = empty_doc(&mut dom);

    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }

    let joined = vm
        .eval(
            "var p = document.createElement('p');\
             p.appendChild(document.createTextNode('ab'));\
             p.appendChild(document.createTextNode('cd'));\
             p.appendChild(document.createTextNode('ef'));\
             p.normalize();\
             p.childNodes.length + ':' + p.firstChild.data;",
        )
        .unwrap();
    let JsValue::String(sid) = joined else {
        panic!()
    };
    assert_eq!(vm.inner.strings.get_utf8(sid), "1:abcdef");
    vm.unbind();
}

#[test]
fn normalize_removes_empty_text_nodes() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = empty_doc(&mut dom);

    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }

    let count = vm
        .eval(
            "var p = document.createElement('p');\
             p.appendChild(document.createTextNode(''));\
             p.appendChild(document.createElement('span'));\
             p.appendChild(document.createTextNode(''));\
             p.normalize();\
             p.childNodes.length;",
        )
        .unwrap();
    assert!(matches!(count, JsValue::Number(n) if (n - 1.0).abs() < 1e-9));
    vm.unbind();
}

#[test]
fn normalize_recurses_into_descendants() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = empty_doc(&mut dom);

    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }

    let check = vm
        .eval(
            "var root = document.createElement('section');\
             var inner = document.createElement('div');\
             root.appendChild(inner);\
             inner.appendChild(document.createTextNode('hi '));\
             inner.appendChild(document.createTextNode('there'));\
             root.normalize();\
             inner.childNodes.length === 1 && inner.firstChild.data === 'hi there';",
        )
        .unwrap();
    assert!(matches!(check, JsValue::Boolean(true)));
    vm.unbind();
}

#[test]
fn normalize_on_text_receiver_is_noop() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = empty_doc(&mut dom);

    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }

    let ok = vm
        .eval(
            "var t = document.createTextNode('unchanged');\
             t.normalize();\
             t.data === 'unchanged';",
        )
        .unwrap();
    assert!(matches!(ok, JsValue::Boolean(true)));
    vm.unbind();
}

#[test]
fn normalize_on_document_normalises_all_subtrees() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    // Pre-populate with <html><body>hello world</body></html> split
    // across two adjacent Text siblings so normalize has work to do.
    let html = dom.create_element_ownerless_fixture("html", Attributes::default());
    let body = dom.create_element_ownerless_fixture("body", Attributes::default());
    let t1 = dom.create_text_ownerless_fixture("hello ");
    let t2 = dom.create_text_ownerless_fixture("world");
    assert!(dom.append_child(doc, html));
    assert!(dom.append_child(html, body));
    assert!(dom.append_child(body, t1));
    assert!(dom.append_child(body, t2));

    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }

    let check = vm
        .eval(
            "document.normalize();\
             document.body.childNodes.length === 1 && \
             document.body.firstChild.data === 'hello world';",
        )
        .unwrap();
    assert!(matches!(check, JsValue::Boolean(true)));
    vm.unbind();
}

#[test]
fn normalize_is_no_op_when_no_adjacent_text() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = empty_doc(&mut dom);

    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }

    // Each Text node is separated by an Element — no merging.
    let result = vm
        .eval(
            "var p = document.createElement('p');\
             p.appendChild(document.createTextNode('a'));\
             p.appendChild(document.createElement('br'));\
             p.appendChild(document.createTextNode('b'));\
             p.normalize();\
             p.childNodes.length + '|' + p.firstChild.data + '|' + p.lastChild.data;",
        )
        .unwrap();
    let JsValue::String(sid) = result else {
        panic!()
    };
    assert_eq!(vm.inner.strings.get_utf8(sid), "3|a|b");
    vm.unbind();
}

#[test]
fn normalize_interleaved_5_text_3_element_preserves_ordering() {
    // S3 lock-in: mixed Text / Element iteration safety.
    //
    // Layout (children of `p`, in order):
    //   T("A") T("B") <span/> T("") T("C") <i>X</i> T("") T("")
    // After normalize:
    //   - T("A")+T("B") merge → "AB"
    //   - T("") removed
    //   - T("C") alone → unchanged
    //   - <span/> and <i>X</i> untouched, <i>X</i> stays intact
    //   - trailing two empties removed
    // Expected child sequence:
    //   T("AB") <span/> T("C") <i>X</i>
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = empty_doc(&mut dom);

    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }

    // Use JS to build the fixture so we exercise the live-tree helpers.
    let handle = vm
        .eval(
            "var p = document.createElement('p');\
             p.appendChild(document.createTextNode('A'));\
             p.appendChild(document.createTextNode('B'));\
             p.appendChild(document.createElement('span'));\
             p.appendChild(document.createTextNode(''));\
             p.appendChild(document.createTextNode('C'));\
             var i = document.createElement('i');\
             i.appendChild(document.createTextNode('X'));\
             p.appendChild(i);\
             p.appendChild(document.createTextNode(''));\
             p.appendChild(document.createTextNode(''));\
             p.normalize();\
             p;",
        )
        .unwrap();
    let p = entity_of(&vm, handle);
    vm.unbind();

    let children: Vec<_> = dom.children(p);
    assert_eq!(children.len(), 4, "expected 4 children after normalise");
    // child 0: merged Text "AB"
    let child0_text = dom
        .world()
        .get::<&elidex_ecs::TextContent>(children[0])
        .unwrap()
        .0
        .clone();
    assert_eq!(child0_text, "AB");
    // child 1: <span>
    assert!(dom.is_element(children[1]));
    // child 2: Text "C"
    let child2_text = dom
        .world()
        .get::<&elidex_ecs::TextContent>(children[2])
        .unwrap()
        .0
        .clone();
    assert_eq!(child2_text, "C");
    // child 3: <i>X</i> intact (normalize doesn't remove it)
    assert!(dom.is_element(children[3]));
    assert_eq!(dom.children(children[3]).len(), 1);
}

#[test]
fn normalize_mutation_records_with_old_value_control() {
    // DOM §4.4 steps 5 and 10, §4.10 replace data step 4, §4.2.3 remove
    // step 16 require, in order, characterData on A (old "A"), removal
    // of B, characterData on A (old "AB"), removal of C. Both childList
    // records target the parent with null oldValue.
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = empty_doc(&mut dom);
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    let result = vm.eval(r"
        var p = document.createElement('p');
        var a = p.appendChild(document.createTextNode('A'));
        var b = p.appendChild(document.createTextNode('B'));
        var c = p.appendChild(document.createTextNode('C'));
        var observer = new MutationObserver(function(){});
        observer.observe(p, {subtree:true, childList:true, characterData:true, characterDataOldValue:true});
        p.normalize();
        var records = observer.takeRecords();
        a.data = 'changed';
        var control = observer.takeRecords();
        records.length === 4 &&
        records[0].type === 'characterData' && records[0].target === a && records[0].oldValue === 'A' &&
        records[1].type === 'childList' && records[1].target === p && records[1].removedNodes[0] === b &&
        records[2].type === 'characterData' && records[2].target === a && records[2].oldValue === 'AB' &&
        records[3].type === 'childList' && records[3].target === p && records[3].removedNodes[0] === c &&
        p.firstChild === a && p.childNodes.length === 1 &&
        control.length === 1 && control[0].type === 'characterData' &&
        control[0].target === a && control[0].oldValue === 'ABC'
    ").unwrap();
    vm.unbind();
    assert!(matches!(result, JsValue::Boolean(true)));
}

#[test]
fn normalize_retains_wrappers_partial_ranges_and_form_text() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = empty_doc(&mut dom);
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    let result = vm
        .eval(
            r"
        function exercise(parent) {
            var first = parent.appendChild(document.createTextNode('A'));
            var high = parent.appendChild(document.createTextNode('\uD83D'));
            var low = parent.appendChild(document.createTextNode('\uDE00'));
            parent.appendChild(document.createTextNode('B'));
            var r = document.createRange();
            r.setStart(low, 0);
            r.setEnd(low, 1);
            parent.normalize();
            return first === parent.firstChild && first.data === 'A😀B' &&
                high.parentNode === null && high.data === '\uD83D' &&
                low.parentNode === null && low.data === '\uDE00' &&
                r.startContainer === first && r.startOffset === 2 &&
                r.endContainer === first && r.endOffset === 3 && r.toString() === '\uDE00';
        }
        var area = document.createElement('textarea');
        var option = document.createElement('option');
        exercise(area) && area.value === 'A😀B' && area.defaultValue === area.value &&
        exercise(option) && option.label === 'A😀B' && option.text === option.label
    ",
        )
        .unwrap();
    vm.unbind();
    assert!(matches!(result, JsValue::Boolean(true)));
}

fn check_normalize_delivery(action: &str, checkpoint: &str) {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = empty_doc(&mut dom);
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    vm.eval(
        r"
        globalThis.p = document.createElement('p');
        globalThis.a = p.appendChild(document.createTextNode('A'));
        globalThis.e = p.appendChild(document.createTextNode(''));
        globalThis.b = p.appendChild(document.createTextNode('B'));
        globalThis.c = p.appendChild(document.createTextNode('C'));
        globalThis.options = {subtree:true, childList:true, characterDataOldValue:true};
        globalThis.calls = 0;
        globalThis.valid = function(q) {
            function row(i, target, old, removed, prev, next) {
                var r = q[i];
                return r.type === (removed ? 'childList' : 'characterData') &&
                    r.target === target && r.oldValue === old && r.attributeName === null &&
                    r.addedNodes.length === 0 && r.removedNodes.length === (removed ? 1 : 0) &&
                    (!removed || r.removedNodes[0] === removed) &&
                    r.previousSibling === prev && r.nextSibling === next;
            }
            return q.length === 5 && row(0,p,null,e,a,b) && row(1,a,'A',null,null,null) &&
                row(2,p,null,b,a,c) && row(3,a,'AB',null,null,null) && row(4,p,null,c,a,null);
        };
    ",
    )
    .unwrap();
    assert_eq!(vm.eval(action).unwrap(), JsValue::Boolean(true), "{action}");
    assert_eq!(
        vm.eval(checkpoint).unwrap(),
        JsValue::Boolean(true),
        "{checkpoint}"
    );
    vm.unbind();
}

#[test]
fn normalize_ordered_records_sync_and_callback() {
    for consume in [true, false] {
        check_normalize_delivery(
            &format!(
                r"
            globalThis.mo = new MutationObserver(function(q){{ calls += valid(q) ? 1 : 100; }});
            mo.observe(p, options);
            p.normalize();
            p.normalize();
            calls === 0 && p.firstChild === a && a.data === 'ABC' && p.childNodes.length === 1 &&
                (!{consume} || valid(mo.takeRecords()))
        "
            ),
            &format!(
                "calls === {} && mo.takeRecords().length === 0",
                usize::from(!consume)
            ),
        );
    }
}

#[test]
fn normalize_matching_masking_and_old_value_union() {
    check_normalize_delivery(
        r"
        function make(target, opts) {
            var observer = new MutationObserver(function(){ calls++; });
            observer.observe(target, opts);
            return observer;
        }
        var direct = make(a, {characterDataOldValue:true});
        var parent = make(p, {characterData:true});
        var children = make(p, {childList:true, subtree:true});
        var masked = make(p, {subtree:true, characterData:true});
        var both = make(a, {characterData:true});
        both.observe(p, options);
        p.normalize();
        var d = direct.takeRecords(), m = masked.takeRecords(), ch = children.takeRecords();
        d.length === 2 && d[0].oldValue === 'A' && d[1].oldValue === 'AB' &&
        m.length === 2 && m[0].oldValue === null && m[1].oldValue === null &&
        ch.length === 3 && ch[0].removedNodes[0] === e && ch[1].removedNodes[0] === b &&
        ch[2].removedNodes[0] === c && parent.takeRecords().length === 0 && valid(both.takeRecords())
    ",
        "calls === 0",
    );
}

#[test]
fn normalize_creation_order_despite_reverse_enqueue() {
    check_normalize_delivery(
        r"
        p.removeChild(e); p.removeChild(c);
        globalThis.trace = '';
        globalThis.x = new MutationObserver(function(q) {
            if (q.length === 1 && q[0].removedNodes[0] === b) trace += 'x';
        });
        var y = new MutationObserver(function(q) {
            if (q.length === 1 && q[0].target === a && x.takeRecords().length === 0) trace += 'y';
        });
        x.observe(p, {childList:true});
        y.observe(a, {characterData:true});
        p.normalize();
        trace === ''
    ",
        "trace === 'xy'",
    );
}
/// DOM §4.4 normalize must resume after each nested subtree without
/// consuming a native stack frame per level.
#[test]
fn normalize_deep_tree_resumes_at_intermediate_and_outer_siblings() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = empty_doc(&mut dom);
    let mut root = dom.create_element_ownerless_fixture("div", Attributes::default());
    let mut runs = Vec::new();
    for depth in 0..=10_000 {
        if depth > 0 {
            let parent = dom.create_element_ownerless_fixture("div", Attributes::default());
            assert!(dom.append_child(parent, root));
            root = parent;
        }
        if matches!(depth, 0 | 5000 | 10_000) {
            let a = dom.create_text_ownerless_fixture("A");
            let b = dom.create_text_ownerless_fixture("B");
            assert!(dom.append_child(root, a));
            assert!(dom.append_child(root, b));
            runs.push((root, a, b));
        }
    }

    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    for (name, (parent, _, _)) in ["bottom", "middle", "root"].into_iter().zip(&runs) {
        let wrapper = vm.inner.create_element_wrapper(*parent);
        vm.set_global(name, JsValue::Object(wrapper));
    }
    let result = vm
        .eval(
            r"
        var mo = new MutationObserver(function(){});
        var parents = [bottom, middle, root];
        var survivors = [], removed = [];
        for (var parent of parents) {
            removed.push(parent.lastChild);
            survivors.push(parent.lastChild.previousSibling);
            mo.observe(parent, {childList:true, subtree:true, characterDataOldValue:true});
        }
        root.normalize();
        var q = mo.takeRecords();
        q.length === 6 && parents.every(function(p,i) {
            var data = q[2*i], removal = q[2*i+1];
            return data.target === survivors[i] && data.oldValue === 'A' &&
                removal.target === p && removal.removedNodes[0] === removed[i] &&
                removal.previousSibling === survivors[i] && removal.nextSibling === null;
        })
    ",
        )
        .unwrap();
    assert_eq!(result, JsValue::Boolean(true));
    vm.unbind();

    for (parent, a, b) in runs {
        assert_eq!(dom.get_last_child(parent), Some(a));
        assert_eq!(dom.get_parent(b), None);
        assert_eq!(
            dom.world().get::<&elidex_ecs::TextContent>(a).unwrap().0,
            "AB"
        );
    }
}

#[test]
fn normalize_shadow_root_observer_receives_only_direct_normalization() {
    check_normalize_delivery(
        r"
        var host = document.createElement('div');
        var shadow = host.attachShadow({mode:'open'});
        var first = shadow.appendChild(document.createTextNode('A'));
        var last = shadow.appendChild(document.createTextNode('B'));
        var observer = new MutationObserver(function(){ calls++; });
        observer.observe(shadow, options);
        host.normalize();
        var initial = observer.takeRecords();
        shadow.normalize();
        var q = observer.takeRecords();
        initial.length === 0 && q.length === 2 &&
        q[0].type === 'characterData' && q[0].target === first && q[0].oldValue === 'A' &&
        q[1].type === 'childList' && q[1].target === shadow && q[1].removedNodes[0] === last
    ",
        "calls === 0",
    );
}
