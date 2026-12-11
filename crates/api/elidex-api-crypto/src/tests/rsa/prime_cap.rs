//! The prime-count cap and the bit-length pre-check (D10, delta 4): T-prime-cap,
//! T-prime-bitlen and T-prime-order.  `u_max = 8` is a VM-defined limit (the
//! literals here are never derived from the constant); the pre-check is the
//! RFC 3447 §3.2 necessary condition `Σ(bitlen(r_i) − 1) < bits(n)`.
//!
//! The keys are `PRIMES_U8` / `PRIMES_U9` / `PRIMES_U32` of [`super::fixtures`]
//! (64-bit primes, so the 8-prime key is 512 bits and signs with SHA-256).  The
//! inputs that must be rejected before any crate arithmetic carry placeholder
//! CRT values: the decode reads only n, e, d and the primes.

use super::fixtures::{
    b64h, der_null, pkcs8_wrap, rsa_private_key_der, Fx, OID_RSA_ENCRYPTION, PRIMES_U32, PRIMES_U8,
    PRIMES_U9, SMALL_512,
};
use super::import_shapes::{
    assert_both_families_sign, assert_jwk_is, assert_recovers, declared_fn, import_pkcs8, is_data,
    is_not_supported, word_count,
};
use super::*;

const TOO_MANY: &str = "RSA private key has more primes than supported";
const TOO_LONG: &str = "RSA private key primes are too long for the modulus";

fn is_msg(err: &AlgorithmError, want: &str) -> bool {
    matches!(err, AlgorithmError::NotSupported(m) | AlgorithmError::Data(m) if m == want)
}

/// A pkcs8 of `(n, e, d)` over `primes` (placeholder CRT values; the decode
/// does not read them).
fn pkcs8_of(n: &[u8], e: &[u8], d: &[u8], primes: &[Vec<u8>]) -> Vec<u8> {
    let oth: Vec<[Vec<u8>; 3]> = primes[2..]
        .iter()
        .map(|r| [r.clone(), vec![1], vec![1]])
        .collect();
    let inner = rsa_private_key_der(n, e, d, [&primes[0], &primes[1]], [&[1], &[1], &[1]], &oth);
    pkcs8_wrap(OID_RSA_ENCRYPTION, Some(der_null()), &inner)
}

/// `fx`'s pkcs8 with `primes[idx]` replaced.
fn pkcs8_with_prime(fx: &Fx, idx: usize, prime: &[u8]) -> Vec<u8> {
    let mut primes: Vec<Vec<u8>> = fx.primes.iter().map(|p| hex(p)).collect();
    primes[idx] = prime.to_vec();
    pkcs8_of(&fx.n_bytes(), &fx.e_bytes(), &fx.d_bytes(), &primes)
}

#[test]
fn prime_count_cap_pkcs8_jwk_and_recovery() {
    // (a) pkcs8: u = 8 imports (and signs, both families); u = 9 is NotSupported.
    let ok = import_pkcs8(PRIMES_U8.pkcs8()).expect("u = 8 pkcs8");
    assert_eq!(modulus_length(&ok), 512);
    assert_both_families_sign(&PRIMES_U8);
    let err = import_pkcs8(PRIMES_U9.pkcs8()).expect_err("u = 9 pkcs8");
    assert!(is_not_supported(&err) && is_msg(&err, TOO_MANY), "{err:?}");
    // (b) jwk oth: 6 entries (u = 8) import and export byte-exact; 7 (u = 9) do not.
    let key = import_jwk(PRIMES_U8.jwk_private()).expect("u = 8 jwk");
    assert_jwk_is(&export_jwk_of(&key), &PRIMES_U8);
    let err = import_jwk(PRIMES_U9.jwk_private()).expect_err("u = 9 jwk");
    assert!(is_not_supported(&err) && is_msg(&err, TOO_MANY), "{err:?}");
    // `oth` without p / q: the count still decides (before the all-or-none check).
    let mut jwk = PRIMES_U9.jwk_private();
    (jwk.p, jwk.q, jwk.dp, jwk.dq, jwk.qi) = (None, None, None, None, None);
    let err = import_jwk(jwk).expect_err("u = 9 oth without p / q");
    assert!(is_not_supported(&err), "{err:?}");
    // (c) CRT-less: u = 8 recovers the fixture's primes; u = 9 is NotSupported
    // after the recovery has drawn (the cap is checked at a split, not before).
    assert_recovers(&PRIMES_U8, 41);
    let calls = Cell::new(0);
    let err = import_jwk_with(
        RsaVariant::RsassaPkcs1V15,
        PRIMES_U9.jwk_private_without_crt(),
        counting_seeded(42, &calls),
    )
    .expect_err("u = 9 recovery");
    assert!(is_not_supported(&err) && is_msg(&err, TOO_MANY), "{err:?}");
    assert!(calls.get() > 0, "the seam was called");
    // (e) work bound: u = 32 stops at the cap with at most T·(2·8 − 1) = 960 draws.
    let calls = Cell::new(0);
    let err = import_jwk_with(
        RsaVariant::RsassaPkcs1V15,
        PRIMES_U32.jwk_private_without_crt(),
        counting_seeded(43, &calls),
    )
    .expect_err("u = 32 recovery");
    assert!(is_not_supported(&err), "{err:?}");
    assert!(
        calls.get() <= 960,
        "{} draws exceed the structural bound",
        calls.get()
    );
}

fn export_jwk_of(key: &CryptoKeyData) -> JsonWebKey {
    expect_jwk(crate::ops::export_key(KeyFormat::Jwk, key).expect("jwk export"))
}

#[test]
fn prime_cap_has_one_predicate_and_one_constant() {
    // T-prime-cap (d): `exceeds_max_prime_count(` is called in the pkcs8 decode,
    // `jwk_primes` and the recovery; the constant appears on the definition and
    // in the predicate (`components.rs`) and in the recovery's budget constant
    // and its import (`recover.rs`).  `//` lines are not counted.
    let mut calls: Vec<(String, String)> = Vec::new();
    let mut constants: Vec<String> = Vec::new();
    for (path, text) in source_files() {
        let mut current = String::new();
        for line in text.lines() {
            // The inline unit-test module is last in each file.
            if line.trim_start().starts_with("#[cfg(test)]") {
                break;
            }
            if let Some(name) = declared_fn(line) {
                current = name;
            }
            if line.trim_start().starts_with("//") {
                continue;
            }
            if line.contains("exceeds_max_prime_count(")
                && !line.contains("fn exceeds_max_prime_count")
            {
                calls.push((path.clone(), current.clone()));
            }
            for _ in 0..word_count(line, "MAX_RSA_PRIME_COUNT") {
                constants.push(path.clone());
            }
        }
    }
    calls.sort();
    let want: Vec<(String, String)> = [
        ("rsa/components.rs", "decode_rsa_pkcs8"),
        ("rsa/jwk.rs", "jwk_primes"),
        ("rsa/recover.rs", "recover_with_budget"),
    ]
    .iter()
    .map(|&(p, f)| (p.to_string(), f.to_string()))
    .collect();
    assert_eq!(calls, want, "the three entries share one predicate");
    constants.sort();
    assert_eq!(
        constants,
        [
            "rsa/components.rs",
            "rsa/components.rs",
            "rsa/recover.rs",
            "rsa/recover.rs"
        ],
        "MAX_RSA_PRIME_COUNT: definition + predicate, and the recovery's budget + import"
    );
}

#[test]
fn prime_bit_length_precheck_message() {
    // T-prime-bitlen (a): a 2-prime pkcs8 whose p has bits(n) bits and q = 3
    // (Σ = bits(n), the boundary) reaches the pre-check, whose message differs
    // from the crate's product check.
    let fx = &SMALL_512;
    let der = pkcs8_of(
        &fx.n_bytes(),
        &fx.e_bytes(),
        &fx.d_bytes(),
        &[fx.n_bytes(), vec![3]],
    );
    let err = import_pkcs8(der).expect_err("primes too long");
    assert!(is_data(&err) && is_msg(&err, TOO_LONG), "{err:?}");
    // (b) the same through a JWK with one `oth`: three primes of bits(n) bits.
    let mut jwk = fx.jwk_private();
    let n = b64h(fx.n);
    jwk.p = Some(n.clone());
    jwk.q = Some(n.clone());
    (jwk.dp, jwk.dq, jwk.qi) = (Some("AQ".into()), Some("AQ".into()), Some("AQ".into()));
    jwk.oth = Some(vec![crate::RsaOtherPrimesInfo {
        r: Some(n),
        d: Some("AQ".into()),
        t: Some("AQ".into()),
    }]);
    let err = import_jwk(jwk).expect_err("primes too long");
    assert!(is_data(&err) && is_msg(&err, TOO_LONG), "{err:?}");
}

#[test]
fn prime_cap_comes_before_the_other_prime_checks() {
    let long = vec![0x7fu8; 100];
    // (a) u = 9 with one prime longer than L_n octets: the count first.
    let err = import_pkcs8(pkcs8_with_prime(&PRIMES_U9, 8, &long)).expect_err("u = 9, long prime");
    assert!(is_not_supported(&err), "{err:?}");
    // (b) u = 9 whose primes fail the pre-check (p = n): the count first.
    let err = import_pkcs8(pkcs8_with_prime(&PRIMES_U9, 0, &PRIMES_U9.n_bytes()))
        .expect_err("u = 9, pre-check");
    assert!(is_not_supported(&err), "{err:?}");
    // (c) JWK u = 9 without dq: the count before the all-or-none check.
    let mut jwk = PRIMES_U9.jwk_private();
    jwk.dq = None;
    let err = import_jwk(jwk).expect_err("u = 9 without dq");
    assert!(is_not_supported(&err), "{err:?}");
    // (d) path difference: an even n with u = 9 is a DataError in a JWK (the
    // public key is checked first) and NotSupported in a pkcs8 (the crate checks
    // it after the count).
    let mut n = PRIMES_U9.n_bytes();
    *n.last_mut().expect("octets") &= 0xfe;
    let mut jwk = PRIMES_U9.jwk_private();
    jwk.n = Some(super::fixtures::b64u(&n));
    let err = import_jwk(jwk).expect_err("even n, jwk");
    assert!(is_data(&err), "{err:?}");
    let der = PRIMES_U9.pkcs8_with(&n, &PRIMES_U9.e_bytes(), &PRIMES_U9.d_bytes());
    let err = import_pkcs8(der).expect_err("even n, pkcs8");
    assert!(is_not_supported(&err), "{err:?}");
    // (e) a prime over L_n octets that also fails the pre-check: the length
    // bound (the generic malformed message) comes first.
    let fx = &SMALL_512;
    let der = pkcs8_of(
        &fx.n_bytes(),
        &fx.e_bytes(),
        &fx.d_bytes(),
        &[long, vec![3]],
    );
    let err = import_pkcs8(der).expect_err("long prime");
    assert!(
        is_data(&err) && is_msg(&err, "invalid PKCS#8 RSA private key"),
        "{err:?}"
    );
}
