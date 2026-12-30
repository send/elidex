//! HTML-like comments (ECMA-262 §B.1.1), a part of AnnexB. A build without
//! `compat-webapi` has none.

use super::Lexer;
use crate::ast::ProgramKind;
use crate::vm::CompileOptions;

/// Whether `<!--` and `-->` start comments in a source.
#[derive(Clone, Copy)]
pub(crate) struct HtmlLikeComments {
    #[cfg(all(feature = "engine", feature = "compat-webapi"))]
    read: bool,
}

#[cfg(feature = "engine")]
impl HtmlLikeComments {
    const NONE: Self = Self {
        #[cfg(feature = "compat-webapi")]
        read: false,
    };
}

#[cfg(all(feature = "engine", feature = "compat-webapi"))]
impl HtmlLikeComments {
    /// §B.1.1 does not allow them "when parsing source text using the goal
    /// symbol Module".
    pub(crate) fn of(goal: ProgramKind, options: CompileOptions) -> Self {
        Self {
            read: goal == ProgramKind::Script && options.installs_annex_b(),
        }
    }
}

#[cfg(not(all(feature = "engine", feature = "compat-webapi")))]
impl HtmlLikeComments {
    pub(crate) fn of(_goal: ProgramKind, _options: CompileOptions) -> Self {
        Self {}
    }
}

/// Whether `body`, the text of a FunctionBody, begins with `-->`, after white
/// space and comments without a line terminator. That is an error in every
/// realm: HTMLCloseComment on its own is an input element only at the start of a
/// Script or Module (InputElementHashbangOrRegExp, §12 and §B.1.1).
///
/// The parser cannot tell when it reads the body inside a function's text that
/// has a line terminator before the body.
#[cfg(feature = "engine")]
pub(crate) fn body_begins_with_close_comment(body: &str) -> bool {
    let mut lexer = Lexer::new(body, HtmlLikeComments::NONE);
    let saw_newline = lexer.skip_whitespace_and_comments();
    !saw_newline && lexer.source[lexer.pos..].starts_with(b"-->")
}

impl Lexer<'_> {
    /// Skip an HTML-like comment that starts here, up to the end of its line.
    /// Returns whether there was one.
    ///
    /// `<!--` starts one anywhere (SingleLineHTMLOpenComment). `-->` does only
    /// with nothing but white space and comments before it on its line
    /// (HTMLCloseComment, which follows a line terminator, a comment that holds
    /// one, or the start of the source). `line_is_blank` says that.
    #[cfg(all(feature = "engine", feature = "compat-webapi"))]
    pub(super) fn skip_html_like_comment(&mut self, line_is_blank: bool) -> bool {
        let rest = &self.source[self.pos..];
        let found = self.html_like_comments.read
            && (rest.starts_with(b"<!--") || (line_is_blank && rest.starts_with(b"-->")));
        if found {
            self.skip_to_line_end();
        }
        found
    }

    #[cfg(not(all(feature = "engine", feature = "compat-webapi")))]
    pub(super) fn skip_html_like_comment(&mut self, _line_is_blank: bool) -> bool {
        let HtmlLikeComments {} = self.html_like_comments;
        false
    }
}
