//! Object literal, property key, template literal, and method function parsing.

use crate::arena::NodeId;
#[allow(clippy::wildcard_imports)]
// AST module exports 50+ node types used pervasively in parser.
use crate::ast::*;
use crate::atom::Atom;
use crate::error::JsParseErrorKind;
use crate::span::Span;
use crate::token::TokenKind;

use super::context::{FunctionKind, SuperUse};
use super::{CoverErrors, Parser};

impl Parser<'_> {
    /// Parse object literal.
    #[allow(clippy::too_many_lines)]
    // Single match dispatcher over token/AST variants.
    pub(super) fn parse_object_literal(&mut self) -> NodeId<Expr> {
        let start = self.span();
        self.advance(); // skip {
        let mut properties = Vec::new();
        let mut has_proto = false;
        let mut duplicate = None;
        let mut initialized_name = None;
        let mut spread_comma = None;

        while !matches!(self.at(), TokenKind::RBrace | TokenKind::Eof) && !self.aborted {
            let prop_start = self.span();

            // Spread property: `...expr`
            if matches!(self.at(), TokenKind::Ellipsis) {
                self.advance();
                let expr = self.parse_assignment_expression();
                let end = self.exprs.get(expr).span;
                let mut flags = PropertyFlags::default();
                flags.set_spread();
                properties.push(Property {
                    kind: PropertyKind::Init,
                    key: PropertyKey::Computed(expr),
                    value: None,
                    flags,
                    span: prop_start.merge(end),
                });
                if matches!(self.at(), TokenKind::Comma) {
                    spread_comma.get_or_insert(self.span());
                }
                self.expect_comma_unless(&TokenKind::RBrace);
                continue;
            }

            // R5: shared method prefix parsing (get/set/async/*)
            let prefixes = self.parse_method_prefixes(false);
            let method_kind = prefixes.method_kind;
            let is_async = prefixes.is_async;
            let is_generator = prefixes.is_generator;

            // Parse property key
            let (key, computed) = self.parse_property_key();

            // Method shorthand: `key(params) { body }`
            if matches!(self.at(), TokenKind::LParen) {
                let func =
                    self.parse_method_function(prop_start, is_async, is_generator, false, false);
                self.validate_accessor_params(method_kind, &func.params);
                let property_kind = match method_kind {
                    MethodKind::Get => PropertyKind::Get,
                    MethodKind::Set => PropertyKind::Set,
                    MethodKind::Method | MethodKind::Constructor => PropertyKind::Init,
                };
                let func_span = func.span;
                let value = self.exprs.alloc(Expr {
                    kind: ExprKind::Function(Box::new(func)),
                    span: func_span,
                });
                let mut flags = PropertyFlags::default();
                if computed {
                    flags.set_computed();
                }
                if matches!(method_kind, MethodKind::Method | MethodKind::Constructor) {
                    flags.set_method();
                }
                properties.push(Property {
                    kind: property_kind,
                    key,
                    value: Some(value),
                    flags,
                    span: prop_start.merge(func_span),
                });
            } else if matches!(self.at(), TokenKind::Colon) {
                // `key: value`
                self.advance();
                let val = self.parse_assignment_expression();
                let val_span = self.exprs.get(val).span;
                let mut flags = PropertyFlags::default();
                // §§13.2.5.1 and 13.2.5.6 use the same static-key test.
                if !computed && matches!(method_kind, MethodKind::Method | MethodKind::Constructor)
                {
                    let is_proto = match &key {
                        PropertyKey::Identifier(name) => *name == self.atoms.proto,
                        PropertyKey::Literal(Literal::String(s)) => *s == self.atoms.proto,
                        _ => false,
                    };
                    if is_proto {
                        if has_proto {
                            duplicate.get_or_insert(prop_start);
                        }
                        has_proto = true;
                        flags.set_proto_setter();
                    }
                }
                if computed {
                    flags.set_computed();
                }
                properties.push(Property {
                    kind: PropertyKind::Init,
                    key,
                    value: Some(val),
                    flags,
                    span: prop_start.merge(val_span),
                });
            } else {
                // Shorthand property `{ x }` or `{ x = default }`
                let shorthand_value = self.parse_optional_initializer();
                let end = shorthand_value.map_or(prop_start, |v| self.exprs.get(v).span);
                if shorthand_value.is_some() {
                    initialized_name.get_or_insert(prop_start.merge(end));
                }

                if let PropertyKey::Identifier(name) = key {
                    self.check_shorthand_name(name, prop_start);
                    let ident = self.exprs.alloc(Expr {
                        kind: ExprKind::Identifier(name),
                        span: prop_start,
                    });
                    let value = if let Some(default_val) = shorthand_value {
                        let span = prop_start.merge(self.exprs.get(default_val).span);
                        self.exprs.alloc(Expr {
                            kind: ExprKind::Assignment {
                                left: ident,
                                op: AssignOp::Assign,
                                right: default_val,
                            },
                            span,
                        })
                    } else {
                        ident
                    };
                    let mut flags = PropertyFlags::default();
                    flags.set_shorthand();
                    properties.push(Property {
                        kind: PropertyKind::Init,
                        key,
                        value: Some(value),
                        flags,
                        span: prop_start.merge(end),
                    });
                } else {
                    self.error(
                        JsParseErrorKind::UnexpectedToken,
                        "Shorthand property must be an identifier".into(),
                    );
                }
            }

            if self.check_list_limit(properties.len(), "object properties") {
                break;
            }
            self.expect_comma_unless(&TokenKind::RBrace);
        }

        let end = self.span();
        let _ = self.expect(&TokenKind::RBrace);

        let id = self.exprs.alloc(Expr {
            kind: ExprKind::Object(properties),
            span: start.merge(end),
        });
        if duplicate.is_some() || initialized_name.is_some() {
            let errors = CoverErrors {
                duplicate_proto: duplicate,
                initialized_name,
            };
            self.cover_errors.insert(id.index(), errors);
        }
        if let Some(span) = spread_comma {
            self.spread_commas.insert(id.index(), span);
        }
        id
    }

    /// Parse a property key.
    pub(crate) fn parse_property_key(&mut self) -> (PropertyKey, bool) {
        match *self.at() {
            TokenKind::LBracket => {
                self.advance();
                let expr = self.parse_assignment_expression();
                let _ = self.expect(&TokenKind::RBracket);
                (PropertyKey::Computed(expr), true)
            }
            TokenKind::Identifier(name) => {
                self.advance();
                (PropertyKey::Identifier(name), false)
            }
            TokenKind::StringLiteral(s) => {
                self.advance();
                (PropertyKey::Literal(Literal::String(s)), false)
            }
            TokenKind::NumericLiteral(n) => {
                self.advance();
                (PropertyKey::Literal(Literal::Number(n)), false)
            }
            TokenKind::BigIntLiteral(n) => {
                self.advance();
                (PropertyKey::Literal(Literal::BigInt(n)), false)
            }
            TokenKind::PrivateIdentifier(name) => {
                self.advance();
                (PropertyKey::PrivateIdentifier(name), false)
            }
            TokenKind::Keyword(kw) => {
                let name = self.intern(kw.as_str());
                self.advance();
                (PropertyKey::Identifier(name), false)
            }
            _ => {
                self.error(
                    JsParseErrorKind::UnexpectedToken,
                    format!("Expected property name, got {:?}", self.at()),
                );
                self.advance();
                (PropertyKey::Identifier(Atom::EMPTY), false)
            }
        }
    }

    /// Parse a template literal (no-sub or head+middles+tail).
    pub(crate) fn parse_template_literal(&mut self) -> TemplateLiteral {
        let start = self.span();
        match *self.at() {
            TokenKind::TemplateNoSub { cooked, raw } => {
                self.advance();
                TemplateLiteral {
                    quasis: vec![TemplateElement {
                        raw,
                        cooked,
                        tail: true,
                        span: start,
                    }],
                    expressions: Vec::new(),
                    span: start,
                }
            }
            TokenKind::TemplateHead { cooked, raw } => {
                let head_span = self.span();
                self.advance();
                let mut quasis = vec![TemplateElement {
                    raw,
                    cooked,
                    tail: false,
                    span: head_span,
                }];
                let mut expressions = Vec::new();

                loop {
                    if self.aborted {
                        break;
                    }
                    if self.check_list_limit(expressions.len(), "template expressions") {
                        break;
                    }
                    // Parse expression inside ${ ... }
                    let expr = self.parse_expression();
                    expressions.push(expr);

                    // Expect } and lex template part
                    if !matches!(self.at(), TokenKind::RBrace) {
                        self.error(
                            JsParseErrorKind::UnterminatedTemplate,
                            "Expected '}' in template literal".into(),
                        );
                        break;
                    }
                    let part = self.lex_template_part();
                    let part_span = part.span;

                    match part.kind {
                        TokenKind::TemplateTail { cooked, raw } => {
                            quasis.push(TemplateElement {
                                raw,
                                cooked,
                                tail: true,
                                span: part_span,
                            });
                            self.advance_after_template_part(part_span.end);
                            break;
                        }
                        TokenKind::TemplateMiddle { cooked, raw } => {
                            quasis.push(TemplateElement {
                                raw,
                                cooked,
                                tail: false,
                                span: part_span,
                            });
                            self.advance_after_template_part(part_span.end);
                        }
                        _ => {
                            self.error(
                                JsParseErrorKind::UnterminatedTemplate,
                                "Unexpected template token".into(),
                            );
                            break;
                        }
                    }
                }

                let end = quasis.last().map_or(start, |q| q.span);
                TemplateLiteral {
                    quasis,
                    expressions,
                    span: start.merge(end),
                }
            }
            _ => {
                self.error(
                    JsParseErrorKind::UnexpectedToken,
                    "Expected template literal".into(),
                );
                TemplateLiteral {
                    quasis: Vec::new(),
                    expressions: Vec::new(),
                    span: start,
                }
            }
        }
    }

    /// Advance the parser's current token after `lex_template_part()` has been called.
    /// `lex_template_part()` consumes the template span from the lexer but leaves
    /// `self.current` stale; this fetches the next real token. The consumed token
    /// is the template part, which ends at `part_end`.
    fn advance_after_template_part(&mut self, part_end: u32) {
        self.prev_end = part_end;
        let (next, nl) = self.lexer.next_token();
        self.current = next;
        self.had_newline_before = nl;
    }

    /// Parse method function body (for object/class methods). `start` is the first
    /// token of the MethodDefinition: `get`, `set`, `async`, `*` or the key.
    /// `super()` is allowed if both `is_constructor` and `is_derived_constructor`.
    #[allow(clippy::fn_params_excessive_bools)] // ECMAScript MethodDefinition has independent async/generator/constructor flags.
    pub(crate) fn parse_method_function(
        &mut self,
        start: Span,
        is_async: bool,
        is_generator: bool,
        is_constructor: bool,
        is_derived_constructor: bool,
    ) -> Function {
        let kind = FunctionKind {
            is_async,
            is_generator,
            super_use: match (is_constructor, is_derived_constructor) {
                (true, true) => SuperUse::DerivedConstructor,
                (true, false) => SuperUse::BaseConstructor,
                (false, _) => SuperUse::Property,
            },
        };
        let params = self.within(kind.parameters(), Self::parse_formal_params);
        let body = self.within(kind.body(), Self::parse_function_body);

        Function {
            name: None,
            params,
            body,
            is_async,
            is_generator,
            span: self.span_from(start),
        }
    }
}
