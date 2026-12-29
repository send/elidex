//! DOM §4.8 and Web IDL §§3.7.1, 3.7.3.
use super::{in_realm, JsValue, Realm, REALMS};
use crate::vm::tests::tests_worker::eval_bool_on;

#[test]
fn shadow_root_interface_exposure() {
    for realm in REALMS {
        in_realm(realm, |vm| {
            if realm != Realm::Window {
                vm.set_global(
                    "internalShadow",
                    JsValue::Object(vm.inner.shadow_root_prototype.unwrap()),
                );
                assert!(eval_bool_on(
                    vm,
                    "!('ShadowRoot' in globalThis) &&
                    !Object.getOwnPropertyDescriptor(internalShadow,'constructor') &&
                    internalShadow.constructor === EventTarget"
                ));
                return;
            }
            assert!(eval_bool_on(vm, "typeof ShadowRoot === 'function'"));
            assert!(eval_bool_on(
                vm,
                r"(() => {
                const C = ShadowRoot, p = C.prototype;
                const global = Object.getOwnPropertyDescriptor(globalThis, 'ShadowRoot');
                const ctor = Object.getOwnPropertyDescriptor(p, 'constructor');
                const length = Object.getOwnPropertyDescriptor(C, 'length');
                return global.value === C && global.writable && !global.enumerable && global.configurable &&
                    ctor.value === C && ctor.writable && !ctor.enumerable && ctor.configurable &&
                    length.value === 0 && !length.writable && !length.enumerable && length.configurable &&
                    Object.getPrototypeOf(C) === DocumentFragment &&
                    Object.getPrototypeOf(p) === DocumentFragment.prototype;
            })()"
            ));
        });
    }
}

#[test]
fn shadow_root_interface_preserves_identity_and_brand() {
    in_realm(Realm::Window, |vm| {
        assert!(eval_bool_on(
            vm,
            r"(() => {
            const C = ShadowRoot, p = C.prototype;
            const hostOf = Object.getOwnPropertyDescriptor(p, 'host').get;
            const fragment = new DocumentFragment();
            if (fragment instanceof C) return false;
            for (const fake of [fragment, Object.create(p)]) {
                try { hostOf.call(fake); return false; }
                catch (e) { if (!(e instanceof TypeError)) return false; }
            }
            delete globalThis.ShadowRoot;
            return ['open','closed'].every(mode => {
                const host = document.createElement('div');
                const root = host.attachShadow({mode});
                return root instanceof C && root instanceof DocumentFragment && root instanceof Node &&
                    !(root instanceof Element) && Object.getPrototypeOf(root) === p && root.constructor === C &&
                    hostOf.call(root) === host && root.mode === mode &&
                    host.shadowRoot === (mode === 'open' ? root : null);
            });
        })()"
        ));
    });
}
