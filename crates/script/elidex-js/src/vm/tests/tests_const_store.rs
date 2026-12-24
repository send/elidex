//! ECMA-262 §9.1.1.1.5. Only a write reached at runtime rejects a const.
use super::{eval_bool, eval_string};

#[test]
fn const_store_local_and_captured_writes() {
    for (write, expected) in [
        ("x = 2", "2"),
        ("x += 1", "2"),
        ("x &&= 2", "2"),
        ("x++", "2"),
        ("--x", "0"),
        ("++x", "2"),
        ("x--", "0"),
        ("for (x of [2]) {}", "2"),
        ("for (x in {a:1}) {}", "a"),
    ] {
        for body in [
            write.to_owned(),
            format!("(() => {{ {write} }})();"),
            format!("(() => () => {{ {write} }})()();"),
        ] {
            let mutable = format!("(function() {{ let x = 1; {body}; return '' + x; }})()");
            assert_eq!(eval_string(&mutable), expected, "let: {body}");
            let script = format!(
                r"
                (function() {{
                    const x = 1;
                    try {{ {body} }} catch (e) {{ return e.name + ':' + x; }}
                    return 'no error';
                }})()
            "
            );
            assert_eq!(eval_string(&script), "TypeError:1", "{body}");
        }
    }
}

#[test]
fn const_store_first_entry_tdz_precedes_immutable_error() {
    for write in [
        "x = 2",
        "x++",
        "x += 2",
        "for (x of [2]) {}",
        "for (x in {a:1}) {}",
    ] {
        let script = format!(
            r"
            (function() {{
                try {{ {write} }} catch (e) {{ return e.name; }}
                const x = 1;
                return 'no error';
            }})()
        "
        );
        assert_eq!(eval_string(&script), "ReferenceError", "{write}");
    }
}

#[test]
fn const_store_rhs_and_short_circuit_order() {
    assert_eq!(
        eval_string(
            r"
        (function() {
            const x=1, y=0;
            let log=[];
            if (false) x=7;
            x ||= log.push('or');
            x ??= log.push('nullish');
            y &&= log.push('and');
            try { x=log.push('rhs'); } catch(e) { log.push(e.name); }
            function fail() { throw 'from rhs'; }
            try { x=fail(); } catch(e) { log.push(e); }
            return log.join(',');
        })()
    "
        ),
        "rhs,TypeError,from rhs"
    );
}

#[test]
fn const_store_update_uses_numeric_hint_before_rejection() {
    for op in ["x++", "--x", "++x", "x--"] {
        let script = format!(
            r"
            (function() {{
                let log=[];
                const x={{ [Symbol.toPrimitive](hint) {{ log.push(hint); return 1n; }} }};
                try {{ {op} }} catch(e) {{ log.push(e.name); }}
                const y={{ [Symbol.toPrimitive]() {{ throw 'conversion'; }} }};
                try {{ y++; }} catch(e) {{ log.push(e); }}
                return log.join(',');
            }})()
        "
        );
        assert_eq!(eval_string(&script), "number,TypeError,conversion", "{op}");
    }
}

#[test]
fn const_store_for_of_closes_iterator_before_body() {
    assert_eq!(
        eval_string(
            r"
        (function() {
            const x = 1;
            let log = [];
            const source = {
                [Symbol.iterator]() { return this; },
                next() { return {value:2,done:false}; },
                return() { log.push('close'); return {}; }
            };
            for (x of []) log.push('empty');
            try { for (x of source) { log.push('body'); break; } }
            catch (e) { log.push(e.name); }
            try { for (const v of [1]) { v=2; } }
            catch (e) { log.push(e.name); }
            return log.join(',');
        })()
    "
        ),
        "close,TypeError,TypeError"
    );
}

#[test]
fn const_store_preserves_initialization_and_mutable_shadow() {
    assert!(eval_bool(
        r"
        (function() {
            const [x] = [1];
            let result = 0;
            {
                let x = 2;
                const update = () => { x++; };
                update();
                result = x;
            }
            let assigned;
            for (assigned of [4]) {}
            return x === 1 && result === 3 && assigned === 4;
        })()
    "
    ));
}

#[test]
fn const_store_numeric_update_preserves_bigint() {
    use super::super::{JsValue, Vm};
    let mut vm = Vm::new();
    for (increment, expected) in [(true, 2), (false, 0)] {
        let boxed = vm
            .eval("({ [Symbol.toPrimitive]() { return 1n; } })")
            .unwrap();
        let (_, JsValue::BigInt(id)) = vm.inner.update_numeric(boxed, increment).unwrap() else {
            panic!("ToNumeric must preserve BigInt");
        };
        assert_eq!(
            vm.inner.bigints.get(id),
            &num_bigint::BigInt::from(expected)
        );
    }
}
