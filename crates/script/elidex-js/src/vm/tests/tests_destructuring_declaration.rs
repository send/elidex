//! Declaration patterns: `let` declarations and formal parameters.
//!
//! ECMA-262 §8.6.2 BindingInitialization, §8.6.3
//! IteratorBindingInitialization, §14.3.3 Destructuring Binding Patterns.
//! Every case compares the whole log, not only the bound values.

use super::super::value::{JsValue, NativeContext, VmError};
use super::super::Vm;
use crate::bytecode::disasm::disassemble_script;
use crate::compiler::compile_script;
use crate::vm::CompileOptions;

/// `it` logs `iter`, `next` and `ret`. `g` also logs each read of `done` and
/// `value`. `named` logs with a prefix. `odd` has its own `next`. `closing`
/// replaces `return`.
const PRELUDE: &str = r"
    var log = [];
    function named(p, ...v) {
        var i = 0;
        return {
            [Symbol.iterator]() { log.push(p + 'iter'); return this },
            next() {
                log.push(p + 'next');
                return i < v.length ? {value: v[i++], done: false} : {done: true}
            },
            return() { log.push(p + 'ret'); return {} }
        };
    }
    function it(...v) { return named('', ...v) }
    function g(...v) {
        var i = 0, o = it();
        o.next = function () {
            var j = i++;
            log.push('next');
            return {
                get done() { log.push('done'); return j >= v.length },
                get value() { log.push('value'); return v[j] }
            };
        };
        return o;
    }
    function odd(next) {
        var o = it();
        o.next = function () { log.push('next'); return next() };
        return o;
    }
    function closing(d, ...v) {
        return Object.defineProperty(it(...v), 'return', d);
    }
    function f() { log.push('f'); return 'a' }
    function boom() { throw 'boom' }
";

pub(super) fn run_in(vm: &mut Vm, body: &str) -> String {
    let source = format!(
        "{PRELUDE} try {{ {body} }} catch (e) {{ log.push('caught:' + (e.name || e)) }} log.join()"
    );
    match vm.eval(&source) {
        Ok(JsValue::String(id)) => vm.get_string(id),
        other => format!("{other:?}"),
    }
}

/// `(body, expected log)`. All cases are compared before failing.
pub(super) fn check_bodies(cases: &[(String, String)]) {
    let mut wrong = Vec::new();
    for (body, expected) in cases {
        let actual = run_in(&mut Vm::new(), body);
        if actual != *expected {
            wrong.push(format!(
                "{body}\n  expected {expected}\n  actual   {actual}"
            ));
        }
    }
    assert!(
        wrong.is_empty(),
        "{} of {} cells:\n{}",
        wrong.len(),
        cases.len(),
        wrong.join("\n")
    );
}

/// `pattern` bound to `source` by a `let` declaration and by a parameter,
/// followed by `after`.
fn forms(pattern: &str, source: &str, after: &str, expected: &str) -> [(String, String); 2] {
    [
        format!("(function () {{ let {pattern} = {source}; {after} }})();"),
        format!("(function ({pattern}) {{ {after} }})({source});"),
    ]
    .map(|body| (body, expected.to_string()))
}

/// `(pattern, source, after, expected)`, each in both forms.
fn check(cases: &[(&str, &str, &str, &str)]) {
    let cells: Vec<_> = cases
        .iter()
        .flat_map(|(pattern, source, after, expected)| forms(pattern, source, after, expected))
        .collect();
    check_bodies(&cells);
}

#[test]
fn p1_an_object_pattern_requires_an_object_coercible_value() {
    let mut cells = Vec::new();
    for source in ["null", "undefined"] {
        for pattern in ["{}", "{...r}", "{[f()]: a}", "{0: a}"] {
            cells.extend(forms(pattern, source, "", "caught:TypeError"));
        }
        for pattern in ["{}", "{...r}"] {
            cells.push((
                format!("try {{ throw {source} }} catch ({pattern}) {{ log.push('in') }}"),
                "caught:TypeError".to_string(),
            ));
        }
    }
    for source in ["{}", "1"] {
        cells.extend(forms("{}", source, "log.push('ok')", "ok"));
    }
    check_bodies(&cells);
}

#[test]
fn p2_a_hole_reads_done_and_not_value() {
    check(&[
        ("[,]", "g(1, 2)", "", "iter,next,done,ret"),
        (
            "[a, , b]",
            "g(1, 2, 3)",
            "log.push(a + '+' + b)",
            "iter,next,done,value,next,done,next,done,value,ret,1+3",
        ),
        (
            "[, ...r]",
            "g(1, 2)",
            "log.push(r.join('+'))",
            "iter,next,done,next,done,value,next,done,2",
        ),
        (
            "[a, , ...r]",
            "g(1, 2, 3)",
            "log.push(a + '+' + r.join('+'))",
            "iter,next,done,value,next,done,next,done,value,next,done,1+3",
        ),
        ("[a,]", "g(1, 2)", "", "iter,next,done,value,ret"),
        (
            "[a,,]",
            "g(1, 2, 3)",
            "",
            "iter,next,done,value,next,done,ret",
        ),
    ]);
}

#[test]
fn p3_a_hole_finishes_the_record() {
    check(&[
        ("[,]", "it()", "", "iter,next"),
        ("[,,a]", "it()", "", "iter,next"),
        ("[a, , b]", "it()", "", "iter,next"),
        (
            "[, a]",
            "odd(() => { throw 'boom' })",
            "",
            "iter,next,caught:boom",
        ),
        (
            "[, a]",
            "odd(() => ({get done() { throw 'boom' }}))",
            "",
            "iter,next,caught:boom",
        ),
        ("[, a]", "odd(() => 1)", "", "iter,next,caught:TypeError"),
    ]);
}

#[test]
fn p4_the_iterator_is_closed_when_it_is_not_done() {
    const LOOKUP: &str = "{get() { log.push('get'); throw 'lookup' }}";
    let normal = format!("closing({LOOKUP}, 1, 2)");
    let thrown = format!("closing({LOOKUP}, undefined, 2)");
    check(&[
        ("[a]", "it(1, 2)", "", "iter,next,ret"),
        ("[]", "it(1)", "", "iter,ret"),
        ("[a, b]", "it(1)", "", "iter,next,next"),
        ("[...r]", "it(1)", "", "iter,next,next"),
        (
            "[a]",
            "closing({value: null}, 1, 2)",
            "log.push('ok')",
            "iter,next,ok",
        ),
        (
            "[a]",
            "closing({value: undefined}, 1, 2)",
            "log.push('ok')",
            "iter,next,ok",
        ),
        ("[a]", &normal, "", "iter,next,get,caught:lookup"),
        ("[a = boom()]", &thrown, "", "iter,next,get,caught:boom"),
        (
            "[a = boom()]",
            "it(undefined, 2)",
            "",
            "iter,next,ret,caught:boom",
        ),
        ("[...[a = boom()]]", "it()", "", "iter,next,caught:boom"),
        (
            "[[a]]",
            "named('out.', named('in.', 1, 2), 3)",
            "",
            "out.iter,out.next,in.iter,in.next,in.ret,out.ret",
        ),
    ]);
}

/// A parameter cannot contain `yield`, so these are declarations only.
#[test]
fn p5_a_generator_abandoned_inside_a_pattern() {
    let mut cells = Vec::new();
    for (pattern, source, closed) in [
        ("[a = yield 1]", "it(undefined, 2)", "ret,"),
        ("[...[a = yield 1]]", "it()", ""),
    ] {
        for (resume, end) in [
            (
                "var s = h.return(9); log.push(s.value + ':' + s.done)",
                "9:true",
            ),
            ("h.throw('E')", "caught:E"),
        ] {
            cells.push((
                format!(
                    "function* gen() {{ let {pattern} = {source}; }}
                     var h = gen(); h.next(); {resume};"
                ),
                format!("iter,next,{closed}{end}"),
            ));
        }
    }
    check_bodies(&cells);
}

#[test]
fn p6_object_rest_excludes_every_key_converted_once() {
    let body = |form: &str| {
        format!(
            "var k1 = {{toString() {{ log.push('K1'); return 'x' }}}};
             var k2 = {{toString() {{ log.push('K2'); return 'y' }}}};
             var src = {{x: 1, y: 2, c: 3, z: 4}};
             {form}"
        )
    };
    let cells: Vec<_> = forms(
        "{[k1]: a, [k2]: b, c: d, ...r}",
        "src",
        "log.push(a, b, d, Object.keys(r).join('|'))",
        "K1,K2,1,2,3,z",
    )
    .into_iter()
    .map(|(form, expected)| (body(&form), expected))
    .collect();
    check_bodies(&cells);
}

fn collect(ctx: &mut NativeContext<'_>, _: JsValue, _: &[JsValue]) -> Result<JsValue, VmError> {
    ctx.vm.collect_garbage();
    Ok(JsValue::Undefined)
}

/// Collect again at the next allocation, wherever the VM makes it.
fn arm(ctx: &mut NativeContext<'_>, _: JsValue, _: &[JsValue]) -> Result<JsValue, VmError> {
    ctx.vm.force_gc_before_next_alloc = true;
    Ok(JsValue::Undefined)
}

/// The functions `gc` ([`collect`]) and `arm` ([`arm`]).
pub(super) fn install_gc(vm: &mut Vm) {
    for (name, native) in [("gc", collect as _), ("arm", arm as _)] {
        let function = vm.inner.create_native_function(name, native);
        vm.set_global(name, JsValue::Object(function));
    }
}

#[test]
fn p7_values_held_only_by_the_pattern_survive_collections() {
    let source = "(() => {
        var i = 0, make = [() => ({}), () => ({x: []}), () => ({tag: 'z'})];
        var o = it();
        o.next = function () {
            log.push('next');
            gc();
            var r = i < 3 ? {value: make[i++](), done: false} : {done: true};
            arm();
            return r;
        };
        return o;
    })()";
    let setup = "function f() { log.push('f'); gc(); var o = {tag: 'y'}; arm(); return o }";
    let mut wrong = Vec::new();
    for (body, expected) in forms(
        "[, {x: [y = f()]}, ...[z]]",
        source,
        "gc(); log.push(y.tag, z.tag)",
        "iter,next,next,f,next,next,y,z",
    ) {
        let mut vm = Vm::new();
        install_gc(&mut vm);
        let actual = run_in(&mut vm, &format!("{setup} {body}"));
        if actual != expected {
            wrong.push(format!("{body}\n  {actual}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

// ── B1: what does not change ─────────────────────────────────

/// The instruction names of the innermost listing.
fn ops(source: &str) -> String {
    let text =
        disassemble_script(&compile_script(source, CompileOptions::not_installed()).unwrap());
    let listing = text.rsplit("---\n").next().unwrap_or_default();
    listing
        .lines()
        .filter_map(|line| line.trim().split_once(": ")?.1.split(' ').next())
        .collect::<Vec<_>>()
        .join(" ")
}

/// Pins the instructions of the common declaration patterns (an array of names,
/// object patterns whose first key is constant, a default).
#[test]
fn b1_common_patterns_compile_as_before() {
    let mut wrong = Vec::new();
    for (source, expected) in [
        (
            "(function (c) { let [a, b] = c })",
            "GetLocal GetIterator PushExceptionHandler IteratorNext Pop InitLocal SetLocal Pop IteratorNext Pop InitLocal SetLocal Pop PopExceptionHandler Jump HoldException IteratorCloseThrow EndFinally IteratorClose EndFinally IteratorClose ReturnUndefined",
        ),
        (
            "(function (o) { let {x, y: {z = 1}} = o })",
            "GetLocal Dup GetProp InitLocal SetLocal Pop Dup GetProp Dup GetProp Dup PushUndefined StrictNotEq JumpIfTrue Pop PushI8 InitLocal SetLocal Pop Pop Pop ReturnUndefined",
        ),
        (
            "(function ([a, b]) {})",
            "GetLocal GetIterator PushExceptionHandler IteratorNext Pop SetLocal Pop IteratorNext Pop SetLocal Pop PopExceptionHandler Jump HoldException IteratorCloseThrow EndFinally IteratorClose EndFinally IteratorClose ReturnUndefined",
        ),
        (
            "(function ({x, y: {z = 1}}) {})",
            "GetLocal Dup GetProp SetLocal Pop Dup GetProp Dup GetProp Dup PushUndefined StrictNotEq JumpIfTrue Pop PushI8 SetLocal Pop Pop Pop ReturnUndefined",
        ),
    ] {
        let actual = ops(source);
        if actual != expected {
            wrong.push(format!("{source}\n  {actual}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// ECMA-262 §8.2.1 BoundNames goes through the whole pattern: a name in a nested
/// one is local to the function, not a global.
#[test]
fn a_name_in_a_nested_pattern_is_declared() {
    let levels = crate::error::MAX_NESTING_DEPTH as usize / 2;
    let pattern = format!("{}x{}", "{a:".repeat(levels), "= 0}".repeat(levels));
    let body = move || {
        for declaration in [
            format!("function f(o) {{ let {pattern} = o; return x }}"),
            format!("function f({pattern}) {{ return x }}"),
        ] {
            let source = format!("{declaration} f({{}}) === 0 && typeof x === 'undefined'");
            assert!(super::eval_bool(&source));
        }
    };
    std::thread::Builder::new()
        .stack_size(64 * 1024 * 1024)
        .spawn(body)
        .unwrap()
        .join()
        .unwrap();
}
