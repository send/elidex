//! Selector matching: right-to-left component matching against the DOM.

use elidex_ecs::{
    Attributes, EcsDom, ElementState, Entity, NodeKind, ShadowRoot, TagType, TextContent,
};

use elidex_plugin::DomString;

use super::traverse::{is_root_element, prev_element_sibling};
use super::types::{AttributeMatcher, SelectorComponent};

/// Recursive right-to-left selector matching.
pub(super) fn match_components(
    components: &[SelectorComponent],
    idx: usize,
    entity: Entity,
    dom: &EcsDom,
    host: Option<Entity>,
) -> bool {
    if idx >= components.len() {
        return true;
    }

    match &components[idx] {
        // Combinators -- navigate the tree, then continue matching.
        SelectorComponent::Descendant => {
            use elidex_ecs::MAX_ANCESTOR_DEPTH;
            let mut current = dom.get_parent(entity);
            let mut depth = 0;
            while let Some(ancestor) = current {
                depth += 1;
                if depth > MAX_ANCESTOR_DEPTH {
                    return false;
                }
                // Stop at shadow boundary — selectors don't cross into shadow trees.
                if dom.world().get::<&ShadowRoot>(ancestor).is_ok() {
                    return false;
                }
                if match_components(components, idx + 1, ancestor, dom, host) {
                    return true;
                }
                current = dom.get_parent(ancestor);
            }
            false
        }
        SelectorComponent::Child => {
            let Some(parent) = dom.get_parent(entity) else {
                return false;
            };
            // Stop at shadow boundary.
            if dom.world().get::<&ShadowRoot>(parent).is_ok() {
                return false;
            }
            match_components(components, idx + 1, parent, dom, host)
        }
        SelectorComponent::AdjacentSibling => prev_element_sibling(dom, entity)
            .is_some_and(|prev| match_components(components, idx + 1, prev, dom, host)),
        SelectorComponent::GeneralSibling => {
            let mut current = prev_element_sibling(dom, entity);
            while let Some(sib) = current {
                if match_components(components, idx + 1, sib, dom, host) {
                    return true;
                }
                current = prev_element_sibling(dom, sib);
            }
            false
        }
        // A slotted selector requires a specific origin from the style walk.
        SelectorComponent::Slotted(_) => false,
        // Simple selectors -- delegate to shared helper.
        other => {
            match_simple(other, entity, dom, host)
                && match_components(components, idx + 1, entity, dom, host)
        }
    }
}

/// Match a single simple selector (non-combinator) against an entity.
fn match_simple(
    component: &SelectorComponent,
    entity: Entity,
    dom: &EcsDom,
    host: Option<Entity>,
) -> bool {
    match component {
        SelectorComponent::Not(inner) => !match_compound_forward(inner, entity, dom, host),
        SelectorComponent::Universal => true,
        SelectorComponent::Tag(tag) => dom
            .world()
            .get::<&TagType>(entity)
            .is_ok_and(|t| t.0 == *tag),
        SelectorComponent::Class(class) => dom
            .world()
            .get::<&Attributes>(entity)
            .is_ok_and(|attrs| attrs.get("class").is_some_and(|c| has_word(c, class))),
        SelectorComponent::Id(id) => dom
            .world()
            .get::<&Attributes>(entity)
            .is_ok_and(|attrs| attrs.get("id").is_some_and(|v| v == &id.as_str())),
        SelectorComponent::PseudoClass(ref name) => match_pseudo_class(name, entity, dom),
        SelectorComponent::Attribute { name, matcher } => {
            match_attr(name, matcher.as_ref(), entity, dom)
        }
        SelectorComponent::Host | SelectorComponent::HostFunction(_) => {
            host == Some(entity)
                && match component {
                    SelectorComponent::HostFunction(inner) => {
                        match_compound_forward(inner, entity, dom, host)
                    }
                    _ => true,
                }
        }
        // match_components handles combinators; ::slotted() needs its originating slot.
        _ => false,
    }
}

/// Get `ElementState` for a form element, or `None` if not a form element
/// or if the `ElementState` component has not been attached yet.
fn form_element_state(entity: Entity, dom: &EcsDom) -> Option<ElementState> {
    if !is_form_element(entity, dom) {
        return None;
    }
    dom.world().get::<&ElementState>(entity).ok().map(|s| *s)
}

/// Filter by the element names listed for `:required` and `:optional` in HTML §4.16.3.
/// For inputs, the spec also considers whether the required attribute applies.
fn is_requirable_element(entity: Entity, dom: &EcsDom) -> bool {
    dom.world()
        .get::<&TagType>(entity)
        .is_ok_and(|t| matches!(t.0.as_str(), "input" | "select" | "textarea"))
}

/// Selectors 4 §13.2 uses document white space for `:empty`. CSS Text 3 §§4–4.1
/// include spaces, tabs and segment breaks (LF in the HTML DOM). A DOM CR
/// counts as a space, while form feed is a control character outside this set.
fn is_document_white_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\r')
}

/// CSS Selectors L4 §13.2 `:empty`: an element matches iff it has no children
/// except, optionally, document white space and comments / processing
/// instructions (which never affect emptiness). Any element child — or a text
/// node containing a non-white-space character — makes it non-empty.
///
/// (Selectors L2/L3 matched only truly child-less elements; L4 changed this so
/// that whitespace-only elements — common from source-formatting indentation —
/// are `:empty`.)
fn matches_empty(entity: Entity, dom: &EcsDom) -> bool {
    for child in dom.children_iter(entity) {
        match dom.node_kind(child) {
            // Comments / PIs / doctype do not affect emptiness.
            Some(NodeKind::Comment | NodeKind::ProcessingInstruction | NodeKind::DocumentType) => {}
            // A text node is allowed only if its data is entirely document
            // white space (an empty-string text node trivially qualifies).
            Some(NodeKind::Text) => {
                let ws_only = dom
                    .world()
                    .get::<&TextContent>(child)
                    .is_ok_and(|tc| tc.0.to_scalar().chars().all(is_document_white_space));
                if !ws_only {
                    return false;
                }
            }
            // Element children make it non-empty. (CDATA sections are also
            // content nodes per §13.2, but the engine never builds a
            // `NodeKind::CdataSection` tree node — the parser emits CDATA as
            // text — so they cannot reach here; if a CDATA constructor is ever
            // added, give it the same whitespace-only treatment as `Text`.)
            _ => return false,
        }
    }
    true
}

/// Match a pseudo-class by name against an entity.
fn match_pseudo_class(name: &str, entity: Entity, dom: &EcsDom) -> bool {
    match name {
        "root" => is_root_element(entity, dom),
        // Selectors 4 §13.3 counts inclusive siblings. A parentless element
        // is first, last and only, while a non-element never qualifies.
        "first-child" => dom.is_element(entity) && dom.prev_element_sibling(entity).is_none(),
        "last-child" => dom.is_element(entity) && dom.next_element_sibling(entity).is_none(),
        "only-child" => {
            dom.is_element(entity)
                && dom.prev_element_sibling(entity).is_none()
                && dom.next_element_sibling(entity).is_none()
        }
        "empty" => matches_empty(entity, dom),
        "hover" | "focus" | "active" | "link" | "visited" => {
            let state = dom
                .world()
                .get::<&ElementState>(entity)
                .ok()
                .map_or(ElementState::default(), |s| *s);
            state_flag_for_pseudo(name).is_some_and(|flag| state.contains(flag))
        }
        // Form-related pseudo-classes delegated to a separate function.
        "disabled" | "enabled" | "indeterminate" | "valid" | "invalid" | "checked" | "required"
        | "optional" | "read-only" | "read-write" => match_form_pseudo_class(name, entity, dom),
        // Selectors Level 4 §5.4 delegates :defined to the host language.
        // HTML §4.16.3 uses DOM §4.9’s defined states: uncustomized and custom.
        // This matcher treats a missing component as a built-in and otherwise
        // matches only CEState::Custom.
        "defined" => {
            match dom
                .world()
                .get::<&elidex_custom_elements::CustomElementState>(entity)
            {
                Ok(state) => matches!(state.state, elidex_custom_elements::CEState::Custom),
                Err(_) => true,
            }
        }
        _ => false,
    }
}

/// Match form-related pseudo-classes against an entity.
fn match_form_pseudo_class(name: &str, entity: Entity, dom: &EcsDom) -> bool {
    match name {
        // HTML §4.16.3 matches actually disabled elements. The tag filter below
        // currently covers button, input, select and textarea.
        "disabled" => {
            is_disableable_element(entity, dom)
                && form_element_state(entity, dom)
                    .is_some_and(|s| s.contains(ElementState::DISABLED))
        }
        // HTML §4.16.3 defines the checkbox, radio group and progress cases.
        "indeterminate" => {
            is_indeterminate_candidate(entity, dom)
                && form_element_state(entity, dom)
                    .is_some_and(|s| s.contains(ElementState::INDETERMINATE))
        }
        // HTML §4.16.3 defines the candidates for :valid and :invalid.
        "valid" | "invalid" => {
            if let Some(s) = form_element_state(entity, dom) {
                state_flag_for_pseudo(name).is_some_and(|f| s.contains(f))
            } else {
                // The matcher currently treats output as valid. HTML §4.10.2
                // excludes it from the submittable elements considered by §4.10.21.1.
                name == "valid"
                    && dom
                        .world()
                        .get::<&TagType>(entity)
                        .is_ok_and(|t| t.0 == "output")
            }
        }
        // :checked matches <input type=checkbox|radio> AND <option selected>.
        "checked" => {
            if is_checkable_element(entity, dom) {
                form_element_state(entity, dom).is_some_and(|s| s.contains(ElementState::CHECKED))
            } else {
                dom.world()
                    .get::<&TagType>(entity)
                    .is_ok_and(|t| t.0 == "option")
                    && dom
                        .world()
                        .get::<&Attributes>(entity)
                        .is_ok_and(|a| a.contains("selected"))
            }
        }
        // :required only matches input/select/textarea (HTML §4.16.3 Pseudo-classes).
        "required" => {
            is_requirable_element(entity, dom)
                && form_element_state(entity, dom)
                    .is_some_and(|s| s.contains(ElementState::REQUIRED))
        }
        "enabled" => {
            // HTML §4.16.3 also includes optgroup, option, fieldset and
            // form-associated custom elements among the candidates for :enabled.
            is_disableable_element(entity, dom)
                && form_element_state(entity, dom)
                    .is_some_and(|s| !s.contains(ElementState::DISABLED))
        }
        // :optional only matches input/select/textarea (same constraint as :required).
        "optional" => {
            is_requirable_element(entity, dom)
                && form_element_state(entity, dom)
                    .is_some_and(|s| !s.contains(ElementState::REQUIRED))
        }
        "read-only" => {
            if let Some(s) = form_element_state(entity, dom) {
                s.contains(ElementState::READ_ONLY) || s.contains(ElementState::DISABLED)
            } else {
                dom.world().get::<&TagType>(entity).is_ok() && !dom.is_contenteditable(entity)
            }
        }
        "read-write" => {
            if let Some(s) = form_element_state(entity, dom) {
                !s.contains(ElementState::READ_ONLY) && !s.contains(ElementState::DISABLED)
            } else {
                dom.is_contenteditable(entity)
            }
        }
        _ => false,
    }
}

/// Match an attribute selector against an entity.
///
/// Attribute names are compared case-sensitively. Both the selector name
/// (lowercased during parse) and the DOM attribute name (lowercased by
/// html5ever) are stored in lowercase, so this is effectively
/// case-insensitive for HTML documents.
fn match_attr(
    name: &str,
    matcher: Option<&AttributeMatcher>,
    entity: Entity,
    dom: &EcsDom,
) -> bool {
    dom.world()
        .get::<&Attributes>(entity)
        .is_ok_and(|attrs| match matcher {
            None => attrs.get(name).is_some(),
            Some(m) => attrs.get(name).is_some_and(|v| match_attribute(m, v)),
        })
}

/// Match a compound selector in forward (parse) order.
///
/// Used for `:not()` inner selectors, which contain only simple selectors
/// (no combinators) stored in parse order.
pub(super) fn match_compound_forward(
    components: &[SelectorComponent],
    entity: Entity,
    dom: &EcsDom,
    host: Option<Entity>,
) -> bool {
    components
        .iter()
        .all(|c| match_simple(c, entity, dom, host))
}

/// Map a dynamic pseudo-class name to its `ElementState` flag bit.
fn state_flag_for_pseudo(name: &str) -> Option<u16> {
    match name {
        "hover" => Some(ElementState::HOVER),
        "focus" => Some(ElementState::FOCUS),
        "active" => Some(ElementState::ACTIVE),
        "link" => Some(ElementState::LINK),
        "visited" => Some(ElementState::VISITED),
        "disabled" => Some(ElementState::DISABLED),
        "checked" => Some(ElementState::CHECKED),
        "required" => Some(ElementState::REQUIRED),
        "indeterminate" => Some(ElementState::INDETERMINATE),
        "valid" => Some(ElementState::VALID),
        "invalid" => Some(ElementState::INVALID),
        _ => None,
    }
}

/// Check if an entity is a form element that can be disabled/enabled.
fn is_form_element(entity: Entity, dom: &EcsDom) -> bool {
    dom.world().get::<&TagType>(entity).is_ok_and(|t| {
        matches!(
            t.0.as_str(),
            "input"
                | "button"
                | "textarea"
                | "select"
                | "fieldset"
                | "progress"
                | "meter"
                | "output"
        )
    })
}

/// Check if an entity is a checkable form element (`<input type=checkbox|radio>`).
///
/// Per CSS Selectors L4, `:checked` only matches these input types (plus `<option>`
/// which is handled separately).
fn is_checkable_element(entity: Entity, dom: &EcsDom) -> bool {
    let Ok(tag) = dom.world().get::<&TagType>(entity) else {
        return false;
    };
    if tag.0 != "input" {
        return false;
    }
    dom.world().get::<&Attributes>(entity).is_ok_and(|a| {
        a.get("type")
            .and_then(DomString::as_scalar)
            .is_some_and(|t| t.eq_ignore_ascii_case("checkbox") || t.eq_ignore_ascii_case("radio"))
    })
}

/// Filter by the input types and element names listed for `:indeterminate` in HTML §4.16.3.
fn is_indeterminate_candidate(entity: Entity, dom: &EcsDom) -> bool {
    let Ok(tag) = dom.world().get::<&TagType>(entity) else {
        return false;
    };
    match tag.0.as_str() {
        "progress" => true,
        "input" => is_checkable_element(entity, dom),
        _ => false,
    }
}

/// Element types currently checked for enabled and disabled state by this matcher.
fn is_disableable_element(entity: Entity, dom: &EcsDom) -> bool {
    dom.world()
        .get::<&TagType>(entity)
        .is_ok_and(|t| matches!(t.0.as_str(), "input" | "button" | "textarea" | "select"))
}

fn has_word(value: &DomString, word: &str) -> bool {
    if let Some(s) = value.as_scalar() {
        return s.split_ascii_whitespace().any(|part| part == word);
    }
    value.ascii_whitespace_tokens().any(|part| part == word)
}

/// Keep the scalar fast path. An isolated unit cannot equal any scalar
/// selector character, but other parts of the value can still match.
fn match_attribute(matcher: &AttributeMatcher, value: &DomString) -> bool {
    let Some(value) = value.as_scalar() else {
        let units: Vec<_> = value.units().collect();
        return match matcher {
            AttributeMatcher::Exact(_) => false,
            AttributeMatcher::Includes(word) => has_word(value, word),
            AttributeMatcher::DashMatch(p) => {
                units.starts_with(&p.encode_utf16().chain([45]).collect::<Vec<_>>())
            }
            AttributeMatcher::Prefix(p) => units.starts_with(&p.encode_utf16().collect::<Vec<_>>()),
            AttributeMatcher::Suffix(s) => units.ends_with(&s.encode_utf16().collect::<Vec<_>>()),
            AttributeMatcher::Substring(s) => {
                let needle: Vec<_> = s.encode_utf16().collect();
                needle.is_empty() || units.windows(needle.len()).any(|part| part == needle)
            }
        };
    };
    match matcher {
        AttributeMatcher::Exact(expected) => value == expected.as_str(),
        AttributeMatcher::Includes(word) => {
            value.split_ascii_whitespace().any(|w| w == word.as_str())
        }
        AttributeMatcher::DashMatch(prefix) => {
            value == prefix.as_str()
                || (value.starts_with(prefix.as_str())
                    && value.as_bytes().get(prefix.len()) == Some(&b'-'))
        }
        AttributeMatcher::Prefix(p) => value.starts_with(p.as_str()),
        AttributeMatcher::Suffix(s) => value.ends_with(s.as_str()),
        AttributeMatcher::Substring(sub) => value.contains(sub.as_str()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use elidex_ecs::{Attributes, EcsDom};

    #[test]
    fn disabled_does_not_match_non_form_element() {
        let mut dom = EcsDom::new();
        let div = dom.create_element_ownerless_fixture("div", Attributes::default());
        // Manually set DISABLED flag on a <div> — should NOT match :disabled.
        let mut es = ElementState::default();
        es.insert(ElementState::DISABLED);
        let _ = dom.world_mut().insert_one(div, es);

        assert!(!match_pseudo_class("disabled", div, &dom));
    }

    #[test]
    fn checked_does_not_match_non_form_element() {
        let mut dom = EcsDom::new();
        let div = dom.create_element_ownerless_fixture("div", Attributes::default());
        let mut es = ElementState::default();
        es.insert(ElementState::CHECKED);
        let _ = dom.world_mut().insert_one(div, es);

        assert!(!match_pseudo_class("checked", div, &dom));
    }

    #[test]
    fn disabled_matches_form_element() {
        let mut dom = EcsDom::new();
        let input = dom.create_element_ownerless_fixture("input", Attributes::default());
        let mut es = ElementState::default();
        es.insert(ElementState::DISABLED);
        let _ = dom.world_mut().insert_one(input, es);

        assert!(match_pseudo_class("disabled", input, &dom));
    }

    #[test]
    fn enabled_matches_non_disabled_form_element() {
        let mut dom = EcsDom::new();
        let input = dom.create_element_ownerless_fixture("input", Attributes::default());
        let _ = dom.world_mut().insert_one(input, ElementState::default());

        assert!(match_pseudo_class("enabled", input, &dom));
    }

    #[test]
    fn enabled_does_not_match_non_form_element() {
        let mut dom = EcsDom::new();
        let div = dom.create_element_ownerless_fixture("div", Attributes::default());
        let _ = dom.world_mut().insert_one(div, ElementState::default());

        assert!(!match_pseudo_class("enabled", div, &dom));
    }

    #[test]
    fn required_matches_form_element_with_flag() {
        let mut dom = EcsDom::new();
        let input = dom.create_element_ownerless_fixture("input", Attributes::default());
        let mut es = ElementState::default();
        es.insert(ElementState::REQUIRED);
        let _ = dom.world_mut().insert_one(input, es);
        assert!(match_pseudo_class("required", input, &dom));
    }

    #[test]
    fn optional_matches_form_element_without_required() {
        let mut dom = EcsDom::new();
        let input = dom.create_element_ownerless_fixture("input", Attributes::default());
        let _ = dom.world_mut().insert_one(input, ElementState::default());
        assert!(match_pseudo_class("optional", input, &dom));
    }

    #[test]
    fn valid_invalid_pseudo_classes() {
        let mut dom = EcsDom::new();
        let input = dom.create_element_ownerless_fixture("input", Attributes::default());
        let mut es = ElementState::default();
        es.insert(ElementState::VALID);
        let _ = dom.world_mut().insert_one(input, es);
        assert!(match_pseudo_class("valid", input, &dom));
        assert!(!match_pseudo_class("invalid", input, &dom));
    }

    #[test]
    fn read_only_read_write_pseudo_classes() {
        let mut dom = EcsDom::new();
        let input = dom.create_element_ownerless_fixture("input", Attributes::default());
        let mut es = ElementState::default();
        es.insert(ElementState::READ_ONLY);
        let _ = dom.world_mut().insert_one(input, es);
        assert!(match_pseudo_class("read-only", input, &dom));
        assert!(!match_pseudo_class("read-write", input, &dom));
    }

    #[test]
    fn disabled_matches_read_only_not_read_write() {
        let mut dom = EcsDom::new();
        let input = dom.create_element_ownerless_fixture("input", Attributes::default());
        let mut es = ElementState::default();
        es.insert(ElementState::DISABLED);
        let _ = dom.world_mut().insert_one(input, es);
        // Disabled elements are :read-only and not :read-write per HTML spec.
        assert!(match_pseudo_class("read-only", input, &dom));
        assert!(!match_pseudo_class("read-write", input, &dom));
    }

    #[test]
    fn indeterminate_matches_checkbox() {
        let mut dom = EcsDom::new();
        let mut attrs = Attributes::default();
        attrs.set("type", "checkbox");
        let input = dom.create_element_ownerless_fixture("input", attrs);
        let mut es = ElementState::default();
        es.insert(ElementState::INDETERMINATE);
        let _ = dom.world_mut().insert_one(input, es);
        assert!(match_pseudo_class("indeterminate", input, &dom));
    }

    #[test]
    fn fieldset_does_not_match_enabled_disabled() {
        // The current matcher skips fieldset. HTML §4.16.3 includes it.
        let mut dom = EcsDom::new();
        let fs = dom.create_element_ownerless_fixture("fieldset", Attributes::default());
        let mut es = ElementState::default();
        es.insert(ElementState::DISABLED);
        let _ = dom.world_mut().insert_one(fs, es);
        assert!(!match_pseudo_class("disabled", fs, &dom));
        assert!(!match_pseudo_class("enabled", fs, &dom));
    }

    #[test]
    fn required_does_not_match_non_form() {
        let mut dom = EcsDom::new();
        let div = dom.create_element_ownerless_fixture("div", Attributes::default());
        let mut es = ElementState::default();
        es.insert(ElementState::REQUIRED);
        let _ = dom.world_mut().insert_one(div, es);
        assert!(!match_pseudo_class("required", div, &dom));
    }

    #[test]
    fn required_does_not_match_fieldset() {
        let mut dom = EcsDom::new();
        let fs = dom.create_element_ownerless_fixture("fieldset", Attributes::default());
        let mut es = ElementState::default();
        es.insert(ElementState::REQUIRED);
        let _ = dom.world_mut().insert_one(fs, es);
        assert!(!match_pseudo_class("required", fs, &dom));
    }

    #[test]
    fn checked_matches_option_selected() {
        let mut dom = EcsDom::new();
        let mut attrs = Attributes::default();
        attrs.set("selected", "");
        let option = dom.create_element_ownerless_fixture("option", attrs);
        assert!(match_pseudo_class("checked", option, &dom));
    }

    #[test]
    fn checked_does_not_match_option_without_selected() {
        let mut dom = EcsDom::new();
        let option = dom.create_element_ownerless_fixture("option", Attributes::default());
        assert!(!match_pseudo_class("checked", option, &dom));
    }

    #[test]
    fn read_only_matches_non_form_without_contenteditable() {
        let mut dom = EcsDom::new();
        let div = dom.create_element_ownerless_fixture("div", Attributes::default());
        assert!(match_pseudo_class("read-only", div, &dom));
    }

    #[test]
    fn read_write_matches_contenteditable() {
        let mut dom = EcsDom::new();
        let mut attrs = Attributes::default();
        attrs.set("contenteditable", "true");
        let div = dom.create_element_ownerless_fixture("div", attrs);
        assert!(match_pseudo_class("read-write", div, &dom));
        assert!(!match_pseudo_class("read-only", div, &dom));
    }

    #[test]
    fn enabled_does_not_match_anchor_with_href() {
        // Per WHATWG HTML spec, :enabled does NOT match <a>/<area>/<link>.
        // These elements are reachable via :any-link/:link instead.
        let mut dom = EcsDom::new();
        let mut attrs = Attributes::default();
        attrs.set("href", "https://example.com");
        let a = dom.create_element_ownerless_fixture("a", attrs);
        assert!(!match_pseudo_class("enabled", a, &dom));
    }

    #[test]
    fn enabled_matches_button_without_form() {
        // <button> is :enabled even without a parent <form>.
        let mut dom = EcsDom::new();
        let btn = dom.create_element_ownerless_fixture("button", Attributes::default());
        let _ = dom.world_mut().insert_one(btn, ElementState::default());
        assert!(match_pseudo_class("enabled", btn, &dom));
        assert!(!match_pseudo_class("disabled", btn, &dom));
    }

    #[test]
    fn read_only_not_contenteditable_empty_value() {
        // contenteditable="" is equivalent to "true".
        let mut dom = EcsDom::new();
        let mut attrs = Attributes::default();
        attrs.set("contenteditable", "");
        let div = dom.create_element_ownerless_fixture("div", attrs);
        assert!(match_pseudo_class("read-write", div, &dom));
    }
}
