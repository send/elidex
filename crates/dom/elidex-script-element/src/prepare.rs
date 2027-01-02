//! *Prepare the script element* (WHATWG HTML §4.12.1.1).

use std::sync::Arc;

use elidex_ecs::{Attributes, EcsDom, Entity, Namespace, ScriptState, UrlEnvironment};
use elidex_plugin::{DomString, SandboxingFlagSet};
use elidex_script_session::scripting_disabled_for_platform_object;

use crate::script_type::{script_type, ScriptType};

/// Where the source text of a prepared script comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScriptSource {
    /// The element's child text content.
    Inline(DomString),
    /// The value of the `src` attribute (`href` for an SVG element), not yet
    /// parsed as a URL.
    External(DomString, Box<crate::ScriptOptions>),
}

/// When a prepared script runs (steps 37 and 38).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScriptSchedule {
    /// At once, even if another script is running.
    Immediately,
    /// When its source has arrived; the parser waits for it.
    BlocksParser,
    /// After the document has been parsed, in document order.
    AfterParsing,
    /// When its source has arrived, in the order of preparation.
    InOrderAsSoonAsPossible,
    /// When its source has arrived.
    AsSoonAsPossible,
}

/// A script element that is to run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreparedScript {
    pub source: ScriptSource,
    pub schedule: ScriptSchedule,
}

/// The Document of the browsing context that would run a script.
pub struct ActiveDocument {
    pub document: Entity,
    /// What the URL of an external script is parsed in.
    pub environment: Arc<UrlEnvironment>,
}

/// *Prepare the script element* `element`. `None` means it does not run now;
/// unless it counts as started, a later call may still find that it does.
///
/// `active` and `sandbox_flags` are the Document of the browsing context that
/// would run the script and its active sandboxing flag set; they
/// decide whether scripting is disabled for the element (step 20). Without a
/// browsing context there is no `active`, and scripting is disabled.
///
/// Steps 21 to 23 (`nomodule`, the inline check of Content
/// Security Policy) are not implemented. Module scripts,
/// import maps and speculation rules count as started and do not run.
pub fn prepare(
    dom: &mut EcsDom,
    element: Entity,
    active: Option<ActiveDocument>,
    sandbox_flags: SandboxingFlagSet,
) -> Option<PreparedScript> {
    let mut state = dom
        .world()
        .get::<&ScriptState>(element)
        .map_or_else(|_| ScriptState::default(), |state| (*state).clone());
    // Step 1.
    if state.already_started {
        return None;
    }
    let prepared = prepare_state(dom, element, &mut state, active, sandbox_flags);
    let _ = dom.world_mut().insert_one(element, state);
    prepared
}

/// Steps 2 to 38, on a copy of the element's state.
fn prepare_state(
    dom: &EcsDom,
    element: Entity,
    state: &mut ScriptState,
    active: Option<ActiveDocument>,
    sandbox_flags: SandboxingFlagSet,
) -> Option<PreparedScript> {
    let attributes = dom.world().get::<&Attributes>(element).ok();
    let attributes = attributes.as_deref();
    let attribute = |name| attributes.and_then(|a: &Attributes| a.get(name));

    // Steps 2 to 6. An element that returns before step 16 is no longer
    // parser-inserted, so a script may still make it run later.
    let parser_document = state.parser_document.take();
    let intended_document = state.intended_document.take();
    let is_async = attribute("async").is_some();
    if parser_document.is_some() && !is_async {
        state.force_async = true;
    }

    // Steps 7 to 9. An SVG element has `href` in place of `src` (SVG 2 §15.9).
    let src = if dom.namespace_of(element) == Namespace::Svg {
        dom.href_reference(element)
    } else {
        attribute("src").cloned()
    };
    let text = dom.child_text_content(element);
    if src.is_none() && text.is_empty() {
        return None;
    }
    if !dom.is_connected(element) {
        return None;
    }

    // Steps 10 to 15.
    let kind = script_type(attributes)?;

    // Steps 16 and 17.
    if parser_document.is_some() {
        state.parser_document = parser_document;
        state.force_async = false;
    }
    state.already_started = true;

    // Steps 18 to 20.
    state.preparation_document = dom.node_document(element);
    if intended_document.is_some() && intended_document != state.preparation_document {
        return None;
    }
    let ActiveDocument {
        document,
        environment,
    } = active?;
    if scripting_disabled_for_platform_object(dom, element, document, sandbox_flags) {
        return None;
    }
    if kind != ScriptType::Classic {
        elidex_plugin::tally::count("script-skipped", &format!("{kind:?}"));
        return None;
    }

    // Step 24.
    if let (Some(event), Some(for_)) = (attribute("event"), attribute("for")) {
        let is_one_of = |value: &DomString, names: &[&str]| {
            value.as_scalar().is_some_and(|value| {
                let value = value.trim_matches(|c: char| c.is_ascii_whitespace());
                names.iter().any(|name| value.eq_ignore_ascii_case(name))
            })
        };
        if !is_one_of(for_, &["window"]) || !is_one_of(event, &["onload", "onload()"]) {
            return None;
        }
    }

    if state.parser_document.is_none() {
        let place = if src.is_some() { "external" } else { "inline" };
        elidex_plugin::tally::count("script-inserted", place);
    }

    // Steps 35 to 38.
    let Some(src) = src else {
        return Some(PreparedScript {
            source: ScriptSource::Inline(text),
            schedule: ScriptSchedule::Immediately,
        });
    };
    if src.is_empty() && dom.namespace_of(element) == Namespace::Svg {
        return None;
    }
    let schedule = if is_async || state.force_async {
        ScriptSchedule::AsSoonAsPossible
    } else if state.parser_document.is_none() {
        ScriptSchedule::InOrderAsSoonAsPossible
    } else if attribute("defer").is_some() {
        ScriptSchedule::AfterParsing
    } else {
        ScriptSchedule::BlocksParser
    };
    Some(PreparedScript {
        // Step 25. Only an external script consumes the fallback encoding.
        source: ScriptSource::External(
            src,
            Box::new(crate::ScriptOptions::capture(
                dom,
                environment,
                element,
                parser_document.is_some(),
            )),
        ),
        schedule,
    })
}
