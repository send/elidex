use crate::EcsDom;
use elidex_plugin::{ComputedStyle, Display, WritingModeContext};

#[cfg(feature = "fixtures")]
thread_local! {
/// Number of principal flow scans on this thread during fixture layout.
pub static PRINCIPAL_SCANS:std::cell::Cell<usize>=const{std::cell::Cell::new(0)};}

/// The principal writing mode and direction (CSS Writing Modes 4 §§8, 8.1): the viewport and
/// the initial containing block share the root element's used values. Those of an `html` root
/// come from its first `body` child whose `display` is not `none`.
/// CSS Containment 1 §2 suppresses propagation across containment.
#[must_use]
pub fn principal_flow(dom: &EcsDom) -> WritingModeContext {
    #[cfg(feature = "fixtures")]
    PRINCIPAL_SCANS.set(PRINCIPAL_SCANS.get() + 1);
    let Some(root) = dom
        .document_root()
        .and_then(|doc| dom.first_element_child(doc))
    else {
        return WritingModeContext::default();
    };
    let style_of = |node| {
        dom.world()
            .get::<&ComputedStyle>(node)
            .map(|s| (*s).clone())
            .unwrap_or_default()
    };
    let style = style_of(root);
    if !style.contain_stacking && dom.is_html_namespace(root) && dom.has_tag(root, "html") {
        let body = std::iter::successors(dom.first_element_child(root), |&node| {
            dom.next_element_sibling(node)
        })
        .filter(|&node| dom.is_html_namespace(node) && dom.has_tag(node, "body"))
        .map(style_of)
        .find(|body| body.display != Display::None);
        if let Some(body) = body.filter(|body| !body.contain_stacking) {
            return WritingModeContext::new(body.writing_mode, body.direction);
        }
    }
    WritingModeContext::new(style.writing_mode, style.direction)
}
