//! What a boundary such as a function body, its parameters or a class static
//! block decides for the code in it.

use super::{ParseContext, Parser};
use crate::error::JsParseErrorKind;
use crate::span::Span;

/// The grammar parameters `[Yield, Await, Return]` (ECMA-262 §5.1.5).
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct GrammarParams {
    pub(crate) yields: bool,
    pub(crate) awaits: bool,
    pub(crate) returns: bool,
}

/// The part of a program that the early errors on YieldExpression and
/// AwaitExpression look at. A module notes an `await` at its top level.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Region {
    #[default]
    TopLevel,
    /// A body or a field initializer: neither is an early error.
    Body,
    /// Parameters: both are (§15.5.1, §15.6.1, §15.8.1).
    Parameters,
    /// A static block: `await` is (§15.7.1).
    StaticBlock,
}

/// Which forms of `super` are allowed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum SuperUse {
    #[default]
    None,
    /// `super.x`: a method, a field initializer, a static block.
    Property,
    /// `super.x`: the constructor of a class without `extends`.
    BaseConstructor,
    /// `super.x` and `super()`: the constructor of a class with `extends`.
    DerivedConstructor,
}

/// All that a boundary decides. An entry gives a whole value, so nothing of
/// the code around it reaches the inside unless the entry says so.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct CodeContext {
    pub(crate) grammar: GrammarParams,
    pub(crate) region: Region,
    pub(crate) super_use: SuperUse,
    /// Whether `new.target` is allowed (§16.1.1, §16.2.1.1).
    pub(crate) new_target: bool,
}

/// The kind of a function that is not an arrow, and its use of `super`.
#[derive(Debug, Clone, Copy)]
pub(crate) struct FunctionKind {
    pub(crate) is_async: bool,
    pub(crate) is_generator: bool,
    pub(crate) super_use: SuperUse,
}

impl FunctionKind {
    /// Its body, and the name of a function expression.
    pub(crate) fn body(self) -> CodeContext {
        CodeContext {
            grammar: GrammarParams {
                yields: self.is_generator,
                awaits: self.is_async,
                returns: true,
            },
            region: Region::Body,
            super_use: self.super_use,
            new_target: true,
        }
    }

    pub(crate) fn parameters(self) -> CodeContext {
        let mut context = self.body();
        context.grammar.returns = false;
        context.region = Region::Parameters;
        context
    }
}

impl CodeContext {
    /// The top level: `[~Yield, ~Await, ~Return]` in a script (§16.1),
    /// `[~Yield, +Await, ~Return]` in a module (§16.2).
    pub(crate) fn top_level(is_module: bool) -> Self {
        let mut context = Self::default();
        context.grammar.awaits = is_module;
        context
    }

    /// The body of an arrow in this context (§15.3, §15.9). `super` and
    /// `new.target` are those around it.
    pub(crate) fn arrow_body(self, is_async: bool) -> Self {
        Self {
            grammar: GrammarParams {
                yields: false,
                awaits: is_async,
                returns: true,
            },
            region: Region::Body,
            ..self
        }
    }

    /// The name of an async arrow's only parameter: `[?Yield, +Await]` (§15.9).
    pub(crate) fn async_arrow_name(self) -> Self {
        Self {
            grammar: GrammarParams {
                awaits: true,
                ..self.grammar
            },
            region: Region::Parameters,
            ..self
        }
    }

    /// A field initializer of a class in this context: `[?Yield, ?Await]`
    /// (§15.7). An early error around the class does not look into it (§8.5.1).
    pub(crate) fn field_initializer(self) -> Self {
        Self {
            grammar: GrammarParams {
                returns: false,
                ..self.grammar
            },
            region: Region::Body,
            super_use: SuperUse::Property,
            new_target: true,
        }
    }

    /// A class static block: `[~Yield, +Await, ~Return]` (§15.7).
    pub(crate) fn static_block() -> Self {
        Self {
            grammar: GrammarParams {
                yields: false,
                awaits: true,
                returns: false,
            },
            region: Region::StaticBlock,
            super_use: SuperUse::Property,
            new_target: true,
        }
    }
}

/// What an arrow's parameters must not have. They are read as an expression
/// in the context around the arrow, and only the `=>` after them tells what
/// they are, so the first place of each kind is kept until then.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct ArrowHead {
    /// A YieldExpression or AwaitExpression that the parameters contain
    /// (§15.3.1, §15.9.1).
    contained: Option<Span>,
    /// A `yield`, or an `await` that was read as a name: neither can stand in
    /// the `[~Yield, +Await]` of an async arrow's parameters (§15.9).
    not_in_async: Option<Span>,
}

impl ArrowHead {
    pub(crate) fn note_await_expression(&mut self, span: Span) {
        self.contained.get_or_insert(span);
    }

    pub(crate) fn note_await_name(&mut self, span: Span) {
        self.not_in_async.get_or_insert(span);
    }

    pub(crate) fn note_yield(&mut self, span: Span) {
        self.contained.get_or_insert(span);
        self.not_in_async.get_or_insert(span);
    }
}

impl Parser<'_> {
    /// Read with `f` what may be an arrow's parameters. Returns what it holds
    /// that they must not have. That is noted for an arrow around it too.
    pub(super) fn read_arrow_head<R>(&mut self, f: impl FnOnce(&mut Self) -> R) -> (R, ArrowHead) {
        let around = std::mem::take(&mut self.context.arrow_head);
        let result = f(self);
        let head = self.context.arrow_head;
        self.context.arrow_head = ArrowHead {
            contained: around.contained.or(head.contained),
            not_in_async: around.not_in_async.or(head.not_in_async),
        };
        (result, head)
    }

    /// Report what the parameters of an arrow must not have.
    pub(super) fn check_arrow_head(&mut self, head: ArrowHead, is_async: bool) {
        let not_in_async = head.not_in_async.filter(|_| is_async);
        if let Some(span) = head.contained.or(not_in_async) {
            self.error_at(
                JsParseErrorKind::UnexpectedToken,
                "'yield' and 'await' are not allowed in the parameters of this arrow function"
                    .into(),
                span,
            );
        }
    }

    /// Parse the initializer of a field. An arrow whose parameters hold the
    /// class does not contain its `yield` and `await` (§8.5.1), but they have
    /// the grammar parameters around the class.
    pub(super) fn within_field_initializer<R>(&mut self, f: impl FnOnce(&mut Self) -> R) -> R {
        let context = self.context.code.field_initializer();
        let (result, head) = self.within(context, |this| (f(this), this.context.arrow_head));
        if let Some(span) = head.not_in_async {
            self.context.arrow_head.note_await_name(span);
        }
        result
    }

    /// Parse with `f` what is inside a boundary, then restore the context.
    /// The labels, the loops, the `switch`es and the `[~In]` around a
    /// boundary do not reach into it either.
    pub(crate) fn within<R>(&mut self, code: CodeContext, f: impl FnOnce(&mut Self) -> R) -> R {
        let inside = ParseContext {
            code,
            is_module: self.context.is_module,
            ..Default::default()
        };
        let context = std::mem::replace(&mut self.context, inside);
        let labels = std::mem::take(&mut self.labels);
        let result = f(self);
        self.context = context;
        self.labels = labels;
        result
    }
}
