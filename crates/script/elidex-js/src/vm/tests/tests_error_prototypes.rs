//! Tests for the error constructors and their prototypes.

use super::eval_string;

#[test]
fn syntax_error_constructor() {
    assert_eq!(
        eval_string("var e = new SyntaxError('bad'); e.message;"),
        "bad"
    );
}

#[test]
fn uri_error_constructor() {
    assert_eq!(
        eval_string("var e = new URIError('malformed'); e.message;"),
        "malformed"
    );
}

#[test]
fn new_error_undefined_skips_message_property() {
    // §20.5.1.1 step 4: `new Error(undefined)` must not install an own
    // "message" property (regression: previously set .message = "undefined"
    // by ToString-coercing undefined).
    // Use `in` + Object.getOwnPropertyNames to observe — typing constraints
    // and prototype chain differ from V8 but the own-property absence is
    // the observable behavior we care about.
    assert_eq!(
        eval_string("Object.getOwnPropertyNames(new Error(undefined)).join(',');"),
        "name"
    );
    // Explicit message is still installed.
    assert_eq!(eval_string("new Error('oops').message;"), "oops");
}

#[test]
fn error_to_string_includes_name_and_message() {
    // §20.5.3.4: Error.prototype.toString returns "name: message".
    assert_eq!(eval_string("new Error('oops').toString();"), "Error: oops");
    assert_eq!(
        eval_string("new TypeError('nope').toString();"),
        "TypeError: nope"
    );
    // No-message case: just the name (prototype's default message is "").
    assert_eq!(eval_string("new Error().toString();"), "Error");
    // §7.1.19 step 10 → §7.1.1.1 also routes `String(err)` through the
    // user-defined `toString()`, so it produces the same result.
    assert_eq!(eval_string("String(new Error('oops'));"), "Error: oops");
}
