//! DOM §4.4 and Web IDL §§3.7.1–3.7.5.
use super::{in_realm, JsValue, Realm, REALMS};
use crate::vm::tests::tests_worker::eval_bool_on;

#[test]
fn node_interface_is_window_only() {
    for realm in REALMS {
        in_realm(realm, |vm| {
            if realm == Realm::Window {
                assert!(eval_bool_on(vm, "typeof Node === 'function'"));
                assert!(eval_bool_on(
                    vm,
                    r"(() => {
                    function data(o, k, v, w, c) {
                        const d = Object.getOwnPropertyDescriptor(o, k);
                        return d.value === v && !d.enumerable && d.writable === w && d.configurable === c;
                    }
                    return data(globalThis,'Node',Node,true,true) &&
                        data(Node,'length',0,false,true) && data(Node,'name','Node',false,true) &&
                        data(Node,'prototype',Node.prototype,false,false) &&
                        data(Node.prototype,'constructor',Node,true,true) &&
                        Object.getPrototypeOf(Node) === EventTarget &&
                        Object.getPrototypeOf(Node.prototype) === EventTarget.prototype &&
                        !(globalThis instanceof Node);
                })()"
                ));
            } else {
                vm.set_global(
                    "internalProto",
                    JsValue::Object(vm.inner.node_prototype.unwrap()),
                );
                assert!(eval_bool_on(
                    vm,
                    r"typeof Node === 'undefined' && !('Node' in globalThis) &&
                    !Object.getOwnPropertyDescriptor(globalThis,'Node') &&
                    !Object.getOwnPropertyDescriptor(internalProto,'constructor') &&
                    internalProto.constructor === EventTarget && !('ELEMENT_NODE' in internalProto)"
                ));
            }
        });
    }
}

#[test]
fn node_interface_constants_in_idl_order() {
    in_realm(Realm::Window, |vm| {
        assert!(eval_bool_on(
            vm,
            r"(() => {
            const keys = ('ELEMENT_NODE ATTRIBUTE_NODE TEXT_NODE CDATA_SECTION_NODE ' +
                'ENTITY_REFERENCE_NODE ENTITY_NODE PROCESSING_INSTRUCTION_NODE COMMENT_NODE ' +
                'DOCUMENT_NODE DOCUMENT_TYPE_NODE DOCUMENT_FRAGMENT_NODE NOTATION_NODE ' +
                'DOCUMENT_POSITION_DISCONNECTED DOCUMENT_POSITION_PRECEDING DOCUMENT_POSITION_FOLLOWING ' +
                'DOCUMENT_POSITION_CONTAINS DOCUMENT_POSITION_CONTAINED_BY ' +
                'DOCUMENT_POSITION_IMPLEMENTATION_SPECIFIC').split(' ');
            const p = Node.prototype;
            if (Object.getOwnPropertyNames(Node).join() !== 'length,name,prototype,' + keys.join() ||
                Object.getOwnPropertyNames(p).slice(-19).join() !== keys.join() + ',constructor') return false;
            class Derived extends Node {}
            try { new Derived(); return false; } catch (e) { if (!(e instanceof TypeError)) return false; }
            return keys.every((key,i) => {
                const value = i < 12 ? i + 1 : 1 << (i - 12);
                return [Node,p].every(o => {
                    const d = Object.getOwnPropertyDescriptor(o,key);
                    return d.value === value && d.enumerable && !d.writable && !d.configurable;
                }) && [Derived,Derived.prototype,document].every(o =>
                    o[key] === value && !Object.getOwnPropertyDescriptor(o,key));
            });
        })()"
        ));
    });
}

#[test]
fn node_interface_rejects_calls_but_permits_class_definition() {
    in_realm(Realm::Window, |vm| {
        assert!(eval_bool_on(
            vm,
            r"(() => {
            class A extends Node {}
            class B extends Node { constructor() { super(); } }
            const token = {};
            class C extends Node { constructor() { return token; } }
            const Bound = Node.bind(null);
            return Object.getPrototypeOf(A) === Node && Object.getPrototypeOf(A.prototype) === Node.prototype &&
                new C() === token && [() => Node(), () => Node.call(document), () => Node.apply(null, []),
                    () => new Node(), () => new Bound(), () => new A(), () => new B()].every(f => {
                    try { f(); return false; } catch (e) { return e instanceof TypeError; }
                });
        })()"
        ));
    });
}

#[test]
fn node_interface_survives_rebinding_and_global_deletion() {
    use crate::vm::{test_helpers::bind_vm, Vm};
    use elidex_ecs::{EcsDom, NodeKind};
    let mut session = elidex_script_session::SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let owner = dom.node_document_for_new_nodes(doc);
    let doctype = dom.create_document_type("html", "", "", owner);
    let cdata = dom.create_text_with_owner("data", owner);
    let pi = dom.create_document_fragment_ownerless_fixture();
    dom.world_mut()
        .insert_one(cdata, NodeKind::CdataSection)
        .unwrap();
    dom.world_mut()
        .insert_one(pi, NodeKind::ProcessingInstruction)
        .unwrap();
    let mut vm = Vm::new();
    // SAFETY: both bindings have exclusive access until unbind.
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    for (name, node) in [("cdata", cdata), ("pi", pi), ("doctype", doctype)] {
        let wrapper = vm.inner.create_element_wrapper(node);
        vm.set_global(name, JsValue::Object(wrapper));
    }
    assert!(eval_bool_on(
        &mut vm,
        r"(() => {
        globalThis.saved = [Node,Node.prototype,document,EventTarget];
        const div = document.createElement('div');
        const shadow = div.attachShadow({mode:'open'});
        div.setAttribute('id','x');
        const attr = div.getAttributeNode('id');
        const nodes = [attr,document,document.createTextNode(''),document.createComment(''),
            document.createDocumentFragment(),shadow,cdata,pi,doctype];
        return attr.ATTRIBUTE_NODE === 2 && !Object.getOwnPropertyDescriptor(attr,'ATTRIBUTE_NODE') &&
            div instanceof Node && nodes.every(n => {
            let owner = n;
            while (!Object.getOwnPropertyDescriptor(owner,'constructor')) owner = Object.getPrototypeOf(owner);
            return owner === Node.prototype && n instanceof Node && n.constructor === Node;
        });
    })()"
    ));
    vm.eval("EventTarget = null; delete globalThis.Node;")
        .unwrap();
    vm.unbind();
    vm.inner.collect_garbage();
    // SAFETY: the same live session and DOM are still exclusive.
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    assert!(eval_bool_on(
        &mut vm,
        r"typeof Node === 'undefined' && document === saved[2] &&
        document.constructor === saved[0] && saved[0].prototype === saved[1] &&
        Object.getPrototypeOf(saved[0]) === saved[3] && document instanceof saved[0]"
    ));
    vm.unbind();
}

#[test]
fn node_interface_is_local_to_its_window() {
    in_realm(Realm::Window, |first| {
        first
            .eval("Node.marker = 1; Node.prototype.marker = 2;")
            .unwrap();
        in_realm(Realm::Window, |second| {
            assert!(eval_bool_on(
                second,
                r"!(
                'marker' in Node || 'marker' in Node.prototype
            ) && Object.getPrototypeOf(Node) === EventTarget &&
                Node.ELEMENT_NODE === 1 && document.ELEMENT_NODE === 1"
            ));
        });
        assert!(eval_bool_on(
            first,
            "Node.marker === 1 && document.marker === 2"
        ));
    });
}
