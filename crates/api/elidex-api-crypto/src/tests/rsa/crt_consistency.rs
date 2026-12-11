//! The pkcs8 CRT-field consistency (D7 "CRT の整合", delta 5, T-pkcs8-crt): a
//! pkcs8 whose exponent1 / exponent2 / coefficient (or an OtherPrimeInfo's
//! exponent / coefficient) disagree with the values computed from the key is a
//! DataError, as the same material is in a JWK, through one predicate.
//!
//! The keys are the unbalanced two-prime, three-prime and four-prime fixtures
//! of [`super::fixtures`]; the DER and JWK inputs are built here from the
//! fixture values with exactly one field changed (the DER writer is the
//! independent one of `fixtures`), and every changed value stays within the
//! octet length of `n`, so a rejection is the comparison and not the length
//! bound.  The names in the messages are VM-defined text.

use super::fixtures::{
    b64u, pkcs8_wrap, rsa_private_key_der, Fx, MULTI3_2048, MULTI4_2048, OID_RSA_ENCRYPTION,
    PRIMES_U9, UNBALANCED_2048,
};
use super::import_shapes::{
    assert_both_families_sign, declared_fn, import_pkcs8, is_data, is_not_supported,
};
use super::*;

const MALFORMED: &str = "invalid PKCS#8 RSA private key";
const TOO_MANY: &str = "RSA private key has more primes than supported";

/// The big-endian `value + 1` (the carry never leaves the fixture values' width).
fn plus_one(value: &[u8]) -> Vec<u8> {
    let mut out = value.to_vec();
    for octet in out.iter_mut().rev() {
        let (next, carry) = octet.overflowing_add(1);
        *octet = next;
        if !carry {
            return out;
        }
    }
    out.insert(0, 1);
    out
}

/// The big-endian sum `a + b`.
fn be_add(a: &[u8], b: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut carry = 0u16;
    for i in 0..a.len().max(b.len()) {
        let x = a.len().checked_sub(i + 1).map_or(0, |j| u16::from(a[j]));
        let y = b.len().checked_sub(i + 1).map_or(0, |j| u16::from(b[j]));
        let sum = x + y + carry;
        out.push(u8::try_from(sum & 0xFF).expect("one octet"));
        carry = sum >> 8;
    }
    if carry > 0 {
        out.push(1);
    }
    out.reverse();
    out
}

/// The CRT fields of a key as raw bytes: `dp`, `dq`, `qi`, and `(d, t)` per
/// additional prime.
#[derive(Clone)]
struct Crt {
    dp: Vec<u8>,
    dq: Vec<u8>,
    qi: Vec<u8>,
    oth: Vec<[Vec<u8>; 2]>,
}

impl Crt {
    fn of(fx: &Fx) -> Self {
        Crt {
            dp: hex(fx.dp),
            dq: hex(fx.dq),
            qi: hex(fx.qi),
            oth: fx.oth.iter().map(|&(_, d, t)| [hex(d), hex(t)]).collect(),
        }
    }
}

/// `fx`'s pkcs8 with the CRT fields of `crt` (everything else the fixture's).
fn pkcs8_with_crt(fx: &Fx, crt: &Crt) -> Vec<u8> {
    let oth: Vec<[Vec<u8>; 3]> = fx
        .oth
        .iter()
        .zip(&crt.oth)
        .map(|(&(r, _, _), [d, t])| [hex(r), d.clone(), t.clone()])
        .collect();
    let inner = rsa_private_key_der(
        &fx.n_bytes(),
        &fx.e_bytes(),
        &fx.d_bytes(),
        [&hex(fx.primes[0]), &hex(fx.primes[1])],
        [&crt.dp, &crt.dq, &crt.qi],
        &oth,
    );
    pkcs8_wrap(
        OID_RSA_ENCRYPTION,
        Some(super::fixtures::der_null()),
        &inner,
    )
}

/// `fx`'s private JWK with the CRT members of `crt`.
fn jwk_with_crt(fx: &Fx, crt: &Crt) -> JsonWebKey {
    let mut jwk = fx.jwk_private();
    jwk.dp = Some(b64u(&crt.dp));
    jwk.dq = Some(b64u(&crt.dq));
    jwk.qi = Some(b64u(&crt.qi));
    if let Some(oth) = jwk.oth.as_mut() {
        for (info, [d, t]) in oth.iter_mut().zip(&crt.oth) {
            info.d = Some(b64u(d));
            info.t = Some(b64u(t));
        }
    }
    jwk
}

/// The message of a DataError.
fn data_message(err: &AlgorithmError) -> &str {
    match err {
        AlgorithmError::Data(m) => m,
        other => panic!("expected a DataError, got {other:?}"),
    }
}

/// Every single-field change of `fx`'s CRT values (`value + 1`), with the
/// field name the message must carry.
fn single_field_changes(fx: &Fx) -> Vec<(String, Crt)> {
    let base = Crt::of(fx);
    let mut out = Vec::new();
    for (name, set) in [
        ("dp", (|c: &mut Crt| c.dp = plus_one(&c.dp)) as fn(&mut Crt)),
        ("dq", |c: &mut Crt| c.dq = plus_one(&c.dq)),
        ("qi", |c: &mut Crt| c.qi = plus_one(&c.qi)),
    ] {
        let mut crt = base.clone();
        set(&mut crt);
        out.push((name.to_string(), crt));
    }
    for i in 0..base.oth.len() {
        let mut crt = base.clone();
        crt.oth[i][0] = plus_one(&crt.oth[i][0]);
        out.push((format!("oth[{i}].d"), crt));
        let mut crt = base.clone();
        crt.oth[i][1] = plus_one(&crt.oth[i][1]);
        out.push((format!("oth[{i}].t"), crt));
    }
    out
}

/// The RFC 3447 §A.1.2 name of the field a JWK member name stands for.
fn pkcs8_name(jwk: &str) -> String {
    match jwk {
        "dp" => "exponent1".to_owned(),
        "dq" => "exponent2".to_owned(),
        "qi" => "coefficient".to_owned(),
        other => other
            .replace("oth[", "otherPrimeInfos[")
            .replace("].d", "].exponent")
            .replace("].t", "].coefficient"),
    }
}

fn assert_inconsistent(err: &AlgorithmError, name: &str, what: &str) {
    assert!(is_data(err), "{what} {name}: {err:?}");
    let message = data_message(err);
    assert!(
        message.contains(&format!("'{name}'")) && message.contains("inconsistent"),
        "{what} {name}: the message names the field: {message}"
    );
}

#[test]
fn pkcs8_changed_crt_field_is_data_error_naming_it() {
    // (a) the two-prime key: exponent1 / exponent2 / coefficient, one at a time.
    // (b) every entry of the three- and four-prime keys: each entry's d_i and
    // t_i changed one at a time (the message names the entry).
    for (fx, expect) in [(&UNBALANCED_2048, 3), (&MULTI3_2048, 5), (&MULTI4_2048, 7)] {
        let changes = single_field_changes(fx);
        assert_eq!(changes.len(), expect);
        for (name, crt) in changes {
            let err = import_pkcs8(pkcs8_with_crt(fx, &crt)).expect_err("a changed CRT field");
            assert_inconsistent(&err, &pkcs8_name(&name), "pkcs8");
        }
    }
}

#[test]
fn consistent_crt_pkcs8_imports_exports_and_signs() {
    // (c) control: the unchanged fixtures import (through the same decode and
    // comparison), export the same DER byte for byte, and sign / verify, which
    // rebuilds the key through `reconstruct_private`.
    for fx in [&UNBALANCED_2048, &MULTI3_2048, &MULTI4_2048] {
        let der = pkcs8_with_crt(fx, &Crt::of(fx));
        assert_eq!(der, fx.pkcs8(), "the local builder is the fixture's DER");
        let key = import_pkcs8(der.clone()).expect("a consistent key imports");
        let exported =
            expect_raw(crate::ops::export_key(KeyFormat::Pkcs8, &key).expect("pkcs8 export"));
        assert_eq!(exported, der, "pkcs8 round-trips byte for byte");
        assert_both_families_sign(fx);
    }
}

#[test]
fn same_material_same_result_in_pkcs8_and_jwk() {
    // (d) the seven single-field changes of (a) / (b), as JWK members, are the
    // same DataError; the controls import and export one pkcs8 either way.
    for fx in [&UNBALANCED_2048, &MULTI3_2048, &MULTI4_2048] {
        for (name, crt) in single_field_changes(fx) {
            let pkcs8 = import_pkcs8(pkcs8_with_crt(fx, &crt)).expect_err("pkcs8");
            let jwk = import_jwk(jwk_with_crt(fx, &crt)).expect_err("jwk");
            assert_inconsistent(&pkcs8, &pkcs8_name(&name), "pkcs8");
            assert_inconsistent(&jwk, &name, "jwk");
        }
        let from_der = import_pkcs8(fx.pkcs8()).expect("pkcs8 control");
        let from_jwk = import_jwk(jwk_with_crt(fx, &Crt::of(fx))).expect("jwk control");
        let export = |key: &CryptoKeyData| {
            expect_raw(crate::ops::export_key(KeyFormat::Pkcs8, key).expect("pkcs8 export"))
        };
        assert_eq!(export(&from_der), export(&from_jwk));
    }
}

#[test]
fn d_i_is_compared_with_its_a_1_2_value() {
    // (e) d_3 + (r_3 − 1) satisfies the §3.2 congruence and is not the §A.1.2
    // value `d mod (r_3 − 1)`: a DataError in pkcs8 and JWK alike (the §3.2
    // text does not bound d_i; the choice is VM-defined, one issue one way).
    let fx = &MULTI3_2048;
    let mut r_minus_one = hex(fx.oth[0].0);
    *r_minus_one.last_mut().expect("octets") -= 1;
    let mut crt = Crt::of(fx);
    crt.oth[0][0] = be_add(&crt.oth[0][0], &r_minus_one);
    let pkcs8 = import_pkcs8(pkcs8_with_crt(fx, &crt)).expect_err("pkcs8");
    let jwk = import_jwk(jwk_with_crt(fx, &crt)).expect_err("jwk");
    assert_inconsistent(&pkcs8, "otherPrimeInfos[0].exponent", "pkcs8");
    assert_inconsistent(&jwk, "oth[0].d", "jwk");
}

/// A value of `octets` octets (top octet 1, then the bytes of `fill`, zero-padded).
fn long_value(octets: usize, fill: &[u8]) -> Vec<u8> {
    let mut out = vec![0u8; octets];
    out[0] = 1;
    let tail = octets - 1;
    let take = fill.len().min(tail);
    out[octets - take..].copy_from_slice(&fill[fill.len() - take..]);
    out
}

#[test]
fn crt_field_length_bound_order_and_value() {
    // (f) exponent1 of L_n + 1 octets: the length bound's own DataError.
    let fx = &UNBALANCED_2048;
    let l_n = fx.n_bytes().len();
    let mut crt = Crt::of(fx);
    crt.dp = long_value(l_n + 1, &crt.dp);
    let err = import_pkcs8(pkcs8_with_crt(fx, &crt)).expect_err("L_n + 1");
    assert!(is_data(&err) && data_message(&err) == MALFORMED, "{err:?}");
    // u = 9 with an OtherPrimeInfo exponent of L_n + 1 octets: the count first.
    let l_n = PRIMES_U9.n_bytes().len();
    let mut crt = Crt::of(&PRIMES_U9);
    crt.oth[0][0] = long_value(l_n + 1, &crt.oth[0][0]);
    let err = import_pkcs8(pkcs8_with_crt(&PRIMES_U9, &crt)).expect_err("u = 9");
    assert!(
        is_not_supported(&err) && matches!(&err, AlgorithmError::NotSupported(m) if m == TOO_MANY),
        "{err:?}"
    );
    // The bound is L_n, not the octet length of the field's prime (IMP-1):
    // exponent1 of L_p + 1 octets (p is the 160-octet prime, n has 256) reaches
    // the comparison.
    let l_p = hex(fx.primes[0]).len();
    assert!(l_p < fx.n_bytes().len(), "L_p + 1 is within L_n");
    let mut crt = Crt::of(fx);
    crt.dp = long_value(l_p + 1, &crt.dp);
    let err = import_pkcs8(pkcs8_with_crt(fx, &crt)).expect_err("L_p + 1");
    assert_inconsistent(&err, "exponent1", "pkcs8 L_p + 1");
}

#[test]
fn crt_and_decode_have_one_entry_each() {
    // (g) `crt_mismatch(` is called in `validate_jwk_crt` and in
    // `private_key_from_pkcs8` and nowhere else; (h) `decode_rsa_pkcs8(` only in
    // `private_key_from_pkcs8`.  `//` lines are not counted and the inline test
    // modules are skipped.  Control: the expected hits are asserted by name, so
    // a rename leaves a 0-hit difference and fails rather than passing.
    let mut predicate: Vec<(String, String)> = Vec::new();
    let mut decode: Vec<(String, String)> = Vec::new();
    for (path, text) in source_files() {
        let mut current = String::new();
        for line in text.lines() {
            if line.trim_start().starts_with("#[cfg(test)]") {
                break;
            }
            if let Some(name) = declared_fn(line) {
                current = name;
            }
            if line.trim_start().starts_with("//") {
                continue;
            }
            if line.contains("crt_mismatch(") && !line.contains("fn crt_mismatch") {
                predicate.push((path.clone(), current.clone()));
            }
            if line.contains("decode_rsa_pkcs8(") && !line.contains("fn decode_rsa_pkcs8") {
                decode.push((path.clone(), current.clone()));
            }
        }
    }
    predicate.sort();
    let pair = |p: &str, f: &str| (p.to_string(), f.to_string());
    assert_eq!(
        predicate,
        [
            pair("rsa.rs", "private_key_from_pkcs8"),
            pair("rsa/jwk.rs", "validate_jwk_crt")
        ],
        "one predicate, two callers"
    );
    assert_eq!(
        decode,
        [pair("rsa.rs", "private_key_from_pkcs8")],
        "one pkcs8 decode entry"
    );
}
