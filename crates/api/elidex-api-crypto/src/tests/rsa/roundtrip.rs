//! RSA import / export round-trips (spki / pkcs8 / jwk) and the §20.9.4 /
//! §21.4.4 invalid-shape (DataError / SyntaxError / NotSupported) matrix.

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine as _;

use super::*;
use crate::key::KeyType;
use crate::ops::export_key;

#[test]
fn private_pkcs8_round_trip() {
    let (_public, private) = generate_pair(
        RsaVariant::RsassaPkcs1V15,
        HashAlgorithm::Sha256,
        vec![KeyUsage::Sign],
    );
    let der = expect_raw(export_key(KeyFormat::Pkcs8, &private).expect("PKCS#8 export"));
    let reimported = import_key(
        KeyFormat::Pkcs8,
        import_alg(RsaVariant::RsassaPkcs1V15, HashAlgorithm::Sha256),
        true,
        vec![KeyUsage::Sign],
        KeyData::Raw(der),
        crate::tests::rsa::panicking_fill,
    )
    .expect("PKCS#8 re-import");
    assert_eq!(reimported.key_type, KeyType::Private);
    assert_eq!(reimported.material, private.material);
    assert_eq!(reimported.algorithm, private.algorithm);
}

#[test]
fn public_spki_round_trip() {
    let (public, _private) = generate_pair(
        RsaVariant::RsaPss,
        HashAlgorithm::Sha384,
        vec![KeyUsage::Sign, KeyUsage::Verify],
    );
    let der = expect_raw(export_key(KeyFormat::Spki, &public).expect("SPKI export"));
    let reimported = import_key(
        KeyFormat::Spki,
        import_alg(RsaVariant::RsaPss, HashAlgorithm::Sha384),
        true,
        vec![KeyUsage::Verify],
        KeyData::Raw(der),
        crate::tests::rsa::panicking_fill,
    )
    .expect("SPKI re-import");
    assert_eq!(reimported.key_type, KeyType::Public);
    assert_eq!(reimported.material, public.material);
}

#[test]
fn jwk_private_round_trip_includes_crt_members() {
    let (_public, private) = generate_pair(
        RsaVariant::RsassaPkcs1V15,
        HashAlgorithm::Sha256,
        vec![KeyUsage::Sign],
    );
    let jwk = expect_jwk(export_key(KeyFormat::Jwk, &private).expect("JWK export"));
    assert_eq!(jwk.kty.as_deref(), Some("RSA"));
    assert_eq!(jwk.alg.as_deref(), Some("RS256"));
    assert_eq!(jwk.ext, Some(true));
    assert_eq!(jwk.key_ops.as_deref(), Some(&["sign".to_string()][..]));
    // A private RSA JWK carries n / e / d + all CRT members.
    for member in [
        &jwk.n, &jwk.e, &jwk.d, &jwk.p, &jwk.q, &jwk.dp, &jwk.dq, &jwk.qi,
    ] {
        assert!(member.is_some(), "private JWK is missing a member");
    }

    // Re-import the JWK — the re-imported key matches.
    let reimported = import_key(
        KeyFormat::Jwk,
        import_alg(RsaVariant::RsassaPkcs1V15, HashAlgorithm::Sha256),
        true,
        vec![KeyUsage::Sign],
        KeyData::Jwk(Box::new(jwk)),
        crate::tests::rsa::panicking_fill,
    )
    .expect("JWK re-import");
    assert_eq!(reimported.material, private.material);
}

#[test]
fn jwk_public_round_trip() {
    let (public, _private) = generate_pair(
        RsaVariant::RsaPss,
        HashAlgorithm::Sha512,
        vec![KeyUsage::Sign, KeyUsage::Verify],
    );
    let jwk = expect_jwk(export_key(KeyFormat::Jwk, &public).expect("JWK export"));
    assert_eq!(jwk.kty.as_deref(), Some("RSA"));
    assert_eq!(jwk.alg.as_deref(), Some("PS512"));
    assert!(jwk.n.is_some() && jwk.e.is_some());
    // A public JWK has no private members.
    assert!(jwk.d.is_none() && jwk.p.is_none() && jwk.q.is_none());

    let reimported = import_key(
        KeyFormat::Jwk,
        import_alg(RsaVariant::RsaPss, HashAlgorithm::Sha512),
        true,
        vec![KeyUsage::Verify],
        KeyData::Jwk(Box::new(jwk)),
        crate::tests::rsa::panicking_fill,
    )
    .expect("public JWK re-import");
    assert_eq!(reimported.key_type, KeyType::Public);
    assert_eq!(reimported.material, public.material);
}

#[test]
fn raw_format_is_not_supported() {
    let err = import_key(
        KeyFormat::Raw,
        import_alg(RsaVariant::RsassaPkcs1V15, HashAlgorithm::Sha256),
        true,
        vec![KeyUsage::Verify],
        KeyData::Raw(vec![0u8; 16]),
        crate::tests::rsa::panicking_fill,
    )
    .expect_err("RSA has no raw import format");
    assert!(
        matches!(err, AlgorithmError::NotSupported(_)),
        "got {err:?}"
    );
}

#[test]
fn jwk_public_with_oth_member_is_ignored() {
    // A *public* RSA JWK (no `d`) carrying a stray `oth` member must import
    // successfully: WebCrypto interprets a public JWK per RFC 7518 §6.3.1
    // (n / e only — §20.9.4 / §21.4.4 "Otherwise" step), which never references
    // `oth`, so it is ignored exactly as p / q already are.  `oth` is read only
    // on the private branch (Codex R11).
    let (public, _private) = generate_pair(
        RsaVariant::RsassaPkcs1V15,
        HashAlgorithm::Sha256,
        vec![KeyUsage::Sign, KeyUsage::Verify],
    );
    let mut jwk = expect_jwk(export_key(KeyFormat::Jwk, &public).expect("JWK export"));
    assert!(jwk.d.is_none(), "the exported public JWK must have no `d`");
    jwk.oth = Some(vec![crate::RsaOtherPrimesInfo::default()]);
    let reimported = import_key(
        KeyFormat::Jwk,
        import_alg(RsaVariant::RsassaPkcs1V15, HashAlgorithm::Sha256),
        true,
        vec![KeyUsage::Verify],
        KeyData::Jwk(Box::new(jwk)),
        crate::tests::rsa::panicking_fill,
    )
    .expect("a public JWK with a stray `oth` imports (oth ignored)");
    assert_eq!(reimported.key_type, KeyType::Public);
    assert_eq!(reimported.material, public.material);
}

#[test]
fn jwk_oversized_modulus_is_rejected() {
    // A modulus wider than the import ceiling must be rejected before the rsa
    // crate validates / constructs the key on the VM thread (a large-`n` DoS,
    // Codex R5).  2200 octets = a 17600-bit modulus, over the 16384-bit cap.
    let big_n = URL_SAFE_NO_PAD.encode(vec![0xFFu8; 2200]);
    // Public JWK (no `d`): rejected at the modulus check before construction.
    let public = JsonWebKey {
        kty: Some("RSA".to_string()),
        n: Some(big_n.clone()),
        e: Some("AQAB".to_string()),
        ..Default::default()
    };
    let err = import_key(
        KeyFormat::Jwk,
        import_alg(RsaVariant::RsassaPkcs1V15, HashAlgorithm::Sha256),
        true,
        vec![KeyUsage::Verify],
        KeyData::Jwk(Box::new(public)),
        crate::tests::rsa::panicking_fill,
    )
    .expect_err("oversized public modulus is NotSupported");
    assert!(
        matches!(err, AlgorithmError::NotSupported(_)),
        "got {err:?}"
    );
    // Private JWK (`d` present): the oversized-`n` NotSupported fires at the
    // modulus check, before the CRT-shape DataError (a precedence pin).
    let private = JsonWebKey {
        kty: Some("RSA".to_string()),
        n: Some(big_n),
        e: Some("AQAB".to_string()),
        d: Some("aaaa".to_string()),
        ..Default::default()
    };
    let err = import_key(
        KeyFormat::Jwk,
        import_alg(RsaVariant::RsassaPkcs1V15, HashAlgorithm::Sha256),
        true,
        vec![KeyUsage::Sign],
        KeyData::Jwk(Box::new(private)),
        crate::tests::rsa::panicking_fill,
    )
    .expect_err("oversized private modulus is NotSupported");
    assert!(
        matches!(err, AlgorithmError::NotSupported(_)),
        "got {err:?}"
    );
}

#[test]
fn modulus_above_the_crate_default_limit_imports_and_round_trips() {
    // A public RSA key with a 12288-bit modulus — over the rsa crate's default
    // `MAX_SIZE` (8192), under the 16384 import ceiling — imports via the custom
    // `decode_rsa_spki` + `new_with_size_limits` seam, which `from_public_key_der`
    // (capped at the crate's default range) would have rejected.  Uses a
    // fabricated odd modulus: public-key import validates structure (odd n, e<n,
    // e odd), not primality, so the test is fast (no 12288-bit keygen).
    let n_bytes = vec![0xFFu8; 1536]; // 1536 * 8 = 12288 bits, odd (LSB 0xFF).
    let n12288 = URL_SAFE_NO_PAD.encode(&n_bytes);
    let jwk = JsonWebKey {
        kty: Some("RSA".to_string()),
        n: Some(n12288.clone()),
        e: Some("AQAB".to_string()),
        ..Default::default()
    };
    let imported = import_key(
        KeyFormat::Jwk,
        import_alg(RsaVariant::RsassaPkcs1V15, HashAlgorithm::Sha256),
        true,
        vec![KeyUsage::Verify],
        KeyData::Jwk(Box::new(jwk)),
        crate::tests::rsa::panicking_fill,
    )
    .expect("a 12288-bit public modulus imports (over the rsa crate's default cap)");
    assert_eq!(imported.key_type, KeyType::Public);

    // JWK re-export exercises `reconstruct_public` (decode the stored SPKI past
    // the crate's default cap) — the modulus round-trips byte-identical.
    let jwk_out = expect_jwk(export_key(KeyFormat::Jwk, &imported).expect("12288-bit JWK export"));
    assert_eq!(jwk_out.n.as_deref(), Some(n12288.as_str()));

    // SPKI export + re-import exercises `parse_spki` on a >8192 SubjectPublicKeyInfo.
    let spki = expect_raw(export_key(KeyFormat::Spki, &imported).expect("12288-bit SPKI export"));
    let reimported = import_key(
        KeyFormat::Spki,
        import_alg(RsaVariant::RsassaPkcs1V15, HashAlgorithm::Sha256),
        true,
        vec![KeyUsage::Verify],
        KeyData::Raw(spki),
        crate::tests::rsa::panicking_fill,
    )
    .expect("a 12288-bit SPKI re-imports");
    assert_eq!(reimported.material, imported.material);
}

#[test]
fn jwk_public_exponent_over_cap_is_not_supported() {
    // A public JWK whose `e` exceeds the rsa crate's `MAX_PUB_EXPONENT`
    // (2^33 − 1) is a NotSupported capability boundary, not the rsa crate's
    // generic DataError (Codex R16).  Real keys use e=65537; this `e` is 2^48−1.
    let jwk = JsonWebKey {
        kty: Some("RSA".to_string()),
        // A small valid modulus so the size cap passes and the exponent check
        // is reached.
        n: Some("AQAB".to_string()),
        e: Some(URL_SAFE_NO_PAD.encode([0xFFu8; 6])),
        ..Default::default()
    };
    let err = import_key(
        KeyFormat::Jwk,
        import_alg(RsaVariant::RsassaPkcs1V15, HashAlgorithm::Sha256),
        true,
        vec![KeyUsage::Verify],
        KeyData::Jwk(Box::new(jwk)),
        crate::tests::rsa::panicking_fill,
    )
    .expect_err("a public exponent over the cap is NotSupported");
    assert!(
        matches!(err, AlgorithmError::NotSupported(_)),
        "got {err:?}"
    );
}

#[test]
fn from_json_bytes_oversized_oth_is_rejected() {
    // The `unwrapKey` bytes parser must cap `oth` at `MAX_CRYPTO_SEQUENCE_LEN`,
    // mirroring the live `importKey` marshaller — otherwise a huge `oth` array
    // DoSes the parse before RSA rejects it as multi-prime (Codex R5).
    let entries = vec!["{}"; crate::MAX_CRYPTO_SEQUENCE_LEN + 1].join(",");
    let json = format!(r#"{{"kty":"RSA","n":"AQAB","e":"AQAB","oth":[{entries}]}}"#);
    let err = crate::jwk::from_json_bytes(json.as_bytes()).expect_err("oversized oth is rejected");
    assert!(matches!(err, AlgorithmError::Type(_)), "got {err:?}");
}

#[test]
fn from_json_bytes_oversized_key_ops_is_rejected() {
    // The sibling `key_ops` sequence shares the same cap (the audit half of the
    // oth finding) — the live↔bytes mirror must hold for every JWK sequence.
    let entries = vec![r#""sign""#; crate::MAX_CRYPTO_SEQUENCE_LEN + 1].join(",");
    let json = format!(r#"{{"kty":"oct","k":"AAEC","key_ops":[{entries}]}}"#);
    let err =
        crate::jwk::from_json_bytes(json.as_bytes()).expect_err("oversized key_ops is rejected");
    assert!(matches!(err, AlgorithmError::Type(_)), "got {err:?}");
}

#[test]
fn garbage_spki_der_is_data_error() {
    let err = import_key(
        KeyFormat::Spki,
        import_alg(RsaVariant::RsassaPkcs1V15, HashAlgorithm::Sha256),
        true,
        vec![KeyUsage::Verify],
        KeyData::Raw(vec![0xDE, 0xAD, 0xBE, 0xEF]),
        crate::tests::rsa::panicking_fill,
    )
    .expect_err("garbage SPKI is a DataError");
    assert!(matches!(err, AlgorithmError::Data(_)), "got {err:?}");
}

#[test]
fn garbage_pkcs8_der_is_data_error() {
    let err = import_key(
        KeyFormat::Pkcs8,
        import_alg(RsaVariant::RsassaPkcs1V15, HashAlgorithm::Sha256),
        true,
        vec![KeyUsage::Sign],
        KeyData::Raw(vec![0x30, 0x03, 0x02, 0x01, 0x00]),
        crate::tests::rsa::panicking_fill,
    )
    .expect_err("garbage PKCS#8 is a DataError");
    assert!(matches!(err, AlgorithmError::Data(_)), "got {err:?}");
}

#[test]
fn jwk_wrong_kty_is_data_error() {
    let jwk = JsonWebKey {
        kty: Some("EC".to_string()),
        n: Some("AQID".to_string()),
        e: Some("AQAB".to_string()),
        ..Default::default()
    };
    assert!(
        matches!(import_public_jwk_err(jwk), AlgorithmError::Data(_)),
        "wrong kty must be a DataError"
    );
}

#[test]
fn jwk_public_missing_n_or_e_is_data_error() {
    // n missing.
    assert!(matches!(
        import_public_jwk_err(rsa_jwk(&[("e", "AQAB")])),
        AlgorithmError::Data(_)
    ));
    // e missing.
    assert!(matches!(
        import_public_jwk_err(rsa_jwk(&[("n", "AQID")])),
        AlgorithmError::Data(_)
    ));
}

#[test]
fn jwk_private_partial_crt_members_is_data_error() {
    // `p` present without q / dp / dq / qi → all-or-nothing violation.
    let jwk = rsa_jwk(&[("n", "AQID"), ("e", "AQAB"), ("d", "AQID"), ("p", "AQ")]);
    assert!(
        matches!(import_private_jwk_err(jwk), AlgorithmError::Data(_)),
        "a partial CRT member set must be a DataError"
    );
}

#[test]
fn jwk_private_inconsistent_d_is_data_error() {
    // n / e / d that do not form a valid RSA key → from_components rejects it.
    let jwk = rsa_jwk(&[("n", "AQID"), ("e", "AQAB"), ("d", "AQID")]);
    assert!(
        matches!(import_private_jwk_err(jwk), AlgorithmError::Data(_)),
        "an inconsistent private key must be a DataError"
    );
}

#[test]
fn jwk_member_not_base64url_is_data_error() {
    // A `+` / `/` (standard base64, not URL-safe) in `n` → decode failure.
    let jwk = rsa_jwk(&[("n", "a+/b"), ("e", "AQAB")]);
    assert!(
        matches!(import_public_jwk_err(jwk), AlgorithmError::Data(_)),
        "non-base64url members are a DataError"
    );
}

#[test]
fn jwk_inconsistent_crt_member_is_data_error() {
    // A private JWK whose `dp` does not match the value recomputed from p/q/d
    // is malformed key material → DataError (not silently repaired).
    let (_public, private) = generate_pair(
        RsaVariant::RsassaPkcs1V15,
        HashAlgorithm::Sha256,
        vec![KeyUsage::Sign],
    );
    let mut jwk = expect_jwk(export_key(KeyFormat::Jwk, &private).expect("jwk export"));
    // Corrupt `dp` to a clearly-wrong value (65537) while leaving dq/qi intact
    // (the CRT members stay all-present, so the all-or-nothing gate passes and
    // the consistency check is what rejects it).
    jwk.dp = Some("AQAB".to_string());
    let err = import_key(
        KeyFormat::Jwk,
        import_alg(RsaVariant::RsassaPkcs1V15, HashAlgorithm::Sha256),
        true,
        vec![KeyUsage::Sign],
        KeyData::Jwk(Box::new(jwk)),
        crate::tests::rsa::panicking_fill,
    )
    .expect_err("an inconsistent CRT member is a DataError");
    assert!(matches!(err, AlgorithmError::Data(_)), "got {err:?}");
}

#[test]
fn jwk_empty_oth_is_data_error() {
    // A *present* `oth` (even empty `[]`) is a DataError: RFC 7518 §6.3.2.7 lists
    // `oth` only for a key with more than two primes (and only with the CRT
    // members), so an empty list is malformed (§20.9.4 jwk step 10.1).
    let jwk = JsonWebKey {
        kty: Some("RSA".to_string()),
        d: Some("aaaa".to_string()),
        n: Some("aaaa".to_string()),
        e: Some("AQAB".to_string()),
        oth: Some(vec![]),
        ..Default::default()
    };
    let err = import_key(
        KeyFormat::Jwk,
        import_alg(RsaVariant::RsassaPkcs1V15, HashAlgorithm::Sha256),
        true,
        vec![KeyUsage::Sign],
        KeyData::Jwk(Box::new(jwk)),
        crate::tests::rsa::panicking_fill,
    )
    .expect_err("a present empty oth is a DataError");
    assert!(matches!(err, AlgorithmError::Data(_)), "got {err:?}");
}

#[test]
fn jwk_non_minimal_base64urluint_is_data_error() {
    // RFC 7518 §2: Base64urlUInt is the minimal big-endian encoding.  A
    // leading-zero `n` ("AAEAAQ" = [0,1,0,1]) is malformed → DataError.
    let jwk = rsa_jwk(&[("n", "AAEAAQ"), ("e", "AQAB")]);
    assert!(
        matches!(import_public_jwk_err(jwk), AlgorithmError::Data(_)),
        "a non-minimal Base64urlUInt must be a DataError"
    );
}

#[test]
fn jwk_d_only_recovers_the_primes() {
    // A CRT-less (d-only) private JWK is accepted (RFC 7518 §6.3.2 lets a
    // producer omit every CRT member; §20.9.4 jwk step 10 continues with a key
    // that is valid under RFC 3447): the primes are recovered from (n, e, d)
    // (D10).  Built by exporting a real key and stripping its CRT members, so
    // n / e / d are a consistent key; the recovered key equals the original.
    let (_public, private) = generate_pair(
        RsaVariant::RsassaPkcs1V15,
        HashAlgorithm::Sha256,
        vec![KeyUsage::Sign, KeyUsage::Verify],
    );
    let full = expect_jwk(export_key(KeyFormat::Jwk, &private).expect("jwk export"));
    let mut jwk = full.clone();
    jwk.p = None;
    jwk.q = None;
    jwk.dp = None;
    jwk.dq = None;
    jwk.qi = None;
    let recovered = import_key(
        KeyFormat::Jwk,
        import_alg(RsaVariant::RsassaPkcs1V15, HashAlgorithm::Sha256),
        true,
        vec![KeyUsage::Sign],
        KeyData::Jwk(Box::new(jwk)),
        seeded_fill(0xD0),
    )
    .expect("a CRT-less private JWK imports");
    assert_eq!(recovered.material, private.material);
    let again = expect_jwk(export_key(KeyFormat::Jwk, &recovered).expect("jwk export"));
    assert_eq!(again, full);
}

#[test]
fn jwk_d_not_below_n_is_data_error() {
    // T-d-ge-n (R8): rsa 0.10 checks d < n, which rsa 0.9 did not.  d = n with a
    // full CRT set is a DataError.
    let (_public, private) = generate_pair(
        RsaVariant::RsassaPkcs1V15,
        HashAlgorithm::Sha256,
        vec![KeyUsage::Sign],
    );
    let mut jwk = expect_jwk(export_key(KeyFormat::Jwk, &private).expect("jwk export"));
    jwk.d = jwk.n.clone();
    let err = import_private_jwk_err(jwk);
    assert!(matches!(err, AlgorithmError::Data(_)), "got {err:?}");
}

#[test]
fn der_modulus_with_a_leading_zero_octet_has_the_exact_modulus_length() {
    // T-modlen-precision (I3 x I5): a 2048-bit modulus whose top bit is set is
    // DER-encoded with a leading 0x00 octet (257 octets); modulusLength is
    // still 2048.
    let (public, _private) = generate_pair(
        RsaVariant::RsassaPkcs1V15,
        HashAlgorithm::Sha256,
        vec![KeyUsage::Sign, KeyUsage::Verify],
    );
    let spki = expect_raw(export_key(KeyFormat::Spki, &public).expect("spki export"));
    // The SPKI carries the 0x00-padded INTEGER header `02 82 01 01 00`.
    assert!(
        spki.windows(5).any(|w| w == [0x02, 0x82, 0x01, 0x01, 0x00]),
        "the DER modulus has a leading zero octet"
    );
    let imported = import_key(
        KeyFormat::Spki,
        import_alg(RsaVariant::RsassaPkcs1V15, HashAlgorithm::Sha256),
        true,
        vec![KeyUsage::Verify],
        KeyData::Raw(spki),
        crate::tests::rsa::panicking_fill,
    )
    .expect("spki import");
    let crate::key::KeyAlgorithm::Rsa { modulus_length, .. } = imported.algorithm else {
        panic!("RSA key");
    };
    assert_eq!(modulus_length, 2048);
}

#[test]
fn modulus_length_is_the_exact_bit_length_for_widths_off_the_limb_grid() {
    // T-modlen-precision (limb-unaligned): `modulusLength` is the bit length of
    // n, not the storage precision, which is a whole number of 64-bit limbs.
    // The 2048-bit test above cannot tell them apart; these moduli can (an odd
    // n is enough for a public import, it need not be a product of primes).
    // 1032 bits has its top bit set, so its DER INTEGER carries a leading 0x00.
    use super::fixtures::{b64u, spki_der};
    let rows: [(u32, Vec<u8>); 3] = [
        (1025, [vec![0x01], vec![0xFF; 128]].concat()),
        (1032, vec![0xFF; 129]),
        (2047, [vec![0x7F], vec![0xFF; 255]].concat()),
    ];
    let e = [0x01, 0x00, 0x01];
    for (bits, n) in rows {
        let spki = spki_der(&n, &e);
        if bits == 1032 {
            assert!(
                spki.windows(4).any(|w| w == [0x02, 0x81, 0x82, 0x00]),
                "the DER modulus has a leading zero octet"
            );
        }
        let jwk = JsonWebKey {
            kty: Some("RSA".to_string()),
            n: Some(b64u(&n)),
            e: Some(b64u(&e)),
            ..Default::default()
        };
        for (path, format, data) in [
            ("spki", KeyFormat::Spki, KeyData::Raw(spki)),
            ("jwk", KeyFormat::Jwk, KeyData::Jwk(Box::new(jwk))),
        ] {
            let imported = import_key(
                format,
                import_alg(RsaVariant::RsassaPkcs1V15, HashAlgorithm::Sha256),
                true,
                vec![KeyUsage::Verify],
                data,
                crate::tests::rsa::panicking_fill,
            )
            .unwrap_or_else(|err| panic!("{bits}-bit {path} import: {err:?}"));
            let crate::key::KeyAlgorithm::Rsa { modulus_length, .. } = imported.algorithm else {
                panic!("RSA key");
            };
            assert_eq!(modulus_length, bits, "{path}");
        }
    }
}

#[test]
fn jwk_private_exponent_over_cap_is_not_supported_before_any_other_check() {
    // T-jwk-private-e-cap: e = 2^33 + 1 (odd, below a 2048-bit n) on a private
    // key is NotSupported — with and without the CRT members — and in a pkcs8
    // RSAPrivateKey; the cap check comes before the public-key checks and the
    // recovery, and no draw happens (a panic seam).  Control: e = 2^33 - 1.
    use super::fixtures::{b64u, REC_E2P33M1_2048, REC_E65537_2048};
    let over = [2u8, 0, 0, 0, 1];
    let fx = &REC_E65537_2048;
    let mut with_crt = fx.jwk_private();
    with_crt.e = Some(b64u(&over));
    let mut without_crt = fx.jwk_private_without_crt();
    without_crt.e = Some(b64u(&over));
    for (row, jwk) in [("with CRT", with_crt), ("without CRT", without_crt)] {
        let err = import_private_jwk_err(jwk);
        assert!(
            matches!(err, AlgorithmError::NotSupported(_)),
            "{row}: {err:?}"
        );
    }
    let pkcs8 = fx.pkcs8_with(&fx.n_bytes(), &over, &fx.d_bytes());
    let err = import_key(
        KeyFormat::Pkcs8,
        import_alg(RsaVariant::RsassaPkcs1V15, HashAlgorithm::Sha256),
        true,
        vec![KeyUsage::Sign],
        KeyData::Raw(pkcs8),
        crate::tests::rsa::panicking_fill,
    )
    .expect_err("pkcs8 with e over the cap");
    assert!(
        matches!(err, AlgorithmError::NotSupported(_)),
        "pkcs8: {err:?}"
    );
    // Control: the cap itself (2^33 - 1) passes the check and imports.
    import_key(
        KeyFormat::Pkcs8,
        import_alg(RsaVariant::RsassaPkcs1V15, HashAlgorithm::Sha256),
        true,
        vec![KeyUsage::Sign],
        KeyData::Raw(REC_E2P33M1_2048.pkcs8()),
        crate::tests::rsa::panicking_fill,
    )
    .expect("e = 2^33 - 1 imports");
}
