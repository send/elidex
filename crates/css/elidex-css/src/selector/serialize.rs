//! CSSOM §5.2. Serialize the parsed list for CSSOM without changing
//! the author's source retained for stylesheet write-back.

use super::{
    AnPlusB, AttributeCase, AttributeMatcher, MatchesAnyKind, NthDirection, PseudoElement,
    Selector, SelectorComponent as Part,
};
use crate::escape::{escape_ident, push_string};
use std::fmt::Write;

pub(crate) fn serialize_group(selectors: &[Selector]) -> Option<String> {
    let mut out = String::new();
    group(selectors, &mut out)?;
    Some(out)
}

fn group(selectors: &[Selector], out: &mut String) -> Option<()> {
    for (i, selector) in selectors.iter().enumerate() {
        if i != 0 {
            out.push_str(", ");
        }
        for part in selector.components.iter().rev() {
            component(part, out)?;
        }
        match selector.pseudo_element {
            Some(PseudoElement::Before) => out.push_str("::before"),
            Some(PseudoElement::After) => out.push_str("::after"),
            None => {}
        }
    }
    Some(())
}

fn component(part: &Part, out: &mut String) -> Option<()> {
    match part {
        // CSSOM §5.2 steps 1–2. The exclusion concerns a prefix mapped
        // to a non-default namespace. A bare * has no such prefix.
        // Dropping it in *:host would change featureless host matching.
        Part::Universal => out.push('*'),
        // Internal UA restriction with no author syntax.
        Part::HtmlNamespace => return None,
        Part::Tag(name) => out.push_str(&escape_ident(&name.original)),
        Part::Class(name) => {
            out.push('.');
            out.push_str(&escape_ident(name));
        }
        Part::Id(name) => {
            out.push('#');
            out.push_str(&escape_ident(name));
        }
        Part::Descendant => out.push(' '),
        Part::Child => out.push_str(" > "),
        Part::AdjacentSibling => out.push_str(" + "),
        Part::GeneralSibling => out.push_str(" ~ "),
        Part::PseudoClass(pseudo) => {
            out.push(':');
            out.push_str(pseudo.name());
        }
        Part::Attribute {
            name,
            matcher,
            case,
        } => {
            out.push('[');
            out.push_str(&escape_ident(&name.original));
            if let Some(matcher) = matcher {
                attribute_value(matcher, *case, out);
            }
            out.push(']');
        }
        Part::NthChild {
            direction,
            formula,
            filter,
        } => {
            out.push_str(match direction {
                NthDirection::FromStart => ":nth-child(",
                NthDirection::FromEnd => ":nth-last-child(",
            });
            formula.write_css(out);
            // Selectors 4 §§13.3.1–2 extend the formula with a selector list.
            if let Some(list) = filter {
                out.push_str(" of ");
                group(list, out)?;
            }
            out.push(')');
        }
        Part::NthOfType { direction, formula } => {
            out.push_str(match direction {
                NthDirection::FromStart => ":nth-of-type(",
                NthDirection::FromEnd => ":nth-last-of-type(",
            });
            formula.write_css(out);
            out.push(')');
        }
        // Selectors 4 §§4.2, 4.4. Only retained alternatives participate.
        Part::MatchesAny(kind, list) => {
            out.push_str(match kind {
                MatchesAnyKind::Is => ":is(",
                MatchesAnyKind::Where => ":where(",
            });
            group(list, out)?;
            out.push(')');
        }
        Part::Host => out.push_str(":host"),
        // CSS Shadow 1 #host-selector and #slotted-pseudo take a compound.
        // Like our :not() argument, it is stored in source order.
        Part::Not(parts) => compound(":not(", parts, out)?,
        Part::HostFunction(parts) => compound(":host(", parts, out)?,
        Part::Slotted(parts) => compound("::slotted(", parts, out)?,
    }
    Some(())
}

fn compound(prefix: &str, parts: &[Part], out: &mut String) -> Option<()> {
    out.push_str(prefix);
    for part in parts {
        component(part, out)?;
    }
    out.push(')');
    Some(())
}

fn attribute_value(matcher: &AttributeMatcher, case: AttributeCase, out: &mut String) {
    use AttributeMatcher as M;
    let (op, value) = match matcher {
        M::Exact(v) => ("=", v),
        M::Includes(v) => ("~=", v),
        M::DashMatch(v) => ("|=", v),
        M::Prefix(v) => ("^=", v),
        M::Suffix(v) => ("$=", v),
        M::Substring(v) => ("*=", v),
    };
    out.push_str(op);
    push_string(out, value);
    // CSSOM §5.2 attribute step 5 only specifies i. Preserve the explicit
    // s extension from Selectors 4 §6.3 to avoid inverting the comparison.
    out.push_str(match case {
        AttributeCase::Default => "",
        AttributeCase::Insensitive => " i",
        AttributeCase::Sensitive => " s",
    });
}

impl AnPlusB {
    /// CSS Syntax 3 §9.1 steps 1–5. Write signed offsets directly so
    /// even the minimum signed integer needs no negation.
    fn write_css(self, out: &mut String) {
        match self.a {
            0 => {
                let _ = write!(out, "{}", self.b);
                return;
            }
            1 => out.push('n'),
            -1 => out.push_str("-n"),
            a => {
                let _ = write!(out, "{a}n");
            }
        }
        if self.b != 0 {
            let _ = write!(out, "{:+}", self.b);
        }
    }
}
