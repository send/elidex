//! Boundary × context around it × word: where `yield`, `await` and `return`
//! are allowed. The expected value of each cell comes from the parameters
//! that the grammar gives the boundary, not from a list of sources.
//!
//! A new kind of boundary gets a row in [`BOUNDARIES`].

use crate::{parse_module, parse_script};

#[derive(Clone, Copy, PartialEq)]
enum Place {
    /// `await` makes the module one with a top-level `await`.
    Top,
    Body,
    /// An early error refuses each `yield` and `await` expression.
    Refuses,
}

/// The parameters of the grammar in a place.
#[derive(Clone, Copy)]
struct Cell {
    yields: bool,
    awaits: bool,
    /// `[Await]` where the text is read first. It differs in the parameters
    /// of an async arrow, which are Arguments of a call before (§15.9): what
    /// is valid there is valid in both readings.
    awaits_first: bool,
    place: Place,
}

const fn params(yields: bool, awaits: bool) -> Cell {
    Cell {
        yields,
        awaits,
        awaits_first: awaits,
        place: Place::Refuses,
    }
}

const fn body(yields: bool, awaits: bool) -> Cell {
    Cell {
        yields,
        awaits,
        awaits_first: awaits,
        place: Place::Body,
    }
}

const STATIC_BLOCK: Cell = params(false, true);

#[derive(Clone, Copy)]
enum Inside {
    /// The entry decides both parameters.
    Fixed(Cell),
    /// `[?Yield, ?Await]`, and the early errors around it apply (§8.5.1).
    Around,
    /// `[?Yield, ?Await]`, and the early errors around it do not look inside.
    Field,
    /// `[?Yield, ?Await]`, and an early error refuses both expressions.
    ArrowParams,
    /// `[~Yield, +Await]`, and an early error refuses both expressions.
    AsyncArrowParams,
}

use Inside::{Around, ArrowParams, AsyncArrowParams, Field, Fixed};

/// An expression with a hole `@` for an expression in parentheses.
#[rustfmt::skip]
const BOUNDARIES: &[(&str, Inside)] = &[
    ("(@)", Around),
    // §15.2
    ("function(){ x = (@) }", Fixed(body(false, false))),
    ("function(a = (@)){}", Fixed(params(false, false))),
    ("function({a = (@)}){}", Fixed(params(false, false))),
    // §15.5
    ("function*(){ x = (@) }", Fixed(body(true, false))),
    ("function*(a = (@)){}", Fixed(params(true, false))),
    // §15.6
    ("async function*(){ x = (@) }", Fixed(body(true, true))),
    ("async function*(a = (@)){}", Fixed(params(true, true))),
    // §15.8
    ("async function(){ x = (@) }", Fixed(body(false, true))),
    ("async function(a = (@)){}", Fixed(params(false, true))),
    // §15.4, §15.5, §15.6, §15.8: methods, in an object and in a class
    ("{ m(){ x = (@) } }", Fixed(body(false, false))),
    ("{ m(a = (@)){} }", Fixed(params(false, false))),
    ("{ get m(){ x = (@) } }", Fixed(body(false, false))),
    ("{ set m(a = (@)){} }", Fixed(params(false, false))),
    ("{ *m(){ x = (@) } }", Fixed(body(true, false))),
    ("{ *m(a = (@)){} }", Fixed(params(true, false))),
    ("{ async m(){ x = (@) } }", Fixed(body(false, true))),
    ("{ async *m(a = (@)){} }", Fixed(params(true, true))),
    ("class { constructor(a = (@)){} }", Fixed(params(false, false))),
    ("class { m(){ x = (@) } }", Fixed(body(false, false))),
    ("class { async m(a = (@)){} }", Fixed(params(false, true))),
    ("class { static *m(){ x = (@) } }", Fixed(body(true, false))),
    // §15.3, §15.9
    ("() => (@)", Fixed(body(false, false))),
    ("() => { x = (@) }", Fixed(body(false, false))),
    ("async () => (@)", Fixed(body(false, true))),
    ("async () => { x = (@) }", Fixed(body(false, true))),
    ("(a = (@)) => 1", ArrowParams),
    ("({a = (@)}, ...[b]) => 1", ArrowParams),
    ("(...[a = (@)]) => 1", ArrowParams),
    ("async (a = (@)) => 1", AsyncArrowParams),
    ("async (...[a = (@)]) => 1", AsyncArrowParams),
    // a call, whose arguments are read as an arrow's parameters are
    ("async(a = (@))", Around),
    // §15.7
    ("class { a = (@) }", Field),
    ("class { static #a = (@) }", Field),
    ("class { static { x = (@) } }", Fixed(STATIC_BLOCK)),
    ("class extends (@) {}", Around),
    ("class { [(@)](){} }", Around),
    ("class { [(@)] = 1 }", Around),
    // §13.2.5
    ("{ [(@)]: 1 }", Around),
];

fn inside(around: Cell, boundary: Inside) -> Cell {
    match boundary {
        Fixed(cell) => cell,
        Around => around,
        Field => Cell {
            place: Place::Body,
            ..around
        },
        ArrowParams => Cell {
            place: Place::Refuses,
            ..around
        },
        AsyncArrowParams => Cell {
            yields: false,
            awaits: true,
            place: Place::Refuses,
            ..around
        },
    }
}

/// Parse `source`; `None` if it is refused, else whether it has a top-level `await`.
fn parse(source: &str, is_module: bool) -> Option<bool> {
    let out = if is_module {
        parse_module(source)
    } else {
        parse_script(source)
    };
    out.errors
        .is_empty()
        .then_some(out.program.has_top_level_await)
}

fn check(wrong: &mut Vec<String>, source: &str, is_module: bool, cell: Cell) {
    let allowed = cell.place != Place::Refuses;
    // An IdentifierReference or a BindingIdentifier (§13.1.1). `yield` is
    // none: all code is strict.
    let name = (!cell.awaits && !is_module).then_some(false);
    for (word, expected) in [
        ("await", name),
        ("{ await }", name),
        ("new await", name),
        ("async(await)", name),
        ("class await {}", name),
        ("class extends await {}", name),
        ("await => 1", name),
        ("(await) => 1", name),
        ("async await => 1", None),
        ("async (await) => 1", None),
        ("async ({ await }) => 1", None),
        (
            "await 1",
            (cell.awaits && cell.awaits_first && allowed).then_some(cell.place == Place::Top),
        ),
        ("{ yield }", None),
        ("yield", (cell.yields && allowed).then_some(false)),
        ("yield 1", (cell.yields && allowed).then_some(false)),
    ] {
        let source = source.replace('@', word);
        let actual = parse(&source, is_module);
        if actual != expected {
            wrong.push(format!(
                "module {is_module}: {source}: {actual:?}, not {expected:?}"
            ));
        }
    }
}

/// Each boundary in each other one, at the top of both goals.
#[test]
fn yield_and_await_in_each_boundary() {
    let mut wrong = Vec::new();
    for is_module in [false, true] {
        let top = Cell {
            place: Place::Top,
            ..body(false, is_module)
        };
        for &(outer, outer_inside) in BOUNDARIES {
            let around = inside(top, outer_inside);
            for &(inner, inner_inside) in BOUNDARIES {
                let source = format!("x = {}", outer.replace('@', inner));
                check(&mut wrong, &source, is_module, inside(around, inner_inside));
            }
        }
    }
    assert!(wrong.is_empty(), "{}:\n{}", wrong.len(), wrong.join("\n"));
}

/// Three deep: what a parameter list or a static block sets ends at the next
/// boundary, also below another one.
#[test]
fn a_boundary_between_two_others_hides_the_outer_one() {
    let mut wrong = Vec::new();
    let deciding = |source: &str| {
        BOUNDARIES
            .iter()
            .find(|(boundary, _)| *boundary == source)
            .copied()
            .expect("a row of the table")
    };
    for outer in [
        "function*(a = (@)){}",
        "async function(a = (@)){}",
        "class { static { x = (@) } }",
    ] {
        let (outer, outer_inside) = deciding(outer);
        for &(middle, middle_inside) in BOUNDARIES {
            for &(inner, inner_inside) in BOUNDARIES {
                let source = format!("x = {}", outer.replace('@', &middle.replace('@', inner)));
                let cell = inside(body(false, false), outer_inside);
                let cell = inside(inside(cell, middle_inside), inner_inside);
                check(&mut wrong, &source, false, cell);
            }
        }
    }
    assert!(wrong.is_empty(), "{}:\n{}", wrong.len(), wrong.join("\n"));
}

/// A place for a statement, with its `[Await]` and `[Return]` in a script.
const STATEMENTS: &[(&str, bool, bool)] = &[
    ("@", false, false),
    ("{ @ }", false, false),
    ("function f(){ @ }", false, true),
    ("function* f(){ @ }", false, true),
    ("async function f(){ @ }", true, true),
    ("x = { m(){ @ } }", false, true),
    ("x = { get m(){ @ } }", false, true),
    ("x = () => { @ }", false, true),
    ("x = async () => { @ }", true, true),
    ("class C { constructor(){ @ } }", false, true),
    ("class C { static { @ } }", true, false),
    ("class C { static { { @ } } }", true, false),
    ("class C { static { function f(){ @ } } }", false, true),
    ("class C { static { x = () => { @ } } }", false, true),
    ("function f(){ class C { static { @ } } }", true, false),
    ("function f(a = class { static { @ } }){}", true, false),
    ("async function f(a = function(){ @ }){}", false, true),
    ("class C { a = function(){ @ } }", false, true),
];

#[test]
fn return_and_function_names_in_each_body() {
    let mut wrong = Vec::new();
    for &(place, awaits, returns) in STATEMENTS {
        for (statement, in_script, in_module) in [
            ("return", returns, returns),
            // The name of a declaration has the parameters around it, the
            // name of an expression those of the function (§15.2, §15.5,
            // §15.6, §15.8). In a module `await` names nothing (§13.1.1).
            ("function await(){}", !awaits, false),
            ("function* await(){}", !awaits, false),
            ("async function await(){}", !awaits, false),
            ("async function* await(){}", !awaits, false),
            ("(function await(){})", true, false),
            ("(function* await(){})", true, false),
            ("(async function await(){})", false, false),
            ("(async function* await(){})", false, false),
            ("(function(await){})", true, false),
            ("(async function(await){})", false, false),
        ] {
            let source = place.replace('@', statement);
            for (is_module, expected) in [(false, in_script), (true, in_module)] {
                if parse(&source, is_module).is_some() != expected {
                    wrong.push(format!("module {is_module}: {source}: not {expected}"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}:\n{}", wrong.len(), wrong.join("\n"));
}

/// `super` and `new.target` in parameters are those of the function (§15.4,
/// §15.7.1), and an arrow has those around it.
#[test]
fn super_and_new_target_in_parameters_and_arrows() {
    for (source, expected) in [
        ("x = { m(a = super.x){} }", true),
        ("x = { m(a = () => super.x){} }", true),
        ("class C { m(a = super.x){} }", true),
        ("class C extends B { constructor(a = super()){} }", true),
        (
            "class C extends B { constructor(a = () => super()){} }",
            true,
        ),
        ("class C { constructor(a = super()){} }", false),
        ("class C extends B { m(a = super()){} }", false),
        ("x = { m(){ function f(a = super.x){} } }", false),
        ("function f(a = super.x){}", false),
        (
            "class C extends B { constructor(){ function f(a = super()){} } }",
            false,
        ),
        ("function f(a = new.target){}", true),
        ("function f(a = () => new.target){}", true),
        ("x = () => new.target", false),
        ("class C { static { x = () => new.target } }", true),
        ("class C { a = () => new.target }", true),
        ("class C { [new.target] = 1 }", false),
    ] {
        assert_eq!(parse(source, false).is_some(), expected, "{source}");
    }
}

/// Each form of `super` in each place. `allowed`: 0 = none, 1 = `super.x`, 2 = `super()` too.
#[test]
fn forms_of_super_in_each_place() {
    let mut wrong = Vec::new();
    for (place, allowed) in [
        ("x = @", 0),
        ("function f(){ x = @ }", 0),
        ("function f(a = @){}", 0),
        ("x = { m(){ x = @ } }", 1),
        ("x = { m(a = @){} }", 1),
        ("x = { m(){ function f(a = @){} } }", 0),
        ("class C { constructor(){ x = @ } }", 1),
        ("class C { constructor(a = @){} }", 1),
        ("class C extends B { m(a = @){} }", 1),
        ("class C extends B { a = @ }", 1),
        ("class C extends B { static { x = @ } }", 1),
        ("class C extends B { [@] = 1 }", 0),
        ("class C extends B { constructor(){ x = @ } }", 2),
        ("class C extends B { constructor(a = @){} }", 2),
        ("class C extends B { constructor(a = () => @){} }", 2),
        (
            "class C extends B { constructor(a = async (b = @) => 1){} }",
            2,
        ),
        (
            "class C extends B { constructor(a = function(){ @ }){} }",
            0,
        ),
    ] {
        for (form, needs) in [
            ("super.x", 1),
            ("super[0]", 1),
            ("super.x()", 1),
            ("new super.x", 1),
            ("new super.x()", 1),
            ("super()", 2),
            ("super().x", 2),
            ("new (super())", 2),
            // §13.3: `super` alone is no expression, and SuperCall no operand of `new`.
            ("new super()", 3),
            ("new new super()()", 3),
            ("new super", 3),
            ("super", 3),
            ("(super)()", 3),
        ] {
            let source = place.replace('@', form);
            if parse(&source, false).is_some() != (needs <= allowed) {
                wrong.push(format!("{source}: not {}", needs <= allowed));
            }
        }
    }
    assert!(wrong.is_empty(), "{}:\n{}", wrong.len(), wrong.join("\n"));
}

/// An error on a parameter of an arrow is at the parameter, not at the `=>`.
#[test]
fn an_error_on_an_arrow_parameter_is_at_its_name() {
    for source in [
        "async await => 1",
        "async (await) => 1",
        "async (a = await => 0) => 1",
        "eval => 1",
        "(eval) => 1",
        "async eval => 1",
    ] {
        let name = if source.contains("eval") {
            "eval"
        } else {
            "await"
        };
        let out = parse_script(source);
        let at = out.errors.first().map(|error| error.span.start as usize);
        assert_eq!(at, source.find(name), "{source}: {:?}", out.errors);
    }
}
