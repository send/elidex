//! DOM §4.7 and Web IDL §3.7.1.
use super::{in_realm, JsValue, Realm, Vm, REALMS};
use crate::vm::tests::tests_worker::eval_bool_on;

#[test]
fn fragment_interface_exposure() {
    for realm in REALMS {
        in_realm(realm, |vm| {
            if realm != Realm::Window {
                vm.set_global(
                    "internalFragment",
                    JsValue::Object(vm.inner.document_fragment_prototype.unwrap()),
                );
                assert!(eval_bool_on(
                    vm,
                    "!('DocumentFragment' in globalThis) &&
                    !Object.getOwnPropertyDescriptor(internalFragment,'constructor') &&
                    internalFragment.constructor === EventTarget"
                ));
                return;
            }
            assert!(eval_bool_on(vm, "typeof DocumentFragment === 'function'"));
            assert!(eval_bool_on(
                vm,
                r"(() => {
                    const C = DocumentFragment, p = C.prototype;
                    const shadow = document.createElement('div').attachShadow({mode:'open'});
                    const global = Object.getOwnPropertyDescriptor(globalThis, 'DocumentFragment');
                    const ctor = Object.getOwnPropertyDescriptor(p, 'constructor');
                    return global.value === C && global.writable && !global.enumerable && global.configurable &&
                        ctor.value === C && ctor.writable && !ctor.enumerable && ctor.configurable &&
                        C.length === 0 && Object.getPrototypeOf(C) === Node &&
                        Object.getPrototypeOf(p) === Node.prototype && p.constructor === C &&
                        document.createDocumentFragment() instanceof C && shadow instanceof C &&
                        Object.getPrototypeOf(Object.getPrototypeOf(shadow)) === p;
                })()"
            ));
        });
    }
}

#[test]
fn fragment_constructor_uses_the_bound_document() {
    in_realm(Realm::Window, |vm| {
        assert!(eval_bool_on(
            vm,
            r"(() => {
                const doc = document, C = DocumentFragment, B = C.bind(null);
                class A extends C {}
                class D extends A {}
                const poison = { get value() { throw 1; }, toString(){ throw 2; } };
                const seen = [];
                globalThis.DocumentFragment = null;
                for (const K of [C,B,A,D]) {
                    const f = new K(poison);
                    if (Object.getPrototypeOf(f) !== (K === B ? C.prototype : K.prototype) ||
                        !(f instanceof C) || seen.includes(f) ||
                        f.nodeType !== 11 || f.ownerDocument !== doc || f.parentNode !== null ||
                        f.firstChild !== null || f.isConnected || f.getRootNode() !== f) return false;
                    seen.push(f);
                }
                return true;
            })()"
        ));
    });
}

#[test]
fn fragment_construction_across_bindings() {
    use crate::vm::{construct_admission::ConstructEntry, test_helpers::bind_vm, value::CallMode};
    let mut session = elidex_script_session::SessionCore::new();
    let mut dom = elidex_ecs::EcsDom::new();
    let doc = dom.create_document_root();
    let mut vm = Vm::new();
    // SAFETY: the session and DOM remain exclusive and stationary until unbind.
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    let JsValue::Object(ctor) = vm
        .eval(
            "var C = DocumentFragment, B = C.bind(null);
        class A extends C {} class D extends A {} C",
        )
        .unwrap()
    else {
        panic!()
    };
    let sync = |vm: &mut Vm| {
        vm.inner.construct_synchronous(
            JsValue::Object(ctor),
            ConstructEntry::New,
            JsValue::Undefined,
            &[],
            CallMode::Construct { new_target: ctor },
            None,
        )
    };
    vm.inner.force_gc_before_next_alloc = true;
    let obj = sync(&mut vm).unwrap();
    assert!(vm.inner.force_gc_before_next_alloc);
    vm.inner.force_gc_before_next_alloc = false;
    vm.set_global("held", obj);
    assert!(eval_bool_on(
        &mut vm,
        "held instanceof C && held.ownerDocument === document && held.getRootNode() === held"
    ));
    vm.unbind();
    let counts = |vm: &mut Vm| {
        (
            dom.world().len(),
            session.identity_map().len(),
            vm.host_data().unwrap().wrapper_store.len(),
        )
    };
    let before = counts(&mut vm);
    for expr in [
        "C()",
        "C.call({})",
        "C.apply(null, [])",
        "new C()",
        "new B()",
        "new A()",
        "new D()",
    ] {
        let check = format!(
            "(() => {{try {{ {expr}; }} catch(e) {{ return e instanceof TypeError; }} return false; }})()"
        );
        assert!(eval_bool_on(&mut vm, &check), "{expr}");
        assert_eq!(counts(&mut vm), before, "{expr}");
    }
    assert!(sync(&mut vm).is_err());
    assert_eq!(counts(&mut vm), before);
    vm.inner.collect_garbage();
    // SAFETY: the previous binding has ended and both borrows are exclusive again.
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    assert!(eval_bool_on(
        &mut vm,
        "held.getRootNode() === held && held instanceof C && held.ownerDocument === document"
    ));
    vm.unbind();
}

#[test]
fn fragment_operations_keep_primary_wrapper_and_brand() {
    in_realm(Realm::Window, |vm| {
        assert!(eval_bool_on(
            vm,
            r"(() => {
            const f = new DocumentFragment(), p = document.createElement('div');
            const child = document.createElement('i');
            const append = DocumentFragment.prototype.append;
            append.call(f, child);
            if (child.parentNode !== f || f.firstChild !== child || child.getRootNode() !== f) return false;
            if (p.appendChild(f) !== f || p.firstChild !== child || f.firstChild !== null) return false;
            const fake = Object.create(DocumentFragment.prototype);
            try { f.getElementById.call(fake, 'x'); return false; }
            catch(e) { if (!(e instanceof TypeError)) return false; }
            const shadow = p.attachShadow({mode:'open'});
            try { shadow.cloneNode(); return false; }
            catch(e) { return e.name === 'NotSupportedError' && child.parentNode === p; }
        })()"
        ));
    });
}

#[test]
fn fragment_construction_registers_once_before_gc() {
    fn counts(vm: &mut Vm) -> (u32, usize, usize) {
        let host = vm.host_data().unwrap();
        (
            host.dom().world().len(),
            host.session().identity_map().len(),
            host.wrapper_store.len(),
        )
    }
    in_realm(Realm::Window, |vm| {
        let arm = vm.inner.create_native_function("arm", |ctx, _, _| {
            ctx.vm.force_gc_before_next_alloc = true;
            Ok(JsValue::Undefined)
        });
        vm.set_global("arm", JsValue::Object(arm));
        vm.eval(
            "var C = DocumentFragment, B = C.bind(null);
            class A extends C { constructor(){ super(arm()); } }
            class D extends A { constructor(){ super(); } }",
        )
        .unwrap();
        // Web IDL §3.7.1 step 1.2. A bound document rules out a binding error.
        let before = counts(vm);
        for expr in ["C()", "C.call({})", "C.apply(null, [])"] {
            let check = format!(
                "(() => {{try {{ {expr}; }} catch(e) {{ return e instanceof TypeError; }} return false; }})()"
            );
            assert!(eval_bool_on(vm, &check), "{expr}");
            assert_eq!(counts(vm), before, "{expr}");
        }
        for expr in ["new C(arm())", "new B(arm())", "new A()", "new D()"] {
            let (entities, refs, wrappers) = counts(vm);
            let value = vm.eval(expr).unwrap();
            assert!(vm.inner.force_gc_before_next_alloc, "{expr}");
            vm.inner.force_gc_before_next_alloc = false;
            assert_eq!(counts(vm), (entities + 1, refs + 1, wrappers + 1), "{expr}");
            vm.set_global("current", value);
            vm.inner.collect_garbage();
            assert!(eval_bool_on(vm, "current.getRootNode() === current"));
        }
    });
}
