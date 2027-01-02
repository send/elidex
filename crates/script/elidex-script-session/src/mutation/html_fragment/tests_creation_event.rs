//! The creation event of a fragment parse against its caller's placement.
use std::sync::{Arc, Mutex};

use super::{apply_set_inner_html, SetInnerHtmlOptions};
use elidex_ecs::{Attributes, CreationCause, EcsDom, Entity, MutationDispatcher, MutationEvent};

#[derive(Debug, PartialEq, Eq)]
enum Seen {
    Created(Entity, CreationCause),
    Insert(Entity),
    Finished(Entity, Vec<Entity>),
    Other,
}

struct Recorder(Arc<Mutex<Vec<Seen>>>);

impl MutationDispatcher for Recorder {
    fn dispatch(&mut self, event: &MutationEvent<'_>, _dom: &mut EcsDom) {
        self.0.lock().unwrap().push(match *event {
            MutationEvent::SubtreeCreated { root, cause } => Seen::Created(root, cause),
            MutationEvent::Insert { node, .. } => Seen::Insert(node),
            MutationEvent::InsertionFinished { parent, roots } => {
                Seen::Finished(parent, roots.to_vec())
            }
            _ => Seen::Other,
        });
    }
}

/// With no enclosing window, every root's creation event precedes the first
/// `Insert` of the placement. Each root is placed by a separate
/// `append_child`, so each insertion finishes before the next begins.
#[test]
fn inner_html_dispatches_creation_events_before_the_placement() {
    let mut dom = EcsDom::new();
    let document = dom.create_document_root();
    let owner = dom.node_document_for_new_nodes(document);
    let target = dom.create_element_with_owner("div", Attributes::default(), owner);
    assert!(dom.append_child(document, target));
    let log = Arc::new(Mutex::new(Vec::new()));
    dom.set_mutation_dispatcher(Box::new(Recorder(log.clone())));

    let record = apply_set_inner_html(
        &mut dom,
        target,
        "<p></p><i></i>",
        SetInnerHtmlOptions::new(crate::ScriptingContext::Bound {
            document,
            flags: elidex_plugin::SandboxingFlagSet::unsandboxed(),
        }),
    )
    .unwrap();

    let [p, i] = record.added_nodes[..] else {
        panic!("two roots, got {:?}", record.added_nodes);
    };
    assert!(
        dom.matches_element_name(p, elidex_ecs::ElementNameQuery::Html("p"))
            && dom.matches_element_name(i, elidex_ecs::ElementNameQuery::Html("i"))
    );
    assert_eq!(
        *log.lock().unwrap(),
        [
            Seen::Created(p, CreationCause::FragmentParse),
            Seen::Created(i, CreationCause::FragmentParse),
            Seen::Insert(p),
            Seen::Finished(target, vec![p]),
            Seen::Insert(i),
            Seen::Finished(target, vec![i]),
        ]
    );
}
