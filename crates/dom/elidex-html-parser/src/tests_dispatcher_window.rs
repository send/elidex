//! The dispatcher-take window of the tolerant fragment parse: nothing fires inside
//! it, and the dispatcher is back after a return and after an unwind. And the
//! creation events that `parse_fragment_progressive_checked` fires after either
//! tier's window has closed.

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use elidex_custom_elements::CustomElementState;
use elidex_ecs::{
    Attributes, CreationCause, DispatcherTake, EcsDom, Entity, MutationDispatcher, MutationEvent,
};

use crate::test_helpers::parse_html_fragment;
use crate::{parse_fragment_progressive_checked, ParseFragmentOptions};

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
        ParseFragmentOptions::new(false),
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
            ParseFragmentOptions::new(false),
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

/// One event, and what the consumer finds at its dispatch.
#[derive(Debug, PartialEq, Eq)]
enum Seen {
    /// The root is alive or not, and has its `CustomElementState` or not.
    Created {
        root: Entity,
        cause: CreationCause,
        alive: bool,
        custom: bool,
    },
    Other,
}

struct Recorder(Arc<Mutex<Vec<Seen>>>);

impl MutationDispatcher for Recorder {
    fn dispatch(&mut self, event: &MutationEvent<'_>, dom: &mut EcsDom) {
        self.0.lock().unwrap().push(match *event {
            MutationEvent::SubtreeCreated { root, cause } => Seen::Created {
                root,
                cause,
                alive: dom.contains(root),
                custom: dom.world().get::<&CustomElementState>(root).is_ok(),
            },
            _ => Seen::Other,
        });
    }
}

/// Every returned root fires one creation event, in the returned order, once its
/// derived components are attached: at once with no enclosing window, else at the
/// close of that window.
fn check_creation_events(markup: &str, enclosed: bool) {
    let (mut dom, context, _) = setup();
    let log = Arc::new(Mutex::new(Vec::new()));
    dom.set_mutation_dispatcher(Box::new(Recorder(log.clone())));
    let opts = ParseFragmentOptions::new(false);
    let roots = if enclosed {
        let mut window = DispatcherTake::open(&mut dom);
        let roots = parse_fragment_progressive_checked(markup, context, window.dom(), opts);
        assert_eq!(*log.lock().unwrap(), [], "{markup}: inside the window");
        window.close();
        roots
    } else {
        parse_fragment_progressive_checked(markup, context, &mut dom, opts)
    };
    let roots = roots.expect("the throwaway tree is intact");
    assert_eq!(roots.len(), 2, "{markup}");
    let expected = [(roots[0], true), (roots[1], false)].map(|(root, custom)| Seen::Created {
        root,
        cause: CreationCause::FragmentParse,
        alive: true,
        custom,
    });
    assert_eq!(*log.lock().unwrap(), expected, "{markup}: {enclosed}");
}

/// Whether the strict tier accepts `markup`.
fn strict_accepts(markup: &str) -> bool {
    let (mut dom, context, _) = setup();
    elidex_html_parser_strict::parse_fragment_strict(
        markup,
        context,
        &mut dom,
        ParseFragmentOptions::new(false),
    )
    .is_ok()
}

#[test]
fn strict_fragment_parse_fires_one_creation_event_per_root() {
    let markup = "<x-a></x-a><p></p>";
    assert!(strict_accepts(markup));
    check_creation_events(markup, false);
}

#[test]
fn strict_fragment_parse_queues_its_creation_events_in_an_enclosing_window() {
    check_creation_events("<x-a></x-a><p></p>", true);
}

/// The stray end tag is a parse error, so the tolerant tier runs.
#[test]
fn tolerant_fragment_parse_fires_one_creation_event_per_root() {
    let markup = "<x-a></x-a><p></p></div>";
    assert!(!strict_accepts(markup));
    check_creation_events(markup, false);
}

#[test]
fn tolerant_fragment_parse_queues_its_creation_events_in_an_enclosing_window() {
    check_creation_events("<x-a></x-a><p></p></div>", true);
}
