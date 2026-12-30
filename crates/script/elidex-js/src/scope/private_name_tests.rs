//! The private names of a class body in the scope tree (ECMA-262 §15.7.14,
//! §9.2.1.2).

use super::*;
use crate::{analyze_scopes, parse_script};

fn analyze_source(source: &str) -> (Program, ScopeAnalysis) {
    let out = parse_script(source);
    assert!(out.errors.is_empty(), "{source}: {:?}", out.errors);
    let analysis = analyze_scopes(&out.program);
    assert!(
        analysis.errors.is_empty(),
        "{source}: {:?}",
        analysis.errors
    );
    (out.program, analysis)
}

/// The class body scopes, outer before inner.
fn class_bodies(analysis: &ScopeAnalysis) -> Vec<usize> {
    (0..analysis.scopes.len())
        .filter(|&i| analysis.scopes[i].kind == ScopeKind::ClassBody)
        .collect()
}

/// The names of the bindings of `scope`, with their kinds and capture marks.
fn bindings(
    program: &Program,
    analysis: &ScopeAnalysis,
    scope: usize,
) -> Vec<(String, BindingKind, bool)> {
    let scope = &analysis.scopes[scope];
    scope
        .bindings
        .iter()
        .map(|b| {
            let name = program.interner.get_utf8(b.name);
            (name, b.kind, scope.is_captured(b.name))
        })
        .collect()
}

fn private(name: &str, kind: PrivateKind, captured: bool) -> (String, BindingKind, bool) {
    (name.to_string(), BindingKind::PrivateName(kind), captured)
}

#[test]
fn one_binding_per_spelling() {
    let (program, analysis) = analyze_source(
        "class C {
            #f; static #s = 1; #m() {} static async *#g() {}
            get #r() {} set #w(v) {} get #p() {} set #p(v) {} set #q(v) {} get #q() {}
        }",
    );
    let [body] = class_bodies(&analysis)[..] else {
        panic!("one class body");
    };
    let kinds: Vec<_> = bindings(&program, &analysis, body)
        .into_iter()
        .map(|(name, kind, _)| (name, kind))
        .collect();
    let expected: Vec<_> = [
        ("#f", PrivateKind::Field),
        ("#s", PrivateKind::Field),
        ("#m", PrivateKind::Method),
        ("#g", PrivateKind::Method),
        ("#r", PrivateKind::Getter),
        ("#w", PrivateKind::Setter),
        ("#p", PrivateKind::Pair),
        ("#q", PrivateKind::Pair),
    ]
    .map(|(name, kind)| (name.to_string(), BindingKind::PrivateName(kind)))
    .to_vec();
    assert_eq!(kinds, expected);
}

/// A class body scope is a child of the class's own scope, and every class
/// has one.
#[test]
fn every_class_has_a_body_scope() {
    let (_, analysis) = analyze_source("class C {} (class { m() {} });");
    let bodies = class_bodies(&analysis);
    assert_eq!(bodies.len(), 2);
    for body in bodies {
        let class = &analysis.scopes[analysis.scopes[body].parent.unwrap()];
        assert_eq!(class.kind, ScopeKind::Block);
        assert!(analysis.scopes[body].bindings.is_empty());
        assert!(analysis.scopes[body].is_strict);
    }
}

/// §12.7: the name includes its `#`, so a parameter with the same letters is
/// another binding.
#[test]
fn a_parameter_with_the_same_letters() {
    let (program, analysis) =
        analyze_source("class A { #x = 1; m(x) { return () => [x, this.#x]; } }");
    let [body] = class_bodies(&analysis)[..] else {
        panic!("one class body");
    };
    assert_eq!(
        bindings(&program, &analysis, body),
        [private("#x", PrivateKind::Field, true)]
    );
    let x = program.interner.lookup("x");
    let method = analysis
        .scopes
        .iter()
        .find(|s| s.binding_index.contains_key(&x))
        .expect("the method's scope");
    assert!(method.is_captured(x));
}

/// Each form of reference marks the binding of the nearest class that
/// declares the name, seen from a function inside it.
#[test]
fn references_are_recorded() {
    for reference in [
        "o.#x",
        "o.#x = 1",
        "o.#x += 1",
        "o.#x++",
        "o.#x()",
        "[o.#x] = []",
        "for (o.#x of []) ;",
        "o?.#x",
        "o?.a.#x",
        "#x in o",
    ] {
        let source = format!(
            "class C {{ static #x; static m() {{ class D {{ static #y; n(o) {{ {reference}; }} }} }} }}"
        );
        let (program, analysis) = analyze_source(&source);
        let [outer, inner] = class_bodies(&analysis)[..] else {
            panic!("two class bodies");
        };
        assert_eq!(
            bindings(&program, &analysis, outer),
            [private("#x", PrivateKind::Field, true)],
            "{reference}"
        );
        assert_eq!(
            bindings(&program, &analysis, inner),
            [private("#y", PrivateKind::Field, false)],
            "{reference}"
        );
    }
}

/// The initializer function of a field reads the field's name, with or without
/// a reference in the source.
#[test]
fn a_field_initializer_function_captures_the_name() {
    for (member, captured) in [
        ("#x", true),
        ("#x = 1", true),
        ("static #x = 1", true),
        // Defined in place, so no function reads it.
        ("static #x", false),
    ] {
        let (program, analysis) = analyze_source(&format!("class C {{ {member} }}"));
        let [body] = class_bodies(&analysis)[..] else {
            panic!("one class body");
        };
        assert_eq!(
            bindings(&program, &analysis, body),
            [private("#x", PrivateKind::Field, captured)],
            "{member}"
        );
        let initializers = analysis
            .scopes
            .iter()
            .filter(|s| s.kind == ScopeKind::FieldInitializer)
            .count();
        assert_eq!(initializers, usize::from(captured), "{member}");
    }
}

/// §15.7.14 step 8.b: the heritage is outside the class body, and a computed
/// key is inside it. The outer and the inner class declare the same name.
#[test]
fn the_heritage_does_not_see_the_names() {
    let (program, analysis) = analyze_source(
        "class O { static #x; static m() {
            class C extends f(o => o.#x) { #x; [g(o => o.#x)]() {} }
        } }",
    );
    let [outer, inner] = class_bodies(&analysis)[..] else {
        panic!("two class bodies");
    };
    // The heritage is visited first, so its arrow comes first.
    let arrows: Vec<_> = (0..analysis.scopes.len())
        .filter(|&i| analysis.scopes[i].is_arrow)
        .collect();
    let [heritage, key] = arrows[..] else {
        panic!("two arrows");
    };
    let class = analysis.scopes[inner].parent.unwrap();
    assert_eq!(analysis.scopes[heritage].parent, Some(class));
    assert_eq!(analysis.scopes[key].parent, Some(inner));

    let name = program.interner.lookup("#x");
    assert_eq!(analysis.binding_scope(name, heritage), Some(outer));
    assert_eq!(analysis.binding_scope(name, key), Some(inner));
    assert!(analysis.scopes[outer].is_captured(name));
    assert!(analysis.scopes[inner].is_captured(name));
}
