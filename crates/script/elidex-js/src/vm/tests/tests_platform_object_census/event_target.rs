//! DOM §2.7 and Web IDL §3.7.1, §3.7.3 across every exposed realm.
use super::{in_realm, REALMS};
use crate::vm::tests::tests_worker::eval_bool_on;

#[test]
fn event_target_interface_object() {
    for realm in REALMS {
        in_realm(realm, |vm| {
            assert!(
                eval_bool_on(vm, "typeof EventTarget === 'function'"),
                "{realm:?}"
            );
            assert!(
                eval_bool_on(
                    vm,
                    r"(() => {
                const C = EventTarget, p = C.prototype;
                function data(o, k, value, w, c) {
                    const d = Object.getOwnPropertyDescriptor(o, k);
                    return d.value === value && !d.enumerable && d.writable === w && d.configurable === c;
                }
                function owner(o) {
                    while (!Object.getOwnPropertyDescriptor(o, 'constructor')) o = Object.getPrototypeOf(o);
                    return o;
                }
                return owner(globalThis) === p && data(C, 'name', 'EventTarget', false, true) &&
                    Object.getOwnPropertyNames(C).join() === 'length,name,prototype' &&
                    Object.getPrototypeOf(C) === Function.prototype &&
                    Object.getPrototypeOf(p) === Object.prototype &&
                    data(globalThis, 'EventTarget', C, true, true) &&
                    data(C, 'length', 0, false, true) && data(C, 'prototype', p, false, false) &&
                    data(p, 'constructor', C, true, true) &&
                    !Object.getOwnPropertyDescriptor(globalThis, 'constructor') &&
                    globalThis.constructor === C && globalThis instanceof C &&
                    (typeof document === 'undefined' || (owner(document) === Node.prototype && document.constructor === Node));
            })()"
                ),
                "{realm:?}"
            );
        });
    }
}

#[test]
fn event_target_construction_and_brand() {
    for realm in REALMS {
        in_realm(realm, |vm| {
            // Instance private fields are pending for all classes
            // (#11-vm-class-private-fields). Pin the current result.
            assert!(
                eval_bool_on(
                    vm,
                    r"(() => {
                const C = EventTarget, p = C.prototype;
                const fake = Object.create(p);
                const B = C.bind(fake);
                const x = new B({get valueOf(){throw 1;}});
                let seen, escaped;
                class A extends C {
                    #id = 7;
                    constructor() { super(); seen = new.target; escaped = this; }
                    id() { return this.#id; }
                }
                class D extends A { field = 3; }
                const y = new D();
                if (seen !== D || escaped !== y || y.id() !== undefined || y.field !== 3 ||
                    !(y instanceof A && y instanceof D && y instanceof C)) return false;
                class Replace extends A { constructor(){super(); return fake;} }
                if (new Replace() !== fake || !(escaped instanceof Replace)) return false;
                let n = 0;
                for (const o of [p, fake, x, y, escaped]) {
                    p.addEventListener.call(o, 'x', () => n++);
                    p.dispatchEvent.call(o, new Event('x'));
                }
                return n === 3 && fake instanceof C && Object.getPrototypeOf(x) === p &&
                    new MouseEvent('x', {relatedTarget:y}).relatedTarget === y;
            })()"
                ),
                "{realm:?}"
            );
        });
    }
}

#[test]
fn event_target_construction_errors() {
    for realm in REALMS {
        in_realm(realm, |vm| {
            assert_eq!(
                super::eval_str_on(
                    vm,
                    r"(() => {
                const C = EventTarget, fake = Object.create(C.prototype);
                function error(f) {
                    try { f(); } catch(e) { return e.name; }
                    return 'no throw';
                }
                class Early extends C { constructor(){ this.x = 1; super(); } }
                class Twice extends C { constructor(){ super(); super(); } }
                return [error(() => new Early()), error(() => new Twice()),
                    error(() => C()), error(() => C.call(fake)), error(() => C.apply(new C(), [])),
                    error(() => new MouseEvent('x', {relatedTarget:fake})),
                    error(() => structuredClone(new C()))].join(' ');
            })()"
                ),
                "ReferenceError ReferenceError TypeError TypeError TypeError TypeError DataCloneError",
                "{realm:?}"
            );
        });
    }
}

#[test]
fn event_target_dispatch_and_collection() {
    use crate::vm::value::{JsValue, ObjectKind};
    for realm in REALMS {
        in_realm(realm, |vm| {
            vm.inner.gc_enabled = true;
            let gc = vm.inner.create_native_function("collect", |ctx, _, _| {
                ctx.vm.collect_garbage();
                Ok(JsValue::Undefined)
            });
            vm.set_global("collect", JsValue::Object(gc));
            let stored =
                |vm: &crate::vm::Vm| vm.inner.host_data.as_ref().unwrap().listener_store.len();
            let before = stored(vm);
            // Only the listener store retains the callbacks at collection.
            // DOM §2.9: a throwing listener does not stop the next one.
            assert!(
                eval_bool_on(
                    vm,
                    r"(() => {
                const t = new EventTarget();
                let n = 0;
                t.addEventListener('x', () => { throw 1; }, {once:true});
                t.addEventListener('x', () => n++, {once:true});
                collect();
                t.dispatchEvent(new Event('x'));
                return n === 1;
            })()"
                ),
                "{realm:?}"
            );
            assert_eq!(stored(vm), before);
            let id = super::object(vm, "globalThis.a = new EventTarget()").unwrap();
            assert!(matches!(
                vm.inner.get_object(id).kind,
                ObjectKind::EventTarget
            ));
            // MouseEvent is also installed in workers until
            // #11-worker-scope-exposes-window-only-interfaces.
            assert!(
                eval_bool_on(
                    vm,
                    r"(() => {
                const b = new EventTarget(), p = EventTarget.prototype;
                const add = p.addEventListener, remove = p.removeEventListener, fire = p.dispatchEvent;
                const ac = new AbortController(), log = [];
                function f(e) {
                    collect();
                    log.push(this === a && e.target === a && e.currentTarget === a &&
                        e.eventPhase === 2 && e.relatedTarget === b &&
                        e.composedPath().length === 1 && e.composedPath()[0] === a);
                    try { fire.call(a,e); } catch(err) { log.push(err.name); }
                    e.preventDefault();
                }
                const fail = () => log.push(false);
                add.call(a, 'x', f, true);
                add.call(a, 'x', f, true);
                add.call(a, 'x', f, {once:true});
                add.call(a, 'x', fail, {signal:ac.signal});
                ac.abort();
                const e = new MouseEvent('x', {relatedTarget:b, bubbles:true, cancelable:true});
                fire.call(b,new Event('x'));
                fire.call(self,new Event('x'));
                if (fire.call(a,e) || e.currentTarget !== null || e.target !== a) return false;
                remove.call(a,'x',f,true);
                fire.call(a,new Event('x'));
                return log.join() === 'true,InvalidStateError,true,InvalidStateError';
            })()"
                ),
                "{realm:?}"
            );
            vm.inner.collect_garbage();
            assert_eq!(stored(vm), before, "{realm:?}");
            vm.eval("a.addEventListener('dead', () => {});").unwrap();
            assert_eq!(stored(vm), before + 1);
            vm.eval("globalThis.a = null;").unwrap();
            vm.inner.collect_garbage();
            assert!(!vm.inner.vm_event_listeners.contains_key(&id));
            assert_eq!(stored(vm), before);
        });
    }
}

// Installer PR 4 will change the function parent to EventTarget (Web IDL §3.7.1).
#[test]
fn event_target_child_function_parent_before_installer() {
    for realm in REALMS {
        in_realm(realm, |vm| {
            assert!(
                eval_bool_on(
                    vm,
                    "Object.getPrototypeOf(FileReader) === Function.prototype &&
                Object.getPrototypeOf(FileReader.prototype) === EventTarget.prototype"
                ),
                "{realm:?}"
            );
        });
    }
}

#[test]
fn event_target_dispatch_takes_a_fresh_snapshot_each_time() {
    for realm in REALMS {
        in_realm(realm, |vm| {
            assert!(
                eval_bool_on(
                    vm,
                    r"(() => {
                const t = new EventTarget(), log = [], e = new Event('change');
                const add = () => log.push('new'), drop = () => log.push('old');
                t.addEventListener('change', () => {
                    log.push('first');
                    t.removeEventListener('change', drop);
                    t.addEventListener('change', add);
                }, {once:true});
                t.addEventListener('change', drop);
                t.dispatchEvent(e);
                log.push('again');
                t.dispatchEvent(e);
                try { t.dispatchEvent({}); } catch (err) { log.push(err.name); }
                return log.join() === 'first,again,new,TypeError';
            })()"
                ),
                "{realm:?}"
            );
        });
    }
}

#[test]
fn event_target_ancestors_in_window() {
    in_realm(super::Realm::Window, |vm| {
        assert!(eval_bool_on(
            vm,
            r"(() => {
            const host = document.createElement('div');
            const root = host.attachShadow({mode:'open'});
            const text = document.createTextNode('x'), seen = [];
            document.body.appendChild(host);
            root.appendChild(text);
            for (const o of [window,document,host,root,text]) {
                if (!(o instanceof EventTarget)) return false;
                o.addEventListener('x', e => seen.push(e.target === (o === root || o === text ? text : host)));
            }
            EventTarget.prototype.dispatchEvent.call(text,new Event('x',{bubbles:true,composed:true}));
            return seen.join() === 'true,true,true,true,true';
        })()"
        ));
    });
}
