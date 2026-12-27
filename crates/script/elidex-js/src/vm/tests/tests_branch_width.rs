//! Source-controlled branch distances and absolute handler positions.
use super::{eval_bool, eval_string};
use crate::bytecode::{CompiledFunction, Constant, Op};
use crate::compiler::compile_script;
use crate::vm::CompileOptions;

#[test]
fn long_if_arms() {
    let pad = "x;".repeat(8_200);
    assert!(eval_bool(&format!(
        "function f(x) {{ if (x) {{ {pad} return 1; }} else {{ {pad} return 2; }} }}
         f(true) === 1 && f(false) === 2;"
    )));
}

#[test]
fn long_backward_loop() {
    let pad = "x;".repeat(8_200);
    assert!(eval_bool(&format!(
        "function f(x) {{ do {{ {pad} x++; }} while(x < 3); return x; }} f(0) === 3;"
    )));
}

#[test]
fn long_switch_clause_and_no_match() {
    let pad = "x;".repeat(8_200);
    assert!(eval_bool(&format!(
        "function f(x) {{ switch (x) {{ case 0: {pad} return 1; case 1: return 2; }} return 3; }}
         f(0) === 1 && f(1) === 2 && f(2) === 3;"
    )));
}

#[test]
fn long_switch_with_short_clauses() {
    use std::fmt::Write as _;
    let mut clauses = String::new();
    for n in 0..5_000 {
        write!(clauses, "case {n}: return x;").unwrap();
    }
    assert!(eval_bool(&format!(
        "function f(x) {{ switch(x) {{ {clauses} }} return -1; }}
         f(0) === 0 && f(4999) === 4999 && f(5000) === -1;"
    )));
}

#[test]
fn high_catch_and_finally_targets() {
    let pad = "x;".repeat(16_385);
    assert_eq!(
        eval_string(&format!(
            "let log=[];
         function f(x) {{ {pad}
             try {{ if (x) throw x; log.push('try'); }}
             catch(e) {{ log.push(e); if (e === 2) throw 'again'; }}
             finally {{ log.push('fin'); }}
         }}
         f(0); f(1); try {{ f(2); }} catch(e) {{ log.push(e); }} log.join(',');"
        )),
        "try,fin,1,fin,2,fin,again"
    );
}

#[test]
fn generator_return_reaches_high_finally() {
    let pad = "x;".repeat(16_385);
    assert!(eval_bool(&format!(
        "let count=0;
         function* g(x) {{ {pad} try {{ yield 1; }} finally {{ count++; yield 2; }} }}
         let it=g(0), a=it.next(), b=it.return(99), c=it.next();
         a.value === 1 && !a.done && b.value === 2 && !b.done &&
         c.value === 99 && c.done && count === 1;"
    )));
}

#[test]
fn skipped_const_updates() {
    let updates = "x++;".repeat(3_000);
    assert!(eval_bool(&format!(
        "const x=1; if(false) {{ {updates} }} x === 1;"
    )));
}

#[test]
fn nested_return_copies_in_skipped_branch() {
    let mut body = "true;true;true;".to_owned();
    for i in 0..7 {
        let pad = "true;".repeat(2usize.saturating_sub(i));
        body = format!("try {{ {pad} return; }} finally {{ {body} }}");
    }
    assert!(eval_bool(&format!(
        "function f(x) {{ if (x) {{ {body} }} return 42; }} f(false) === 42;"
    )));
}

#[test]
fn nested_scope_entry_finalizers() {
    let opens = "try{}finally{".repeat(10);
    let closes = "}".repeat(10);
    let reads = "x;".repeat(7);
    assert!(eval_bool(&format!(
        "function f(x) {{ {opens} let x=0; {reads} {closes} return x; }} f(42) === 42;"
    )));
}

#[test]
fn repeated_finally_copies_stop_at_statement_budget() {
    let source = format!(
        "function f() {{ {} return; {} }}",
        "try { return; } finally {".repeat(20),
        "}".repeat(20)
    );
    let start = std::time::Instant::now();
    let error = compile_script(&source, CompileOptions::not_installed()).unwrap_err();
    eprintln!("20 nested finalizers: {:?}", start.elapsed());
    assert!(error.is_resource_limit(), "{error}");
    assert!(error.message.contains("16 MiB"), "{error}");
}

fn measure(function: &CompiledFunction) -> (usize, usize, usize) {
    let mut bytes = function.bytecode.len();
    let mut jumps = 0;
    let mut handlers = 0;
    let mut code = function.bytecode.as_slice();
    while let Some((&byte, rest)) = code.split_first() {
        let op = Op::from_byte(byte).unwrap();
        match op {
            Op::Jump
            | Op::JumpIfFalse
            | Op::JumpIfTrue
            | Op::JumpIfNullish
            | Op::JumpIfNotNullish => jumps += 1,
            Op::PushExceptionHandler => handlers += 1,
            _ => {}
        }
        code = &rest[op.operand_size()..];
    }
    for c in &function.constants {
        if let Constant::Function(child) = c {
            let (size, j, h) = measure(child);
            bytes += size;
            jumps += j;
            handlers += h;
        }
    }
    (bytes, jumps, handlers)
}

#[test]
fn ordinary_script_sizes() {
    for (name, source) in [
        ("straight", "function total(x,y){return x+y;} total(1,2);"),
        ("loop", "function sum(a){let s=0; for(let i=0;i<a.length;i++){if(a[i]>0)s+=a[i];} return s;} sum([1,2,3]);"),
        ("handler", "function read(s){try{return JSON.parse(s);}catch(e){return null;}} read('[]');"),
        ("mixed", "function titles(rows){let out=[]; for(const row of rows){if(row.hidden)continue; out.push(row.title ?? '');} return out.join(',');} titles([]);"),
    ] {
        let script = compile_script(source, CompileOptions::not_installed()).unwrap();
        let (bytes, jumps, handlers) = measure(&script.top_level);
        eprintln!("{name}: {bytes} bytes, {jumps} jumps, {handlers} handlers");
        assert!(bytes > 0);
    }
}
