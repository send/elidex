//! HTMLElement innerText and outerText (HTML §3.2.7).

use elidex_ecs::{Attributes, EcsDom, Entity, TextContent};
use elidex_plugin::{DomString, JsValue, RenderedTextItem};
use elidex_script_session::{
    apply_remove_child, apply_replace_all_checked, apply_replace_child_checked, apply_replace_data,
    DomApiError, DomApiErrorKind, DomApiHandler, SessionCore,
};

use crate::child_node::{destroy_temp_fragment, ensure_replace_validity, FragmentContents};
use crate::util::require_dom_string_arg;

pub(crate) enum RenderedText {
    Get,
    SetInner,
    SetOuter,
}

impl RenderedText {
    pub(crate) fn name(&self) -> &'static str {
        match self {
            Self::Get => "innerText.get",
            Self::SetInner => "innerText.set",
            Self::SetOuter => "outerText.set",
        }
    }
}

impl DomApiHandler for RenderedText {
    fn method_name(&self) -> &str {
        self.name()
    }

    fn invoke(
        &self,
        this: Entity,
        args: &[JsValue],
        session: &mut SessionCore,
        dom: &mut EcsDom,
    ) -> Result<JsValue, DomApiError> {
        if matches!(self, Self::Get) {
            let text = session
                .rendered_text(dom, this)?
                .map_or_else(|| super::collect_text_content(this, dom), get_text);
            return Ok(JsValue::String(text));
        }
        let value = require_dom_string_arg(args, 0)?;
        let outer = if matches!(self, Self::SetOuter) {
            let parent = dom.get_parent(this).ok_or_else(|| DomApiError {
                kind: DomApiErrorKind::NoModificationAllowedError,
                message: "Cannot set outerText without a parent".into(),
            })?;
            Some((
                parent,
                dom.prev_exposed_sibling(this),
                dom.next_exposed_sibling(this),
            ))
        } else {
            None
        };
        let owner = dom.node_document_for_new_nodes(this);
        let fragment = dom.create_document_fragment_with_owner(owner);
        let result = fill_fragment(dom, fragment, &value, outer.is_some()).and_then(|()| {
            if let Some((parent, ..)) = outer {
                ensure_replace_validity(parent, fragment, this, dom)?;
                Ok(apply_replace_child_checked(dom, parent, fragment, this))
            } else {
                Ok(apply_replace_all_checked(dom, this, Some(fragment)))
            }
        });
        destroy_temp_fragment(dom, fragment, FragmentContents::Private);
        let (complete, records) = result?;
        for record in records {
            session.push_notify_record(record);
        }
        if !complete {
            return Err(hierarchy_error());
        }
        // outerText steps 7–8. The second merge can consume the result of the first.
        if let Some((parent, previous, next)) = outer {
            if let Some(last) = next.and_then(|n| dom.prev_exposed_sibling(n)) {
                merge_next(dom, session, parent, last);
            }
            if let Some(first) = previous {
                merge_next(dom, session, parent, first);
            }
        }
        Ok(JsValue::Undefined)
    }
}

// Get the text steps 4–7. Commit required breaks only between nonempty
// strings. Literal newlines (including br) are strings, not counts.
fn get_text(items: Vec<RenderedTextItem>) -> DomString {
    let mut units = Vec::new();
    let mut pending = 0;
    for item in items {
        let string = match item {
            RenderedTextItem::Required(n) => {
                if !units.is_empty() {
                    pending = pending.max(n);
                }
                continue;
            }
            RenderedTextItem::Text(ref s) if s.is_empty() => continue,
            RenderedTextItem::Text(s) => s,
            RenderedTextItem::Tab => DomString::from("\t"),
            RenderedTextItem::LineFeed => DomString::from("\n"),
        };
        units.extend(std::iter::repeat_n(10, usize::from(pending)));
        pending = 0;
        units.extend(string.units());
    }
    DomString::from_units(units)
}

fn hierarchy_error() -> DomApiError {
    DomApiError {
        kind: DomApiErrorKind::HierarchyRequestError,
        message: "Cannot insert rendered text".into(),
    }
}

// Only CR and LF split the input. Preserve all other UTF-16 units verbatim.
fn fill_fragment(
    dom: &mut EcsDom,
    fragment: Entity,
    value: &DomString,
    outer: bool,
) -> Result<(), DomApiError> {
    let owner = dom.node_document_for_new_nodes(fragment);
    let mut units = value.units().peekable();
    loop {
        let mut text = Vec::new();
        while let Some(unit) = units.next_if(|u| !matches!(*u, 10 | 13)) {
            text.push(unit);
        }
        if !text.is_empty() || (outer && value.is_empty()) {
            let node = dom.create_text_with_owner(DomString::from_units(text), owner);
            if !dom.append_child(fragment, node) {
                let _ = dom.destroy_entity(node);
                return Err(hierarchy_error());
            }
        }
        let Some(separator) = units.next() else { break };
        if separator == 13 {
            units.next_if_eq(&10);
        }
        let br = dom.create_element_with_owner("br", Attributes::default(), owner);
        if !dom.append_child(fragment, br) {
            let _ = dom.destroy_entity(br);
            return Err(hierarchy_error());
        }
    }
    Ok(())
}

fn merge_next(dom: &mut EcsDom, session: &mut SessionCore, parent: Entity, node: Entity) {
    let Some(next) = dom.next_exposed_sibling(node) else {
        return;
    };
    let data = |n| dom.world().get::<&TextContent>(n).ok().map(|t| t.0.clone());
    let (Some(old), Some(addition)) = (data(node), data(next)) else {
        return;
    };
    if let Some(record) = apply_replace_data(dom, node, old.len(), 0, &addition, old) {
        session.push_notify_record(record);
        if let Some(removal) = apply_remove_child(dom, parent, next) {
            session.push_notify_record(removal);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fragment_uses_html_breaks_and_preserves_isolated_units_without_layout() {
        let mut dom = EcsDom::new();
        let document = dom.create_document_root();
        let owner = dom.node_document_for_new_nodes(document);
        let root = dom.create_element_with_owner("div", Attributes::default(), owner);
        let mut session = SessionCore::new();
        let input = DomString::from_units(vec![0xD800, 13, 10, 0xDC00]);
        RenderedText::SetInner
            .invoke(root, &[JsValue::String(input)], &mut session, &mut dom)
            .unwrap();
        let children = dom.children(root);
        assert_eq!(children.len(), 3);
        assert!(dom.matches_element_name(children[1], elidex_ecs::ElementNameQuery::Html("br")));
        assert!(dom.is_html_namespace(children[1]));
        let text = RenderedText::Get
            .invoke(root, &[], &mut session, &mut dom)
            .unwrap();
        assert_eq!(
            text,
            JsValue::String(DomString::from_units(vec![0xD800, 0xDC00]))
        );
    }

    #[test]
    fn private_fragment_is_reclaimed_on_success_and_validation_failure() {
        let mut dom = EcsDom::new();
        let doc = dom.create_document_root();
        let owner = dom.node_document_for_new_nodes(doc);
        let root = dom.create_element_with_owner("html", Attributes::default(), owner);
        assert!(dom.append_child(doc, root));
        let mut session = SessionCore::new();
        let before = dom.world().len();
        RenderedText::SetInner
            .invoke(root, &[JsValue::String("".into())], &mut session, &mut dom)
            .unwrap();
        assert_eq!(dom.world().len(), before);
        assert!(RenderedText::SetOuter
            .invoke(root, &[JsValue::String("x".into())], &mut session, &mut dom)
            .is_err());
        assert_eq!(dom.world().len(), before);
        assert_eq!(dom.get_parent(root), Some(doc));
    }
}
