//! Which code the scope analysis calls strict (ECMA-262 §11.2.2), and the
//! early errors that hang on the Use Strict Directive (§11.2.1).

use super::*;
use crate::{analyze_scopes, parse_module, parse_script, ParseOutput};

/// The analysis of a source that parses.
fn analysis(out: &ParseOutput, source: &str) -> ScopeAnalysis {
    assert!(out.errors.is_empty(), "{source:?}: {:?}", out.errors);
    analyze_scopes(&out.program)
}

/// The strictness of each function root in the order of the walk, the script
/// or module first.
fn of_roots(sa: &ScopeAnalysis) -> Vec<bool> {
    sa.function_roots
        .iter()
        .map(|&scope| sa.scopes[scope].is_strict)
        .collect()
}

/// [`of_roots`] of a script without a scope error, as `T` and `F`.
#[track_caller]
fn assert_roots(source: &str, expected: &str) {
    let sa = analysis(&parse_script(source), source);
    assert!(sa.errors.is_empty(), "{source:?}: {:?}", sa.errors);
    let found: Vec<&str> = of_roots(&sa)
        .into_iter()
        .map(|strict| if strict { "T" } else { "F" })
        .collect();
    assert_eq!(found.join(" "), expected, "{source:?}");
}

/// A script that parses and that the scope analysis refuses with one error.
#[track_caller]
fn assert_one_error(source: &str, kind: JsParseErrorKind) {
    let sa = analysis(&parse_script(source), source);
    assert_eq!(sa.errors.len(), 1, "{source:?}: {:?}", sa.errors);
    assert_eq!(sa.errors[0].kind, kind, "{source:?}");
}

#[test]
fn a_script_without_a_directive_is_not_strict() {
    assert_roots("x = 1", "F");
}

#[test]
fn an_escape_or_a_line_continuation_makes_no_directive() {
    assert_roots(r"'use\x20strict'", "F");
    assert_roots("'use str\\\nict'", "F");
}

#[test]
fn a_string_inside_a_longer_statement_is_no_directive() {
    for source in [
        "('use strict')",
        "'use strict' + 1",
        "'use strict'\n.length",
        "'use strict', 1",
    ] {
        assert_roots(source, "F");
    }
}

#[test]
fn a_directive_after_another_statement_does_not_count() {
    for source in ["x; 'use strict'", "{ 'use strict' }", "; 'use strict'"] {
        assert_roots(source, "F");
    }
}

#[test]
fn a_directive_after_other_directives_counts() {
    assert_roots("function f() { 'a'; \"b\"; 'use strict' }", "F T");
}

#[test]
fn an_arrow_is_strict_by_the_directive_of_its_block() {
    assert_roots("() => { 'use strict' }", "F T");
    assert_roots("async () => { \"use strict\" }", "F T");
}

#[test]
fn an_arrow_with_an_expression_body_has_no_directive() {
    assert_roots("() => 'use strict'", "F F");
}

#[test]
fn a_directive_covers_the_code_inside_the_function_only() {
    assert_roots(
        "function f() { 'use strict'; function g() {} } function h() {}",
        "F T T F",
    );
}

#[test]
fn each_kind_of_function_is_strict_by_its_own_directive() {
    for (before, after) in [
        ("(function () {", "})"),
        ("function* g() {", "}"),
        ("async function f() {", "}"),
        ("async function* f() {", "}"),
        ("({ m() {", "} })"),
        ("({ *m() {", "} })"),
        ("({ async m() {", "} })"),
        ("({ async *m() {", "} })"),
        ("({ get a() {", "} })"),
        ("({ set a(v) {", "} })"),
    ] {
        assert_roots(&format!("{before} 'use strict' {after}"), "F T");
        assert_roots(&format!("{before} {after}"), "F F");
    }
}

#[test]
fn the_code_of_a_class_is_strict_in_a_function_that_is_not() {
    assert_roots(
        "function f() { class C extends (() => 1) { [(() => 2)()]() {} } }",
        "F F T T T",
    );
    assert_roots(
        "class C { static { (() => 1)() } a = () => 2 }",
        "F T T T T",
    );
}

#[test]
fn a_scope_that_is_no_function_root_has_the_strictness_of_its_code() {
    let strictness = |source: &str, kind: ScopeKind| -> Vec<bool> {
        let sa = analysis(&parse_script(source), source);
        sa.scopes
            .iter()
            .filter(|scope| scope.kind == kind)
            .map(|scope| scope.is_strict)
            .collect()
    };
    // The class scope, which is a block scope.
    assert_eq!(
        strictness("class C extends (x = B) {}", ScopeKind::Block),
        [true]
    );
    // The block of the function's body.
    assert_eq!(
        strictness("function f() { 'use strict'; { let a } }", ScopeKind::Block),
        [true]
    );
    // The scope of the name, around the function.
    let source = "(function g() { 'use strict' })";
    assert_eq!(strictness(source, ScopeKind::Block), [false]);
    assert_eq!(strictness(source, ScopeKind::Function), [true]);
}

#[test]
fn a_directive_with_non_simple_parameters_of_an_arrow_is_refused() {
    for source in [
        "(a = 1) => { \"use strict\" }",
        "(...a) => { \"use strict\" }",
        "({a}) => { \"use strict\" }",
        "async (a = 1) => { \"use strict\" }",
    ] {
        assert_one_error(source, JsParseErrorKind::StrictModeViolation);
    }
}

#[test]
fn an_escaped_string_is_no_directive_for_non_simple_parameters() {
    assert_roots(r"function f(a = 1) { 'use\x20strict' }", "F F");
    assert_roots("function f(a = 1) { 'use str\\\nict' }", "F F");
    assert_roots(r"({ m(a = 1) { 'use\x20strict' } })", "F F");
}

#[test]
fn a_directive_is_read_from_its_own_text() {
    for source in [
        "'use strict'",
        "\"use strict\"",
        "'use strict'\nx",
        "'use strict' /* c */ ;",
        // The comparison is by a span in bytes.
        "\u{feff}'use strict'",
        "#!x\n'use strict'",
        "/* é */ 'use strict'",
        "'use strict'\r\nx",
        "'use strict'\u{2028}x",
    ] {
        assert_roots(source, "T");
    }
}

#[test]
fn a_module_is_strict_with_and_without_a_directive() {
    for source in ["x = 1", "'use strict'"] {
        let sa = analysis(&parse_module(source), source);
        assert_eq!(of_roots(&sa), [true], "{source:?}");
    }
}

#[test]
fn eval_and_arguments_are_no_binding_names_in_any_code() {
    for source in [
        "var eval",
        "function eval() { \"use strict\" }",
        "(function eval() { \"use strict\" })",
        "(function (a, a) {})",
        "function f(a, a) {}",
    ] {
        assert!(!parse_script(source).errors.is_empty(), "{source:?}");
    }
    // The parser lets these through.
    for source in [
        "([eval]) => 1",
        "(a, ...arguments) => 1",
        "let {eval} = o",
        "function f({arguments}) {}",
        "try {} catch ({eval}) {}",
    ] {
        assert_one_error(source, JsParseErrorKind::StrictModeViolation);
    }
}

#[test]
fn a_repeated_parameter_is_refused_in_any_code() {
    // The parser reports it too, so this analyzes a program with an error.
    let out = parse_script("function f(a, a) {}");
    let sa = analyze_scopes(&out.program);
    assert_eq!(sa.errors.len(), 1, "{:?}", sa.errors);
    assert_eq!(sa.errors[0].kind, JsParseErrorKind::DuplicateBinding);
}
