//! The state of a script element (WHATWG HTML §4.12.1.1 Processing model).

use hecs::Entity;

/// What HTML keeps about one script element.
///
/// An element without the component has HTML's initial values, which are
/// [`ScriptState::default`]. The parsers write it when they create a script
/// element, *prepare the script element* updates it (`elidex-script-element`),
/// and a clone takes over *already started*.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScriptState {
    /// *Already started*: the element never runs again.
    pub already_started: bool,
    /// *Parser document*. An element that has one is *parser-inserted*.
    pub parser_document: Option<Entity>,
    /// *Intended document*: where the script may run if its parser prepares it.
    pub intended_document: Option<Entity>,
    /// *Force async*.
    pub force_async: bool,
    /// Preparation-time document (HTML §4.12.1.1, prepare step 18).
    pub preparation_document: Option<Entity>,
}

impl Default for ScriptState {
    fn default() -> Self {
        Self {
            already_started: false,
            preparation_document: None,
            parser_document: None,
            intended_document: None,
            force_async: true,
        }
    }
}

impl ScriptState {
    /// The state of a script element that the parser of `document` creates
    /// (HTML §13.2.6.4.4, a start tag "script", steps 2 to 4).
    #[must_use]
    pub fn parsed_in(document: Entity) -> Self {
        Self {
            already_started: false,
            preparation_document: None,
            parser_document: Some(document),
            intended_document: Some(document),
            force_async: false,
        }
    }

    /// The state of a script element that an ordinary fragment parser creates
    /// (the same start tag, steps 2 to 5). It never runs, so the Document of
    /// the fragment parser, which is gone afterwards, is not kept.
    #[must_use]
    pub fn parsed_in_fragment() -> Self {
        Self {
            already_started: true,
            force_async: false,
            ..Self::default()
        }
    }

    /// The state of a clone of a started script (HTML §4.12.1.1, the cloning
    /// steps): everything else has its initial value.
    #[must_use]
    pub fn started() -> Self {
        Self {
            already_started: true,
            ..Self::default()
        }
    }
}

/// Parser notifications awaiting publication. Results live on the elements.
#[derive(Debug, Default)]
pub struct ParserScripts {
    pub ordinary: Vec<Entity>,
    pub deferred: Vec<Entity>,
    pub errors: Vec<Entity>,
}

impl ParserScripts {
    /// HTML §13.2.7 step 7 runs deferred scripts. Placing preparation
    /// errors last is a batching choice. HTML §4.12.1.1 prepare steps
    /// 35.3 and 35.6 queue tasks to fire those errors.
    pub fn into_order(self) -> impl Iterator<Item = Entity> {
        self.ordinary
            .into_iter()
            .chain(self.deferred)
            .chain(self.errors)
    }
}

/// Per-Document state for script execution (HTML §4.12.1.1).
/// A document without this component has no current script.
#[derive(Debug, Default)]
pub struct ScriptLists {
    /// Some even for an empty batch, until the owner publishes the document.
    pub parser: Option<ParserScripts>,
    /// The element exposed by Document.currentScript, if any.
    pub current: Option<Entity>,
    /// HTML §4.12.1.1 scripts that execute as soon as possible.
    pub as_soon_as_possible: std::collections::HashSet<Entity>,
    /// HTML §4.12.1.1 scripts that execute in order as soon as possible.
    pub in_order: std::collections::VecDeque<Entity>,
    /// Keep the front in place across reentry, even if its entity is destroyed.
    pub running_ordered: bool,
    /// Connected child changes in operation order, with their inserted roots.
    pub inserted: Vec<(u64, Entity, Vec<Entity>)>,
}
