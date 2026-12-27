//! Tests for the global URI encoding and decoding functions.

use super::{eval_string, eval_throws};

#[test]
fn encode_uri_basic() {
    assert_eq!(
        eval_string("encodeURI('https://example.com/path?q=hello world');"),
        "https://example.com/path?q=hello%20world"
    );
}

#[test]
fn encode_uri_preserves_reserved() {
    // encodeURI does NOT encode reserved characters like : / ? # & = +
    assert_eq!(eval_string("encodeURI(':/?#&=+');"), ":/?#&=+");
}

#[test]
fn encode_uri_component_basic() {
    assert_eq!(
        eval_string("encodeURIComponent('hello world');"),
        "hello%20world"
    );
}

#[test]
fn encode_uri_component_encodes_reserved() {
    // encodeURIComponent DOES encode reserved characters
    assert_eq!(
        eval_string("encodeURIComponent('a=b&c=d');"),
        "a%3Db%26c%3Dd"
    );
}

#[test]
fn decode_uri_basic() {
    assert_eq!(eval_string("decodeURI('hello%20world');"), "hello world");
}

#[test]
fn decode_uri_preserves_reserved_encoding() {
    // decodeURI does NOT decode reserved characters
    assert_eq!(eval_string("decodeURI('%23');"), "%23"); // # is reserved
}

#[test]
fn decode_uri_component_basic() {
    assert_eq!(
        eval_string("decodeURIComponent('hello%20world');"),
        "hello world"
    );
}

#[test]
fn decode_uri_component_decodes_reserved() {
    assert_eq!(eval_string("decodeURIComponent('%23');"), "#");
}

#[test]
fn decode_uri_malformed_throws() {
    eval_throws("decodeURI('%');");
    eval_throws("decodeURI('%ZZ');");
}

#[test]
fn encode_uri_lone_surrogate_throws() {
    // Lone high surrogate must throw URIError
    eval_throws("encodeURI('\\uD800');");
    // Lone low surrogate must throw URIError
    eval_throws("encodeURIComponent('\\uDC00');");
}

#[test]
fn encode_uri_surrogate_pair_ok() {
    // Valid surrogate pair (U+1F600) should encode as UTF-8 bytes
    assert_eq!(eval_string("encodeURI('\\uD83D\\uDE00');"), "%F0%9F%98%80");
}

#[test]
fn decode_uri_multibyte() {
    // %C3%A9 = UTF-8 for "é" (U+00E9)
    assert_eq!(eval_string("decodeURIComponent('%C3%A9');"), "\u{00E9}");
}
