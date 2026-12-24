//! Rows for further forms of §12 to §14.

use super::{invalid, valid, Goal::Script, Group};

#[rustfmt::skip]
pub(super) const ROWS: &[Group] = &[
    valid("13.2.7", Script, &[
        "x = /a{2,3}?/", "x = /(?<a>)|(?<a>)/", "x = /\\p{Script=Greek}/u", "x = /[\\q{ab}]/v",
    ]),
    invalid("13.2.7.1", Script, &[
        "x = /a{2,1}/", "x = /[b-a]/", "x = /)/", "x = /*/", "x = /\\p{Foo}/u",
        "function f(){ return /(/ }",
    ]),
    valid("12.4", Script, &[
        "x = async/*\n*/a => 1", "function/**/f/**/(/**/a/**/,/**/)/**/{/**/}", "a./**/b",
        "a/**/./**/b", "x = a ?/**/.5 : c", "x = async/**/a => 1", "x = async /* a */ (b) => 1",
        "x = a => /**/ 1", "class C { static /**/ a(){} get /**/ b(){} }", "x = new/**/A",
        "x = a?./**/b", "import(\"a\"/**/)", "for(/**/;/**/;/**/);", "x = {/**/}", "x = [/**/]",
        "return_/**/\n/**/x",
    ]),
    invalid("12.4", Script, &[
        "x = a/*\n*/=> 1", "x = a =/**/> 1", "x = a?/**/.b", "x = ./**/..a",
    ]),
    valid("13.1.1", Script, &[
        "x = eval", "x = arguments", "function f(){ return arguments[0] }", "eval(a)",
        "x = {eval: 1, arguments: 2}", "a.eval = 1; a.arguments++", "x = typeof eval",
        "function f(){ arguments[0] = 1; arguments.x++ }",
    ]),
    invalid("13.1.1", Script, &[
        "class C { m(eval){} }", "x = {set a(eval){}}", "function f(){ var arguments }",
        "x = a => { var eval }", "eval ||= 1", "arguments ??= 1", "for (var eval in a) ;",
        "x = (arguments) => 1", "function f(...eval){}", "function f([arguments]){}",
        "function f({a: eval}){}", "class arguments {}", "x = function eval(){}",
        "async function arguments(){}", "function* eval(){}", "({a: eval} = b)",
        "for ([arguments] of a) ;", "arguments &&= 1", "(eval) = 1", "(arguments)++",
    ]),
    invalid("13.3", Script, &[
        "a?.b\n`x`", "x = tag?.`x`",
    ]),
    valid("14.5", Script, &[
        "x = a\n(function(){})", "if (a) async\n;",
    ]),
    invalid("14.5", Script, &[
        "label: let [a] = b", "let.x = 1", "for (let.x;;) ;",
    ]),
];
