//! The dispatcher-take window of the tolerant fragment parse: nothing fires inside
//! it, and the dispatcher is back after a return and after an unwind.

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use elidex_ecs::{Attributes, EcsDom, Entity, MutationDispatcher, MutationEvent};

use crate::{parse_html_fragment, ParseFragmentOptions};

/// Counts the events it receives.
struct CountingDispatcher(Arc<AtomicUsize>);

impl MutationDispatcher for CountingDispatcher {
    fn dispatch(&mut self, _event: &MutationEvent<'_>, _dom: &mut EcsDom) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
}

/// A context element under a Document, with a counting dispatcher installed.
fn setup() -> (EcsDom, Entity, Arc<AtomicUsize>) {
    let mut dom = EcsDom::new();
    let document = dom.create_document_root();
    let context = dom.create_element_ownerless_fixture("div", Attributes::default());
    assert!(dom.append_child(document, context));
    let count = Arc::new(AtomicUsize::new(0));
    dom.set_mutation_dispatcher(Box::new(CountingDispatcher(count.clone())));
    (dom, context, count)
}

/// Nothing has fired yet, and an append under `context` reaches the dispatcher.
fn assert_silent_until_an_append(dom: &mut EcsDom, context: Entity, count: &AtomicUsize) {
    assert_eq!(
        count.load(Ordering::SeqCst),
        0,
        "an event fired inside the window"
    );
    let extra = dom.create_element_ownerless_fixture("span", Attributes::default());
    assert!(dom.append_child(context, extra));
    assert!(
        count.load(Ordering::SeqCst) > 0,
        "the dispatcher is not back"
    );
}

#[test]
fn tolerant_fragment_build_suppresses_mutation_dispatch() {
    let (mut dom, context, count) = setup();
    let roots = parse_html_fragment(
        "<section><p>a</p></section>",
        context,
        &mut dom,
        ParseFragmentOptions::default(),
    );
    assert_eq!(roots.len(), 1);
    assert_silent_until_an_append(&mut dom, context, &count);
}

#[test]
fn tolerant_fragment_parse_restores_dispatcher_on_unwind() {
    let (mut dom, context, count) = setup();
    // The first append links the throwaway root; the second is the conversion's.
    dom.arm_append_panic_fixture(2);
    let payload = catch_unwind(AssertUnwindSafe(|| {
        parse_html_fragment(
            "<p></p>",
            context,
            &mut dom,
            ParseFragmentOptions::default(),
        )
    }))
    .expect_err("the armed append panics inside the build");
    let message = payload
        .downcast_ref::<&str>()
        .copied()
        .or_else(|| payload.downcast_ref::<String>().map(String::as_str))
        .unwrap_or_default();
    assert!(
        message.contains("append-panic fixture fired"),
        "the unwind comes from the fixture, not another panic: {message:?}"
    );
    assert_silent_until_an_append(&mut dom, context, &count);
}
