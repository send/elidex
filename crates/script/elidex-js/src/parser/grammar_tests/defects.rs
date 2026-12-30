//! Rows that behave wrongly today, with what happens today, grouped by the defect they show.

use super::{Defect, Goal::*, Outcome::*};

#[rustfmt::skip]
pub(super) const KNOWN_DEFECTS: &[Defect] = &[
    // `using` and `await using` declarations are refused (#11-vm-explicit-resource-management)
    (Script, "{ using a = b }", ParseError),
    (Script, "{ using a = b, c = d }", ParseError),
    (Script, "async function f(){ await using a = b }", ParseError),
    (Script, "{ for (using a of b) ; }", ParseError),
    (Script, "async function f(){ for (await using a of b) ; }", ParseError),
    (Script, "async function f(){ for await (await using a of b) ; }", ParseError),
    // a declaration without its initializer is accepted
    (Script, "let [a]", Accepted),
    (Script, "let {a}", Accepted),
    (Script, "var [a]", Accepted),
    (Script, "var {a}", Accepted),
    (Script, "var [a] , b = 1", Accepted),
    (Script, "for (const a; ; ) ;", Accepted),
    (Script, "for (let [a]; ; ) ;", Accepted),
    (Script, "for (var {a}; ; ) ;", Accepted),
    // a method prefix without a method is accepted
    (Script, "x = {async a: 1}", Accepted),
    (Script, "x = {*a: 1}", Accepted),
    (Script, "x = {get a: 1}", Accepted),
    (Script, "class C { async a }", Accepted),
    (Script, "class C { *a }", Accepted),
    (Script, "class C { async *a = 1 }", Accepted),
    // `delete` of a name or private member, and `#a` as a property key are not rejected
    (Script, "x = {#a: 1}", Accepted),
    (Script, "x = {#a(){}}", Accepted),
    (Script, "delete (a)", Accepted),
    (Script, "delete ((a))", Accepted),
    (Script, "class C { #x; m(){ delete this.#x } }", Accepted),
    (Script, "class C { #x; m(){ delete (this.#x) } }", Accepted),
    (Script, "class C { #x; m(a){ delete a?.#x } }", Accepted),
    // an escaped contextual keyword is accepted
    (Script, "x = { g\\u0065t a(){} }", Accepted),
    (Script, "x = { s\\u0065t a(v){} }", Accepted),
    (Script, "for (a o\\u0066 b) ;", Accepted),
    (Script, "class C { g\\u0065t a(){} }", Accepted),
    (Script, "async function f(){ \\u0061wait 1 }", Accepted),
    // an escaped reserved word is refused as a property name
    (Script, "a.\\u0069f", ParseError),
    (Script, "o = { \\u0069f: 1 }", ParseError),
    (Script, "class C { \\u0069f(){} }", ParseError),
    (Script, "o.\\u{63}lass", ParseError),
    (Script, "var { \\u0069f: x } = o", ParseError),
    // import attributes (`with { }`) are refused
    (Module, "import a from \"a\" with {}", ParseError),
    (Module, "import a from \"a\" with {type: \"json\"}", ParseError),
    (Module, "import a from \"a\" with {type: \"json\",}", ParseError),
    (Module, "import a from \"a\" with {\"type\": \"json\"}", ParseError),
    (Module, "import \"a\" with {type: \"json\"}", ParseError),
    (Module, "import * as a from \"a\" with {type: \"json\"}", ParseError),
    (Module, "import {a} from \"a\" with {if: \"b\"}", ParseError),
    (Module, "import a from \"a\"\nwith {type: \"json\"}", ParseError),
    (Module, "export * from \"a\" with {type: \"json\"}", ParseError),
    (Module, "export {a} from \"a\" with {type: \"json\"}", ParseError),
    (Module, "export * as b from \"a\" with {type: \"json\"}", ParseError),
    // optional chains, import() and `new` are combined as the grammar does not allow
    (Script, "new a?.b", Accepted),
    (Script, "new a?.()", Accepted),
    // a field initializer in an async arrow's parameters is not read again with `[+Await]` (§15.9),
    // where `await(1)` is an AwaitExpression and no call
    (Script, "async (a = class { x = await(1); }) => 0", ParseError),
    // regular expression early errors are not reported before evaluation
    (Script, "x = /(/", Accepted),
    (Script, "x = /a**/", Accepted),
    (Script, "x = /a/\\u0067", Accepted),
    (Script, "x = /\\k<a>(?<b>)/", Accepted),
    (Script, "x = /(?<a>)(?<a>)/", Accepted),
    (Script, "x = /{/u", Accepted),
    (Script, "x = /\\c/u", Accepted),
    (Script, "x = /a{2,1}/", Accepted),
    (Script, "x = /[b-a]/", Accepted),
    (Script, "x = /)/", Accepted),
    (Script, "x = /\\p{Foo}/u", Accepted),
    (Script, "function f(){ return /(/ }", Accepted),
];
