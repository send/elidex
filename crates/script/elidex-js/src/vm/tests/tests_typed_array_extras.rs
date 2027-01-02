//! Cross-interface TypedArray tests
//! (ECMA-262 §23.2.3 / §23.2.5 + WHATWG HTML §2.7.11 + Fetch §5).
//!
//! Covers the cross-interface surface that doesn't belong with
//! the per-instance constructor or method tests: C6
//! `ArrayBuffer.isView` + Fetch body init via TypedArray + Blob
//! init via TypedArray + `structuredClone` identity preservation,
//! CanonicalNumericIndexString exotic dispatch on string-keyed
//! reads / writes, `set(source, offset?)` negative-offset
//! RangeError (§23.2.3.26), BigInt element equality (pool-based
//! `strict_eq`), and C7 integration (TypedArray ↔ ArrayBuffer ↔
//! Blob ↔ Request/Response).
//!
//! Constructor + prototype tests live in
//! [`super::tests_typed_array`]; prototype method tests in
//! [`super::tests_typed_array_methods`]; `DataView` (C5) ctor /
//! accessor / getter / setter tests in
//! [`super::tests_data_view`].

#![cfg(feature = "engine")]

use super::super::value::JsValue;
use super::super::Vm;
// `eval_global_string` / `eval_global_number` are identical to the
// helpers in the parent test module — reuse them here so behaviour
// (microtask drain order, fresh-Vm allocation) stays in lockstep
// as the harness evolves.
use super::{eval_global_number, eval_global_string};

fn eval_bool(vm: &mut Vm, source: &str) -> bool {
    match vm.eval(source).unwrap() {
        JsValue::Boolean(b) => b,
        other => panic!("expected bool, got {other:?}"),
    }
}

fn eval_number(vm: &mut Vm, source: &str) -> f64 {
    match vm.eval(source).unwrap() {
        JsValue::Number(n) => n,
        other => panic!("expected number, got {other:?}"),
    }
}

fn eval_string(vm: &mut Vm, source: &str) -> String {
    match vm.eval(source).unwrap() {
        JsValue::String(sid) => vm.inner.strings.get_utf8(sid),
        other => panic!("expected string, got {other:?}"),
    }
}

// ---------------------------------------------------------------------------
// C6: ArrayBuffer.isView + body init + structured_clone
// ---------------------------------------------------------------------------

#[test]
fn array_buffer_is_view_on_typed_array() {
    let mut vm = Vm::new();
    assert!(eval_bool(&mut vm, "ArrayBuffer.isView(new Uint8Array(4));"));
    assert!(eval_bool(
        &mut vm,
        "ArrayBuffer.isView(new Float64Array(2));"
    ));
}

#[test]
fn array_buffer_is_view_on_data_view() {
    let mut vm = Vm::new();
    assert!(eval_bool(
        &mut vm,
        "ArrayBuffer.isView(new DataView(new ArrayBuffer(8)));"
    ));
}

#[test]
fn array_buffer_is_view_on_non_views() {
    let mut vm = Vm::new();
    // ECMA-262 §25.1.5.1: a plain ArrayBuffer lacks `[[ViewedArrayBuffer]]`, so isView returns false.
    assert!(!eval_bool(
        &mut vm,
        "ArrayBuffer.isView(new ArrayBuffer(4));"
    ));
    assert!(!eval_bool(&mut vm, "ArrayBuffer.isView({});"));
    assert!(!eval_bool(&mut vm, "ArrayBuffer.isView(null);"));
    assert!(!eval_bool(&mut vm, "ArrayBuffer.isView(42);"));
    assert!(!eval_bool(&mut vm, "ArrayBuffer.isView();"));
}

#[test]
fn request_body_accepts_typed_array() {
    // `new Request(url, { body: typedArray })` + `.text()` returns
    // the UTF-8 decoded byte sequence of the view's bytes.  Promise
    // settle observed via `globalThis.r` after microtask drain.
    assert_eq!(
        eval_global_string(
            "globalThis.r = ''; \
             var u = new Uint8Array([72, 105]); \
             new Request('http://example.com/', { method: 'POST', body: u }).text() \
                 .then(function(s) { globalThis.r = s; });",
            "r",
        ),
        "Hi"
    );
}

#[test]
fn request_body_respects_typed_array_view_range() {
    // Only the view's byte range is consumed, not the whole buffer.
    assert_eq!(
        eval_global_string(
            "globalThis.r = ''; \
             var b = new ArrayBuffer(10); var u = new Uint8Array(b); \
             for (var i = 0; i < 10; i++) u[i] = 65 + i; \
             var sub = new Uint8Array(b, 2, 3); \
             new Request('http://example.com/', { method: 'POST', body: sub }).text() \
                 .then(function(s) { globalThis.r = s; });",
            "r",
        ),
        "CDE"
    );
}

#[test]
fn request_body_accepts_data_view() {
    assert_eq!(
        eval_global_string(
            "globalThis.r = ''; \
             var b = new ArrayBuffer(3); var u = new Uint8Array(b); \
             u[0] = 65; u[1] = 66; u[2] = 67; \
             var dv = new DataView(b); \
             new Request('http://example.com/', { method: 'POST', body: dv }).text() \
                 .then(function(s) { globalThis.r = s; });",
            "r",
        ),
        "ABC"
    );
}

#[test]
fn blob_accepts_typed_array_part() {
    let mut vm = Vm::new();
    assert_eq!(
        eval_number(
            &mut vm,
            "var u = new Uint8Array([1, 2, 3, 4, 5]); \
             var b = new Blob([u]); b.size;"
        ),
        5.0
    );
}

#[test]
fn blob_accepts_typed_array_view_subrange() {
    let mut vm = Vm::new();
    // Only the view's slice is included, not the full backing buffer.
    assert_eq!(
        eval_number(
            &mut vm,
            "var buf = new ArrayBuffer(10); \
             var sub = new Uint8Array(buf, 2, 3); \
             var b = new Blob([sub]); b.size;"
        ),
        3.0
    );
}

#[test]
fn structured_clone_typed_array_round_trip() {
    let mut vm = Vm::new();
    // Clone Uint8Array, then read via indexed access on the clone.
    assert_eq!(
        eval_number(
            &mut vm,
            "var a = new Uint8Array([10, 20, 30]); \
             var c = structuredClone(a); \
             c[0] * 10000 + c[1] * 100 + c[2];"
        ),
        10.0 * 10000.0 + 20.0 * 100.0 + 30.0
    );
}

#[test]
fn structured_clone_typed_array_preserves_subclass() {
    let mut vm = Vm::new();
    // Cloning a Uint16Array yields a Uint16Array (not Uint8Array).
    // Check via @@toStringTag.
    assert_eq!(
        eval_string(
            &mut vm,
            "var p = Object.getPrototypeOf(Uint16Array.prototype); \
             var g = Object.getOwnPropertyDescriptor(p, Symbol.toStringTag).get; \
             g.call(structuredClone(new Uint16Array(3)));"
        ),
        "Uint16Array"
    );
}

#[test]
fn structured_clone_typed_array_fresh_buffer() {
    let mut vm = Vm::new();
    // Clone does NOT share the source's buffer — mutations on the
    // clone's buffer must not reach the source.
    assert!(eval_bool(
        &mut vm,
        "var a = new Uint8Array([1, 2, 3]); \
         var c = structuredClone(a); \
         c.buffer !== a.buffer;"
    ));
}

#[test]
fn structured_clone_two_views_share_cloned_buffer() {
    let mut vm = Vm::new();
    // Critical spec invariant (memo threading): two views over the
    // same source ArrayBuffer must clone to two views over the
    // SAME cloned ArrayBuffer.  Mutations through one cloned view
    // must be visible through the other.
    assert_eq!(
        eval_number(
            &mut vm,
            "var buf = new ArrayBuffer(4); \
             var v1 = new Uint8Array(buf); \
             var v2 = new Uint8Array(buf); \
             v1[0] = 10; v2[1] = 20; \
             var cloned = structuredClone([v1, v2]); \
             cloned[0].buffer === cloned[1].buffer ? 1 : 0;"
        ),
        1.0
    );
}

#[test]
fn structured_clone_data_view() {
    let mut vm = Vm::new();
    // Read the stored integer through the cloned DataView.
    assert_eq!(
        eval_number(
            &mut vm,
            "var buf = new ArrayBuffer(8); var dv = new DataView(buf, 2, 4); \
             dv.setInt32(0, 12345, true); \
             var clone = structuredClone(dv); \
             clone.getInt32(0, true);"
        ),
        12345.0
    );
}

#[test]
fn buffer_getter_brand_check_rejects_foreign() {
    let mut vm = Vm::new();
    // `TypedArray.prototype.buffer` is shared via the abstract
    // prototype — calling it on a non-TypedArray receiver throws
    // TypeError per WebIDL brand checks.
    assert!(eval_bool(
        &mut vm,
        "var getter = Object.getOwnPropertyDescriptor(\
             Object.getPrototypeOf(Uint8Array.prototype), \
             \"buffer\").get; \
         var ok = false; \
         try { getter.call({}); } \
         catch (e) { ok = e instanceof TypeError; } ok;"
    ));
}

// ---------------------------------------------------------------------------
// CanonicalNumericIndexString — string-key TypedArray exotic dispatch
// ---------------------------------------------------------------------------

#[test]
fn canonical_numeric_keys_return_undefined_not_ordinary() {
    let mut vm = Vm::new();
    // ECMA-262 §7.1.23: `"-0"`, `"Infinity"`, `"-Infinity"`, `"NaN"` are
    // canonical numeric index strings.  On a TypedArray integer-
    // indexed exotic they must return `undefined` (§10.4.5.17
    // step 1), without consulting ordinary properties.
    assert!(eval_bool(
        &mut vm,
        "var u = new Uint8Array([1, 2]); \
         u['-0'] === undefined && u['Infinity'] === undefined && \
         u['-Infinity'] === undefined && u['NaN'] === undefined && \
         u['1.5'] === undefined && u['-1'] === undefined;"
    ));
}

#[test]
fn canonical_numeric_keys_set_is_silent_no_op() {
    let mut vm = Vm::new();
    // §10.4.5.18 step 3 skips each invalid-index store.
    assert!(eval_bool(
        &mut vm,
        "var u = new Uint8Array([5, 6]); \
         u['-0'] = 99; u['NaN'] = 99; u['Infinity'] = 99; u['-1'] = 99; \
         u[0] === 5 && u[1] === 6 && \
         u['-0'] === undefined && u['NaN'] === undefined;"
    ));
}

#[test]
fn typed_array_accepts_u32_max_boundary_index_string() {
    let mut vm = Vm::new();
    // `"4294967295"` = u32::MAX is a valid CanonicalNumericIndexString.
    // The invalid index returns undefined on read (§10.4.5.17 step 1)
    // and skips the store (§10.4.5.18 step 3).
    assert!(eval_bool(
        &mut vm,
        "var u = new Uint8Array(1); \
         u['4294967295'] === undefined && \
         (u['4294967295'] = 42, u['4294967295'] === undefined);"
    ));
}

#[test]
fn canonical_numeric_number_keys_set_is_silent_no_op() {
    let mut vm = Vm::new();
    // These numeric keys select no element and create no ordinary property.
    // §10.4.5.18 steps 1–2 convert the RHS before step 3 skips the store.
    assert!(eval_bool(
        &mut vm,
        "var u = new Uint8Array([5, 6]); \
         u[-1] = 99; u[NaN] = 99; u[Infinity] = 99; u[-Infinity] = 99; \
         u[1.5] = 99; u[4294967295] = 99; \
         u[0] === 5 && u[1] === 6 && \
         u[-1] === undefined && u[NaN] === undefined && \
         u[Infinity] === undefined && u[4294967295] === undefined;"
    ));
}

#[test]
fn non_canonical_string_keys_fall_through_to_ordinary() {
    let mut vm = Vm::new();
    // `"01"` / `"foo"` are NOT canonical (ToString round-trip fails) —
    // they DO create ordinary own properties observable via Get.
    assert!(eval_bool(
        &mut vm,
        "var u = new Uint8Array(2); u['01'] = 1; u['foo'] = 2; \
         u['01'] === 1 && u['foo'] === 2;"
    ));
}

#[test]
fn at_nan_maps_to_zero_per_to_integer_or_infinity() {
    let mut vm = Vm::new();
    // ECMA-262 §23.2.3.1 step 4 calls ToAbsoluteIndex, which converts NaN to zero, so
    // `ta.at(NaN)` resolves to index 0 (unless the receiver is
    // empty).  Used to return `undefined` via a premature NaN
    // short-circuit.
    assert_eq!(
        eval_number(&mut vm, "new Uint8Array([7, 8, 9]).at(NaN);"),
        7.0
    );
    // ±Infinity should still return undefined (out-of-range after
    // the final bounds check, not because of the early-return).
    assert!(eval_bool(
        &mut vm,
        "new Uint8Array([7, 8, 9]).at(Infinity) === undefined && \
         new Uint8Array([7, 8, 9]).at(-Infinity) === undefined;"
    ));
    // NaN on an empty TypedArray → undefined (post-bounds-check).
    assert!(eval_bool(
        &mut vm,
        "new Uint8Array(0).at(NaN) === undefined;"
    ));
}

// ---------------------------------------------------------------------------
// fromIndex / offset coercion edge cases
// (lastIndexOf §23.2.3.20 + set §23.2.3.26)
// ---------------------------------------------------------------------------

#[test]
fn last_index_of_too_negative_from_index_returns_minus_one() {
    let mut vm = Vm::new();
    // ECMA-262 §23.2.3.20 steps 5–7: when `len + fromIndex` < 0, the scan
    // has nothing to inspect → return -1.  Must NOT wrap to
    // `max(len + fromIndex, 0)` (the indexOf semantics) — that
    // would surface a false positive at index 0.
    assert_eq!(
        eval_number(&mut vm, "new Uint8Array([9, 1, 2]).lastIndexOf(9, -10);"),
        -1.0
    );
    assert_eq!(
        eval_number(
            &mut vm,
            "new Uint8Array([9, 1, 2]).lastIndexOf(9, -Infinity);"
        ),
        -1.0
    );
    // Sanity: within-range negative still matches.
    assert_eq!(
        eval_number(&mut vm, "new Uint8Array([9, 1, 9]).lastIndexOf(9, -1);"),
        2.0
    );
}

#[test]
fn set_non_finite_offset_throws_range_error() {
    let mut vm = Vm::new();
    // ECMA-262 §23.2.3.26.1 steps 5–6 reject +Infinity and a source range
    // exceeding the target.
    assert!(eval_bool(
        &mut vm,
        "var ok = false; \
         try { new Uint8Array(4).set([], Infinity); } \
         catch (e) { ok = e instanceof RangeError; } ok;"
    ));
    assert!(eval_bool(
        &mut vm,
        "var ok = false; \
         try { new Uint8Array(4).set([1], 4294967296); } \
         catch (e) { ok = e instanceof RangeError; } ok;"
    ));
}

#[test]
fn set_negative_offset_throws_range_error() {
    let mut vm = Vm::new();
    // ECMA-262 §23.2.3.26 steps 4–5 convert the offset with
    // ToIntegerOrInfinity and throw RangeError if the result is negative.
    assert!(eval_bool(
        &mut vm,
        "var ok = false; \
         try { new Uint8Array(4).set([1], -1); } \
         catch (e) { ok = e instanceof RangeError; } ok;"
    ));
}

// ---------------------------------------------------------------------------
// structuredClone — preserves TypedArray / DataView identity in graph
// ---------------------------------------------------------------------------

#[test]
fn structured_clone_preserves_wrapper_and_regexp_identity() {
    // HTML §2.7.4 and §2.7.7 reuse the clone of a previously visited object.
    // This fixture exercises repeated references to a boxed string and a RegExp.
    let mut vm = Vm::new();
    assert!(eval_bool(
        &mut vm,
        "var n = new String('hi'); \
         var cloned = structuredClone({ a: n, b: n }); \
         cloned.a === cloned.b;"
    ));
    // RegExp literal exercises the RegExp node.
    let mut vm = Vm::new();
    assert!(eval_bool(
        &mut vm,
        "var n = /abc/g; \
         var cloned = structuredClone({ a: n, b: n }); \
         cloned.a === cloned.b;"
    ));
}

#[test]
fn structured_clone_preserves_typed_array_identity() {
    let mut vm = Vm::new();
    // Both references to this typed array must resolve to the same cloned view.
    assert!(eval_bool(
        &mut vm,
        "var u = new Uint8Array([1, 2, 3]); \
         var cloned = structuredClone({ a: u, b: u }); \
         cloned.a === cloned.b;"
    ));
}

#[test]
fn structured_clone_preserves_data_view_identity() {
    let mut vm = Vm::new();
    assert!(eval_bool(
        &mut vm,
        "var dv = new DataView(new ArrayBuffer(4)); \
         var cloned = structuredClone({ a: dv, b: dv }); \
         cloned.a === cloned.b;"
    ));
}

// ---------------------------------------------------------------------------
// Array-like source length in TypedArray construction (§23.2.5.1.4 step 3.b)
// and set (§23.2.3.26.1 steps 3–4) +
// DataView NaN/undefined offset bounds (§§25.3.1.5–6) +
// BigInt element equality (pool-based compare, SP-coerce strict_eq)
// ---------------------------------------------------------------------------

#[test]
fn data_view_nan_offset_still_bounds_checks() {
    let mut vm = Vm::new();
    // ECMA-262 §25.3.1.5 GetViewValue steps 3 and 11: `ToIndex(NaN) = 0`, but the
    // `requestIndex + elementSize > viewSize` bounds check still
    // runs — `new DataView(new ArrayBuffer(1)).getInt16(NaN)` must
    // throw RangeError because `0 + 2 > 1`.
    assert!(eval_bool(
        &mut vm,
        "var dv = new DataView(new ArrayBuffer(1)); \
         var ok = false; \
         try { dv.getInt16(NaN); } \
         catch (e) { ok = e instanceof RangeError; } ok;"
    ));
    // SetViewValue (§25.3.1.6 steps 3 and 13) checks the four-byte span at 0.
    assert!(eval_bool(
        &mut vm,
        "var dv = new DataView(new ArrayBuffer(1)); \
         var ok = false; \
         try { dv.setInt32(undefined, 0); } \
         catch (e) { ok = e instanceof RangeError; } ok;"
    ));
    // Sanity: NaN offset with enough room still returns 0 bytes.
    assert_eq!(
        eval_number(&mut vm, "new DataView(new ArrayBuffer(8)).getInt16(NaN);"),
        0.0
    );
}

#[test]
fn typed_array_set_accepts_primitive_source_via_to_object() {
    let mut vm = Vm::new();
    // SetTypedArrayFromArrayLike §23.2.3.26.1 step 3 calls ToObject.
    assert_eq!(
        eval_number(
            &mut vm,
            "var u = new Uint8Array(3); u.set('abc'); \
             u[0] + u[1] + u[2];"
        ),
        0.0
    );
    // ToObject §7.1.20 rejects null and undefined.
    assert!(eval_bool(
        &mut vm,
        "var u = new Uint8Array(1); var ok = false; \
         try { u.set(null); } catch (e) { ok = e instanceof TypeError; } ok;"
    ));
}

#[test]
fn typed_array_ctor_and_set_use_to_length_for_array_like_length() {
    let mut vm = Vm::new();
    // ECMA-262 §23.2.5.1.4 step 3.b uses `LengthOfArrayLike`/`ToLength`,
    // which clamps NaN / negative / -Infinity lengths to `0` — a
    // `{length: -1}` source must yield an empty TypedArray, not a
    // RangeError.
    assert_eq!(
        eval_number(&mut vm, "new Uint8Array({ length: -1 }).length;"),
        0.0
    );
    assert_eq!(
        eval_number(&mut vm, "new Uint8Array({ length: NaN, 0: 1 }).length;"),
        0.0
    );
    // `%TypedArray%.prototype.set` array-like branch follows the
    // same ToLength rule — `u.set({length: -1})` is a silent no-op.
    assert!(eval_bool(
        &mut vm,
        "var u = new Uint8Array([1, 2, 3]); u.set({ length: -1 }); \
         u[0] === 1 && u[1] === 2 && u[2] === 3;"
    ));
}

#[test]
fn typed_array_ctor_accepts_array_like_without_iterator() {
    let mut vm = Vm::new();
    // ECMA-262 §23.2.5.1.4 steps 3–6: when `usingIterator` is undefined
    // (no `@@iterator` / explicitly nulled), the ctor walks
    // `source.length` + `source[i]` as an array-like.
    assert_eq!(
        eval_number(
            &mut vm,
            "var a = new Uint8Array({ length: 3, 0: 1, 1: 2, 2: 3 }); \
             a.length * 100 + a[0] * 10 + a[2];"
        ),
        313.0
    );
    assert_eq!(
        eval_number(
            &mut vm,
            "var src = [10, 20]; src[Symbol.iterator] = undefined; \
             var a = new Uint16Array(src); a[0] + a[1];"
        ),
        30.0
    );
}

#[test]
fn bigint_ctor_applies_to_primitive_on_object() {
    let mut vm = Vm::new();
    // ECMA-262 §21.2.1.1 step 2: `BigInt(Object(1n))` unwraps via
    // `@@toPrimitive`/`valueOf` through `ToPrimitive(value, number)`.
    assert!(eval_bool(
        &mut vm,
        "var hook = {}; hook[Symbol.toPrimitive] = function () { return 7n; }; \
         BigInt(hook) === 7n;"
    ));
    // Same audit applies to BigInt.asIntN / asUintN arguments.
    assert!(eval_bool(
        &mut vm,
        "var hook = {}; hook[Symbol.toPrimitive] = function () { return 5n; }; \
         BigInt.asIntN(64, hook) === 5n;"
    ));
}

#[test]
fn to_bigint_strict_honors_at_to_primitive_on_object() {
    let mut vm = Vm::new();
    // ECMA-262 §7.1.15 ToBigInt step 1 runs ToPrimitive(argument, number).
    // A `@@toPrimitive` method returning a BigInt must be accepted
    // by TypedArray BigInt element writes — readback verifies via
    // the BigInt64Array's own bit-width-preserving round-trip
    // (BigInt `42n` encodes as the 8-byte little-endian integer 42).
    assert!(eval_bool(
        &mut vm,
        "var hook = {}; \
         hook[Symbol.toPrimitive] = function () { return 42n; }; \
         var a = new BigInt64Array(1); a[0] = hook; \
         a[0] === 42n;"
    ));
}

#[test]
fn big_int64_includes_compares_by_value_not_handle() {
    let mut vm = Vm::new();
    // Every read on a BigInt TypedArray allocates a fresh BigIntId,
    // so handle-equality (`a == b` on JsValue::BigInt) would always
    // miss.  `includes` / `indexOf` / `lastIndexOf` must compare the
    // mathematical value through the BigInt pool.
    assert!(eval_bool(
        &mut vm,
        "var a = new BigInt64Array([1n, 2n, 3n]); a.includes(2n);"
    ));
    assert_eq!(
        eval_number(
            &mut vm,
            "var a = new BigInt64Array([1n, 2n, 3n, 2n]); a.indexOf(2n);"
        ),
        1.0
    );
    assert_eq!(
        eval_number(
            &mut vm,
            "var a = new BigInt64Array([1n, 2n, 3n, 2n]); a.lastIndexOf(2n);"
        ),
        3.0
    );
}

// ---------------------------------------------------------------------------
// C7 — integration: TypedArray ↔ ArrayBuffer ↔ Blob ↔ Request/Response
// ---------------------------------------------------------------------------

#[test]
fn request_body_typed_array_round_trips_via_array_buffer() {
    // Full body pipeline: Uint8Array → Request({ body }) →
    // `.arrayBuffer()` → re-wrap Uint8Array → indexed read.
    // Exercises C2 ctor (ArrayBuffer form), C3 indexed access, and
    // WHATWG Fetch §5 `arrayBuffer()` chain.
    assert_eq!(
        eval_global_number(
            "globalThis.r = 0; \
             var u = new Uint8Array([7, 11, 13, 17, 19]); \
             new Request('http://example.com/', { method: 'POST', body: u }) \
                 .arrayBuffer() \
                 .then(ab => { var v = new Uint8Array(ab); \
                               globalThis.r = v[0] + v[1] + v[2] + v[3] + v[4]; });",
            "r",
        ),
        67.0
    );
}

#[test]
fn typed_array_method_chain_fill_subarray_hof() {
    let mut vm = Vm::new();
    // Combined method coverage: `fill` writes, `subarray` shares
    // buffer, `forEach` iterates, closure captures accumulate —
    // verifies the C4a/C4b surfaces compose correctly.
    assert_eq!(
        eval_number(
            &mut vm,
            "var a = new Int32Array(6); a.fill(3); \
             var sub = a.subarray(1, 5); \
             sub[0] = 10; sub[3] = 40; \
             var sum = 0; sub.forEach(function(v) { sum += v; }); \
             sum;"
        ),
        56.0
    );
}

#[test]
fn blob_array_buffer_read_via_data_view() {
    // Blob init from TypedArray → `.arrayBuffer()` → DataView
    // readback.  Exercises C6 Blob part acceptance + C5 DataView
    // read path in one pipeline.  Big-endian default (spec §25.3.4)
    // is verified by reading the fixed byte sequence
    // [0x01, 0x02, 0x03, 0x04] with `getUint32(0)` (no
    // `littleEndian` arg → BE) and asserting against the
    // BE-interpreted u32 `0x0102_0304`.
    assert_eq!(
        eval_global_number(
            "globalThis.r = 0; \
             var src = new Uint8Array([0x01, 0x02, 0x03, 0x04]); \
             new Blob([src]).arrayBuffer().then(ab => { \
                 var dv = new DataView(ab); \
                 globalThis.r = dv.getUint32(0); \
             });",
            "r",
        ),
        f64::from(0x0102_0304)
    );
}

#[test]
fn structured_clone_nested_views_preserve_sharing_and_isolation() {
    let mut vm = Vm::new();
    // Clone a plain Object containing two views that share one
    // backing buffer, then mutate the original.  Clone must:
    //   (a) preserve the shared buffer across the cloned views,
    //   (b) be isolated from subsequent mutation of the source.
    assert!(eval_bool(
        &mut vm,
        "var buf = new ArrayBuffer(8); \
         var u = new Uint8Array(buf); \
         var dv = new DataView(buf); \
         u[0] = 0xAA; dv.setUint8(4, 0xBB); \
         var wrap = { a: u, b: dv }; \
         var clone = structuredClone(wrap); \
         u[0] = 0x11; dv.setUint8(4, 0x22); \
         var sharing = clone.a.buffer === clone.b.buffer; \
         var isolated = clone.a[0] === 0xAA && clone.b.getUint8(4) === 0xBB; \
         sharing && isolated;"
    ));
}

#[test]
fn overlapping_views_on_shared_buffer_method_composition() {
    let mut vm = Vm::new();
    // Multiple overlapping views on one ArrayBuffer.  Mutations via
    // `set` / indexed assignment on any view are visible through
    // every other view over the same bytes — validates the
    // whole-buffer replace semantics (D3) without detached tracking.
    assert_eq!(
        eval_number(
            &mut vm,
            "var buf = new ArrayBuffer(8); \
             var u8 = new Uint8Array(buf); \
             var u16 = new Uint16Array(buf); \
             u8.set([0x34, 0x12, 0x78, 0x56, 0, 0, 0, 0]); \
             var lo = u16[0]; \
             u16[1] = 0xCAFE; \
             var hi_byte = u8[2]; \
             var copied = new Uint8Array(buf.slice(0, 4)); \
             copied[0] + lo + hi_byte;"
        ),
        // u8[0] via copy = 0x34 ; lo = 0x1234 (LE) ; hi_byte = u8[2] post-write = 0xFE
        f64::from(0x34 + 0x1234 + 0xFE)
    );
}

// ---------------------------------------------------------------------------
// A TypedArray in a prototype chain (§10.4.5.3, §10.4.5.5, §10.4.5.6)
// ---------------------------------------------------------------------------

/// `ta` has one element, 3. Its prototype `p` is an ordinary object with a
/// property 7 for each name asked. `child` and `grand` inherit from `ta`.
const CHAIN: &str = r"
const p = {0: 7, 5: 7, '1.5': 7, '-0': 7, NaN: 7, Infinity: 7, x: 7, '1.50': 7, '+1': 7};
const ta = new Uint8Array([3]);
const buffer = ta.buffer;
Object.setPrototypeOf(ta, p);
const child = Object.create(ta);
const grand = Object.create(child);
const all = [ta, child, grand];
const names = ['0', '5', '1.5', '-0', 'NaN', 'Infinity'];
const numbers = [0, 5, 1.5, -0, NaN, Infinity];
";

fn eval_in_chain(source: &str) -> String {
    let mut vm = Vm::new();
    eval_string(&mut vm, &format!("{CHAIN}{source}"))
}

#[test]
fn numeric_name_ends_at_typed_array_for_has_property() {
    assert_eq!(
        eval_in_chain("all.map(o => names.map(n => n in o).join()).join(';');"),
        ["true,false,false,false,false,false"; 3].join(";"),
    );
}

#[test]
fn numeric_name_ends_at_typed_array_for_get_by_string() {
    assert_eq!(
        eval_in_chain("all.map(o => names.map(n => String(o[n])).join()).join(';');"),
        ["3,undefined,undefined,undefined,undefined,undefined"; 3].join(";"),
    );
}

/// ToString(-0) is "0", so a Number -0 names the element.
#[test]
fn numeric_name_ends_at_typed_array_for_get_by_number() {
    assert_eq!(
        eval_in_chain("all.map(o => numbers.map(n => String(o[n])).join()).join(';');"),
        ["3,undefined,undefined,3,undefined,undefined"; 3].join(";"),
    );
}

#[test]
fn numeric_name_ends_at_typed_array_for_named_get() {
    assert_eq!(
        eval_in_chain("all.map(o => [o.NaN, o.Infinity].map(String).join()).join(';');"),
        ["undefined,undefined"; 3].join(";"),
    );
}

#[test]
fn fraction_without_a_name_ends_at_typed_array() {
    assert_eq!(
        eval_in_chain("all.map(o => String(o[2.25])).join();"),
        "undefined,undefined,undefined",
    );
}

#[test]
fn repeated_reads_do_not_cache_past_typed_array() {
    assert_eq!(
        eval_in_chain(
            "function read(o) { return String(o.NaN); } \
             const plain = Object.create(p); \
             const seen = []; \
             for (let i = 0; i < 3; i++) { \
                 seen.push([plain, ta, child, grand].map(read).join()); \
             } \
             seen.join(';');"
        ),
        ["7,undefined,undefined,undefined"; 3].join(";"),
    );
}

#[test]
fn non_numeric_name_passes_typed_array() {
    assert_eq!(
        eval_in_chain(
            "all.map(o => ['x', '1.50', '+1'].map(n => (n in o) + ':' + o[n]).join()).join(';');"
        ),
        ["true:7,true:7,true:7"; 3].join(";"),
    );
}

#[test]
fn invalid_numeric_write_below_typed_array_creates_nothing() {
    assert_eq!(
        eval_in_chain(
            "for (const n of names.slice(1)) { child[n] = 1; grand[n] = 1; } \
             [Object.keys(child).length, Object.keys(grand).length, \
              names.map(n => p[n]).join()].join(';');"
        ),
        "0;0;7,7,7,7,7,7",
    );
}

#[test]
fn valid_index_write_below_typed_array_creates_own_property() {
    assert_eq!(
        eval_in_chain(
            "child['0'] = 1; \
             [Object.keys(child).join(), child[0], grand[0], ta[0], p[0]].join(';');"
        ),
        "0;1;1;3;7",
    );
}

#[test]
fn detached_typed_array_in_the_chain_ends_the_search_for_an_index() {
    let mut vm = Vm::new();
    let detach = vm.inner.create_native_function("detach", |ctx, _, args| {
        let JsValue::Object(buffer) = args[0] else {
            unreachable!()
        };
        crate::vm::host::array_buffer::array_buffer_detach(ctx.vm, buffer);
        Ok(JsValue::Undefined)
    });
    vm.set_global("detach", JsValue::Object(detach));
    assert_eq!(
        eval_string(
            &mut vm,
            &format!(
                "{CHAIN}detach(buffer); \
                 all.map(o => [0 in o, String(o[0]), String(o['0'])].join()).join(';');"
            )
        ),
        ["false,undefined,undefined"; 3].join(";"),
    );
}

/// `in` asks whether an index is valid (§10.4.5.3) and reads no element.
#[test]
fn has_property_reads_no_element() {
    let mut vm = Vm::new();
    vm.eval(
        "globalThis.big = new BigUint64Array(1); \
         globalThis.words = new Uint32Array(big.buffer); \
         globalThis.below = Object.create(big);",
    )
    .unwrap();
    // The ids of the pool are consecutive, so an entry between the two shows.
    let before = vm.inner.bigints.alloc((1_u64 << 40).into());
    assert_eq!(
        eval_string(
            &mut vm,
            "let all = true; \
             for (let i = 2; i < 50; i++) { words[0] = i; all = all && 0 in big && 0 in below; } \
             String(all);"
        ),
        "true",
    );
    let after = vm.inner.bigints.alloc((1_u64 << 41).into());
    assert_eq!(after.0, before.0 + 1);
}
