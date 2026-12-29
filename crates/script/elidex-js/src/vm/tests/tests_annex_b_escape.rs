//! ECMA-262 §B.2.1.1–2 in each global environment.

use super::{assert_eval_bool, Vm};

fn check(vm: &mut Vm, installed: bool) {
    let source = if installed {
        r"'use strict';
        escape(' ') === '%20' && unescape('%20') === ' ' &&
        ['escape', 'unescape'].every(name => {
            const d = Object.getOwnPropertyDescriptor(globalThis, name);
            const f = d.value;
            try { new f(''); return false; }
            catch (e) { if (!(e instanceof TypeError)) return false; }
            return d.writable && !d.enumerable && d.configurable &&
                Object.getPrototypeOf(f) === Function.prototype &&
                typeof f === 'function' && f.name === name && f.length === 1 &&
                ['name', 'length'].every(key => {
                    const p = Object.getOwnPropertyDescriptor(f, key);
                    return !p.enumerable && !p.writable && p.configurable;
                });
        })"
    } else {
        r"typeof escape === 'undefined' && typeof unescape === 'undefined' &&
        !('escape' in globalThis) && !('unescape' in globalThis)"
    };
    assert_eval_bool(vm, source, true);
}

#[cfg(not(feature = "engine"))]
#[test]
fn absent_without_engine() {
    check(&mut Vm::new(), false);
}

#[cfg(feature = "engine")]
#[test]
fn globals_follow_realm_policy() {
    use elidex_net::CredentialsMode;
    use elidex_plugin::EngineMode;
    use url::Url;

    let script = Url::parse("https://example.org/worker.js").unwrap();
    for mode in [
        EngineMode::BrowserCompat,
        EngineMode::BrowserCore,
        EngineMode::App,
    ] {
        let installed = cfg!(feature = "compat-webapi") && mode == EngineMode::BrowserCompat;
        check(&mut Vm::new_with_mode(mode), installed);
        check(
            &mut Vm::new_worker(
                String::new(),
                script.clone(),
                true,
                CredentialsMode::SameOrigin,
                mode,
            ),
            installed,
        );
        check(
            &mut Vm::new_service_worker(
                script.join("/").unwrap(),
                script.clone(),
                true,
                CredentialsMode::SameOrigin,
                mode,
            ),
            installed,
        );
    }
}

#[cfg(all(feature = "engine", feature = "compat-webapi"))]
mod compat {
    use super::super::{eval_bool, eval_string};

    #[test]
    fn converts_only_the_first_argument_once() {
        assert!(eval_bool(
            r"'use strict';
            [escape, unescape].every(f => {
                let calls = 0;
                const bad = { toString() { throw bad; } };
                const arg = { toString() { calls++; return 'abc'; } };
                try { f(bad); return false; } catch (e) { if (e !== bad) return false; }
                try { f(Symbol()); return false; } catch (e) { if (!(e instanceof TypeError)) return false; }
                return f.call(bad, arg, bad) === 'abc' && calls === 1 &&
                    f() === 'undefined' && f(42) === '42' && f('') === '';
            })"
        ));
    }

    #[test]
    fn works_on_units_even_for_surrogates() {
        assert_eq!(
            eval_string(r"escape('\x00 %\xFF\u0100😀\uD800x\uDC00')"),
            "%00%20%25%FF%u0100%uD83D%uDE00%uD800x%uDC00"
        );
        assert!(eval_bool(
            r"unescape('%uD800').charCodeAt(0) === 0xD800 &&
            unescape('%udC00').charCodeAt(0) === 0xDC00 &&
            unescape('%u0000%fF%C3%A9%u0100') === '\x00\xFF\xC3\xA9\u0100'"
        ));
    }

    #[test]
    fn invalid_percent_consumes_one_unit_and_output_is_not_rescanned() {
        assert_eq!(
            eval_string("unescape('%U0041 % + %A %u123 %+1 %_F %u0%41 %%41 %2541')"),
            "%U0041 % + %A %u123 %+1 %_F %u0A %A %41"
        );
        assert!(eval_bool(
            "['%', '%A', '%u123'].every(s => unescape(s) === s)"
        ));
    }

    #[test]
    fn escape_checks_expanded_length() {
        assert!(eval_bool(
            r"(() => {
            if (escape('Ā'.repeat(2796202) + 'abcd').length !== 1 << 24) return false;
            try { escape('Ā'.repeat(2796203)); } catch (e) { return e instanceof RangeError; }
            return false;
        })()"
        ));
    }

    #[test]
    fn exhausted_pool_cannot_turn_a_nonempty_result_into_empty_text() {
        assert!(eval_bool(
            r"(() => {
            for (let i = 0; i < 7; i++) String(i).repeat(1 << 24);
            try { escape('Ā'.repeat(2796202)); } catch (e) { return e instanceof RangeError; }
            return false;
        })()"
        ));
    }
}
