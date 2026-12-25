//! Named reads that repeat at one place in the code, on objects that left the
//! shared shapes. Each read runs at least twice before the object changes, so
//! what follows starts from a filled inline cache (VM-defined).

use super::super::ic::{ICHolder, LayoutId, PropertyIC};
use super::super::value::{JsValue, NativeContext, ObjectId, PropertyStorage, VmError};
use super::super::Vm;
use super::assert_eval_string;
use crate::bytecode::compiled::FunctionName;

/// `dict` returns an object with `props` whose storage is a dictionary: a
/// deletion takes it out of the shared shapes. `twice` fills the cache.
const HELPERS: &str = "
    globalThis.dict = (props, proto = Object.prototype) => {
        const o = Object.create(proto);
        o.dropped = 0;
        for (const k of Object.keys(props)) o[k] = props[k];
        delete o.dropped;
        return o;
    };
    globalThis.twice = (read, ...args) => { read(...args); return read(...args); };
    globalThis.thrown = (f) => {
        try { return 'value ' + f(); } catch (e) { return e.name; }
    };
";

fn native_collect(
    ctx: &mut NativeContext<'_>,
    _this: JsValue,
    _args: &[JsValue],
) -> Result<JsValue, VmError> {
    ctx.vm.collect_garbage();
    Ok(JsValue::Undefined)
}

pub(super) fn vm() -> Vm {
    let mut vm = Vm::new();
    let collect = vm.inner.create_native_function("collect", native_collect);
    vm.set_global("collect", JsValue::Object(collect));
    vm.eval(HELPERS).unwrap();
    vm
}

fn check(source: &str, expected: &str) {
    assert_eval_string(&mut vm(), source, expected);
}

// ── What is cached ────────────────────────────────────────

/// The caches of the function named `name`.
pub(super) fn caches(vm: &Vm, name: &str) -> Vec<Option<PropertyIC>> {
    let functions = &vm.inner.compiled_functions;
    let mut found = functions.iter().filter(
        |f| matches!(f.name, FunctionName::Interned(id) if vm.inner.strings.get_utf8(id) == name),
    );
    found
        .next()
        .expect("a function of this name")
        .ic_slots
        .clone()
}

fn object(vm: &mut Vm, source: &str) -> ObjectId {
    match vm.eval(source).unwrap() {
        JsValue::Object(id) => id,
        other => panic!("{source} is {other:?}"),
    }
}

/// The layout number of a dictionary, which must have one.
pub(super) fn layout_number(vm: &mut Vm, source: &str) -> u64 {
    let id = object(vm, source);
    let storage = &vm.inner.get_object(id).storage;
    let number =
        (1..vm.inner.next_dictionary_layout).find(|n| storage.has_layout(LayoutId::Dictionary(*n)));
    number.unwrap_or_else(|| panic!("{source} has no layout number"))
}

#[test]
fn reads_of_dictionaries_fill_the_cache() {
    let mut vm = vm();
    vm.eval(
        "function own(o) { return o.x; }
         function inherited(o) { return o.x; }
         function deep(o) { return o.x; }
         function identifier() { return seen; }
         function scope() { return onScope; }
         globalThis.readScope = () => { twice(identifier); twice(scope); };
         globalThis.seen = 1;
         Object.getPrototypeOf(globalThis).onScope = 2;
         globalThis.a = dict({x: 1});
         globalThis.b = dict({x: 1});
         globalThis.p = dict({x: 1});
         globalThis.c = dict({y: 1}, p);
         globalThis.d = dict({y: 1}, c);
         twice(own, a); twice(inherited, c); twice(deep, d);
         own(b);",
    )
    .unwrap();

    let b = layout_number(&mut vm, "b");
    assert_ne!(layout_number(&mut vm, "a"), b);
    let own = caches(&vm, "own")[0].clone().unwrap();
    assert_eq!(own.receiver_layout, LayoutId::Dictionary(b));
    assert!(matches!(own.holder, ICHolder::Own));

    let c = layout_number(&mut vm, "c");
    let p = layout_number(&mut vm, "p");
    let p_id = object(&mut vm, "p");
    let inherited = caches(&vm, "inherited")[0].clone().unwrap();
    assert_eq!(inherited.receiver_layout, LayoutId::Dictionary(c));
    assert!(
        matches!(inherited.holder, ICHolder::Proto { proto_layout, proto_id }
            if proto_layout == LayoutId::Dictionary(p) && proto_id == p_id)
    );
    assert!(caches(&vm, "deep")[0].is_none());

    vm.eval("readScope(); readScope();").unwrap();
    let global = LayoutId::Dictionary(layout_number(&mut vm, "globalThis"));
    let identifier = caches(&vm, "identifier")[0].clone().unwrap();
    assert_eq!(identifier.receiver_layout, global);
    assert!(matches!(identifier.holder, ICHolder::Own));
    let scope = caches(&vm, "scope")[0].clone().unwrap();
    assert_eq!(scope.receiver_layout, global);
    assert!(matches!(scope.holder, ICHolder::Proto { .. }));
}

#[test]
fn writes_to_dictionaries_leave_the_cache_empty() {
    let mut vm = vm();
    vm.eval(
        "function write(o) { o.x = 2; }
         function add(o) { o.x += 1; }
         function and(o) { o.x &&= 3; }
         globalThis.a = dict({x: 1});
         twice((o) => o.x, a); twice(write, a); twice(add, a); twice(and, a);",
    )
    .unwrap();
    assert!(caches(&vm, "write")[0].is_none());
    for name in ["add", "and"] {
        let filled: Vec<bool> = caches(&vm, name).iter().map(Option::is_some).collect();
        assert_eq!(filled, [true, false], "{name}: the read and the write");
    }
}

/// Numbers go up and are not used again, also when the dictionary is garbage.
#[test]
fn layout_numbers_are_not_used_again() {
    let mut vm = vm();
    let mut last = 0;
    for change in [
        "globalThis.o = dict({a: 1, b: 2, x: 3, y: 4, z: 5})",
        "o.added = 1",
        "delete o.x",
        "delete o.a; delete o.b",
        "globalThis.o = null; collect(); globalThis.o = dict({x: 1})",
    ] {
        vm.eval(&format!("{change}; twice((o) => o.y, dict({{y: 1}}));"))
            .unwrap();
        let id = object(&mut vm, "o");
        assert!(matches!(
            vm.inner.get_object(id).storage,
            PropertyStorage::Dictionary(_)
        ));
        vm.eval("o.k = 1; o.k = 2; twice((o) => o.k, o);").unwrap();
        let number = layout_number(&mut vm, "o");
        assert!(number > last, "{change}: {number} after {last}");
        last = number;
        vm.eval("o.k = 3; Object.defineProperty(o, 'k', {enumerable: false}); o.k;")
            .unwrap();
        assert_eq!(layout_number(&mut vm, "o"), number, "{change}");
        vm.eval("delete o.k").unwrap();
    }
}

// ── The property changes in place ─────────────────────────

const REDEFINITIONS: &str = "
    out.push(twice(read));
    target.x = 2;
    out.push(twice(read));
    Object.defineProperty(target, 'x', {configurable: true, get() { return 'got' + this.y; }});
    out.push(twice(read));
    target.y = 8;
    out.push(twice(read));
    Object.defineProperty(target, 'x', {get: undefined, set() {}});
    out.push(String(twice(read)));
    Object.defineProperty(target, 'x', {value: 3, writable: true});
    out.push(twice(read));
    Object.defineProperty(target, 'x', {writable: false, enumerable: false});
    out.push(twice(read));
    Object.defineProperty(target, 'x', {value: 4});
    out.push(twice(read));
    out.join()";
const REDEFINED: &str = "1,2,got7,got8,undefined,3,3,4";

#[test]
fn an_own_property_changes_value_kind_and_attributes() {
    check(
        &format!(
            "const target = dict({{y: 7, x: 1}}), out = [], read = () => target.x;
             {REDEFINITIONS}"
        ),
        REDEFINED,
    );
}

#[test]
fn a_property_of_the_prototype_changes_value_kind_and_attributes() {
    for receiver in ["dict({a: 0}, target)", "Object.create(target)"] {
        check(
            &format!(
                "const target = dict({{y: 7, x: 1}}), o = {receiver}, out = [], read = () => o.x;
                 {REDEFINITIONS}"
            ),
            REDEFINED,
        );
    }
}

#[test]
fn a_global_changes_value_kind_and_attributes() {
    for target in ["globalThis", "Object.getPrototypeOf(globalThis)"] {
        check(
            &format!(
                "const target = {target}, out = [], read = () => x;
                 target.y = 7; target.x = 1;
                 {REDEFINITIONS}"
            ),
            REDEFINED,
        );
    }
}

// ── Names come and go ─────────────────────────────────────

#[test]
fn a_deleted_property_uncovers_the_prototype() {
    check(
        "const out = [];
         for (const proto of [{x: 'p'}, dict({q: 0, x: 'p'}), {}, null]) {
             const read = (o) => o.x;
             const o = dict({a: 0, x: 1, b: 2, c: 3, d: 4}, proto);
             out.push(twice(read, o));
             delete o.x;
             out.push(String(twice(read, o)));
         }
         out.join()",
        "1,p,1,p,1,undefined,1,undefined",
    );
}

#[test]
fn a_deleted_global_uncovers_the_prototype_or_throws() {
    check(
        "const proto = Object.getPrototypeOf(globalThis), out = [], read = () => x;
         globalThis.x = 1;
         out.push(twice(read));
         delete globalThis.x;
         out.push(thrown(read), thrown(read));
         proto.x = 'p';
         out.push(twice(read));
         globalThis.x = 2;
         out.push(twice(read));
         delete globalThis.x;
         out.push(twice(read));
         delete proto.x;
         out.push(thrown(read), thrown(read));
         out.join()",
        "1,ReferenceError,ReferenceError,p,2,p,ReferenceError,ReferenceError",
    );
}

/// Deleting `x` and adding it again moves it to the end. Deleting half of the
/// properties moves the ones that stay.
#[test]
fn reads_follow_a_property_that_moves() {
    for holder in ["o", "Object.getPrototypeOf(o)"] {
        check(
            &format!(
                "const names = {{a: 1, b: 2, c: 3, x: 4, d: 5, e: 6, f: 7, g: 8}};
                 const o = {holder_is_own} ? dict(names) : dict({{own: 0}}, dict(names));
                 const holder = {holder}, out = [];
                 const x = () => o.x, e = () => o.e, g = () => o.g;
                 out.push(twice(x), twice(e), twice(g));
                 delete holder.x; holder.x = 40;
                 out.push(twice(x), twice(e), twice(g));
                 delete holder.a; delete holder.b; delete holder.c; delete holder.d;
                 out.push(twice(x), twice(e), twice(g));
                 holder.a = 10;
                 out.push(x(), e(), g(), holder.a);
                 delete holder.e; delete holder.f; delete holder.g;
                 out.push(x(), String(e()), String(g()));
                 out.join()",
                holder_is_own = holder == "o",
            ),
            "4,6,8,40,6,8,40,6,8,40,6,8,10,40,undefined,undefined",
        );
    }
}

#[test]
fn an_own_property_covers_the_prototype_and_uncovers_it() {
    check(
        "const out = [];
         for (const proto of [{x: 'p'}, dict({q: 0, x: 'p'})]) {
             const o = dict({a: 0}, proto), read = () => o.x;
             out.push(twice(read));
             o.x = 1;
             out.push(twice(read));
             delete o.x;
             out.push(twice(read));
             o.other = 1;
             out.push(twice(read));
         }
         out.join()",
        "p,1,p,p,p,1,p,p",
    );
}

// ── The prototype changes ─────────────────────────────────

/// `one` and `two` share a shape, and the receiver's own properties stay as
/// they are, so only the identity of the prototype tells the reads apart.
#[test]
fn a_replaced_prototype_is_not_read() {
    check(
        "const one = {x: 1}, two = {x: 2}, out = [];
         const o = dict({a: 0}, one), read = () => o.x;
         out.push(twice(read));
         for (const proto of [two, dict({q: 0, x: 3}), dict({x: 4}), {q: 0}, null, one]) {
             Object.setPrototypeOf(o, proto);
             out.push(String(twice(read)));
         }
         out.join()",
        "1,2,3,4,undefined,undefined,1",
    );
}

#[test]
fn the_prototype_gains_loses_and_changes_properties() {
    check(
        "const out = [];
         for (const proto of [{a: 'a', x: 1, b: 'b'}, dict({a: 'a', x: 1, b: 'b'})]) {
             const o = dict({own: 0}, proto), read = () => o.x;
             out.push(twice(read));
             proto.x = 2;
             out.push(twice(read));
             proto.c = 'c';
             out.push(twice(read));
             delete proto.x;
             out.push(String(twice(read)));
             delete proto.a;
             proto.d = 'd';
             out.push(String(twice(read)));
             proto.x = 3;
             out.push(twice(read));
         }
         out.join()",
        "1,2,2,undefined,undefined,3,1,2,2,undefined,undefined,3",
    );
}

/// `x` is two levels up; a property that appears between must win.
#[test]
fn a_name_appears_on_a_nearer_prototype() {
    check(
        "const far = dict({x: 'far'}), near = dict({n: 0}, far), o = dict({a: 0}, near);
         const read = () => o.x, out = [];
         out.push(twice(read));
         near.x = 'near';
         out.push(twice(read));
         delete near.x;
         out.push(twice(read));
         out.join()",
        "far,near,far",
    );
}

// ── Several objects at one place ──────────────────────────

#[test]
fn objects_with_different_layouts_share_a_read() {
    check(
        "const read = (o) => o.x, out = [];
         const objects = [dict({a: 'a', x: 1}), dict({x: 2, a: 'a'}), {a: 'a', x: 3},
             dict({x: 'covered'}, dict({q: 0, x: 4})), {x: 5}, dict({a: 'a'}, {x: 6}),
             dict({a: 'a'}, dict({x: 7, q: 0})), dict({b: 'b', c: 'c'})];
         delete objects[3].x;
         for (let round = 0; round < 3; round++) {
             for (const o of objects) out.push(String(twice(read, o)));
         }
         out.join()",
        "1,2,3,4,5,6,7,undefined,1,2,3,4,5,6,7,undefined,1,2,3,4,5,6,7,undefined",
    );
}

/// A cached position is 16 bits wide. A property behind it is read all the
/// same, and does not let one of the prototype through.
#[test]
fn a_property_beyond_the_cached_positions_is_read() {
    check(
        "const o = dict({}, {last: 'covered'});
         for (let i = 0; i < 65536; i++) o['k' + i] = i;
         o.last = 'own';
         const last = () => o.last, edge = () => o.k65535, first = () => o.k0;
         [twice(last), twice(edge), twice(first), twice(last)].join()",
        "own,65535,0,own",
    );
}

#[test]
fn an_array_keeps_its_length_and_elements_apart() {
    check(
        "const a = [5, 6]; a.dropped = 0; a.x = 1; delete a.dropped;
         const plain = dict({length: 'l', x: 2});
         const length = (o) => o.length, x = (o) => o.x, out = [];
         for (const o of [plain, a, plain, a]) out.push(twice(length, o), twice(x, o));
         a.push(7);
         out.push(length(a), x(a));
         const heir = Object.create(a);
         out.push(twice(length, heir), twice(x, heir));
         a.push(8);
         out.push(length(heir));
         out.join()",
        "l,2,2,1,l,2,2,1,3,1,3,1,4",
    );
}

#[test]
fn an_element_covers_what_the_prototype_has_at_its_index() {
    check(
        "const a = Object.setPrototypeOf([, 1], {0: 'inherited'});
         const first = ({0: v}) => v, out = [twice(first, a)];
         a[0] = 'own';
         out.push(twice(first, a));
         delete a[0];
         out.push(twice(first, a));
         out.join()",
        "inherited,own,inherited",
    );
}

// ── Getters and writes ────────────────────────────────────

#[test]
fn a_getter_changes_the_receiver() {
    check(
        "let n = 0;
         const o = dict({a: 'a', b: 'b'}), read = () => o.x, out = [];
         const define = () => Object.defineProperty(o, 'x', {configurable: true, get() {
             n++;
             if (n % 3 === 0) { delete this.x; this.x = 'data' + n; }
             else { this['k' + n] = n; delete this.a; }
             return n;
         }});
         define();
         out.push(read(), read(), read(), read(), read());
         delete o.x; define();
         out.push(read(), read(), read(), read());
         out.join()",
        "1,2,3,data3,data3,4,5,6,data6",
    );
}

#[test]
fn a_getter_of_the_prototype_covers_itself() {
    check(
        "const proto = dict({a: 0});
         Object.defineProperty(proto, 'x', {configurable: true, get() {
             Object.defineProperty(this, 'x', {configurable: true, value: 'own'});
             return 'got';
         }});
         const o = dict({b: 0}, proto), read = () => o.x, out = [];
         out.push(read(), read(), read());
         delete o.x;
         out.push(read(), read());
         out.join()",
        "got,own,own,got,own",
    );
}

/// A compound assignment reads and writes in one place. The read is cached;
/// the write still finds out that the property cannot be written.
#[test]
fn a_cached_read_does_not_let_a_write_through() {
    check(
        "const o = dict({a: 0, x: 1}), add = () => { o.x += 1; return o.x; }, out = [];
         const calls = [];
         out.push(twice(add));
         Object.defineProperty(o, 'x', {writable: false});
         out.push(thrown(add), thrown(add), o.x);
         Object.defineProperty(o, 'x', {get() { return 5; }, set(v) { calls.push(v); }});
         out.push(twice(add), calls.join('/'));
         Object.defineProperty(o, 'x', {set: undefined});
         out.push(thrown(add), thrown(add), o.x);
         const heir = dict({b: 0}, dict({x: 1})), addTo = () => { heir.x += 1; return heir.x; };
         out.push(twice(addTo), Object.getPrototypeOf(heir).x);
         out.join()",
        "3,TypeError,TypeError,3,5,6/6,TypeError,TypeError,5,3,1",
    );
}

#[test]
fn a_cached_read_does_not_let_a_logical_assignment_through() {
    check(
        "const o = dict({a: 0, x: 1}), and = () => { o.x &&= 7; return o.x; }, out = [];
         const calls = [];
         out.push(twice(and));
         Object.defineProperty(o, 'x', {writable: false});
         out.push(thrown(and), thrown(and), o.x);
         Object.defineProperty(o, 'x', {get() { return 5; }, set(v) { calls.push(v); }});
         out.push(twice(and), calls.join('/'));
         Object.defineProperty(o, 'x', {set: undefined});
         out.push(thrown(and), thrown(and), o.x);
         const heir = dict({b: 0}, dict({x: 1})), andTo = () => { heir.x &&= 2; return heir.x; };
         out.push(twice(andTo), Object.getPrototypeOf(heir).x);
         out.join()",
        "7,TypeError,TypeError,7,5,7/7,TypeError,TypeError,5,2,1",
    );
}

// ── Collection ────────────────────────────────────────────

/// The receiver and the prototype of every round are garbage in the next, and
/// new objects take their places in the object table.
#[test]
fn a_collected_object_does_not_answer_for_a_new_one() {
    check(
        "const read = (o) => o.x, out = [];
         for (let round = 0; round < 40; round++) {
             const props = {};
             for (let i = 0; i < round % 4; i++) props['k' + i] = 'other';
             props.x = round;
             props.z = 'other';
             const o = round % 2 ? dict(props) : dict({a: 'other'}, dict(props));
             if (twice(read, o) !== round) out.push(round);
             collect();
             if (twice(read, o) !== round) out.push('collected ' + round);
         }
         out.join() + '.'",
        ".",
    );
}

// ── Scopes ────────────────────────────────────────────────

/// `setTimeout` is on the prototype of a worker's global object.
#[cfg(feature = "engine")]
#[test]
fn a_worker_reads_the_members_of_its_scope() {
    use super::tests_worker::{with_worker_vm, WORKER_URL};
    with_worker_vm("", WORKER_URL, true, |vm| {
        vm.eval(HELPERS).unwrap();
        assert_eval_string(
            vm,
            "const proto = Object.getPrototypeOf(globalThis), original = proto.setTimeout;
             const read = () => setTimeout, out = [];
             out.push(Object.keys(globalThis).includes('setTimeout'), twice(read) === original);
             globalThis.setTimeout = 1;
             out.push(twice(read));
             delete globalThis.setTimeout;
             out.push(twice(read) === original);
             proto.setTimeout = 2;
             out.push(twice(read));
             delete proto.setTimeout;
             out.push(thrown(read), thrown(read));
             proto.setTimeout = original;
             out.push(twice(read) === original);
             out.join()",
            "false,true,1,true,2,ReferenceError,ReferenceError,true",
        );
    });
}

/// Binding another document writes the global property that the reads cached.
#[cfg(feature = "engine")]
#[test]
fn reads_see_what_binding_again_changes() {
    use super::super::test_helpers::bind_vm;
    use elidex_ecs::EcsDom;
    use elidex_script_session::SessionCore;

    let mut vm = vm();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let documents = [dom.create_document_root(), dom.create_document_root()];
    vm.eval(
        "globalThis.reads = [() => document, () => window.document, () => own, () => window.own,
             () => innerWidth, () => window.innerWidth];
         globalThis.own = 1;
         globalThis.seen = [];",
    )
    .unwrap();
    for document in documents {
        #[allow(unsafe_code)]
        unsafe {
            bind_vm(&mut vm, &mut session, &mut dom, document);
        }
        vm.eval("seen.push(reads.map((read) => twice(read))); own++;")
            .unwrap();
        vm.unbind();
    }
    assert_eval_string(
        &mut vm,
        "const [first, second] = seen;
         [first[0] === first[1], second[0] === second[1], first[0] === second[0],
             first.slice(2), second.slice(2), own].join()",
        "true,true,false,1,1,1024,1024,2,2,1024,1024,3",
    );
}
