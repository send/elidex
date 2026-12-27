//! How large a function can be before a branch leaves its 16-bit operand and the
//! compiler panics.  Entering a scope costs bytecode, so this has to be measured
//! before and after a change to it.

use std::panic::{catch_unwind, set_hook, take_hook};

use crate::compiler::compile_script;
use crate::vm::CompileOptions;

/// The message of the panic that compiling `source` ends in, if it does.
fn branch_panic(source: &str) -> Option<String> {
    let hook = take_hook();
    set_hook(Box::new(|_| {}));
    let result =
        catch_unwind(|| compile_script(source, CompileOptions::not_installed()).map(|_| ()));
    set_hook(hook);
    match result {
        Ok(Ok(())) => None,
        Ok(Err(e)) => panic!("rejected, not too large: {e}"),
        Err(payload) => Some(
            payload
                .downcast_ref::<String>()
                .cloned()
                .unwrap_or_else(|| "a panic without a formatted message".to_owned()),
        ),
    }
}

/// The smallest `size` up to `limit` whose source panics, and the message.
fn first_panic(limit: usize, source: impl Fn(usize) -> String) -> Option<(usize, String)> {
    let probe = |size| branch_panic(&source(size));
    if let Some(message) = probe(0) {
        return Some((0, message));
    }
    let mut compiles = 0;
    let mut panics = 1;
    let mut message = loop {
        if let Some(message) = probe(panics) {
            break message;
        }
        if panics == limit {
            return None;
        }
        compiles = panics;
        panics = (panics * 2).min(limit);
    };
    while panics - compiles > 1 {
        let middle = compiles + (panics - compiles) / 2;
        match probe(middle) {
            Some(found) => {
                panics = middle;
                message = found;
            }
            None => compiles = middle,
        }
    }
    Some((panics, message))
}

/// Print a row for each of `copies`, until one panics with nothing in it, and then the
/// smallest source that panics.
fn measure(
    shape: &str,
    copies: std::ops::RangeInclusive<usize>,
    limit: usize,
    source: impl Fn(usize, usize) -> String,
) {
    let mut smallest: Option<(usize, usize, usize)> = None;
    for copies in copies {
        let Some((size, message)) = first_panic(limit, |size| source(copies, size)) else {
            println!("{shape}: copies {copies}, compiles up to size {limit}");
            continue;
        };
        let bytes = source(copies, size).len();
        let before = size.checked_sub(1).map_or("nothing".to_owned(), |size| {
            format!("size {size} ({} bytes)", source(copies, size).len())
        });
        println!(
            "{shape}: copies {copies}, compiles up to {before}, \
             panics at size {size} ({bytes} bytes): {message}"
        );
        if smallest.is_none_or(|(least, ..)| bytes < least) {
            smallest = Some((bytes, copies, size));
        }
        if size == 0 {
            break;
        }
    }
    println!("{shape}: smallest panic (source bytes, copies, size): {smallest:?}");
}

/// Run it by itself, since it replaces the panic hook:
/// `cargo test -p elidex-js scope_entry_branch_limits -- --ignored --nocapture`.
#[test]
#[ignore = "a measurement, not a check"]
fn scope_entry_branch_limits() {
    measure("nested finalizers", 1..=16, 1 << 14, |depth, reads| {
        format!(
            "function f(x){{{}let x=0;{}{}}}",
            "try{}finally{".repeat(depth),
            "x;".repeat(reads),
            "}".repeat(depth)
        )
    });
    measure("exits from a loop", 1..=64, 1 << 14, |breaks, reads| {
        format!(
            "function f(a,c,x){{while(c){{try{{{}}}finally{{let x=0;{}}}}}}}",
            "if(a)break;".repeat(breaks),
            "x;".repeat(reads)
        )
    });
    measure("functions of a block", 1..=1, 1 << 13, |_, functions| {
        let functions: Vec<_> = (0..functions)
            .map(|i| format!("function a{i}(){{}}"))
            .collect();
        format!("function f(c){{if(c){{{}}}}}", functions.concat())
    });
    measure("reads in a clause", 1..=1, 1 << 14, |_, reads| {
        format!(
            "function f(c,x){{switch(c){{case 0:let x=0;{}}}}}",
            "x;".repeat(reads)
        )
    });
}
