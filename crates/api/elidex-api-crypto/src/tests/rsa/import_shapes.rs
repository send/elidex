//! The key shapes rsa 0.10 cannot generate and the page-controlled decode
//! bounds: 512-bit keys, unbalanced primes, multi-prime keys, the CRT-less JWK
//! recovery (D10), the length / exponent / modulus limits (D7) and the source
//! scans that pin the decode seam (T-trip-decode).
//!
//! The keys are the fixed fixtures of [`super::fixtures`] (which records the
//! generator, the seeds and the shape of each).  The DER and JWK inputs are
//! built by the independent writer there, never by the code under test.

use super::fixtures::{
    b64h, b64u, hex, minimal, pkcs8_wrap, rsa_private_key_der, spki_der, Fx, BIG_12288, E3_1024,
    K0_2048, K_POW2_2048, MULTI3_2048, MULTI4_2048, OID_RSASSA_PSS, OID_RSA_ENCRYPTION,
    REC_E2P33M1_2048, REC_E65537_2048, SHORT_D_1024, SMALL_512, UNBALANCED_2048, WIDE_K_2048,
};
use super::*;
use crate::key::KeyAlgorithm;
use crate::ops::{export_key, sign, verify};

type Import = Result<CryptoKeyData, AlgorithmError>;

/// Sets one JWK member to a value.
type SetMember = fn(&mut JsonWebKey, String);

fn private_usage(variant: RsaVariant) -> KeyUsage {
    if variant == RsaVariant::RsaOaep {
        KeyUsage::Decrypt
    } else {
        KeyUsage::Sign
    }
}

fn public_usage(variant: RsaVariant) -> KeyUsage {
    if variant == RsaVariant::RsaOaep {
        KeyUsage::Encrypt
    } else {
        KeyUsage::Verify
    }
}

fn import_der(variant: RsaVariant, format: KeyFormat, der: Vec<u8>) -> Import {
    let usage = if format == KeyFormat::Pkcs8 {
        private_usage(variant)
    } else {
        public_usage(variant)
    };
    import_key(
        format,
        import_alg(variant, HashAlgorithm::Sha256),
        true,
        vec![usage],
        KeyData::Raw(der),
        panicking_fill,
    )
}

fn import_pkcs8(der: Vec<u8>) -> Import {
    import_der(RsaVariant::RsassaPkcs1V15, KeyFormat::Pkcs8, der)
}

fn import_spki(der: Vec<u8>) -> Import {
    import_der(RsaVariant::RsassaPkcs1V15, KeyFormat::Spki, der)
}

fn import_jwk_with(
    variant: RsaVariant,
    jwk: JsonWebKey,
    fill: impl FnMut(&mut [u8]) -> Result<(), AlgorithmError>,
) -> Import {
    let usage = if jwk.d.is_some() {
        private_usage(variant)
    } else {
        public_usage(variant)
    };
    import_key(
        KeyFormat::Jwk,
        import_alg(variant, HashAlgorithm::Sha256),
        true,
        vec![usage],
        KeyData::Jwk(Box::new(jwk)),
        fill,
    )
}

/// A JWK import that never draws (a draw panics).
fn import_jwk(jwk: JsonWebKey) -> Import {
    import_jwk_with(RsaVariant::RsassaPkcs1V15, jwk, panicking_fill)
}

fn modulus_length(key: &CryptoKeyData) -> u32 {
    match &key.algorithm {
        KeyAlgorithm::Rsa { modulus_length, .. } => *modulus_length,
        other => panic!("not an RSA key: {other:?}"),
    }
}

fn export_pkcs8(key: &CryptoKeyData) -> Vec<u8> {
    expect_raw(export_key(KeyFormat::Pkcs8, key).expect("pkcs8 export"))
}

fn export_jwk(key: &CryptoKeyData) -> JsonWebKey {
    expect_jwk(export_key(KeyFormat::Jwk, key).expect("jwk export"))
}

fn is_data(err: &AlgorithmError) -> bool {
    matches!(err, AlgorithmError::Data(_))
}

fn is_not_supported(err: &AlgorithmError) -> bool {
    matches!(err, AlgorithmError::NotSupported(_))
}

/// Sign with `private` (imported for `variant`) and verify under the public key
/// of `fx` (imported from its SPKI), for the sign family `variant`.
fn assert_sign_verify(private: &CryptoKeyData, fx: &Fx, variant: RsaVariant) {
    let salt = (variant == RsaVariant::RsaPss).then_some(20);
    let public = import_der(variant, KeyFormat::Spki, fx.spki()).expect("public import");
    let msg = b"import shapes";
    let signature = sign(sign_alg(variant, salt), private, msg, seeded_fill(1)).expect("sign");
    assert!(
        verify(verify_alg(variant, salt), &public, &signature, msg).expect("verify"),
        "{variant:?} signature verifies"
    );
    assert!(
        !verify(verify_alg(variant, salt), &public, &signature, b"other").expect("verify"),
        "control: a different message does not verify"
    );
}

/// [`assert_sign_verify`] for both sign families, importing the private key
/// from its pkcs8 for each.
fn assert_both_families_sign(fx: &Fx) {
    for variant in [RsaVariant::RsassaPkcs1V15, RsaVariant::RsaPss] {
        let private = import_der(variant, KeyFormat::Pkcs8, fx.pkcs8()).expect("private import");
        assert_sign_verify(&private, fx, variant);
    }
}

/// The oth entries of an exported JWK as `(r, d, t)` base64url triples.
fn oth_triples(jwk: &JsonWebKey) -> Vec<(String, String, String)> {
    jwk.oth
        .iter()
        .flatten()
        .map(|o| {
            (
                o.r.clone().expect("oth r"),
                o.d.clone().expect("oth d"),
                o.t.clone().expect("oth t"),
            )
        })
        .collect()
}

/// An exported private JWK carries exactly the members of `fx`.
fn assert_jwk_is(jwk: &JsonWebKey, fx: &Fx) {
    assert_eq!(jwk.n, Some(b64h(fx.n)));
    assert_eq!(jwk.e, Some(b64h(fx.e)));
    assert_eq!(jwk.d, Some(b64h(fx.d)));
    assert_eq!(jwk.p, Some(b64h(fx.primes[0])));
    assert_eq!(jwk.q, Some(b64h(fx.primes[1])));
    assert_eq!(jwk.dp, Some(b64h(fx.dp)));
    assert_eq!(jwk.dq, Some(b64h(fx.dq)));
    assert_eq!(jwk.qi, Some(b64h(fx.qi)));
    let want: Vec<_> = fx
        .oth
        .iter()
        .map(|&(r, d, t)| (b64h(r), b64h(d), b64h(t)))
        .collect();
    assert_eq!(oth_triples(jwk), want, "oth");
}

/// A seam that returns `error` on its `fail_at`-th call (1-based) and fills from
/// a seeded stream before; `calls` counts every call.
fn failing_at<'a>(
    fail_at: u64,
    error: &'a AlgorithmError,
    calls: &'a std::cell::Cell<u64>,
) -> impl FnMut(&mut [u8]) -> Result<(), AlgorithmError> + 'a {
    let mut fill = seeded_fill(0x77);
    move |buf| {
        calls.set(calls.get() + 1);
        if calls.get() == fail_at {
            Err(error.clone())
        } else {
            fill(buf)
        }
    }
}

// ---------------------------------------------------------------------------
// Fixture self-check
// ---------------------------------------------------------------------------

#[test]
fn fixtures_agree_with_the_rsa_crate() {
    // The fixtures come from an independent generator.  The crate, built with the
    // wide-prime policy (the one import uses), must accept every valid one: the
    // product of the primes is n and `d` inverts `e` modulo every `p_i - 1`.
    // (`K_POW2_2048` and `K0_2048` are not valid keys; only their `n` is used.)
    use rsa::traits::PublicKeyParts;
    for fx in [
        &SMALL_512,
        &E3_1024,
        &UNBALANCED_2048,
        &MULTI3_2048,
        &MULTI4_2048,
        &REC_E65537_2048,
        &REC_E2P33M1_2048,
        &WIDE_K_2048,
        &SHORT_D_1024,
        &BIG_12288,
    ] {
        let uint = |h: &str| rsa::BoxedUint::from_be_slice_vartime(&hex(h));
        let primes = fx.primes.iter().map(|p| uint(p)).collect::<Vec<_>>();
        let key = rsa::PrivateKey::from_components_with_wide_primes(
            uint(fx.n),
            uint(fx.e),
            uint(fx.d),
            primes,
        )
        .expect("the crate accepts the fixture");
        assert_eq!(
            key.n().as_ref().to_be_bytes_trimmed_vartime().as_ref(),
            fx.n_bytes().as_slice(),
            "n"
        );
    }
}

// ---------------------------------------------------------------------------
// T-import-small
// ---------------------------------------------------------------------------

#[test]
fn small_512_imports_in_every_format_and_signs() {
    let fx = &SMALL_512;
    let public = import_spki(fx.spki()).expect("spki");
    assert_eq!(modulus_length(&public), 512);
    let public_jwk = import_jwk(fx.jwk_public()).expect("public jwk");
    assert_eq!(modulus_length(&public_jwk), 512);
    assert_eq!(public_jwk.material, public.material);

    let from_pkcs8 = import_pkcs8(fx.pkcs8()).expect("pkcs8");
    assert_eq!(modulus_length(&from_pkcs8), 512);
    let from_jwk = import_jwk(fx.jwk_private()).expect("private jwk");
    assert_eq!(modulus_length(&from_jwk), 512);
    assert_eq!(from_jwk.material, from_pkcs8.material);
    assert_eq!(export_pkcs8(&from_pkcs8), fx.pkcs8());
    assert_jwk_is(&export_jwk(&from_pkcs8), fx);

    assert_sign_verify(&from_pkcs8, fx, RsaVariant::RsassaPkcs1V15);
}

// ---------------------------------------------------------------------------
// T-pkcs8-pss-oid
// ---------------------------------------------------------------------------

#[test]
fn pkcs8_with_the_pss_oid_or_odd_parameters_is_data_error() {
    let fx = &SMALL_512;
    let inner = fx.rsa_private_key_with(&fx.n_bytes(), &fx.e_bytes(), &fx.d_bytes());
    // Control: rsaEncryption + NULL imports.
    let control = pkcs8_wrap(OID_RSA_ENCRYPTION, Some(vec![0x05, 0x00]), &inner);
    assert_eq!(control, fx.pkcs8());
    import_pkcs8(control).expect("control imports");

    let pss = pkcs8_wrap(OID_RSASSA_PSS, Some(vec![0x05, 0x00]), &inner);
    let not_null = pkcs8_wrap(OID_RSA_ENCRYPTION, Some(vec![0x04, 0x00]), &inner);
    let absent = pkcs8_wrap(OID_RSA_ENCRYPTION, None, &inner);
    for (row, der) in [
        ("id-RSASSA-PSS", pss),
        ("parameters not NULL", not_null),
        ("parameters absent", absent),
    ] {
        for variant in [RsaVariant::RsassaPkcs1V15, RsaVariant::RsaPss] {
            let err = import_der(variant, KeyFormat::Pkcs8, der.clone())
                .expect_err(&format!("{row} / {variant:?}"));
            assert!(is_data(&err), "{row} / {variant:?}: {err:?}");
        }
    }
}

// ---------------------------------------------------------------------------
// T-unbalanced
// ---------------------------------------------------------------------------

#[test]
fn unbalanced_primes_import_sign_and_round_trip_byte_exact() {
    let fx = &UNBALANCED_2048;
    // The 3:5 bit-length ratio of the two primes.
    let bits = |h: &str| {
        let b = hex(h);
        8 * u32::try_from(b.len()).expect("short") - b[0].leading_zeros()
    };
    assert_eq!((bits(fx.primes[1]), bits(fx.primes[0])), (768, 1280));

    let from_pkcs8 = import_pkcs8(fx.pkcs8()).expect("unbalanced pkcs8");
    let from_jwk = import_jwk(fx.jwk_private()).expect("unbalanced jwk");
    assert_eq!(from_jwk.material, from_pkcs8.material);
    assert_both_families_sign(fx);
    assert_eq!(export_pkcs8(&from_pkcs8), fx.pkcs8(), "pkcs8 byte for byte");
    assert_jwk_is(&export_jwk(&from_jwk), fx);
}

// ---------------------------------------------------------------------------
// T-multi
// ---------------------------------------------------------------------------

#[test]
fn multi_prime_keys_import_sign_and_export_byte_exact() {
    for fx in [&MULTI3_2048, &MULTI4_2048] {
        let from_pkcs8 = import_pkcs8(fx.pkcs8()).expect("multi-prime pkcs8 (version multi)");
        let from_jwk = import_jwk(fx.jwk_private()).expect("multi-prime jwk (oth)");
        assert_eq!(from_jwk.material, from_pkcs8.material);
        assert_both_families_sign(fx);
        assert_eq!(export_pkcs8(&from_pkcs8), fx.pkcs8());
        let jwk = export_jwk(&from_jwk);
        assert_jwk_is(&jwk, fx);
        assert_eq!(oth_triples(&jwk).len(), fx.primes.len() - 2);
    }
}

#[test]
fn multi_prime_jwk_with_a_changed_oth_d_is_data_error() {
    let mut jwk = MULTI3_2048.jwk_private();
    let oth = jwk.oth.as_mut().expect("oth");
    let mut d = hex(MULTI3_2048.oth[0].1);
    *d.last_mut().expect("octets") ^= 0x02;
    oth[0].d = Some(b64u(&d));
    let err = import_jwk(jwk).expect_err("an inconsistent oth d");
    assert!(is_data(&err), "{err:?}");
}

// ---------------------------------------------------------------------------
// T-recover
// ---------------------------------------------------------------------------

/// Import the CRT-less JWK of `fx` over a seeded seam and check the recovered
/// key: it signs, and exports exactly the members of `fx`.
fn assert_recovers(fx: &Fx, seed: u64) -> CryptoKeyData {
    let key = import_jwk_with(
        RsaVariant::RsassaPkcs1V15,
        fx.jwk_private_without_crt(),
        seeded_fill(seed),
    )
    .expect("the CRT-less JWK imports");
    assert_sign_verify(&key, fx, RsaVariant::RsassaPkcs1V15);
    assert_jwk_is(&export_jwk(&key), fx);
    key
}

#[test]
fn recover_two_primes_with_e_3() {
    assert_recovers(&E3_1024, 1);
}

#[test]
fn recover_three_and_four_primes() {
    assert_recovers(&MULTI3_2048, 2);
    assert_recovers(&MULTI4_2048, 3);
}

#[test]
fn recover_unbalanced_primes_for_two_exponents() {
    // T-recover (c): e = 65537 and e = 2^33 - 1, 2048-bit n, unbalanced primes,
    // d = e^-1 mod phi(n); the recovered primes and CRT values equal the
    // fixture's (made by the independent generator).  The plan's second oracle,
    // the rsa crate's own recovery (`from_components(n, e, d, vec![])`), cannot
    // answer here: it applies the half-width policy and returns `InvalidPrime`
    // for these primes (reported to the driver, F10).
    for fx in [&REC_E65537_2048, &REC_E2P33M1_2048] {
        // d has exactly L_n octets (the decode bound's upper edge).
        assert_eq!(fx.d_bytes().len(), fx.n_bytes().len());
        let key = assert_recovers(fx, 4);
        assert_eq!(modulus_length(&key), 2048);
    }
}

#[test]
fn recover_rejects_a_d_with_a_flipped_bit() {
    // d is odd and < n still, but no longer inverts e: the recovered factors
    // (if any) do not validate.
    let fx = &E3_1024;
    let mut d = fx.d_bytes();
    let last = d.len() - 1;
    d[last] ^= 0x20;
    let mut jwk = fx.jwk_private_without_crt();
    jwk.d = Some(b64u(&d));
    let err = import_jwk_with(RsaVariant::RsassaPkcs1V15, jwk, seeded_fill(5))
        .expect_err("a corrupted d");
    assert!(is_data(&err), "{err:?}");
}

// ---------------------------------------------------------------------------
// T-recover-errors / -seam-op / -pubcheck / -k-pow2 / -k0 / -wide-k
// ---------------------------------------------------------------------------

#[test]
fn recover_front_checks_reject_without_drawing() {
    // d = 0, d = n (odd, in n's precision: only the range check rejects it) and
    // an even d: DataError, and the seam (a panic) is never called.
    let fx = &E3_1024;
    let n = fx.n_bytes();
    let mut even = fx.d_bytes();
    let last = even.len() - 1;
    even[last] ^= 0x01;
    assert_eq!(
        n.last().expect("octets") & 1,
        1,
        "n is odd, so d = n is odd"
    );
    for (row, d) in [("d = 0", vec![0u8]), ("d = n", n), ("d even", even)] {
        let mut jwk = fx.jwk_private_without_crt();
        jwk.d = Some(b64u(&d));
        let err = import_jwk(jwk).expect_err(row);
        assert!(is_data(&err), "{row}: {err:?}");
    }
}

#[test]
fn recover_seam_failure_is_the_seams_own_error() {
    // T-recover-errors (the Nth draw) and T-recover-seam-op: the error is the
    // seam's OperationError itself, never a DataError.
    let seam_error = AlgorithmError::Operation("OS CSPRNG failure (test)".into());
    for fail_at in [1u64, 2, 7] {
        let calls = std::cell::Cell::new(0);
        let fill = failing_at(fail_at, &seam_error, &calls);
        let err = import_jwk_with(
            RsaVariant::RsassaPkcs1V15,
            E3_1024.jwk_private_without_crt(),
            fill,
        )
        .expect_err("a failing seam stops the import");
        assert_eq!(err, seam_error, "fail_at {fail_at}");
        assert!(!is_data(&err));
        assert_eq!(calls.get(), fail_at, "no draw after the failure");
    }
}

#[test]
fn recover_public_checks_run_before_the_recovery() {
    // T-recover-pubcheck: both inputs are rejected by the public-key checks and
    // never reach the recovery (the seam is a panic, and a k = 0 would panic).
    let n_2048 = REC_E65537_2048.n_bytes();
    // (a) e = 1, d = 1.
    let mut jwk = REC_E65537_2048.jwk_private_without_crt();
    jwk.e = Some(b64u(&[1]));
    jwk.d = Some(b64u(&[1]));
    assert_eq!(jwk.n, Some(b64u(&n_2048)));
    let err = import_jwk(jwk).expect_err("e = 1");
    assert!(is_data(&err), "{err:?}");
    // (b) e >= n: n = 3233 = 61 * 53, e = 3235, d = 1.
    let jwk = JsonWebKey {
        kty: Some("RSA".to_string()),
        n: Some(b64u(&3233u32.to_be_bytes())),
        e: Some(b64u(&3235u32.to_be_bytes())),
        d: Some(b64u(&[1])),
        ..Default::default()
    };
    let err = import_jwk(jwk).expect_err("e >= n");
    assert!(is_data(&err), "{err:?}");
}

#[test]
fn recover_cap_applies_to_crt_less_jwks_only() {
    // T-recover-cap (D10 "recovery ceiling"): the seam panics, so no recovery
    // work runs for any row.
    // `2^bits - 1` (odd) or `2^bits - 2` (even), big-endian, with `bits` bits.
    let all_ones = |bits: usize, last_bit_clear: bool| {
        let mut v = vec![0xffu8; bits.div_ceil(8)];
        v[0] = 0xffu8 >> (v.len() * 8 - bits);
        if last_bit_clear {
            *v.last_mut().expect("octets") &= 0xfe;
        }
        assert_eq!(bit_len(&v) as usize, bits);
        v
    };
    let jwk_of = |n: &[u8]| JsonWebKey {
        kty: Some("RSA".to_string()),
        n: Some(b64u(n)),
        e: Some(b64u(&[1, 0, 1])),
        d: Some(b64u(&[2])),
        ..Default::default()
    };
    // (a) inside: 8192 bits passes the cap, then the k-is-odd front check.
    let err = import_jwk(jwk_of(&all_ones(8192, false))).expect_err("8192 bits");
    assert!(is_data(&err), "8192 bits: {err:?}");
    // (b) outside: 8193 and 16384 bits (inside the import ceiling).
    for bits in [8193, 16384] {
        let err = import_jwk(jwk_of(&all_ones(bits, false))).expect_err("over the cap");
        assert!(is_not_supported(&err), "{bits} bits: {err:?}");
    }
    // (c) CRT-carrying JWK and pkcs8 are not capped; the same key without CRT is.
    let fx = &BIG_12288;
    for (row, key) in [
        ("crt jwk", import_jwk(fx.jwk_private())),
        ("pkcs8", import_pkcs8(fx.pkcs8())),
    ] {
        assert_eq!(modulus_length(&key.expect(row)), 12288, "{row}");
    }
    let err = import_jwk(fx.jwk_private_without_crt()).expect_err("crt-less 12288");
    assert!(is_not_supported(&err), "{err:?}");
    // (d) order: the public-key check (even n) comes before the cap.
    let err = import_jwk(jwk_of(&all_ones(8193, true))).expect_err("even n");
    assert!(is_data(&err), "{err:?}");
}

/// `a < b` for big-endian values (leading zeros ignored).
fn be_lt(a: &[u8], b: &[u8]) -> bool {
    let (a, b) = (minimal(a), minimal(b));
    (a.len(), a) < (b.len(), b)
}

fn bit_len(bytes: &[u8]) -> u32 {
    let m = minimal(bytes);
    m.first().map_or(0, |b| {
        8 * (u32::try_from(m.len()).expect("short") - 1) + 8 - b.leading_zeros()
    })
}

#[test]
fn recover_k_a_power_of_two_is_data_error_without_panic() {
    // T-recover-k-pow2: e = 3, d = (2^(W+1) + 1) / 3, so k = 2^(W+1).
    let fx = &K_POW2_2048;
    let (n, d) = (fx.n_bytes(), fx.d_bytes());
    assert_eq!(bit_len(&n), 2048);
    assert!(n[0] >= 0xC0, "n >= 3 * 2^(W-2)");
    assert!(be_lt(&d, &n), "d < n");
    let err = import_jwk_with(
        RsaVariant::RsassaPkcs1V15,
        fx.jwk_private_without_crt(),
        seeded_fill(6),
    )
    .expect_err("no valid key has this k");
    assert!(is_data(&err), "{err:?}");
}

#[test]
fn recover_k_that_wraps_to_zero_at_the_modulus_width_is_data_error() {
    // T-recover-k0: d = e^-1 mod 2^W < n, so e * d - 1 = 0 mod 2^W.
    let fx = &K0_2048;
    let (n, d) = (fx.n_bytes(), fx.d_bytes());
    assert_eq!(bit_len(&n), 2048);
    assert!(be_lt(&d, &n), "d < n");
    let err = import_jwk_with(
        RsaVariant::RsassaPkcs1V15,
        fx.jwk_private_without_crt(),
        seeded_fill(7),
    )
    .expect_err("no valid key has this k");
    assert!(is_data(&err), "{err:?}");
}

#[test]
fn recover_wide_k_keys_recover_their_primes() {
    // T-recover-wide-k: e * d exceeds W bits.
    let fx = &WIDE_K_2048;
    assert_eq!(bit_len(&fx.n_bytes()), 2048);
    assert_recovers(fx, 8);
    assert_recovers(&REC_E65537_2048, 9);
}

// ---------------------------------------------------------------------------
// T-normalize
// ---------------------------------------------------------------------------

#[test]
fn normalize_zero_and_even_components_are_data_errors() {
    // (a) n = 0.
    let mut jwk = SMALL_512.jwk_public();
    jwk.n = Some(b64u(&[0]));
    assert!(is_data(&import_jwk(jwk).expect_err("n = 0")));
    let err = import_spki(spki_der(&[0], &[1, 0, 1])).expect_err("spki n = 0");
    assert!(is_data(&err), "{err:?}");
    let err = import_pkcs8(SMALL_512.pkcs8_with(&[0], &SMALL_512.e_bytes(), &SMALL_512.d_bytes()))
        .expect_err("pkcs8 n = 0");
    assert!(is_data(&err), "{err:?}");
    // (b) an even prime p = 6 with q = 7: n = 42.
    let (n, e, d) = ([42u8], [5u8], [5u8]);
    let jwk = JsonWebKey {
        kty: Some("RSA".to_string()),
        n: Some(b64u(&n)),
        e: Some(b64u(&e)),
        d: Some(b64u(&d)),
        p: Some(b64u(&[6])),
        q: Some(b64u(&[7])),
        dp: Some(b64u(&[1])),
        dq: Some(b64u(&[1])),
        qi: Some(b64u(&[1])),
        ..Default::default()
    };
    assert!(is_data(&import_jwk(jwk).expect_err("even p")));
    let der = pkcs8_wrap(
        OID_RSA_ENCRYPTION,
        Some(vec![0x05, 0x00]),
        &rsa_private_key_der(&n, &e, &d, [&[6], &[7]], [&[1], &[1], &[1]], &[]),
    );
    assert!(is_data(&import_pkcs8(der).expect_err("even p, pkcs8")));
}

#[test]
fn normalize_short_d_keys_import_with_a_narrower_precision() {
    // (c) d is shorter than n by more than a limb: its width (octets rounded up
    // to a limb) is below the width of n, the shape rsa's `try_resize` and the
    // recovery's `resize` must handle.
    let fx = &SHORT_D_1024;
    let (n_octets, d_octets) = (fx.n_bytes().len(), fx.d_bytes().len());
    let limbs = |octets: usize| (octets * 8).div_ceil(crypto_bigint::Limb::BITS as usize);
    assert!(
        limbs(d_octets) < limbs(n_octets),
        "d reads at fewer limbs than n ({d_octets} vs {n_octets} octets)"
    );
    let from_pkcs8 = import_pkcs8(fx.pkcs8()).expect("short d, pkcs8");
    let from_jwk = import_jwk(fx.jwk_private()).expect("short d, jwk");
    assert_eq!(from_jwk.material, from_pkcs8.material);
    assert_eq!(export_pkcs8(&from_pkcs8), fx.pkcs8(), "minimal encodings");
    assert_jwk_is(&export_jwk(&from_jwk), fx);
    assert_recovers(fx, 10);
}

#[test]
fn normalize_d_equal_to_n_is_data_error_on_every_path() {
    // (d) d = n at L_n octets: the crate's d < n check (CRT-ful JWK, pkcs8) or
    // the recovery's front check (CRT-less).
    let fx = &E3_1024;
    let n = fx.n_bytes();
    let mut jwk = fx.jwk_private();
    jwk.d = Some(b64u(&n));
    assert!(is_data(&import_jwk(jwk).expect_err("jwk d = n")));
    let der = fx.pkcs8_with(&n, &fx.e_bytes(), &n);
    assert!(is_data(&import_pkcs8(der).expect_err("pkcs8 d = n")));
    let mut jwk = fx.jwk_private_without_crt();
    jwk.d = Some(b64u(&n));
    assert!(is_data(&import_jwk(jwk).expect_err("crt-less d = n")));
}

fn with_leading(first: u8, bytes: &[u8]) -> Vec<u8> {
    let mut out = vec![first];
    out.extend_from_slice(bytes);
    out
}

#[test]
fn normalize_length_bound_import_boundaries() {
    // (e) L_n + 1 octets of d or qi is a DataError on every path; L_n octets of
    // d is a valid key; an L_n-octet qi >= p is the consistency check's error.
    let fx = &REC_E65537_2048;
    let (n, e, d) = (fx.n_bytes(), fx.e_bytes(), fx.d_bytes());
    assert_eq!(d.len(), n.len(), "d has exactly L_n octets");
    import_jwk(fx.jwk_private()).expect("L_n octets of d imports");
    import_pkcs8(fx.pkcs8()).expect("L_n octets of d imports (pkcs8)");

    let long_d = with_leading(1, &d);
    let mut jwk = fx.jwk_private();
    jwk.d = Some(b64u(&long_d));
    assert!(is_data(&import_jwk(jwk).expect_err("jwk d, L_n + 1")));
    let mut jwk = fx.jwk_private();
    jwk.qi = Some(b64u(&with_leading(1, &hex(fx.qi))));
    assert!(is_data(&import_jwk(jwk).expect_err("jwk qi, L_n + 1")));
    assert!(is_data(
        &import_pkcs8(fx.pkcs8_with(&n, &e, &long_d)).expect_err("pkcs8 d, L_n + 1")
    ));
    let mut jwk = fx.jwk_private();
    jwk.qi = Some(b64u(&n));
    assert!(is_data(&import_jwk(jwk).expect_err("qi >= p, L_n octets")));
}

#[test]
fn normalize_modulus_bound_boundaries() {
    // (f) n = 2^16384 - 1 imports; n = 2^16384 + 1 is NotSupported on every path.
    let e = [1u8, 0, 1];
    let max_n = vec![0xFFu8; 2048];
    let key = import_spki(spki_der(&max_n, &e)).expect("spki, 16384 bits");
    assert_eq!(modulus_length(&key), 16384);
    let mut jwk = SMALL_512.jwk_public();
    (jwk.n, jwk.e) = (Some(b64u(&max_n)), Some(b64u(&e)));
    assert_eq!(modulus_length(&import_jwk(jwk).expect("jwk")), 16384);

    let mut over_n = vec![0u8; 2049];
    over_n[0] = 1;
    over_n[2048] = 1;
    let err = import_spki(spki_der(&over_n, &e)).expect_err("spki over");
    assert!(is_not_supported(&err), "{err:?}");
    let mut jwk = SMALL_512.jwk_public();
    (jwk.n, jwk.e) = (Some(b64u(&over_n)), Some(b64u(&e)));
    let err = import_jwk(jwk).expect_err("jwk over");
    assert!(is_not_supported(&err), "{err:?}");
    let err = import_pkcs8(SMALL_512.pkcs8_with(&over_n, &e, &SMALL_512.d_bytes()))
        .expect_err("pkcs8 over");
    assert!(is_not_supported(&err), "{err:?}");
}

#[test]
fn normalize_exponent_length_is_rejected_without_reading_the_value() {
    // (g) e = 2^40 + 1 (6 octets) is NotSupported on every path.
    let fx = &SMALL_512;
    let e = [1u8, 0, 0, 0, 0, 1];
    let err = import_spki(spki_der(&fx.n_bytes(), &e)).expect_err("spki");
    assert!(is_not_supported(&err), "{err:?}");
    let mut jwk = fx.jwk_public();
    jwk.e = Some(b64u(&e));
    assert!(is_not_supported(&import_jwk(jwk).expect_err("jwk")));
    let err = import_pkcs8(fx.pkcs8_with(&fx.n_bytes(), &e, &fx.d_bytes())).expect_err("pkcs8");
    assert!(is_not_supported(&err), "{err:?}");
}

#[test]
fn zero_components_are_data_errors_on_every_import_path() {
    // A zero value decodes to a 0-limb `BoxedUint`: no import path may panic on
    // it, whichever member it is.
    let fx = &MULTI3_2048;
    let zero = b64u(&[0]);
    let members: [(&str, SetMember); 8] = [
        ("n", |j, v| j.n = Some(v)),
        ("e", |j, v| j.e = Some(v)),
        ("d", |j, v| j.d = Some(v)),
        ("p", |j, v| j.p = Some(v)),
        ("q", |j, v| j.q = Some(v)),
        ("dp", |j, v| j.dp = Some(v)),
        ("dq", |j, v| j.dq = Some(v)),
        ("qi", |j, v| j.qi = Some(v)),
    ];
    for (name, set) in members {
        let mut jwk = fx.jwk_private();
        set(&mut jwk, zero.clone());
        let err = import_jwk(jwk).expect_err(name);
        assert!(is_data(&err), "jwk {name} = 0: {err:?}");
    }
    for which in 0..3 {
        let mut jwk = fx.jwk_private();
        let oth = &mut jwk.oth.as_mut().expect("oth")[0];
        match which {
            0 => oth.r = Some(zero.clone()),
            1 => oth.d = Some(zero.clone()),
            _ => oth.t = Some(zero.clone()),
        }
        let err = import_jwk(jwk).expect_err("oth member = 0");
        assert!(is_data(&err), "oth[{which}] = 0: {err:?}");
    }
    let (n, e, d) = (fx.n_bytes(), fx.e_bytes(), fx.d_bytes());
    for (row, der) in [
        ("e", fx.pkcs8_with(&n, &[0], &d)),
        ("d", fx.pkcs8_with(&n, &e, &[0])),
        (
            "p",
            pkcs8_wrap(
                OID_RSA_ENCRYPTION,
                Some(vec![0x05, 0x00]),
                &rsa_private_key_der(
                    &n,
                    &e,
                    &d,
                    [&[0], &hex(fx.primes[1])],
                    [&hex(fx.dp), &hex(fx.dq), &hex(fx.qi)],
                    &fx.oth_bytes(),
                ),
            ),
        ),
    ] {
        let err = import_pkcs8(der).expect_err(row);
        assert!(is_data(&err), "pkcs8 {row} = 0: {err:?}");
    }
    let err = import_spki(spki_der(&n, &[0])).expect_err("spki e = 0");
    assert!(is_data(&err), "{err:?}");
    let mut jwk = fx.jwk_public();
    jwk.e = Some(zero);
    assert!(is_data(&import_jwk(jwk).expect_err("public jwk e = 0")));
}

// ---------------------------------------------------------------------------
// T-e-cap-shared (the import half; the generate half is in `keygen`)
// ---------------------------------------------------------------------------

#[test]
fn exponent_cap_boundary_is_the_same_on_every_import_path() {
    let fx = &REC_E2P33M1_2048;
    assert_eq!(fx.e_bytes(), [1, 0xFF, 0xFF, 0xFF, 0xFF], "2^33 - 1");
    let over = [2u8, 0, 0, 0, 0]; // 2^33, even: the cap check comes first.
    let (n, d) = (fx.n_bytes(), fx.d_bytes());

    // At the cap: every path passes it and imports the 2048-bit key.
    assert_eq!(modulus_length(&import_spki(fx.spki()).expect("spki")), 2048);
    assert_eq!(
        modulus_length(&import_pkcs8(fx.pkcs8()).expect("pkcs8")),
        2048
    );
    assert_eq!(
        modulus_length(&import_jwk(fx.jwk_public()).expect("public jwk")),
        2048
    );
    assert_eq!(
        modulus_length(&import_jwk(fx.jwk_private()).expect("private jwk")),
        2048
    );

    // One above: NotSupported on every path.
    let mut public = fx.jwk_public();
    public.e = Some(b64u(&over));
    let mut private = fx.jwk_private();
    private.e = Some(b64u(&over));
    for (row, err) in [
        ("spki", import_spki(spki_der(&n, &over))),
        ("pkcs8", import_pkcs8(fx.pkcs8_with(&n, &over, &d))),
        ("public jwk", import_jwk(public)),
        ("private jwk", import_jwk(private)),
    ] {
        let err = err.expect_err(row);
        assert!(is_not_supported(&err), "{row}: {err:?}");
    }
}

// ---------------------------------------------------------------------------
// T-trip-decode
// ---------------------------------------------------------------------------

/// Every `.rs` file under `dir` except `src/tests/`, as (path relative to `src`,
/// text).
fn source_files(dir: &std::path::Path, root: &std::path::Path, out: &mut Vec<(String, String)>) {
    for entry in std::fs::read_dir(dir).expect("read src dir") {
        let path = entry.expect("dir entry").path();
        if path.is_dir() {
            if path == root.join("tests") {
                continue;
            }
            source_files(&path, root, out);
        } else if path.extension() == Some(std::ffi::OsStr::new("rs")) {
            let rel = path
                .strip_prefix(root)
                .expect("under src")
                .to_string_lossy()
                .replace('\\', "/");
            out.push((rel, std::fs::read_to_string(&path).expect("read source")));
        }
    }
}

fn is_ident_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// The name after the first `fn ` token of `line`, if it declares a function.
fn declared_fn(line: &str) -> Option<String> {
    let mut rest = line;
    let mut offset = 0;
    while let Some(i) = rest.find("fn ") {
        let before_ok = line[..offset + i]
            .chars()
            .next_back()
            .is_none_or(|c| !is_ident_char(c));
        let name: String = rest[i + 3..]
            .chars()
            .take_while(|&c| is_ident_char(c))
            .collect();
        if before_ok && !name.is_empty() {
            return Some(name);
        }
        offset += i + 3;
        rest = &rest[i + 3..];
    }
    None
}

/// Occurrences of `needle` followed by the rest of the identifier (`\w*`).
fn identifiers_starting_with(line: &str, needle: &str) -> Vec<String> {
    line.match_indices(needle)
        .filter(|(i, _)| {
            line[..*i]
                .chars()
                .next_back()
                .is_none_or(|c| !is_ident_char(c))
        })
        .map(|(i, _)| {
            line[i..]
                .chars()
                .take_while(|&c| is_ident_char(c))
                .collect::<String>()
        })
        .collect()
}

/// Occurrences of the whole word `word`.
fn word_count(line: &str, word: &str) -> usize {
    identifiers_starting_with(line, word)
        .iter()
        .filter(|id| id.as_str() == word)
        .count()
}

#[test]
fn decode_constructors_and_the_exponent_cap_have_one_home_each() {
    // D7 "length bound": every `BoxedUint` big-endian constructor whose precision
    // comes from the slice length is called in exactly two functions, each once;
    // the exponent cap's constant appears only inside `exceeds_max_pub_exponent`.
    // A hit elsewhere bypasses the stripped-slice bound (D7 "長さの上限").
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    source_files(&root, &root, &mut files);
    assert!(files.len() > 10, "the scan reads the source tree");

    // (a) constructors: (file, fn, identifier).
    let mut constructor_hits: Vec<(String, String, String)> = Vec::new();
    // (b) MAX_PUB_EXPONENT: (file, fn).
    let mut cap_hits: Vec<(String, String)> = Vec::new();
    for (path, text) in &files {
        let mut current = String::new();
        for line in text.lines() {
            if let Some(name) = declared_fn(line) {
                current = name;
            }
            if line.trim_start().starts_with("//") {
                continue;
            }
            for prefix in ["from_be_slice", "from_le_slice"] {
                for id in identifiers_starting_with(line, prefix) {
                    constructor_hits.push((path.clone(), current.clone(), id));
                }
            }
            if line.contains("BoxedUint::from_be_bytes") {
                constructor_hits.push((path.clone(), current.clone(), "from_be_bytes".into()));
            }
            for _ in 0..word_count(line, "MAX_PUB_EXPONENT") {
                cap_hits.push((path.clone(), current.clone()));
            }
        }
    }

    let allowed = [
        ("rsa/components.rs", "decode_uint", "from_be_slice_vartime"),
        (
            "rsa.rs",
            "generate_with_draw_budget",
            "from_be_slice_vartime",
        ),
    ];
    for hit in &constructor_hits {
        assert!(
            allowed
                .iter()
                .any(|&(p, f, id)| (p, f, id) == (&*hit.0, &*hit.1, &*hit.2)),
            "{hit:?}: a BoxedUint constructor that derives its precision from the slice \
             length outside the stripped-slice bound of `decode_uint` (plan D7, length bound)"
        );
    }
    // Control: each allowed function has exactly one hit, so a renamed function
    // or constructor cannot leave the scan empty.
    for &(p, f, id) in &allowed {
        let n = constructor_hits
            .iter()
            .filter(|h| (&*h.0, &*h.1, &*h.2) == (p, f, id))
            .count();
        assert_eq!(n, 1, "{p}::{f} `{id}` must appear exactly once");
    }

    assert!(
        !cap_hits.is_empty(),
        "control: MAX_PUB_EXPONENT is found in the source"
    );
    for hit in &cap_hits {
        assert_eq!(
            (&*hit.0, &*hit.1),
            ("rsa/components.rs", "exceeds_max_pub_exponent"),
            "MAX_PUB_EXPONENT outside the shared exponent predicate: generate and import must \
             go through `exceeds_max_pub_exponent` (plan D7, exponent check)"
        );
    }
}

#[test]
fn scan_helpers_find_known_hits() {
    // Controls for the scan above: the helpers match what they must.
    assert_eq!(
        declared_fn("pub(super) fn decode_uint(b: &[u8])"),
        Some("decode_uint".into())
    );
    assert_eq!(declared_fn("    let f = |x| x;"), None);
    assert_eq!(
        identifiers_starting_with("BoxedUint::from_be_slice_vartime(x)", "from_be_slice"),
        vec!["from_be_slice_vartime".to_string()]
    );
    assert!(identifiers_starting_with("u32::from_be_bytes(x)", "from_be_slice").is_empty());
    assert_eq!(
        word_count(
            "a MAX_PUB_EXPONENT b MAX_PUB_EXPONENT_X",
            "MAX_PUB_EXPONENT"
        ),
        1
    );
}
