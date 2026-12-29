//! HTML §4.12.1, async IDL attribute, and §4.12.1.1, attribute change steps.

use elidex_ecs::{EcsDom, Entity, MutationEvent, ScriptState, TemplateContentsWalk};

/// The async getter reads the initial flag even before the first attribute write.
#[must_use]
pub fn is_async(dom: &EcsDom, script: Entity) -> bool {
    dom.world()
        .get::<&ScriptState>(script)
        .map_or(true, |s| s.force_async)
        || dom.has_attribute(script, "async")
}

/// The setter clears the flag even when there is no attribute to remove.
pub fn clear_force_async(dom: &mut EcsDom, script: Entity) {
    if let Ok(mut state) = dom.world().get::<&mut ScriptState>(script) {
        state.force_async = false;
        return;
    }
    let _ = dom.world_mut().insert_one(
        script,
        ScriptState {
            force_async: false,
            ..ScriptState::default()
        },
    );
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
