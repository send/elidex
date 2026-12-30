//! What a destructuring pattern consists of, one level at a time, for the two
//! trees that the parser leaves: a declaration's patterns and an assignment's
//! literals.

use crate::arena::NodeId;
#[allow(clippy::wildcard_imports)]
use crate::ast::*;
use crate::atom::Atom;
use crate::span::Span;

use super::expr_assign::Store;
use super::expr_member::peel_paren;
use super::{check_step, CompileError, CompileErrorKind, CompileStep};

/// A pattern, or an element of one, as the parser left it. A declaration has a
/// tree of [`Pattern`]s. An assignment keeps the literal it was written as, so
/// a target still shows its parentheses here.
#[derive(Clone, Copy)]
pub(super) enum PatternNode {
    Binding(NodeId<Pattern>, VarKind),
    Assign(NodeId<Expr>),
}

/// One level of a [`PatternNode`], with no parentheses around a target.
pub(super) enum Opened<'a> {
    Name {
        atom: Atom,
        span: Span,
        store: Store,
    },
    Member(NodeId<Expr>),
    Array {
        /// `None` is a hole.
        elements: Vec<Option<Element>>,
        rest: Option<PatternNode>,
    },
    Object {
        properties: Vec<(&'a PropertyKey, PatternNode)>,
        rest: Option<PatternNode>,
    },
}

/// An element of an array pattern. Its default is here or in the node
/// ([`PatternNode::split_default`]), never in both.
#[derive(Clone, Copy)]
pub(super) struct Element {
    pub(super) node: PatternNode,
    pub(super) default: Option<NodeId<Expr>>,
}

pub(super) fn syntax_error(message: &str) -> CompileError {
    CompileError {
        kind: CompileErrorKind::Syntax,
        message: message.into(),
    }
}

fn invalid_target() -> CompileError {
    syntax_error("Invalid destructuring assignment target")
}

fn rest_not_last() -> CompileError {
    syntax_error("Rest element must be last element")
}

impl PatternNode {
    /// The element without the default it carries, and that default.
    pub(super) fn split_default(self, prog: &Program) -> (Self, Option<NodeId<Expr>>) {
        match self {
            Self::Binding(pattern, kind) => match prog.patterns.get(pattern).kind {
                PatternKind::Assign { left, right } => (Self::Binding(left, kind), Some(right)),
                _ => (self, None),
            },
            Self::Assign(expr) => match prog.exprs.get(expr).kind {
                ExprKind::Assignment {
                    left,
                    op: AssignOp::Assign,
                    right,
                } => (Self::Assign(left), Some(right)),
                _ => (self, None),
            },
        }
    }

    /// Open one level. The parser looks only at the outermost literal of an
    /// assignment, so what is not a pattern inside it is refused here.
    pub(super) fn open(self, prog: &Program) -> Result<Opened<'_>, CompileError> {
        match self {
            Self::Binding(pattern, kind) => open_binding(prog, pattern, kind),
            Self::Assign(expr) => open_assignment(prog, expr),
        }
    }
}

fn open_binding(
    prog: &Program,
    pattern: NodeId<Pattern>,
    kind: VarKind,
) -> Result<Opened<'_>, CompileError> {
    let pattern = prog.patterns.get(pattern);
    let node = |id| PatternNode::Binding(id, kind);
    Ok(match &pattern.kind {
        PatternKind::Identifier(atom) => Opened::Name {
            atom: *atom,
            span: pattern.span,
            store: Store::Initialize(kind),
        },
        PatternKind::Array { elements, rest } => Opened::Array {
            elements: elements
                .iter()
                .map(|element| {
                    element.as_ref().map(|element| Element {
                        node: node(element.pattern),
                        default: element.default,
                    })
                })
                .collect(),
            rest: rest.map(node),
        },
        PatternKind::Object { properties, rest } => Opened::Object {
            properties: properties
                .iter()
                .map(|property| (&property.key, node(property.value)))
                .collect(),
            rest: rest.map(node),
        },
        // A second default, or the parser's error placeholder.
        PatternKind::Assign { .. } | PatternKind::Error => {
            return Err(syntax_error("malformed binding pattern"));
        }
    })
}

/// Reads an expression as an assignment target or pattern. Its early errors
/// are those of ECMA-262 §13.15.5.1 and §8.6.4.
fn open_assignment(prog: &Program, expr: NodeId<Expr>) -> Result<Opened<'_>, CompileError> {
    let bare = peel_paren(prog, expr);
    let target = prog.exprs.get(bare);
    match &target.kind {
        ExprKind::Identifier(atom) => {
            if ["eval", "arguments"].contains(&prog.interner.get_utf8(*atom).as_str()) {
                return Err(invalid_target());
            }
            Ok(Opened::Name {
                atom: *atom,
                span: target.span,
                store: Store::Assign,
            })
        }
        ExprKind::Member { .. } => Ok(Opened::Member(bare)),
        // A pattern has no parentheses.
        ExprKind::Array(elements) if bare == expr => open_array_literal(prog, elements),
        ExprKind::Object(properties) if bare == expr => open_object_literal(prog, properties),
        _ => Err(invalid_target()),
    }
}

fn open_array_literal<'a>(
    prog: &Program,
    literal: &'a [Option<ArrayElement>],
) -> Result<Opened<'a>, CompileError> {
    let mut elements = Vec::with_capacity(literal.len());
    let mut rest = None;
    for element in literal {
        if rest.is_some() {
            return Err(rest_not_last());
        }
        match element {
            None => elements.push(None),
            Some(ArrayElement::Expression(expr)) => elements.push(Some(Element {
                node: PatternNode::Assign(*expr),
                default: None,
            })),
            Some(ArrayElement::Spread(expr)) => rest = Some(rest_target(prog, *expr)?),
        }
    }
    Ok(Opened::Array { elements, rest })
}

fn open_object_literal<'a>(
    prog: &Program,
    literal: &'a [Property],
) -> Result<Opened<'a>, CompileError> {
    // A rest target is opened here too, to refuse a pattern.
    check_step(CompileStep::ObjectLiteral)?;
    let mut properties = Vec::with_capacity(literal.len());
    let mut rest = None;
    for property in literal {
        if rest.is_some() {
            return Err(rest_not_last());
        }
        if property.flags.is_spread() {
            let PropertyKey::Computed(expr) = property.key else {
                return Err(invalid_target());
            };
            let target = rest_target(prog, expr)?;
            if !matches!(target.open(prog)?, Opened::Name { .. } | Opened::Member(_)) {
                return Err(invalid_target());
            }
            rest = Some(target);
            continue;
        }
        // The value of a method, getter or setter is a function, which is
        // refused as a target when it is opened.
        let (key, Some(value)) = (&property.key, property.value) else {
            return Err(invalid_target());
        };
        if matches!(key, PropertyKey::PrivateIdentifier(_)) {
            return Err(invalid_target());
        }
        properties.push((key, PatternNode::Assign(value)));
    }
    Ok(Opened::Object { properties, rest })
}

/// The target of a rest element, which takes no default.
fn rest_target(prog: &Program, expr: NodeId<Expr>) -> Result<PatternNode, CompileError> {
    let node = PatternNode::Assign(expr);
    match node.split_default(prog) {
        (_, None) => Ok(node),
        (_, Some(_)) => Err(invalid_target()),
    }
}
