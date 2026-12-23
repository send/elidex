//! GeneratorResumeAbrupt (ECMA-262 §27.8.3.4), ForIn/OfBodyEvaluation
//! (§14.7.5.7) and TryStatement (§14.15.3).

use super::eval_string;

fn exits(body: &str, driver: &str, expected: &str) {
    for step in ["yield 1", "yield* [1]"] {
        let source = format!(
            r"
            var log=[];
            function sequence(name,fail) {{
                return {{
                    [Symbol.iterator]() {{return this}},
                    next() {{return {{done:false,value:1}}}},
                    return() {{log.push(name); if(fail) throw name; return {{}}}}
                }};
            }}
            function* g() {{ {} }}
            var i=g(); i.next();
            {driver}
            log.join(',');
        ",
            body.replace("STEP", step)
        );
        assert_eq!(eval_string(&source), expected, "{source}");
    }
}

#[test]
fn return_closes_enclosing_for_of() {
    exits(
        "for(const x of sequence('close')) {STEP}",
        "log.push(i.return(7).value)",
        "close,7",
    );
}

#[test]
fn return_from_catch_runs_finally() {
    exits(
        "try {throw 1} catch(e){STEP} finally{log.push('fin')}",
        "log.push(i.return(7).value)",
        "fin,7",
    );
}

#[test]
fn return_closes_inside_catch_in_order() {
    exits(
        "try{throw 1}catch(e){for(var x of sequence('close')){STEP}}finally{log.push('fin')}",
        "log.push(i.return(7).value)",
        "close,fin,7",
    );
}

#[test]
fn normal_nested_finally_does_not_resume_outer_return() {
    exits(
        "try{STEP}finally{try{yield 2}finally{yield 3} yield 4}",
        "log.push(i.return(7).value,i.next().value,i.next().value,i.next().value,i.next().done)",
        "2,3,4,7,true",
    );
}

#[test]
fn return_close_failure_unwinds_remaining_loops_as_throw() {
    exits("try{for(var x of sequence('outer',true)){for(var y of sequence('inner',true)){STEP}}}catch(e){log.push('caught-'+e)}finally{log.push('fin')}",
        "log.push(i.return(7).done)", "inner,outer,caught-inner,fin,true");
}

#[test]
fn finally_break_discards_pending_return() {
    exits("out: {try{STEP}finally{break out}} try{log.push('after')}finally{log.push('fin')} return 8",
        "log.push(i.return(7).value)", "after,fin,8");
}

#[test]
fn second_return_replaces_the_first() {
    exits(
        "try{STEP}finally{yield 2;log.push('wrong')}",
        "log.push(i.return(7).value,i.return(8).value)",
        "2,8",
    );
}

#[test]
fn return_during_binding_default_closes_iterator() {
    exits(
        "var xs=sequence('binding'); xs.next=()=>({done:false}); var [x=STEP]=xs;",
        "log.push(i.return(9).value)",
        "binding,9",
    );
}

#[test]
fn nested_completions_survive_collection_while_suspended() {
    let mut vm = super::Vm::new();
    let first = vm
        .eval(
            r"
        function* g(){
            try {yield 0} finally {
                try {
                    try {throw {b:2}} finally {
                        try {throw 0} catch(e) {}
                        yield 3
                    }
                } catch(e) {yield e.b}
            }
        }
        globalThis.it=g(); it.next(); it.return({a:7}).value;
    ",
        )
        .unwrap();
    assert_eq!(first.as_number(), Some(3.0));
    vm.inner.collect_garbage();
    assert_eq!(vm.eval("it.next().value").unwrap().as_number(), Some(2.0));
    vm.inner.collect_garbage();
    assert_eq!(vm.eval("it.next().value.a").unwrap().as_number(), Some(7.0));
}

#[test]
fn async_completion_waits_through_nested_finally() {
    for (exit, expected) in [("return 7", 27.0), ("throw 8", 12.0)] {
        let mut vm = super::Vm::new();
        vm.eval(&format!(
            r"
            globalThis.result=0;
            async function f() {{
                try {{ {exit} }} finally {{
                    try {{ await null }} finally {{ await null; result+=10 }}
                    result+=10;
                }}
            }}
            f().then(v=>result+=v,e=>result-=e);
        "
        ))
        .unwrap();
        assert_eq!(
            vm.eval("result").unwrap().as_number(),
            Some(expected),
            "{exit}"
        );
    }
}

#[test]
fn resumed_throw_has_the_direct_throw_diagnostic() {
    let direct = super::eval("throw 42").unwrap_err();
    let resumed = super::eval("try {throw 42} finally {}").unwrap_err();
    assert_eq!(resumed.message, direct.message);
}
