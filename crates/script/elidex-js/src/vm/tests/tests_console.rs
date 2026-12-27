//! The `console` namespace (Console Standard §1 and §2).
//!
//! The printed output routes through `eprintln!` in the VM; the shape
//! tests here verify that the globals are wired (return shape, method
//! identity, invocation) without asserting on stderr.  The capture tests
//! assert on the bounded per-VM tee buffer behind
//! [`Vm::console_messages`] (the S5-6 B26 test-oracle accessor).

use super::super::natives_console::{CONSOLE_CAPTURE_LIMIT, CONSOLE_CAPTURE_MSG_BYTES};
use super::super::value::JsValue;
use super::super::Vm;
use super::{eval_bool, eval_number, eval_string};

// ─── Method shape ────────────────────────────────────────────────────────

#[test]
fn console_is_object() {
    assert_eq!(eval_string("typeof console;"), "object");
}

/// The operations of the IDL (§1), as `webref idl console console` prints them.
const IDL_OPERATIONS: &str = "assert clear debug error info log table trace warn dir dirxml \
     count countReset group groupCollapsed groupEnd time timeLog timeEnd";

/// Every operation is an own property, writable, enumerable and configurable (Web
/// IDL §3.7.7 step 1.4), of `length` 0. Nothing else has a string key.
#[test]
fn console_has_the_operations_of_the_idl() {
    let mut vm = Vm::new();
    vm.eval(
        "var names = Object.getOwnPropertyNames(console);
         var shape = names.filter(n => {
             let d = Object.getOwnPropertyDescriptor(console, n);
             return !(typeof d.value === 'function' && d.writable && d.enumerable
                 && d.configurable && d.value.length === 0 && d.value.name === n);
         }).join(' ');",
    )
    .unwrap();
    assert_eq!(js_string(&mut vm, "names.join(' ')"), IDL_OPERATIONS);
    assert_eq!(js_string(&mut vm, "shape"), "");
}

/// §1: the prototype is an empty object made from %Object.prototype%.
#[test]
fn console_prototype_is_an_empty_object() {
    assert!(eval_bool(
        "let p = Object.getPrototypeOf(console);
         p !== null && p !== Object.prototype && Object.getOwnPropertyNames(p).length === 0
             && Object.getOwnPropertySymbols(p).length === 0
             && Object.getPrototypeOf(p) === Object.prototype;"
    ));
    // Web IDL §3.13.1: the class string is the identifier of the namespace.
    assert_eq!(eval_string("String(console);"), "[object console]");
}

// ─── Invocation returns undefined ────────────────────────────────────────

#[test]
fn console_methods_return_undefined() {
    for name in IDL_OPERATIONS.split_whitespace() {
        assert_eq!(
            eval_string(&format!("typeof console.{name}('hello');")),
            "undefined",
            "console.{name} should return undefined",
        );
    }
}

// ─── Variadic invocation ─────────────────────────────────────────────────

#[test]
fn console_log_accepts_variadic_args() {
    // Doesn't throw and returns undefined.
    assert_eq!(
        eval_string("typeof console.log(1, 2, 3, {a: 1}, [1,2]);"),
        "undefined",
    );
}

#[test]
fn console_log_zero_args() {
    // No args: still returns undefined without throwing.
    assert_eq!(eval_string("typeof console.log();"), "undefined");
}

// ─── console method identity ─────────────────────────────────────────────

#[test]
fn console_method_identity_is_stable() {
    // Successive reads of `console.log` return the same function value.
    assert!(eval_bool("console.log === console.log;"));
}

#[test]
fn console_methods_have_name_property() {
    assert_eq!(eval_string("console.log.name;"), "log");
    assert_eq!(eval_string("console.info.name;"), "info");
    assert_eq!(eval_string("console.trace.name;"), "trace");
}

// ─── Composition inside user code ────────────────────────────────────────

#[test]
fn console_log_inside_function_body() {
    // Exercise the call-frame path: `f()` invokes console.log.
    assert_eq!(
        eval_number("function f() { console.log('ok'); return 42; } f();"),
        42.0
    );
}

// ─── Capture buffer (B26 test-oracle accessor) ───────────────────────────

#[test]
fn console_messages_captures_log_in_order() {
    let mut vm = Vm::new();
    vm.eval("console.log('hello', 42); console.warn('careful'); console.error('boom');")
        .unwrap();
    assert_eq!(
        vm.console_messages(),
        vec![
            ("log".to_string(), "hello 42".to_string()),
            ("warn".to_string(), "careful".to_string()),
            ("error".to_string(), "boom".to_string()),
        ]
    );
}

#[test]
fn console_messages_persist_across_evals() {
    let mut vm = Vm::new();
    vm.eval("console.log('first');").unwrap();
    vm.eval("console.log('second');").unwrap();
    let msgs = vm.console_messages();
    assert_eq!(msgs.len(), 2);
    assert_eq!(msgs[0].1, "first");
    assert_eq!(msgs[1].1, "second");
}

#[test]
fn console_messages_survive_unbind_for_post_bracket_reads() {
    // The B26 oracle's read pattern: the shell/test reads the buffer AFTER
    // the batch bracket closes (unbind is a per-TURN boundary under the
    // batch-bind model, not a navigation) — so the capture deliberately
    // survives `Vm::unbind`, like the S5-6a `pending_*` drain queues and
    // unlike the cross-DOM identity caches unbind clears.  See the
    // `console_capture` field doc.
    let mut vm = Vm::new();
    vm.eval("console.log('inside the bracket');").unwrap();
    vm.unbind();
    let msgs = vm.console_messages();
    assert_eq!(msgs.len(), 1, "capture must survive the bracket close");
    assert_eq!(msgs[0].1, "inside the bracket");
}

#[test]
fn console_capture_is_bounded_dropping_oldest() {
    let mut vm = Vm::new();
    let n = CONSOLE_CAPTURE_LIMIT + 5;
    vm.eval(&format!(
        "for (var i = 0; i < {n}; i++) {{ console.log('m' + i); }}"
    ))
    .unwrap();
    let msgs = vm.console_messages();
    assert_eq!(msgs.len(), CONSOLE_CAPTURE_LIMIT, "bound respected");
    // Oldest entries dropped: the buffer starts at m5 and ends at the last.
    assert_eq!(msgs[0].1, "m5");
    assert_eq!(msgs[msgs.len() - 1].1, format!("m{}", n - 1));
}

/// Regression (Codex PR#453 R9): the always-on capture oracle bounds each
/// entry by BYTES, not just count — a page logging a multi-MB value cannot
/// retain it. The full text still went to `eprintln!`; only the retained copy
/// is truncated.
#[test]
fn console_capture_truncates_oversized_messages() {
    let mut vm = Vm::new();
    let huge = CONSOLE_CAPTURE_MSG_BYTES * 4;
    vm.eval(&format!("console.log('x'.repeat({huge}));"))
        .unwrap();
    let msgs = vm.console_messages();
    assert_eq!(msgs.len(), 1);
    let captured = &msgs[0].1;
    assert!(
        captured.len() < huge,
        "oversized message must be truncated, kept {} of {huge} bytes",
        captured.len()
    );
    assert!(
        captured.len() <= CONSOLE_CAPTURE_MSG_BYTES + 64,
        "retained bytes must be bounded by the per-message cap (+ marker), got {}",
        captured.len()
    );
    assert!(
        captured.contains("bytes truncated"),
        "carries a truncation marker"
    );
    // A small message is retained verbatim (no truncation marker).
    vm.eval("console.log('small');").unwrap();
    let msgs = vm.console_messages();
    assert_eq!(msgs[msgs.len() - 1].1, "small");
}

// ─── The algorithms ──────────────────────────────────────────────────────

fn js_string(vm: &mut Vm, source: &str) -> String {
    match vm.eval(source).unwrap() {
        JsValue::String(id) => vm.inner.strings.get_utf8(id),
        other => panic!("expected a string, got {other:?}"),
    }
}

/// What `source` prints, as `level|message` lines.
fn printed(source: &str) -> Vec<String> {
    let mut vm = Vm::new();
    vm.eval(source).unwrap();
    lines(&vm)
}

fn lines(vm: &Vm) -> Vec<String> {
    vm.console_messages()
        .into_iter()
        .map(|(level, message)| format!("{level}|{message}"))
        .collect()
}

/// §1.1.1. The message goes before the data, or in front of a String that comes first.
#[test]
fn assert_prints_only_when_the_condition_is_false() {
    assert_eq!(
        printed(
            "console.assert(true, 'no'); console.assert({}, 'no'); console.assert();
             console.assert(false, 'why', 1); console.assert(0, 7, 'x');
             console.assert(false, 'a %d', '3px');"
        ),
        [
            "assert|Assertion failed",
            "assert|Assertion failed: why 1",
            "assert|Assertion failed 7 x",
            "assert|Assertion failed: a 3",
        ]
    );
}

/// §2.1 step 1: Logger prints nothing for an empty list.
#[test]
fn logging_without_arguments_prints_nothing() {
    assert!(printed(
        "for (let n of ['log', 'debug', 'error', 'info', 'warn', 'dirxml', 'table']) console[n]();"
    )
    .is_empty());
}

/// §1.1.7: the fallback logs the argument with a logLevel of "log".
#[test]
fn table_logs_its_argument_at_level_log() {
    assert_eq!(
        printed("console.table([1]); console.log([1]);"),
        ["log|1", "log|1"]
    );
}

/// §2.2 Formatter.
#[test]
fn format_specifiers_convert_their_arguments() {
    assert_eq!(
        printed(
            "console.log('%s-%d-%i-%f|', 'a', '42px', 3.9, '1.5e1x', 'left', 1);
             console.log('%s %d %i %f', Symbol('s'), Symbol(), Symbol(), Symbol());
             console.log('%o %O', 'o', 5);
             console.log('%cred%c.', 'color: red', '');
             console.log('100%', 1); console.log('%s'); console.log(1, '%s', 2);
             console.log('%x %s', 'y');"
        ),
        [
            "log|a-42-3-15| left 1",
            "log|Symbol(s) NaN NaN NaN",
            "log|o 5",
            "log|red.",
            "log|100% 1",
            "log|%s",
            "log|1 %s 2",
            "log|%x y",
        ]
    );
}

/// §2.2 step 8 formats the result again, from the left: a specifier that comes with
/// an inserted text, or is completed by one, takes the next argument.
#[test]
fn inserted_text_is_searched_for_specifiers_again() {
    assert_eq!(
        printed(
            "console.log('%s %s', '%s', 'a', 'b'); console.log('%%s', 'd', '7px');
             console.log('é%s', 'è%s', 'x');"
        ),
        ["log|a b", "log|7", "log|éèx"]
    );
}

/// §2.2 step 6.1 calls %String%, whose exception reaches the script. Nothing is printed.
#[test]
fn an_exception_in_a_conversion_propagates() {
    let mut vm = Vm::new();
    vm.eval(
        "var bad = { toString() { throw new RangeError('mine'); } };
         function thrown(f) { try { f(); return 'nothing'; } catch (e) { return e.name; } }",
    )
    .unwrap();
    for call in [
        "console.log('%s', bad)",
        "console.group('%d', bad)",
        "console.count(bad)",
        "console.countReset(bad)",
        "console.time(bad)",
        "console.timeLog(bad)",
        "console.timeEnd(bad)",
        "console.table([], [bad])",
    ] {
        assert_eq!(
            js_string(&mut vm, &format!("thrown(() => {call})")),
            "RangeError"
        );
    }
    for call in [
        "console.count(Symbol())",
        "console.table([], 1)",
        "console.table([], {})",
        "console.table([], 'ab')",
        "console.dir({}, 1)",
    ] {
        assert_eq!(
            js_string(&mut vm, &format!("thrown(() => {call})")),
            "TypeError"
        );
    }
    vm.eval(
        "console.dir(1, null); console.dir(2, undefined); console.dir(3, {}); console.log('end');",
    )
    .unwrap();
    // The group that threw was not opened.
    assert_eq!(lines(&vm), ["dir|1", "dir|2", "dir|3", "log|end"]);
}

/// §1.2. The label is a DOMString whose default is "default".
#[test]
fn count_keeps_a_number_per_label() {
    assert_eq!(
        printed(
            "console.count(); console.count(undefined); console.count('default');
             console.count(null); console.count('%s'); console.countReset(); console.count();
             console.countReset('none');"
        ),
        [
            "count|default: 1",
            "count|default: 2",
            "count|default: 3",
            "count|null: 1",
            "count|%s: 1",
            "count|default: 1",
            "countReset|Count for 'none' does not exist",
        ]
    );
}

/// §1.3. A group's label is printed in its parent, and `clear` empties the stack.
#[test]
fn groups_indent_what_is_printed_in_them() {
    assert_eq!(
        printed(
            "console.group('a %s', 'b'); console.log(1); console.groupCollapsed(); console.warn(2);
             console.groupEnd(); console.log(3); console.groupEnd(); console.groupEnd();
             console.log(4); console.group('c'); console.group('d'); console.clear();
             console.log(5);"
        ),
        [
            "group|a b",
            "log|  1",
            "groupCollapsed|  console.groupCollapsed",
            "warn|    2",
            "log|  3",
            "log|4",
            "group|c",
            "group|  d",
            "log|5",
        ]
    );
}

/// §1.4. `timeLog` keeps the timer and passes its data to Printer unformatted;
/// `timeEnd` removes it.
#[test]
fn timers_print_the_time_since_they_started() {
    let printed = printed(
        "console.time('t'); console.time('t'); console.timeLog('t', '%s', 1);
         console.timeEnd('t'); console.timeEnd('t'); console.timeLog();",
    );
    let duration = |line: &str, start: &str, end: &str| {
        let ms = line
            .strip_prefix(start)
            .and_then(|rest| rest.strip_suffix(end))
            .unwrap_or_else(|| panic!("{line}"));
        assert!(ms.parse::<f64>().unwrap() >= 0.0, "{line}");
    };
    assert_eq!(printed.len(), 5, "{printed:?}");
    assert_eq!(printed[0], "time|Timer 't' already exists");
    duration(&printed[1], "timeLog|t: ", " ms %s 1");
    duration(&printed[2], "timeEnd|t: ", " ms");
    assert_eq!(printed[3], "timeEnd|Timer 't' does not exist");
    assert_eq!(printed[4], "timeLog|Timer 'default' does not exist");
}

/// The counts, groups and timers belong to the namespace object, and each realm has
/// its own.
#[test]
fn another_vm_has_its_own_console_state() {
    let (mut one, mut other) = (Vm::new(), Vm::new());
    one.eval("console.count('x'); console.group('g');").unwrap();
    other.eval("console.count('x'); console.log(1);").unwrap();
    assert_eq!(lines(&other), ["count|x: 1", "log|1"]);
}
