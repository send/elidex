//! Selector matching: right-to-left component matching against the DOM.

use elidex_ecs::{
    Attributes, EcsDom, ElementState, Entity, NodeKind, ShadowRoot, TagType, TextContent,
};

use elidex_plugin::DomString;

use super::rank::{self, Mode};
use super::traverse::{
    is_root_element, is_type_endpoint, matches_position, matches_type_position,
    prev_element_sibling,
};
use super::types::{AttributeCase, AttributeMatcher, NthDirection, PseudoClass, SelectorComponent};
use super::{AnPlusB, Selector};

// CSS Shadow 1 §3.2.2, §3.2.4: only the shadow tree sees its host as
// featureless. A ::slotted() argument walks the assigned element's physical
// tree while retaining the stylesheet's host identity for :host.
#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) enum Host {
    Shadow(Entity),
    Slotted(Entity),
}

/// Recursive right-to-left selector matching.
pub(super) fn match_components(
    components: &[SelectorComponent],
    entity: Entity,
    dom: &EcsDom,
    host: Option<Host>,
) -> bool {
    local(components, entity, dom, host, &mut Mode::Direct).expect("direct match")
}

// None means that a membership probe needs traversal. Do not evaluate a
// later test or alternative until that decision is known.
pub(super) fn local<'s>(
    components: &'s [SelectorComponent],
    entity: Entity,
    dom: &EcsDom,
    host: Option<Host>,
    mode: &mut Mode<'_, 's>,
) -> Option<bool> {
    for (idx, component) in components.iter().enumerate() {
        if rank::shifts_subject(component) {
            // CSS Shadow 1 §3.2.2–3: in its own shadow tree the host
            // replaces the root. :host() arguments use the containing tree.
            if host == Some(Host::Shadow(entity)) {
                return Some(false);
            }
            return mode.shift(&components[idx..], entity, dom, host);
        }
        if !match_simple(component, entity, dom, host, mode)? {
            return Some(false);
        }
    }
    Some(true)
}

// Combinators always enter the left side with a fresh subject.
pub(super) fn shift(
    components: &[SelectorComponent],
    entity: Entity,
    dom: &EcsDom,
    host: Option<Host>,
    ancestor: bool,
) -> bool {
    let left = |node| {
        #[cfg(test)]
        if ancestor
            && matches!(
                components[0],
                SelectorComponent::Child | SelectorComponent::Descendant
            )
        {
            rank::stats::record(|s| s.ancestors += 1);
        }
        let mut mode = if ancestor {
            Mode::Ancestor
        } else {
            Mode::Direct
        };
        local(&components[1..], node, dom, host, &mut mode).expect("shifted subject")
    };
    match &components[0] {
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
                if dom.is_element(ancestor) && left(ancestor) {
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
            if !dom.is_element(parent) {
                return false;
            }
            left(parent)
        }
        SelectorComponent::AdjacentSibling => prev_element_sibling(dom, entity).is_some_and(left),
        SelectorComponent::GeneralSibling => {
            let mut current = prev_element_sibling(dom, entity);
            while let Some(sib) = current {
                if left(sib) {
                    return true;
                }
                current = prev_element_sibling(dom, sib);
            }
            false
        }
        _ => unreachable!("only combinators shift the subject"),
    }
}

pub(super) fn member<'s>(
    list: Option<&'s [Selector]>,
    entity: Entity,
    dom: &EcsDom,
    host: Option<Host>,
    mode: &mut Mode<'_, 's>,
) -> Option<bool> {
    let Some(list) = list else { return Some(true) };
    alternatives(list, entity, dom, host, mode, false)
}

fn alternatives<'s>(
    list: &'s [Selector],
    entity: Entity,
    dom: &EcsDom,
    host: Option<Host>,
    mode: &mut Mode<'_, 's>,
    featureless: bool,
) -> Option<bool> {
    for branch in list {
        if featureless && !branch.allows_shadow_host() {
            continue;
        }
        #[cfg(test)]
        if !matches!(mode, Mode::Probe)
            && list
                .get(1)
                .is_some_and(|second| std::ptr::eq(second, branch))
        {
            rank::stats::record(|s| s.second += 1);
        }
        let matched = if branch.components.is_empty() {
            branch.pseudo_element.is_some()
        } else {
            local(&branch.components, entity, dom, host, mode)?
        };
        if matched {
            return Some(true);
        }
    }
    Some(false)
}

impl NthDirection {
    fn step(self) -> fn(&EcsDom, Entity) -> Option<Entity> {
        match self {
            Self::FromStart => EcsDom::prev_element_sibling,
            Self::FromEnd => EcsDom::next_element_sibling,
        }
    }
}

/// Match a single simple selector (non-combinator) against an entity.
fn match_simple<'s>(
    component: &'s SelectorComponent,
    entity: Entity,
    dom: &EcsDom,
    host: Option<Host>,
    mode: &mut Mode<'_, 's>,
) -> Option<bool> {
    Some(match component {
        SelectorComponent::MatchesAny(_, list) => {
            return alternatives(
                list,
                entity,
                dom,
                host,
                mode,
                host == Some(Host::Shadow(entity)),
            )
        }
        SelectorComponent::Not(inner) => !local(inner, entity, dom, host, mode)?,
        SelectorComponent::Universal => true,
        SelectorComponent::HtmlNamespace => dom.is_html_namespace(entity),
        SelectorComponent::Tag(tag) => dom.has_tag(entity, tag.html_key()),
        SelectorComponent::Class(class) => dom
            .world()
            .get::<&Attributes>(entity)
            .is_ok_and(|attrs| attrs.get("class").is_some_and(|c| has_word(c, class))),
        SelectorComponent::Id(id) => dom
            .world()
            .get::<&Attributes>(entity)
            .is_ok_and(|attrs| attrs.get("id").is_some_and(|v| v == id.as_str())),
        SelectorComponent::PseudoClass(
            PseudoClass::FirstChild | PseudoClass::LastChild | PseudoClass::OnlyChild,
        ) if matches!(mode, Mode::Probe) => return None,
        SelectorComponent::PseudoClass(pseudo) if rank::typed_endpoint(*pseudo) => {
            return mode.typed(component, entity, dom, || {
                match_pseudo_class(*pseudo, entity, dom)
            });
        }
        SelectorComponent::PseudoClass(pseudo) => match_pseudo_class(*pseudo, entity, dom),
        SelectorComponent::NthOfType { direction, formula } => {
            return mode.typed(component, entity, dom, || {
                matches_type_position(dom, entity, direction.step(), *formula)
            });
        }
        SelectorComponent::NthChild {
            direction,
            formula,
            filter,
        } => {
            // Selectors 4 §13.3.1–2: filter inclusive siblings before counting.
            if !dom.is_element(entity) {
                return Some(false);
            }
            let list = filter.as_deref();
            if *formula == AnPlusB::IDENTITY {
                #[cfg(test)]
                if !matches!(mode, Mode::Probe) {
                    rank::stats::record(|s| s.identity += 1);
                }
                return member(list, entity, dom, host, mode);
            }
            match mode {
                Mode::Probe => {
                    return if member(list, entity, dom, host, mode)? {
                        None
                    } else {
                        Some(false)
                    }
                }
                Mode::Stream(pass, _, i) => pass.child(component, list, entity, *i, dom, host),
                Mode::Direct | Mode::Ancestor if list.is_some_and(rank::nested) => {
                    rank::root(component, list, entity, dom, host)
                }
                Mode::Direct | Mode::Ancestor => {
                    let qualifies = |node| {
                        #[cfg(test)]
                        if list.is_some() {
                            rank::stats::record(|s| s.filtered += 1);
                        }
                        member(list, node, dom, host, &mut Mode::Direct).expect("direct membership")
                    };
                    qualifies(entity)
                        && matches_position(dom, entity, direction.step(), qualifies, *formula)
                }
            }
        }
        SelectorComponent::Attribute {
            name,
            matcher,
            case,
        } => match_attr(name.html_key(), matcher.as_ref(), *case, entity, dom),
        SelectorComponent::Host | SelectorComponent::HostFunction(_) => {
            matches!(host, Some(Host::Shadow(id) | Host::Slotted(id)) if id == entity)
                && match component {
                    SelectorComponent::HostFunction(inner) => {
                        // CSS Shadow 1 §3.2.3: the argument sees the host's
                        // containing tree, never the root it exposes.
                        let root = dom.find_tree_root(entity);
                        let outer = dom.shadow_host(root).filter(|&candidate| {
                            dom.checked_shadow_root(candidate) == Ok(Some(root))
                        });
                        local(inner, entity, dom, outer.map(Host::Shadow), mode)?
                    }
                    _ => true,
                }
        }
        // match_components handles combinators; ::slotted() needs its originating slot.
        _ => false,
    })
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

/// `a` and `area` elements with an `href` attribute match `:link` (WHATWG HTML §4.16.3; an
/// SVG `a` also by `xlink:href`). No link is treated as visited.
fn is_link(entity: Entity, dom: &EcsDom) -> bool {
    (dom.has_tag(entity, "a") || dom.has_tag(entity, "area"))
        && dom.has_attribute(entity, dom.href_reference_name(entity))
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
    // A text node is allowed only if its data is entirely document white space (an
    // empty-string text node trivially qualifies).
    let is_content_text = |child: Entity| {
        dom.node_kind(child) == Some(NodeKind::Text)
            && !dom
                .world()
                .get::<&TextContent>(child)
                .is_ok_and(|tc| tc.0.to_scalar().chars().all(is_document_white_space))
    };
    let mut has_content_text = false;
    for child in dom.children_iter(entity) {
        match dom.node_kind(child) {
            // Comments / PIs / doctype do not affect emptiness.
            Some(NodeKind::Comment | NodeKind::ProcessingInstruction | NodeKind::DocumentType) => {}
            Some(NodeKind::Text) => has_content_text |= is_content_text(child),
            // Element children make it non-empty. (CDATA sections are also
            // content nodes per §13.2, but the engine never builds a
            // `NodeKind::CdataSection` tree node — the parser emits CDATA as
            // text — so they cannot reach here; if a CDATA constructor is ever
            // added, give it the same whitespace-only treatment as `Text`.)
            _ => return false,
        }
    }
    // `::before` and `::after` text is not in the document tree: only authored text counts.
    if has_content_text {
        has_content_text = false;
        dom.visit_authored_children(entity, |child| has_content_text |= is_content_text(child));
    }
    !has_content_text
}

fn match_pseudo_class(pseudo: PseudoClass, entity: Entity, dom: &EcsDom) -> bool {
    let has_state = |flag| {
        dom.world()
            .get::<&ElementState>(entity)
            .is_ok_and(|s| s.contains(flag))
    };
    match pseudo {
        PseudoClass::Root => is_root_element(entity, dom),
        // Selectors 4 §13.3 counts inclusive siblings. A parentless element
        // is first, last and only, while a non-element never qualifies.
        PseudoClass::FirstChild => {
            dom.is_element(entity) && dom.prev_element_sibling(entity).is_none()
        }
        PseudoClass::LastChild => {
            dom.is_element(entity) && dom.next_element_sibling(entity).is_none()
        }
        PseudoClass::OnlyChild => {
            dom.is_element(entity)
                && dom.prev_element_sibling(entity).is_none()
                && dom.next_element_sibling(entity).is_none()
        }
        PseudoClass::FirstOfType => is_type_endpoint(dom, entity, EcsDom::prev_element_sibling),
        PseudoClass::LastOfType => is_type_endpoint(dom, entity, EcsDom::next_element_sibling),
        PseudoClass::OnlyOfType => {
            is_type_endpoint(dom, entity, EcsDom::prev_element_sibling)
                && is_type_endpoint(dom, entity, EcsDom::next_element_sibling)
        }
        PseudoClass::Empty => matches_empty(entity, dom),
        PseudoClass::Hover => has_state(ElementState::HOVER),
        PseudoClass::Focus => has_state(ElementState::FOCUS),
        PseudoClass::Active => has_state(ElementState::ACTIVE),
        PseudoClass::Link => is_link(entity, dom),
        PseudoClass::Visited => has_state(ElementState::VISITED),
        // Selectors Level 4 §5.4 delegates :defined to the host language.
        // HTML §4.16.3 uses DOM §4.9’s defined states: uncustomized and custom.
        // A missing component represents an uncustomized built-in.
        PseudoClass::Defined => {
            match dom
                .world()
                .get::<&elidex_custom_elements::CustomElementState>(entity)
            {
                Ok(state) => state.state.is_defined(),
                Err(_) => true,
            }
        }
        // HTML §4.16.3 matches actually disabled elements. The tag filter below
        // currently covers button, input, select and textarea.
        PseudoClass::Disabled => {
            is_disableable_element(entity, dom)
                && form_element_state(entity, dom)
                    .is_some_and(|s| s.contains(ElementState::DISABLED))
        }
        // HTML §4.16.3 defines the checkbox, radio group and progress cases.
        PseudoClass::Indeterminate => {
            is_indeterminate_candidate(entity, dom)
                && form_element_state(entity, dom)
                    .is_some_and(|s| s.contains(ElementState::INDETERMINATE))
        }
        PseudoClass::Valid => matches_validity(entity, dom, ElementState::VALID),
        PseudoClass::Invalid => matches_validity(entity, dom, ElementState::INVALID),
        // :checked matches <input type=checkbox|radio> AND <option selected>.
        PseudoClass::Checked => {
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
        PseudoClass::Required => {
            is_requirable_element(entity, dom)
                && form_element_state(entity, dom)
                    .is_some_and(|s| s.contains(ElementState::REQUIRED))
        }
        PseudoClass::Enabled => {
            // HTML §4.16.3 also includes optgroup, option, fieldset and
            // form-associated custom elements among the candidates for :enabled.
            is_disableable_element(entity, dom)
                && form_element_state(entity, dom)
                    .is_some_and(|s| !s.contains(ElementState::DISABLED))
        }
        // :optional only matches input/select/textarea (same constraint as :required).
        PseudoClass::Optional => {
            is_requirable_element(entity, dom)
                && form_element_state(entity, dom)
                    .is_some_and(|s| !s.contains(ElementState::REQUIRED))
        }
        PseudoClass::ReadOnly => {
            if let Some(s) = form_element_state(entity, dom) {
                s.contains(ElementState::READ_ONLY) || s.contains(ElementState::DISABLED)
            } else {
                dom.world().get::<&TagType>(entity).is_ok() && !dom.is_contenteditable(entity)
            }
        }
        PseudoClass::ReadWrite => {
            if let Some(s) = form_element_state(entity, dom) {
                !s.contains(ElementState::READ_ONLY) && !s.contains(ElementState::DISABLED)
            } else {
                dom.is_contenteditable(entity)
            }
        }
    }
}

// HTML §4.16.3 defines the candidates for :valid and :invalid.
fn matches_validity(entity: Entity, dom: &EcsDom, flag: u16) -> bool {
    if let Some(state) = form_element_state(entity, dom) {
        state.contains(flag)
    } else {
        // The matcher currently treats output as valid. HTML §4.10.2
        // excludes it from the submittable elements considered by §4.10.21.1.
        flag == ElementState::VALID
            && dom
                .world()
                .get::<&TagType>(entity)
                .is_ok_and(|t| t.0 == "output")
    }
}

/// HTML §4.16.2. These names apply even where the attribute has no effect.
/// As in EcsDom::resolve_attribute_qname, the DOM currently represents HTML
/// documents with HTML, SVG and MathML elements.
fn html_insensitive_value(name: &str) -> bool {
    matches!(
        name,
        "accept"
            | "accept-charset"
            | "align"
            | "alink"
            | "axis"
            | "bgcolor"
            | "charset"
            | "checked"
            | "clear"
            | "codetype"
            | "color"
            | "compact"
            | "declare"
            | "defer"
            | "dir"
            | "direction"
            | "disabled"
            | "enctype"
            | "face"
            | "frame"
            | "hreflang"
            | "http-equiv"
            | "lang"
            | "language"
            | "link"
            | "media"
            | "method"
            | "multiple"
            | "nohref"
            | "noresize"
            | "noshade"
            | "nowrap"
            | "readonly"
            | "rel"
            | "rev"
            | "rules"
            | "scope"
            | "scrolling"
            | "selected"
            | "shape"
            | "target"
            | "text"
            | "type"
            | "valign"
            | "valuetype"
            | "vlink"
    )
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
    case: AttributeCase,
    entity: Entity,
    dom: &EcsDom,
) -> bool {
    dom.world()
        .get::<&Attributes>(entity)
        .is_ok_and(|attrs| match matcher {
            None => attrs.get(name).is_some(),
            Some(m) => attrs.get(name).is_some_and(|v| {
                let insensitive = match case {
                    AttributeCase::Default => {
                        html_insensitive_value(name) && dom.is_html_namespace(entity)
                    }
                    AttributeCase::Insensitive => true,
                    AttributeCase::Sensitive => false,
                };
                if !insensitive {
                    return match_attribute(m, v);
                }
                if let AttributeMatcher::Exact(expected) = m {
                    return v
                        .as_scalar()
                        .is_some_and(|s| s.eq_ignore_ascii_case(expected));
                }
                let mut folded = m.clone();
                let (AttributeMatcher::Exact(s)
                | AttributeMatcher::Includes(s)
                | AttributeMatcher::DashMatch(s)
                | AttributeMatcher::Prefix(s)
                | AttributeMatcher::Suffix(s)
                | AttributeMatcher::Substring(s)) = &mut folded;
                s.make_ascii_lowercase();
                match_attribute(&folded, &v.to_ascii_lowercase())
            }),
        })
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

/// A condition on the subject itself that [`match_simple`] tests by equality.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Key<'a> {
    Id(&'a str),
    Class(&'a str),
    Type(&'a str),
}

impl Selector {
    /// A condition without which this selector does not match: an ID, else a class, else a
    /// type that stands directly in the subject compound, whose conditions hold together
    /// (Selectors 4 §3.1). An argument of a pseudo-class is an alternative, a negation or a
    /// condition on another element, and gives none. The subject of a selector with `:host`
    /// or `::slotted()` is not the element of the document loop, so it has none either.
    pub(crate) fn key(&self) -> Option<Key<'_>> {
        if self.has_host() || self.has_slotted() {
            return None;
        }
        let strength = |key: &Key<'_>| match key {
            Key::Id(_) => 0,
            Key::Class(_) => 1,
            Key::Type(_) => 2,
        };
        self.components
            .iter()
            .take_while(|component| !rank::shifts_subject(component))
            .filter_map(|component| match component {
                SelectorComponent::Id(id) => Some(Key::Id(id)),
                SelectorComponent::Class(class) => Some(Key::Class(class)),
                SelectorComponent::Tag(tag) => Some(Key::Type(tag.html_key())),
                _ => None,
            })
            .min_by_key(strength)
    }
}

/// The kinds of [`Key`] that are asked for.
#[derive(Clone, Copy)]
pub(crate) struct Kinds {
    pub(crate) ids: bool,
    pub(crate) classes: bool,
    pub(crate) types: bool,
}

/// Every key of `kinds` that `entity` can satisfy. A word can come more than once. A type is
/// folded as [`Selector::key`] folds it, so that names which differ in case only are asked
/// together; which of them match is for [`match_simple`] to say.
pub(crate) fn visit_keys(
    entity: Entity,
    dom: &EcsDom,
    kinds: Kinds,
    mut visit: impl FnMut(Key<'_>),
) {
    if kinds.types {
        if let Ok(tag) = dom.world().get::<&TagType>(entity) {
            let folded = super::types::folded(&tag.0);
            visit(Key::Type(folded.as_deref().unwrap_or(&tag.0)));
        }
    }
    if !kinds.ids && !kinds.classes {
        return;
    }
    let Ok(attrs) = dom.world().get::<&Attributes>(entity) else {
        return;
    };
    if kinds.ids {
        if let Some(id) = attrs.get("id").and_then(DomString::as_scalar) {
            visit(Key::Id(id));
        }
    }
    if !kinds.classes {
        return;
    }
    let Some(class) = attrs.get("class") else {
        return;
    };
    if let Some(class) = class.as_scalar() {
        class
            .split_ascii_whitespace()
            .for_each(|word| visit(Key::Class(word)));
    } else {
        // An unpaired surrogate equals no selector, but the other words can.
        for word in class.ascii_whitespace_tokens() {
            if let Some(word) = word.as_scalar() {
                visit(Key::Class(word));
            }
        }
    }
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

        assert!(!match_pseudo_class(PseudoClass::Disabled, div, &dom));
    }

    #[test]
    fn checked_does_not_match_non_form_element() {
        let mut dom = EcsDom::new();
        let div = dom.create_element_ownerless_fixture("div", Attributes::default());
        let mut es = ElementState::default();
        es.insert(ElementState::CHECKED);
        let _ = dom.world_mut().insert_one(div, es);

        assert!(!match_pseudo_class(PseudoClass::Checked, div, &dom));
    }

    #[test]
    fn disabled_matches_form_element() {
        let mut dom = EcsDom::new();
        let input = dom.create_element_ownerless_fixture("input", Attributes::default());
        let mut es = ElementState::default();
        es.insert(ElementState::DISABLED);
        let _ = dom.world_mut().insert_one(input, es);

        assert!(match_pseudo_class(PseudoClass::Disabled, input, &dom));
    }

    #[test]
    fn enabled_matches_non_disabled_form_element() {
        let mut dom = EcsDom::new();
        let input = dom.create_element_ownerless_fixture("input", Attributes::default());
        let _ = dom.world_mut().insert_one(input, ElementState::default());

        assert!(match_pseudo_class(PseudoClass::Enabled, input, &dom));
    }

    #[test]
    fn enabled_does_not_match_non_form_element() {
        let mut dom = EcsDom::new();
        let div = dom.create_element_ownerless_fixture("div", Attributes::default());
        let _ = dom.world_mut().insert_one(div, ElementState::default());

        assert!(!match_pseudo_class(PseudoClass::Enabled, div, &dom));
    }

    #[test]
    fn required_matches_form_element_with_flag() {
        let mut dom = EcsDom::new();
        let input = dom.create_element_ownerless_fixture("input", Attributes::default());
        let mut es = ElementState::default();
        es.insert(ElementState::REQUIRED);
        let _ = dom.world_mut().insert_one(input, es);
        assert!(match_pseudo_class(PseudoClass::Required, input, &dom));
    }

    #[test]
    fn optional_matches_form_element_without_required() {
        let mut dom = EcsDom::new();
        let input = dom.create_element_ownerless_fixture("input", Attributes::default());
        let _ = dom.world_mut().insert_one(input, ElementState::default());
        assert!(match_pseudo_class(PseudoClass::Optional, input, &dom));
    }

    #[test]
    fn valid_invalid_pseudo_classes() {
        let mut dom = EcsDom::new();
        let input = dom.create_element_ownerless_fixture("input", Attributes::default());
        let mut es = ElementState::default();
        es.insert(ElementState::VALID);
        let _ = dom.world_mut().insert_one(input, es);
        assert!(match_pseudo_class(PseudoClass::Valid, input, &dom));
        assert!(!match_pseudo_class(PseudoClass::Invalid, input, &dom));
    }

    #[test]
    fn read_only_read_write_pseudo_classes() {
        let mut dom = EcsDom::new();
        let input = dom.create_element_ownerless_fixture("input", Attributes::default());
        let mut es = ElementState::default();
        es.insert(ElementState::READ_ONLY);
        let _ = dom.world_mut().insert_one(input, es);
        assert!(match_pseudo_class(PseudoClass::ReadOnly, input, &dom));
        assert!(!match_pseudo_class(PseudoClass::ReadWrite, input, &dom));
    }

    #[test]
    fn disabled_matches_read_only_not_read_write() {
        let mut dom = EcsDom::new();
        let input = dom.create_element_ownerless_fixture("input", Attributes::default());
        let mut es = ElementState::default();
        es.insert(ElementState::DISABLED);
        let _ = dom.world_mut().insert_one(input, es);
        // Disabled elements are :read-only and not :read-write per HTML spec.
        assert!(match_pseudo_class(PseudoClass::ReadOnly, input, &dom));
        assert!(!match_pseudo_class(PseudoClass::ReadWrite, input, &dom));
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
        assert!(match_pseudo_class(PseudoClass::Indeterminate, input, &dom));
    }

    #[test]
    fn fieldset_does_not_match_enabled_disabled() {
        // The current matcher skips fieldset. HTML §4.16.3 includes it.
        let mut dom = EcsDom::new();
        let fs = dom.create_element_ownerless_fixture("fieldset", Attributes::default());
        let mut es = ElementState::default();
        es.insert(ElementState::DISABLED);
        let _ = dom.world_mut().insert_one(fs, es);
        assert!(!match_pseudo_class(PseudoClass::Disabled, fs, &dom));
        assert!(!match_pseudo_class(PseudoClass::Enabled, fs, &dom));
    }

    #[test]
    fn required_does_not_match_non_form() {
        let mut dom = EcsDom::new();
        let div = dom.create_element_ownerless_fixture("div", Attributes::default());
        let mut es = ElementState::default();
        es.insert(ElementState::REQUIRED);
        let _ = dom.world_mut().insert_one(div, es);
        assert!(!match_pseudo_class(PseudoClass::Required, div, &dom));
    }

    #[test]
    fn required_does_not_match_fieldset() {
        let mut dom = EcsDom::new();
        let fs = dom.create_element_ownerless_fixture("fieldset", Attributes::default());
        let mut es = ElementState::default();
        es.insert(ElementState::REQUIRED);
        let _ = dom.world_mut().insert_one(fs, es);
        assert!(!match_pseudo_class(PseudoClass::Required, fs, &dom));
    }

    #[test]
    fn checked_matches_option_selected() {
        let mut dom = EcsDom::new();
        let mut attrs = Attributes::default();
        attrs.set("selected", "");
        let option = dom.create_element_ownerless_fixture("option", attrs);
        assert!(match_pseudo_class(PseudoClass::Checked, option, &dom));
    }

    #[test]
    fn checked_does_not_match_option_without_selected() {
        let mut dom = EcsDom::new();
        let option = dom.create_element_ownerless_fixture("option", Attributes::default());
        assert!(!match_pseudo_class(PseudoClass::Checked, option, &dom));
    }

    #[test]
    fn read_only_matches_non_form_without_contenteditable() {
        let mut dom = EcsDom::new();
        let div = dom.create_element_ownerless_fixture("div", Attributes::default());
        assert!(match_pseudo_class(PseudoClass::ReadOnly, div, &dom));
    }

    #[test]
    fn read_write_matches_contenteditable() {
        let mut dom = EcsDom::new();
        let mut attrs = Attributes::default();
        attrs.set("contenteditable", "true");
        let div = dom.create_element_ownerless_fixture("div", attrs);
        assert!(match_pseudo_class(PseudoClass::ReadWrite, div, &dom));
        assert!(!match_pseudo_class(PseudoClass::ReadOnly, div, &dom));
    }

    #[test]
    fn enabled_does_not_match_anchor_with_href() {
        // Per WHATWG HTML spec, :enabled does NOT match <a>/<area>/<link>.
        // These elements are reachable via :any-link/:link instead.
        let mut dom = EcsDom::new();
        let mut attrs = Attributes::default();
        attrs.set("href", "https://example.com");
        let a = dom.create_element_ownerless_fixture("a", attrs);
        assert!(!match_pseudo_class(PseudoClass::Enabled, a, &dom));
    }

    #[test]
    fn enabled_matches_button_without_form() {
        // <button> is :enabled even without a parent <form>.
        let mut dom = EcsDom::new();
        let btn = dom.create_element_ownerless_fixture("button", Attributes::default());
        let _ = dom.world_mut().insert_one(btn, ElementState::default());
        assert!(match_pseudo_class(PseudoClass::Enabled, btn, &dom));
        assert!(!match_pseudo_class(PseudoClass::Disabled, btn, &dom));
    }

    #[test]
    fn read_only_not_contenteditable_empty_value() {
        // contenteditable="" is equivalent to "true".
        let mut dom = EcsDom::new();
        let mut attrs = Attributes::default();
        attrs.set("contenteditable", "");
        let div = dom.create_element_ownerless_fixture("div", attrs);
        assert!(match_pseudo_class(PseudoClass::ReadWrite, div, &dom));
    }
}
