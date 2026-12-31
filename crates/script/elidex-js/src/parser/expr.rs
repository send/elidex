//! Pratt expression parser.

use crate::arena::NodeId;
#[allow(clippy::wildcard_imports)]
// AST module exports 50+ node types used pervasively in parser.
use crate::ast::*;
use crate::error::JsParseErrorKind;
use crate::span::Span;
use crate::token::{Keyword, TokenKind};

use super::context::Region;
use super::Parser;

/// Binding power (precedence) levels.
/// Higher = tighter binding.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Bp(pub(crate) u8);

impl Bp {
    const ASSIGN: Self = Self(2);
    const CONDITIONAL: Self = Self(3);
    const NULL_COAL: Self = Self(4);
    const OR: Self = Self(5);
    const AND: Self = Self(6);
    const BIT_OR: Self = Self(7);
    const BIT_XOR: Self = Self(8);
    const BIT_AND: Self = Self(9);
    const EQUALITY: Self = Self(10);
    const RELATIONAL: Self = Self(11);
    const SHIFT: Self = Self(12);
    const ADDITIVE: Self = Self(13);
    const MULTIPLICATIVE: Self = Self(14);
    const EXPONENTIAL: Self = Self(15);
    const UNARY: Self = Self(16);
    const POSTFIX: Self = Self(17);
}

/// What the comma list that is being read may turn out to be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum CoverList {
    /// An expression: it is in no parentheses of its own.
    None,
    /// `CoverParenthesizedExpressionAndArrowParameterList`.
    Parens,
    /// The Arguments of `CoverCallExpressionAndAsyncArrowHead`.
    Arguments,
}

impl Parser<'_> {
    // ── Public entry points ──────────────────────────────────────────
    //
    // The `In` parameter of the grammar (ECMA-262 §13.10) is `!context.no_in`.
    // `parse_assignment_expression`, `parse_expression` and `parse_sequence`
    // are `[+In]`, also inside the head of a `for`. The few productions that
    // pass the parameter on (`[?In]`) use `parse_assignment_expression_same_in`.

    /// Parse an expression (assignment level, no comma) in which `in` is an
    /// operator.
    pub(crate) fn parse_assignment_expression(&mut self) -> NodeId<Expr> {
        self.parse_assignment_expression_with(false)
    }

    fn parse_assignment_expression_with(&mut self, no_in: bool) -> NodeId<Expr> {
        let outer = std::mem::replace(&mut self.context.no_in, no_in);
        let expr = self.parse_assignment_expression_same_in();
        self.context.no_in = outer;
        expr
    }

    /// `AssignmentExpression[?In]`: `in` is an operator if it is one around
    /// this expression.
    pub(super) fn parse_assignment_expression_same_in(&mut self) -> NodeId<Expr> {
        self.parse_expr_bp(Bp::ASSIGN)
    }

    /// Parse an expression including comma sequences, in which `in` is an
    /// operator.
    pub(crate) fn parse_expression(&mut self) -> NodeId<Expr> {
        self.parse_sequence_with(false, CoverList::None).0
    }

    /// The expression that a `for` head starts with: `Expression[~In]` of
    /// §14.7.4, or the target of §14.7.5, which the caller checks.
    pub(super) fn parse_expression_no_in(&mut self) -> NodeId<Expr> {
        self.parse_sequence_with(true, CoverList::None).0
    }

    /// The comma sequence of `parse_expression`. Inside parentheses, a comma
    /// directly before `)` ends the sequence and its span is returned; the
    /// caller decides whether that comma is allowed.
    pub(super) fn parse_sequence(&mut self, cover: CoverList) -> (NodeId<Expr>, Option<Span>) {
        self.parse_sequence_with(false, cover)
    }

    fn parse_sequence_with(
        &mut self,
        no_in: bool,
        cover: CoverList,
    ) -> (NodeId<Expr>, Option<Span>) {
        // Only the Arguments can start with a `...`: the parameter list's own
        // first `...` is read before this.
        let first = if cover == CoverList::Arguments && matches!(self.at(), TokenKind::Ellipsis) {
            self.parse_spread_in_parens()
        } else {
            self.parse_assignment_expression_with(no_in)
        };
        if !matches!(self.at(), TokenKind::Comma) {
            return (first, None);
        }
        let mut trailing_comma = None;
        let start = self.exprs.get(first).span;
        let mut exprs = vec![first];
        while matches!(self.at(), TokenKind::Comma) && !self.aborted {
            let comma = self.span();
            self.advance();
            if cover != CoverList::None && matches!(self.at(), TokenKind::RParen) {
                trailing_comma = Some(comma);
                break;
            }
            // The parameter list of an arrow function, and the arguments of
            // `async(..)`, take a `...` here; the caller checks which it was.
            exprs.push(
                if cover != CoverList::None && matches!(self.at(), TokenKind::Ellipsis) {
                    self.parse_spread_in_parens()
                } else {
                    self.parse_assignment_expression_with(no_in)
                },
            );
            if self.check_list_limit(exprs.len(), "sequence expressions") {
                break;
            }
        }
        if exprs.len() == 1 {
            return (first, trailing_comma);
        }
        let end = self
            .exprs
            .get(*exprs.last().expect("sequence has at least two elements"))
            .span;
        let sequence = self.exprs.alloc(Expr {
            kind: ExprKind::Sequence(exprs),
            span: start.merge(end),
        });
        (sequence, trailing_comma)
    }

    /// `... element` inside parentheses
    /// (CoverParenthesizedExpressionAndArrowParameterList, or the Arguments
    /// of CoverCallExpressionAndAsyncArrowHead). `...` is no expression of its
    /// own: every production that allows it reads the token itself.
    fn parse_spread_in_parens(&mut self) -> NodeId<Expr> {
        let start = self.span();
        self.advance();
        let arg = self.parse_assignment_expression();
        let end = self.exprs.get(arg).span;
        self.exprs.alloc(Expr {
            kind: ExprKind::Spread(arg),
            span: start.merge(end),
        })
    }

    // ── Pratt parser core ────────────────────────────────────────────

    fn parse_expr_bp(&mut self, min_bp: Bp) -> NodeId<Expr> {
        if !self.enter_recursion() {
            return self.error_expr(self.span());
        }
        let lhs = self.parse_prefix(min_bp);
        // ECMA-262 §13.15: an arrow function is not an operand of an operator.
        if min_bp > Bp::ASSIGN && self.is_arrow_function(lhs) {
            self.reject_arrow_operand(lhs);
        }
        let result = self.parse_expr_bp_from(lhs, min_bp);
        self.leave_recursion();
        result
    }

    /// Continue Pratt parsing from an already-parsed LHS expression.
    fn parse_expr_bp_from(&mut self, mut lhs: NodeId<Expr>, min_bp: Bp) -> NodeId<Expr> {
        loop {
            // ECMA-262 §13.15: these are whole AssignmentExpressions, so no
            // operator follows one that is not in parentheses.
            if self.aborted
                || matches!(
                    self.exprs.get(lhs).kind,
                    ExprKind::Arrow(_)
                        | ExprKind::Assignment { .. }
                        | ExprKind::Conditional { .. }
                        | ExprKind::Yield { .. }
                )
            {
                break;
            }

            // Postfix operators
            if matches!(self.at(), TokenKind::PlusPlus | TokenKind::MinusMinus)
                && !self.had_newline_before
                && min_bp <= Bp::POSTFIX
            {
                // V1/V9: validate update target
                self.validate_assign_target(
                    lhs,
                    false,
                    "Invalid left-hand side in postfix operation",
                );
                let op = if matches!(self.at(), TokenKind::PlusPlus) {
                    UpdateOp::Increment
                } else {
                    UpdateOp::Decrement
                };
                let op_span = self.span();
                self.advance();
                let lhs_span = self.exprs.get(lhs).span;
                lhs = self.exprs.alloc(Expr {
                    kind: ExprKind::Update {
                        op,
                        prefix: false,
                        argument: lhs,
                    },
                    span: lhs_span.merge(op_span),
                });
                continue;
            }

            // Infix operators
            if let Some((op_bp, assoc)) = self.infix_bp() {
                if op_bp < min_bp {
                    break;
                }
                let next_bp = if assoc == Assoc::Right {
                    Bp(op_bp.0) // right-associative: same bp
                } else {
                    Bp(op_bp.0 + 1) // left-associative: higher bp
                };

                lhs = self.parse_infix(lhs, next_bp);
                continue;
            }

            break;
        }

        lhs
    }

    /// Parse a prefix expression (unary, primary, or prefix update).
    #[allow(clippy::too_many_lines)]
    // Single match dispatcher over token/AST variants.
    fn parse_prefix(&mut self, min_bp: Bp) -> NodeId<Expr> {
        let start = self.span();

        match *self.at() {
            // Prefix unary
            TokenKind::Not => self.parse_unary_prefix(UnaryOp::Not, start),
            TokenKind::Tilde => self.parse_unary_prefix(UnaryOp::BitwiseNot, start),
            TokenKind::Plus => self.parse_unary_prefix(UnaryOp::Plus, start),
            TokenKind::Minus => self.parse_unary_prefix(UnaryOp::Minus, start),
            TokenKind::Keyword(Keyword::Typeof) => self.parse_unary_prefix(UnaryOp::Typeof, start),
            TokenKind::Keyword(Keyword::Void) => self.parse_unary_prefix(UnaryOp::Void, start),
            TokenKind::Keyword(Keyword::Delete) => {
                self.advance();
                let arg = self.parse_expr_bp(Bp::UNARY);
                // B19: `delete identifier` is a syntax error in strict mode (elidex always strict)
                if matches!(self.exprs.get(arg).kind, ExprKind::Identifier(_)) {
                    self.error(
                        JsParseErrorKind::UnexpectedToken,
                        "Cannot delete an unqualified identifier in strict mode".into(),
                    );
                }
                self.check_private_delete(arg);
                let end = self.exprs.get(arg).span;
                self.exprs.alloc(Expr {
                    kind: ExprKind::Unary {
                        op: UnaryOp::Delete,
                        argument: arg,
                    },
                    span: start.merge(end),
                })
            }
            // Prefix update
            TokenKind::PlusPlus | TokenKind::MinusMinus => {
                let op = if matches!(self.at(), TokenKind::PlusPlus) {
                    UpdateOp::Increment
                } else {
                    UpdateOp::Decrement
                };
                self.advance();
                let arg = self.parse_expr_bp(Bp::UNARY);
                // V1/V9: validate update target
                self.validate_assign_target(
                    arg,
                    false,
                    "Invalid left-hand side in prefix operation",
                );
                let end = self.exprs.get(arg).span;
                self.exprs.alloc(Expr {
                    kind: ExprKind::Update {
                        op,
                        prefix: true,
                        argument: arg,
                    },
                    span: start.merge(end),
                })
            }
            // Await — B21: also valid at top level in modules (not inside sync functions)
            TokenKind::Identifier(s)
                if s == self.atoms.r#await && self.context.code.grammar.awaits =>
            {
                self.note_await(start);
                self.advance();
                let arg = self.parse_expr_bp(Bp::UNARY);
                let end = self.exprs.get(arg).span;
                self.exprs.alloc(Expr {
                    kind: ExprKind::Await(arg),
                    span: start.merge(end),
                })
            }
            // S3: yield is a reserved keyword in strict mode; parse as expression in generators
            TokenKind::Keyword(Keyword::Yield) if self.context.code.grammar.yields => {
                // §13.15: a YieldExpression is a whole AssignmentExpression,
                // so it is not an operand of an operator.
                if min_bp > Bp::ASSIGN {
                    self.error(
                        JsParseErrorKind::UnexpectedToken,
                        "A 'yield' expression here must be in parentheses".into(),
                    );
                }
                self.parse_yield_expression(start)
            }
            // B5: #x in obj — private field membership test (ES2022)
            TokenKind::PrivateIdentifier(name) => {
                self.advance();
                // §13.10: `PrivateIdentifier in ShiftExpression` is a
                // RelationalExpression, so no tighter operator takes it.
                if min_bp <= Bp::RELATIONAL && !self.context.no_in && self.at_keyword(Keyword::In) {
                    self.note_private_reference(name, start);
                    self.advance();
                    let right = self.parse_expr_bp(Bp::SHIFT);
                    let end = self.exprs.get(right).span;
                    self.exprs.alloc(Expr {
                        kind: ExprKind::PrivateIn { name, right },
                        span: start.merge(end),
                    })
                } else {
                    self.error(
                        JsParseErrorKind::UnexpectedToken,
                        "Private identifier '#' can only appear in 'in' expression".into(),
                    );
                    self.error_expr(start)
                }
            }
            _ => self.parse_primary_and_suffix(),
        }
    }

    fn parse_yield_expression(&mut self, start: Span) -> NodeId<Expr> {
        // E3: §15.5.1 — yield expression is not allowed in generator parameter defaults
        if self.context.code.region == Region::Parameters {
            self.error(
                JsParseErrorKind::UnexpectedToken,
                "'yield' expression is not allowed in generator function parameters".into(),
            );
        }
        self.context.arrow_head.note_yield(start);
        self.advance();
        let delegate = matches!(self.at(), TokenKind::Star) && !self.had_newline_before;
        if delegate {
            self.advance();
        }
        // `yield*` requires its operand, on whichever line it is.
        let argument = if (delegate || !self.had_newline_before)
            && !matches!(
                self.at(),
                TokenKind::Semicolon
                    | TokenKind::RBrace
                    | TokenKind::RParen
                    | TokenKind::RBracket
                    | TokenKind::Comma
                    | TokenKind::Colon
                    | TokenKind::Eof
            ) {
            Some(self.parse_assignment_expression_same_in())
        } else if delegate {
            self.error(
                JsParseErrorKind::UnexpectedToken,
                "Expected expression after yield*".into(),
            );
            Some(self.error_expr(start))
        } else {
            None
        };
        let end = argument.map_or(start, |a| self.exprs.get(a).span);
        self.exprs.alloc(Expr {
            kind: ExprKind::Yield { argument, delegate },
            span: start.merge(end),
        })
    }

    // ── Infix parsing ────────────────────────────────────────────────

    fn infix_bp(&self) -> Option<(Bp, Assoc)> {
        match self.at() {
            // Assignment operators (right-associative)
            TokenKind::Eq
            | TokenKind::PlusEq
            | TokenKind::MinusEq
            | TokenKind::StarEq
            | TokenKind::SlashEq
            | TokenKind::PercentEq
            | TokenKind::ExpEq
            | TokenKind::AmpEq
            | TokenKind::PipeEq
            | TokenKind::CaretEq
            | TokenKind::ShlEq
            | TokenKind::ShrEq
            | TokenKind::UShrEq
            | TokenKind::AndEq
            | TokenKind::OrEq
            | TokenKind::NullCoalEq => Some((Bp::ASSIGN, Assoc::Right)),

            // Conditional (ternary) — handled specially
            TokenKind::Question => Some((Bp::CONDITIONAL, Assoc::Right)),

            // Null coalescing
            TokenKind::NullCoal => Some((Bp::NULL_COAL, Assoc::Left)),

            // Logical OR
            TokenKind::Or => Some((Bp::OR, Assoc::Left)),
            // Logical AND
            TokenKind::And => Some((Bp::AND, Assoc::Left)),
            // Bitwise OR
            TokenKind::Pipe => Some((Bp::BIT_OR, Assoc::Left)),
            // Bitwise XOR
            TokenKind::Caret => Some((Bp::BIT_XOR, Assoc::Left)),
            // Bitwise AND
            TokenKind::Amp => Some((Bp::BIT_AND, Assoc::Left)),

            // Equality
            TokenKind::EqEq | TokenKind::NotEq | TokenKind::StrictEq | TokenKind::StrictNe => {
                Some((Bp::EQUALITY, Assoc::Left))
            }

            // Relational
            TokenKind::Lt
            | TokenKind::Gt
            | TokenKind::LtEq
            | TokenKind::GtEq
            | TokenKind::Keyword(Keyword::Instanceof) => Some((Bp::RELATIONAL, Assoc::Left)),
            // `in` operator: not where the head of a `for` can be a for-in
            TokenKind::Keyword(Keyword::In) if !self.context.no_in => {
                Some((Bp::RELATIONAL, Assoc::Left))
            }

            // Shift
            TokenKind::Shl | TokenKind::Shr | TokenKind::UShr => Some((Bp::SHIFT, Assoc::Left)),

            // Additive
            TokenKind::Plus | TokenKind::Minus => Some((Bp::ADDITIVE, Assoc::Left)),

            // Multiplicative
            TokenKind::Star | TokenKind::Slash | TokenKind::Percent => {
                Some((Bp::MULTIPLICATIVE, Assoc::Left))
            }

            // Exponentiation (right-associative)
            TokenKind::Exp => Some((Bp::EXPONENTIAL, Assoc::Right)),

            _ => None,
        }
    }

    // Single match dispatcher over token/AST variants.
    fn parse_infix(&mut self, lhs: NodeId<Expr>, next_bp: Bp) -> NodeId<Expr> {
        let lhs_span = self.exprs.get(lhs).span;

        match *self.at() {
            // Assignment
            TokenKind::Eq => {
                // A10/V9: validate assignment target (= allows destructuring cover grammar)
                self.validate_assign_target(lhs, true, "Invalid left-hand side in assignment");
                self.accept_cover_pattern(lhs);
                self.advance();
                let rhs = self.parse_expr_bp(next_bp);
                let end = self.exprs.get(rhs).span;
                self.exprs.alloc(Expr {
                    kind: ExprKind::Assignment {
                        left: lhs,
                        op: AssignOp::Assign,
                        right: rhs,
                    },
                    span: lhs_span.merge(end),
                })
            }
            tok @ (TokenKind::PlusEq
            | TokenKind::MinusEq
            | TokenKind::StarEq
            | TokenKind::SlashEq
            | TokenKind::PercentEq
            | TokenKind::ExpEq
            | TokenKind::AmpEq
            | TokenKind::PipeEq
            | TokenKind::CaretEq
            | TokenKind::ShlEq
            | TokenKind::ShrEq
            | TokenKind::UShrEq
            | TokenKind::AndEq
            | TokenKind::OrEq
            | TokenKind::NullCoalEq) => {
                // A10/V9: compound assignment requires simple target (no destructuring)
                self.validate_assign_target(lhs, false, "Invalid left-hand side in assignment");
                let op = assign_op_from_token(&tok);
                self.advance();
                let rhs = self.parse_expr_bp(next_bp);
                let end = self.exprs.get(rhs).span;
                self.exprs.alloc(Expr {
                    kind: ExprKind::Assignment {
                        left: lhs,
                        op,
                        right: rhs,
                    },
                    span: lhs_span.merge(end),
                })
            }
            // Conditional (ternary)
            TokenKind::Question => {
                self.advance();
                let consequent = self.parse_assignment_expression();
                let _ = self.expect(&TokenKind::Colon);
                let alternate = self.parse_assignment_expression_same_in();
                let end = self.exprs.get(alternate).span;
                self.exprs.alloc(Expr {
                    kind: ExprKind::Conditional {
                        test: lhs,
                        consequent,
                        alternate,
                    },
                    span: lhs_span.merge(end),
                })
            }
            // Logical operators
            TokenKind::And => self.parse_logical_infix(lhs, LogicalOp::And, next_bp, lhs_span),
            TokenKind::Or => self.parse_logical_infix(lhs, LogicalOp::Or, next_bp, lhs_span),
            TokenKind::NullCoal => {
                self.parse_logical_infix(lhs, LogicalOp::NullCoal, next_bp, lhs_span)
            }
            // Binary operators
            tok => {
                let op = binary_op_from_token(&tok);
                // A6/A9: unary/await expression ** exponentiation is a syntax error
                if op == BinaryOp::Exp
                    && matches!(
                        self.exprs.get(lhs).kind,
                        ExprKind::Unary { .. } | ExprKind::Await(_)
                    )
                {
                    self.error(
                        JsParseErrorKind::UnexpectedToken,
                        "Unary operator or 'await' before '**' requires parentheses".into(),
                    );
                }
                self.advance();
                let rhs = self.parse_expr_bp(next_bp);
                let end = self.exprs.get(rhs).span;
                self.exprs.alloc(Expr {
                    kind: ExprKind::Binary {
                        left: lhs,
                        op,
                        right: rhs,
                    },
                    span: lhs_span.merge(end),
                })
            }
        }
    }

    // ── Helpers ───────────────────────────────────────────────────────

    /// Validate that `id` is a valid assignment/update target and check eval/arguments restriction.
    /// `allow_destructuring`: true for `=` (Object/Array cover grammar), false for compound/update.
    pub(super) fn validate_assign_target(
        &mut self,
        id: NodeId<Expr>,
        allow_destructuring: bool,
        msg: &str,
    ) {
        if !self.is_valid_assign_target(id, allow_destructuring) {
            self.error(JsParseErrorKind::InvalidAssignmentTarget, msg.into());
        }
        self.check_eval_arguments_target(id);
    }

    /// V9: Check if an identifier expression is `eval` or `arguments` (strict mode restriction).
    /// elidex is always strict, so these are never valid assignment/update targets.
    fn check_eval_arguments_target(&mut self, id: NodeId<Expr>) {
        // Unwrap parens to reach the inner identifier
        let mut current = id;
        loop {
            match &self.exprs.get(current).kind {
                ExprKind::Identifier(name)
                    if *name == self.atoms.eval || *name == self.atoms.arguments =>
                {
                    let name_str = self.resolve(*name);
                    self.error(
                        JsParseErrorKind::StrictModeViolation,
                        format!("Cannot assign to '{name_str}' in strict mode"),
                    );
                    return;
                }
                ExprKind::Paren(inner) => current = *inner,
                _ => return,
            }
        }
    }

    /// ECMA-262 §13.5.1.1: `delete` of a private member, also in parentheses.
    fn check_private_delete(&mut self, id: NodeId<Expr>) {
        let mut current = id;
        while let ExprKind::Paren(inner) = self.exprs.get(current).kind {
            current = inner;
        }
        let property = match &self.exprs.get(current).kind {
            ExprKind::Member { property, .. } => Some(property),
            ExprKind::OptionalChain { chain, .. } => match chain.last() {
                Some(OptionalChainPart::Member { property, .. }) => Some(property),
                _ => None,
            },
            _ => None,
        };
        if matches!(property, Some(MemberProp::PrivateIdentifier(_))) {
            self.error_at(
                JsParseErrorKind::StrictModeViolation,
                "Cannot delete a private member".into(),
                self.exprs.get(id).span,
            );
        }
    }

    /// A10: Check if an expression is a valid assignment target.
    /// `allow_destructuring`: true for `=` (Object/Array as cover grammar), false for compound `+=` etc.
    pub(super) fn is_valid_assign_target(
        &self,
        id: NodeId<Expr>,
        allow_destructuring: bool,
    ) -> bool {
        // M2: iterative Paren unwrap to avoid stack overflow on deep nesting
        let mut current = id;
        let mut seen_paren = false;
        loop {
            match &self.exprs.get(current).kind {
                ExprKind::Identifier(_) | ExprKind::Member { .. } => return true,
                ExprKind::Paren(inner) => {
                    seen_paren = true;
                    current = *inner;
                }
                // S1: Object/Array destructuring is only valid as a direct assignment target,
                // not through parentheses — `({x} = obj)` is valid but `(({x})) = obj` is not.
                ExprKind::Object(_) | ExprKind::Array(_) if allow_destructuring && !seen_paren => {
                    return true;
                }
                _ => return false,
            }
        }
    }

    /// Parse a unary prefix expression (`!x`, `~x`, `+x`, `-x`, `typeof x`, `void x`).
    fn parse_unary_prefix(&mut self, op: UnaryOp, start: Span) -> NodeId<Expr> {
        self.advance();
        let arg = self.parse_expr_bp(Bp::UNARY);
        let end = self.exprs.get(arg).span;
        self.exprs.alloc(Expr {
            kind: ExprKind::Unary { op, argument: arg },
            span: start.merge(end),
        })
    }

    /// Parse a logical infix expression (`&&`, `||`, `??`) with B8 mixing check.
    fn parse_logical_infix(
        &mut self,
        lhs: NodeId<Expr>,
        op: LogicalOp,
        next_bp: Bp,
        lhs_span: Span,
    ) -> NodeId<Expr> {
        // B8: check LHS for forbidden mixing
        let lhs_forbidden = match op {
            LogicalOp::And | LogicalOp::Or => matches!(
                self.exprs.get(lhs).kind,
                ExprKind::Logical {
                    op: LogicalOp::NullCoal,
                    ..
                }
            ),
            LogicalOp::NullCoal => matches!(
                self.exprs.get(lhs).kind,
                ExprKind::Logical {
                    op: LogicalOp::And | LogicalOp::Or,
                    ..
                }
            ),
        };
        if lhs_forbidden {
            self.error(
                JsParseErrorKind::UnexpectedToken,
                format!(
                    "Cannot mix '??' with '{}' without parentheses",
                    match op {
                        LogicalOp::And => "&&",
                        LogicalOp::Or => "||",
                        LogicalOp::NullCoal => "&&'/'||",
                    }
                ),
            );
        }
        self.advance();
        let rhs = self.parse_expr_bp(next_bp);
        // B8: NullCoal also checks RHS (higher-precedence && / || binds first)
        if op == LogicalOp::NullCoal
            && matches!(
                self.exprs.get(rhs).kind,
                ExprKind::Logical {
                    op: LogicalOp::And | LogicalOp::Or,
                    ..
                }
            )
        {
            self.error(
                JsParseErrorKind::UnexpectedToken,
                "Cannot mix '??' with '&&'/'||' without parentheses".into(),
            );
        }
        let end = self.exprs.get(rhs).span;
        self.exprs.alloc(Expr {
            kind: ExprKind::Logical {
                left: lhs,
                op,
                right: rhs,
            },
            span: lhs_span.merge(end),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Assoc {
    Left,
    Right,
}

fn assign_op_from_token(tok: &TokenKind) -> AssignOp {
    match tok {
        TokenKind::PlusEq => AssignOp::AddAssign,
        TokenKind::MinusEq => AssignOp::SubAssign,
        TokenKind::StarEq => AssignOp::MulAssign,
        TokenKind::SlashEq => AssignOp::DivAssign,
        TokenKind::PercentEq => AssignOp::ModAssign,
        TokenKind::ExpEq => AssignOp::ExpAssign,
        TokenKind::AmpEq => AssignOp::BitAndAssign,
        TokenKind::PipeEq => AssignOp::BitOrAssign,
        TokenKind::CaretEq => AssignOp::BitXorAssign,
        TokenKind::ShlEq => AssignOp::ShlAssign,
        TokenKind::ShrEq => AssignOp::ShrAssign,
        TokenKind::UShrEq => AssignOp::UShrAssign,
        TokenKind::AndEq => AssignOp::AndAssign,
        TokenKind::OrEq => AssignOp::OrAssign,
        TokenKind::NullCoalEq => AssignOp::NullCoalAssign,
        _ => AssignOp::Assign,
    }
}

fn binary_op_from_token(tok: &TokenKind) -> BinaryOp {
    match tok {
        TokenKind::Minus => BinaryOp::Sub,
        TokenKind::Star => BinaryOp::Mul,
        TokenKind::Slash => BinaryOp::Div,
        TokenKind::Percent => BinaryOp::Mod,
        TokenKind::Exp => BinaryOp::Exp,
        TokenKind::Shl => BinaryOp::Shl,
        TokenKind::Shr => BinaryOp::Shr,
        TokenKind::UShr => BinaryOp::UShr,
        TokenKind::Amp => BinaryOp::BitAnd,
        TokenKind::Pipe => BinaryOp::BitOr,
        TokenKind::Caret => BinaryOp::BitXor,
        TokenKind::EqEq => BinaryOp::Eq,
        TokenKind::NotEq => BinaryOp::NotEq,
        TokenKind::StrictEq => BinaryOp::StrictEq,
        TokenKind::StrictNe => BinaryOp::StrictNotEq,
        TokenKind::Lt => BinaryOp::Lt,
        TokenKind::LtEq => BinaryOp::LtEq,
        TokenKind::Gt => BinaryOp::Gt,
        TokenKind::GtEq => BinaryOp::GtEq,
        TokenKind::Keyword(Keyword::In) => BinaryOp::In,
        TokenKind::Keyword(Keyword::Instanceof) => BinaryOp::Instanceof,
        // S5: Plus + defensive fallback (caller ensures only binary op tokens reach here)
        _ => BinaryOp::Add,
    }
}

#[cfg(test)]
#[path = "expr_tests_core.rs"]
mod expr_tests_core;

#[cfg(test)]
#[path = "expr_tests_operators.rs"]
mod expr_tests_operators;

#[cfg(test)]
#[path = "expr_tests_special.rs"]
mod expr_tests_special;

#[cfg(test)]
#[path = "expr_tests_validation.rs"]
mod expr_tests_validation;
