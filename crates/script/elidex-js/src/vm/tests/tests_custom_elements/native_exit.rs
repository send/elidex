//! Custom element reactions run before the operation that queued them returns
//! (HTML §4.13.7 `[CEReactions]`): the cells E1–E17 of
//! `docs/plans/2026-12-script-s2-native-exit.md` §5.
//!
//! Every callback of the page's classes logs `<id>.<what>`, and runs the
//! function in `hooks` under that name once, if there is one, before it logs
//! the same with `>`. A cell reads the log in the script that made the change
//! unless it says otherwise. (E7 is
//! `tests_insertion_adoption::t7_variant_replace_child_adopts_before_removing_old_child`.)

use elidex_custom_elements::{enqueue_reaction, take_next_reaction, CustomElementReaction};
use elidex_ecs::{EcsDom, Entity};
use elidex_script_session::SessionCore;

use super::super::super::resource_limit::{inject, EntryKind, InjectAt};
use super::super::super::shape::{PropertyAttrs, ROOT_SHAPE};
use super::super::super::test_helpers::bind_vm;
use super::super::super::value::{
    JsValue, NativeContext, Object, ObjectKind, PropertyKey, PropertyStorage, PropertyValue,
    VmError,
};
use super::super::super::{NativeFn, Vm, VmInner};
use super::super::helpers::{arm_gc_at_alloc_in, armed_gc_fired};

const PAGE: &str = r"
    globalThis.log = [];
    globalThis.hooks = {};
    globalThis.say = (what) => {
        log.push(what);
        const hook = hooks[what];
        if (hook) { delete hooks[what]; hook(); log.push(what + '>'); }
    };
    globalThis.dp = new DOMParser().parseFromString('<p></p>', 'text/html');
    globalThis.docName = (d) => d === document ? 'doc' : d === dp ? 'dp' : '?';
    globalThis.Base = class extends HTMLElement {
        static get observedAttributes() { return ['a', 'b', 'class', 'style', 'data-a', 'open']; }
        constructor() { super(); say(this.id + '.new'); }
        connectedCallback() { say(this.id + '.in'); }
        disconnectedCallback() { say(this.id + '.out'); }
        adoptedCallback(o, n) { say(this.id + '.adopted ' + docName(o) + ' ' + docName(n)); }
        attributeChangedCallback(n, o, v) { say(this.id + '.' + n + '=' + v); }
    };
    customElements.define('x-a', class extends Base {});
    globalThis.make = (id) => {
        const e = document.createElement('x-a');
        e.id = id;
        return e;
    };
    globalThis.x = make('x');
    globalThis.y = make('y');
    document.body.append(x);
    log.length = 0;
";

fn entity_of(vm: &VmInner, value: JsValue) -> Entity {
    let JsValue::Object(id) = value else {
        panic!("expected an element, got {value:?}");
    };
    let ObjectKind::HostObject { entity_bits } = vm.get_object(id).kind else {
        panic!("expected an element");
    };
    Entity::from_bits(entity_bits).expect("an entity")
}

/// Set an attribute in the DOM without a native: the reaction belongs to
/// whatever runs at that moment.
fn write(vm: &mut VmInner, element: Entity, name: &str, value: &str) {
    let dom = vm.host_data.as_deref_mut().expect("host data").dom();
    let _ = dom.set_attribute(element, name, value);
}

/// `{ marker: 'kept' }`, held by nothing.
fn new_marked_object(vm: &mut VmInner) -> JsValue {
    let object = vm.alloc_object(Object {
        kind: ObjectKind::Ordinary,
        storage: PropertyStorage::shaped(ROOT_SHAPE),
        prototype: vm.object_prototype,
        extensible: true,
    });
    let key = PropertyKey::String(vm.strings.intern("marker"));
    let kept = JsValue::String(vm.strings.intern("kept"));
    vm.define_shaped_property(object, key, PropertyValue::Data(kept), PropertyAttrs::DATA);
    JsValue::Object(object)
}

/// `__return(el)` sets `a` of `el` and returns a new object.
fn native_return(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let element = entity_of(ctx.vm, args[0]);
    write(ctx.vm, element, "a", "1");
    Ok(new_marked_object(ctx.vm))
}

/// `__throw(el)` sets `a` of `el` and throws a new object.
fn native_throw(
    ctx: &mut NativeContext<'_>,
    this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    native_return(ctx, this, args).and_then(|object| Err(VmError::throw(object)))
}

/// `__call(el, f)` sets `a` of `el`, then calls `f`.
fn native_call(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let element = entity_of(ctx.vm, args[0]);
    write(ctx.vm, element, "a", "1");
    let JsValue::Object(f) = args[1] else {
        panic!("expected a function");
    };
    ctx.vm.call(f, JsValue::Undefined, &[])
}

/// `__arm(k)` places a collection at the `k`-th allocation from here.
fn native_arm(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let JsValue::Number(k) = args[0] else {
        panic!("expected a number");
    };
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    arm_gc_at_alloc_in(ctx.vm, k as usize);
    Ok(JsValue::Undefined)
}

/// `__pending()`: the collection of `__arm(1)` has not run yet.
fn native_pending(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    Ok(JsValue::Boolean(ctx.vm.force_gc_before_next_alloc))
}

/// `__runs()`: how often reactions were taken off the element queues to run.
fn native_runs(
    _ctx: &mut NativeContext<'_>,
    _this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    Ok(JsValue::Number(f64::from(VmInner::reaction_runs())))
}

fn load_page(vm: &mut Vm) {
    let natives: [(&str, NativeFn); 7] = [
        ("__return", native_return),
        ("__insert", native_insert),
        ("__throw", native_throw),
        ("__call", native_call),
        ("__arm", native_arm),
        ("__pending", native_pending),
        ("__runs", native_runs),
    ];
    for (name, f) in natives {
        let id = vm.inner.create_native_function(name, f);
        vm.set_global(name, JsValue::Object(id));
    }
    vm.eval(PAGE).expect("page");
}

/// Run `body` on a loaded page. The page's `x` is connected, `y` is not.
fn on_page<R>(body: impl FnOnce(&mut Vm) -> R) -> R {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = super::build_doc(&mut dom);
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    load_page(&mut vm);
    let out = body(&mut vm);
    vm.unbind();
    out
}

fn read(vm: &mut Vm, script: &str) -> String {
    match vm
        .eval(script)
        .unwrap_or_else(|e| panic!("{script}: {e:?}"))
    {
        JsValue::String(sid) => vm.inner.strings.get_utf8(sid),
        other => panic!("expected a string from {script}, got {other:?}"),
    }
}

/// `setup` in a script of its own; then the log at the end of `script`, read in
/// the same script.
fn during(setup: &str, script: &str) -> String {
    on_page(|vm| {
        vm.eval(setup).expect("setup");
        read(vm, &format!("log.length = 0; {{ {script} }} log.join();"))
    })
}

/// Like [`during`], but the log is read in a later script.
fn after(setup: &str, script: &str) -> String {
    on_page(|vm| {
        vm.eval(setup).expect("setup");
        vm.eval(&format!("log.length = 0; {{ {script} }}"))
            .expect("script");
        read(vm, "log.join()")
    })
}

fn page_entity(vm: &mut Vm, expr: &str) -> Entity {
    let value = vm.eval(expr).expect("element");
    entity_of(&vm.inner, value)
}

/// Nothing is left on the stack of element queues, nor on the element `expr`.
fn assert_nothing_pending(vm: &mut Vm, expr: &str) {
    let entity = page_entity(vm, expr);
    assert_eq!(vm.inner.element_queue_length(), 0);
    let dom = vm.host_data().expect("host data").dom_shared();
    assert!(take_next_reaction(dom, entity).is_none());
}

#[test]
fn e1_set_attribute_runs_the_callback_before_it_returns() {
    assert_eq!(
        during("", "x.setAttribute('a', 1); log.push('s');"),
        "x.a=1,s"
    );
}

#[test]
fn e2_every_method_runs_its_reactions_before_it_returns() {
    for (setup, script, expected) in [
        ("", "document.body.append(y);", "y.in"),
        ("", "x.remove();", "x.out"),
        ("", "document.body.replaceChildren();", "x.out"),
        (
            "",
            "document.body.innerHTML = '<x-a id=n a=1></x-a>';",
            "x.out,n.new,n.a=1,n.in",
        ),
        ("", "dp.adoptNode(x);", "x.out,x.adopted doc dp"),
        ("x.setAttribute('a', 1);", "x.cloneNode();", "x.new,x.a=1"),
        ("", "x.classList.add('k');", "x.class=k"),
        (
            "",
            "x.style.setProperty('color', 'red'); log[0] = log[0].split('=')[0];",
            "x.style",
        ),
    ] {
        assert_eq!(
            during(setup, &format!("{script} log.push('s');")),
            format!("{expected},s"),
            "{script}"
        );
    }
}

#[test]
fn e2b_named_and_indexed_writes_run_their_reactions() {
    let options = "globalThis.select = document.createElement('select'); \
        document.body.append(select); globalThis.option = document.createElement('option'); \
        option.append(y);";
    for (setup, script, expected) in [
        ("", "x.dataset.a = 1;", "x.data-a=1"),
        ("", "x.dataset['a'] = 1;", "x.data-a=1"),
        (
            "x.setAttribute('data-a', 1);",
            "delete x.dataset.a;",
            "x.data-a=null",
        ),
        (
            "x.setAttribute('data-a', 1);",
            "delete x.dataset['a'];",
            "x.data-a=null",
        ),
        (
            "",
            "Object.defineProperty(x.dataset, 'a', { value: 1, writable: true, \
             enumerable: true, configurable: true });",
            "x.data-a=1",
        ),
        (options, "select.options[0] = option;", "y.in"),
    ] {
        assert_eq!(
            during(setup, &format!("{script} log.push('s');")),
            format!("{expected},s"),
            "{script}"
        );
    }
}

/// The module, in text form:
///
/// ```wat
/// (module
///   (import "elidex" "get_document" (func $doc (result i64)))
///   (import "elidex" "query_selector" (func $find (param i64 i32 i32) (result i64)))
///   (import "elidex" "set_attribute" (func $set (param i64 i32 i32 i32 i32)))
///   (memory (export "memory") 1)
///   (data (i32.const 0) "x-akw")
///   (func (export "set")
///     (call $set (call $find (call $doc) (i32.const 0) (i32.const 3))
///       (i32.const 2) (i32.const 1) (i32.const 4) (i32.const 1)))
///   (func (export "trap") (; the same, then ;) unreachable))
/// ```
const WASM: &str = "globalThis.wasm = new WebAssembly.Instance(new WebAssembly.Module( \
    new Uint8Array([\
    0,97,115,109,1,0,0,0,1,23,4,96,3,126,127,127,1,126,96,5,126,127,127,127,\
    127,0,96,0,0,96,0,1,126,2,70,3,6,101,108,105,100,101,120,12,103,101,116,95,\
    100,111,99,117,109,101,110,116,0,3,6,101,108,105,100,101,120,14,113,117,101,114,121,95,\
    115,101,108,101,99,116,111,114,0,0,6,101,108,105,100,101,120,13,115,101,116,95,97,116,\
    116,114,105,98,117,116,101,0,1,3,3,2,2,2,5,3,1,0,1,7,23,3,6,109,\
    101,109,111,114,121,2,0,3,115,101,116,0,3,4,116,114,97,112,0,4,10,44,2,20,\
    0,16,0,65,0,65,3,16,1,65,2,65,1,65,4,65,1,16,2,11,21,0,16,0,\
    65,0,65,3,16,1,65,2,65,1,65,4,65,1,16,2,0,11,11,11,1,0,65,0,\
    11,5,120,45,97,107,119\
    ]).buffer)).exports;";

#[test]
fn e2c_an_exported_wasm_function_runs_the_reactions_of_its_imports() {
    assert_eq!(during(WASM, "wasm.set(); log.push('s');"), "x.a=w,s");
    assert_eq!(
        during(
            WASM,
            "try { wasm.trap(); } catch (e) { log.push(e instanceof WebAssembly.RuntimeError); }"
        ),
        "x.a=w,true"
    );
}

#[test]
fn e3_the_callback_runs_before_a_mutation_observer() {
    let observe = "globalThis.mo = new MutationObserver(() => log.push('observer')); \
         mo.observe(x, { attributes: true });";
    assert_eq!(
        after(observe, "x.setAttribute('a', 1); log.push('s');"),
        "x.a=1,s,observer"
    );
}

#[test]
fn e4_no_microtask_runs_at_an_exit() {
    assert_eq!(
        after(
            "",
            "Promise.resolve().then(() => log.push('p')); x.setAttribute('a', 1); log.push('s');"
        ),
        "x.a=1,s,p"
    );
}

#[test]
fn e5_define_runs_the_constructors_but_no_microtask() {
    assert_eq!(
        after(
            "document.body.innerHTML = '<x-late id=l></x-late>';",
            "Promise.resolve().then(() => log.push('p')); \
             customElements.define('x-late', class extends Base {}); log.push('s');"
        ),
        "l.new,l.in,s,p"
    );
}

#[test]
fn e5b_upgrade_runs_constructor_and_callbacks_element_by_element() {
    assert_eq!(
        during(
            "globalThis.root = document.createElement('div'); \
             root.innerHTML = '<x-up id=p a=1></x-up><x-up id=q a=2></x-up>'; \
             customElements.define('x-up', class extends Base {});",
            "customElements.upgrade(root); log.push('s');"
        ),
        "p.new,p.a=1,q.new,q.a=2,s"
    );
}

#[test]
fn e6_one_elements_reactions_run_before_the_next_elements() {
    assert_eq!(
        during(
            "globalThis.box = document.createElement('div'); box.append(x, y); \
             globalThis.to = document.createElement('div'); document.body.append(box, to);",
            "const r = document.createRange(); r.setStart(to, 0); r.insertNode(box);"
        ),
        "x.out,x.in,y.out,y.in"
    );
}

/// HTML §4.13.7 *enqueue a custom element callback reaction* step 4: a removal
/// queues nothing for an element without a `disconnectedCallback`, so it gets
/// its place in the element queue when it is inserted.
#[test]
fn e6b_an_element_without_the_callback_takes_no_place() {
    assert_eq!(
        during(
            "customElements.define('x-one', class extends HTMLElement { \
                 connectedCallback() { log.push('in'); } }); \
             customElements.define('x-two', class extends HTMLElement { \
                 disconnectedCallback() { log.push('out'); } }); \
             globalThis.box = document.createElement('div'); globalThis.to = document.createElement('div'); \
             box.append(document.createElement('x-one'), document.createElement('x-two')); \
             document.body.append(box, to);",
            "const r = document.createRange(); r.setStart(to, 0); r.insertNode(box);"
        ),
        "out,in"
    );
}

/// The same step, and step 5.2 for an attribute that is not observed.
#[test]
fn e6c_nothing_is_queued_for_a_missing_callback_or_an_unobserved_attribute() {
    on_page(|vm| {
        let x = page_entity(vm, "x");
        write(&mut vm.inner, x, "z", "1");
        assert_eq!(vm.inner.element_queue_length(), 0);
        let e = page_entity(
            vm,
            "customElements.define('x-ad', class extends HTMLElement { \
                 static get observedAttributes() { return ['a']; } \
                 adoptedCallback(o, n) { log.push(docName(o) + ' ' + docName(n)); } }); \
             globalThis.e = document.createElement('x-ad'); document.body.append(e); e",
        );
        write(&mut vm.inner, e, "a", "1");
        let body = page_entity(vm, "document.body");
        assert!(vm
            .host_data()
            .expect("host data")
            .dom()
            .remove_child(body, e));
        assert_eq!(vm.inner.element_queue_length(), 0);
        assert_eq!(read(vm, "dp.adoptNode(e); log.join()"), "doc dp");
    });
}

/// The definition alone holds a callback that the page took off the prototype.
#[test]
fn e13d_a_callback_survives_a_collection_after_it_left_the_prototype() {
    assert_v_kept_at_every_collection(
        "class C extends HTMLElement {} \
         C.prototype.connectedCallback = () => { globalThis.v = 'kept'; }; \
         customElements.define('x-c', C); delete C.prototype.connectedCallback; \
         ARM; fill(); document.body.append(document.createElement('x-c')); v",
    );
}

/// `define()` holds the prototype and the callbacks in Rust while it runs the
/// next getter. It is a native, so no collection runs there (R5): the one that
/// each getter asks for waits until `define()` is over.
#[test]
fn e13e_what_the_getters_of_define_return_survives() {
    for prototype in [
        "",
        "Object.defineProperty(C, 'prototype', { get() { return ask(P); } });",
    ] {
        let script = format!(
            "globalThis.log = []; globalThis.asked = 0; \
             globalThis.ask = (v) => {{ __arm(1); fill(); asked += __pending(); return v; }}; \
             class K extends HTMLElement {{ static get observedAttributes() {{ return ask(['a']); }} }} \
             const C = K.bind(null); Object.setPrototypeOf(C, K); \
             const P = K.prototype; \
             Object.defineProperty(C, 'prototype', {{ value: P, configurable: true }}); \
             ['connected', 'disconnected', 'adopted', 'attributeChanged'].forEach((n) => \
                 Object.defineProperty(P, n + 'Callback', \
                     {{ get() {{ return ask(() => log.push(n)); }} }})); \
             {prototype} \
             customElements.define('x-k', C); fill(); String(asked)"
        );
        on_page(|vm| {
            vm.eval(JUNK).expect("junk");
            let asked = if prototype.is_empty() { "5" } else { "6" };
            assert_eq!(read(vm, &script), asked, "no collection ran in a getter");
            assert!(
                !vm.inner.force_gc_before_next_alloc,
                "it ran after define()"
            );
            let k = page_entity(vm, "globalThis.k = document.createElement('p'); k");
            // A bound constructor constructs its target, which is not the one
            // that was defined; the element is made custom here.
            let host = vm.host_data().expect("host data");
            let state = elidex_custom_elements::CustomElementState::custom("x-k");
            host.dom()
                .world_mut()
                .insert_one(k, state)
                .expect("an entity");
            assert_eq!(
                read(
                    vm,
                    "document.body.append(k); k.setAttribute('a', 1); dp.adoptNode(k); log.join()"
                ),
                "connected,attributeChanged,disconnected,adopted"
            );
        });
    }
}

#[test]
fn e8_an_inner_exit_runs_the_older_reaction_of_its_element_first() {
    assert_eq!(
        during(
            "globalThis.box = document.createElement('div'); box.append(x, y); \
             document.body.append(box);",
            "hooks['x.out'] = () => y.setAttribute('b', 1); box.remove();"
        ),
        "x.out,y.out,y.b=1,x.out>"
    );
}

/// R2: the outer native has queued on `y` only, so `y` waits for its exit.
#[test]
fn an_inner_exit_leaves_the_outer_natives_elements_alone() {
    assert_eq!(
        during(
            "",
            "__call(y, () => { x.setAttribute('a', 1); log.push('inner'); }); log.push('s');"
        ),
        "x.a=1,inner,y.a=1,s"
    );
}

#[test]
fn e9_a_method_that_throws_runs_its_reactions_and_keeps_its_own_error() {
    assert_eq!(
        during(
            "",
            "hooks['x.a=1'] = () => { throw new Error('callback'); }; \
             try { __throw(x); log.push('no error'); } catch (e) { log.push(e.marker); }"
        ),
        "x.a=1,kept"
    );
}

#[test]
fn e10_the_callback_runs_at_the_inner_exit() {
    assert_eq!(
        during(
            "",
            "[1].forEach(() => { x.setAttribute('a', 1); log.push('each'); }); \
             (function () { x.setAttribute('a', 2); log.push('called'); }).call();"
        ),
        "x.a=1,each,x.a=2,called"
    );
}

#[test]
fn e11_an_element_is_upgraded_before_the_script_can_adopt_it() {
    assert_eq!(
        during(
            "x.remove();",
            "document.body.innerHTML = '<x-a id=n></x-a>'; dp.adoptNode(document.body.firstChild);"
        ),
        "n.new,n.in,n.out,n.adopted doc dp"
    );
}

#[test]
fn e12_a_failed_upgrade_drops_the_reactions_behind_it() {
    on_page(|vm| {
        vm.eval(
            "globalThis.t = document.createElement('x-t'); t.id = 't'; \
             customElements.define('x-t', class extends Base { \
                 constructor() { super(); throw new Error('constructor'); } });",
        )
        .expect("setup");
        let t = page_entity(vm, "t");
        {
            let host = vm.host_data().expect("host data");
            for reaction in [
                CustomElementReaction::Upgrade(t),
                CustomElementReaction::AttributeChanged {
                    entity: t,
                    name: "a".into(),
                    old_value: None,
                    new_value: Some("1".into()),
                },
            ] {
                enqueue_reaction(
                    host.dom_shared(),
                    &host.ce_element_queues,
                    &host.ce_registry.lock().expect("registry"),
                    reaction,
                );
            }
        }
        vm.inner.flush_ce_reactions();
        assert_eq!(read(vm, "log.join()"), "t.new");
        assert_nothing_pending(vm, "t");
    });
}

/// Allocates in the callback, so that a slot freed too early is used again.
const JUNK: &str = "globalThis.junk = []; globalThis.fill = () => { \
    try { throw 0; } catch (e) {} \
    for (let i = 0; i < 8; i++) junk.push({ marker: 'junk' + i }); };";

/// Run `script`, which leaves an object in `v`, with a collection at the k-th
/// allocation after `__arm`, for every k that it reaches.
fn assert_v_kept_at_every_collection(script: &str) {
    let mut k = 1;
    loop {
        let fired = on_page(|vm| {
            vm.eval(JUNK).expect("junk");
            let script = script.replace("ARM", &format!("__arm({k})"));
            assert_eq!(read(vm, &script), "kept", "k = {k}: {script}");
            assert_eq!(read(vm, "String(junk.length)"), "8", "k = {k}");
            armed_gc_fired(vm, k)
        });
        if !fired {
            break;
        }
        k += 1;
        assert!(k < 200, "the script allocates without end");
    }
    assert!(
        k > 8,
        "the collections never reached the callback (k = {k})"
    );
}

#[test]
fn e13_the_result_survives_a_collection_in_the_callback() {
    for call in [
        "globalThis.v = __return(x);",
        "try { __throw(x); } catch (e) { globalThis.v = e; }",
    ] {
        assert_v_kept_at_every_collection(&format!("hooks['x.a=1'] = fill; ARM; {call} v.marker"));
    }
}

#[test]
fn e13b_the_assigned_object_survives_a_collection_in_the_callback() {
    for target in ["x.dataset.a", "x.dataset['a']"] {
        assert_v_kept_at_every_collection(&format!(
            "hooks['x.data-a=1'] = fill; ARM; \
             globalThis.v = ({target} = {{ marker: 'kept', toString() {{ return '1'; }} }}); \
             v.marker"
        ));
    }
}

/// The element comes from the parser, so the upgrade makes its wrapper, and the
/// construction result is compared with it (HTML §4.13.5 step 11.4).
#[test]
fn e13c_the_element_survives_a_collection_in_the_upgrade() {
    let script = "document.body.innerHTML = '<x-g></x-g>'; \
         const C = class extends HTMLElement { constructor(...rest) { \
             fill(); super(); this.marker = rest.length === 0 ? 'kept' : 'rest'; } }; \
         ARM; customElements.define('x-g', C); \
         globalThis.v = document.body.firstChild; \
         v instanceof C ? v.marker : 'not upgraded'";
    on_page(|vm| {
        vm.eval(JUNK).expect("junk");
        assert_eq!(read(vm, &script.replace("ARM", "")), "kept", "control");
    });
    assert_v_kept_at_every_collection(script);
}

#[test]
fn e14_an_exit_does_not_switch_the_collector_on() {
    let read_pending = |wrap: &str| {
        on_page(|vm| {
            vm.eval(JUNK).expect("junk");
            let body = "hooks['x.a=1'] = () => { __arm(1); fill(); }; \
                 x.setAttribute('a', 1); globalThis.pending = __pending();";
            vm.eval(&wrap.replace("BODY", body)).expect("script");
            read(vm, "String(pending)")
        })
    };
    assert_eq!(read_pending("[1].forEach(() => { BODY });"), "true");
    assert_eq!(read_pending("(() => { BODY })();"), "false", "control");
}

#[test]
fn e15_endless_recursion_ends_in_the_call_depth_check() {
    on_page(|vm| {
        vm.eval(
            "globalThis.n = 0; globalThis.names = []; \
             customElements.define('x-r', class extends HTMLElement { \
                 connectedCallback() { \
                     n++; \
                     try { document.body.append(globalThis.last = document.createElement('x-r')); } \
                     catch (e) { names.push(e.name); throw e; } } }); \
             document.body.append(document.createElement('x-r'));",
        )
        .expect("the script ends");
        assert_eq!(read(vm, "String(n > 16)"), "true");
        assert_eq!(
            read(vm, "String(names.every((name) => name === 'RangeError'))"),
            "true"
        );
        assert_nothing_pending(vm, "last");
        assert_eq!(
            read(vm, "x.setAttribute('a', 1); log.join()"),
            "x.a=1",
            "the page goes on"
        );
    });
}

#[test]
fn e15b_a_refused_callback_does_not_replace_the_natives_error() {
    // Real exhaustion: every level queues a reaction, then calls the next.
    on_page(|vm| {
        assert_eq!(
            read(
                vm,
                "globalThis.down = () => __call(x, down); let name = 'none'; \
                 try { down(); } catch (e) { name = e.name; } name"
            ),
            "RangeError"
        );
        assert_nothing_pending(vm, "x");
    });
    // One refused callback: `__throw` is the first call, its callback the second.
    on_page(|vm| {
        let armed = inject(InjectAt::Entry(EntryKind::Call, 3));
        let got = read(
            vm,
            "let got; try { __throw(x); } catch (e) { got = e.marker; } got",
        );
        assert!(armed.fired());
        drop(armed);
        assert_eq!(got, "kept");
        assert_nothing_pending(vm, "x");
        assert_eq!(read(vm, "log.join()"), "", "the refused callback is gone");
    });
}

#[test]
fn e16_a_write_outside_a_native_waits_for_the_checkpoint() {
    on_page(|vm| {
        let x = page_entity(vm, "x");
        write(&mut vm.inner, x, "open", "");
        assert_eq!(vm.inner.element_queue_length(), 1);
        vm.inner.settle_tasks_and_reactions();
        assert_eq!(read(vm, "log.join()"), "x.open=");
    });
}

/// The delivery of the network events and the workers' messages ends with the same
/// checkpoint.
#[test]
fn e16b_a_write_outside_a_native_runs_its_reaction_in_a_delivery() {
    on_page(|vm| {
        let x = page_entity(vm, "x");
        write(&mut vm.inner, x, "open", "");
        vm.inner.deliver_arrivals();
        assert_eq!(vm.inner.element_queue_length(), 0);
        assert_eq!(read(vm, "log.join()"), "x.open=");
    });
}

#[test]
fn e17_unbind_drops_the_pending_reactions() {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = super::build_doc(&mut dom);
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    load_page(&mut vm);
    let x = page_entity(&mut vm, "x");
    write(&mut vm.inner, x, "a", "old");
    vm.unbind();
    assert!(take_next_reaction(&dom, x).is_none());
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    assert_eq!(
        read(&mut vm, "x.setAttribute('a', 'new'); log.join()"),
        "x.a=new"
    );
    vm.unbind();
}

/// §4: a native that queues nothing takes nothing off the queues, and so takes
/// no lock, even inside a native that has a reaction queued. That reaction
/// waits for its own native's exit.
#[test]
fn a_native_that_queues_nothing_leaves_the_queues_alone() {
    assert_eq!(
        during(
            "",
            "__call(x, () => { \
                 const before = __runs(); \
                 x.getAttribute('b'); x.hasAttribute('b'); [1, 2].map(String); \
                 log.push(__runs() - before); }); \
             log.push('s');"
        ),
        "0,x.a=1,s"
    );
}

#[test]
fn declarative_reuse_unbind_discards_the_backup_queue_and_microtask() {
    use super::super::super::natives_promise::Microtask;
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = super::build_doc(&mut dom);
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    load_page(&mut vm);
    let x = page_entity(&mut vm, "x");
    let queues = std::sync::Arc::clone(&vm.inner.host_data.as_ref().unwrap().ce_element_queues);
    write(&mut vm.inner, x, "a", "old");
    vm.inner.defer_ce_reactions(0);
    assert!(queues.processing_backup());
    assert!(vm
        .inner
        .microtask_queue
        .iter()
        .any(|t| matches!(t, Microtask::InvokeBackupReactions)));
    vm.unbind();
    assert!(!queues.processing_backup());
    assert!(queues.take_backup().is_empty());
    assert!(take_next_reaction(&dom, x).is_none());
    assert!(!vm
        .inner
        .microtask_queue
        .iter()
        .any(|t| matches!(t, Microtask::InvokeBackupReactions)));
}

#[test]
fn range_contents_reactions_on_one_connected_element() {
    let selected = "globalThis.r = document.createRange(); r.selectNode(x);";
    assert_eq!(after(selected, "r.deleteContents();"), "x.out");
    assert_eq!(after(selected, "r.insertNode(x);"), "x.out,x.in");
    assert_eq!(
        after(
            selected,
            "document.getSelection().addRange(r); document.getSelection().deleteFromDocument();"
        ),
        "x.out"
    );
}

fn native_insert(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    args: &[JsValue],
) -> Result<JsValue, VmError> {
    let parent = entity_of(ctx.vm, args[0]);
    for &value in &args[1..] {
        let node = entity_of(ctx.vm, value);
        assert!(ctx.host().dom().append_child(parent, node));
    }
    let result = new_marked_object(ctx.vm);
    if args.len() == 2 {
        return Err(VmError::throw(result));
    }
    Ok(result)
}

#[test]
fn inserted_inline_script_sees_both_insertions_of_one_native() {
    // #11-multi-insert-native-runs-scripts-after-the-last
    assert_eq!(
        during(
            "globalThis.a = document.createElement('script');
         globalThis.b = document.createElement('script');
         a.textContent = 'say(b.isConnected)';
         b.textContent = 'say(2)';",
            "say(__insert(document.body,a,b).marker);"
        ),
        "true,2,kept"
    );
}

#[test]
fn inserted_inline_script_keeps_a_return_or_throw_alive() {
    for call in [
        "globalThis.v = __insert(document.body,s,y);",
        "try { __insert(document.body,s); } catch (e) { globalThis.v = e; }",
    ] {
        assert_v_kept_at_every_collection(&format!(
            "globalThis.s = document.createElement('script'); s.textContent = 'fill()'; ARM; {call} v.marker"
        ));
    }
}

#[test]
fn inserted_inline_script_observes_the_current_replace_record_timing() {
    // #11-replace-record-queued-before-inserted-scripts
    assert_eq!(
        during(
            "globalThis.obs = new MutationObserver(() => {});
         obs.observe(x,{childList:true});
         globalThis.a = document.createElement('script');
         a.textContent = 'say(obs.takeRecords().length)';
         globalThis.b = a.cloneNode(true);",
            "x.append(a); x.replaceChildren(b); say(obs.takeRecords().length);"
        ),
        "1,1,0"
    );
}

#[test]
fn inserted_inline_script_from_the_host_obeys_the_sandbox_at_the_checkpoint() {
    for sandbox in [false, true] {
        on_page(|vm| {
            let parent = page_entity(vm, "document.body");
            let script = page_entity(
                vm,
                "const s = document.createElement('script'); s.textContent = 'say(1)'; s",
            );
            let host = vm.host_data().unwrap();
            if sandbox {
                host.set_sandbox_flags(elidex_plugin::SandboxingFlagSet::all_represented());
            }
            assert!(host.dom().append_child(parent, script));
            assert!(vm.host_data().unwrap().insertions.pending_since(0));
            vm.inner.settle_tasks_and_reactions();
            assert!(!vm.host_data().unwrap().insertions.pending_since(0));
            assert_eq!(read(vm, "log.join()"), if sandbox { "" } else { "1" });
        });
    }
}

#[test]
fn inserted_inline_script_refused_at_entry_preserves_result_and_reactions() {
    on_page(|vm| {
        vm.eval("globalThis.s = document.createElement('script'); s.textContent = 'say(1)'; globalThis.p = document.body;").unwrap();
        // Outer evaluation, the native, then the nested script.
        let armed = inject(InjectAt::Entry(EntryKind::Call, 3));
        let got = read(vm, "__insert(p, s, y).marker");
        assert!(armed.fired());
        drop(armed);
        assert_eq!(got, "kept");
        assert_eq!(
            read(vm, "log.join() + ':' + document.currentScript"),
            "y.in:null"
        );
        assert_nothing_pending(vm, "y");
    });
}

#[test]
fn inserted_inline_script_list_is_not_read_by_a_native_without_changes() {
    on_page(|vm| {
        let before = VmInner::insertion_reads();
        vm.eval("x.getAttribute('b'); x.hasAttribute('b'); [1, 2].map(String)")
            .unwrap();
        assert_eq!(VmInner::insertion_reads(), before);
        vm.eval("document.body.append(y)").unwrap();
        assert_eq!(VmInner::insertion_reads(), before + 1);
    });
}

mod inserted;
