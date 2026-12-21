//! X1 — ECMA-262 §§14.7, 14.13 and 14.15. Abrupt exits cross only the
//! handlers, finalizers and iterator records between the site and the target.
use super::{eval_string, Vm};
use crate::vm::value::JsValue;

const PRELUDE: &str = r"
    var visits = 0, log = [];
    function tick() { if (++visits > 50) throw 'limit'; }
    function seq(name, fail) {
        var i = 0;
        return {
            [Symbol.iterator]() { return this; },
            next() { return {value: ++i, done:i > 2}; },
            return() { log.push(name); if (fail) throw 'B'; return {}; }
        };
    }
";

// Each case runs both synchronously and with suspension at loop and finally entries.
fn trace(body: &str, expected: &str) {
    for generator in [false, true] {
        let (star, source, drive) = if generator {
            ("*", body.replace("tick();", "tick(); yield 0;").replace("finally {", "finally { yield 0;"),
             "var g = run(); for (var n = 0; n < 50; n++) { tick(); var r = g.next(); if (r.done) return r.value; } throw 'limit';")
        } else {
            ("", body.to_owned(), "return run();")
        };
        let script = format!(
            "{PRELUDE}
            function{star} run() {{ {source} }}
            function drive() {{ {drive} }}
            try {{ var answer = drive(); if (answer !== undefined) log.push(answer); }}
            catch (e) {{ log.push('throw-' + e); }}
            visits > 50 ? 'guard' : log.join(',');"
        );
        assert_eq!(eval_string(&script), expected, "{script}");
    }
}

#[test]
fn continue_and_break_discard_only_the_handlers_they_exit() {
    for jump in ["continue", "break"] {
        trace(&format!("var i=0; while(i++ < 2) {{ tick(); try {{ {jump}; }} catch(e) {{ return 'wrong'; }} }} throw 1;"), "throw-1");
    }
    trace(
        "try { while (true) { tick(); break; } log.push('after'); } finally { log.push('fin'); }",
        "after,fin",
    );
    trace(
        "while (true) { tick(); try { break; } finally { log.push('fin'); } }",
        "fin",
    );
    for (cleanup, expected) in [("", "7"), ("finally { log.push('fin'); }", "fin,7")] {
        trace(&format!("try {{ while (true) {{ tick(); try {{ throw 0; }} catch(e) {{ break; }} {cleanup} }} throw 7; }} catch(e) {{ log.push(e); }}"), expected);
    }
}

#[test]
fn nested_loop_targets_keep_the_right_operand_and_close_inside_out() {
    for outer in ["of seq('outer')", "in {1:1,2:2}"] {
        for inner in ["of seq('inner')", "in {1:1,2:2}"] {
            for jump in ["break", "continue outer", "break outer", "break L"] {
                let body = format!("outer: for (var x {outer}) {{ tick(); log.push(x); L: {{ for (var y {inner}) {{ tick(); {jump}; }} }} }}");
                let mut expected = vec!["1"];
                let close_inner = inner.starts_with("of");
                if close_inner {
                    expected.push("inner");
                }
                if jump == "break outer" {
                    if outer.starts_with("of") {
                        expected.push("outer");
                    }
                } else {
                    expected.push("2");
                    if close_inner {
                        expected.push("inner");
                    }
                }
                trace(&body, &expected.join(","));
            }
        }
    }
    trace("L: { for (var x of seq('outer')) { tick(); for (var y of seq('inner',true)) { tick(); break L; } } }", "inner,outer,throw-B");
    trace(
        "L: for (var x of seq('outer')) { tick(); log.push(x); continue L; }",
        "1,2",
    );
}

#[test]
fn labels_consume_only_matching_breaks() {
    trace("function unused(){ L: { break L; } } L: { break L; } L: { for (var x of seq('close')) { tick(); break L; } log.push('no'); } log.push('yes');", "close,yes");
    trace(
        "L: { switch(1) {case 1: break;} log.push('switch'); break L; }",
        "switch",
    );
    trace(
        "try { L: { break L; } log.push('body'); } finally { log.push('fin'); } throw 1;",
        "body,fin,throw-1",
    );
    trace(
        "L: try { break L; } finally { log.push('fin'); } throw 2;",
        "fin,throw-2",
    );
}

#[test]
fn close_order_depends_on_nesting_and_not_jump_kind() {
    for jump in ["break outer", "continue outer", "return"] {
        let head = "outer: for (var i=0;i<1;i++) { tick();";
        trace(&format!("{head} try {{ for (var x of seq('close')) {{ tick(); {jump}; }} }} finally {{ log.push('fin'); }} }}"), "close,fin");
        trace(&format!("{head} for (var x of seq('close')) {{ tick(); try {{ {jump}; }} finally {{ log.push('fin'); }} }} }}"), "fin,close");
        trace(&format!("{head} try {{ for (var x of seq('close',true)) {{ tick(); {jump}; }} }} catch(e) {{ log.push(e); }} }}"), "close,B");
    }
    trace(
        "for (var x of seq('close',true)) { tick(); throw 'A'; }",
        "close,throw-A",
    );
    trace(
        "for (var x of seq('close')) { tick(); throw 'A'; }",
        "close,throw-A",
    );
}

#[test]
fn finalizer_jumps_discard_saved_operands_and_preserve_outer_patches() {
    for abrupt in [
        "throw 1;",
        "return 7;",
        "for(var y of [0]) { tick(); return 7; }",
        "try { throw 0; } catch(e) { throw 2; }",
    ] {
        for (jump, expected) in [("continue outer", "1,2"), ("break outer", "1")] {
            trace(&format!("outer: for (var x of [1,2]) {{ tick(); log.push(x); try {{ {abrupt} }} finally {{ {jump}; }} log.push('never'); if(x) break; continue; }}"),expected);
        }
    }
    trace(
        "try { return 1; } finally { L: { try { return 2; } finally { break L; } } }",
        "1",
    );
    trace("for (var x of [1,2]) { tick(); log.push(x); try { throw 0; } catch { throw 2; } finally { continue; } }", "1,2");
}

#[test]
fn suspended_cleanup_resumes_and_replaces_or_propagates_a_throw() {
    for (fail, jump, resume, expected) in [
        (false, "continue;", "g.next()", "1,close,2,close"),
        (false, "continue;", "g.throw('E')", "1,close,E,2,close,E"),
        (true, "", "g.next()", "1,close,B,2,close,B"),
        (true, "continue;", "g.next()", "1,close,2,close"),
    ] {
        let script = format!(
            "{PRELUDE}
          function* run() {{
            for (var x of [1,2]) {{
              tick(); log.push(x);
              try {{ try {{ for (var y of seq('close',{fail})) {{ tick(); return 7; }} }}
                     finally {{ yield 0; {jump} }} }}
              catch(e) {{ log.push(e); }}
            }}
          }}
          var g=run(), r=g.next();
          for (var n=0; !r.done && n<50; n++) {{ tick(); r={resume}; }}
          visits > 50 || !r.done ? 'guard' : log.join(',');"
        );
        assert_eq!(eval_string(&script), expected, "{script}");
    }
}

#[test]
fn async_cleanup_resumes_inside_the_outer_iterator() {
    for (promise, expected) in [
        ("Promise.resolve(0)", "1,2"),
        ("Promise.reject('E')", "1,E,2,E"),
    ] {
        let mut vm = Vm::new();
        vm.eval(&format!(
            "{PRELUDE}
            globalThis.answer='pending';
            async function run() {{
                for(var x of [1,2]) {{
                    tick(); log.push(x);
                    try {{ try {{ for(var y of [0]) {{ tick(); return 7; }} }}
                          finally {{ await {promise}; continue; }} }}
                    catch(e) {{ log.push(e); }}
                }}
                answer = visits > 50 ? 'guard' : log.join(',');
            }}
            run();"
        ))
        .unwrap();
        let JsValue::String(id) = vm.eval("answer").unwrap() else {
            panic!("missing result");
        };
        assert_eq!(vm.get_string(id), expected);
    }
}

#[test]
fn close_and_step_throw_controls() {
    trace(
        "var it=seq('close'); it.next=function(){throw 'A';}; for(var x of it) { tick(); }",
        "throw-A",
    );
    trace(
        "var it=seq('close'); delete it.return; for(var x of it) { tick(); throw 'A'; }",
        "throw-A",
    );
    trace("var it=seq('close'); it.return=function(){return 1;}; for(var x of it) { tick(); throw 'A'; }", "throw-A");
    trace("var it=seq('close'); it.return=function(){return 1;}; try { for(var x of it) { tick(); break; } log.push('after'); } catch(e) { log.push(e.name); }", "TypeError");
    trace("var it=seq('outer'); it.return=function(){log.push('outer'); throw 'C';}; L: { for(var x of it) { tick(); for(var y of seq('inner',true)) { tick(); break L; } } }", "inner,outer,throw-B");
    trace(
        "const x=1; try { for (x of seq('close',true)) { tick(); } } catch(e) { log.push(e.name); }",
        "close,TypeError",
    );
    trace("for(var x of seq('close',true)) { tick(); continue; }", "");
}

#[test]
fn ordinary_continue_targets_ignore_switches_and_labels() {
    trace("var i=0; do { tick(); i++; switch(i){ case 1: continue; default: break; } log.push(i); } while(i<2);", "2");
    trace("outer: for(var i=0;i<2;i++) { tick(); switch(i) {case 0: continue outer; default: break;} log.push(i); }", "1");
}

// A for-of in the finalizer must not leave an internal record above 42.
#[test]
fn finally_break_keeps_return_value_above_iterator_record() {
    assert_eq!(
        eval_string(&format!(
            "{PRELUDE}
        function f() {{
            try {{ return 42; }}
            finally {{ for (var x of [1]) {{ tick(); break; }} }}
        }}
        var r = f();
        [r === 42, typeof r, Object.getPrototypeOf(r) === null, visits].join(',');"
        )),
        "true,number,false,1"
    );
}

#[test]
fn labelled_continue_advances_outer_record_not_inner_record() {
    assert_eq!(
        eval_string(&format!(
            "{PRELUDE}
        outer: for (var x of [1,2]) {{
            tick(); log.push(x);
            if (x === 1) for (var y of [8,9]) {{ tick(); continue outer; }}
        }}
        visits > 50 ? 'guard' : log.join();"
        )),
        "1,2"
    );
}

#[test]
fn label_chain_continue_keeps_the_outer_iterator_open() {
    trace(
        "A: B: for (var x of seq('outer')) { tick(); for (var y of seq('inner')) { tick(); log.push(x); continue A; } }",
        "1,inner,2,inner",
    );
}
