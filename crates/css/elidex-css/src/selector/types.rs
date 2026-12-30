//! Selector type definitions: components, pseudo-elements, attribute matchers,
//! and specificity.

/// A CSS pseudo-element (`::before`, `::after`).
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum PseudoElement {
    /// The `::before` pseudo-element (generated content before element).
    Before,
    /// The `::after` pseudo-element (generated content after element).
    After,
}

// Share the spelling between Selectors 4 §3.9 admission and CSSOM §5.2.
macro_rules! pseudo_classes {
    ($($kind:ident => $name:literal),+ $(,)?) => {
        /// Supported identifier pseudo-classes. Functional and shadow
        /// selectors have dedicated [`SelectorComponent`] variants.
        #[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
        #[non_exhaustive]
        pub enum PseudoClass { $($kind),+ }

        impl PseudoClass {
            pub(super) fn parse(name: &str) -> Result<Self, ()> {
                match name {
                    $($name => Ok(Self::$kind),)+
                    _ => Err(()),
                }
            }

            pub(super) const fn name(self) -> &'static str {
                match self { $(Self::$kind => $name,)+ }
            }
        }
    };
}

pseudo_classes! {
    Root => "root",
    FirstChild => "first-child",
    LastChild => "last-child",
    OnlyChild => "only-child",
    FirstOfType => "first-of-type",
    LastOfType => "last-of-type",
    OnlyOfType => "only-of-type",
    Empty => "empty",
    Hover => "hover",
    Focus => "focus",
    Active => "active",
    Link => "link",
    Visited => "visited",
    Disabled => "disabled",
    Enabled => "enabled",
    Indeterminate => "indeterminate",
    Valid => "valid",
    Invalid => "invalid",
    Checked => "checked",
    Required => "required",
    Optional => "optional",
    ReadOnly => "read-only",
    ReadWrite => "read-write",
    Defined => "defined",
}

/// Coefficients of An+B (CSS Syntax 3 §6), saturated to the i32 range.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct AnPlusB {
    pub a: i32,
    pub b: i32,
}

/// Which end of the sibling population has position one.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum NthDirection {
    FromStart,
    FromEnd,
}

/// Logical functions with the same matching semantics and distinct specificity.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum MatchesAnyKind {
    /// Use the strongest retained branch.
    Is,
    /// Contribute zero, including the arguments.
    Where,
}

/// HTML §4.16.2. Keep the selector's case for CSSOM and precompute
/// the existing HTML comparison key once, outside the matching loop.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct SelectorName {
    pub(super) original: Box<str>,
    folded: Option<Box<str>>,
}

impl From<&str> for SelectorName {
    fn from(name: &str) -> Self {
        Self {
            original: name.into(),
            folded: folded(name).map(Into::into),
        }
    }
}

/// `name` in lowercase, where that is another name.
pub(super) fn folded(name: &str) -> Option<String> {
    let uppercase = name.bytes().any(|b| b.is_ascii_uppercase());
    uppercase.then(|| name.to_ascii_lowercase())
}

impl SelectorName {
    pub(super) fn html_key(&self) -> &str {
        self.folded.as_deref().unwrap_or(&self.original)
    }
}

impl PartialEq<str> for SelectorName {
    fn eq(&self, other: &str) -> bool {
        self.original.as_ref() == other
    }
}

/// A single component of a CSS selector.
///
/// Components are stored right-to-left for efficient matching.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
#[non_exhaustive]
pub enum SelectorComponent {
    /// The universal selector (`*`).
    Universal,
    /// An HTML default namespace constraint in a UA rule.
    HtmlNamespace,
    /// A tag/type selector (e.g. `div`). Preserves author case.
    Tag(SelectorName),
    /// A class selector (e.g. `.foo`).
    Class(String),
    /// An ID selector (e.g. `#bar`).
    Id(String),
    /// Descendant combinator (whitespace).
    Descendant,
    /// Child combinator (`>`).
    Child,
    /// Adjacent sibling combinator (`+`).
    AdjacentSibling,
    /// General sibling combinator (`~`).
    GeneralSibling,
    /// A pseudo-class selector (e.g. `:root`, `:first-child`).
    PseudoClass(PseudoClass),
    /// `:nth-of-type()` or `:nth-last-of-type()`.
    NthOfType {
        direction: NthDirection,
        formula: AnPlusB,
    },
    /// Child position among all elements or the union of a nonempty real selector list.
    NthChild {
        direction: NthDirection,
        formula: AnPlusB,
        filter: Option<Vec<super::Selector>>,
    },
    /// Attribute selector (e.g. `[href]`, `[type="text"]`).
    Attribute {
        name: SelectorName,
        matcher: Option<AttributeMatcher>,
        /// Value comparison modifier (Selectors 4 §6.3).
        case: AttributeCase,
    },
    /// Retained alternatives of `:is()` or `:where()`, in source order.
    MatchesAny(MatchesAnyKind, Vec<super::Selector>),
    /// Negation pseudo-class `:not(selector)`.
    ///
    /// Contains a single compound selector (CSS Selectors Level 3).
    /// Components are stored in parse order (left-to-right), not reversed.
    Not(Vec<SelectorComponent>),
    /// `:host` pseudo-class — matches the shadow host from within a shadow tree.
    ///
    /// Specificity: (0, 1, 0).
    Host,
    /// `:host(selector)` functional pseudo-class — matches the shadow host
    /// only if it also matches the inner selector.
    ///
    /// Specificity: (0, 1, 0) + inner selector specificity.
    HostFunction(Vec<SelectorComponent>),
    /// `::slotted(selector)` pseudo-element — matches slotted light DOM elements.
    ///
    /// Specificity: (0, 0, 1) + inner selector specificity.
    Slotted(Vec<SelectorComponent>),
}

/// Attribute value comparison (Selectors 4 §6.3).
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum AttributeCase {
    /// Follow the document language.
    Default,
    /// Explicit `i` modifier.
    Insensitive,
    /// Explicit `s` modifier.
    Sensitive,
}

/// Attribute value matching operator.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub enum AttributeMatcher {
    /// `[attr=value]` -- exact match.
    Exact(String),
    /// `[attr~=value]` -- whitespace-separated word match.
    Includes(String),
    /// `[attr|=value]` -- exact or prefix with `-`.
    DashMatch(String),
    /// `[attr^=value]` -- prefix match.
    Prefix(String),
    /// `[attr$=value]` -- suffix match.
    Suffix(String),
    /// `[attr*=value]` -- substring match.
    Substring(String),
}

/// CSS selector specificity `(id, class, tag)`.
///
/// Implements `Ord` for cascade ordering: higher specificity wins.
///
/// **Important:** Field declaration order matters -- derived `Ord` compares
/// fields top-to-bottom, so `id` takes highest priority, then `class`, then `tag`.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct Specificity {
    pub id: u16,
    pub class: u16,
    pub tag: u16,
}

impl Specificity {
    /// Component-wise saturating addition of two specificities.
    #[must_use]
    pub fn saturating_add(self, other: Self) -> Self {
        Self {
            id: self.id.saturating_add(other.id),
            class: self.class.saturating_add(other.class),
            tag: self.tag.saturating_add(other.tag),
        }
    }
}
