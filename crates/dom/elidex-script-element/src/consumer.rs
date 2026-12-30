//! HTML §4.12.1, async IDL attribute, and §4.12.1.1, attribute changes and insertion.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use elidex_ecs::{EcsDom, Entity, MutationEvent, ScriptLists, ScriptState, TemplateContentsWalk};
use elidex_script_session::scripting::clear_force_async;

/// The async getter reads the initial flag even before the first attribute write.
#[must_use]
pub fn is_async(dom: &EcsDom, script: Entity) -> bool {
    dom.world()
        .get::<&ScriptState>(script)
        .map_or(true, |s| s.force_async)
        || dom.has_attribute(script, "async")
}

fn html_script(dom: &EcsDom, node: Entity) -> bool {
    dom.has_tag(node, "script") && dom.is_html_namespace(node)
}

/// DOM §4.9, append an attribute, step 4, also applies when cloning
/// (§4.4, clone a single node, step 2.6.2). The dispatcher batches those
/// attributes in a creation event. No page code runs here.
pub fn handle_mutation(event: &MutationEvent<'_>, dom: &mut EcsDom) {
    match *event {
        MutationEvent::AttributeChange {
            node,
            name,
            old_value: None,
            new_value: Some(_),
        } if name == "async" && html_script(dom, node) => clear_force_async(dom, node),
        MutationEvent::SubtreeCreated { root, .. } => {
            let mut scripts = Vec::new();
            dom.for_each_uncapped_shadow_inclusive(
                root,
                TemplateContentsWalk::Include,
                &mut |node| {
                    if html_script(dom, node) && dom.has_attribute(node, "async") {
                        scripts.push(node);
                    }
                },
            );
            for script in scripts {
                clear_force_async(dom, script);
            }
        }
        _ => {}
    }
}

/// The sequence is shared with custom element reactions. The document
/// owns the entries. Only the last pending stamp is cached outside the World.
#[derive(Default)]
pub struct Insertions {
    sequence: Arc<AtomicU64>,
    last: AtomicU64,
}

impl Insertions {
    #[must_use]
    pub fn new(sequence: Arc<AtomicU64>) -> Self {
        Self {
            sequence,
            last: AtomicU64::new(0),
        }
    }

    #[must_use]
    pub fn pending_since(&self, start: u64) -> bool {
        self.last.load(Ordering::Relaxed) > start
    }

    /// DOM §4.2.3 children changed and post-connection steps. No script
    /// runs while a mutation dispatcher holds the document.
    pub fn collect(&self, event: &MutationEvent<'_>, dom: &mut EcsDom, document: Entity) {
        let (parent, roots): (_, &[Entity]) = match *event {
            MutationEvent::InsertionFinished { parent, roots } => (parent, roots),
            MutationEvent::AttributeChange {
                node,
                name,
                new_value: Some(_),
                ..
            } if name == "src" => (node, &[]),
            MutationEvent::Remove { parent, .. } => (parent, &[]),
            MutationEvent::TextChange { node, .. } | MutationEvent::ReplaceData { node, .. } => {
                let Some(parent) = dom.get_parent(node) else {
                    return;
                };
                (parent, &[])
            }
            _ => return,
        };
        if (roots.is_empty() && !html_script(dom, parent))
            || !dom.is_connected(parent)
            || dom.is_destroyed(document)
        {
            return;
        }
        let stamp = self.sequence.fetch_add(1, Ordering::Relaxed);
        let entry = (stamp, parent, roots.to_vec());
        if let Ok(mut lists) = dom.world().get::<&mut ScriptLists>(document) {
            lists.inserted.push(entry);
            self.last.store(stamp + 1, Ordering::Relaxed);
            return;
        }
        let last = stamp + 1;
        let lists = ScriptLists {
            inserted: vec![entry],
            ..ScriptLists::default()
        };
        if dom.world_mut().insert_one(document, lists).is_ok() {
            self.last.store(last, Ordering::Relaxed);
        }
    }

    /// Detach this operation's entries before the first call into page code.
    pub fn take(
        &self,
        dom: &EcsDom,
        document: Entity,
        mark: u64,
    ) -> Vec<(u64, Entity, Vec<Entity>)> {
        if !self.pending_since(mark) {
            return Vec::new();
        }
        let Ok(mut lists) = dom.world().get::<&mut ScriptLists>(document) else {
            self.last.store(0, Ordering::Relaxed);
            return Vec::new();
        };
        let start = lists.inserted.partition_point(|entry| entry.0 < mark);
        let taken = if start == 0 {
            std::mem::take(&mut lists.inserted)
        } else {
            lists.inserted.split_off(start)
        };
        self.last.store(
            lists.inserted.last().map_or(0, |entry| entry.0 + 1),
            Ordering::Relaxed,
        );
        taken
    }
}

/// HTML §4.12.1.1 script children changed steps, followed by DOM §4.2.3
/// insert's static list of shadow-including descendants.
pub fn run_insertions(
    host: &mut impl crate::ScriptHost,
    document: Entity,
    flags: elidex_plugin::SandboxingFlagSet,
    changes: Vec<(u64, Entity, Vec<Entity>)>,
) {
    let mut previous_empty = None;
    for (_, parent, roots) in changes {
        if roots.is_empty() && previous_empty == Some(parent) {
            continue;
        }
        previous_empty = roots.is_empty().then_some(parent);
        if html_script(host.dom(), parent) {
            prepare_inserted(host, document, flags, parent);
        }
        let dom = host.dom();
        let mut scripts = Vec::new();
        for root in roots {
            dom.for_each_uncapped_shadow_inclusive(
                root,
                TemplateContentsWalk::Exclude,
                &mut |node| {
                    #[cfg(test)]
                    VISITS.with(|count| count.set(count.get() + 1));
                    if html_script(dom, node) {
                        scripts.push(node);
                    }
                },
            );
        }
        for script in scripts {
            prepare_inserted(host, document, flags, script);
        }
    }
}

fn prepare_inserted(
    host: &mut impl crate::ScriptHost,
    document: Entity,
    flags: elidex_plugin::SandboxingFlagSet,
    entity: Entity,
) {
    let dom = host.dom();
    if dom.is_destroyed(document) || !dom.is_connected(entity) {
        return;
    }
    if dom.has_attribute(entity, "src") && !is_async(dom, entity) {
        if dom
            .world()
            .get::<&ScriptState>(entity)
            .is_ok_and(|state| state.already_started)
        {
            return;
        }
        if !dom.world().satisfies::<&ExternalWarning>(entity) {
            let _ = dom.world_mut().insert_one(entity, ExternalWarning);
            eprintln!("Ordered dynamic external script loading is not supported");
        }
        return;
    }
    let Some(script) = crate::prepare(dom, entity, Some(document), flags) else {
        return;
    };
    match script.source {
        crate::ScriptSource::External(src, options) => {
            crate::external::start(host, document, entity, &src, options);
        }
        crate::ScriptSource::Inline(text) => {
            crate::ResolvedScript {
                muted_errors: false,
                document,
                entity,
                result: crate::ScriptResult::Inline(text),
            }
            .execute(host);
        }
    }
}

struct ExternalWarning;

#[cfg(test)]
thread_local! {
    pub(super) static VISITS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}
