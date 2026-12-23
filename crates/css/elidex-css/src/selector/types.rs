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

/// Supported identifier pseudo-classes. Shadow selectors and functional
/// pseudo-classes have dedicated [`SelectorComponent`] variants.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
#[non_exhaustive]
pub enum PseudoClass {
    Root,
    FirstChild,
    LastChild,
    OnlyChild,
    FirstOfType,
    LastOfType,
    OnlyOfType,
    Empty,
    Hover,
    Focus,
    Active,
    Link,
    Visited,
    Disabled,
    Enabled,
    Indeterminate,
    Valid,
    Invalid,
    Checked,
    Required,
    Optional,
    ReadOnly,
    ReadWrite,
    Defined,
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
    /// A tag/type selector (e.g. `div`). Always lowercase.
    Tag(String),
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
        name: String,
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
