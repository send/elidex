//! ECMA-262 BindingInitialization for ArrayBindingPattern.
use super::eval_string;

fn trace(body: &str, expected: &str) {
    let source = format!(
        r"
        var log = [];
        function seq(name, step) {{
            var i = 0;
            return {{
                [Symbol.iterator]() {{ return this; }},
                next() {{ log.push(name + ++i); return step(i); }},
                return() {{ log.push(name + 'R'); return {{}}; }}
            }};
        }}
        function live(i) {{ return {{value:i}}; }}
        function end() {{ return {{done:true}}; }}
        function fail() {{ throw 'binding'; }}
        function run() {{ {body} }}
        try {{ run(); }} catch (e) {{ log.push('caught-' + e); }}
        log.join(',');"
    );
    assert_eq!(eval_string(&source), expected, "{source}");
}

#[test]
fn early_completion_closes_even_empty_patterns() {
    trace("let [] = seq('a', live);", "aR");
    trace("const [, x] = seq('a', live); log.push(x);", "a1,a2,aR,2");
    trace("let [x] = seq('a', end);", "a1");
}

#[test]
fn exhausted_record_skips_later_steps_and_rest() {
    trace(
        "let [a, , b = 9, ...r] = seq('a', end); log.push(b, r.length);",
        "a1,9,0",
    );
    trace("let [a = fail()] = seq('a', end);", "a1,caught-binding");
    trace(
        "let [a, ...r] = seq('a', i => i < 3 ? live(i) : end()); log.push(r[0]);",
        "a1,a2,a3,2",
    );
}

#[test]
fn failed_step_is_not_closed() {
    for step in [
        "throw 'step';",
        "return {get done() { throw 'step'; }};",
        "return {get value() { throw 'step'; }};",
    ] {
        trace(
            &format!("let [x] = seq('a', function() {{ {step} }});"),
            "a1,caught-step",
        );
    }
}

#[test]
fn default_throw_survives_nested_catch_in_return() {
    trace(
        "let it = seq('a', () => ({}));
         it.return = function() { try { throw 'other'; } catch (e) { log.push(e); } return {}; };
         let [x = fail()] = it;",
        "a1,other,caught-binding",
    );
}

#[test]
fn nested_binding_closes_inner_first() {
    trace(
        "let [[x = fail()]] = seq('a', () => ({value:seq('b', () => ({}))}));",
        "a1,b1,bR,aR,caught-binding",
    );
    trace(
        "for (const [x = fail()] of seq('a', () => ({value:seq('b', () => ({}))}))) { break; }",
        "a1,b1,bR,aR,caught-binding",
    );
}

#[test]
fn normal_close_error_is_not_retried() {
    trace(
        "let it = seq('a', live);
         it.return = function() { log.push('close'); throw 'return'; };
         let [x] = it;",
        "a1,close,caught-return",
    );
}

#[test]
fn early_close_finishes_generator_once() {
    trace(
        "function* g() { try { yield 1; yield 2; } finally { log.push('finally'); } }
         let it = g();
         let [a] = it;
         log.push(a, it.next().done);",
        "finally,1,true",
    );
}

#[test]
fn nullish_return_is_absent_on_empty_and_short_bindings() {
    for method in ["null", "undefined"] {
        for (pattern, expected) in [("[]", ""), ("[x]", "a1")] {
            trace(
                &format!("let it=seq('a',live);it.return={method};let {pattern}=it;"),
                expected,
            );
        }
    }
}
