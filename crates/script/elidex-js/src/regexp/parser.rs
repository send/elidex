//! `RegExpParser` — internal regexp pattern parser.
//!
//! With `validate_core`, the parser accepts only the core grammar (ECMA-262
//! §22.2.1). For non-Unicode patterns, `compile_regexp` requests this check
//! when the realm does not install Annex B (§B.1.2).
//! The standalone AST API retains its historical permissive forms.

use std::collections::{HashMap, HashSet};

use super::escape::class_atom_char;
use super::{
    AssertionKind, CharClassAtom, CharRange, EscapeKind, GroupKind, RegExpError, RegExpFlags,
    RegExpNode, MAX_REGEXP_DEPTH,
};
use icu_properties::{
    props::{IdContinue, IdStart},
    CodePointSetData,
};

/// Maximum number of elements (alternatives, terms, ranges) in a single regexp construct.
pub(super) const MAX_REGEXP_PARTS: usize = 65536;

pub(super) struct RegExpParser<'a> {
    pub(super) source: &'a str,
    pub(super) pos: usize, // byte offset into source
    pub(super) group_count: u32,
    pub(super) flags: &'a RegExpFlags,
    /// A14: track seen group names for duplicate detection.
    pub(super) seen_group_names: HashSet<String>,
    name_log: Vec<String>,
    /// B3: collect numeric backreferences for post-parse validation.
    pub(super) backreferences: Vec<(u32, usize)>,
    /// B4: collect named backreferences for post-parse validation.
    pub(super) named_backreferences: Vec<(String, usize)>,
    pub(super) name_pairs: HashMap<usize, char>,
    pub(super) validate_core: bool,
    pub(super) limit_reached: bool,
    depth: u32,
}

impl<'a> RegExpParser<'a> {
    pub(super) fn new(pattern: &'a str, flags: &'a RegExpFlags) -> Self {
        Self {
            source: pattern,
            pos: 0,
            group_count: 0,
            flags,
            seen_group_names: HashSet::new(),
            name_log: Vec::new(),
            backreferences: Vec::new(),
            named_backreferences: Vec::new(),
            name_pairs: HashMap::new(),
            validate_core: false,
            limit_reached: false,
            depth: 0,
        }
    }

    pub(super) fn source_len(&self) -> usize {
        self.source.len()
    }

    pub(super) fn is_unicode(&self) -> bool {
        self.flags.unicode || self.flags.unicode_sets
    }

    pub(super) fn peek(&self) -> Option<char> {
        self.source[self.pos..].chars().next()
    }

    /// Peek at the next char after the current one (skipping one char).
    pub(super) fn peek_next(&self) -> Option<char> {
        let mut chars = self.source[self.pos..].chars();
        chars.next(); // skip current
        chars.next()
    }

    pub(super) fn advance(&mut self) -> Option<char> {
        let c = self.source[self.pos..].chars().next()?;
        self.pos += c.len_utf8();
        Some(c)
    }

    pub(super) fn eat(&mut self, expected: char) -> bool {
        if self.peek() == Some(expected) {
            self.pos += expected.len_utf8();
            true
        } else {
            false
        }
    }

    /// R5: Convenience constructor for `RegExpError` at current position.
    pub(super) fn err(&self, message: impl Into<String>) -> RegExpError {
        RegExpError {
            message: message.into(),
            offset: self.pos,
        }
    }

    /// Parse a disjunction: alternative (| alternative)*
    pub(super) fn parse_disjunction(&mut self) -> Result<RegExpNode, RegExpError> {
        // This is the recursive entry for groups and lookarounds. The
        // compiler's stack estimate covers regress, not this parser.
        if self.validate_core && crate::stack_guard::ensure_stack().is_err() {
            self.limit_reached = true;
            return Err(self.err("Insufficient stack for RegExp validation"));
        }
        self.depth += 1;
        if self.depth > MAX_REGEXP_DEPTH + u32::from(self.validate_core) {
            self.limit_reached = true;
            self.depth -= 1;
            return Err(self.err("RegExp pattern nesting too deep"));
        }
        // During validation, discard terms, alternatives and class ranges
        // as they are checked. Only AST construction needs collection limits.
        let result = self.parse_disjunction_inner();
        self.depth -= 1;
        result
    }

    fn parse_disjunction_inner(&mut self) -> Result<RegExpNode, RegExpError> {
        // §22.2.1.1 MightBothParticipate. Only names introduced since
        // entry can be reused by a sibling alternative. The common case
        // (no |) needs just the log position, regardless of outer names.
        let base = self.name_log.len();
        let first = self.parse_alternative()?;
        if !self.eat('|') {
            return Ok(first);
        }
        let mut alternatives = vec![first];
        let mut earlier = Vec::new();
        loop {
            for name in self.name_log.drain(base..) {
                self.seen_group_names.remove(&name);
                earlier.push(name);
            }
            if alternatives.len() >= MAX_REGEXP_PARTS {
                return Err(self.err("Too many elements in regexp"));
            }
            let next = self.parse_alternative()?;
            if !self.validate_core {
                alternatives.push(next);
            }
            if !self.eat('|') {
                break;
            }
        }
        for name in earlier {
            if self.seen_group_names.insert(name.clone()) {
                self.name_log.push(name);
            }
        }
        Ok(RegExpNode::Disjunction(alternatives))
    }

    /// Parse an alternative: term*
    fn parse_alternative(&mut self) -> Result<RegExpNode, RegExpError> {
        let mut terms = Vec::new();
        while let Some(c) = self.peek() {
            if c == '|' || c == ')' {
                break;
            }
            if terms.len() >= MAX_REGEXP_PARTS {
                return Err(self.err("Too many elements in regexp"));
            }
            let term = self.parse_term()?;
            if !self.validate_core {
                terms.push(term);
            }
        }
        if terms.len() == 1 {
            Ok(terms.remove(0))
        } else {
            Ok(RegExpNode::Alternative(terms))
        }
    }

    /// Parse a term: atom quantifier?
    fn parse_term(&mut self) -> Result<RegExpNode, RegExpError> {
        let atom = self.parse_atom()?;
        self.parse_quantifier(atom)
    }

    /// Parse an atom.
    fn parse_atom(&mut self) -> Result<RegExpNode, RegExpError> {
        let c = self
            .peek()
            .ok_or_else(|| self.err("Unexpected end of pattern"))?;

        match c {
            '.' => {
                self.advance();
                Ok(RegExpNode::Dot)
            }
            '^' => {
                self.advance();
                Ok(RegExpNode::Assertion(AssertionKind::Start))
            }
            '$' => {
                self.advance();
                Ok(RegExpNode::Assertion(AssertionKind::End))
            }
            '[' => self.parse_char_class(),
            '(' => self.parse_group(),
            '\\' => self.parse_escape(),
            // Quantifiers (pipe and closing paren are handled by callers)
            '*' | '+' | '?' => Err(self.err(format!("Nothing to repeat ('{c}')"))),
            // §22.2.1 PatternCharacter excludes unescaped SyntaxCharacters.
            '{' | '}' | ']' if self.validate_core => Err(self.err("Unexpected syntax character")),
            // A10/B8: `{` — in unicode mode, lone `{` is an error;
            // in non-unicode mode, `{` not forming a valid quantifier is a literal
            '{' => {
                if self.is_unicode() {
                    Err(self.err("Nothing to repeat ('{')"))
                } else {
                    self.advance();
                    Ok(RegExpNode::Literal('{'))
                }
            }
            // R4: lone `}` and `]` are syntax errors in unicode mode
            '}' | ']' if self.is_unicode() => {
                Err(self.err(format!("Lone '{c}' not allowed in unicode mode")))
            }
            _ => {
                self.advance();
                Ok(RegExpNode::Literal(c))
            }
        }
    }

    /// Parse a quantifier suffix (if present).
    fn parse_quantifier(&mut self, atom: RegExpNode) -> Result<RegExpNode, RegExpError> {
        let (min, max) = match self.peek() {
            Some('*') => {
                self.advance();
                ("0", None)
            }
            Some('+') => {
                self.advance();
                ("1", None)
            }
            Some('?') => {
                self.advance();
                ("0", Some("1"))
            }
            Some('{') => {
                let save = self.pos;
                let Some(bounds) = self.try_parse_braced_quantifier() else {
                    self.pos = save;
                    return Ok(atom);
                };
                bounds
            }
            _ => return Ok(atom),
        };
        let greedy = !self.eat('?');

        // §22.2.1.1 compares mathematical values. Equal-length decimal
        // strings without leading zeros sort in numeric order.
        if let Some(upper) = max {
            let lo = min.trim_start_matches('0');
            let hi = upper.trim_start_matches('0');
            if (lo.len(), lo) > (hi.len(), hi) {
                return Err(self.err("Quantifier range out of order"));
            }
        }

        // E5/§22.2.1: Only non-quantifiable assertions are rejected.
        // Lookahead (?=...) and (?!...) are QuantifiableAssertion — allowed.
        if let RegExpNode::Assertion(ref kind) = atom {
            let is_quantifiable = matches!(
                kind,
                AssertionKind::Lookahead(_) | AssertionKind::NegativeLookahead(_)
            );
            if self.validate_core || !is_quantifiable {
                return Err(self.err("Cannot quantify assertion"));
            }
        }

        // Only the public AST stores u32 bounds. The runtime matcher
        // receives the original pattern, including all decimal digits.
        if self.validate_core {
            return Ok(atom);
        }
        let bound = |digits: &str| {
            digits
                .parse::<u32>()
                .map_err(|_| self.err("Quantifier value too large"))
        };
        Ok(RegExpNode::Quantifier {
            body: Box::new(atom),
            min: bound(min)?,
            max: max.map(bound).transpose()?,
            greedy,
        })
    }

    fn try_parse_braced_quantifier(&mut self) -> Option<(&'a str, Option<&'a str>)> {
        self.advance(); // skip {
        let min = self.parse_digits()?;
        let max = if self.eat(',') {
            self.parse_digits()
        } else {
            Some(min)
        };
        self.eat('}').then_some((min, max))
    }

    fn parse_digits(&mut self) -> Option<&'a str> {
        let start = self.pos;
        while matches!(self.peek(), Some('0'..='9')) {
            self.advance();
        }
        (start != self.pos).then_some(&self.source[start..self.pos])
    }

    /// Parse a character class `[...]`.
    pub(super) fn parse_char_class(&mut self) -> Result<RegExpNode, RegExpError> {
        self.depth += 1;
        if !self.validate_core && self.depth > MAX_REGEXP_DEPTH {
            self.depth -= 1;
            return Err(self.err("Character class nesting too deep"));
        }
        self.advance(); // skip [
        let negated = self.eat('^');

        // T3: v-flag uses ClassSetExpression with set operations
        if self.flags.unicode_sets {
            let result = self.parse_class_set_expression(negated);
            self.depth -= 1;
            return result;
        }

        let result = self.parse_char_class_inner(negated);
        self.depth -= 1;
        result
    }

    fn parse_char_class_inner(&mut self, negated: bool) -> Result<RegExpNode, RegExpError> {
        let mut ranges = Vec::new();

        loop {
            match self.peek() {
                None => {
                    return Err(self.err("Unterminated character class"));
                }
                Some(']') => {
                    self.advance();
                    break;
                }
                _ => {
                    if ranges.len() >= MAX_REGEXP_PARTS {
                        return Err(self.err("Too many elements in regexp"));
                    }
                    let atom = self.parse_class_atom()?;
                    if self.peek() == Some('-') && self.peek_next() != Some(']') {
                        self.advance(); // skip -
                        let end = self.parse_class_atom()?;
                        // A12: validate character class range
                        if let (Some(start_c), Some(end_c)) =
                            (class_atom_char(&atom), class_atom_char(&end))
                        {
                            if !self.validate_core && start_c > end_c {
                                return Err(self.err("Range out of order in character class"));
                            }
                        } else {
                            // A12: class escapes (\d, \w, etc.) cannot be range endpoints
                            return Err(self.err("Invalid range in character class"));
                        }
                        if !self.validate_core {
                            ranges.push(CharRange::Range(atom, end));
                        }
                    } else if !self.validate_core {
                        ranges.push(CharRange::Single(atom));
                    }
                }
            }
        }

        Ok(RegExpNode::CharClass { negated, ranges })
    }

    /// R8: Handle `\b` (backspace) and `\B` (error) inside character classes.
    /// Shared by `parse_class_atom` and `parse_v_class_atom`.
    pub(super) fn parse_class_escape_prefix(
        &mut self,
    ) -> Result<Option<CharClassAtom>, RegExpError> {
        if self.peek() == Some('b') {
            self.advance();
            return Ok(Some(CharClassAtom::Escape(EscapeKind::Identity('\x08'))));
        }
        if self.peek() == Some('B') {
            return Err(self.err("\\B is not valid inside a character class"));
        }
        Ok(None)
    }

    fn parse_class_atom(&mut self) -> Result<CharClassAtom, RegExpError> {
        match self.peek() {
            Some('\\') => {
                self.advance();
                if let Some(atom) = self.parse_class_escape_prefix()? {
                    return Ok(atom);
                }
                let esc = self.parse_escape_kind()?;
                Ok(CharClassAtom::Escape(esc))
            }
            Some(c) => {
                self.advance();
                Ok(CharClassAtom::Literal(c))
            }
            None => Err(self.err("Unexpected end in character class")),
        }
    }

    // ECMA-262 §22.2.1.1 requires fewer than 2^32 - 1 captures.
    fn count_capture(&mut self) -> Result<(), RegExpError> {
        if self.group_count >= u32::MAX - 1 {
            return Err(self.err("Too many capturing groups"));
        }
        self.group_count += 1;
        Ok(())
    }

    /// Parse a group `(...)`.
    fn parse_group(&mut self) -> Result<RegExpNode, RegExpError> {
        self.advance(); // skip (

        let kind = if self.eat('?') {
            match self.peek() {
                Some(':') => {
                    self.advance();
                    GroupKind::NonCapturing
                }
                // Modifiers do not change the capture count. The matcher
                // validates their spelling and applies their effects.
                Some('i' | 'm' | 's' | '-') if self.validate_core => {
                    while matches!(self.peek(), Some('i' | 'm' | 's' | '-')) {
                        self.advance();
                    }
                    if !self.eat(':') {
                        return Err(self.err("Invalid group modifier"));
                    }
                    GroupKind::NonCapturing
                }
                Some('=') => {
                    return self.parse_lookaround(AssertionKind::Lookahead, "lookahead");
                }
                Some('!') => {
                    return self
                        .parse_lookaround(AssertionKind::NegativeLookahead, "negative lookahead");
                }
                Some('<') => {
                    self.advance();
                    match self.peek() {
                        Some('=') => {
                            return self.parse_lookaround(AssertionKind::Lookbehind, "lookbehind");
                        }
                        Some('!') => {
                            return self.parse_lookaround(
                                AssertionKind::NegativeLookbehind,
                                "negative lookbehind",
                            );
                        }
                        _ => {
                            // Named group (?<name>...)
                            let name = self.parse_group_name_definition()?;
                            self.count_capture()?;
                            GroupKind::Named(name)
                        }
                    }
                }
                _ => {
                    return Err(self.err("Invalid group specifier"));
                }
            }
        } else {
            self.count_capture()?;
            GroupKind::Capturing
        };

        let body = self.parse_disjunction()?;
        if !self.eat(')') {
            return Err(self.err("Unterminated group"));
        }

        Ok(RegExpNode::Group {
            kind,
            body: Box::new(body),
        })
    }

    /// R8: Shared parser for lookahead/lookbehind assertions.
    fn parse_lookaround(
        &mut self,
        make_kind: fn(Box<RegExpNode>) -> AssertionKind,
        label: &str,
    ) -> Result<RegExpNode, RegExpError> {
        self.advance();
        let body = self.parse_disjunction()?;
        if !self.eat(')') {
            return Err(self.err(format!("Unterminated {label}")));
        }
        Ok(RegExpNode::Assertion(make_kind(Box::new(body))))
    }

    /// Parse a group name (for definitions). Validates and tracks duplicates.
    fn parse_group_name_definition(&mut self) -> Result<String, RegExpError> {
        let name = self.parse_group_name_raw()?;
        // A14: check for duplicate group names
        if !self.seen_group_names.insert(name.clone()) {
            return Err(self.err(format!("Duplicate group name '{name}'")));
        }
        self.name_log.push(name.clone());
        Ok(name)
    }

    pub(super) fn parse_group_name_raw(&mut self) -> Result<String, RegExpError> {
        let mut name = String::new();
        loop {
            // The public AST caps stored names. Runtime validation must
            // accept the same identifiers as the matcher (§22.2.1).
            if !self.validate_core && name.len() >= 1024 {
                return Err(self.err("Group name exceeds maximum length"));
            }
            let start = self.pos;
            let c = match self.advance() {
                Some('>') if !name.is_empty() => return Ok(name),
                Some('>') => return Err(self.err("Empty group name")),
                Some('\\') => self.parse_group_name_unicode_escape()?,
                Some(c) => {
                    if let Some(&pair) = self.name_pairs.get(&start) {
                        self.advance();
                        pair
                    } else {
                        c
                    }
                }
                None => return Err(self.err("Unterminated group name")),
            };
            // §22.2.1.1 applies the same checks to escaped and raw characters.
            if name.is_empty() {
                if !matches!(c, '$' | '_') && !CodePointSetData::new::<IdStart>().contains(c) {
                    return Err(
                        self.err("Group name must start with an identifier start character")
                    );
                }
            } else if !matches!(c, '$' | '\u{200C}' | '\u{200D}')
                && !CodePointSetData::new::<IdContinue>().contains(c)
            {
                return Err(self.err("Invalid group name"));
            }
            name.push(c);
        }
    }

    /// ECMA-262 §22.2.1 RegExpIdentifierStart and RegExpIdentifierPart always
    /// use RegExpUnicodeEscapeSequence[+UnicodeMode]. Only fixed-width escapes pair.
    fn parse_group_name_unicode_escape(&mut self) -> Result<char, RegExpError> {
        if !self.eat('u') {
            return Err(self.err("Expected 'u' after '\\' in group name"));
        }
        let braced = self.peek() == Some('{');
        let mut value = self
            .parse_unicode_escape_value()
            .ok_or_else(|| self.err("Invalid unicode escape in group name"))?;
        if !braced && (0xD800..=0xDBFF).contains(&value) {
            if !self.eat('\\') || !self.eat('u') || self.peek() == Some('{') {
                return Err(self.err("Expected trail surrogate escape in group name"));
            }
            let trail = self
                .parse_unicode_escape_value()
                .filter(|v| (0xDC00..=0xDFFF).contains(v))
                .ok_or_else(|| self.err("Invalid trail surrogate in group name"))?;
            value = 0x1_0000 + ((value - 0xD800) << 10) + (trail - 0xDC00);
        }
        char::from_u32(value).ok_or_else(|| self.err("Invalid unicode code point in group name"))
    }
}
