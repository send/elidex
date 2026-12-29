//! HTML §4.12.1, async IDL attribute, and §4.12.1.1, attribute changes and insertion.

use std::sync::atomic::{AtomicUsize, Ordering};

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

/// Shared by the bound dispatcher and its host. The document owns the work.
/// An unchanged native reads only the length, without borrowing the World.
#[derive(Default)]
pub struct Insertions(AtomicUsize);

impl Insertions {
    #[must_use]
    pub fn mark(&self) -> usize {
        self.0.load(Ordering::Relaxed)
    }

    /// DOM §4.2.3 children changed and post-connection steps. No script
    /// runs while a mutation dispatcher holds the document.
    pub fn collect(&self, event: &MutationEvent<'_>, dom: &mut EcsDom, document: Entity) {
        let (parent, roots): (_, &[Entity]) = match *event {
            MutationEvent::InsertionFinished { parent, roots } => (parent, roots),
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
            || dom.find_tree_root_composed(parent) != document
            || dom.is_destroyed(document)
        {
            return;
        }
        if let Ok(mut lists) = dom.world().get::<&mut ScriptLists>(document) {
            lists.inserted.push((parent, roots.to_vec()));
            self.0.store(lists.inserted.len(), Ordering::Relaxed);
            return;
        }
        let lists = ScriptLists {
            inserted: vec![(parent, roots.to_vec())],
            ..ScriptLists::default()
        };
        if dom.world_mut().insert_one(document, lists).is_ok() {
            self.0.store(1, Ordering::Relaxed);
        }
    }

    /// Detach this operation's entries before the first call into page code.
    pub fn take(&self, dom: &EcsDom, document: Entity, mark: usize) -> Vec<(Entity, Vec<Entity>)> {
        if self.mark() <= mark {
            return Vec::new();
        }
        self.0.store(mark, Ordering::Relaxed);
        let Ok(mut lists) = dom.world().get::<&mut ScriptLists>(document) else {
            return Vec::new();
        };
        if mark == 0 {
            std::mem::take(&mut lists.inserted)
        } else {
            lists.inserted.split_off(mark)
        }
    }
}

/// HTML §4.12.1.1 script children changed steps, followed by DOM §4.2.3
/// insert's static list of shadow-including descendants.
pub fn run_insertions(
    host: &mut impl crate::ScriptHost,
    document: Entity,
    flags: elidex_plugin::SandboxingFlagSet,
    changes: Vec<(Entity, Vec<Entity>)>,
) {
    let mut previous_empty = None;
    for (parent, roots) in changes {
        if roots.is_empty() && previous_empty == Some(parent) {
            continue;
        }
        previous_empty = roots.is_empty().then_some(parent);
        if html_script(host.dom(), parent) {
            run_inline(host, document, flags, parent);
        }
        let dom = host.dom();
        let mut scripts = Vec::new();
        for root in roots {
            dom.for_each_uncapped_shadow_inclusive(
                root,
                TemplateContentsWalk::Exclude,
                &mut |node| {
                    if html_script(dom, node) {
                        scripts.push(node);
                    }
                },
            );
        }
        for script in scripts {
            run_inline(host, document, flags, script);
        }
    }
}

fn run_inline(
    host: &mut impl crate::ScriptHost,
    document: Entity,
    flags: elidex_plugin::SandboxingFlagSet,
    entity: Entity,
) {
    let dom = host.dom();
    if dom.is_destroyed(document) || dom.find_tree_root_composed(entity) != document {
        return;
    }
    if dom.has_attribute(entity, "src") {
        // S4 owns fetch. Preparing now would consume the already started flag.
        if !dom.world().satisfies::<&ExternalWarning>(entity) {
            let _ = dom.world_mut().insert_one(entity, ExternalWarning);
            eprintln!("Dynamic external script loading is not supported");
        }
        return;
    }
    if let Some(crate::PreparedScript {
        source: crate::ScriptSource::Inline(text),
        ..
    }) = crate::prepare(dom, entity, Some(document), flags)
    {
        crate::ResolvedScript {
            document,
            entity,
            result: crate::ScriptResult::Inline(text),
        }
        .execute(host);
    }
}

struct ExternalWarning;
