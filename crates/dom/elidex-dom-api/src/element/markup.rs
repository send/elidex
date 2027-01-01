//! Serialization for innerHTML, outerHTML, getHTML and XMLSerializer.
//!
//! WHATWG HTML §8.5.4 HTML serialization methods
//! §8.5.5 The innerHTML property
//! §8.5.6 The outerHTML property
//! §8.5.9 The XMLSerializer interface
//! §13.3 Serializing HTML fragments

use crate::serialization_sink::Sink;
use elidex_ecs::{Attributes, EcsDom, Entity, TextContent};
use elidex_plugin::DomString;
use elidex_script_session::ScriptingContext;

// ---------------------------------------------------------------------------
// innerHTML getter
// ---------------------------------------------------------------------------

/// Unconditional list for text_children_literal.
const RAW_TEXT_ELEMENTS: &[&str] = &[
    "style",
    "script",
    "xmp",
    "iframe",
    "noembed",
    "noframes",
    "plaintext",
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum EscapingMode {
    Text,
    Attribute,
}

/// HTML §13.3 "Escaping a string", steps 1–5. Process only input units
/// so the ampersands introduced by each replacement stay untouched.
fn push_escaped_string<S: Sink>(
    out: &mut S,
    units: impl Iterator<Item = u16>,
    mode: EscapingMode,
) -> Result<(), S::Error> {
    for unit in units {
        match unit {
            0x26 => out.units("&amp;".encode_utf16())?,
            0xa0 => out.units("&nbsp;".encode_utf16())?,
            0x3c => out.units("&lt;".encode_utf16())?,
            0x3e => out.units("&gt;".encode_utf16())?,
            0x22 if mode == EscapingMode::Attribute => out.units("&quot;".encode_utf16())?,
            _ => out.write(unit)?,
        }
    }
    Ok(())
}

/// HTML §8.5.5. Serialize children without shadow roots.
pub fn serialize_inner_html(
    entity: Entity,
    dom: &EcsDom,
    scripting: ScriptingContext,
) -> DomString {
    serialize_inner_html_with_options(entity, dom, &SerializeOptions::new(scripting))
}

/// HTML §8.5.6. Serialize the element and descendants without shadow roots.
pub fn serialize_outer_html(
    entity: Entity,
    dom: &EcsDom,
    scripting: ScriptingContext,
) -> DomString {
    serialize_outer_html_with_options(entity, dom, &SerializeOptions::new(scripting))
}

/// Serialize an element and its descendants with the caller's settings.
#[must_use]
pub fn serialize_outer_html_with_options(
    entity: Entity,
    dom: &EcsDom,
    opts: &SerializeOptions,
) -> DomString {
    serialize_outer(entity, dom, &Walk::html(opts))
}

/// HTML §8.5.9 XMLSerializer uses the HTML tree walk with DOM Parsing
/// §5.2.1.5 Text and §5.2.1.1.3 attribute escaping, including Text
/// under HTML raw-text parents. Remaining XML serialization rules
/// are tracked by `#11-domparser-xml-real-parsing`.
#[must_use]
pub fn serialize_node_to_string(
    entity: Entity,
    dom: &EcsDom,
    scripting: ScriptingContext,
) -> DomString {
    use elidex_ecs::NodeKind;
    let walk = Walk {
        opts: &SerializeOptions::new(scripting),
        escaping: CharacterEscaping::XmlSerialization,
    };
    match dom.node_kind(entity) {
        Some(NodeKind::Document | NodeKind::DocumentFragment) => {
            serialize_children(entity, dom, &walk)
        }
        _ => serialize_outer(entity, dom, &walk),
    }
}

/// HTML §13.3 inspects the Text parent. DOM Parsing §5.2.1.5 and
/// §5.2.1.1.3 select escaping by node data versus attribute value.
#[derive(Clone, Copy)]
enum CharacterEscaping {
    HtmlFragment,
    XmlSerialization,
}

struct Walk<'a> {
    opts: &'a SerializeOptions,
    escaping: CharacterEscaping,
}

impl<'a> Walk<'a> {
    /// HTML §13.3 step 5.2 (Text), HTML elements only (§2.1.3).
    fn text_children_literal(
        &self,
        dom: &EcsDom,
        parent: Entity,
        element: elidex_ecs::ExpandedNameRef<'_>,
    ) -> bool {
        let Some(name) = element.html_local() else {
            return false;
        };
        matches!(self.escaping, CharacterEscaping::HtmlFragment)
            && (RAW_TEXT_ELEMENTS.contains(&name)
                || (name == "noscript" && !self.opts.scripting.disabled_for(dom, parent)))
    }

    fn html(opts: &'a SerializeOptions) -> Self {
        Self {
            opts,
            escaping: CharacterEscaping::HtmlFragment,
        }
    }

    /// HTML §13.3 "serializes as void", steps 1 and 5 (Element).
    fn serializes_as_void(&self, element: elidex_ecs::ExpandedNameRef<'_>) -> bool {
        let Some(name) = element.local.as_scalar() else {
            return false;
        };
        let void = VOID_ELEMENTS.contains(&name);
        if matches!(self.escaping, CharacterEscaping::HtmlFragment) {
            (void || matches!(name, "basefont" | "bgsound" | "frame" | "keygen" | "param"))
                && element.html_local().is_some()
        } else {
            // Retain XMLSerializer's existing element syntax until #11-domparser-xml-real-parsing.
            void || name == "param"
        }
    }

    fn push_text_data<S: Sink>(
        &self,
        text: &DomString,
        in_raw_text: bool,
        html: &mut S,
    ) -> Result<(), S::Error> {
        match self.escaping {
            CharacterEscaping::HtmlFragment if in_raw_text => html.units(text.units())?,
            CharacterEscaping::HtmlFragment => {
                push_escaped_string(html, text.units(), EscapingMode::Text)?;
            }
            CharacterEscaping::XmlSerialization => {
                crate::xml_serialization::push_xml_text(html, text.units())?;
            }
        }
        Ok(())
    }

    fn push_attribute_value<S: Sink>(
        &self,
        html: &mut S,
        units: impl Iterator<Item = u16>,
    ) -> Result<(), S::Error> {
        match self.escaping {
            CharacterEscaping::HtmlFragment => {
                push_escaped_string(html, units, EscapingMode::Attribute)?;
            }
            CharacterEscaping::XmlSerialization => {
                crate::xml_serialization::push_xml_attribute_value(html, units)?;
            }
        }
        Ok(())
    }
}

fn serialize_outer(entity: Entity, dom: &EcsDom, walk: &Walk<'_>) -> DomString {
    DomString::from_units(serialize(Entry::Node(entity), dom, walk).html)
}

/// Options controlling shadow root visibility for [`serialize_inner_html_with_options`].
///
/// Per HTML §8.5.4 `Element.getHTML(options)` / `ShadowRoot.getHTML(options)`:
/// - `serializable_shadow_roots: true` emits a `<template shadowrootmode>`
///   element for any shadow root whose host is currently being serialized
///   AND whose `serializable` flag is set.
/// - `explicit_shadow_roots` is a set of shadow root entities that must
///   ALWAYS be emitted regardless of their `serializable` flag or mode
///   ("closed" included) — matches the spec's "regardless of whether or
///   not they are marked as serializable" clause.
#[derive(Clone, Debug)]
pub struct SerializeOptions {
    /// Settings for HTML §13.3 noscript Text parents.
    pub scripting: ScriptingContext,
    /// When true, serialize each visited shadow root whose `serializable`
    /// flag is set as a declarative `<template shadowrootmode>` child of
    /// its host (HTML §13.3 Serializing HTML fragments, with shadow roots).
    pub serializable_shadow_roots: bool,
    /// Force-emit declarative templates for these shadow root entities
    /// regardless of their `serializable` flag. (HTML §8.5.4 places no
    /// `mode` restriction on either path — both `Open` and `Closed`
    /// shadows may be serialized when their host opted in.)
    pub explicit_shadow_roots: std::collections::HashSet<Entity>,
}

impl SerializeOptions {
    /// Exclude shadow roots unless explicitly requested.
    #[must_use]
    pub fn new(scripting: ScriptingContext) -> Self {
        Self {
            scripting,
            serializable_shadow_roots: false,
            explicit_shadow_roots: std::collections::HashSet::new(),
        }
    }
}

/// Serialize children with the caller's shadow root selection.
///
/// Per HTML §13.3 Serializing HTML fragments, with shadow roots, when
/// `entity` is itself a shadow host whose shadow root should be
/// emitted (see [`SerializeOptions`]), the declarative
/// `<template shadowrootmode>` is written *first*, ahead of the
/// light-tree children. This ordering matches the spec's "shadow
/// roots are serialized as the first child of their host" rule and
/// lets the output round-trip when it is parsed under a parent, e.g.
/// `wrap.setHTMLUnsafe('<div>' + html + '</div>')`. `host.setHTMLUnsafe(
/// host.getHTML(opts))` itself yields a plain `<template>` child and no shadow
/// root: the output's top-level template is hostIsRoot (§13.2.6.4.4), so a
/// declarative template re-attaches only where a host element sits above it.
pub fn serialize_inner_html_with_options(
    entity: Entity,
    dom: &EcsDom,
    opts: &SerializeOptions,
) -> DomString {
    serialize_children(entity, dom, &Walk::html(opts))
}

fn serialize_children(entity: Entity, dom: &EcsDom, walk: &Walk<'_>) -> DomString {
    DomString::from_units(serialize(Entry::Contents(entity), dom, walk).html)
}

#[derive(Clone, Copy)]
enum Entry {
    Node(Entity),
    Contents(Entity),
}

/// A cursor saves only the next exposed sibling, even for wide child lists.
/// End tags resume from the stack because template and shadow content can
/// belong to a different tree from the element being closed.
enum Action {
    Siblings { next: Entity, literal: bool },
    EndElement(Entity),
    EndTemplate,
}

#[derive(Default)]
struct Output<S = Vec<u16>> {
    html: S,
    #[cfg(test)]
    visited: usize,
    #[cfg(test)]
    peak: usize,
}

/// HTML §13.3 steps 1–6. All descendants, including selected shadow
/// contents, enter through the same loop. Only open ancestors retain work.
fn serialize(entry: Entry, dom: &EcsDom, walk: &Walk<'_>) -> Output {
    let mut out = Output::default();
    let Ok(()) = walk_into(entry, dom, walk, &mut out);
    out
}

/// HTML §13.3. Return None if the UTF-8 serialization exceeds the byte limit.
pub fn serialize_html_utf8(
    entity: Entity,
    dom: &EcsDom,
    opts: &SerializeOptions,
    limit: usize,
) -> Option<Vec<u8>> {
    let mut out = Output {
        html: crate::serialization_sink::Utf8::new(limit),
        #[cfg(test)]
        peak: 0,
        #[cfg(test)]
        visited: 0,
    };
    walk_into(Entry::Contents(entity), dom, &Walk::html(opts), &mut out).ok()?;
    out.html.finish()
}

fn walk_into<S: Sink>(
    entry: Entry,
    dom: &EcsDom,
    walk: &Walk<'_>,
    out: &mut Output<S>,
) -> Result<(), S::Error> {
    let mut pending = Vec::new();
    match entry {
        Entry::Node(node) => emit_node(node, dom, &mut out.html, false, walk, &mut pending)?,
        Entry::Contents(node) => {
            let (void, literal) = dom
                .with_expanded_name(node, |element| {
                    (
                        walk.serializes_as_void(element),
                        walk.text_children_literal(dom, node, element),
                    )
                })
                .unwrap_or_default();
            if void {
                return Ok(());
            }
            schedule_contents(node, dom, &mut out.html, literal, walk.opts, &mut pending)?;
        }
    }
    while let Some(action) = pending.pop() {
        #[cfg(test)]
        {
            out.peak = out.peak.max(pending.len() + 1);
        }
        match action {
            Action::Siblings { next, literal } => {
                if let Some(sibling) = dom.next_exposed_sibling(next) {
                    pending.push(Action::Siblings {
                        next: sibling,
                        literal,
                    });
                }
                #[cfg(test)]
                {
                    out.visited += 1;
                }
                emit_node(next, dom, &mut out.html, literal, walk, &mut pending)?;
            }
            Action::EndElement(node) => {
                dom.with_expanded_name(node, |element| {
                    out.html.units("</".encode_utf16())?;
                    out.html.name(element.local)?;
                    out.html.write(u16::from(b'>'))
                })
                .transpose()?;
            }
            Action::EndTemplate => out.html.units("</template>".encode_utf16())?,
        }
    }
    Ok(())
}

fn schedule_children(parent: Entity, dom: &EcsDom, literal: bool, pending: &mut Vec<Action>) {
    if let Some(next) = dom.first_exposed_child(parent) {
        pending.push(Action::Siblings { next, literal });
    }
}

/// The node whose children the HTML fragment serialization algorithm
/// (HTML §13.3) walks for `entity`: a `<template>`'s content fragment ("let
/// the node also be current node's template contents"), else `entity` itself.
fn serialization_children_root(entity: Entity, dom: &EcsDom) -> Entity {
    dom.template_contents_fragment(entity).unwrap_or(entity)
}

/// HTML §13.1.2 void elements.
const VOID_ELEMENTS: &[&str] = &[
    "area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "source", "track",
    "wbr",
];

/// Retain the HTML serialization guard independently of DOM name validation.
fn is_safe_attr_name(name: &DomString) -> bool {
    !name.is_empty()
        && !name.units().any(|unit| {
            u8::try_from(unit).is_ok_and(|byte| {
                byte.is_ascii_whitespace() || matches!(byte, b'"' | b'<' | b'>' | b'=')
            })
        })
}

/// Preserve scalar lexical order and compare unpaired units by their own
/// numeric value, without collapsing them into the replacement character.
fn name_code_points(name: &DomString) -> impl Iterator<Item = u32> + '_ {
    char::decode_utf16(name.units())
        .map(|point| point.map_or_else(|err| u32::from(err.unpaired_surrogate()), u32::from))
}

/// Decide whether to emit a given shadow root as a declarative template.
/// Per HTML §8.5.4 there is no mode-based filter (both `Open` and
/// `Closed` may be serialized whenever the host opted in): when the
/// caller-supplied `explicit_shadow_roots` set contains `sr` it is
/// always emitted; otherwise it is emitted iff the caller passed
/// `serializable_shadow_roots = true` AND the root carries the
/// `serializable` init flag.
fn shadow_root_should_emit(
    sr: Entity,
    sr_component: &elidex_ecs::ShadowRoot,
    opts: &SerializeOptions,
) -> bool {
    if opts.explicit_shadow_roots.contains(&sr) {
        return true;
    }
    opts.serializable_shadow_roots && sr_component.serializable
}

/// HTML §13.3 steps 3–5. Save light content first so any selected shadow
/// template, including its closing tag, is emitted before the light tree.
fn schedule_contents<S: Sink>(
    entity: Entity,
    dom: &EcsDom,
    html: &mut S,
    literal: bool,
    opts: &SerializeOptions,
    pending: &mut Vec<Action>,
) -> Result<(), S::Error> {
    schedule_children(
        serialization_children_root(entity, dom),
        dom,
        literal,
        pending,
    );
    // Neither branch of step 4.2 can select a root with the default options.
    if !opts.serializable_shadow_roots && opts.explicit_shadow_roots.is_empty() {
        return Ok(());
    }
    let Some(sr) = dom.get_shadow_root(entity) else {
        return Ok(());
    };
    let Ok(sr_component) = dom.world().get::<&elidex_ecs::ShadowRoot>(sr) else {
        return Ok(());
    };
    if !shadow_root_should_emit(sr, &sr_component, opts) {
        return Ok(());
    }
    emit_shadow_start(&sr_component, html)?;
    pending.push(Action::EndTemplate);
    schedule_children(sr, dom, false, pending);
    Ok(())
}

fn emit_shadow_start<S: Sink>(
    sr_component: &elidex_ecs::ShadowRoot,
    html: &mut S,
) -> Result<(), S::Error> {
    html.units("<template shadowrootmode=\"".encode_utf16())?;
    html.units(
        (match sr_component.mode {
            elidex_ecs::ShadowRootMode::Open => "open",
            elidex_ecs::ShadowRootMode::Closed => "closed",
        })
        .encode_utf16(),
    )?;
    html.write(u16::from(b'"'))?;
    if sr_component.delegates_focus {
        html.units(" shadowrootdelegatesfocus=\"\"".encode_utf16())?;
    }
    if sr_component.serializable {
        html.units(" shadowrootserializable=\"\"".encode_utf16())?;
    }
    // `shadowrootslotassignment` is an enumerated declarative attribute
    // (manual / named) that the parser hook honours; omit for the
    // default `Named` so round-tripping unchanged hosts stays terse.
    if matches!(
        sr_component.slot_assignment,
        elidex_ecs::SlotAssignmentMode::Manual
    ) {
        html.units(" shadowrootslotassignment=\"manual\"".encode_utf16())?;
    }
    if sr_component.clonable {
        html.units(" shadowrootclonable=\"\"".encode_utf16())?;
    }
    // HTML §13.3 steps 4.2.8–9: #11-shadow-scoped-custom-element-registry.
    html.write(u16::from(b'>'))?;
    Ok(())
}

/// HTML §13.3 step 5. Emit this node's prefix and leave its continuation
/// on the driver's stack. A void element contributes only its start tag.
fn emit_node<S: Sink>(
    entity: Entity,
    dom: &EcsDom,
    html: &mut S,
    in_raw_text: bool,
    walk: &Walk<'_>,
    pending: &mut Vec<Action>,
) -> Result<(), S::Error> {
    if let Ok(tc) = dom.world().get::<&TextContent>(entity) {
        walk.push_text_data(&tc.0, in_raw_text, html)?;
        return Ok(());
    }
    // HTML §13.3: a Comment node serializes as `<!--` + data + `-->`
    // (the data is emitted verbatim — the algorithm does no escaping).
    // Without this branch a comment (which carries `CommentData`, not
    // `TextContent`/`TagType`) would fall through to the child loop and
    // vanish from inner/outer serialization.
    if let Ok(comment) = dom.world().get::<&elidex_ecs::CommentData>(entity) {
        html.units("<!--".encode_utf16())?;
        html.units(comment.0.units())?;
        html.units("-->".encode_utf16())?;
        return Ok(());
    }
    // HTML §13.3 DocumentType: `<!DOCTYPE ` + name + `>`. This is the COMPLETE
    // §13.3 output — the HTML fragment-serialization algorithm emits ONLY the
    // name (public/system identifiers are never serialized by §13.3; emitting
    // them is XML serialization, deferred to `#11-domparser-xml-real-parsing`).
    if let Ok(doctype) = dom.world().get::<&elidex_ecs::DocTypeData>(entity) {
        html.units("<!DOCTYPE ".encode_utf16())?;
        html.units(doctype.name.encode_utf16())?;
        html.write(u16::from(b'>'))?;
        return Ok(());
    }
    if let Some(result) = dom.with_expanded_name(entity, |element| {
        html.write(u16::from(b'<'))?;
        html.name(element.local)?;
        // HTML §13.3 "Serializing HTML fragments": if the node's *is
        // value* is non-null and the element has no `is` attribute in
        // its attribute list, append ` is="..."` (the spec places this
        // BEFORE the attribute loop) — this is what lets a customized
        // built-in created via `createElement(tag, {is})` (which sets
        // NO `is` attribute per DOM §4.5) survive a serialize→parse
        // round-trip.  The sparse `CustomElementState` probe runs
        // first so the overwhelmingly common no-CE element pays one
        // failed lookup; the membership check is the spec condition
        // (`has_attribute`), independent of emission filtering.
        // Use the same attribute escaping for the synthetic is value
        // and for the attributes in the element's list.
        if let Ok(ce) = dom
            .world()
            .get::<&elidex_custom_elements::CustomElementState>(entity)
        {
            if let Some(is_value) = ce.is_value() {
                if !dom.has_attribute(entity, "is") {
                    html.units(" is=\"".encode_utf16())?;
                    walk.push_attribute_value(html, is_value.units())?;
                    html.write(u16::from(b'"'))?;
                }
            }
        }
        if let Ok(attrs) = dom.world().get::<&Attributes>(entity) {
            let mut sorted: Vec<_> = attrs.iter().collect();
            sorted.sort_by(|(a, _), (b, _)| name_code_points(a).cmp(name_code_points(b)));
            for (name, value) in sorted {
                if !is_safe_attr_name(name) {
                    continue;
                }
                html.write(u16::from(b' '))?;
                html.units(name.units())?;
                html.units("=\"".encode_utf16())?;
                walk.push_attribute_value(html, value.units())?;
                html.write(u16::from(b'"'))?;
            }
        }
        html.write(u16::from(b'>'))?;
        if walk.serializes_as_void(element) {
            return Ok(());
        }
        let literal = walk.text_children_literal(dom, entity, element);
        pending.push(Action::EndElement(entity));
        schedule_contents(entity, dom, html, literal, walk.opts, pending)
    }) {
        return result;
    }
    schedule_children(entity, dom, false, pending);
    Ok(())
}

#[cfg(test)]
#[path = "tests_serialization_walk.rs"]
mod tests_serialization_walk;
