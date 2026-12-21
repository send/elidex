//! ECMA-262 §7.4.11 IteratorClose steps 3–7.
use super::eval_string;

fn trace(method: &str, body: &str, expected: &str) {
    let source = format!(
        r"
        var log = [], original = {{}};
        var it = {{
            [Symbol.iterator]() {{ return this; }},
            next() {{ return {{value:undefined, done:false}}; }},
            {method}
        }};
        function fail() {{ throw original; }}
        function run() {{ {body} }}
        try {{ run(); log.push('ok'); }}
        catch (e) {{ log.push(e === original ? 'original' : e.name || e); }}
        log.join(',');"
    );
    assert_eq!(eval_string(&source), expected, "{source}");
}

#[test]
fn close_method_lookup_and_result_are_distinct() {
    for body in [
        "for (let x of it) break;",
        "for (let x of it) return 1;",
        "let [a] = it;",
    ] {
        for method in ["return:null", "return:undefined", "return() { return {}; }"] {
            trace(method, body, "ok");
        }
        for method in [
            "return:1",
            "return:{}",
            "return() {}",
            "return() { return null; }",
        ] {
            trace(method, body, "TypeError");
        }
        trace(
            "get return() { log.push('get'); throw 'lookup'; }",
            body,
            "get,lookup",
        );
        trace(
            "get return() { log.push('get'); return function() { log.push(this === it); return {}; }; }",
            body,
            "get,true,ok",
        );
    }
}

#[test]
fn throw_survives_return_lookup_and_call() {
    for body in [
        "for (let x of it) fail();",
        "let [x = fail()] = it;",
        "Array.from(it, fail);",
    ] {
        trace(
            "get return() { log.push('get'); throw 'lookup'; }",
            body,
            "get,original",
        );
        trace(
            "return() { log.push('call'); throw 'close'; }",
            body,
            "call,original",
        );
        trace(
            "return() { log.push('call'); return 0; }",
            body,
            "call,original",
        );
        trace("return:123", body, "original");
    }
}

#[test]
fn nested_close_preserves_first_error_after_break() {
    trace(
        "return() { log.push('outer'); throw 'second'; }",
        "let inner = { [Symbol.iterator]() { return this; }, next() { return {}; },
                       return() { log.push('inner'); throw original; } };
         outer: for (let a of it) { for (let b of inner) break outer; }",
        "inner,outer,original",
    );
}
