//! Shared test helpers: DOM tree inspection, and the tolerant fragment backend on
//! its own.

use elidex_ecs::{EcsDom, Entity, TextContent};

use crate::{parse_html_fragment_checked, ParseFragmentOptions};

/// The tolerant fragment backend without the strict attempt before it. An
/// unverifiable throwaway tree gives no nodes.
pub fn parse_html_fragment(
    html: &str,
    context: Entity,
    dom: &mut EcsDom,
    opts: ParseFragmentOptions,
) -> Vec<Entity> {
    parse_html_fragment_checked(html, context, dom, opts).unwrap_or_default()
}

/// Walk children recursively and find the first element with the given tag.
pub fn find_tag(dom: &EcsDom, parent: Entity, tag: &str) -> Option<Entity> {
    for child in dom.children_iter(parent) {
        if dom.is_element(child) {
            if dom.matches_element_name(child, elidex_ecs::ElementNameQuery::Local(tag)) {
                return Some(child);
            }
            if let Some(found) = find_tag(dom, child, tag) {
                return Some(found);
            }
        }
    }
    None
}

/// Collect text content from direct children.
pub fn child_text(dom: &EcsDom, parent: Entity) -> String {
    let mut result = String::new();
    for child in dom.children_iter(parent) {
        if let Ok(tc) = dom.world().get::<&TextContent>(child) {
            result.push_str(&tc.0.to_scalar());
        }
    }
    result
}
