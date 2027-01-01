//! A list of the mutations of a World, with the function that made each one.

use std::backtrace::Backtrace;

use hecs::Entity;

use super::dispatcher_slot::DispatcherSlot;
use super::{EcsDom, MutationEvent};

/// One entry of [`EcsDom::take_recorded_mutations`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordedMutation {
    /// The name of the [`MutationEvent`] variant.
    pub kind: &'static str,
    /// The node of the mutation, if it has one.
    pub node: Option<Entity>,
    /// The parent that the mutation names, if it names one.
    pub parent: Option<Entity>,
    /// The path of the innermost function outside `elidex_ecs` and the Rust
    /// libraries that was on the call stack. On Windows without debug information it can
    /// be the name of a public function beside it.
    pub writer: String,
    /// Whether a dispatcher was installed for it.
    pub dispatched: bool,
}

impl EcsDom {
    /// Start the list of mutations, empty.
    pub fn record_mutations(&mut self) {
        self.mutation_recorder = Some(Vec::new());
    }

    /// The mutations since the start or the last call. Recording goes on.
    pub fn take_recorded_mutations(&mut self) -> Vec<RecordedMutation> {
        self.mutation_recorder
            .as_mut()
            .map(std::mem::take)
            .unwrap_or_default()
    }

    /// Add one mutation to the list, if there is a list.
    pub(in crate::dom) fn record_mutation(
        &mut self,
        kind: &'static str,
        node: Option<Entity>,
        parent: Option<Entity>,
    ) {
        let dispatched = matches!(self.dispatcher, DispatcherSlot::Installed(_));
        if let Some(list) = &mut self.mutation_recorder {
            list.push(RecordedMutation {
                kind,
                node,
                parent,
                writer: writer(),
                dispatched,
            });
        }
    }

    pub(in crate::dom) fn record_event(&mut self, event: &MutationEvent<'_>) {
        let (kind, node, parent) = match *event {
            MutationEvent::Insert { node, parent, .. } => ("Insert", Some(node), Some(parent)),
            MutationEvent::Remove { node, parent, .. } => ("Remove", Some(node), Some(parent)),
            MutationEvent::InsertionFinished { parent, .. } => {
                ("InsertionFinished", None, Some(parent))
            }
            MutationEvent::TextChange { node, .. } => ("TextChange", Some(node), None),
            MutationEvent::ReplaceData { node, .. } => ("ReplaceData", Some(node), None),
            MutationEvent::SplitText { node, parent, .. } => {
                ("SplitText", Some(node), Some(parent))
            }
            MutationEvent::NormalizeMerge {
                merged_child,
                parent,
                ..
            } => ("NormalizeMerge", Some(merged_child), parent),
            MutationEvent::AttributeChange { node, .. } => ("AttributeChange", Some(node), None),
            MutationEvent::SubtreeCreated { root, .. } => ("SubtreeCreated", Some(root), None),
            MutationEvent::Adopt { node, .. } => ("Adopt", Some(node), None),
        };
        self.record_mutation(kind, node, parent);
    }

    /// The removal of a destroyed child while no dispatcher is installed. With one,
    /// [`Self::record_event`] has it.
    pub(in crate::dom) fn record_unsent_removal(&mut self, node: Entity, parent: Option<Entity>) {
        if matches!(self.dispatcher, DispatcherSlot::Installed(_)) || self.is_shadow_root(node) {
            return;
        }
        if let Some(parent) = parent {
            self.record_mutation("Remove", Some(node), Some(parent));
        }
    }
}

fn writer() -> String {
    let trace = Backtrace::force_capture().to_string();
    trace
        .lines()
        .filter_map(symbol)
        .find(|path| !is_inner(path))
        .map_or_else(|| "unknown".to_owned(), function_path)
}

/// The function of a line of a backtrace, `None` for a line with a source place.
fn symbol(line: &str) -> Option<&str> {
    let line = line.trim_start();
    if line.starts_with("at ") {
        return None;
    }
    let path = line.split_once(": ").map_or(line, |(number, rest)| {
        if number.bytes().all(|b| b.is_ascii_digit()) {
            rest
        } else {
            line
        }
    });
    path.contains("::").then_some(path)
}

fn is_inner(path: &str) -> bool {
    let path = path.trim_start_matches(['<', '&']);
    let path = path.strip_prefix("mut ").unwrap_or(path);
    let name = path
        .split(|c: char| !(c.is_alphanumeric() || c == '_'))
        .next();
    matches!(name, Some("elidex_ecs" | "std" | "core" | "alloc"))
}

/// Without the hash, the closures and the generic arguments at the end.
fn function_path(mut path: &str) -> String {
    loop {
        path = without_generic_arguments(path);
        let Some((head, last)) = path.rsplit_once("::") else {
            break;
        };
        let hash = last.len() == 17
            && last.starts_with('h')
            && last[1..].bytes().all(|b| b.is_ascii_hexdigit());
        if !(hash || last.starts_with("{{closure") || last.starts_with("{closure")) {
            break;
        }
        path = head;
    }
    path.to_owned()
}

/// `path` up to the `::<` whose bracket closes at its end.
fn without_generic_arguments(path: &str) -> &str {
    let mut open = 0_usize;
    for (at, c) in path.char_indices().rev() {
        match c {
            '>' if !path[..at].ends_with('-') => open += 1,
            '<' => open = open.saturating_sub(1),
            _ => {}
        }
        if open == 0 {
            return path[..at]
                .strip_suffix("::")
                .filter(|_| c == '<')
                .unwrap_or(path);
        }
    }
    path
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Attributes, MutationDispatcher};

    struct Ignore;

    impl MutationDispatcher for Ignore {
        fn dispatch(&mut self, _: &MutationEvent<'_>, _: &mut EcsDom) {}
    }

    type Entry = (&'static str, Option<Entity>, Option<Entity>);

    fn operations(installed: bool) -> (Vec<RecordedMutation>, Vec<Entry>) {
        let mut dom = EcsDom::new();
        let [p, a, b, c] =
            [(); 4].map(|()| dom.create_element_ownerless_fixture("div", Attributes::default()));
        if installed {
            assert!(dom.set_mutation_dispatcher(Box::new(Ignore)).is_none());
        }
        dom.record_mutations();
        assert!(dom.append_child(p, a));
        assert!(dom.insert_children_before(p, &[b, c], Some(a)));
        assert!(dom.remove_child(p, b));
        assert!(dom.destroy_entity(c));
        assert!(dom.set_attribute(a, "id", "x").did_set);
        let expected = vec![
            ("Insert", Some(a), Some(p)),
            ("InsertionFinished", None, Some(p)),
            ("Insert", Some(b), Some(p)),
            ("Insert", Some(c), Some(p)),
            ("InsertionFinished", None, Some(p)),
            ("Remove", Some(b), Some(p)),
            ("Remove", Some(c), Some(p)),
            ("AttributeChange", Some(a), None),
        ];
        (dom.take_recorded_mutations(), expected)
    }

    #[test]
    fn same_list_with_and_without_a_dispatcher() {
        for installed in [true, false] {
            let (records, expected) = operations(installed);
            let entries: Vec<Entry> = records.iter().map(|r| (r.kind, r.node, r.parent)).collect();
            assert_eq!(entries, expected, "installed: {installed}");
            assert!(records.iter().all(|r| r.dispatched == installed));
        }
    }

    #[test]
    fn a_writer_has_no_hash_closure_or_generic_arguments() {
        for (path, expected) in [
            ("a::f", "a::f"),
            ("a::f::h0123456789abcdef", "a::f"),
            ("a::f::<&b::C, b::D<e::F>>::{closure#0}", "a::f"),
            ("a::f::<fn(b::C) -> b::D>", "a::f"),
            ("<a::S<b::C> as a::T>::f", "<a::S<b::C> as a::T>::f"),
        ] {
            assert_eq!(function_path(path), expected);
        }
    }

    #[test]
    fn nothing_before_the_start() {
        let mut dom = EcsDom::new();
        let [p, a] =
            [(); 2].map(|()| dom.create_element_ownerless_fixture("div", Attributes::default()));
        assert!(dom.append_child(p, a));
        assert!(dom.take_recorded_mutations().is_empty());
        dom.record_mutations();
        assert!(dom.take_recorded_mutations().is_empty());
    }
}
