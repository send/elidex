//! HTML-like comments (ECMA-262 §B.1.1): what they are in a realm that has
//! AnnexB installed, and that the realms and builds without it, and the goal
//! symbol Module, do not have them.

use super::tests_script_evaluation::{assert_refused, run};
use super::Vm;

/// Without them a source is read as the other clauses say: `<`, `!` and `--` are
/// punctuators.
#[test]
fn a_script_with_one_depends_on_the_build() {
    let mut vm = Vm::new();
    for source in ["<!-- a comment", "--> a comment", "1\n--> a comment"] {
        if cfg!(all(feature = "engine", feature = "compat-webapi")) {
            run(&mut vm, &[source]);
        } else {
            assert_refused(&mut vm, source, "CompileError");
        }
    }
}

#[cfg(all(feature = "engine", feature = "compat-webapi"))]
mod annex_b {
    use std::time::Duration;

    use elidex_plugin::EngineMode;

    use super::super::super::test_helpers::with_page;
    use super::super::super::CompileOptions;
    use super::super::tests_global_reference::in_worker;
    use super::super::tests_script_evaluation::{assert_refused, assert_true, run};
    use super::super::tests_worker_parent::{pump_until, with_main_vm_in};
    use super::super::Vm;
    use crate::lexer::{HtmlLikeComments, Lexer};
    use crate::parser::Parser;
    use crate::token::TokenKind;
    use crate::ProgramKind;

    /// Scripts, their values, and the values that they have where there are no
    /// HTML-like comments. `None` there is a syntax error.
    const VALUES: &[(&str, &str, Option<&str>)] = &[
        // SingleLineHTMLOpenComment, anywhere, up to the end of the line.
        ("<!-- let let\n1", "1", None),
        ("<!--", "undefined", None),
        ("  <!-- let let\n1", "1", None),
        ("2 <!-- let let", "2", None),
        ("2<!--let let", "2", None),
        ("2 <!-- + 1\n+ 3", "5", None),
        ("[1, <!-- let let\n2].length", "2", None),
        // The two together, with and without `//` before the second.
        ("<!--\n3\n//-->", "3", None),
        ("<!--\n3\n-->", "3", None),
        ("<!--\n3\n// -->\n+ 4", "7", None),
        ("<!-- <!-- -->\n4", "4", None),
        // SingleLineHTMLCloseComment: after a line terminator, with white space
        // and comments between.
        ("1\n--> let let", "1", None),
        ("1\n \t\u{a0}--> let let", "1", None),
        ("1\n/* a */ /* b */ --> let let", "1", None),
        ("1\n--> let let\n--> let let\n+ 1", "2", None),
        // MultiLineComment with a line terminator in it.
        ("1 /*\n*/ --> let let", "1", None),
        ("1 /*\n*/ /* a */ --> let let\n+ 1", "2", None),
        // The start of the source.
        ("--> let let\n1", "1", None),
        ("  /* a */ --> let let\n1", "1", None),
        ("/*\n*/--> let let\n1", "1", None),
        ("#!a\n--> let let\n1", "1", None),
        // The line terminators.
        ("1\r--> let let\r+ 1", "2", None),
        ("1\r\n--> let let\r\n+ 1", "2", None),
        ("1\u{2028}--> let let\u{2028}+ 1", "2", None),
        ("1\u{2029}<!-- let let\u{2029}+ 1", "2", None),
        // The line terminator before the comment ends a statement and is seen by
        // the restricted productions.
        ("var a = 5\n--> let let\nvar b = 6; a + b", "11", None),
        (
            "(function () { return\n--> let let\n1 })()",
            "undefined",
            None,
        ),
        (
            "(function () { return /*\n*/ --> let let\n1 })()",
            "undefined",
            None,
        ),
        // Inside a function, so that its text has them too.
        ("(function () { <!-- let let\nreturn 8 })()", "8", None),
        // Not a comment: something other than white space and comments is before
        // `-->` on its line.
        ("var x = 3; x --> 0", "true", Some("true")),
        ("var x = 3; x --> 0; x", "2", Some("2")),
        ("var x = 3;\nx --> 0; x", "2", Some("2")),
        ("var x = 3;\nx /* a */ --> 0; x", "2", Some("2")),
        // Not a comment: other punctuators.
        ("var x = 3; 1 < !--x", "false", Some("false")),
        ("var x = 3; 1 <! --x", "false", Some("false")),
        ("var x = 3; x\n--\nx\nx", "2", Some("2")),
        // Not a comment: inside another token.
        ("'<!-- a'.length", "6", Some("6")),
        ("'\\\n--> a'.length", "5", Some("5")),
        ("`<!-- a\n--> b`.length", "12", Some("12")),
        ("`${1 <!-- let let\n}\n-->`", "1\n-->", None),
        ("/<!-- a/.source", "<!-- a", Some("<!-- a")),
        ("/* <!-- */ 1", "1", Some("1")),
        // A comment with them, and `1 < !(--x)` without.
        ("var x = 0; 1<!--x", "1", Some("false")),
    ];

    /// The realms that do not install AnnexB.
    const WITHOUT: [EngineMode; 2] = [EngineMode::BrowserCore, EngineMode::App];

    /// Whether `source` parses with the goal symbol Module where AnnexB is
    /// installed.
    fn is_a_module(source: &str) -> bool {
        let options = CompileOptions::installed();
        let output = Parser::new(source, ProgramKind::Module, options).parse();
        output.errors.is_empty()
    }

    fn assert_value(vm: &mut Vm, source: &str, value: &str) {
        let result = vm
            .eval(source)
            .unwrap_or_else(|e| panic!("{}: {source:?}", vm.inner.exception_text(&e)));
        vm.set_global("result", result);
        let text = super::super::tests_worker::eval_str_on(vm, "String(result)");
        assert_eq!(text, value, "{source:?}");
    }

    #[test]
    fn they_are_comments_of_a_script() {
        for (source, value, _) in VALUES {
            assert_value(&mut Vm::new(), source, value);
        }
    }

    #[test]
    fn a_realm_without_annex_b_does_not_have_them() {
        for mode in WITHOUT {
            for (source, _, value) in VALUES {
                let mut vm = Vm::new_with_mode(mode);
                match value {
                    Some(value) => assert_value(&mut vm, source, value),
                    None => {
                        assert_refused(&mut vm, source, "CompileError");
                    }
                }
            }
        }
    }

    #[test]
    fn a_module_does_not_have_them() {
        for (source, _, value) in VALUES {
            assert_eq!(is_a_module(source), value.is_some(), "{source:?}");
        }
    }

    #[test]
    fn what_is_left_of_them_is_an_error() {
        for source in [
            // The comment ends with its line.
            "<!-- a\nlet let",
            // It takes the rest of its line with it.
            "(1 <!-- )",
            // `-->` with a token before it on the line.
            "1 --> let let",
            "/*\n*/ 1 --> let let",
            // Neither is a comment without its last character.
            "<!- a",
            "\n-- > a",
        ] {
            assert_refused(&mut Vm::new(), source, "CompileError");
            for mode in WITHOUT {
                assert_refused(&mut Vm::new_with_mode(mode), source, "CompileError");
            }
            assert!(!is_a_module(source), "{source:?}");
        }
    }

    /// The line terminator before `-->` is before the next token too.
    #[test]
    fn the_token_after_a_close_comment_is_on_another_line() {
        for (source, newline) in [
            ("1\n-->x", true),
            ("1 /*\n*/ --> x", true),
            ("1 <!-- x", false),
        ] {
            let options = CompileOptions::installed();
            let mut lexer = Lexer::new(source, HtmlLikeComments::of(ProgramKind::Script, options));
            lexer.next_token();
            let (token, had_newline) = lexer.next_token();
            assert_eq!(token.kind, TokenKind::Eof, "{source:?}");
            assert_eq!(had_newline, newline, "{source:?}");
        }
    }

    // ── Entries ───────────────────────────────────────────────

    /// The gate of an event handler's function takes LegacySemantics off and
    /// leaves AnnexB as the realm has it.
    #[test]
    fn an_event_handler_attribute_has_them() {
        with_page(|vm| {
            run(
                vm,
                &["const el = document.createElement('div');
                   el.setAttribute('onclick', '<!-- let let\\nglobalThis.ran = 1\\n//-->');
                   el.dispatchEvent(new Event('click'));"],
            );
            assert_true(
                vm,
                "globalThis.ran === 1 && typeof el.onclick === 'function'",
            );
        });
    }

    /// At the start of a function's body `-->` is not a comment: no line
    /// terminator of the body is before it.
    #[test]
    fn a_handler_body_may_not_begin_with_a_close_comment() {
        with_page(|vm| {
            run(vm, &["const el = document.createElement('div');"]);
            for (body, is_function) in [
                ("-->", false),
                (" \\t/* a */ --> a", false),
                ("\\n--> a", true),
                ("/*\\n*/ --> a", true),
                ("<!-- a\\n--> a", true),
                ("// a\\n--> a", true),
                ("<!-- a", true),
                ("'-->'", true),
            ] {
                let body = body.replace('\'', "\\'");
                run(vm, &[&format!("el.setAttribute('onclick', '{body}')")]);
                let expected = if is_function { "function" } else { "object" };
                assert_true(vm, &format!("typeof el.onclick === '{expected}'"));
                assert_true(vm, &format!("(el.onclick === null) === {}", !is_function));
            }
        });
    }

    #[test]
    fn a_script_loaded_by_import_scripts_has_them() {
        in_worker(&[("h.js", "<!--\nglobalThis.imported = 1\n-->")], |vm| {
            run(vm, &["importScripts('h.js')"]);
            assert_true(vm, "imported === 1");
        });
    }

    /// A worker's realm has the mode of the VM that spawns it.
    #[test]
    fn the_first_script_of_a_worker_has_the_options_of_its_realm() {
        const SPAWN: &str = "globalThis.got = null; globalThis.failed = null;
            const w = new Worker(
                'data:text/javascript,' + encodeURIComponent('<!--\\npostMessage(42); close();\\n-->'));
            w.onmessage = function (e) { got = e.data; };
            w.onerror = function (e) { failed = e.message; };";
        for (mode, expected) in [
            (EngineMode::BrowserCompat, "got === 42 && failed === null"),
            (EngineMode::BrowserCore, "got === null && failed !== null"),
        ] {
            with_main_vm_in(mode, |vm| {
                run(vm, &[SPAWN]);
                assert!(
                    pump_until(
                        vm,
                        "got !== null || failed !== null",
                        Duration::from_secs(5)
                    ),
                    "neither a message nor an error from the worker under {mode:?}"
                );
                assert_true(vm, expected);
            });
        }
    }
}
