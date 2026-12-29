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
    use crate::parser::Parser;
    use crate::ProgramKind;

    /// Scripts and their values.
    const VALUES: &[(&str, &str)] = &[
        // SingleLineHTMLOpenComment, anywhere, up to the end of the line.
        ("<!-- let let\n1", "1"),
        ("<!--", "undefined"),
        ("  <!-- let let\n1", "1"),
        ("2 <!-- let let", "2"),
        ("2<!--let let", "2"),
        ("2 <!-- + 1\n+ 3", "5"),
        ("[1, <!-- let let\n2].length", "2"),
        // The two together, with and without `//` before the second.
        ("<!--\n3\n//-->", "3"),
        ("<!--\n3\n-->", "3"),
        ("<!--\n3\n// -->\n+ 4", "7"),
        ("<!-- <!-- -->\n4", "4"),
        // SingleLineHTMLCloseComment: after a line terminator, with white space
        // and comments between.
        ("1\n--> let let", "1"),
        ("1\n \t\u{a0}--> let let", "1"),
        ("1\n/* a */ /* b */ --> let let", "1"),
        ("1\n--> let let\n--> let let\n+ 1", "2"),
        // MultiLineComment with a line terminator in it.
        ("1 /*\n*/ --> let let", "1"),
        ("1 /*\n*/ /* a */ --> let let\n+ 1", "2"),
        // The start of the source.
        ("--> let let\n1", "1"),
        ("  /* a */ --> let let\n1", "1"),
        ("/*\n*/--> let let\n1", "1"),
        ("#!a\n--> let let\n1", "1"),
        // The line terminators.
        ("1\r--> let let\r+ 1", "2"),
        ("1\r\n--> let let\r\n+ 1", "2"),
        ("1\u{2028}--> let let\u{2028}+ 1", "2"),
        ("1\u{2029}<!-- let let\u{2029}+ 1", "2"),
        // The line terminator before the comment ends a statement and is seen by
        // the restricted productions.
        ("var a = 5\n--> let let\nvar b = 6; a + b", "11"),
        ("(function () { return\n--> let let\n1 })()", "undefined"),
        (
            "(function () { return /*\n*/ --> let let\n1 })()",
            "undefined",
        ),
        // Inside a function, so that its text has them too.
        ("(function () { <!-- let let\nreturn 8 })()", "8"),
        // Not a comment: something other than white space and comments is before
        // `-->` on its line.
        ("var x = 3; x --> 0", "true"),
        ("var x = 3; x --> 0; x", "2"),
        ("var x = 3;\nx --> 0; x", "2"),
        ("var x = 3;\nx /* a */ --> 0; x", "2"),
        // Not a comment: other punctuators.
        ("var x = 3; 1 < !--x", "false"),
        ("var x = 3; 1 <! --x", "false"),
        ("var x = 3; x\n--\nx\nx", "2"),
        // Not a comment: inside another token.
        ("'<!-- a'.length", "6"),
        ("'\\\n--> a'.length", "5"),
        ("`<!-- a\n--> b`.length", "12"),
        ("`${1 <!-- let let\n}\n-->`", "1\n-->"),
        ("/<!-- a/.source", "<!-- a"),
        ("/* <!-- */ 1", "1"),
    ];

    #[test]
    fn they_are_comments_of_a_script() {
        for (source, value) in VALUES {
            let mut vm = Vm::new();
            let result = vm
                .eval(source)
                .unwrap_or_else(|e| panic!("{}: {source:?}", vm.inner.exception_text(&e)));
            vm.set_global("result", result);
            let text = super::super::tests_worker::eval_str_on(&mut vm, "String(result)");
            assert_eq!(text, *value, "{source:?}");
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
        }
    }

    // ── Where they are not ────────────────────────────────────

    #[test]
    fn a_module_does_not_have_them() {
        let errors = |source, kind| {
            Parser::new(source, kind, CompileOptions::installed())
                .parse()
                .errors
        };
        for source in ["<!-- a", "--> a", "1\n--> a", "/*\n*/ --> a"] {
            assert!(errors(source, ProgramKind::Script).is_empty(), "{source:?}");
            assert!(
                !errors(source, ProgramKind::Module).is_empty(),
                "{source:?}"
            );
        }
    }

    /// The realms that do not install AnnexB read the punctuators.
    #[test]
    fn a_realm_without_annex_b_does_not_have_them() {
        for mode in [EngineMode::BrowserCore, EngineMode::App] {
            for source in ["<!-- a", "--> a", "1\n--> a"] {
                assert_refused(&mut Vm::new_with_mode(mode), source, "CompileError");
            }
            let mut vm = Vm::new_with_mode(mode);
            run(&mut vm, &["globalThis.x = 0; globalThis.r = 1<!--x\n"]);
            assert_true(&mut vm, "r === false && x === -1");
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
