//! `%TypedArray%` + subclass constructor / identity / prototype / brand-check /
//! indexed-element tests (ECMA-262 §23.2).
//!
//! Covers: constructor dispatch (basic shapes), `BYTES_PER_ELEMENT` on ctor +
//! prototype, prototype chain identity, `@@species` / `@@toStringTag`,
//! generic accessor (`buffer` / `byteOffset` / `byteLength` / `length`) brand
//! checks, and C3 indexed element access.  Prototype method tests live in
//! [`super::tests_typed_array_methods`]; `DataView` ctor / accessor /
//! getter / setter tests in [`super::tests_data_view`];
//! `structuredClone` + integration tests in
//! [`super::tests_typed_array_extras`].

#![cfg(feature = "engine")]

use super::super::value::JsValue;
use super::super::Vm;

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
// Constructor — basic shapes
// ---------------------------------------------------------------------------

#[test]
fn uint8_ctor_zero_length_default() {
    let mut vm = Vm::new();
    assert_eq!(
        eval_number(&mut vm, "var a = new Uint8Array(); a.length;"),
        0.0
    );
}

#[test]
fn uint8_ctor_length_form() {
    let mut vm = Vm::new();
    assert_eq!(
        eval_number(&mut vm, "var a = new Uint8Array(5); a.length;"),
        5.0
    );
    assert_eq!(
        eval_number(&mut vm, "var a = new Uint8Array(5); a.byteLength;"),
        5.0
    );
    assert_eq!(
        eval_number(&mut vm, "var a = new Uint8Array(5); a.byteOffset;"),
        0.0
    );
}

#[test]
fn uint32_ctor_length_form_computes_bytelen() {
    let mut vm = Vm::new();
    // Uint32Array(3): length=3, byteLength=12, BYTES_PER_ELEMENT=4.
    assert_eq!(
        eval_number(&mut vm, "var a = new Uint32Array(3); a.length;"),
        3.0
    );
    assert_eq!(
        eval_number(&mut vm, "var a = new Uint32Array(3); a.byteLength;"),
        12.0
    );
}

#[test]
fn ctor_buffer_form_shares_buffer() {
    let mut vm = Vm::new();
    // Two views over the same ArrayBuffer yield the same
    // `.buffer` identity.
    assert!(eval_bool(
        &mut vm,
        "var b = new ArrayBuffer(16); \
         var v1 = new Uint8Array(b); \
         var v2 = new Uint8Array(b); \
         v1.buffer === v2.buffer;"
    ));
}

#[test]
fn ctor_buffer_form_offset_and_length() {
    let mut vm = Vm::new();
    // Uint8Array(buf, 4, 8) → byteOffset=4, byteLength=8, length=8.
    assert_eq!(
        eval_number(
            &mut vm,
            "var b = new ArrayBuffer(16); \
             var v = new Uint8Array(b, 4, 8); v.byteOffset;"
        ),
        4.0
    );
    assert_eq!(
        eval_number(
            &mut vm,
            "var b = new ArrayBuffer(16); \
             var v = new Uint8Array(b, 4, 8); v.length;"
        ),
        8.0
    );
}

#[test]
fn ctor_buffer_form_misaligned_offset_range_error() {
    let mut vm = Vm::new();
    // Uint32Array requires 4-byte-aligned byteOffset.
    assert!(eval_bool(
        &mut vm,
        "var b = new ArrayBuffer(16); var ok = false; \
         try { new Uint32Array(b, 1); } \
         catch (e) { ok = e instanceof RangeError; } ok;"
    ));
}

#[test]
fn ctor_buffer_form_length_out_of_range() {
    let mut vm = Vm::new();
    assert!(eval_bool(
        &mut vm,
        "var b = new ArrayBuffer(8); var ok = false; \
         try { new Uint8Array(b, 4, 16); } \
         catch (e) { ok = e instanceof RangeError; } ok;"
    ));
}

#[test]
fn ctor_iterable_form_length() {
    let mut vm = Vm::new();
    assert_eq!(
        eval_number(
            &mut vm,
            "var a = new Uint8Array([1, 2, 3, 4, 5]); a.length;"
        ),
        5.0
    );
}

#[test]
fn ctor_typed_array_copies_across_kinds() {
    let mut vm = Vm::new();
    // Uint16Array(2) → 4 bytes; Uint8Array(uint16arr) → length 2
    // (element count, each element coerced).
    assert_eq!(
        eval_number(
            &mut vm,
            "var src = new Uint16Array(2); \
             var dst = new Uint8Array(src); dst.length;"
        ),
        2.0
    );
    // Fresh buffer — NOT the source's buffer.
    assert!(eval_bool(
        &mut vm,
        "var src = new Uint16Array(2); \
         var dst = new Uint8Array(src); dst.buffer !== src.buffer;"
    ));
}

#[test]
fn ctor_bigint_from_number_array_throws_type_error() {
    let mut vm = Vm::new();
    assert!(eval_bool(
        &mut vm,
        "var ok = false; \
         try { new BigInt64Array([1, 2, 3]); } \
         catch (e) { ok = e instanceof TypeError; } ok;"
    ));
}

#[test]
fn ctor_bigint_from_bigint_array_ok() {
    let mut vm = Vm::new();
    assert_eq!(
        eval_number(
            &mut vm,
            "var a = new BigInt64Array([1n, 2n, 3n]); a.length;"
        ),
        3.0
    );
}

#[test]
fn ctor_string_primitive_goes_through_tonumber() {
    let mut vm = Vm::new();
    // The primitive string enters the length branch. Step 9 calls ToIndex; conversion of abc
    // produces NaN and a zero element length. (TypedArray ( ...args ) §23.2.5.1.)
    assert_eq!(eval_number(&mut vm, "new Uint8Array(\"abc\").length;"), 0.0);
}

#[test]
fn ctor_mixes_bigint_typed_array_to_number_throws() {
    let mut vm = Vm::new();
    // Different element types with incompatible content types throw TypeError under step 11.b.
    // (InitializeTypedArrayFromTypedArray §23.2.5.1.2.)
    assert!(eval_bool(
        &mut vm,
        "var src = new BigInt64Array(2); var ok = false; \
         try { new Uint8Array(src); } \
         catch (e) { ok = e instanceof TypeError; } ok;"
    ));
}

// ---------------------------------------------------------------------------
// BYTES_PER_ELEMENT
// ---------------------------------------------------------------------------

#[test]
fn bytes_per_element_on_ctor() {
    let mut vm = Vm::new();
    assert_eq!(eval_number(&mut vm, "Uint8Array.BYTES_PER_ELEMENT;"), 1.0);
    assert_eq!(eval_number(&mut vm, "Int8Array.BYTES_PER_ELEMENT;"), 1.0);
    assert_eq!(
        eval_number(&mut vm, "Uint8ClampedArray.BYTES_PER_ELEMENT;"),
        1.0
    );
    assert_eq!(eval_number(&mut vm, "Int16Array.BYTES_PER_ELEMENT;"), 2.0);
    assert_eq!(eval_number(&mut vm, "Uint16Array.BYTES_PER_ELEMENT;"), 2.0);
    assert_eq!(eval_number(&mut vm, "Int32Array.BYTES_PER_ELEMENT;"), 4.0);
    assert_eq!(eval_number(&mut vm, "Uint32Array.BYTES_PER_ELEMENT;"), 4.0);
    assert_eq!(eval_number(&mut vm, "Float32Array.BYTES_PER_ELEMENT;"), 4.0);
    assert_eq!(eval_number(&mut vm, "Float64Array.BYTES_PER_ELEMENT;"), 8.0);
    assert_eq!(
        eval_number(&mut vm, "BigInt64Array.BYTES_PER_ELEMENT;"),
        8.0
    );
    assert_eq!(
        eval_number(&mut vm, "BigUint64Array.BYTES_PER_ELEMENT;"),
        8.0
    );
}

#[test]
fn bytes_per_element_on_prototype() {
    let mut vm = Vm::new();
    // Instance reads BYTES_PER_ELEMENT from the prototype (own
    // property on Xxx.prototype, spec §23.2.7.1).
    assert_eq!(
        eval_number(&mut vm, "new Uint32Array(0).BYTES_PER_ELEMENT;"),
        4.0
    );
}

#[test]
fn bytes_per_element_is_non_writable() {
    let mut vm = Vm::new();
    // `{writable: false}` — assignment silently fails in sloppy
    // mode; `Object.getOwnPropertyDescriptor(Uint8Array,
    // "BYTES_PER_ELEMENT").writable` is observable.
    assert!(eval_bool(
        &mut vm,
        "var d = Object.getOwnPropertyDescriptor(Uint8Array, \"BYTES_PER_ELEMENT\"); \
         d.writable === false && d.configurable === false && d.enumerable === false;"
    ));
}

// ---------------------------------------------------------------------------
// Prototype chain + identity
// ---------------------------------------------------------------------------

#[test]
fn subclass_prototype_chains_to_typed_array_prototype() {
    let mut vm = Vm::new();
    // `%TypedArray%.prototype` is the parent of every subclass
    // prototype — prove via identity between two subclasses.
    assert!(eval_bool(
        &mut vm,
        "Object.getPrototypeOf(Uint8Array.prototype) === \
         Object.getPrototypeOf(Int8Array.prototype);"
    ));
}

#[test]
fn subclass_ctor_chains_to_abstract_typed_array() {
    let mut vm = Vm::new();
    // `Object.getPrototypeOf(Uint8Array)` IS the abstract
    // `%TypedArray%` function (not `Function.prototype`).  Prove
    // via identity between two subclass ctor prototypes.
    assert!(eval_bool(
        &mut vm,
        "Object.getPrototypeOf(Uint8Array) === Object.getPrototypeOf(Int8Array);"
    ));
}

#[test]
fn abstract_typed_array_ctor_throws_on_call() {
    let mut vm = Vm::new();
    // Step 1 throws TypeError. The VM supplies its own diagnostic text; the test checks the
    // exception type. (%TypedArray% ( ) §23.2.1.1.)
    assert!(eval_bool(
        &mut vm,
        "var ok = false; \
         try { Object.getPrototypeOf(Uint8Array)(); } \
         catch (e) { ok = e instanceof TypeError; } ok;"
    ));
}

#[test]
fn abstract_typed_array_ctor_throws_on_new() {
    let mut vm = Vm::new();
    // `new %TypedArray%()` — new-mode also throws.
    assert!(eval_bool(
        &mut vm,
        "var ok = false; \
         try { new (Object.getPrototypeOf(Uint8Array))(); } \
         catch (e) { ok = e instanceof TypeError; } ok;"
    ));
}

// ---------------------------------------------------------------------------
// @@species + @@toStringTag
// ---------------------------------------------------------------------------

#[test]
fn abstract_typed_array_species_is_identity() {
    let mut vm = Vm::new();
    // `%TypedArray%[@@species]` returns `this`.  Subclasses inherit,
    // so `Uint8Array[@@species] === Uint8Array`.
    assert!(eval_bool(
        &mut vm,
        "Uint8Array[Symbol.species] === Uint8Array;"
    ));
    assert!(eval_bool(
        &mut vm,
        "Int32Array[Symbol.species] === Int32Array;"
    ));
}

#[test]
fn to_string_tag_readable_via_direct_getter() {
    let mut vm = Vm::new();
    // `%TypedArray%.prototype.toString` is identity-equal to
    // `Array.prototype.toString`, which now routes through
    // `.join` (installed in C4b) — so `.toString()` produces
    // comma-separated element output (tested separately in
    // `to_string_invokes_join`).  To observe @@toStringTag
    // directly, fetch the getter off `%TypedArray%.prototype`
    // and invoke it on the instance.
    assert_eq!(
        eval_string(
            &mut vm,
            "var p = Object.getPrototypeOf(Uint8Array.prototype); \
             var g = Object.getOwnPropertyDescriptor(p, Symbol.toStringTag).get; \
             g.call(new Uint8Array());"
        ),
        "Uint8Array"
    );
    assert_eq!(
        eval_string(
            &mut vm,
            "var p = Object.getPrototypeOf(BigInt64Array.prototype); \
             var g = Object.getOwnPropertyDescriptor(p, Symbol.toStringTag).get; \
             g.call(new BigInt64Array());"
        ),
        "BigInt64Array"
    );
}

#[test]
fn to_string_tag_undefined_on_foreign_receiver() {
    let mut vm = Vm::new();
    // Calling the getter with a non-TypedArray `this` yields
    // `undefined`, NOT throw.  `Object.prototype.toString` then
    // falls back to the standard tag path
    // (`[object Object]` here).
    assert!(eval_bool(
        &mut vm,
        "var getter = Object.getOwnPropertyDescriptor(\
             Object.getPrototypeOf(Uint8Array.prototype), \
             Symbol.toStringTag).get; \
         getter.call({}) === undefined;"
    ));
}

// ---------------------------------------------------------------------------
// Getter brand-check
// ---------------------------------------------------------------------------

// ---------------------------------------------------------------------------
// Indexed element access (C3)
// ---------------------------------------------------------------------------

#[test]
fn uint8_write_and_read_roundtrip() {
    let mut vm = Vm::new();
    assert_eq!(
        eval_number(
            &mut vm,
            "var a = new Uint8Array(3); a[0] = 10; a[1] = 20; a[2] = 30; \
             a[0] + a[1] + a[2];"
        ),
        60.0
    );
}

#[test]
fn int8_wraps_overflow() {
    let mut vm = Vm::new();
    // Int8Array wraps via ToInt8 modular: 128 → -128.
    assert_eq!(
        eval_number(&mut vm, "var a = new Int8Array(1); a[0] = 128; a[0];"),
        -128.0
    );
    assert_eq!(
        eval_number(&mut vm, "var a = new Int8Array(1); a[0] = 255; a[0];"),
        -1.0
    );
}

#[test]
fn uint8_wraps_overflow() {
    let mut vm = Vm::new();
    // Uint8Array wraps via ToUint8 modular: 256 → 0.
    assert_eq!(
        eval_number(&mut vm, "var a = new Uint8Array(1); a[0] = 256; a[0];"),
        0.0
    );
    assert_eq!(
        eval_number(&mut vm, "var a = new Uint8Array(1); a[0] = -1; a[0];"),
        255.0
    );
}

#[test]
fn uint8_clamped_rounds_ties_to_even() {
    let mut vm = Vm::new();
    // ToUint8Clamp (§7.1.14 steps 5–9) rounds ties to even.
    //   0.5 → 0, 1.5 → 2, 2.5 → 2, 3.5 → 4, 4.5 → 4.
    assert_eq!(
        eval_number(
            &mut vm,
            "var a = new Uint8ClampedArray(1); a[0] = 0.5; a[0];"
        ),
        0.0
    );
    assert_eq!(
        eval_number(
            &mut vm,
            "var a = new Uint8ClampedArray(1); a[0] = 1.5; a[0];"
        ),
        2.0
    );
    assert_eq!(
        eval_number(
            &mut vm,
            "var a = new Uint8ClampedArray(1); a[0] = 2.5; a[0];"
        ),
        2.0
    );
    assert_eq!(
        eval_number(
            &mut vm,
            "var a = new Uint8ClampedArray(1); a[0] = 3.5; a[0];"
        ),
        4.0
    );
    assert_eq!(
        eval_number(
            &mut vm,
            "var a = new Uint8ClampedArray(1); a[0] = 4.5; a[0];"
        ),
        4.0
    );
}

#[test]
fn uint8_clamped_clamps_extremes() {
    let mut vm = Vm::new();
    assert_eq!(
        eval_number(
            &mut vm,
            "var a = new Uint8ClampedArray(1); a[0] = -10; a[0];"
        ),
        0.0
    );
    assert_eq!(
        eval_number(
            &mut vm,
            "var a = new Uint8ClampedArray(1); a[0] = 1000; a[0];"
        ),
        255.0
    );
    assert_eq!(
        eval_number(
            &mut vm,
            "var a = new Uint8ClampedArray(1); a[0] = NaN; a[0];"
        ),
        0.0
    );
}

#[test]
fn int16_uint16_roundtrip() {
    let mut vm = Vm::new();
    assert_eq!(
        eval_number(&mut vm, "var a = new Int16Array(1); a[0] = 32768; a[0];"),
        -32768.0
    );
    assert_eq!(
        eval_number(&mut vm, "var a = new Uint16Array(1); a[0] = 65536; a[0];"),
        0.0
    );
}

#[test]
fn int32_uint32_roundtrip() {
    let mut vm = Vm::new();
    assert_eq!(
        eval_number(
            &mut vm,
            "var a = new Int32Array(1); a[0] = 2147483648; a[0];"
        ),
        -2_147_483_648.0
    );
    assert_eq!(
        eval_number(&mut vm, "var a = new Uint32Array(1); a[0] = -1; a[0];"),
        4_294_967_295.0
    );
}

#[test]
fn float32_roundtrip_lossy() {
    let mut vm = Vm::new();
    // f32 has 23 bits of mantissa; 1.1 doesn't round-trip exactly
    // but 1.0 / 2.0 do.
    assert_eq!(
        eval_number(&mut vm, "var a = new Float32Array(1); a[0] = 1.0; a[0];"),
        1.0
    );
}

#[test]
fn float64_roundtrip_exact() {
    let mut vm = Vm::new();
    // f64 stores an approximation of 0.1-family decimals, but the
    // stored binary64 value round-trips bit-identically, so the
    // readback compares equal to the source literal.
    assert_eq!(
        eval_number(&mut vm, "var a = new Float64Array(1); a[0] = 1.1; a[0];"),
        1.1
    );
}

#[test]
fn bigint64_write_number_throws_type_error() {
    let mut vm = Vm::new();
    // Writing a Number to BigInt64Array throws per strict ToBigInt
    // (§7.1.15 Table 12 and §10.4.5.18 step 1).
    assert!(eval_bool(
        &mut vm,
        "var a = new BigInt64Array(1); var ok = false; \
         try { a[0] = 1; } \
         catch (e) { ok = e instanceof TypeError; } ok;"
    ));
}

#[test]
fn bigint64_write_bigint_ok() {
    let mut vm = Vm::new();
    // `bi[0] = 5n` → readback `5n`.  BigInt bracket-read returns
    // `JsValue::BigInt`, not a number — we observe via string-coerce.
    assert_eq!(
        eval_string(
            &mut vm,
            "var a = new BigInt64Array(1); a[0] = 5n; \
             String(a[0]);"
        ),
        "5"
    );
}

#[test]
fn bigint64_write_string_coerces() {
    let mut vm = Vm::new();
    // String "123" → ToBigInt → 123n (ECMA-262 §7.1.15 Table 12 calls StringToBigInt).
    assert_eq!(
        eval_string(
            &mut vm,
            "var a = new BigInt64Array(1); a[0] = \"123\"; \
             String(a[0]);"
        ),
        "123"
    );
}

#[test]
fn out_of_range_read_returns_undefined() {
    let mut vm = Vm::new();
    // `u8[5]` on a length-3 array returns undefined, does NOT
    // walk the prototype chain (ECMA-262 §10.4.5.17 step 1).
    assert!(eval_bool(
        &mut vm,
        "var a = new Uint8Array(3); a[5] === undefined;"
    ));
}

#[test]
fn out_of_range_write_is_no_op() {
    let mut vm = Vm::new();
    // §10.4.5.18 step 3 leaves the out-of-range index absent.
    assert!(eval_bool(
        &mut vm,
        "var a = new Uint8Array(3); a[5] = 99; \
         a[5] === undefined;"
    ));
}

#[test]
fn non_canonical_string_key_falls_through_to_prototype() {
    let mut vm = Vm::new();
    // CanonicalNumericIndexString (§7.1.23 steps 2–4) returns undefined
    // for "01" because the number 1 converts back to "1". The write
    // and read therefore access an ordinary property.
    assert_eq!(
        eval_number(
            &mut vm,
            "var a = new Uint8Array(3); a[\"01\"] = 99; a[\"01\"];"
        ),
        99.0
    );
    // Confirm the write did NOT touch the indexed storage at
    // canonical index 1.
    assert_eq!(
        eval_number(&mut vm, "var a = new Uint8Array(3); a[\"01\"] = 99; a[1];"),
        0.0
    );
}

#[test]
fn views_over_same_buffer_share_bytes() {
    let mut vm = Vm::new();
    // Two Uint8Arrays over the same ArrayBuffer: writing through
    // one is visible on the other.
    assert_eq!(
        eval_number(
            &mut vm,
            "var buf = new ArrayBuffer(4); \
             var v1 = new Uint8Array(buf); \
             var v2 = new Uint8Array(buf); \
             v1[0] = 42; v2[0];"
        ),
        42.0
    );
}

#[test]
fn uint16_view_over_uint8_buffer_reads_little_endian() {
    let mut vm = Vm::new();
    // Uint8Array [1, 0] = Uint16 value 1 under LE encoding
    // (the VM sets the agent’s [[LittleEndian]] field to true).
    assert_eq!(
        eval_number(
            &mut vm,
            "var buf = new ArrayBuffer(2); \
             var u8 = new Uint8Array(buf); \
             u8[0] = 1; u8[1] = 0; \
             var u16 = new Uint16Array(buf); u16[0];"
        ),
        1.0
    );
    // The same byte order decodes [0, 0, 0x80, 0x3f] as Float32 1.0.
    assert_eq!(
        eval_number(
            &mut vm,
            "var buf = new ArrayBuffer(4); \
             var u8 = new Uint8Array(buf); \
             u8[0] = 0; u8[1] = 0; u8[2] = 0x80; u8[3] = 0x3f; \
             var f32 = new Float32Array(buf); f32[0];"
        ),
        1.0
    );
}

// The 11 concrete constructors reject bare calls under §23.2.5.1 step 1. The abstract
// intrinsic throws in either mode under §23.2.1.1 step 1.

#[test]
fn typed_array_ctor_requires_new_uint8() {
    super::assert_ctor_requires_new("Uint8Array(8)", "Uint8Array");
}

#[test]
fn typed_array_ctor_requires_new_int8() {
    super::assert_ctor_requires_new("Int8Array(8)", "Int8Array");
}

#[test]
fn typed_array_ctor_requires_new_uint8_clamped() {
    super::assert_ctor_requires_new("Uint8ClampedArray(8)", "Uint8ClampedArray");
}

#[test]
fn typed_array_ctor_requires_new_int16() {
    super::assert_ctor_requires_new("Int16Array(8)", "Int16Array");
}

#[test]
fn typed_array_ctor_requires_new_uint16() {
    super::assert_ctor_requires_new("Uint16Array(8)", "Uint16Array");
}

#[test]
fn typed_array_ctor_requires_new_int32() {
    super::assert_ctor_requires_new("Int32Array(8)", "Int32Array");
}

#[test]
fn typed_array_ctor_requires_new_uint32() {
    super::assert_ctor_requires_new("Uint32Array(8)", "Uint32Array");
}

#[test]
fn typed_array_ctor_requires_new_float32() {
    super::assert_ctor_requires_new("Float32Array(8)", "Float32Array");
}

#[test]
fn typed_array_ctor_requires_new_float64() {
    super::assert_ctor_requires_new("Float64Array(8)", "Float64Array");
}

#[test]
fn typed_array_ctor_requires_new_bigint64() {
    super::assert_ctor_requires_new("BigInt64Array(8)", "BigInt64Array");
}

#[test]
fn typed_array_ctor_requires_new_biguint64() {
    super::assert_ctor_requires_new("BigUint64Array(8)", "BigUint64Array");
}

#[test]
fn conversion_typed_array_store_precedes_index_check() {
    assert!(eval_bool(
        &mut Vm::new(),
        "var a = new Uint8Array(1), n = 0, errors = 0;
         var rhs = {valueOf() { return ++n; }};
         a[-1] = rhs; a[1.5] = rhs; a[2] = rhs; a['-0'] = rhs; a['NaN'] = rhs;
         a[0] = rhs;
         try { a[2] = 1n; } catch(e) { if (e instanceof TypeError) errors++; }
         try { new BigInt64Array(0)[0] = 1; } catch(e) { if (e instanceof TypeError) errors++; }
         n === 6 && a[0] === 6 && errors === 2;"
    ));
}

#[test]
fn conversion_typed_array_named_numeric_key_skips_prototype() {
    assert!(eval_bool(
        &mut Vm::new(),
        "
        var a = new Uint8Array(0), n = 0, v = {valueOf(){return ++n;}};
        Uint8Array.prototype.NaN = 42;
        function write(x) { x.NaN = v; x['NaN'] = v; }
        function read(x) { return x.NaN; }
        var plain = Object.create(Uint8Array.prototype);
        var hidden = read(plain) === 42 && read(a) === undefined;
        write(a); write(a);
        var other = Object.create(a);
        other.NaN = v;
        a.normal = 3;
        hidden && a.NaN === undefined && a.normal === 3 && n === 4 &&
        !Object.prototype.hasOwnProperty.call(other, 'NaN');
    "
    ));
}
