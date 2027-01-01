//! The order of a page callback's exception, its microtasks and what the engine
//! does next (Web IDL §3.12 "invoke a callback function": the callback, the
//! conversion of its result, "clean up after running script", then the
//! report). The lines of the console stand-in and the marks of the script are
//! read from one list.

use std::time::{Duration, Instant};

use super::super::Vm;

#[cfg(feature = "engine")]
mod listeners;
#[cfg(feature = "engine")]
mod records;
#[cfg(feature = "engine")]
mod rejection;
mod script;

/// Run `script` with `mark(text)` defined, and forget what it marked.
fn set_up(vm: &mut Vm, script: &str) {
    vm.inner.install_console_mark();
    vm.eval(script).expect("setup");
    vm.inner.take_console_lines();
}

/// Without `engine` too: the timers exist in both configurations.
#[test]
fn the_microtasks_of_a_timer_callback_run_before_its_exception_is_reported() {
    let mut vm = Vm::new();
    set_up(
        &mut vm,
        "globalThis.id = setTimeout(() => { \
             queueMicrotask(() => mark('micro')); \
             throw new Error('boom'); }, 0); \
         setTimeout(() => mark('next'), 0);",
    );
    let results = vm
        .inner
        .drain_timers(Instant::now() + Duration::from_secs(1));
    assert_eq!(results[0], Err("Uncaught Error: boom".to_owned()));
    vm.eval("mark('id' + id)").unwrap();
    let lines = vm.inner.take_console_lines();
    let id = lines[3].strip_prefix("id").expect("the timer's id");
    assert_eq!(
        lines[..3],
        [
            "micro".to_owned(),
            format!("timer callback {id} threw: Uncaught Error: boom"),
            "next".to_owned(),
        ]
    );
}

/// The thrown object is held by nothing but the pending report while the
/// microtasks collect and allocate: the VM's register for the exception under
/// way has the `0` by then.
#[test]
fn a_thrown_object_survives_a_collection_in_the_microtasks_before_the_report() {
    let mut vm = Vm::new();
    let collect = vm.inner.create_native_function("collect", |ctx, _, _| {
        ctx.vm.collect_garbage();
        Ok(super::super::value::JsValue::Undefined)
    });
    vm.set_global("collect", super::super::value::JsValue::Object(collect));
    set_up(
        &mut vm,
        "setTimeout(() => { \
             queueMicrotask(() => { \
                 try { throw 0; } catch (e) {} \
                 collect(); \
                 globalThis.junk = []; \
                 for (let i = 0; i < 64; i++) junk.push({ name: 'junk', message: 'junk' }); }); \
             throw { name: 'Kept', message: 'value' }; }, 0);",
    );
    let results = vm
        .inner
        .drain_timers(Instant::now() + Duration::from_secs(1));
    assert_eq!(results, [Err("Uncaught Kept: value".to_owned())]);
}

/// HTML *run a classic script*: *clean up after running script* also follows a
/// script that does not parse, so a pending microtask runs then.
#[test]
fn a_script_that_does_not_parse_is_followed_by_a_microtask_checkpoint() {
    let mut vm = Vm::new();
    set_up(&mut vm, "0");
    let pending = crate::compiler::compile_script(
        "queueMicrotask(() => mark('micro'))",
        crate::vm::CompileOptions::not_installed(),
    )
    .unwrap();
    // `run_script` performs no checkpoint.
    vm.run_script(pending).unwrap();
    assert!(vm.inner.take_console_lines().is_empty());
    vm.eval("let let").unwrap_err();
    assert_eq!(vm.inner.take_console_lines(), ["micro"]);
}

#[cfg(feature = "engine")]
#[test]
fn script_element_reports_once_before_the_microtask_checkpoint() {
    use elidex_script_element::ScriptHost;
    let mut vm = Vm::new();
    set_up(&mut vm, "");
    vm.inner.run_classic(elidex_script_element::ClassicScript {
        source: "queueMicrotask(() => mark('micro')); throw new Error('boom')",
        muted_errors: false,
    });
    let lines = vm.inner.take_console_lines();
    assert_eq!(lines, ["[JS Script Error] Uncaught Error: boom", "micro"]);
}
