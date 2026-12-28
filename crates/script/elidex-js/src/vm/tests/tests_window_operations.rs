//! `atob` and `btoa` (HTML §8.3), and the Window operations whose steps end
//! without an effect here.

#![cfg(feature = "engine")]

use super::super::test_helpers::with_page;
use super::super::Vm;
use super::assert_eval_string;
use super::tests_worker::{with_service_worker_vm, with_worker_vm, WORKER_URL};

const ERROR_OF: &str = "globalThis.errorOf = (f) => {
    try { f(); return 'none'; }
    catch (e) { return (e instanceof DOMException) + ' ' + e.name; } };";

#[test]
fn base64_methods_in_every_global() {
    let check = |vm: &mut Vm| {
        vm.eval(ERROR_OF).unwrap();
        for (source, expected) in [
            // One code unit for each byte, both ways.
            (
                "let all = ''; for (let i = 0; i < 256; i++) all += String.fromCharCode(i);
                 [atob(btoa(all)) === all, btoa(all).length].join()",
                "true,344",
            ),
            ("btoa('\\xFB\\xFF')", "+/8="),
            ("[btoa(''), atob('')].join()", ","),
            ("atob(' YW\\nJj ')", "abc"),
            // `DOMString data`: converted like any other.
            ("[btoa(null), btoa(12), atob({ toString: () => 'YQ' })].join()", "bnVsbA==,MTI=,a"),
            // A null byte and a character above U+00FF, a lone surrogate too.
            ("[atob('AA==').length, atob('AA==').charCodeAt(0)].join()", "1,0"),
            (
                "['\\u0100', '\\uD800', '\\u{1F600}'].map((s) => errorOf(() => btoa(s))).join()",
                "true InvalidCharacterError,true InvalidCharacterError,true InvalidCharacterError",
            ),
            (
                "['YWJjZ', 'YQ=', '-_-_', '\\u0161'].map((s) => errorOf(() => atob(s))).join()",
                "true InvalidCharacterError,true InvalidCharacterError,\
                 true InvalidCharacterError,true InvalidCharacterError",
            ),
            (
                "[errorOf(() => atob()), errorOf(() => btoa())].join()",
                "false TypeError,false TypeError",
            ),
            (
                "(() => { const own = new Error('x');
                   try { atob({ toString() { throw own; } }); } catch (e) { return String(e === own); } })()",
                "true",
            ),
        ] {
            assert_eval_string(vm, source, expected);
        }
    };
    check(&mut Vm::new());
    with_worker_vm("", WORKER_URL, true, check);
    with_service_worker_vm(check);
}

/// CSSOM View "Extensions to the Window Interface": `moveTo`, `moveBy`,
/// `resizeTo` and `resizeBy` return at step 1, after Web IDL has converted both
/// arguments. The client window's attributes keep the host's values.
#[test]
fn moving_and_resizing_convert_their_arguments_and_return() {
    let mut vm = Vm::new();
    vm.eval(ERROR_OF).unwrap();
    assert_eval_string(
        &mut vm,
        "[moveTo, moveBy, resizeTo, resizeBy].map((operation) => {
            const log = [];
            const value = (name) => ({ valueOf() { log.push(name); return 1; } });
            const result = operation(value('a'), value('b'));
            return [result, log.join(''), errorOf(() => operation(1)),
                errorOf(() => operation(1, Symbol()))].join();
        }).join(' ')",
        ",ab,false TypeError,false TypeError ,ab,false TypeError,false TypeError \
         ,ab,false TypeError,false TypeError ,ab,false TypeError,false TypeError",
    );
    vm.set_window_geometry(elidex_script_session::WindowGeometry {
        x: 10.0,
        y: 20.0,
        outer_width: 900.0,
        outer_height: 700.0,
        ..Default::default()
    });
    assert_eval_string(
        &mut vm,
        "moveTo(1, 2); moveBy(3, 4); resizeTo(300, 200); resizeBy(5, 6);
         [screenX, screenY, outerWidth, outerHeight].join()",
        "10,20,900,700",
    );
}

/// HTML §6.6.6: the steps of `blur()` do nothing. HTML §8.9.2: `print()` ends at
/// the latest in step 1 of the printing steps, before the `beforeprint` event.
#[test]
fn blur_and_print_return_without_an_event() {
    // Without a bound page `addEventListener` registers nothing.
    with_page(|vm| {
        assert_eval_string(
            vm,
            "const log = [];
             const types = ['blur', 'beforeprint', 'afterprint'];
             for (const type of types) window.addEventListener(type, () => log.push(type));
             const results = [blur(), print(), window.blur(), window.print()].join();
             const calls = log.length;
             // The listeners do run for an event.
             for (const type of types) window.dispatchEvent(new Event(type));
             [results, calls, log.join()].join(' ')",
            ",,, 0 blur,beforeprint,afterprint",
        );
    });
}

#[test]
fn workers_have_no_window_operation() {
    let check = |vm: &mut Vm| {
        assert_eval_string(
            vm,
            "['blur', 'print', 'moveTo', 'moveBy', 'resizeTo', 'resizeBy']
                .filter((name) => name in globalThis).join()",
            "",
        );
    };
    with_worker_vm("", WORKER_URL, true, check);
    with_service_worker_vm(check);
}
