//! A write or an index read whose deciding property is farther up the prototype
//! chain than a walk goes (VM-defined).

use super::super::property_lookup::PROTO_CHAIN_LIMIT;
use super::tests_script_evaluation::{assert_refused, assert_true, run};
use super::Vm;

const READ_ONLY: &str = "{ value: 1 }";
const SETTER: &str = "{ set(v) { globalThis.called = true } }";

/// A VM with `chain`, the near end of [`PROTO_CHAIN_LIMIT`] prototypes made with
/// `Object.create`, the far end of which is `last`.
fn chain_vm() -> Vm {
    let mut vm = Vm::new();
    run(
        &mut vm,
        &[&format!(
            "globalThis.called = false; globalThis.last = Object.create(null);
             globalThis.chain = last;
             for (let i = 1; i < {PROTO_CHAIN_LIMIT}; i++) chain = Object.create(chain);"
        )],
    );
    vm
}

/// Put a property `key` of the kind `descriptor` one link beyond `last`, which
/// the cycle check of `setPrototypeOf` accepts.
fn put_beyond(vm: &mut Vm, key: &str, descriptor: &str) {
    run(
        vm,
        &[&format!(
            "globalThis.end = Object.create(null);
             Object.defineProperty(end, '{key}', {descriptor});
             Object.setPrototypeOf(last, end);"
        )],
    );
}

/// `write` to `target`, whose chain is `chain`, throws a RangeError; no own
/// property is made and no setter runs.
fn refuses_beyond(target: &str, setup: &str, key: &str, descriptor: &str, write: &str) {
    let mut vm = chain_vm();
    run(&mut vm, &[setup]);
    put_beyond(&mut vm, key, descriptor);
    assert_refused(&mut vm, write, "RangeError");
    assert_true(
        &mut vm,
        &format!("!Object.prototype.hasOwnProperty.call({target}, '{key}') && !called"),
    );
}

/// The chain ends at the limit, so `write` makes the own property.
fn makes_at_the_limit(target: &str, setup: &str, key: &str, write: &str) {
    let mut vm = chain_vm();
    run(&mut vm, &[setup, write]);
    assert_true(
        &mut vm,
        &format!("Object.getOwnPropertyDescriptor({target}, '{key}').value === 2"),
    );
}

const OBJECT: &str = "globalThis.obj = Object.create(chain)";

#[test]
fn a_property_write_does_not_pass_a_read_only_property_beyond_the_limit() {
    refuses_beyond("obj", OBJECT, "x", READ_ONLY, "'use strict'; obj.x = 2");
}

#[test]
fn a_property_write_does_not_pass_a_setter_beyond_the_limit() {
    refuses_beyond("obj", OBJECT, "x", SETTER, "'use strict'; obj.x = 2");
}

#[test]
fn an_index_write_does_not_pass_a_read_only_property_beyond_the_limit() {
    refuses_beyond("obj", OBJECT, "5", READ_ONLY, "'use strict'; obj[5] = 2");
}

#[test]
fn an_index_write_does_not_pass_a_setter_beyond_the_limit() {
    refuses_beyond("obj", OBJECT, "5", SETTER, "'use strict'; obj[5] = 2");
}

/// The walk of a read starts at the object itself, so `obj` is one of the
/// objects that it visits.
#[test]
fn an_index_read_does_not_answer_absent_beyond_the_limit() {
    let mut vm = chain_vm();
    run(&mut vm, &[OBJECT]);
    put_beyond(&mut vm, "5", READ_ONLY);
    assert_refused(&mut vm, "obj[5]", "RangeError");
}

#[test]
fn a_write_makes_the_own_property_on_a_chain_that_ends_at_the_limit() {
    makes_at_the_limit("obj", OBJECT, "x", "'use strict'; obj.x = 2");
    makes_at_the_limit("obj", OBJECT, "5", "'use strict'; obj[5] = 2");
}

/// The global object with the chain above it, in a VM without a page.
#[cfg(all(feature = "engine", feature = "compat-webapi"))]
mod global_object {
    use super::{makes_at_the_limit, refuses_beyond, READ_ONLY, SETTER};

    const GLOBAL: &str = "Object.setPrototypeOf(globalThis, chain)";

    #[test]
    fn a_bare_write_does_not_pass_a_read_only_property_beyond_the_limit() {
        refuses_beyond("globalThis", GLOBAL, "deepX", READ_ONLY, "deepX = 2");
    }

    #[test]
    fn a_bare_write_does_not_pass_a_setter_beyond_the_limit() {
        refuses_beyond("globalThis", GLOBAL, "deepX", SETTER, "deepX = 2");
    }

    #[test]
    fn a_bare_write_makes_the_property_on_a_chain_that_ends_at_the_limit() {
        makes_at_the_limit("globalThis", GLOBAL, "deepX", "deepX = 2");
    }
}
