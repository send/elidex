//! CSS selector parsing, matching, and specificity.
//!
//! Supports: universal (`*`), tag, class, id, descendant (space), child (`>`),
//! adjacent sibling (`+`), general sibling (`~`), attribute selectors,
//! pseudo-classes (`:root`, `:first-child`, `:last-child`, `:only-child`,
//! `:first-of-type`, `:last-of-type`, `:only-of-type`, `:nth-of-type()`, `:nth-last-of-type()`,
//! `:empty`, `:hover`, `:focus`, `:active`, `:link`, `:visited`),
//! and negation (`:not()`).

mod matching;
mod nth;
pub(crate) mod parse;
mod traverse;
mod types;

#[cfg(test)]
#[allow(unused_must_use)]
mod tests;

pub use types::*;

use cssparser::{Parser, ParserInput};
use elidex_ecs::{EcsDom, Entity};

use matching::{match_components, match_compound_forward};
use parse::parse_one_selector;

/// A parsed CSS selector with its computed specificity.
#[derive(Clone, Debug, Eq, PartialEq)]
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
    pub fn matches(&self, entity: Entity, dom: &EcsDom) -> bool {
        self.matches_in_context(entity, dom, None)
    }

    /// Match in a stylesheet's tree context (CSS Shadow 1 §3.2.3).
    /// A shadow stylesheet supplies its own host; document queries have none.
    pub fn matches_in_context(&self, entity: Entity, dom: &EcsDom, host: Option<Entity>) -> bool {
        if self.components.is_empty() {
            // Empty components with a pseudo-element (e.g., `::before` alone)
            // is equivalent to `*::before` -- matches any element.
            return self.pseudo_element.is_some();
        }
        match_components(&self.components, 0, entity, dom, host)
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
            && match_compound_forward(argument, entity, dom, Some(host))
            && match_components(origin_selector, 0, slot, dom, Some(host))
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

    /// Check if this selector contains `::slotted()`.
    #[must_use]
    pub fn has_slotted(&self) -> bool {
        self.components
            .iter()
            .any(|c| matches!(c, SelectorComponent::Slotted(_)))
    }

    /// Check if this selector contains any shadow-tree-scoped pseudo
    /// (`:host`, `:host()`, or `::slotted()`).
    ///
    /// Such selectors are invalid in `querySelector`/`querySelectorAll`
    /// (CSS Scoping §3: they must only match within shadow tree context).
    #[must_use]
    pub fn has_shadow_pseudo(&self) -> bool {
        self.components.iter().any(|c| {
            matches!(
                c,
                SelectorComponent::Host
                    | SelectorComponent::HostFunction(_)
                    | SelectorComponent::Slotted(_)
            )
        })
    }
}

/// Parse a comma-separated list of selectors.
#[must_use = "parsing result should be used"]
#[allow(clippy::result_unit_err)] // cssparser convention: Parser methods return Result<T, ()>.
pub fn parse_selector_list(input: &mut Parser) -> Result<Vec<Selector>, ()> {
    let mut selectors = vec![parse_one_selector(input)?];
    while input
        .try_parse(|i| i.expect_comma().map_err(|_| ()))
        .is_ok()
    {
        selectors.push(parse_one_selector(input)?);
    }
    input.expect_exhausted().map_err(|_| ())?;
    Ok(selectors)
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
