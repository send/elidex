//! `delete` on a computed member of a primitive value (ECMA-262 §13.5.1.2).

use super::{eval_bool, eval_string};

/// The results of `delete base[key]` for keys whose conversion to a property
/// key runs script. `make` is the body of each `toString`.
fn results(make: &str) -> String {
    eval_string(&format!(
        r#"(function () {{
            const log = [];
            const key = name => ({{ toString() {{ log.push(name); {make} return name; }} }});
            const attempt = remove => {{
                try {{ log.push(String(remove())); }} catch (e) {{ log.push(e.name); }}
            }};
            attempt(() => delete ("x")[key("0")]);
            attempt(() => delete ("x")[key("length")]);
            attempt(() => delete ("x")[key("1")]);
            attempt(() => delete (1)[key("0")]);
            attempt(() => delete (true)[key("a")]);
            attempt(() => delete (1n)[key("b")]);
            attempt(() => delete (Symbol())[key("c")]);
            attempt(() => delete (null)[key("d")]);
            return log.join();
        }})()"#
    ))
}

// ToObject (step 4.c) comes before ToPropertyKey (step 4.d), so a null base
// converts no key. An index below the length and `length` itself are not
// configurable on a String object (§10.4.3), so [[Delete]] answers false and
// step 4.f throws a TypeError.
const EXPECTED: &str = "0,TypeError,length,TypeError,1,true,0,true,a,true,b,true,c,true,TypeError";

#[test]
fn a_member_of_a_primitive_value() {
    assert_eq!(results(""), EXPECTED);
}

#[test]
fn a_member_of_a_primitive_value_with_a_key_whose_conversion_runs_a_loop() {
    let make = "let last; for (let i = 0; i < 5000; i++) { last = { i }; }";
    assert_eq!(results(make), EXPECTED);
}

#[test]
fn a_member_of_a_primitive_value_in_a_loop() {
    assert!(eval_bool(
        r#"
        let deleted = 0;
        for (let i = 0; i < 5000; i++) {
            if (delete ("x")[{ toString() { return "1"; } }]) deleted++;
        }
        deleted === 5000;
        "#
    ));
}
