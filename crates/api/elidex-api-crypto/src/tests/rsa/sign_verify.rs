//! RSASSA-PKCS1-v1_5 / RSA-PSS sign / verify: round-trips, the PSS blinding
//! regression boundary, salt-length and cross-hash verification edges, and the
//! entropy-seam / oversized-salt robustness guards.

use super::*;
use crate::ops::{export_key, sign, verify};

#[test]
fn rsassa_sign_verify_round_trip_all_hashes() {
    for hash in [
        HashAlgorithm::Sha256,
        HashAlgorithm::Sha384,
        HashAlgorithm::Sha512,
    ] {
        let (public, private) = generate_pair(
            RsaVariant::RsassaPkcs1V15,
            hash,
            vec![KeyUsage::Sign, KeyUsage::Verify],
        );
        let msg = b"RSASSA-PKCS1-v1_5 message";
        let sig = sign(
            sign_alg(RsaVariant::RsassaPkcs1V15, None),
            &private,
            msg,
            seeded_fill(1),
        )
        .expect("RSASSA sign");
        let ok = verify(
            verify_alg(RsaVariant::RsassaPkcs1V15, None),
            &public,
            &sig,
            msg,
        )
        .expect("RSASSA verify");
        assert!(
            ok,
            "RSASSA-PKCS1-v1_5 round-trip should verify for {hash:?}"
        );
    }
}

#[test]
fn rsapss_sign_verify_round_trip_salt_variants() {
    // RSA-PSS over SHA-256 (hLen = 32): saltLength 0 (deterministic) and 32.
    for salt_length in [0u32, 32] {
        let (public, private) = generate_pair(
            RsaVariant::RsaPss,
            HashAlgorithm::Sha256,
            vec![KeyUsage::Sign, KeyUsage::Verify],
        );
        let msg = b"RSA-PSS message";
        let sig = sign(
            sign_alg(RsaVariant::RsaPss, Some(salt_length)),
            &private,
            msg,
            seeded_fill(2),
        )
        .expect("RSA-PSS sign");
        let ok = verify(
            verify_alg(RsaVariant::RsaPss, Some(salt_length)),
            &public,
            &sig,
            msg,
        )
        .expect("RSA-PSS verify");
        assert!(
            ok,
            "RSA-PSS round-trip should verify (saltLength={salt_length})"
        );
    }
}

#[test]
fn rsapss_sign_blinds_the_private_key_exponentiation() {
    // RSA-PSS signing MUST blind the private-key exponentiation.  rsa 0.10's
    // `sign_with_rng` always blinds (there is no unblinded constructor on the
    // path elidex uses), drawing the PSS salt (`saltLength` bytes) and then a
    // modulus-sized blinding factor from the seam.  Asserting the seam is
    // consumed *beyond* the salt is a precise regression boundary for
    // "blinding is active": an unblinded signature would draw only the salt.
    let (_public, private) = generate_pair(
        RsaVariant::RsaPss,
        HashAlgorithm::Sha256,
        vec![KeyUsage::Sign],
    );
    let salt_length = 32u32;
    let mut rng = rand_chacha::ChaCha20Rng::seed_from_u64(0x99);
    let drawn = std::cell::Cell::new(0usize);
    let counting = |buf: &mut [u8]| {
        drawn.set(drawn.get() + buf.len());
        rng.fill_bytes(buf);
        Ok(())
    };
    sign(
        sign_alg(RsaVariant::RsaPss, Some(salt_length)),
        &private,
        b"RSA-PSS message",
        counting,
    )
    .expect("RSA-PSS sign");
    // The seam supplies the PSS salt + (iff blinded) the modulus-sized
    // blinding factor.  An unblinded scheme would draw only the salt, so
    // requiring strictly more proves blinding ran.
    let floor = salt_length as usize;
    assert!(
        drawn.get() > floor,
        "RSA-PSS sign drew {} bytes (<= saltLength {floor}): the private-key \
         exponentiation was NOT blinded",
        drawn.get(),
    );
}

#[test]
fn rsapss_sign_surfaces_entropy_failure() {
    // RSA-PSS sign must fail on a down entropy seam: the seam error is returned
    // by the adapter to `sign_with_rng`, so the op never runs on substitute
    // bytes (no deterministic fallback stream exists, R10).
    let (_public, private) = generate_pair(
        RsaVariant::RsaPss,
        HashAlgorithm::Sha256,
        vec![KeyUsage::Sign],
    );
    let always_fail = |_: &mut [u8]| Err(AlgorithmError::Operation("entropy unavailable".into()));
    let err = sign(
        sign_alg(RsaVariant::RsaPss, Some(32)),
        &private,
        b"m",
        always_fail,
    )
    .expect_err("an entropy failure must surface, not sign on the deterministic fallback");
    assert!(matches!(err, AlgorithmError::Operation(_)), "got {err:?}");
}

#[test]
fn sign_with_public_key_is_invalid_access() {
    let (public, _private) = generate_pair(
        RsaVariant::RsassaPkcs1V15,
        HashAlgorithm::Sha256,
        vec![KeyUsage::Sign, KeyUsage::Verify],
    );
    // A public key has no private DER → InvalidAccessError (the crate gate; the
    // usage gate is the VM `ops::sign` layer).
    let err = sign(
        sign_alg(RsaVariant::RsassaPkcs1V15, None),
        &public,
        b"m",
        seeded_fill(3),
    )
    .expect_err("signing with a public key is rejected");
    assert!(
        matches!(err, AlgorithmError::InvalidAccess(_)),
        "got {err:?}"
    );
}

#[test]
fn verify_rejects_tampered_signature_and_message() {
    let (public, private) = generate_pair(
        RsaVariant::RsassaPkcs1V15,
        HashAlgorithm::Sha256,
        vec![KeyUsage::Sign, KeyUsage::Verify],
    );
    let msg = b"authentic";
    let mut sig = sign(
        sign_alg(RsaVariant::RsassaPkcs1V15, None),
        &private,
        msg,
        seeded_fill(4),
    )
    .expect("sign");
    // A flipped signature byte → false (no throw).
    sig[0] ^= 0xFF;
    assert!(!verify(
        verify_alg(RsaVariant::RsassaPkcs1V15, None),
        &public,
        &sig,
        msg
    )
    .unwrap());
    // A different message → false.
    sig[0] ^= 0xFF; // restore
    assert!(!verify(
        verify_alg(RsaVariant::RsassaPkcs1V15, None),
        &public,
        &sig,
        b"forged"
    )
    .unwrap());
}

#[test]
fn rsapss_verify_wrong_salt_length_is_false() {
    let (public, private) = generate_pair(
        RsaVariant::RsaPss,
        HashAlgorithm::Sha256,
        vec![KeyUsage::Sign, KeyUsage::Verify],
    );
    let msg = b"salt-bound";
    // Sign with saltLength = 32, verify with saltLength = 0 → invalid → false.
    let sig = sign(
        sign_alg(RsaVariant::RsaPss, Some(32)),
        &private,
        msg,
        seeded_fill(5),
    )
    .expect("PSS sign");
    let ok = verify(verify_alg(RsaVariant::RsaPss, Some(0)), &public, &sig, msg).unwrap();
    assert!(!ok, "a saltLength mismatch must fail verification");
}

#[test]
fn cross_hash_verify_is_false() {
    // A signature made with a SHA-256 key does not verify under a public key of
    // the same material re-imported with hash = SHA-384 (the DigestInfo prefix
    // + digest length differ).
    let (public, private) = generate_pair(
        RsaVariant::RsassaPkcs1V15,
        HashAlgorithm::Sha256,
        vec![KeyUsage::Sign, KeyUsage::Verify],
    );
    let msg = b"hash-bound";
    let sig = sign(
        sign_alg(RsaVariant::RsassaPkcs1V15, None),
        &private,
        msg,
        seeded_fill(6),
    )
    .expect("sign");
    let spki = expect_raw(export_key(KeyFormat::Spki, &public).expect("spki"));
    let public384 = import_key(
        KeyFormat::Spki,
        import_alg(RsaVariant::RsassaPkcs1V15, HashAlgorithm::Sha384),
        true,
        vec![KeyUsage::Verify],
        KeyData::Raw(spki),
        crate::tests::rsa::panicking_fill,
    )
    .expect("import public under SHA-384");
    let ok = verify(
        verify_alg(RsaVariant::RsassaPkcs1V15, None),
        &public384,
        &sig,
        msg,
    )
    .unwrap();
    assert!(!ok, "a SHA-384 verify of a SHA-256 signature must fail");
}

#[test]
fn rsassa_sign_surfaces_entropy_failure() {
    // RSASSA-PKCS1-v1_5 sign blinds the private-key op via the entropy seam
    // (`sign_with_rng`), so a `fill_random` failure surfaces as an error rather
    // than running the exponentiation unblinded.
    let (_public, private) = generate_pair(
        RsaVariant::RsassaPkcs1V15,
        HashAlgorithm::Sha256,
        vec![KeyUsage::Sign],
    );
    let always_fail = |_: &mut [u8]| Err(AlgorithmError::Operation("entropy unavailable".into()));
    let err = sign(
        sign_alg(RsaVariant::RsassaPkcs1V15, None),
        &private,
        b"m",
        always_fail,
    )
    .expect_err("an entropy failure must surface, not sign unblinded");
    assert!(matches!(err, AlgorithmError::Operation(_)), "got {err:?}");
}

#[test]
fn rsapss_sign_oversized_salt_length_is_rejected_without_oom() {
    // A saltLength larger than the modulus is always an invalid PSS signature
    // (RFC 3447 §9.1.1) and must be rejected BEFORE the rsa crate allocates a
    // salt-sized buffer — an attacker-supplied saltLength = u32::MAX would
    // otherwise allocate / fill ~4 GiB.
    let (_public, private) = generate_pair(
        RsaVariant::RsaPss,
        HashAlgorithm::Sha256,
        vec![KeyUsage::Sign],
    );
    let err = sign(
        sign_alg(RsaVariant::RsaPss, Some(u32::MAX)),
        &private,
        b"m",
        seeded_fill(9),
    )
    .expect_err("an oversized saltLength must be rejected up front");
    assert!(matches!(err, AlgorithmError::Operation(_)), "got {err:?}");
}

#[test]
fn rsa_crate_signatures_verify_under_aws_lc_rs() {
    // T-xv: interop with a second implementation.  The rsa crate's PSS
    // (SHA-256, salt 32) and PKCS#1 v1.5 signatures verify under aws-lc-rs, and
    // a signature over another message does not (the control).
    use aws_lc_rs::signature::{
        UnparsedPublicKey, RSA_PKCS1_2048_8192_SHA256, RSA_PSS_2048_8192_SHA256,
    };
    let msg = b"cross-implementation message";
    for (variant, salt, algorithm) in [
        (
            RsaVariant::RsaPss,
            Some(32),
            &RSA_PSS_2048_8192_SHA256 as &'static dyn aws_lc_rs::signature::VerificationAlgorithm,
        ),
        (
            RsaVariant::RsassaPkcs1V15,
            None,
            &RSA_PKCS1_2048_8192_SHA256 as &'static dyn aws_lc_rs::signature::VerificationAlgorithm,
        ),
    ] {
        let (public, private) = generate_pair(
            variant,
            HashAlgorithm::Sha256,
            vec![KeyUsage::Sign, KeyUsage::Verify],
        );
        let signature = sign(sign_alg(variant, salt), &private, msg, seeded_fill(0xA7))
            .expect("rsa crate sign");
        // aws-lc-rs reads the public key as a PKCS#1 RSAPublicKey or an SPKI.
        let spki = expect_raw(export_key(KeyFormat::Spki, &public).expect("spki"));
        let key = UnparsedPublicKey::new(algorithm, spki);
        key.verify(msg, &signature)
            .unwrap_or_else(|e| panic!("{variant:?}: aws-lc-rs rejects the signature: {e:?}"));
        assert!(
            key.verify(b"another message", &signature).is_err(),
            "control: {variant:?} under another message"
        );
    }
}

#[test]
fn big_modulus_signs_and_verifies() {
    // T-big-verify: a 12288-bit key (the import ceiling is 16384) signs and
    // verifies; the signature is 1536 octets, past 1024 (where the signature
    // types of the crate had a length limit).
    use super::fixtures::BIG_12288;
    let fx = &BIG_12288;
    let private = import_key(
        KeyFormat::Pkcs8,
        import_alg(RsaVariant::RsassaPkcs1V15, HashAlgorithm::Sha256),
        true,
        vec![KeyUsage::Sign],
        KeyData::Raw(fx.pkcs8()),
        crate::tests::rsa::panicking_fill,
    )
    .expect("12288-bit pkcs8 import");
    let public = import_key(
        KeyFormat::Spki,
        import_alg(RsaVariant::RsassaPkcs1V15, HashAlgorithm::Sha256),
        true,
        vec![KeyUsage::Verify],
        KeyData::Raw(fx.spki()),
        crate::tests::rsa::panicking_fill,
    )
    .expect("12288-bit spki import");
    let msg = b"a very large modulus";
    let signature = sign(
        sign_alg(RsaVariant::RsassaPkcs1V15, None),
        &private,
        msg,
        seeded_fill(0xB1),
    )
    .expect("12288-bit sign");
    assert_eq!(signature.len(), 1536);
    assert!(verify(
        verify_alg(RsaVariant::RsassaPkcs1V15, None),
        &public,
        &signature,
        msg
    )
    .expect("verify"));
    assert!(!verify(
        verify_alg(RsaVariant::RsassaPkcs1V15, None),
        &public,
        &signature,
        b"other"
    )
    .expect("verify"));
}

#[test]
fn sign_returns_the_seams_error_at_every_draw() {
    // T-rng-fail-sign: whichever draw fails (the first, a middle one of the
    // blinding, the last), no signature is returned and the error equals the
    // seam's own.  RSASSA and RSA-PSS, two-prime and multi-prime keys.
    use super::fixtures::{MULTI3_2048, REC_E65537_2048};
    let seam_error = AlgorithmError::Operation("OS CSPRNG failure (test)".into());
    for (variant, salt) in [
        (RsaVariant::RsassaPkcs1V15, None),
        (RsaVariant::RsaPss, Some(32)),
    ] {
        for fx in [&REC_E65537_2048, &MULTI3_2048] {
            let private = import_key(
                KeyFormat::Pkcs8,
                import_alg(variant, HashAlgorithm::Sha256),
                true,
                vec![KeyUsage::Sign],
                KeyData::Raw(fx.pkcs8()),
                crate::tests::rsa::panicking_fill,
            )
            .expect("import");
            // The number of draws of a successful signature.
            let total = std::cell::Cell::new(0u64);
            let mut fill = seeded_fill(0xC4);
            sign(
                sign_alg(variant, salt),
                &private,
                b"m",
                |buf: &mut [u8]| {
                    total.set(total.get() + 1);
                    fill(buf)
                },
            )
            .expect("counting sign");
            assert!(total.get() >= 1);
            let mut fail_points = vec![1, total.get().div_ceil(2) + 1, total.get()];
            fail_points.dedup();
            for fail_at in fail_points {
                let calls = std::cell::Cell::new(0u64);
                let mut fill = seeded_fill(0xC4);
                let seam = &seam_error;
                let err = sign(
                    sign_alg(variant, salt),
                    &private,
                    b"m",
                    |buf: &mut [u8]| {
                        calls.set(calls.get() + 1);
                        if calls.get() == fail_at {
                            Err(seam.clone())
                        } else {
                            fill(buf)
                        }
                    },
                )
                .expect_err("a failing seam yields no signature");
                assert_eq!(
                    err,
                    seam_error,
                    "{variant:?} fail_at {fail_at}/{}",
                    total.get()
                );
            }
        }
    }
}
