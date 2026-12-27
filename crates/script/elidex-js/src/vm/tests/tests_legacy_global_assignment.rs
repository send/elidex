//! A plain `=` to a global name in code that is not strict, in a realm that has
//! LegacySemantics installed: PutValue (ECMA-262 §6.2.5.6) with [[Strict]]
//! false. Strict code, and the realms and builds without it, are as before.

use super::tests_script_evaluation::{assert_refused, assert_true, run};
use super::Vm;

/// A build without LegacySemantics runs all code with the strict instructions,
/// so what nothing binds is not made (VM-defined).
#[test]
fn an_undeclared_assignment_depends_on_the_build() {
    let mut vm = Vm::new();
    if cfg!(all(feature = "engine", feature = "compat-webapi")) {
        run(&mut vm, &["x9 = 1"]);
        assert_true(&mut vm, "x9 === 1");
    } else {
        assert_refused(&mut vm, "x9 = 1", "ReferenceError");
        assert_true(&mut vm, "!('x9' in globalThis)");
    }
}

#[cfg(all(feature = "engine", feature = "compat-webapi"))]
mod legacy {
    use std::rc::Rc;
    use std::time::Duration;

    use elidex_api_workers::{spawn_worker, WorkerToParent};
    use elidex_net::broker::NetworkHandle;
    use elidex_net::CredentialsMode;
    use elidex_plugin::EngineMode;
    use url::Url;

    use super::super::super::test_helpers::with_page;
    use super::super::super::worker_thread::run_worker_with_source;
    use super::super::tests_global_object_record::with_service_worker_vm;
    use super::super::tests_script_evaluation::{assert_refused, assert_true, check_after, run};
    use super::super::tests_worker::{js_response, with_worker_vm, WORKER_URL};
    use super::super::Vm;

    /// Run `f` in a dedicated worker that can load each of `helpers` once.
    fn in_worker(helpers: &[(&str, &'static str)], f: impl FnOnce(&mut Vm)) {
        let responses = helpers
            .iter()
            .map(|&(name, body)| {
                let url = format!("https://example.com/app/{name}");
                let response = js_response(&url, "text/javascript", body.as_bytes());
                (Url::parse(&url).unwrap(), Ok(response))
            })
            .collect();
        with_worker_vm("", WORKER_URL, true, |vm| {
            vm.install_network_handle(Rc::new(NetworkHandle::mock_with_responses(responses)));
            f(vm);
        });
    }

    // ── A name that nothing binds ─────────────────────────────

    #[test]
    fn a_name_that_nothing_binds_becomes_a_property() {
        check_after(
            &["globalThis.r = (made = 1)"],
            "(() => { const d = Object.getOwnPropertyDescriptor(globalThis, 'made'); \
              return r === 1 && made === 1 && d.writable && d.enumerable && d.configurable })()",
        );
    }

    /// The store of a held reference is the same with parentheses, in a chain
    /// and across a suspension.
    #[test]
    fn the_other_shapes_of_a_plain_assignment() {
        check_after(&["(paren) = 1"], "paren === 1");
        check_after(&["first = second = 1"], "first === 1 && second === 1");
        check_after(
            &["function* g() { yielded = yield 1 } const it = g(); it.next(); it.next(5);"],
            "yielded === 5",
        );
        check_after(
            &["async function a() { awaited = await 3 } a();"],
            "awaited === 3",
        );
    }

    /// The other stores of the seam keep the core instruction.
    #[test]
    fn the_other_forms_keep_their_errors() {
        let mut vm = Vm::new();
        run(&mut vm, &["globalThis.caught = null;"]);
        for (source, name) in [
            ("nope += 1", "ReferenceError"),
            ("nope ||= 1", "ReferenceError"),
            ("nope++", "ReferenceError"),
            ("for (nope of [1]) {}", "ReferenceError"),
            ("[nope] = [1]", "ReferenceError"),
            ("var undefined = 1", "TypeError"),
        ] {
            run(
                &mut vm,
                &[&format!(
                    "try {{ {source} }} catch (e) {{ caught = e.name }}"
                )],
            );
            assert_true(&mut vm, &format!("caught === '{name}'"));
            run(&mut vm, &["caught = null;"]);
        }
        assert_true(&mut vm, "!('nope' in globalThis)");
    }

    // ── Setters and lexical bindings ──────────────────────────

    #[test]
    fn a_setter_runs_once_and_the_value_is_the_right_sides() {
        check_after(
            &[
                "globalThis.got = []; Object.defineProperty(globalThis, 's', { configurable: true, \
                   get() { return 'read' }, set(v) { got.push(v); return 9 } });",
                "globalThis.r = (s = 5);",
            ],
            "r === 5 && got.join() === '5'",
        );
        check_after(
            &[
                "Object.defineProperty(globalThis, 't', { configurable: true, \
                   set(v) { throw new RangeError('t') } });",
                "globalThis.caught = null; try { t = 1 } catch (e) { caught = e }",
            ],
            "caught instanceof RangeError",
        );
    }

    #[test]
    fn a_top_level_lexical_name_is_written_or_refused_as_in_strict_code() {
        check_after(&["let l3 = 1", "l3 = 2"], "l3 === 2");
        let mut vm = Vm::new();
        run(&mut vm, &["const c3 = 1"]);
        assert_refused(&mut vm, "c3 = 2", "TypeError");
        assert_refused(&mut vm, "u3 = 1; let u3", "ReferenceError");
        assert_true(&mut vm, "c3 === 1 && !('u3' in globalThis)");
    }

    /// The reference has the global environment, whose SetMutableBinding
    /// (ECMA-262 §9.1.1.4.5) asks the declarative record when it writes.
    #[test]
    fn a_let_that_the_right_side_brings_takes_the_write_of_a_found_name() {
        for warm in ["", "f(() => 1); f(() => 1);"] {
            in_worker(&[("q.js", "let q4 = 5")], |vm| {
                run(
                    vm,
                    &[
                        &format!("globalThis.q4 = 1; function f(v) {{ q4 = v() }} {warm}"),
                        "globalThis.calls = 0; f(() => { calls++; importScripts('q.js'); return 2 });",
                    ],
                );
                assert_true(vm, "[globalThis.q4, q4].join() === '1,2' && calls === 1");
            });
        }
    }

    /// An unresolvable reference stays one: the global object gets a property,
    /// and the next run of the site finds the `let`.
    #[test]
    fn a_let_that_the_right_side_brings_keeps_its_value_from_an_unresolved_name() {
        in_worker(&[("n.js", "let n4 = 5")], |vm| {
            run(
                vm,
                &["function f(v) { n4 = v() } f(() => { importScripts('n.js'); return 2 });"],
            );
            assert_true(vm, "[globalThis.n4, n4].join() === '2,5'");
            run(vm, &["f(() => 3)"]);
            assert_true(vm, "[globalThis.n4, n4].join() === '2,3'");
        });
    }

    #[test]
    fn a_name_that_the_right_side_deletes_is_made_again() {
        check_after(
            &[
                "globalThis.g5 = 1",
                "globalThis.r = (g5 = (delete globalThis.g5, 2))",
            ],
            "r === 2 && Object.getOwnPropertyDescriptor(globalThis, 'g5').value === 2",
        );
    }

    #[test]
    fn what_the_right_side_makes_under_an_unresolved_name_is_written_through() {
        check_after(
            &[
                "globalThis.got = [];",
                "a6 = (Object.defineProperty(globalThis, 'a6', \
                   { configurable: true, set(v) { got.push(v) } }), 7);",
            ],
            "got.join() === '7'",
        );
        check_after(
            &[
                "globalThis.r = (b6 = (Object.defineProperty(globalThis, 'b6', \
                 { configurable: true, value: 1 }), 7));",
            ],
            "r === 7 && b6 === 1",
        );
    }

    // ── Refused writes ────────────────────────────────────────

    #[test]
    fn a_refused_write_is_silent_and_gives_the_right_side() {
        check_after(
            &["globalThis.r = (undefined = 1)"],
            "r === 1 && undefined === void 0",
        );
        check_after(
            &[
                "Object.defineProperty(globalThis, 'o7', { configurable: true, get() { return 1 } });",
                "Object.defineProperty(Object.getPrototypeOf(globalThis), 'i7', \
                   { configurable: true, get() { return 1 } });",
                "globalThis.r = [o7 = 2, i7 = 2];",
            ],
            "r.join() === '2,2' && o7 === 1 && i7 === 1 \
             && !Object.prototype.hasOwnProperty.call(globalThis, 'i7')",
        );
        // A WindowProxy never becomes non-extensible (HTML §7.2.3.4), so this
        // VM has no page.
        check_after(
            &[
                "globalThis.r = 0; Object.preventExtensions(globalThis);",
                "globalThis.r = (n7 = 2);",
            ],
            "r === 2 && !('n7' in globalThis)",
        );
    }

    /// The accessors of a Window's global object without a setter: each is
    /// `readonly` in the HTML IDL without `[Replaceable]`.
    #[test]
    fn an_accessor_of_the_window_without_a_setter_refuses_in_silence() {
        for name in [
            "window",
            "document",
            "top",
            "closed",
            "frameElement",
            "localStorage",
            "sessionStorage",
        ] {
            with_page(|vm| {
                run(vm, &[&format!("globalThis.r = ({name} = 5)")]);
                assert_true(
                    vm,
                    &format!(
                        "(() => {{ const d = Object.getOwnPropertyDescriptor(globalThis, \
                         '{name}'); return r === 5 && (d === undefined || d.value !== 5) }})()"
                    ),
                );
            });
        }
    }

    /// `length` is `[Replaceable]`: its setter makes the own property.
    #[test]
    fn a_replaceable_attribute_takes_the_value() {
        with_page(|vm| {
            run(vm, &["length = 5"]);
            assert_true(
                vm,
                "Object.getOwnPropertyDescriptor(globalThis, 'length').value === 5",
            );
        });
    }

    // ── The write cache ───────────────────────────────────────

    #[test]
    fn one_place_follows_what_becomes_of_its_name() {
        let mut vm = Vm::new();
        run(
            &mut vm,
            &["globalThis.got = []; function w(v) { n8 = v } w(1); w(2); w(3);"],
        );
        assert_true(&mut vm, "n8 === 3");
        run(&mut vm, &["globalThis.other8 = 1; w(4);"]);
        assert_true(&mut vm, "n8 === 4");
        run(
            &mut vm,
            &["Object.defineProperty(globalThis, 'n8', \
               { configurable: true, get() { return 0 }, set(v) { got.push(v) } }); w(5);"],
        );
        assert_true(&mut vm, "got.join() === '5'");
        run(
            &mut vm,
            &["Object.defineProperty(globalThis, 'n8', \
               { configurable: true, value: 6, writable: false }); w(7);"],
        );
        assert_true(&mut vm, "n8 === 6");
        run(&mut vm, &["delete globalThis.n8; w(8);"]);
        assert_true(
            &mut vm,
            "Object.getOwnPropertyDescriptor(globalThis, 'n8').value === 8",
        );
    }

    #[test]
    fn a_reader_that_failed_sees_the_name_that_is_made() {
        check_after(
            &[
                "function read() { return late }",
                "try { read() } catch (e) {}",
                "late = 'made';",
            ],
            "read() === 'made'",
        );
    }

    #[test]
    fn a_reader_of_an_inherited_name_sees_the_own_property() {
        check_after(
            &[
                "Object.getPrototypeOf(globalThis).up = 'inherited'; \
                 function read() { return up } read(); read();",
                "up = 'own';",
            ],
            "read() === 'own'",
        );
    }

    // ── Where it is not switched on ───────────────────────────

    #[test]
    fn a_directive_and_the_modes_without_it_keep_the_error() {
        assert_refused(&mut Vm::new(), "'use strict'; x9 = 1", "ReferenceError");
        for mode in [EngineMode::BrowserCore, EngineMode::App] {
            let mut vm = Vm::new_with_mode(mode);
            assert_refused(&mut vm, "x9 = 1", "ReferenceError");
            assert_true(&mut vm, "!('x9' in globalThis)");
        }
    }

    /// The strict places inside a function that is not strict.
    #[test]
    fn a_strict_place_inside_a_function_that_is_not_strict_keeps_the_error() {
        for (name, place) in [
            ("off1", "class A extends (off1 = Object) {}"),
            ("off2", "class A { [off2 = 'm']() {} }"),
            ("off3", "class A { [off3 = 'f'] = 1 }"),
            ("off4", "class A { f = (off4 = 1) } new A()"),
            ("off5", "class A { static { off5 = 1 } }"),
            (
                "off6",
                "function s() { 'use strict'; function g(a = (off6 = 1)) {} g() } s()",
            ),
            ("off7", "(() => { 'use strict'; off7 = 1 })()"),
            ("off8", "(function () { 'use strict'; off8 = 1 })()"),
            ("off9", "class A { static s = (off9 = 1) }"),
        ] {
            let mut vm = Vm::new();
            run(
                &mut vm,
                &[&format!(
                    "globalThis.caught = null; (function () {{ \
                     try {{ {place} }} catch (e) {{ caught = e }} }})();"
                )],
            );
            assert_true(
                &mut vm,
                &format!("caught instanceof ReferenceError && !('{name}' in globalThis)"),
            );
        }
    }

    // ── Entries ───────────────────────────────────────────────

    #[test]
    fn a_function_that_is_not_strict_makes_the_property() {
        check_after(&["(function () { inner10 = 1 })()"], "inner10 === 1");
    }

    #[test]
    fn a_script_loaded_by_import_scripts_makes_the_property() {
        in_worker(&[("h.js", "imported10 = 1")], |vm| {
            run(vm, &["importScripts('h.js')"]);
            assert_true(vm, "imported10 === 1");
        });
        with_service_worker_vm(|vm| {
            let url = "https://example.com/h.js";
            let response = js_response(url, "text/javascript", b"imported10 = 1");
            vm.install_network_handle(Rc::new(NetworkHandle::mock_with_responses(vec![(
                Url::parse(url).unwrap(),
                Ok(response),
            )])));
            run(vm, &["importScripts('h.js')"]);
            assert_true(vm, "imported10 === 1");
        });
    }

    /// The first message of a dedicated worker whose script is `source`.
    fn first_message(source: &'static str, mode: EngineMode) -> WorkerToParent {
        let url = Url::parse(WORKER_URL).unwrap();
        let handle = spawn_worker(String::new(), move |channel| {
            run_worker_with_source(
                source,
                &url,
                String::new(),
                true,
                CredentialsMode::SameOrigin,
                None,
                mode,
                &channel,
            );
        });
        // The sleep is a poll cadence, not a bound (`.config/nextest.toml`).
        loop {
            match handle.try_recv() {
                Ok(message) => return message,
                Err(crossbeam_channel::TryRecvError::Empty) => {
                    std::thread::sleep(Duration::from_millis(5));
                }
                Err(error) => panic!("the worker exited without a message: {error}"),
            }
        }
    }

    /// A worker's realm has the mode of the VM that spawns it.
    #[test]
    fn the_first_script_of_a_worker_has_the_options_of_its_realm() {
        const SOURCE: &str = "first10 = 42; postMessage(first10); close();";
        match first_message(SOURCE, EngineMode::BrowserCompat) {
            WorkerToParent::PostMessage { data } => assert_eq!(data, "42"),
            other => panic!("expected the message, got {other:?}"),
        }
        match first_message(SOURCE, EngineMode::BrowserCore) {
            WorkerToParent::Error { message, .. } => {
                assert!(message.contains("first10"), "{message}");
            }
            other => panic!("expected the error, got {other:?}"),
        }
    }
}
