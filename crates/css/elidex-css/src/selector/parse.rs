//! Selector parsing: tokenization to `Selector` components.

use cssparser::{Delimiter, Parser, Token};

use super::types::{
    AnPlusB, AttributeCase, AttributeMatcher, MatchesAnyKind, NthDirection, PseudoClass,
    PseudoElement, SelectorComponent, Specificity,
};
use super::Selector;

/// Maximum number of components in a single selector to prevent abuse via
/// deeply nested selectors (e.g. `div > div > div > ... × 10000`).
const MAX_SELECTOR_COMPONENTS: usize = 512;

// Grammar follows the caller, independently of the nesting limits.
#[derive(Clone, Copy, PartialEq, Eq)]
enum ListContext {
    Outer,
    Real,
    Forgiving,
}

// Work belongs to an outer selector, including failed nested trials.
// cssparser can rewind tokens, but cannot refund work or clear a limit.
#[derive(Default)]
struct Work {
    strict: bool,
    components: usize,
    attempts: usize,
    exhausted: bool,
}

impl Work {
    fn check(&self) -> Result<(), ()> {
        if self.exhausted {
            Err(())
        } else {
            Ok(())
        }
    }

    fn require(&mut self, within_limit: bool) -> Result<(), ()> {
        self.exhausted |= !within_limit;
        self.check()
    }

    fn charge(&mut self) -> Result<(), ()> {
        self.components += 1;
        self.require(self.components < MAX_SELECTOR_COMPONENTS)
    }
}

// Only the path counters are local to a function call.
struct ParseState<'a> {
    work: &'a mut Work,
    functions: u8,
    filters: u8,
}

impl<'a> ParseState<'a> {
    fn root(work: &'a mut Work) -> Self {
        Self {
            work,
            functions: 0,
            filters: 0,
        }
    }

    fn function(&mut self) -> Result<ParseState<'_>, ()> {
        self.work.require(self.functions < 16)?;
        Ok(ParseState {
            work: self.work,
            functions: self.functions + 1,
            filters: self.filters,
        })
    }
}

pub(super) fn parse_list(input: &mut Parser) -> Result<Vec<Selector>, ()> {
    parse_list_inner(
        input,
        &mut ParseState::root(&mut Work::default()),
        ListContext::Outer,
    )
}

fn parse_list_inner(
    input: &mut Parser,
    state: &mut ParseState<'_>,
    context: ListContext,
) -> Result<Vec<Selector>, ()> {
    let mut list = Vec::new();
    loop {
        match context {
            ListContext::Outer => *state.work = Work::default(),
            ListContext::Real => {}
            ListContext::Forgiving => {
                // Empty and malformed alternatives can cost zero components.
                state.work.attempts += 1;
                state
                    .work
                    .require(state.work.attempts < MAX_SELECTOR_COMPONENTS)?;
            }
        }
        // cssparser consumes the whole member even on error, skipping nested commas.
        let result = input.parse_until_before(Delimiter::Comma, |member| {
            parse_complex(member, state, context)
                .map_err(|()| member.new_custom_error::<(), ()>(()))
        });
        state.work.check()?;
        match result {
            Ok(selector) => list.push(selector),
            Err(_) if context == ListContext::Forgiving && !state.work.strict => {}
            Err(_) => return Err(()),
        }
        match input.next() {
            Ok(Token::Comma) => {}
            Err(_) => return Ok(list),
            Ok(_) => return Err(()),
        }
    }
}

// Selectors 4 §16.1 and CSS Syntax 3 §7.2: even a discarded alternative
// must have no bad tokens or unmatched closers. Check before selector
// recovery skips a tail. Bound descent separately for unknown blocks.
fn validate_argument<'i>(
    input: &mut Parser<'i, '_>,
    work: &mut Work,
    depth: u8,
) -> Result<(), cssparser::ParseError<'i, ()>> {
    while let Ok(token) = input.next_including_whitespace_and_comments() {
        match token {
            Token::Function(_)
            | Token::ParenthesisBlock
            | Token::SquareBracketBlock
            | Token::CurlyBracketBlock => {
                work.require(depth < 32)
                    .map_err(|()| input.new_custom_error(()))?;
                input.parse_nested_block(|block| validate_argument(block, work, depth + 1))?;
            }
            token if token.is_parse_error() => return Err(input.new_custom_error(())),
            _ => {}
        }
    }
    Ok(())
}

fn maximum(list: &[Selector]) -> Specificity {
    list.iter().map(|s| s.specificity).max().unwrap_or_default()
}

/// CSS Conditional 4 §2.1 requires every branch, including inside :is() and :where().
pub(crate) fn supports_selector(input: &mut Parser) -> bool {
    let mut work = Work {
        strict: true,
        ..Work::default()
    };
    parse_complex(input, &mut ParseState::root(&mut work), ListContext::Outer).is_ok()
        && input.is_exhausted()
}

#[cfg(test)]
pub(super) fn parse_one_selector(input: &mut Parser) -> Result<Selector, ()> {
    parse_complex(
        input,
        &mut ParseState::root(&mut Work::default()),
        ListContext::Outer,
    )
}

fn parse_complex(
    input: &mut Parser,
    state: &mut ParseState<'_>,
    context: ListContext,
) -> Result<Selector, ()> {
    let mut components = Vec::new();
    let mut specificity = Specificity::default();
    let mut pseudo_element = None;
    loop {
        parse_compound_selector(
            input,
            &mut components,
            &mut specificity,
            CompoundContext::Complex(context),
            &mut pseudo_element,
            state,
        )?;
        if pseudo_element.is_some()
            || matches!(components.last(), Some(SelectorComponent::Slotted(_)))
        {
            break;
        }
        let combinators = [
            ('>', SelectorComponent::Child),
            ('+', SelectorComponent::AdjacentSibling),
            ('~', SelectorComponent::GeneralSibling),
        ];
        if let Some(combinator) = try_parse_combinator(input, &combinators) {
            state.work.charge()?;
            components.push(combinator);
        } else if input.try_parse(Parser::expect_whitespace).is_ok() {
            // Whitespace at a list boundary does not introduce a descendant.
            if input.is_exhausted() {
                break;
            }
            state.work.charge()?;
            components.push(SelectorComponent::Descendant);
        } else {
            break;
        }
    }
    components.reverse();
    Ok(Selector {
        components,
        specificity,
        pseudo_element,
    })
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum CompoundContext {
    Complex(ListContext),
    Slotted,
    Functional,
}

impl CompoundContext {
    fn allows_pseudo_elements(self) -> bool {
        self == Self::Complex(ListContext::Outer)
    }
}

/// Parse a compound selector (e.g. `div.foo#bar`, `[href]`, `:not(.x)`).
///
/// A compound selector starts with an optional tag/universal, followed by
/// zero or more class/id/pseudo-class/attribute selectors.
///
/// Whitespace can precede the compound. Inside it only comments are skipped.
#[allow(clippy::too_many_lines)]
// Single match dispatcher over token/AST variants.
fn parse_compound_selector(
    input: &mut Parser,
    components: &mut Vec<SelectorComponent>,
    specificity: &mut Specificity,
    context: CompoundContext,
    pseudo_element: &mut Option<PseudoElement>,
    state: &mut ParseState<'_>,
) -> Result<(), ()> {
    input.skip_whitespace();
    let start_len = components.len();

    // Try tag or universal first.
    // Safety: mutation of `components`/`specificity` only occurs on Ok paths,
    // so try_parse rollback on Err does not leave inconsistent state.
    let _ = input.try_parse(|i| -> Result<(), ()> {
        match i.next_including_whitespace().map_err(|_| ())? {
            Token::Ident(ref name) => {
                components.push(SelectorComponent::Tag(name.to_ascii_lowercase()));
                specificity.tag = specificity.tag.saturating_add(1);
                Ok(())
            }
            Token::Delim('*') => {
                components.push(SelectorComponent::Universal);
                Ok(())
            }
            _ => Err(()),
        }
    });

    if components.len() != start_len {
        state.work.charge()?;
    }

    // Parse class, ID, pseudo-class, attribute, :not(), and pseudo-element selectors.
    loop {
        let ok = input
            .try_parse(|i| -> Result<(), ()> {
                match i.next_including_whitespace().map_err(|_| ())? {
                    Token::IDHash(ref name) => {
                        components.push(SelectorComponent::Id(name.as_ref().to_string()));
                        specificity.id = specificity.id.saturating_add(1);
                        Ok(())
                    }
                    Token::Delim('.') => {
                        let class_name = adjacent_ident(i)?.to_owned();
                        components.push(SelectorComponent::Class(class_name));
                        specificity.class = specificity.class.saturating_add(1);
                        Ok(())
                    }
                    Token::Colon => {
                        parse_pseudo(i, components, specificity, context, pseudo_element, state)?;
                        Ok(())
                    }
                    Token::SquareBracketBlock => {
                        i.parse_nested_block(|block| {
                            let name = block.expect_ident()?.as_ref().to_ascii_lowercase();
                            let Ok((matcher, case)) = parse_attribute_matcher(block) else {
                                return Err(block.new_custom_error(()));
                            };
                            block.expect_exhausted()?;
                            components.push(SelectorComponent::Attribute {
                                name,
                                matcher,
                                case,
                            });
                            specificity.class = specificity.class.saturating_add(1);
                            Ok(())
                        })
                        .map_err(|_: cssparser::ParseError<'_, ()>| ())?;
                        Ok(())
                    }
                    _ => Err(()),
                }
            })
            .is_ok();
        state.work.check()?;
        if !ok {
            break;
        }
        state.work.charge()?;
        // If a pseudo-element was parsed, stop -- nothing may follow it.
        if pseudo_element.is_some() {
            break;
        }
        // M3: After ::slotted(), only ::before/::after may follow (CSS Scoping §6.1).
        if components
            .iter()
            .any(|c| matches!(c, SelectorComponent::Slotted(_)))
        {
            let _ = input.try_parse(|i| -> Result<(), ()> {
                match i.next_including_whitespace().map_err(|_| ())? {
                    Token::Colon => {}
                    _ => return Err(()),
                }
                match i.next_including_whitespace().map_err(|_| ())? {
                    Token::Colon => {}
                    _ => return Err(()),
                }
                let name = adjacent_ident(i)?.to_ascii_lowercase();
                match name.as_str() {
                    "before" => {
                        *pseudo_element = Some(PseudoElement::Before);
                        specificity.tag = specificity.tag.saturating_add(1);
                        Ok(())
                    }
                    "after" => {
                        *pseudo_element = Some(PseudoElement::After);
                        specificity.tag = specificity.tag.saturating_add(1);
                        Ok(())
                    }
                    _ => Err(()),
                }
            });
            break;
        }
    }

    if components.len() > start_len || pseudo_element.is_some() {
        Ok(())
    } else {
        Err(())
    }
}

fn adjacent_ident<'a>(input: &'a mut Parser) -> Result<&'a str, ()> {
    match input.next_including_whitespace().map_err(|_| ())? {
        Token::Ident(name) => Ok(name.as_ref()),
        _ => Err(()),
    }
}

// Selectors 4 §3.9: unsupported names invalidate the selector list.
// Reject them here so neither a sibling selector nor negation can hide one.
fn parse_pseudo_class(lower_name: &str) -> Result<PseudoClass, ()> {
    match lower_name {
        "root" => Ok(PseudoClass::Root),
        "first-child" => Ok(PseudoClass::FirstChild),
        "last-child" => Ok(PseudoClass::LastChild),
        "only-child" => Ok(PseudoClass::OnlyChild),
        "first-of-type" => Ok(PseudoClass::FirstOfType),
        "last-of-type" => Ok(PseudoClass::LastOfType),
        "only-of-type" => Ok(PseudoClass::OnlyOfType),
        "empty" => Ok(PseudoClass::Empty),
        "hover" => Ok(PseudoClass::Hover),
        "focus" => Ok(PseudoClass::Focus),
        "active" => Ok(PseudoClass::Active),
        "link" => Ok(PseudoClass::Link),
        "visited" => Ok(PseudoClass::Visited),
        "disabled" => Ok(PseudoClass::Disabled),
        "enabled" => Ok(PseudoClass::Enabled),
        "indeterminate" => Ok(PseudoClass::Indeterminate),
        "valid" => Ok(PseudoClass::Valid),
        "invalid" => Ok(PseudoClass::Invalid),
        "checked" => Ok(PseudoClass::Checked),
        "required" => Ok(PseudoClass::Required),
        "optional" => Ok(PseudoClass::Optional),
        "read-only" => Ok(PseudoClass::ReadOnly),
        "read-write" => Ok(PseudoClass::ReadWrite),
        "defined" => Ok(PseudoClass::Defined),
        _ => Err(()),
    }
}

/// Parse a pseudo-class, functional pseudo-class (`:not()`), or pseudo-element.
///
/// Slotted leaf compounds accept ordinary negation. Inner compounds exclude pseudo-elements.
///
/// Pseudo-elements use `::` syntax (CSS3) or legacy single-colon (CSS2) for
/// `before` and `after`. They are stored in `pseudo_element`, not in `components`.
#[allow(clippy::too_many_lines)]
// Single match dispatcher over token/AST variants.
fn parse_pseudo(
    input: &mut Parser,
    components: &mut Vec<SelectorComponent>,
    specificity: &mut Specificity,
    context: CompoundContext,
    pseudo_element: &mut Option<PseudoElement>,
    state: &mut ParseState<'_>,
) -> Result<(), ()> {
    // Try `::pseudo-element` (double-colon syntax).
    if context.allows_pseudo_elements() {
        // Try ::slotted(selector) functional pseudo-element.
        let parsed_slotted = input
            .try_parse(|i| -> Result<(), ()> {
                match i.next_including_whitespace().map_err(|_| ())? {
                    Token::Colon => {}
                    _ => return Err(()),
                }
                match i.next_including_whitespace().map_err(|_| ())? {
                    Token::Function(ref name) if name.eq_ignore_ascii_case("slotted") => i
                        .parse_nested_block(|block| {
                            // ::slotted() specificity = (0, 0, 1) + inner.
                            parse_functional_inner(
                                block,
                                components,
                                specificity,
                                state,
                                CompoundContext::Slotted,
                                SelectorComponent::Slotted,
                                (0, 1),
                            )
                        })
                        .map_err(|_: cssparser::ParseError<'_, ()>| ()),
                    _ => Err(()),
                }
            })
            .is_ok();
        state.work.check()?;
        if parsed_slotted {
            return Ok(());
        }

        let parsed_pe = input
            .try_parse(|i| -> Result<(), ()> {
                match i.next_including_whitespace().map_err(|_| ())? {
                    Token::Colon => {}
                    _ => return Err(()),
                }
                let name = adjacent_ident(i)?.to_ascii_lowercase();
                match name.as_str() {
                    "before" => {
                        *pseudo_element = Some(PseudoElement::Before);
                        // Pseudo-elements contribute to tag-level specificity.
                        specificity.tag = specificity.tag.saturating_add(1);
                        Ok(())
                    }
                    "after" => {
                        *pseudo_element = Some(PseudoElement::After);
                        specificity.tag = specificity.tag.saturating_add(1);
                        Ok(())
                    }
                    _ => Err(()),
                }
            })
            .is_ok();
        if parsed_pe {
            return Ok(());
        }
    }

    // Try `:host` (plain identifier, no parentheses).
    // Allowed inside :not() per CSS Selectors L4 §4.3.
    let parsed_host = input
        .try_parse(|i| -> Result<(), ()> {
            let name = adjacent_ident(i)?;
            if name.eq_ignore_ascii_case("host") {
                components.push(SelectorComponent::Host);
                // :host specificity = (0, 1, 0).
                specificity.class = specificity.class.saturating_add(1);
                Ok(())
            } else {
                Err(())
            }
        })
        .is_ok();

    if parsed_host {
        return Ok(());
    }

    // Try functional pseudo-classes.
    // :not() cannot be nested (CSS Selectors L3 §4.3.6), but :host() is
    // allowed inside :not() (CSS Selectors L4 §4.3).
    let parsed_functional = input
        .try_parse(|inner| -> Result<(), ()> {
            match inner.next_including_whitespace().map_err(|_| ())? {
                Token::Function(ref name)
                    if name.eq_ignore_ascii_case("not")
                        && context != CompoundContext::Functional =>
                {
                    inner
                        .parse_nested_block(|block| {
                            // :not() specificity = argument specificity only.
                            parse_functional_inner(
                                block,
                                components,
                                specificity,
                                state,
                                CompoundContext::Functional,
                                SelectorComponent::Not,
                                (0, 0),
                            )
                        })
                        .map_err(|_: cssparser::ParseError<'_, ()>| ())
                }
                Token::Function(ref name) if name.eq_ignore_ascii_case("host") => inner
                    .parse_nested_block(|block| {
                        // :host() specificity = (0, 1, 0) + inner.
                        parse_functional_inner(
                            block,
                            components,
                            specificity,
                            state,
                            CompoundContext::Functional,
                            SelectorComponent::HostFunction,
                            (1, 0),
                        )
                    })
                    .map_err(|_: cssparser::ParseError<'_, ()>| ()),
                Token::Function(ref name) => {
                    let kind = if name.eq_ignore_ascii_case("is") {
                        Some(MatchesAnyKind::Is)
                    } else if name.eq_ignore_ascii_case("where") {
                        Some(MatchesAnyKind::Where)
                    } else {
                        None
                    };
                    if let Some(kind) = kind {
                        return parse_matches_any(inner, state, kind, components, specificity);
                    }
                    let (direction, typed) = match name.to_ascii_lowercase().as_str() {
                        "nth-child" => (NthDirection::FromStart, false),
                        "nth-last-child" => (NthDirection::FromEnd, false),
                        "nth-of-type" => (NthDirection::FromStart, true),
                        "nth-last-of-type" => (NthDirection::FromEnd, true),
                        _ => return Err(()),
                    };
                    let mut nested = state.function()?;
                    let (component, extra) = inner
                        .parse_nested_block(|block| {
                            parse_position(block, direction, typed, &mut nested)
                        })
                        .map_err(|_| ())?;
                    components.push(component);
                    specificity.class = specificity.class.saturating_add(1);
                    *specificity = specificity.saturating_add(extra);
                    Ok(())
                }
                _ => Err(()),
            }
        })
        .is_ok();

    state.work.check()?;
    if !parsed_functional {
        let pseudo_name = adjacent_ident(input)?.to_ascii_lowercase();

        // Legacy single-colon pseudo-elements (CSS2 `:before` / `:after`).
        if context.allows_pseudo_elements() {
            match pseudo_name.as_str() {
                "before" => {
                    *pseudo_element = Some(PseudoElement::Before);
                    specificity.tag = specificity.tag.saturating_add(1);
                    return Ok(());
                }
                "after" => {
                    *pseudo_element = Some(PseudoElement::After);
                    specificity.tag = specificity.tag.saturating_add(1);
                    return Ok(());
                }
                _ => {}
            }
        }

        let pseudo = parse_pseudo_class(&pseudo_name)?;
        components.push(SelectorComponent::PseudoClass(pseudo));
        specificity.class = specificity.class.saturating_add(1);
    }
    Ok(())
}

fn parse_matches_any(
    input: &mut Parser,
    state: &mut ParseState<'_>,
    kind: MatchesAnyKind,
    components: &mut Vec<SelectorComponent>,
    specificity: &mut Specificity,
) -> Result<(), ()> {
    let mut nested = state.function()?;
    let list = input
        .parse_nested_block(|block| {
            let start = block.state();
            validate_argument(block, nested.work, 0)?;
            block.reset(&start);
            parse_list_inner(block, &mut nested, ListContext::Forgiving)
                .map_err(|()| block.new_custom_error::<(), ()>(()))
        })
        .map_err(|_| ())?;
    // Selectors 4 §4.4 and §15: only :is() adds the strongest retained
    // weight. :where() leaves the rest of the compound unchanged.
    if kind == MatchesAnyKind::Is {
        *specificity = specificity.saturating_add(maximum(&list));
    }
    components.push(SelectorComponent::MatchesAny(kind, list));
    Ok(())
}

/// The caller commits only after the whole nested block succeeds.
fn parse_position<'i>(
    block: &mut Parser<'i, '_>,
    direction: NthDirection,
    typed: bool,
    state: &mut ParseState<'_>,
) -> Result<(SelectorComponent, Specificity), cssparser::ParseError<'i, ()>> {
    let formula = AnPlusB::parse(block)?;
    if typed {
        return Ok((
            SelectorComponent::NthOfType { direction, formula },
            Specificity::default(),
        ));
    }
    let filter = if block.is_exhausted() {
        None
    } else {
        block.expect_ident_matching("of")?;
        // Each nested filter can repeat a full sibling scan per candidate.
        state
            .work
            .require(state.filters < 2)
            .map_err(|()| block.new_custom_error(()))?;
        state.filters += 1;
        Some(
            parse_list_inner(block, state, ListContext::Real)
                .map_err(|()| block.new_custom_error(()))?,
        )
    };
    // Selectors 4 §15 uses the most specific branch, even on a miss.
    let extra = maximum(filter.as_deref().unwrap_or_default());
    Ok((
        SelectorComponent::NthChild {
            direction,
            formula,
            filter,
        },
        extra,
    ))
}

/// Parse a compound selector inside a functional pseudo-class/element block.
///
/// Shared by `:host()`, `::slotted()`, and `:not()`. Parses the inner compound
/// selector and pushes the constructed component, adding specificity.
fn parse_functional_inner<'i>(
    block: &mut Parser<'i, '_>,
    components: &mut Vec<SelectorComponent>,
    specificity: &mut Specificity,
    state: &mut ParseState<'_>,
    context: CompoundContext,
    make_component: fn(Vec<SelectorComponent>) -> SelectorComponent,
    base_specificity: (u16, u16),
) -> Result<(), cssparser::ParseError<'i, ()>> {
    let mut nested = state.function().map_err(|()| block.new_custom_error(()))?;
    let mut inner_components = Vec::new();
    let mut inner_specificity = Specificity::default();
    let mut inner_pseudo = None;
    if parse_compound_selector(
        block,
        &mut inner_components,
        &mut inner_specificity,
        context,
        &mut inner_pseudo,
        &mut nested,
    )
    .is_err()
    {
        return Err(block.new_custom_error(()));
    }
    block.expect_exhausted()?;
    components.push(make_component(inner_components));
    specificity.class = specificity.class.saturating_add(base_specificity.0);
    specificity.tag = specificity.tag.saturating_add(base_specificity.1);
    *specificity = specificity.saturating_add(inner_specificity);
    Ok(())
}

/// Parse the operator and value inside an attribute selector bracket.
///
/// Returns `None` for presence-only (`[attr]`), or `Some(matcher)` for
/// value-matching operators.
fn parse_attribute_matcher(
    input: &mut Parser,
) -> Result<(Option<AttributeMatcher>, AttributeCase), ()> {
    if input.is_exhausted() {
        return Ok((None, AttributeCase::Default));
    }

    let tok = input.next().map_err(|_| ())?;
    let op = match tok {
        Token::Delim('=') => "=",
        Token::IncludeMatch => "~=",
        Token::DashMatch => "|=",
        Token::PrefixMatch => "^=",
        Token::SuffixMatch => "$=",
        Token::SubstringMatch => "*=",
        _ => return Err(()),
    };

    let value = match input.next().map_err(|_| ())? {
        Token::Ident(ref s) | Token::QuotedString(ref s) => s.as_ref().to_string(),
        _ => return Err(()),
    };

    let case = if input.try_parse(|p| p.expect_ident_matching("i")).is_ok() {
        AttributeCase::Insensitive
    } else if input.try_parse(|p| p.expect_ident_matching("s")).is_ok() {
        AttributeCase::Sensitive
    } else {
        AttributeCase::Default
    };
    let matcher = match op {
        "=" => AttributeMatcher::Exact(value),
        "~=" => AttributeMatcher::Includes(value),
        "|=" => AttributeMatcher::DashMatch(value),
        "^=" => AttributeMatcher::Prefix(value),
        "$=" => AttributeMatcher::Suffix(value),
        "*=" => AttributeMatcher::Substring(value),
        _ => return Err(()),
    };
    Ok((Some(matcher), case))
}

/// Try to parse an explicit combinator delimiter (`>`, `+`, or `~`).
///
/// Returns `Some(combinator)` if one of the given `(char, SelectorComponent)` pairs
/// matches the next delimiter token, or `None` if no combinator is found.
fn try_parse_combinator(
    input: &mut Parser,
    combinators: &[(char, SelectorComponent)],
) -> Option<SelectorComponent> {
    for &(delim, ref component) in combinators {
        if input
            .try_parse(|i| -> Result<(), ()> {
                match i.next() {
                    Ok(&Token::Delim(c)) if c == delim => Ok(()),
                    _ => Err(()),
                }
            })
            .is_ok()
        {
            return Some(component.clone());
        }
    }
    None
}

#[cfg(test)]
mod strict_list_work {
    use super::*;

    fn parse(
        css: &str,
        state: &mut ParseState<'_>,
        context: ListContext,
    ) -> Result<Vec<Selector>, ()> {
        let mut input = cssparser::ParserInput::new(css);
        parse_list_inner(&mut Parser::new(&mut input), state, context)
    }

    #[test]
    fn selector_is_spent_work_and_saturation() {
        let mut work = Work::default();
        let mut state = ParseState::root(&mut work);
        parse(":is(:is(.x,,) junk(),.hit)", &mut state, ListContext::Outer).unwrap();
        // The failed branch spends .x, the inner function and the descendant
        // combinator before junk(). The retained .hit and outer function add two.
        assert_eq!((state.work.attempts, state.work.components), (5, 5));
        assert!(!state.work.exhausted);
        let over = format!(":is({}.x)", ",".repeat(511));
        assert!(parse(&over, &mut state, ListContext::Outer).is_err());
        assert_eq!((state.work.attempts, state.work.components), (512, 0));
        assert!(state.work.exhausted);

        let mut list = parse(".x,#y", &mut state, ListContext::Outer).unwrap();
        let weight = Specificity {
            id: u16::MAX,
            class: u16::MAX,
            tag: u16::MAX,
        };
        list[0].specificity = weight;
        assert_eq!(maximum(&list).saturating_add(weight), weight);
    }

    #[test]
    fn keeps_failed_child_charge() {
        let mut work = Work::default();
        let mut state = ParseState::root(&mut work);
        assert!(parse(":host(.x .y)", &mut state, ListContext::Outer).is_err());
        assert_eq!(state.work.components, 1);
        assert!(!state.work.exhausted);
        assert_eq!((state.functions, state.filters), (0, 0));
    }

    #[test]
    fn grammar_and_accounting_do_not_depend_on_filter_depth() {
        let mut work = Work::default();
        work.charge().unwrap();
        let mut state = ParseState::root(&mut work);
        assert!(parse("::before", &mut state, ListContext::Real).is_err());
        assert_eq!(
            parse(".x,.y", &mut state, ListContext::Real).unwrap().len(),
            2
        );
        assert_eq!(state.work.components, 3);
        assert_eq!(
            parse(".x,::before", &mut state, ListContext::Outer)
                .unwrap()
                .len(),
            2
        );
        assert_eq!(state.work.components, 1);
    }

    #[test]
    fn exhaustion_survives_speculation() {
        for css in [
            format!(".x{}.y{}", ":host(".repeat(17), ")".repeat(17)),
            format!(".x:nth-child(1 of {})", ".y".repeat(511)),
            ".x:nth-child(1 of :nth-child(1 of :nth-child(1 of .y)))".to_owned(),
        ] {
            let mut work = Work::default();
            let mut state = ParseState::root(&mut work);
            let mut input = cssparser::ParserInput::new(&css);
            // Even the prefix parser must fail before full-member validation.
            assert!(
                parse_complex(&mut Parser::new(&mut input), &mut state, ListContext::Outer)
                    .is_err()
            );
            assert!(state.work.exhausted);
            assert_eq!((state.functions, state.filters), (0, 0));
            assert!(super::super::parse_selector_from_str(&format!("{css},.ok")).is_err());
            assert!(super::super::parse_selector_from_str(".ok").is_ok());
        }
    }
}
