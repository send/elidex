use crate::ast::{ExprKind, StmtKind};
use crate::{parse_module, parse_script};

// ── A5: for-in/of multiple declarators ──

#[test]
fn for_in_multiple_declarators_error() {
    let out = parse_script("for (let x, y in obj) {}");
    assert!(
        out.errors.iter().any(|e| e.message.contains("exactly one")),
        "Expected for-in declarator error: {:?}",
        out.errors
    );
}

#[test]
fn for_of_multiple_declarators_error() {
    let out = parse_script("for (const a, b of arr) {}");
    assert!(
        out.errors.iter().any(|e| e.message.contains("exactly one")),
        "Expected for-of declarator error: {:?}",
        out.errors
    );
}

// ── A6: switch multiple default ──

#[test]
fn switch_multiple_default_error() {
    let out = parse_script("switch (x) { default: break; default: break; }");
    assert!(
        out.errors
            .iter()
            .any(|e| e.message.contains("Multiple 'default'")),
        "Expected multiple default error: {:?}",
        out.errors
    );
}

#[test]
fn switch_single_default_ok() {
    let out = parse_script("switch (x) { case 1: break; default: break; }");
    assert!(out.errors.is_empty(), "{:?}", out.errors);
}

// ── B19: delete identifier in strict mode ──

#[test]
fn delete_identifier_strict_error() {
    let out = parse_script("\"use strict\"; delete x;");
    assert!(
        out.errors
            .iter()
            .any(|e| e.message.contains("delete") && e.message.contains("identifier")),
        "Expected delete identifier error: {:?}",
        out.errors
    );
}

#[test]
fn delete_member_ok() {
    let out = parse_script("delete obj.prop;");
    assert!(out.errors.is_empty(), "{:?}", out.errors);
}

// ── A10: invalid assignment target ──

#[test]
fn invalid_assignment_target_literal() {
    let out = parse_script("1 = 2;");
    assert!(
        out.errors
            .iter()
            .any(|e| e.message.contains("Invalid left-hand side")),
        "Expected invalid assignment target error: {:?}",
        out.errors
    );
}

#[test]
fn invalid_assignment_target_call() {
    let out = parse_script("f() = x;");
    assert!(
        out.errors
            .iter()
            .any(|e| e.message.contains("Invalid left-hand side")),
        "Expected invalid assignment target error: {:?}",
        out.errors
    );
}

#[test]
fn valid_assignment_destructuring() {
    // Object destructuring cover grammar
    let out = parse_script("({x} = obj);");
    assert!(out.errors.is_empty(), "{:?}", out.errors);
}

#[test]
fn valid_assignment_paren() {
    let out = parse_script("(x) = 1;");
    assert!(out.errors.is_empty(), "{:?}", out.errors);
}

// ── A11: tagged template after optional chain ──

#[test]
fn tagged_template_after_optional_chain_error() {
    let out = parse_script("a?.b`template`;");
    assert!(
        out.errors
            .iter()
            .any(|e| e.message.contains("Tagged template")),
        "Expected tagged template error: {:?}",
        out.errors
    );
}

// ── A7: super() only in constructors ──

#[test]
fn super_call_in_constructor_ok() {
    let out = parse_script("class A extends B { constructor() { super(); } }");
    assert!(out.errors.is_empty(), "{:?}", out.errors);
}

#[test]
fn super_call_in_method_error() {
    let out = parse_script("class A extends B { method() { super(); } }");
    assert!(
        out.errors.iter().any(|e| e.message.contains("super()")),
        "Expected super() error in method: {:?}",
        out.errors
    );
}

#[test]
fn super_member_in_method_ok() {
    // super.prop is allowed in any method
    let out = parse_script("class A extends B { method() { super.foo(); } }");
    assert!(out.errors.is_empty(), "{:?}", out.errors);
}

// ── E10: for-in/of invalid LHS ──

#[test]
fn for_in_literal_lhs_error() {
    let out = parse_script("for (1 in obj) {}");
    assert!(
        out.errors
            .iter()
            .any(|e| e.message.contains("assignment target") || e.message.contains("left-hand")),
        "Expected invalid LHS error: {:?}",
        out.errors
    );
}

#[test]
fn for_of_call_lhs_error() {
    let out = parse_script("for (f() of arr) {}");
    assert!(
        !out.errors.is_empty(),
        "Expected error for call expression as for-of LHS"
    );
}

#[test]
fn for_in_identifier_ok() {
    let out = parse_script("for (x in obj) {}");
    assert!(out.errors.is_empty(), "{:?}", out.errors);
}

// ── E11: tagged template allow_call guard removed ──

#[test]
fn tagged_template_in_new_ok() {
    // Tagged templates are part of MemberExpression, should work after new
    let out = parse_script("new foo`template`;");
    assert!(out.errors.is_empty(), "{:?}", out.errors);
}

// ── P3: super in static block ──

#[test]
fn super_call_in_static_block_error() {
    // super() (SuperCall) is forbidden in static blocks — only valid in constructors
    let out = parse_script("class C extends B { static { super(); } }");
    assert!(
        out.errors.iter().any(|e| e.message.contains("super")),
        "Expected super() error in static block: {:?}",
        out.errors
    );
}

#[test]
fn super_property_in_static_block_ok() {
    // super.x (SuperProperty) is allowed in static blocks — refers to parent static members
    let out = parse_script("class C extends B { static { super.x; } }");
    assert!(out.errors.is_empty(), "{:?}", out.errors);
}

#[test]
fn super_in_method_ok() {
    let out = parse_script("class C extends B { method() { super.x; } }");
    assert!(out.errors.is_empty(), "{:?}", out.errors);
}

// ── P4: string import name requires 'as' ──

#[test]
fn string_import_name_requires_as() {
    let out = parse_module("import { 'foo' } from 'mod';");
    assert!(
        !out.errors.is_empty(),
        "String import name without 'as' should error"
    );
}

#[test]
fn string_import_name_with_as_ok() {
    let out = parse_module("import { 'foo' as bar } from 'mod';");
    assert!(out.errors.is_empty(), "{:?}", out.errors);
}

// ── P5: export string local name requires 'from' ──

#[test]
fn export_string_local_requires_from() {
    let out = parse_module("export { 'foo' };");
    assert!(
        !out.errors.is_empty(),
        "Export with string local name without 'from' should error"
    );
}

#[test]
fn export_string_local_with_from_ok() {
    let out = parse_module("export { 'foo' } from 'mod';");
    assert!(out.errors.is_empty(), "{:?}", out.errors);
}

// ── P6: duplicate __proto__ ──

#[test]
fn duplicate_proto_error() {
    let out = parse_script("({ __proto__: {}, __proto__: {} });");
    assert!(
        out.errors.iter().any(|e| e.message.contains("__proto__")),
        "Expected duplicate __proto__ error: {:?}",
        out.errors
    );
}

#[test]
fn single_proto_ok() {
    let out = parse_script("({ __proto__: {} });");
    assert!(out.errors.is_empty(), "{:?}", out.errors);
}

#[test]
fn proto_string_key_duplicate_error() {
    let out = parse_script("({ '__proto__': {}, __proto__: {} });");
    assert!(
        out.errors.iter().any(|e| e.message.contains("__proto__")),
        "Expected duplicate __proto__ error with string key: {:?}",
        out.errors
    );
}

#[test]
fn proto_computed_no_error() {
    // Computed __proto__ doesn't count
    let out = parse_script("({ ['__proto__']: {}, __proto__: {} });");
    assert!(out.errors.is_empty(), "{:?}", out.errors);
}

// ── T2: CoverInitializedName validation ──

#[test]
fn cover_init_name_in_destructuring_ok() {
    // `{x = 1}` as destructuring assignment target is valid
    let out = parse_script("({x = 1} = obj);");
    assert!(out.errors.is_empty(), "{:?}", out.errors);
}

#[test]
fn cover_init_name_in_expression_error() {
    // `{x = 1}` as an object literal expression is invalid
    let out = parse_script("({x = 1});");
    assert!(
        out.errors
            .iter()
            .any(|e| e.message.contains("Shorthand property initializer")),
        "Expected CoverInitializedName error: {:?}",
        out.errors
    );
}

#[test]
fn cover_init_name_in_call_error() {
    // `{x = 1}` passed as argument is invalid
    let out = parse_script("f({x = 1});");
    assert!(
        out.errors
            .iter()
            .any(|e| e.message.contains("Shorthand property initializer")),
        "Expected CoverInitializedName error in call: {:?}",
        out.errors
    );
}

#[test]
fn shorthand_without_init_ok() {
    // `{x}` without initializer is a valid object literal
    let out = parse_script("({x});");
    assert!(out.errors.is_empty(), "{:?}", out.errors);
}

// ── Object literals reinterpreted as patterns (§13.2.5.1, §13.15.1, §15.3.1) ──

const INIT: &str = "Shorthand property initializer";
const TARGET: &str = "Invalid destructuring assignment target";
const REST: &str = "Object rest element must be an identifier";

#[test]
fn literal_covering_a_pattern_is_accepted() {
    for src in [
        // §15.3.1 ArrowFormalParameters
        "({x = 1}) => x;",
        "({x = 1}, z) => x;",
        "({a: {x = 1}}) => x;",
        "([{x = 1}]) => x;",
        "(...[{x = 1}]) => x;",
        "({f = ({y = 2}) => y}) => f;",
        "(x) => x;",
        "(x, y) => x;",
        // §15.9.1 AsyncArrowHead
        "async ({x = 1}) => x;",
        "async (x) => x;",
        // §13.15.1 AssignmentPattern
        "({x = 1} = o);",
        "[{x = 1}] = a;",
        "[...[{x = 1}]] = a;",
        // §13.15.5.1 nested targets
        "({a: {x = 1}} = o);",
        "[{x = 1} = {}] = a;",
        // §14.7.5.1 for-in/of heads
        "for ({x = 1} of a);",
        "for ({x = 1} in a);",
        "for ([{x = 1}] of a);",
        // Both errors of one literal
        "({x = 1, __proto__: a, __proto__: b} = o);",
    ] {
        let out = parse_script(src);
        assert!(out.errors.is_empty(), "{src}: {:?}", out.errors);
    }
}

#[test]
fn form_that_cannot_cover_a_pattern_is_an_error() {
    for (src, message) in [
        // §15.3.1
        ("([({x = 1})]) => x;", TARGET),
        ("({...{x = 1}}) => x;", REST),
        ("({a: ({x = 1}).y}) => 1;", TARGET),
        ("([({x})]) => x;", TARGET),
        ("([(x)]) => x;", TARGET),
        ("((x)) => x;", "Parenthesized"),
        ("({a: b.c}) => 1;", TARGET),
        ("([a.b]) => 1;", TARGET),
        ("({...{x}}) => x;", REST),
        // §15.9.1
        ("async({x = 1});", INIT),
        // §13.15.1
        ("({x = 1}) = o;", INIT),
        ("({x = 1} += 1);", INIT),
        // §13.15.5.1
        ("({a: ({x = 1}).y} = o);", INIT),
        ("({a: ({x = 1})} = o);", INIT),
        ("({...{x = 1}} = o);", INIT),
        ("({a: b = {x = 1}} = o);", INIT),
        ("({[{x = 1}]: b} = o);", INIT),
        // §14.7.5.1
        ("for ({x = 1};;);", INIT),
        ("for (({x = 1}) of a);", INIT),
        ("for (b of {x = 1});", INIT),
    ] {
        let out = parse_script(src);
        assert!(
            out.errors.iter().any(|e| e.message.contains(message)),
            "{src}: expected {message:?}, got {:?}",
            out.errors
        );
    }
}

#[test]
fn leftover_literal_errors_are_reported_once_each() {
    let cases: [(&str, &[&str]); 9] = [
        ("({x = 1});", &[INIT]),
        ("({x = 1, y = 2});", &[INIT]),
        ("f({x = 1});", &[INIT]),
        ("({x = 1}).y;", &[INIT]),
        ("({x = 1}) + 1;", &[INIT]),
        ("let {a = {x = 1}} = o;", &[INIT]),
        ("(a = {x = 1}) => a;", &[INIT]),
        ("[{x = 1}, {y = 2}];", &[INIT, INIT]),
        (
            "({x = 1, __proto__: a, __proto__: b});",
            &["__proto__", INIT],
        ),
    ];
    for (src, messages) in cases {
        let out = parse_script(src);
        assert_eq!(out.errors.len(), messages.len(), "{src}: {:?}", out.errors);
        for (error, message) in out.errors.iter().zip(messages) {
            assert!(error.message.contains(message), "{src}: {:?}", out.errors);
        }
    }
}

// ── Trailing comma in arrow parameters (§13.2) ──

#[test]
fn trailing_comma_is_accepted() {
    for src in [
        "(a,) => a;",
        "(a, b,) => a;",
        "({a}, [b],) => a;",
        "async (a,) => a;",
        "async (a, b,) => a;",
        "f(a,);",
        "async(a, b,);",
        "[a, b,];",
    ] {
        let out = parse_script(src);
        assert!(out.errors.is_empty(), "{src}: {:?}", out.errors);
    }
}

#[test]
fn trailing_comma_is_an_error() {
    for src in [
        "(a,);",
        "(a, b,);",
        "((a,)) => a;",
        "(a,)\n=> a;",
        "(,) => a;",
        "(a,,) => a;",
        "(...a,) => a;",
        "(a, ...b,) => a;",
        "async (a, ...b,) => a;",
        "async (...a,) => a;",
        "f(,);",
        "async(,);",
        "for (a, b,;;);",
        "x[a,];",
    ] {
        let out = parse_script(src);
        assert!(!out.errors.is_empty(), "{src}");
    }
}

#[test]
fn async_call_with_trailing_comma_has_one_argument() {
    let out = parse_script("async(a,);");
    assert!(out.errors.is_empty(), "{:?}", out.errors);
    let StmtKind::Expression(e) = out.program.stmts.get(out.program.body[0]).kind else {
        panic!("Expected expression statement");
    };
    let ExprKind::Call { arguments, .. } = &out.program.exprs.get(e).kind else {
        panic!("Expected call");
    };
    assert_eq!(arguments.len(), 1);
}

// ── V1: Update expression target validation ──

#[test]
fn postfix_increment_literal_error() {
    let out = parse_script("5++;");
    assert!(
        out.errors
            .iter()
            .any(|e| e.message.contains("left-hand side")),
        "Expected invalid LHS error: {:?}",
        out.errors
    );
}

#[test]
fn prefix_decrement_call_error() {
    let out = parse_script("--f();");
    assert!(
        out.errors
            .iter()
            .any(|e| e.message.contains("left-hand side")),
        "Expected invalid LHS error: {:?}",
        out.errors
    );
}

#[test]
fn postfix_increment_identifier_ok() {
    let out = parse_script("x++;");
    assert!(out.errors.is_empty(), "{:?}", out.errors);
}

#[test]
fn prefix_increment_member_ok() {
    let out = parse_script("++obj.x;");
    assert!(out.errors.is_empty(), "{:?}", out.errors);
}

// ── V9: eval/arguments as assignment targets ──

#[test]
fn eval_assignment_error() {
    let out = parse_script("eval = 1;");
    assert!(
        out.errors.iter().any(|e| e.message.contains("eval")),
        "Expected strict mode eval error: {:?}",
        out.errors
    );
}

#[test]
fn arguments_increment_error() {
    let out = parse_script("arguments++;");
    assert!(
        out.errors.iter().any(|e| e.message.contains("arguments")),
        "Expected strict mode arguments error: {:?}",
        out.errors
    );
}

#[test]
fn eval_compound_assign_error() {
    let out = parse_script("eval += 1;");
    assert!(
        out.errors.iter().any(|e| e.message.contains("eval")),
        "Expected strict mode eval error: {:?}",
        out.errors
    );
}

// ── V12: Arrow function inherits super context ──

#[test]
fn arrow_in_method_super_ok() {
    // super.prop inside an arrow inside a method should be valid
    let out = parse_script("class C { m() { const f = () => super.x; } }");
    assert!(out.errors.is_empty(), "{:?}", out.errors);
}

#[test]
fn arrow_in_constructor_super_call_ok() {
    // super() inside an arrow inside a derived constructor
    let out = parse_script("class C extends B { constructor() { const f = () => super(); } }");
    assert!(out.errors.is_empty(), "{:?}", out.errors);
}

// ── V11: super() in non-derived constructor ──

#[test]
fn super_call_non_derived_error() {
    let out = parse_script("class C { constructor() { super(); } }");
    assert!(
        out.errors.iter().any(|e| e.message.contains("derived")),
        "Expected derived class error: {:?}",
        out.errors
    );
}

#[test]
fn super_call_derived_ok() {
    let out = parse_script("class C extends B { constructor() { super(); } }");
    assert!(out.errors.is_empty(), "{:?}", out.errors);
}

// ── V18b: Array rest trailing elements ──

#[test]
fn array_rest_trailing_arrow_error() {
    // Arrow param reinterpretation: expr→pattern detects rest-not-last
    let out = parse_script("([...a, b]) => {};");
    assert!(
        out.errors
            .iter()
            .any(|e| e.message.contains("Rest") || e.message.contains("rest")),
        "Expected rest element error: {:?}",
        out.errors
    );
}

// ── V10: Parenthesized destructuring in arrow params ──

#[test]
fn parenthesized_destructuring_arrow_error() {
    let out = parse_script("(([a])) => {};");
    assert!(
        out.errors
            .iter()
            .any(|e| e.message.contains("Parenthesized")),
        "Expected parenthesized destructuring error: {:?}",
        out.errors
    );
}

// ── V8: Break/continue label display ──

#[test]
fn continue_non_iteration_label_error_display() {
    // Label error should display the label name, not Atom(N)
    let out = parse_script("myLabel: if (true) { continue myLabel; }");
    let err = out
        .errors
        .iter()
        .find(|e| e.message.contains("continue"))
        .expect("Expected continue error");
    assert!(
        err.message.contains("myLabel"),
        "Error should contain label name 'myLabel', got: {}",
        err.message
    );
    assert!(
        !err.message.contains("Atom("),
        "Error should not contain raw Atom display: {}",
        err.message
    );
}

#[test]
fn undefined_label_error_display() {
    let out = parse_script("break foo;");
    let err = out
        .errors
        .iter()
        .find(|e| e.message.contains("Undefined"))
        .expect("Expected undefined label error");
    assert!(
        err.message.contains("foo"),
        "Error should contain label name 'foo', got: {}",
        err.message
    );
}

#[test]
fn proto_setter_duplicates_are_not_errors_in_cover_patterns() {
    for src in [
        "({__proto__:a,'__proto__':b}=obj);",
        "([{x:{__proto__:a,__proto__:b}}]=items);",
        "for ({__proto__:a,__proto__:b} of items) {}",
        "for ({__proto__:a,__proto__:b} in items) {}",
        "(({__proto__:a,__proto__:b})=>a);",
        "async ({__proto__:a,__proto__:b}) => a;",
    ] {
        let out = parse_script(src);
        assert!(out.errors.is_empty(), "{src}: {:?}", out.errors);
    }
}

#[test]
fn proto_setter_duplicate_in_a_pattern_expression_is_still_an_error() {
    for src in [
        "({x:a={__proto__:1,__proto__:2}}=obj);",
        "({[{__proto__:1,__proto__:2}]:a}=obj);",
        "({x:{__proto__:1,__proto__:2}});",
        "f({__proto__:1,__proto__:2});",
        "async({__proto__:1,__proto__:2});",
    ] {
        let out = parse_script(src);
        assert!(
            out.errors.iter().any(|e| e.message.contains("__proto__")),
            "{src}"
        );
    }
}

/// ECMA-262 §13.5.1.1 (`delete` of a private member) and §13.2.5, §14.3.3 (no
/// property name is a private name). Read from the parser's errors: the
/// compiler also refuses such a `delete`.
#[test]
fn private_names_that_are_early_errors() {
    let in_class = |form: &str| {
        [
            format!("class C {{ #a; #x; m() {{ {form}; }} }}"),
            format!("class C {{ #a; #x; f = () => {{ {form}; }}; }}"),
            format!("class C {{ #a; #x; static {{ {form}; }} }}"),
        ]
    };
    let mut wrong = Vec::new();
    let mut invalid = Vec::new();
    for member in ["this.#x", "f().#x", "o?.#x", "o?.a.#x"] {
        invalid.push(format!("delete {member}"));
        invalid.push(format!("delete ({member})"));
        invalid.push(format!("delete (({member}))"));
    }
    invalid.extend(
        [
            "x = {#a: 1}",
            "x = {#a}",
            "x = {#a(){}}",
            "x = {get #a(){}}",
            "let {#a: b} = c",
            "({#a: b} = c)",
            "({#p: a} = b)",
            "function f({#a: b}){}",
        ]
        .map(String::from),
    );
    // §13.3: the member suffix is inside the operand of the outer `new`.
    invalid.extend(["delete new new F()().#x", "delete new F().#x"].map(String::from));
    for form in &invalid {
        for source in in_class(form) {
            if parse_script(&source).errors.is_empty() {
                wrong.push(format!("accepted: {source}"));
            }
        }
    }
    for form in [
        "delete (a, o.#x)",
        "delete o.#x.y",
        "delete o.#x()",
        "delete o.#x[0]",
        "delete o?.#x.y",
        "delete (a.b)",
        "delete new new F().#x",
        "x = {\"#a\": 1}",
        "({\"#a\": b} = c)",
    ] {
        for source in in_class(form) {
            let errors = parse_script(&source).errors;
            if !errors.is_empty() {
                wrong.push(format!("refused: {source}: {errors:?}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The error of a private `delete` points at the operand of `delete`.
#[test]
fn private_delete_error_spans_the_operand() {
    let source = "class C { #x; m() { delete (this.#x) ; } }";
    let errors = parse_script(source).errors;
    assert_eq!(errors.len(), 1, "{errors:?}");
    let start = source.find("(this").unwrap();
    let end = start + "(this.#x)".len();
    let span = errors[0].span;
    assert_eq!((span.start as usize, span.end as usize), (start, end));
}
