//! Writes, `++` and `--` of a global name that repeat at one place in the code.
//! `set`, `inc` and `dec` run twice before the global object changes, so what
//! follows starts from filled inline caches (VM-defined).

use super::super::ic::{ICHolder, LayoutId};
use super::super::value::{JsValue, PropertyStorage};
use super::super::Vm;
use super::tests_read_cache::{caches, layout_number, vm};
use super::{assert_eval_number, assert_eval_string};

/// `x` is a deletable property between two others. `attempt` runs the three
/// places in turn and tells what became of each.
const PLACES: &str = "'use strict';
    globalThis.before = 'before'; globalThis.x = 0; globalThis.after = 'after';
    globalThis.read = () => x;
    globalThis.set = (v) => { x = v; };
    globalThis.inc = () => x++;
    globalThis.dec = () => --x;
    globalThis.fill = () => { twice(read); twice(set, 5); twice(inc); twice(dec); };
    globalThis.places = [() => set(1), inc, dec];
    globalThis.attempt = () => places.map(thrown).join();
    globalThis.beside = () => before + ' ' + after;
    fill();";

const ALL_WRITTEN: &str = "value undefined,value 1,value 1";
const ALL_REFUSED: &str = "TypeError,TypeError,TypeError";
const ALL_UNRESOLVED: &str = "ReferenceError,ReferenceError,ReferenceError";

fn filled_vm() -> Vm {
    let mut vm = vm();
    vm.eval(PLACES).unwrap();
    vm
}

/// `source` without its directive, for the twins of the tests of strict code.
#[cfg(all(feature = "engine", feature = "compat-webapi"))]
fn not_strict(source: &str) -> &str {
    source.strip_prefix("'use strict';").expect("a directive")
}

/// [`check`] with no directive anywhere.
#[cfg(all(feature = "engine", feature = "compat-webapi"))]
fn check_not_strict(source: &str, expected: &str) {
    let mut vm = vm();
    vm.eval(not_strict(PLACES)).unwrap();
    assert_eval_string(&mut vm, source, expected);
}

/// What [`PLACES`] tells without the directive when the property refuses the
/// write: only the plain `=` is silent.
#[cfg(all(feature = "engine", feature = "compat-webapi"))]
const PLAIN_SILENT: &str = "value undefined,TypeError,TypeError";

fn check(source: &str, expected: &str) {
    assert_eval_string(
        &mut filled_vm(),
        &format!("'use strict'; {source}"),
        expected,
    );
}

/// The own cached position of each place in `names`. It is the last cache of
/// the function: an assignment has one more before it, for its left side.
fn cached(vm: &Vm, names: [&str; 3]) -> Vec<Option<(LayoutId, u16)>> {
    let place = |name| {
        let cache = caches(vm, name).last().expect(name).clone()?;
        assert!(matches!(cache.holder, ICHolder::Own), "{name}");
        Some((cache.receiver_layout, cache.slot))
    };
    names.map(place).to_vec()
}

// ── What is cached ────────────────────────────────────────

const NAMED: &str = "'use strict';
    function write(v) { x = v; } function up() { return x++; } function down() { return --x; }
    function look() { return x; }
    globalThis.x = 0; look();";

#[test]
fn a_write_and_an_update_fill_the_cache() {
    let mut vm = vm();
    vm.eval(NAMED).unwrap();
    let names = ["write", "up", "down"];
    assert_eq!(cached(&vm, names), [None, None, None]);
    vm.eval("'use strict'; write(1); up(); down();").unwrap();
    let layout = LayoutId::Dictionary(layout_number(&mut vm, "globalThis"));
    let read = caches(&vm, "look")[0].clone().unwrap();
    assert_eq!(read.receiver_layout, layout);
    assert_eq!(cached(&vm, names), [Some((layout, read.slot)); 3]);
}

/// A new value is not a new layout: the caches that were filled before the
/// writes are the ones that answer after them, and nobody took a new number.
#[test]
fn a_new_value_keeps_the_layout() {
    let mut vm = vm();
    vm.eval(NAMED).unwrap();
    vm.eval("'use strict'; write(1); up(); down(); look();")
        .unwrap();
    let layout = layout_number(&mut vm, "globalThis");
    let (places, next) = (
        cached(&vm, ["write", "up", "look"]),
        vm.inner.next_dictionary_layout,
    );
    vm.eval(
        "'use strict'; for (const v of [1, 'text', {}, null, 2n, 7]) { write(v); look(); }
         up(); down(); up(); look();",
    )
    .unwrap();
    assert_eval_number(&mut vm, "'use strict'; x", 8.0);
    assert_eq!(layout_number(&mut vm, "globalThis"), layout);
    assert_eq!(vm.inner.next_dictionary_layout, next);
    assert_eq!(cached(&vm, ["write", "up", "look"]), places);
}

/// Writes and updates of `x` while it is an accessor, with a getter or without,
/// own or inherited.
const ELSEWHERE: &str = "'use strict'; delete globalThis.x;
    const accessor = { get() { return 1; }, set() {}, configurable: true };
    const setterOnly = { set() {}, configurable: true };
    for (const target of [globalThis, Object.getPrototypeOf(globalThis)]) {
        for (const descriptor of [accessor, setterOnly]) {
            Object.defineProperty(target, 'x', descriptor);
            write(1); write(2); up(); up(); down(); down();
            delete target.x;
        }
    }";

/// An accessor and an inherited property are not places to write to.
#[test]
fn a_write_that_ends_elsewhere_leaves_the_cache_empty() {
    let mut vm = vm();
    vm.eval(NAMED).unwrap();
    vm.eval(ELSEWHERE).unwrap();
    assert_eq!(cached(&vm, ["write", "up", "down"]), [None, None, None]);
}

/// The twin without the directive.
#[cfg(all(feature = "engine", feature = "compat-webapi"))]
#[test]
fn a_write_that_ends_elsewhere_leaves_the_cache_empty_without_the_directive() {
    let mut vm = vm();
    vm.eval(not_strict(NAMED)).unwrap();
    vm.eval(not_strict(ELSEWHERE)).unwrap();
    assert_eq!(cached(&vm, ["write", "up", "down"]), [None, None, None]);
}

/// The value of an assignment is the right side's, whatever its setter does to
/// the heap.
#[test]
fn a_setter_that_collects_leaves_the_value_of_the_assignment() {
    const SOURCE: &str = "'use strict';
        Object.defineProperty(globalThis, 'x', { configurable: true,
            set(v) { v = null; collect(); globalThis.other = { tag: 0 }; } });
        String((x = { tag: 7 }).tag)";
    assert_eval_string(&mut vm(), SOURCE, "7");
    #[cfg(all(feature = "engine", feature = "compat-webapi"))]
    assert_eval_string(&mut vm(), not_strict(SOURCE), "7");
}

/// The global object starts with a shape and leaves it when it has changed
/// often. Both are written in place.
#[test]
fn a_global_object_with_a_shape_is_written_in_place() {
    let mut vm = vm();
    vm.eval(&format!("{NAMED} globalThis.log = [];")).unwrap();
    let source =
        "'use strict'; ({ before: 'b', x: 1, after: 'a', write, up, down, look, log, thrown, twice,
        define: Object.defineProperty })";
    let Ok(JsValue::Object(small)) = vm.eval(source) else {
        panic!("an object")
    };
    let shape = |vm: &Vm| match vm.inner.get_object(small).storage {
        PropertyStorage::Shaped { shape, .. } => LayoutId::Shape(shape),
        PropertyStorage::Dictionary(_) => panic!("a dictionary"),
    };
    let large = std::mem::replace(&mut vm.inner.global_object, small);
    vm.eval("'use strict'; write(3); up(); down(); write(5);")
        .unwrap();
    assert_eq!(
        cached(&vm, ["write", "up", "down"]),
        [Some((shape(&vm), 1)); 3]
    );
    vm.eval(
        "'use strict'; log.push(up(), look(), down(), look());
         write(8);
         log.push(look(), before, after);
         define(this, 'x', { writable: false });
         // The first refusal records the new shape; the second starts from it.
         log.push(...[() => write(1), up, down].map((f) => twice(thrown, f)), look());
         define(this, 'x', { get: () => 40, set: (v) => { log.push('set ' + v); } });
         write(1);
         log.push(up(), down());
         define(this, 'x', { value: 6, writable: true });
         write(7);
         log.push(up(), look(), before, after);",
    )
    .unwrap();
    shape(&vm);
    vm.inner.global_object = large;
    assert_eval_string(
        &mut vm,
        "'use strict'; log.join()",
        "5,6,5,5,8,b,a,TypeError,TypeError,TypeError,8,set 1,set 41,set 39,40,39,7,8,b,a",
    );
}

/// The twin without the directive: the refused plain `=` is silent.
#[cfg(all(feature = "engine", feature = "compat-webapi"))]
#[test]
fn a_global_object_with_a_shape_is_written_in_place_without_the_directive() {
    let mut vm = vm();
    vm.eval(&format!("{} globalThis.log = [];", not_strict(NAMED)))
        .unwrap();
    let source = "({ before: 'b', x: 1, after: 'a', write, up, down, look, log, thrown, twice,
        define: Object.defineProperty })";
    let Ok(JsValue::Object(small)) = vm.eval(source) else {
        panic!("an object")
    };
    let shape = |vm: &Vm| match vm.inner.get_object(small).storage {
        PropertyStorage::Shaped { shape, .. } => LayoutId::Shape(shape),
        PropertyStorage::Dictionary(_) => panic!("a dictionary"),
    };
    let large = std::mem::replace(&mut vm.inner.global_object, small);
    vm.eval("write(3); up(); down(); write(5);").unwrap();
    assert_eq!(
        cached(&vm, ["write", "up", "down"]),
        [Some((shape(&vm), 1)); 3]
    );
    vm.eval(
        "'use strict'; log.push(up(), look(), down(), look());
         write(8);
         log.push(look(), before, after);
         define(this, 'x', { writable: false });
         // The first refusal records the new shape; the second starts from it.
         log.push(...[() => write(1), up, down].map((f) => twice(thrown, f)), look());
         define(this, 'x', { get: () => 40, set: (v) => { log.push('set ' + v); } });
         write(1);
         log.push(up(), down());
         define(this, 'x', { value: 6, writable: true });
         write(7);
         log.push(up(), look(), before, after);",
    )
    .unwrap();
    shape(&vm);
    vm.inner.global_object = large;
    assert_eval_string(
        &mut vm,
        "log.join()",
        "5,6,5,5,8,b,a,value undefined,TypeError,TypeError,8,set 1,set 41,set 39,40,39,7,8,b,a",
    );
}

// ── The property changes in place ─────────────────────────

/// The layout of a dictionary stays when only attributes change.
#[test]
fn a_read_only_global_refuses_cached_writes() {
    check(
        "const out = [], define = (d) => Object.defineProperty(globalThis, 'x', d);
         define({ writable: false });
         out.push(attempt(), x);
         define({ writable: true });
         out.push(attempt(), x);
         Object.freeze(globalThis);
         out.push(attempt(), x, beside());
         out.join()",
        &format!("{ALL_REFUSED},5,{ALL_WRITTEN},1,{ALL_REFUSED},1,before after"),
    );
}

/// The twin without the directive.
#[cfg(all(feature = "engine", feature = "compat-webapi"))]
#[test]
fn a_read_only_global_takes_no_cached_write_without_the_directive() {
    check_not_strict(
        "const out = [], define = (d) => Object.defineProperty(globalThis, 'x', d);
         define({ writable: false });
         out.push(attempt(), x);
         define({ writable: true });
         out.push(attempt(), x);
         Object.freeze(globalThis);
         out.push(attempt(), x, beside());
         out.join()",
        &format!("{PLAIN_SILENT},5,{ALL_WRITTEN},1,{PLAIN_SILENT},1,before after"),
    );
}

#[test]
fn a_global_becomes_an_accessor_and_data_again() {
    check(
        "const out = [], define = (d) => Object.defineProperty(globalThis, 'x', d);
         define({ get: () => 40, set: (v) => { out.push('set ' + v); } });
         out.push(attempt());
         out.push(attempt());
         define({ set: undefined });
         out.push(attempt(), x);
         define({ value: 3, writable: true });
         out.push(attempt(), x, beside());
         out.join()",
        &format!(
            "set 1,set 41,set 39,value undefined,value 40,value 39,\
             set 1,set 41,set 39,value undefined,value 40,value 39,\
             {ALL_REFUSED},40,{ALL_WRITTEN},1,before after"
        ),
    );
}

/// The twin without the directive.
#[cfg(all(feature = "engine", feature = "compat-webapi"))]
#[test]
fn a_global_becomes_an_accessor_and_data_again_without_the_directive() {
    check_not_strict(
        "const out = [], define = (d) => Object.defineProperty(globalThis, 'x', d);
         define({ get: () => 40, set: (v) => { out.push('set ' + v); } });
         out.push(attempt());
         out.push(attempt());
         define({ set: undefined });
         out.push(attempt(), x);
         define({ value: 3, writable: true });
         out.push(attempt(), x, beside());
         out.join()",
        &format!(
            "set 1,set 41,set 39,value undefined,value 40,value 39,\
             set 1,set 41,set 39,value undefined,value 40,value 39,\
             {PLAIN_SILENT},40,{ALL_WRITTEN},1,before after"
        ),
    );
}

// ── Names come and go ─────────────────────────────────────

#[test]
fn a_deleted_global_is_not_written() {
    check(
        "const out = [];
         delete globalThis.x;
         out.push(attempt(), 'x' in globalThis);
         globalThis.x = 9;
         out.push(attempt(), x, beside());
         for (const place of places) {
             fill();
             delete globalThis.x;
             globalThis.y = 'y';
             globalThis.x = 9;
             place();
             out.push(x, y, beside());
             delete globalThis.y;
         }
         out.join()",
        &format!(
            "{ALL_UNRESOLVED},false,{ALL_WRITTEN},1,before after,\
             1,y,before after,10,y,before after,8,y,before after"
        ),
    );
}

/// The twin without the directive: the first place makes the property, which
/// the updates then find.
#[cfg(all(feature = "engine", feature = "compat-webapi"))]
#[test]
fn a_deleted_global_is_made_again_without_the_directive() {
    check_not_strict(
        "const out = [];
         delete globalThis.x;
         out.push(attempt(), 'x' in globalThis);
         globalThis.x = 9;
         out.push(attempt(), x, beside());
         for (const place of places) {
             fill();
             delete globalThis.x;
             globalThis.y = 'y';
             globalThis.x = 9;
             place();
             out.push(x, y, beside());
             delete globalThis.y;
         }
         out.join()",
        &format!(
            "{ALL_WRITTEN},true,{ALL_WRITTEN},1,before after,\
             1,y,before after,10,y,before after,8,y,before after"
        ),
    );
}

/// Deleting most of the properties moves the ones that stay.
#[test]
fn a_write_follows_a_global_that_moves() {
    check(
        "const out = [];
         delete globalThis.x;
         delete globalThis.after;
         for (let i = 0; i < 2000; i++) globalThis['k' + i] = i;
         globalThis.x = 0;
         globalThis.after = 'after';
         fill();
         for (let i = 0; i < 2000; i++) delete globalThis['k' + i];
         out.push(attempt(), x, beside());
         out.join()",
        &format!("{ALL_WRITTEN},1,before after"),
    );
}

/// An inherited property is not written: Set makes an own one, or refuses.
#[test]
fn a_write_to_an_inherited_name_makes_an_own_property() {
    check(
        "const out = [], proto = Object.getPrototypeOf(globalThis);
         proto.x = 20;
         for (let round = 0; round < 2; round++) {
             for (const place of places) {
                 delete globalThis.x;
                 twice(read);
                 place();
                 out.push(x, Object.prototype.hasOwnProperty.call(globalThis, 'x'), proto.x);
             }
         }
         delete globalThis.x;
         Object.defineProperty(proto, 'x', { writable: false });
         out.push(attempt(), Object.prototype.hasOwnProperty.call(globalThis, 'x'), proto.x);
         delete proto.x;
         out.join()",
        &format!(
            "1,true,20,21,true,20,19,true,20,1,true,20,21,true,20,19,true,20,\
             {ALL_REFUSED},false,20"
        ),
    );
}

/// The twin without the directive.
#[cfg(all(feature = "engine", feature = "compat-webapi"))]
#[test]
fn a_write_to_an_inherited_name_makes_an_own_property_without_the_directive() {
    check_not_strict(
        "const out = [], proto = Object.getPrototypeOf(globalThis);
         proto.x = 20;
         for (let round = 0; round < 2; round++) {
             for (const place of places) {
                 delete globalThis.x;
                 twice(read);
                 place();
                 out.push(x, Object.prototype.hasOwnProperty.call(globalThis, 'x'), proto.x);
             }
         }
         delete globalThis.x;
         Object.defineProperty(proto, 'x', { writable: false });
         out.push(attempt(), Object.prototype.hasOwnProperty.call(globalThis, 'x'), proto.x);
         delete proto.x;
         out.join()",
        &format!(
            "1,true,20,21,true,20,19,true,20,1,true,20,21,true,20,19,true,20,\
             {PLAIN_SILENT},false,20"
        ),
    );
}

/// A cached position is 16 bits wide.
#[test]
fn a_global_beyond_the_cached_positions_is_written() {
    check(
        "for (let i = 0; i < 70000; i++) globalThis['k' + i] = i;
         const last = (v) => { k69000 = v; }, up = () => k69001++;
         twice(last, 'own'); twice(up);
         const out = [k69000, k69001];
         for (let i = 0; i < 70000; i++) {
             if (globalThis['k' + i] !== i) out.push('k' + i);
         }
         out.join()",
        "own,69003,k69000,k69001",
    );
}

// ── Several scripts ───────────────────────────────────────

#[test]
fn places_of_several_scripts_share_a_global() {
    let mut vm = vm();
    for script in [
        "'use strict'; var n = 0; function put(v) { n = v; } twice(put, 1);",
        "'use strict'; function more() { return ++n; } for (var i = 0; i < 3; i++) more();",
        "'use strict'; put(10); n++; for (var i = 0; i < 3; i++) { n = n + i; more(); }",
    ] {
        vm.eval(script).unwrap();
    }
    assert_eval_number(&mut vm, "'use strict'; n", 17.0);
    assert_eval_number(&mut vm, "'use strict'; globalThis.n + i", 20.0);
    vm.eval("'use strict'; Object.defineProperty(globalThis, 'n', { writable: false });")
        .unwrap();
    assert_eval_string(
        &mut vm,
        "'use strict'; [thrown(() => put(1)), thrown(more), n].join()",
        "TypeError,TypeError,17",
    );
}

/// The twin without the directive.
#[cfg(all(feature = "engine", feature = "compat-webapi"))]
#[test]
fn places_of_several_scripts_share_a_global_without_the_directive() {
    let mut vm = vm();
    for script in [
        "var n = 0; function put(v) { n = v; } twice(put, 1);",
        "function more() { return ++n; } for (var i = 0; i < 3; i++) more();",
        "put(10); n++; for (var i = 0; i < 3; i++) { n = n + i; more(); }",
    ] {
        vm.eval(script).unwrap();
    }
    assert_eval_number(&mut vm, "n", 17.0);
    assert_eval_number(&mut vm, "globalThis.n + i", 20.0);
    vm.eval("Object.defineProperty(globalThis, 'n', { writable: false });")
        .unwrap();
    assert_eval_string(
        &mut vm,
        "[thrown(() => put(1)), thrown(more), n].join()",
        "value undefined,TypeError,17",
    );
}

/// CreateGlobalFunctionBinding (ECMA-262 §9.1.1.4.17) redefines a deletable
/// property in place: the value and the attributes change under the caches.
#[test]
fn a_later_script_declares_the_name_as_a_function() {
    for before in [
        "",
        "Object.defineProperty(globalThis, 'x', { writable: false });",
        "Object.defineProperty(globalThis, 'x',
             { get() { calls++; return 40; }, set() { calls++; } });
         twice(attempt);",
    ] {
        for (place, after) in [
            ("'use strict'; set(1)", "1"),
            ("'use strict'; inc()", "NaN"),
            ("'use strict'; dec()", "NaN"),
        ] {
            let mut vm = filled_vm();
            vm.eval(&format!(
                "'use strict'; globalThis.calls = 0; {before} globalThis.was = calls;"
            ))
            .unwrap();
            vm.eval("'use strict'; function x() { return 'called'; }")
                .unwrap();
            assert_eval_string(&mut vm, "'use strict'; x()", "called");
            vm.eval(place).unwrap();
            assert_eval_string(
                &mut vm,
                "'use strict'; const out = [String(x), calls === was, beside(),
                     thrown(() => delete globalThis.x), attempt(), x];
                 const { value, writable, enumerable, configurable } =
                     Object.getOwnPropertyDescriptor(globalThis, 'x');
                 [...out, value, writable, enumerable, configurable].join()",
                &format!("{after},true,before after,TypeError,{ALL_WRITTEN},1,1,true,true,false"),
            );
        }
    }
}

// ── ToNumeric ─────────────────────────────────────────────

/// `valueOf` runs between the read and the write (ECMA-262 §13.4.2.1), so the
/// write looks for the property again.
#[test]
fn value_of_changes_the_global_that_is_updated() {
    check(
        "const out = [], proto = Object.getPrototypeOf(globalThis);
         const define = (d) => Object.defineProperty(globalThis, 'x', d);
         const changes = [
             () => { delete globalThis.x; },
             () => { delete globalThis.x; globalThis.y = 'y'; globalThis.x = 'new'; },
             () => { define({ writable: false }); },
             () => { define({ get: () => 'got', set(v) { out.push('set ' + v); } }); },
             () => { delete globalThis.x; proto.x = 'p'; },
             () => { x = 'written'; },
         ];
         for (const change of changes) {
             for (const place of [inc, dec]) {
                 delete globalThis.x;
                 globalThis.x = 0;
                 fill();
                 set({ valueOf() { change(); return 8; }, toString: () => 'object' });
                 out.push(thrown(place), typeof x === 'undefined' ? 'gone' : String(x), beside());
                 delete proto.x;
                 delete globalThis.y;
             }
             out.push('|');
         }
         out.join(' ')",
        "ReferenceError gone before after ReferenceError gone before after | \
         value 8 9 before after value 7 7 before after | \
         TypeError object before after TypeError object before after | \
         set 9 value 8 got before after set 7 value 7 got before after | \
         value 8 9 before after value 7 7 before after | \
         value 8 9 before after value 7 7 before after |",
    );
}

#[test]
fn an_update_answers_as_without_a_cache() {
    check(
        "const out = [], show = (v) => Object.is(v, -0) ? '-0' : typeof v + ' ' + String(v);
         for (const v of [1, -0, 0.5, NaN, Infinity, 2 ** 53, 5n, '5', 'a', null, undefined, true]) {
             set(v);
             const old = inc(), up = x;
             set(v);
             out.push([show(old), show(up), show(dec()), show(x)].join('/'));
         }
         set(Symbol.iterator);
         out.push(thrown(inc), thrown(dec), x === Symbol.iterator);
         out.join()",
        "number 1/number 2/number 0/number 0,\
         -0/number 1/number -1/number -1,\
         number 0.5/number 1.5/number -0.5/number -0.5,\
         number NaN/number NaN/number NaN/number NaN,\
         number Infinity/number Infinity/number Infinity/number Infinity,\
         number 9007199254740992/number 9007199254740992/number 9007199254740991/number 9007199254740991,\
         bigint 5/bigint 6/bigint 4/bigint 4,\
         number 5/number 6/number 4/number 4,\
         number NaN/number NaN/number NaN/number NaN,\
         number 0/number 1/number -1/number -1,\
         number NaN/number NaN/number NaN/number NaN,\
         number 1/number 2/number 0/number 0,\
         TypeError,TypeError,true",
    );
}

// ── Collection ────────────────────────────────────────────

#[test]
fn a_value_written_in_place_is_kept_by_the_collector() {
    check(
        "const out = [];
         for (let round = 0; round < 3; round++) {
             set({ tag: 'kept ' + round });
             collect();
             for (let i = 0; i < 100; i++) ({ tag: 'other' });
             out.push(x.tag);
         }
         out.join()",
        "kept 0,kept 1,kept 2",
    );
}
