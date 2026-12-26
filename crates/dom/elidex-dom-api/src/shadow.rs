//! Script-facing shadow root attachment.

use elidex_ecs::{EcsDom, Entity, ShadowAttachError, ShadowInit, ShadowRoot};
use elidex_script_session::{apply_remove_child, MutationRecord};

/// WHATWG DOM §4.9 [attach a shadow root](https://dom.spec.whatwg.org/#concept-attach-a-shadow-root).
/// The caller resolves the registry and delivers the returned removal records in order.
/// Parsers use the creation-only ECS operation so a second template cannot clear a root.
///
/// # Errors
/// Returns an attachment error for an ineligible host, incompatible root or broken tree.
pub fn attach_shadow(
    dom: &mut EcsDom,
    host: Entity,
    init: ShadowInit,
) -> Result<(Entity, Vec<MutationRecord>), ShadowAttachError> {
    // ECS checks the host namespace and name before checking for an existing root.
    match dom.attach_shadow_with_init(host, init) {
        Ok(root) => return Ok((root, Vec::new())),
        Err(ShadowAttachError::AlreadyAttached) => {}
        Err(err) => return Err(err),
    }

    // Step 4 keeps the root's identity and original settings.
    let root = dom
        .checked_shadow_root(host)
        .ok()
        .flatten()
        .ok_or(ShadowAttachError::InvalidEntity)?;
    if !dom
        .world()
        .get::<&ShadowRoot>(root)
        .is_ok_and(|s| s.declarative && s.mode == init.mode)
    {
        return Err(ShadowAttachError::AlreadyAttached);
    }
    let mut records = Vec::new();
    while let Some(child) = dom.first_exposed_child(root) {
        records.push(apply_remove_child(dom, root, child).ok_or(ShadowAttachError::InvalidEntity)?);
    }
    dom.world_mut()
        .get::<&mut ShadowRoot>(root)
        .map_err(|_| ShadowAttachError::InvalidEntity)?
        .declarative = false;
    Ok((root, records))
}

#[cfg(test)]
mod tests {
    use super::*;
    use elidex_ecs::{Attributes, Namespace, NewNodeOwner};

    #[test]
    fn declarative_reuse_keeps_registry() {
        let mut dom = EcsDom::new();
        let host = dom.create_element_ownerless_fixture("div", Attributes::default());
        let root = dom
            .attach_shadow_with_init(
                host,
                ShadowInit {
                    null_registry: true,
                    ..ShadowInit::default()
                },
            )
            .unwrap();
        dom.mark_shadow_declarative(root);
        let (attached, records) = attach_shadow(&mut dom, host, ShadowInit::default()).unwrap();
        assert_eq!(attached, root);
        assert!(records.is_empty());
        assert!(dom.world().get::<&ShadowRoot>(root).unwrap().null_registry);
    }

    #[test]
    fn attach_shadow_rejects_foreign_div() {
        let mut dom = EcsDom::new();
        let host = dom.create_element_ns(
            "div",
            Namespace::Svg,
            Attributes::default(),
            NewNodeOwner::ownerless_fixture(),
        );
        assert!(matches!(
            attach_shadow(&mut dom, host, ShadowInit::default()),
            Err(ShadowAttachError::InvalidTag)
        ));
        assert!(dom.get_shadow_root(host).is_none());
    }
}
