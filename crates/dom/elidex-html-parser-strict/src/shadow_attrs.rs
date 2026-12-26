//! Declarative shadow root attributes shared by the two HTML parsers.

use elidex_ecs::{ShadowInit, ShadowRootMode, SlotAssignmentMode};

/// HTML §13.2.6.4.4 [template start tag](https://html.spec.whatwg.org/multipage/parsing.html#parsing-main-inhead).
/// Look up unqualified attributes by their lowercase names. A missing or
/// invalid mode leaves the template in the ordinary insertion path.
pub fn shadow_init_from_attrs<'a>(get: impl Fn(&str) -> Option<&'a str>) -> Option<ShadowInit> {
    let mode = get("shadowrootmode")?;
    let mode = if mode.eq_ignore_ascii_case("open") {
        ShadowRootMode::Open
    } else if mode.eq_ignore_ascii_case("closed") {
        ShadowRootMode::Closed
    } else {
        return None;
    };
    Some(ShadowInit {
        mode,
        delegates_focus: get("shadowrootdelegatesfocus").is_some(),
        slot_assignment: if get("shadowrootslotassignment")
            .is_some_and(|v| v.eq_ignore_ascii_case("manual"))
        {
            SlotAssignmentMode::Manual
        } else {
            SlotAssignmentMode::Named
        },
        clonable: get("shadowrootclonable").is_some(),
        serializable: get("shadowrootserializable").is_some(),
        // Step 9.1. The distinct keep-null flag (9.7) belongs to scoped
        // registries (#11-shadow-scoped-custom-element-registry).
        null_registry: get("shadowrootcustomelementregistry").is_some(),
    })
}
