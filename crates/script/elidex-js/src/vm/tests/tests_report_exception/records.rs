//! Mutation records of the embedder: each queues what the DOM algorithm of its
//! kind queues (DOM §4.2.3 *insert*, §4.9 *handle attribute changes*), and one
//! checkpoint at the end of the delivery runs it.

use elidex_ecs::{EcsDom, Entity};
use elidex_script_session::{attribute_record, MutationKind, MutationRecord, SessionCore};

use super::set_up;
use crate::vm::test_helpers::bind_vm;
use crate::vm::value::{JsValue, ObjectKind};
use crate::vm::Vm;

/// `x` and `y` are connected custom elements, `p` is a plain element. A
/// reaction marks `<id>.in` or `<id>.a`, then calls the function `after`.
/// `observe(node, name)` makes an observer that marks `<name>:<types>`.
const PAGE: &str = "
    globalThis.after = () => {};
    customElements.define('x-a', class extends HTMLElement {
        static get observedAttributes() { return ['a']; }
        connectedCallback() { mark(this.id + '.in'); after(this.id); }
        attributeChangedCallback() { mark(this.id + '.a'); after(this.id); }
    });
    globalThis.make = (tag, id) => {
        const e = document.createElement(tag);
        e.id = id;
        document.documentElement.append(e);
        return e;
    };
    globalThis.x = make('x-a', 'x');
    globalThis.y = make('x-a', 'y');
    globalThis.p = make('p', 'p');
    globalThis.observers = [];
    globalThis.observe = (node, name) => {
        const o = new MutationObserver((records) => {
            mark(name + ':' + records.map((r) => r.type).join('+'));
            after(name);
        });
        o.observe(node, { attributes: true, childList: true, subtree: true });
        observers.push(o);
    };
";

fn on_page(setup: &str, test: impl FnOnce(&mut Vm)) {
    let mut vm = Vm::new();
    let mut session = SessionCore::new();
    let mut dom = EcsDom::new();
    let doc = dom.create_document_root();
    let html = dom.create_element_ownerless_fixture("html", elidex_ecs::Attributes::default());
    assert!(dom.append_child(doc, html));
    #[allow(unsafe_code)]
    unsafe {
        bind_vm(&mut vm, &mut session, &mut dom, doc);
    }
    set_up(&mut vm, &format!("{PAGE}{setup}"));
    test(&mut vm);
    vm.unbind();
}

fn entity(vm: &Vm, name: &str) -> Entity {
    let Some(JsValue::Object(id)) = vm.get_global(name) else {
        panic!("{name} is not an object");
    };
    let ObjectKind::HostObject { entity_bits } = vm.inner.get_object(id).kind else {
        panic!("{name} is not a node");
    };
    Entity::from_bits(entity_bits).expect("an entity")
}

/// The record of an insertion of the element `name` into its parent.
fn inserted(vm: &mut Vm, name: &str) -> MutationRecord {
    let node = entity(vm, name);
    let dom = vm.host_data().expect("bound").dom();
    MutationRecord {
        kind: MutationKind::ChildList,
        target: dom.get_parent(node).expect("a parent"),
        added_nodes: vec![node],
        removed_nodes: Vec::new(),
        previous_sibling: None,
        next_sibling: None,
        attribute_name: None,
        old_value: None,
        after_insertion: false,
        parent_was_connected: true,
    }
}

/// The record of a change of `a` on the element `name`.
fn changed(vm: &Vm, name: &str) -> MutationRecord {
    attribute_record(entity(vm, name), "a".into(), Some("old".into()))
}

/// Deliver `records`; the lines are read before anything else runs.
fn deliver(vm: &mut Vm, records: &[MutationRecord]) -> Vec<String> {
    vm.deliver_mutation_records(records);
    vm.inner.take_console_lines()
}

/// Change `a` of the element `name` with no script on the stack.
fn change_without_script(vm: &mut Vm, name: &str) {
    let node = entity(vm, name);
    let dom = vm.host_data().expect("bound").dom();
    let _ = dom.set_attribute(node, "a", "1");
}

const TWO_OBSERVERS: &str = "
    observe(p, 'first'); observe(p, 'second');
    after = (name) => queueMicrotask(() => mark('micro ' + name));";

const ONE_CHECKPOINT: [&str; 4] = [
    "first:attributes",
    "second:attributes",
    "micro first",
    "micro second",
];

#[test]
fn two_observers_of_a_script_mutation_share_a_checkpoint() {
    on_page(TWO_OBSERVERS, |vm| {
        vm.eval("p.setAttribute('a', 1);").unwrap();
        assert_eq!(vm.inner.take_console_lines(), ONE_CHECKPOINT);
    });
}

#[test]
fn two_observers_of_a_delivered_record_share_a_checkpoint() {
    on_page(TWO_OBSERVERS, |vm| {
        let record = changed(vm, "p");
        assert_eq!(deliver(vm, &[record]), ONE_CHECKPOINT);
    });
}

/// The line of a custom element callback is not in the list.
#[test]
fn the_reactions_of_one_delivery_run_to_their_end_before_their_microtasks() {
    on_page(
        "after = (id) => { \
             if (id === 'x') { queueMicrotask(() => mark('micro')); throw 0; } };",
        |vm| {
            let records = [changed(vm, "x"), changed(vm, "y")];
            vm.deliver_mutation_records(&records);
            vm.inner.flush_ce_reactions();
            assert_eq!(vm.inner.take_console_lines(), ["x.a", "y.a", "micro"]);
        },
    );
}

#[test]
fn a_child_list_record_runs_its_reaction_and_then_the_observer() {
    on_page("observe(document, 'o');", |vm| {
        let record = inserted(vm, "x");
        assert_eq!(deliver(vm, &[record]), ["x.in", "o:childList"]);
    });
}

#[test]
fn an_attribute_record_runs_the_observer_and_then_its_reaction() {
    on_page("observe(document, 'o');", |vm| {
        let record = changed(vm, "x");
        assert_eq!(deliver(vm, &[record]), ["o:attributes", "x.a"]);
    });
}

/// The first record decides which of the two microtasks is queued first.
#[test]
fn the_first_record_of_a_delivery_orders_the_reactions_and_the_observers() {
    on_page("observe(document, 'o');", |vm| {
        let records = [inserted(vm, "x"), changed(vm, "y")];
        assert_eq!(
            deliver(vm, &records),
            ["x.in", "y.a", "o:childList+attributes"]
        );
        let records = [changed(vm, "y"), inserted(vm, "x")];
        assert_eq!(
            deliver(vm, &records),
            ["o:attributes+childList", "y.a", "x.in"]
        );
    });
}

/// DOM §4.3.2 *queue a mutation record* step 4: no interested observer, no
/// microtask.
#[test]
fn a_record_that_nobody_observes_queues_no_observer_microtask() {
    on_page("observe(p, 'o');", |vm| {
        let records = [changed(vm, "x"), changed(vm, "p")];
        assert_eq!(deliver(vm, &records), ["x.a", "o:attributes"]);
    });
}

#[test]
fn a_reaction_that_is_pending_at_a_delivery_runs_first() {
    on_page("observe(y, 'o');", |vm| {
        change_without_script(vm, "x");
        let record = changed(vm, "y");
        vm.deliver_mutation_records(&[record]);
        vm.inner.flush_ce_reactions();
        assert_eq!(
            vm.inner.take_console_lines(),
            ["x.a", "y.a", "o:attributes"]
        );
    });
}

#[test]
fn a_script_change_that_nobody_observes_queues_no_observer_microtask() {
    on_page("observe(p, 'o');", |vm| {
        vm.eval(
            "document.createElement('p').setAttribute('a', 1); \
             queueMicrotask(() => mark('micro')); \
             p.setAttribute('a', 1);",
        )
        .unwrap();
        assert_eq!(vm.inner.take_console_lines(), ["micro", "o:attributes"]);
    });
}

#[test]
fn a_flush_runs_the_pending_microtasks_and_then_the_whole_batch() {
    on_page(
        "after = (id) => queueMicrotask(() => mark('micro ' + id)); \
         globalThis.queue = () => queueMicrotask(() => mark('pending'));",
        |vm| {
            let Some(JsValue::Object(queue)) = vm.get_global("queue") else {
                panic!("queue is a function");
            };
            vm.call(queue, JsValue::Undefined, &[]).unwrap();
            change_without_script(vm, "x");
            change_without_script(vm, "y");
            vm.inner.flush_ce_reactions();
            assert_eq!(
                vm.inner.take_console_lines(),
                ["pending", "x.a", "y.a", "micro x", "micro y"]
            );
        },
    );
}
