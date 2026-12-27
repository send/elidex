//! DOM parsing and serialization handlers: innerHTML (getter and setter),
//! insertAdjacentHTML, and the HTML fragment serializer behind innerHTML,
//! outerHTML, getHTML and XMLSerializer.
//!
//! WHATWG HTML §8.5.4 HTML serialization methods
//! §8.5.5 The innerHTML property
//! §8.5.6 The outerHTML property
//! §8.5.7 The insertAdjacentHTML() method
//! §8.5.9 The XMLSerializer interface
//! §13.3 Serializing HTML fragments

use elidex_ecs::{Attributes, EcsDom, Entity, TagType, TextContent};
use elidex_plugin::{DomString, JsValue};
use elidex_script_session::{DomApiError, DomApiErrorKind, DomApiHandler, Mutation, SessionCore};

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

/// HTML §13.3 step 5.2 (Text), restricted to HTML elements by §2.1.3
/// XML compatibility. Always escape noscript until the node's scripting
/// predicate is available (#11-scripting-disabled-predicate-no-document).
fn text_children_literal(dom: &EcsDom, parent: Entity, name: &str) -> bool {
    RAW_TEXT_ELEMENTS.contains(&name) && dom.is_html_namespace(parent)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum EscapingMode {
    Text,
    Attribute,
}

/// HTML §13.3 "Escaping a string", steps 1–5. Process only input units
/// so the ampersands introduced by each replacement stay untouched.
fn push_escaped_string(out: &mut Vec<u16>, units: impl Iterator<Item = u16>, mode: EscapingMode) {
    for unit in units {
        match unit {
            0x26 => out.extend("&amp;".encode_utf16()),
            0xa0 => out.extend("&nbsp;".encode_utf16()),
            0x3c => out.extend("&lt;".encode_utf16()),
            0x3e => out.extend("&gt;".encode_utf16()),
            0x22 if mode == EscapingMode::Attribute => out.extend("&quot;".encode_utf16()),
            _ => out.push(unit),
        }
    }
}

/// `element.innerHTML` setter — replaces children with parsed HTML.
///
/// Records a `Mutation::SetInnerHtml` which is applied during
/// `session.flush()` so that any caller flushing through the session
/// (notably the boa runtime) keeps surfacing innerHTML changes as
/// `MutationRecord`s through the flush return value — required for
/// MutationObserver delivery and custom-element-reaction enqueueing
/// on that path. The VM-direct path in `vm/host/dom_inner_html.rs`
/// bypasses this handler and applies the algorithm synchronously
/// (calling [`elidex_script_session::apply_set_inner_html`]) before invoking
/// `Vm::deliver_mutation_records` itself, so the two paths share one
/// engine-indep algorithm without colliding on observer delivery.
pub struct SetInnerHtml;

impl DomApiHandler for SetInnerHtml {
    fn method_name(&self) -> &str {
        "innerHTML.set"
    }

    fn invoke(
        &self,
        this: Entity,
        args: &[JsValue],
        session: &mut SessionCore,
        _dom: &mut EcsDom,
    ) -> Result<JsValue, DomApiError> {
        let html = match args.first() {
            Some(JsValue::String(s)) => s.clone(),
            _ => DomString::default(),
        };
        session.record_mutation(Mutation::SetInnerHtml { entity: this, html });
        Ok(JsValue::Undefined)
    }
}

/// `element.insertAdjacentHTML(position, text)` — parses HTML and inserts at position.
///
/// Position values: "beforebegin", "afterbegin", "beforeend", "afterend".
/// Uses the same fragment parser as innerHTML setter. `invoke` validates the
/// position and records a [`Mutation::InsertAdjacentHtml`]; the fragment parse
/// and the insertion happen when the session flushes (`session.flush()`), which
/// generates the `MutationRecord` for `MutationObserver`.
pub struct InsertAdjacentHtml;

impl DomApiHandler for InsertAdjacentHtml {
    fn method_name(&self) -> &str {
        "insertAdjacentHTML"
    }

    fn invoke(
        &self,
        this: Entity,
        args: &[JsValue],
        session: &mut SessionCore,
        dom: &mut EcsDom,
    ) -> Result<JsValue, DomApiError> {
        let position = match args.first() {
            Some(JsValue::String(s)) => s.to_scalar().to_ascii_lowercase(),
            _ => {
                return Err(DomApiError::syntax_error(
                    "insertAdjacentHTML requires a position string",
                ));
            }
        };
        let html = match args.get(1) {
            Some(JsValue::String(s)) => s.clone(),
            _ => DomString::default(),
        };

        // Validate position and parent requirement before recording.
        match position.as_str() {
            "beforebegin" | "afterend" => {
                if dom.get_parent(this).is_none() {
                    return Err(DomApiError {
                        kind: DomApiErrorKind::HierarchyRequestError,
                        message: format!(
                            "insertAdjacentHTML: element has no parent for {position}"
                        ),
                    });
                }
            }
            "afterbegin" | "beforeend" => {}
            _ => {
                return Err(DomApiError::syntax_error(
                    "Invalid position for insertAdjacentHTML",
                ));
            }
        }

        // Record mutation — applied during session.flush() with proper
        // MutationRecord generation for MutationObserver support.
        session.record_mutation(Mutation::InsertAdjacentHtml {
            entity: this,
            position,
            html,
        });

        Ok(JsValue::Undefined)
    }
}

/// `element.innerHTML` getter — serializes children to HTML.
pub struct GetInnerHtml;

impl DomApiHandler for GetInnerHtml {
    fn method_name(&self) -> &str {
        "innerHTML.get"
    }

    fn invoke(
        &self,
        this: Entity,
        _args: &[JsValue],
        _session: &mut SessionCore,
        dom: &mut EcsDom,
    ) -> Result<JsValue, DomApiError> {
        let html = serialize_inner_html(this, dom);
        Ok(JsValue::String(html))
    }
}

/// Serialize children of an entity to HTML using the default options
/// (matches plain `innerHTML` / `outerHTML` getter behaviour — shadow
/// roots are skipped to preserve encapsulation per WHATWG DOM §4.8).
pub fn serialize_inner_html(entity: Entity, dom: &EcsDom) -> DomString {
    serialize_inner_html_with_options(entity, dom, &SerializeOptions::default())
}

/// Serialize `entity` itself plus its descendants — opening tag with
/// attributes, serialized children, closing tag. Shadow
/// roots remain skipped per default `SerializeOptions`; for `getHTML`
/// callers needing shadow visibility, the entity tag is serialized
/// here and the inner content is routed through
/// [`serialize_inner_html_with_options`] separately.
pub fn serialize_outer_html(entity: Entity, dom: &EcsDom) -> DomString {
    serialize_outer(entity, dom, &Walk::html(&SerializeOptions::default()))
}

/// HTML §8.5.9 XMLSerializer uses the HTML tree walk with DOM Parsing
/// §5.2.1.5 Text and §5.2.1.1.3 attribute escaping, including Text
/// under HTML raw-text parents. Remaining XML serialization rules
/// are tracked by `#11-domparser-xml-real-parsing`.
#[must_use]
pub fn serialize_node_to_string(entity: Entity, dom: &EcsDom) -> DomString {
    use elidex_ecs::NodeKind;
    let walk = Walk {
        opts: &SerializeOptions::default(),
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
    fn html(opts: &'a SerializeOptions) -> Self {
        Self {
            opts,
            escaping: CharacterEscaping::HtmlFragment,
        }
    }

    /// HTML §13.3 "serializes as void", steps 1 and 5 (Element).
    fn serializes_as_void(&self, dom: &EcsDom, entity: Entity, name: &str) -> bool {
        let void = VOID_ELEMENTS.contains(&name);
        if matches!(self.escaping, CharacterEscaping::HtmlFragment) {
            (void || matches!(name, "basefont" | "bgsound" | "frame" | "keygen" | "param"))
                && dom.is_html_namespace(entity)
        } else {
            // Retain XMLSerializer's existing element syntax until #11-domparser-xml-real-parsing.
            void || name == "param"
        }
    }

    fn push_text_data(&self, text: &DomString, in_raw_text: bool, html: &mut Vec<u16>) {
        match self.escaping {
            CharacterEscaping::HtmlFragment if in_raw_text => html.extend(text.units()),
            CharacterEscaping::HtmlFragment => {
                push_escaped_string(html, text.units(), EscapingMode::Text);
            }
            CharacterEscaping::XmlSerialization => {
                crate::xml_serialization::push_xml_text(html, text.units());
            }
        }
    }

    fn push_attribute_value(&self, html: &mut Vec<u16>, units: impl Iterator<Item = u16>) {
        match self.escaping {
            CharacterEscaping::HtmlFragment => {
                push_escaped_string(html, units, EscapingMode::Attribute);
            }
            CharacterEscaping::XmlSerialization => {
                crate::xml_serialization::push_xml_attribute_value(html, units);
            }
        }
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
#[derive(Default, Clone, Debug)]
pub struct SerializeOptions {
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

/// Serialize children of `entity` to HTML, honouring `opts` for shadow
/// root visibility. Equivalent to [`serialize_inner_html`] when `opts`
/// is the default.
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
struct Output {
    html: Vec<u16>,
    #[cfg(test)]
    peak: usize,
}

/// HTML §13.3 steps 1–6. All descendants, including selected shadow
/// contents, enter through the same loop. Only open ancestors retain work.
fn serialize(entry: Entry, dom: &EcsDom, walk: &Walk<'_>) -> Output {
    let mut out = Output::default();
    let mut pending = Vec::new();
    match entry {
        Entry::Node(node) => emit_node(node, dom, &mut out.html, false, walk, &mut pending),
        Entry::Contents(node) => {
            let tag = dom.world().get::<&TagType>(node).ok();
            if tag
                .as_ref()
                .is_some_and(|tag| walk.serializes_as_void(dom, node, &tag.0))
            {
                return out;
            }
            let literal = tag.is_some_and(|tag| text_children_literal(dom, node, &tag.0));
            schedule_contents(node, dom, &mut out.html, literal, walk.opts, &mut pending);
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
                emit_node(next, dom, &mut out.html, literal, walk, &mut pending);
            }
            Action::EndElement(node) => {
                if let Ok(tag) = dom.world().get::<&TagType>(node) {
                    out.html.extend("</".encode_utf16());
                    out.html.extend(tag.0.encode_utf16());
                    out.html.push(u16::from(b'>'));
                }
            }
            Action::EndTemplate => out.html.extend("</template>".encode_utf16()),
        }
    }
    out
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
fn schedule_contents(
    entity: Entity,
    dom: &EcsDom,
    html: &mut Vec<u16>,
    literal: bool,
    opts: &SerializeOptions,
    pending: &mut Vec<Action>,
) {
    schedule_children(
        serialization_children_root(entity, dom),
        dom,
        literal,
        pending,
    );
    // Neither branch of step 4.2 can select a root with the default options.
    if !opts.serializable_shadow_roots && opts.explicit_shadow_roots.is_empty() {
        return;
    }
    let Some(sr) = dom.get_shadow_root(entity) else {
        return;
    };
    let Ok(sr_component) = dom.world().get::<&elidex_ecs::ShadowRoot>(sr) else {
        return;
    };
    if !shadow_root_should_emit(sr, &sr_component, opts) {
        return;
    }
    emit_shadow_start(&sr_component, html);
    pending.push(Action::EndTemplate);
    schedule_children(sr, dom, false, pending);
}

fn emit_shadow_start(sr_component: &elidex_ecs::ShadowRoot, html: &mut Vec<u16>) {
    html.extend("<template shadowrootmode=\"".encode_utf16());
    html.extend(
        (match sr_component.mode {
            elidex_ecs::ShadowRootMode::Open => "open",
            elidex_ecs::ShadowRootMode::Closed => "closed",
        })
        .encode_utf16(),
    );
    html.push(u16::from(b'"'));
    if sr_component.delegates_focus {
        html.extend(" shadowrootdelegatesfocus=\"\"".encode_utf16());
    }
    if sr_component.serializable {
        html.extend(" shadowrootserializable=\"\"".encode_utf16());
    }
    // `shadowrootslotassignment` is an enumerated declarative attribute
    // (manual / named) that the parser hook honours; omit for the
    // default `Named` so round-tripping unchanged hosts stays terse.
    if matches!(
        sr_component.slot_assignment,
        elidex_ecs::SlotAssignmentMode::Manual
    ) {
        html.extend(" shadowrootslotassignment=\"manual\"".encode_utf16());
    }
    if sr_component.clonable {
        html.extend(" shadowrootclonable=\"\"".encode_utf16());
    }
    // HTML §13.3 steps 4.2.8–9: #11-shadow-scoped-custom-element-registry.
    html.push(u16::from(b'>'));
}

/// HTML §13.3 step 5. Emit this node's prefix and leave its continuation
/// on the driver's stack. A void element contributes only its start tag.
fn emit_node(
    entity: Entity,
    dom: &EcsDom,
    html: &mut Vec<u16>,
    in_raw_text: bool,
    walk: &Walk<'_>,
    pending: &mut Vec<Action>,
) {
    if let Ok(tc) = dom.world().get::<&TextContent>(entity) {
        walk.push_text_data(&tc.0, in_raw_text, html);
        return;
    }
    // HTML §13.3: a Comment node serializes as `<!--` + data + `-->`
    // (the data is emitted verbatim — the algorithm does no escaping).
    // Without this branch a comment (which carries `CommentData`, not
    // `TextContent`/`TagType`) would fall through to the child loop and
    // vanish from inner/outer serialization.
    if let Ok(comment) = dom.world().get::<&elidex_ecs::CommentData>(entity) {
        html.extend("<!--".encode_utf16());
        html.extend(comment.0.units());
        html.extend("-->".encode_utf16());
        return;
    }
    // HTML §13.3 DocumentType: `<!DOCTYPE ` + name + `>`. This is the COMPLETE
    // §13.3 output — the HTML fragment-serialization algorithm emits ONLY the
    // name (public/system identifiers are never serialized by §13.3; emitting
    // them is XML serialization, deferred to `#11-domparser-xml-real-parsing`).
    if let Ok(doctype) = dom.world().get::<&elidex_ecs::DocTypeData>(entity) {
        html.extend("<!DOCTYPE ".encode_utf16());
        html.extend(doctype.name.encode_utf16());
        html.push(u16::from(b'>'));
        return;
    }
    if let Ok(tag) = dom.world().get::<&TagType>(entity) {
        html.push(u16::from(b'<'));
        html.extend(tag.0.encode_utf16());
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
                    html.extend(" is=\"".encode_utf16());
                    walk.push_attribute_value(html, is_value.units());
                    html.push(u16::from(b'"'));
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
                html.push(u16::from(b' '));
                html.extend(name.units());
                html.extend("=\"".encode_utf16());
                walk.push_attribute_value(html, value.units());
                html.push(u16::from(b'"'));
            }
        }
        html.push(u16::from(b'>'));
        if walk.serializes_as_void(dom, entity, &tag.0) {
            return;
        }
        let literal = text_children_literal(dom, entity, &tag.0);
        pending.push(Action::EndElement(entity));
        schedule_contents(entity, dom, html, literal, walk.opts, pending);
        return;
    }
    schedule_children(entity, dom, false, pending);
}

#[cfg(test)]
#[path = "tests_serialization_walk.rs"]
mod tests_serialization_walk;
