//! CSS selector parsing, matching, and specificity.
//!
//! Supports: universal (`*`), tag, class, id, descendant (space), child (`>`),
//! adjacent sibling (`+`), general sibling (`~`), attribute selectors,
//! pseudo-classes (`:root`, `:first-child`, `:last-child`, `:only-child`,
//! `:nth-child()`, `:nth-last-child()`,
//! `:first-of-type`, `:last-of-type`, `:only-of-type`, `:nth-of-type()`, `:nth-last-of-type()`,
//! `:empty`, `:hover`, `:focus`, `:active`, `:link`, `:visited`),
//! matches-any (`:is()`, `:where()`), and negation (`:not()`).

mod matching;
mod nth;
pub(crate) mod parse;
mod rank;
mod serialize;
pub(crate) use serialize::serialize_group;
mod traverse;
mod types;

#[cfg(test)]
#[allow(unused_must_use)]
mod tests;

pub use types::*;

use cssparser::{Parser, ParserInput};
use elidex_ecs::{EcsDom, Entity};

use matching::{match_components, Host};
pub(crate) use matching::{visit_keys, Key, Kinds};

/// A parsed CSS selector with its computed specificity.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct Selector {
    /// Components stored right-to-left for efficient matching.
    pub components: Vec<SelectorComponent>,
    /// Computed specificity.
    pub specificity: Specificity,
    /// Optional pseudo-element (`::before`, `::after`).
    ///
    /// Pseudo-elements must appear at the end of a selector and are not
    /// part of element matching -- they are stored separately and used
    /// during style resolution to generate content.
    pub pseudo_element: Option<PseudoElement>,
}

impl Selector {
    /// Check if this selector matches the given entity in the DOM.
    #[inline]
    pub fn matches(&self, entity: Entity, dom: &EcsDom) -> bool {
        self.matches_in_context(entity, dom, None)
    }

    /// Match in a stylesheet's tree context (CSS Shadow 1 §3.2.3).
    /// A shadow stylesheet supplies its own host; document queries have none.
    #[inline]
    pub fn matches_in_context(&self, entity: Entity, dom: &EcsDom, host: Option<Entity>) -> bool {
        if self.components.is_empty() {
            // Empty components with a pseudo-element (e.g., `::before` alone)
            // is equivalent to `*::before` -- matches any element.
            return self.pseudo_element.is_some();
        }
        match_components(&self.components, entity, dom, host.map(Host::Shadow))
    }

    /// CSS Shadow 1 §3.2.4: the caller establishes flattened membership in this slot;
    /// the origin selector must match that slot and the argument must match the leaf.
    #[must_use]
    pub fn matches_slot_leaf(
        &self,
        entity: Entity,
        dom: &EcsDom,
        host: Entity,
        slot: Entity,
    ) -> bool {
        // The parser stores the terminal pseudo first in right-to-left order.
        let Some((SelectorComponent::Slotted(argument), origin_selector)) =
            self.components.split_first()
        else {
            return false;
        };
        dom.is_element(entity)
            && match_components(argument, entity, dom, Some(Host::Slotted(host)))
            && match_components(origin_selector, slot, dom, Some(Host::Shadow(host)))
    }

    /// Check if this selector contains `:host` or `:host()`.
    #[must_use]
    pub fn has_host(&self) -> bool {
        self.components.iter().any(|c| {
            matches!(
                c,
                SelectorComponent::Host | SelectorComponent::HostFunction(_)
            )
        })
    }

    /// Selectors 4 §3.2.1: every simple selector of the subject compound
    /// must be eligible to match a featureless shadow host.
    #[must_use]
    pub fn allows_shadow_host(&self) -> bool {
        fn eligible(compound: &[SelectorComponent]) -> bool {
            !compound.is_empty()
                && compound
                    .iter()
                    .take_while(|c| !rank::shifts_subject(c))
                    .all(|c| match c {
                        SelectorComponent::Host | SelectorComponent::HostFunction(_) => true,
                        SelectorComponent::Not(inner) => eligible(inner),
                        SelectorComponent::MatchesAny(_, list) => {
                            list.iter().any(Selector::allows_shadow_host)
                        }
                        _ => false,
                    })
        }
        eligible(&self.components)
    }

    /// Check if this selector contains `::slotted()`.
    #[must_use]
    pub fn has_slotted(&self) -> bool {
        self.components
            .iter()
            .any(|c| matches!(c, SelectorComponent::Slotted(_)))
    }

    /// DOM selector admission checks all branches, even inside negations and filters.
    /// Stylesheet routing uses the outer host and slot predicates instead.
    #[must_use]
    pub fn has_shadow_pseudo(&self) -> bool {
        fn contains_shadow(component: &SelectorComponent) -> bool {
            match component {
                SelectorComponent::Host
                | SelectorComponent::HostFunction(_)
                | SelectorComponent::Slotted(_) => true,
                SelectorComponent::Not(inner) => inner.iter().any(contains_shadow),
                SelectorComponent::MatchesAny(_, list)
                | SelectorComponent::NthChild {
                    filter: Some(list), ..
                } => list.iter().any(Selector::has_shadow_pseudo),
                _ => false,
            }
        }
        self.components.iter().any(contains_shadow)
    }
}

/// Parse a comma-separated list of selectors.
#[must_use = "parsing result should be used"]
#[allow(clippy::result_unit_err)] // cssparser convention: Parser methods return Result<T, ()>.
pub fn parse_selector_list(input: &mut Parser) -> Result<Vec<Selector>, ()> {
    parse::parse_list(input)
}

/// Parse a comma-separated list of selectors from a string.
///
/// Convenience wrapper around [`parse_selector_list`] that handles
/// `ParserInput` / `Parser` creation internally, so callers don't need
/// a `cssparser` dependency.
#[must_use = "parsing result should be used"]
#[allow(clippy::result_unit_err)] // Delegates to parse_selector_list which uses cssparser convention.
pub fn parse_selector_from_str(selector: &str) -> Result<Vec<Selector>, ()> {
    let mut input = ParserInput::new(selector);
    let mut parser = Parser::new(&mut input);
    parse_selector_list(&mut parser)
}
