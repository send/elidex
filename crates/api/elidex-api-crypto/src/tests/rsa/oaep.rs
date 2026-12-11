//! RSA-OAEP (WebCrypto §22) crate-level tests: the generateKey usage-split +
//! key shape, the import / export round-trips (spki / pkcs8 / jwk with the
//! `RSA-OAEP-*` `alg` + the `use` = "enc" gate), the `RsaOaepParams.label`
//! normalization, the encrypt / decrypt / wrapKey / unwrapKey op-set over the
//! aws-lc-rs backend (round-trip × hash × label, the `[[type]]` gates, the
//! OperationError paths), and the Marvin tripwire (T-trip) that keeps RSA-OAEP
//! decryption on the constant-time backend.

use super::*;
use crate::key::{KeyAlgorithm, KeyType};
use crate::ops::{decrypt, encrypt, export_key, unwrap_key, wrap_key};

/// The normalized RSA-OAEP encrypt / decrypt algorithm (§22.3 `RsaOaepParams`)
/// with the optional `label`.  RSA-OAEP registers only encrypt / decrypt
/// (§22.2), so `op` must be one of those — a `wrapKey` / `unwrapKey` call
/// resolves to this same `RsaOaep` form via the VM's §14.3.11 / §14.3.12
/// encrypt / decrypt fallback (what `ops::wrap_key` / `unwrap_key` receive).
fn oaep_alg(op: Operation, label: Option<&[u8]>) -> NormalizedAlgorithm {
    let mut raw = RawAlgorithm::from_name("RSA-OAEP");
    raw.label = label.map(<[u8]>::to_vec);
    normalize(op, raw).expect("RSA-OAEP encrypt/decrypt normalizes")
}

/// An extractable AES-GCM key (the wrap / unwrap payload).
fn aes_gcm_key(raw: &[u8]) -> CryptoKeyData {
    import_key(
        KeyFormat::Raw,
        normalize(Operation::ImportKey, RawAlgorithm::from_name("AES-GCM"))
            .expect("AES-GCM import normalizes"),
        true,
        vec![KeyUsage::Encrypt, KeyUsage::Decrypt],
        KeyData::Raw(raw.to_vec()),
        crate::tests::rsa::panicking_fill,
    )
    .expect("AES-GCM raw import")
}

#[test]
fn generate_oaep_key_shape_and_usage_split() {
    let (public, private) = generate_fresh_pair(
        RsaVariant::RsaOaep,
        2048,
        HashAlgorithm::Sha256,
        vec![
            KeyUsage::Encrypt,
            KeyUsage::Decrypt,
            KeyUsage::WrapKey,
            KeyUsage::UnwrapKey,
        ],
        0x5A,
    );
    // §22.4.3 usage split (distinct from the RSASSA / RSA-PSS sign families):
    // the public key takes {encrypt, wrapKey}, the private key {decrypt,
    // unwrapKey}; the public half is always extractable.
    assert_eq!(public.key_type, KeyType::Public);
    assert!(public.extractable);
    assert_eq!(public.usages, vec![KeyUsage::Encrypt, KeyUsage::WrapKey]);
    assert_eq!(private.key_type, KeyType::Private);
    assert_eq!(private.usages, vec![KeyUsage::Decrypt, KeyUsage::UnwrapKey]);

    // The key's `[[algorithm]]` is the shared `RsaHashedKeyAlgorithm` (§20.7,
    // reused by §22)
    // with the RsaOaep variant + the modulus / exponent / hash.
    let KeyAlgorithm::Rsa {
        variant,
        modulus_length,
        public_exponent,
        hash,
    } = &private.algorithm
    else {
        panic!("RSA-OAEP key has an Rsa algorithm");
    };
    assert_eq!(*variant, RsaVariant::RsaOaep);
    assert_eq!(*modulus_length, 2048);
    assert_eq!(public_exponent, &vec![0x01, 0x00, 0x01]);
    assert_eq!(*hash, HashAlgorithm::Sha256);
    assert_eq!(public.algorithm, private.algorithm);
}

#[test]
fn generate_oaep_with_sign_usage_is_syntax_error() {
    // §22.4.3 step 1: a usage outside {encrypt, decrypt, wrapKey, unwrapKey}
    // (e.g. the sign-family `sign`) is a SyntaxError.
    let err = generate_key(
        keygen_alg(RsaVariant::RsaOaep, 2048, HashAlgorithm::Sha256),
        true,
        vec![KeyUsage::Sign],
        seeded_fill(0x5A),
    )
    .expect_err("a sign usage is invalid for RSA-OAEP");
    assert!(matches!(err, AlgorithmError::Syntax(_)), "got {err:?}");
}

#[test]
fn oaep_private_pkcs8_round_trip() {
    let (_public, private) = generate_pair(
        RsaVariant::RsaOaep,
        HashAlgorithm::Sha256,
        vec![KeyUsage::Decrypt, KeyUsage::UnwrapKey],
    );
    let der = expect_raw(export_key(KeyFormat::Pkcs8, &private).expect("PKCS#8 export"));
    let reimported = import_key(
        KeyFormat::Pkcs8,
        import_alg(RsaVariant::RsaOaep, HashAlgorithm::Sha256),
        true,
        vec![KeyUsage::Decrypt],
        KeyData::Raw(der),
        crate::tests::rsa::panicking_fill,
    )
    .expect("PKCS#8 re-import");
    assert_eq!(reimported.key_type, KeyType::Private);
    assert_eq!(reimported.material, private.material);
    assert_eq!(reimported.algorithm, private.algorithm);
}

#[test]
fn oaep_public_spki_round_trip() {
    let (public, _private) = generate_pair(
        RsaVariant::RsaOaep,
        HashAlgorithm::Sha384,
        vec![KeyUsage::Encrypt, KeyUsage::Decrypt],
    );
    let der = expect_raw(export_key(KeyFormat::Spki, &public).expect("SPKI export"));
    let reimported = import_key(
        KeyFormat::Spki,
        import_alg(RsaVariant::RsaOaep, HashAlgorithm::Sha384),
        true,
        vec![KeyUsage::Encrypt],
        KeyData::Raw(der),
        crate::tests::rsa::panicking_fill,
    )
    .expect("SPKI re-import");
    assert_eq!(reimported.key_type, KeyType::Public);
    assert_eq!(reimported.material, public.material);
}

#[test]
fn oaep_jwk_private_round_trip_uses_rsa_oaep_alg() {
    let (_public, private) = generate_pair(
        RsaVariant::RsaOaep,
        HashAlgorithm::Sha256,
        vec![KeyUsage::Decrypt, KeyUsage::UnwrapKey],
    );
    let jwk = expect_jwk(export_key(KeyFormat::Jwk, &private).expect("JWK export"));
    assert_eq!(jwk.kty.as_deref(), Some("RSA"));
    // §22.4.5 jwk export: SHA-256 → "RSA-OAEP-256" (the SHA-1 form is the bare
    // "RSA-OAEP").
    assert_eq!(jwk.alg.as_deref(), Some("RSA-OAEP-256"));
    let reimported = import_key(
        KeyFormat::Jwk,
        import_alg(RsaVariant::RsaOaep, HashAlgorithm::Sha256),
        true,
        vec![KeyUsage::Decrypt, KeyUsage::UnwrapKey],
        KeyData::Jwk(Box::new(jwk)),
        crate::tests::rsa::panicking_fill,
    )
    .expect("JWK re-import");
    assert_eq!(reimported.material, private.material);
}

#[test]
fn oaep_jwk_public_round_trip_sha1_bare_alg() {
    let (public, _private) = generate_pair(
        RsaVariant::RsaOaep,
        HashAlgorithm::Sha1,
        // Both halves need a usage (the private half cannot be empty, §14.3.6),
        // so request encrypt (public) + decrypt (private); the public export
        // below carries only the public {encrypt} usage.
        vec![KeyUsage::Encrypt, KeyUsage::Decrypt],
    );
    let jwk = expect_jwk(export_key(KeyFormat::Jwk, &public).expect("JWK export"));
    // §22.4.5 jwk export: SHA-1 → the bare "RSA-OAEP".
    assert_eq!(jwk.alg.as_deref(), Some("RSA-OAEP"));
    assert!(jwk.n.is_some() && jwk.e.is_some());
    assert!(jwk.d.is_none());
    let reimported = import_key(
        KeyFormat::Jwk,
        import_alg(RsaVariant::RsaOaep, HashAlgorithm::Sha1),
        true,
        vec![KeyUsage::Encrypt],
        KeyData::Jwk(Box::new(jwk)),
        crate::tests::rsa::panicking_fill,
    )
    .expect("public JWK re-import");
    assert_eq!(reimported.key_type, KeyType::Public);
    assert_eq!(reimported.material, public.material);
}

#[test]
fn import_oaep_public_with_decrypt_usage_is_syntax_error() {
    // §22.4.4: a public key accepts only {encrypt, wrapKey}; `decrypt` (a
    // private-half usage) on an spki import is a SyntaxError.
    let (public, _private) = generate_pair(
        RsaVariant::RsaOaep,
        HashAlgorithm::Sha256,
        vec![KeyUsage::Encrypt, KeyUsage::Decrypt],
    );
    let der = expect_raw(export_key(KeyFormat::Spki, &public).expect("SPKI export"));
    let err = import_key(
        KeyFormat::Spki,
        import_alg(RsaVariant::RsaOaep, HashAlgorithm::Sha256),
        true,
        vec![KeyUsage::Decrypt],
        KeyData::Raw(der),
        crate::tests::rsa::panicking_fill,
    )
    .expect_err("decrypt is not a valid public-key usage");
    assert!(matches!(err, AlgorithmError::Syntax(_)), "got {err:?}");
}

#[test]
fn import_oaep_modulus_outside_2048_8192_is_not_supported() {
    use base64::engine::general_purpose::URL_SAFE_NO_PAD;
    use base64::Engine as _;
    // RSA-OAEP runs on the aws-lc-rs backend (2048..=8192 bits).  A public OAEP
    // key whose modulus is outside that range parses on the rsa crate but is
    // unusable for every OAEP op, so import rejects it (NotSupported), keeping an
    // accepted OAEP key always usable.  The 2048..=8192 bound is the aws-lc-rs
    // OAEP backend's range, distinct from the signing variants' import ceiling.
    // Fabricated odd moduli — public
    // import validates structure, not primality — so the test is fast.
    let oaep_public_import = |n_bytes: Vec<u8>| {
        let jwk = JsonWebKey {
            kty: Some("RSA".to_string()),
            n: Some(URL_SAFE_NO_PAD.encode(&n_bytes)),
            e: Some("AQAB".to_string()),
            ..Default::default()
        };
        import_key(
            KeyFormat::Jwk,
            import_alg(RsaVariant::RsaOaep, HashAlgorithm::Sha256),
            true,
            vec![KeyUsage::Encrypt],
            KeyData::Jwk(Box::new(jwk)),
            crate::tests::rsa::panicking_fill,
        )
    };
    // 8192 bits (1024 bytes) — at the upper bound → imports.
    oaep_public_import(vec![0xFFu8; 1024]).expect("an 8192-bit RSA-OAEP key imports");
    // 12288 bits (1536 bytes) — above the OAEP maximum → NotSupported.
    let too_big =
        oaep_public_import(vec![0xFFu8; 1536]).expect_err("over-8192 OAEP modulus is NotSupported");
    assert!(
        matches!(too_big, AlgorithmError::NotSupported(_)),
        "got {too_big:?}"
    );
    // 1024 bits (128 bytes) — below the OAEP minimum → NotSupported.
    let too_small =
        oaep_public_import(vec![0xFFu8; 128]).expect_err("under-2048 OAEP modulus is NotSupported");
    assert!(
        matches!(too_small, AlgorithmError::NotSupported(_)),
        "got {too_small:?}"
    );
}

#[test]
fn normalize_oaep_label_present_absent_and_wrap_paths() {
    // §22.3: `label` is optional → absent normalizes to `None`.
    let alg = normalize(Operation::Encrypt, RawAlgorithm::from_name("RSA-OAEP"))
        .expect("RSA-OAEP encrypt normalizes");
    assert_eq!(alg, NormalizedAlgorithm::RsaOaep { label: None });
    // A present `label` rides into the normalized algorithm by value.
    let mut raw = RawAlgorithm::from_name("RSA-OAEP");
    raw.label = Some(vec![0xAA, 0xBB, 0xCC]);
    let alg = normalize(Operation::Decrypt, raw).expect("RSA-OAEP decrypt normalizes");
    assert_eq!(
        alg,
        NormalizedAlgorithm::RsaOaep {
            label: Some(vec![0xAA, 0xBB, 0xCC])
        }
    );
    // §22.2: RSA-OAEP registers encrypt / decrypt ONLY — NOT wrapKey / unwrapKey
    // (nor sign / verify / get-key-length).  Normalizing for any of those fails
    // (NotSupported, *before* reading `label`); a wrapKey / unwrapKey call reaches
    // the OAEP params only via the VM's §14.3.11 step-3 / §14.3.12 step-3 encrypt /
    // decrypt fallback (the second normalize), never this primary one — which is
    // what keeps a side-effecting `label` getter from being read twice.
    for op in [
        Operation::WrapKey,
        Operation::UnwrapKey,
        Operation::Sign,
        Operation::GetKeyLength,
    ] {
        assert!(
            matches!(
                normalize(op, RawAlgorithm::from_name("RSA-OAEP")),
                Err(AlgorithmError::NotSupported(_))
            ),
            "RSA-OAEP must not register {op:?} (§22.2)",
        );
    }
}

#[test]
fn oaep_jwk_use_enc_accepted_sig_rejected() {
    // §22.4.4 step 5: an RSA-OAEP `jwk` with `use` present (+ non-empty usages)
    // must be "enc" (an encryption key) — "sig" (the signing-family value) is a
    // DataError.  The variant-aware `use` check distinguishes the families.
    let (public, _private) = generate_pair(
        RsaVariant::RsaOaep,
        HashAlgorithm::Sha256,
        vec![KeyUsage::Encrypt, KeyUsage::Decrypt],
    );
    let base = expect_jwk(export_key(KeyFormat::Jwk, &public).expect("JWK export"));

    let mut enc = base.clone();
    enc.use_ = Some("enc".to_string());
    let imported = import_key(
        KeyFormat::Jwk,
        import_alg(RsaVariant::RsaOaep, HashAlgorithm::Sha256),
        true,
        vec![KeyUsage::Encrypt],
        KeyData::Jwk(Box::new(enc)),
        crate::tests::rsa::panicking_fill,
    )
    .expect("use=enc is accepted for RSA-OAEP");
    assert_eq!(imported.key_type, KeyType::Public);

    let mut sig = base;
    sig.use_ = Some("sig".to_string());
    let err = import_key(
        KeyFormat::Jwk,
        import_alg(RsaVariant::RsaOaep, HashAlgorithm::Sha256),
        true,
        vec![KeyUsage::Encrypt],
        KeyData::Jwk(Box::new(sig)),
        crate::tests::rsa::panicking_fill,
    )
    .expect_err("use=sig is rejected for RSA-OAEP");
    assert!(matches!(err, AlgorithmError::Data(_)), "got {err:?}");
}

#[test]
fn rsassa_jwk_use_enc_rejected() {
    // The mirror guard: a signing-family `jwk` still requires `use` = "sig"
    // (§20.9.4 step 4) — "enc" (the RSA-OAEP value) is a DataError, so the
    // variant-aware `use` check did not loosen the signing families.
    let (public, _private) = generate_pair(
        RsaVariant::RsassaPkcs1V15,
        HashAlgorithm::Sha256,
        vec![KeyUsage::Sign, KeyUsage::Verify],
    );
    let mut jwk = expect_jwk(export_key(KeyFormat::Jwk, &public).expect("JWK export"));
    jwk.use_ = Some("enc".to_string());
    let err = import_key(
        KeyFormat::Jwk,
        import_alg(RsaVariant::RsassaPkcs1V15, HashAlgorithm::Sha256),
        true,
        vec![KeyUsage::Verify],
        KeyData::Jwk(Box::new(jwk)),
        crate::tests::rsa::panicking_fill,
    )
    .expect_err("use=enc is rejected for RSASSA-PKCS1-v1_5");
    assert!(matches!(err, AlgorithmError::Data(_)), "got {err:?}");
}

// ---------------------------------------------------------------------------
// encrypt / decrypt op-set (the aws-lc-rs backend, §22.4.1 / §22.4.2)
// ---------------------------------------------------------------------------

#[test]
fn oaep_encrypt_decrypt_round_trip_across_hashes_and_labels() {
    // §22.4.1 → §22.4.2 round-trip through the PUBLIC ops API (ops::encrypt /
    // ops::decrypt), so it also pins the op-dispatch generalization (plan memo
    // `memory/crypto-subtle-full-pr5b-plan.md` §2.2): the op takes the KEY (RSA
    // keys have no flat byte form), not a pre-extracted `as_bytes()` — the
    // pre-fix path `unreachable!`-panicked for an RSA key.
    // Every WebCrypto hash + an absent / ASCII / NON-UTF-8 label (the binary
    // `BufferSource` the `rsa` crate's String label cannot carry).
    let plaintext = b"a quick brown fox";
    for hash in [
        HashAlgorithm::Sha1,
        HashAlgorithm::Sha256,
        HashAlgorithm::Sha384,
        HashAlgorithm::Sha512,
    ] {
        let (public, private) = generate_pair(
            RsaVariant::RsaOaep,
            hash,
            vec![KeyUsage::Encrypt, KeyUsage::Decrypt],
        );
        for label in [
            None,
            Some(&b"app-label"[..]),
            Some(&[0x00, 0x01, 0xFE, 0xFF, 0x80][..]),
        ] {
            let ciphertext = encrypt(oaep_alg(Operation::Encrypt, label), &public, plaintext)
                .expect("RSA-OAEP encrypt");
            // RSA ciphertext is exactly the modulus size (2048-bit = 256 bytes)
            // and never the plaintext (OAEP is randomized — fresh seed each call).
            assert_eq!(ciphertext.len(), 256, "hash {hash:?}");
            assert_ne!(ciphertext.as_slice(), plaintext);
            let recovered = decrypt(oaep_alg(Operation::Decrypt, label), &private, &ciphertext)
                .expect("RSA-OAEP decrypt");
            assert_eq!(recovered, plaintext, "hash {hash:?}, label {label:?}");
        }
    }
}

#[test]
fn oaep_absent_and_empty_label_interoperate() {
    // WebCrypto treats an absent `label` as the empty label (RFC 3447 §7.1
    // default L = ""), so encrypt-absent ↔ decrypt-empty (and the reverse) must
    // round-trip — pinned by the backend's empty→None label canonicalization.
    let (public, private) = generate_pair(
        RsaVariant::RsaOaep,
        HashAlgorithm::Sha256,
        vec![KeyUsage::Encrypt, KeyUsage::Decrypt],
    );
    let plaintext = b"label parity";
    let empty = Some(&[][..]);
    let ct_absent = encrypt(oaep_alg(Operation::Encrypt, None), &public, plaintext).unwrap();
    assert_eq!(
        decrypt(oaep_alg(Operation::Decrypt, empty), &private, &ct_absent).unwrap(),
        plaintext
    );
    let ct_empty = encrypt(oaep_alg(Operation::Encrypt, empty), &public, plaintext).unwrap();
    assert_eq!(
        decrypt(oaep_alg(Operation::Decrypt, None), &private, &ct_empty).unwrap(),
        plaintext
    );
}

#[test]
fn oaep_decrypt_wrong_label_is_operation_error() {
    let (public, private) = generate_pair(
        RsaVariant::RsaOaep,
        HashAlgorithm::Sha256,
        vec![KeyUsage::Encrypt, KeyUsage::Decrypt],
    );
    let ciphertext = encrypt(
        oaep_alg(Operation::Encrypt, Some(b"label-a")),
        &public,
        b"secret",
    )
    .expect("encrypt with label-a");
    let err = decrypt(
        oaep_alg(Operation::Decrypt, Some(b"label-b")),
        &private,
        &ciphertext,
    )
    .expect_err("decrypt with the wrong label fails");
    assert!(matches!(err, AlgorithmError::Operation(_)), "got {err:?}");
}

#[test]
fn oaep_decrypt_garbage_ciphertext_is_operation_error_not_panic() {
    let (_public, private) = generate_pair(
        RsaVariant::RsaOaep,
        HashAlgorithm::Sha256,
        vec![KeyUsage::Encrypt, KeyUsage::Decrypt],
    );
    // A wrong-size ciphertext and a modulus-size all-zero block both fail OAEP
    // decode as an OperationError (the aws-lc-rs backend returns Err — no panic).
    for ciphertext in [vec![0xAB; 10], vec![0x00; 256]] {
        let err = decrypt(oaep_alg(Operation::Decrypt, None), &private, &ciphertext)
            .expect_err("garbage ciphertext fails");
        assert!(matches!(err, AlgorithmError::Operation(_)), "got {err:?}");
    }
}

#[test]
fn oaep_encrypt_plaintext_too_long_is_operation_error() {
    // §22.4.1 / RFC 3447 §7.1: the message must be ≤ k − 2·hLen − 2 bytes
    // (2048-bit, SHA-256 → 190).  An over-length plaintext is an OperationError.
    let (public, _private) = generate_pair(
        RsaVariant::RsaOaep,
        HashAlgorithm::Sha256,
        vec![KeyUsage::Encrypt, KeyUsage::Decrypt],
    );
    let err = encrypt(oaep_alg(Operation::Encrypt, None), &public, &vec![0u8; 256])
        .expect_err("an over-length plaintext fails");
    assert!(matches!(err, AlgorithmError::Operation(_)), "got {err:?}");
}

#[test]
fn oaep_encrypt_requires_public_key_invalid_access() {
    // §22.4.1 step 1: the backend's `require_public` gate (the type check the
    // op-dispatch inherits) rejects a private key with InvalidAccessError — pin
    // it directly, since the ops usage-split keeps a private key from carrying
    // the `encrypt` usage that would otherwise reach here.
    let (_public, private) = generate_pair(
        RsaVariant::RsaOaep,
        HashAlgorithm::Sha256,
        vec![KeyUsage::Decrypt, KeyUsage::UnwrapKey],
    );
    let err = crate::rsa::oaep_encrypt(&private, HashAlgorithm::Sha256, None, b"x")
        .expect_err("a private key cannot OAEP-encrypt");
    assert!(
        matches!(err, AlgorithmError::InvalidAccess(_)),
        "got {err:?}"
    );
}

#[test]
fn oaep_decrypt_requires_private_key_invalid_access() {
    // §22.4.2 step 1: the backend's private-DER gate rejects a public-only key
    // with InvalidAccessError.  (Both halves need a usage — §14.3.6 forbids an
    // empty private half — so request encrypt + decrypt and take the public.)
    let (public, _private) = generate_pair(
        RsaVariant::RsaOaep,
        HashAlgorithm::Sha256,
        vec![KeyUsage::Encrypt, KeyUsage::Decrypt],
    );
    let err = crate::rsa::oaep_decrypt(&public, HashAlgorithm::Sha256, None, &[0u8; 256])
        .expect_err("a public key cannot OAEP-decrypt");
    assert!(
        matches!(err, AlgorithmError::InvalidAccess(_)),
        "got {err:?}"
    );
}

#[test]
fn oaep_wrap_unwrap_aes_key_round_trip() {
    // §14.3.11 / §14.3.12: RSA-OAEP registers no own wrap op, so wrapKey /
    // unwrapKey fall back to the encrypt / decrypt op — this pins the generic
    // wrap/unwrap path reaches the RSA-OAEP arm of the generalized dispatch
    // (the reachability invariant of plan memo
    // `memory/crypto-subtle-full-pr5b-plan.md` §2.2, distinct from the direct
    // encrypt test).
    let (public, private) = generate_pair(
        RsaVariant::RsaOaep,
        HashAlgorithm::Sha256,
        vec![KeyUsage::WrapKey, KeyUsage::UnwrapKey],
    );
    let aes_raw = vec![0x24u8; 16];
    let aes_key = aes_gcm_key(&aes_raw);
    // `ops::wrap_key` / `unwrap_key` receive the encrypt / decrypt-normalized
    // `RsaOaep` form (the §14.3.11 / §14.3.12 fallback the VM resolves a
    // wrapKey / unwrapKey call to — RSA-OAEP registers no own wrap op, §22.2).
    let wrapped = wrap_key(
        oaep_alg(Operation::Encrypt, None),
        &public,
        &aes_key,
        KeyFormat::Raw,
    )
    .expect("RSA-OAEP wrapKey");
    assert_eq!(wrapped.len(), 256);
    let unwrapped = unwrap_key(oaep_alg(Operation::Decrypt, None), &private, &wrapped)
        .expect("RSA-OAEP unwrapKey");
    // The §14.3.12 op returns the decrypted key bytes (the raw AES material the
    // VM then imports); for the `raw` format that is the AES key verbatim.
    assert_eq!(unwrapped, aes_raw);
}

#[test]
fn oaep_wrap_unwrap_jwk_format_round_trip() {
    // The `jwk`-format wrap path (distinct from the `raw` round-trip above):
    // RSA-OAEP wraps the JWK *serialization* and unwrap recovers it.  The
    // serialization is unpadded (the AES-KW 8-byte padding does NOT apply to the
    // RSA-OAEP encrypt fallback — Codex #322 R1), so a JWK that fits the OAEP
    // length limit wraps cleanly.
    let (public, private) = generate_pair(
        RsaVariant::RsaOaep,
        HashAlgorithm::Sha256,
        vec![KeyUsage::WrapKey, KeyUsage::UnwrapKey],
    );
    let aes_raw = vec![0x71u8; 16];
    let aes_key = aes_gcm_key(&aes_raw);
    let wrapped = wrap_key(
        oaep_alg(Operation::Encrypt, None),
        &public,
        &aes_key,
        KeyFormat::Jwk,
    )
    .expect("RSA-OAEP wrapKey (jwk)");
    let json = unwrap_key(oaep_alg(Operation::Decrypt, None), &private, &wrapped)
        .expect("RSA-OAEP unwrapKey (jwk)");
    // The unwrapped bytes are the JWK JSON the VM parses + imports.
    let jwk = crate::jwk::from_json_bytes(&json).expect("unwrapped bytes are a valid JWK");
    assert_eq!(jwk.kty.as_deref(), Some("oct"));
}

#[test]
fn oaep_wrap_does_not_aes_kw_pad_a_jwk_over_the_oaep_limit() {
    // §14.3.11 step-14 Note: the AES-KW 8-byte padding must NOT apply to an
    // RSA-OAEP wrap.  Demonstrate the failure mode the old unconditional padding
    // caused: a payload at the exact OAEP limit encrypts, but once padded to the
    // next 8-byte block it exceeds the limit.  (2048-bit / SHA-512 → limit =
    // 256 − 2·64 − 2 = 126 bytes; `pad_to_aes_kw_block` rounds 126 → 128.)
    let (public, _private) = generate_pair(
        RsaVariant::RsaOaep,
        HashAlgorithm::Sha512,
        vec![KeyUsage::Encrypt, KeyUsage::Decrypt],
    );
    let at_limit = vec![0x5Au8; 126];
    encrypt(oaep_alg(Operation::Encrypt, None), &public, &at_limit)
        .expect("a 126-byte payload fits the OAEP limit unpadded");
    let padded = crate::jwk::pad_to_aes_kw_block(at_limit);
    assert_eq!(padded.len(), 128);
    encrypt(oaep_alg(Operation::Encrypt, None), &public, &padded)
        .expect_err("the AES-KW-padded 128-byte payload exceeds the OAEP limit");
}

#[test]
fn oaep_generate_below_minimum_modulus_is_operation_error() {
    // RSA-OAEP runs on aws-lc-rs (OAEP keys 2048..=8192 bits); a sub-2048 key
    // would generate on the `rsa` crate yet be unusable for encrypt/decrypt, so
    // generateKey rejects it up front (OperationError) rather than minting an
    // unusable key.  The floor is OAEP-specific (the check precedes keygen).
    let err = generate_key(
        keygen_alg(RsaVariant::RsaOaep, 1024, HashAlgorithm::Sha256),
        true,
        vec![KeyUsage::Encrypt, KeyUsage::Decrypt],
        seeded_fill(0x17),
    )
    .expect_err("a sub-2048 RSA-OAEP modulus is rejected at generate");
    assert!(matches!(err, AlgorithmError::Operation(_)), "got {err:?}");
}

#[test]
fn oaep_import_below_minimum_modulus_is_not_supported() {
    // A 1024-bit key generated as a *signing* key (where the pure-Rust `rsa`
    // backend imposes no floor) imports fine as RSASSA but NOT as RSA-OAEP: the
    // aws-lc-rs OAEP backend can't use a sub-2048 modulus, so importKey rejects
    // it as an unsupported capability (NotSupported) instead of accepting an
    // unusable key.  Pinned across pkcs8 (private) + spki (public).  The
    // successful 1024-bit RSASSA keygen also pins the floor is OAEP-specific.
    let (public_1024, private_1024) = match generate_key(
        keygen_alg(RsaVariant::RsassaPkcs1V15, 1024, HashAlgorithm::Sha256),
        true,
        vec![KeyUsage::Sign, KeyUsage::Verify],
        seeded_fill(0x29),
    )
    .expect("a 1024-bit RSASSA key has no floor")
    {
        GeneratedKey::Pair { public, private } => (public, private),
        GeneratedKey::Single(_) => panic!("RSA generateKey yields a key pair"),
    };

    let pkcs8 = expect_raw(export_key(KeyFormat::Pkcs8, &private_1024).expect("PKCS#8 export"));
    let err = import_der(RsaVariant::RsaOaep, KeyFormat::Pkcs8, pkcs8)
        .expect_err("a sub-2048 RSA-OAEP private import is rejected");
    assert!(
        matches!(err, AlgorithmError::NotSupported(_)),
        "pkcs8 {err:?}"
    );

    let spki = expect_raw(export_key(KeyFormat::Spki, &public_1024).expect("SPKI export"));
    let err = import_der(RsaVariant::RsaOaep, KeyFormat::Spki, spki)
        .expect_err("a sub-2048 RSA-OAEP public import is rejected");
    assert!(
        matches!(err, AlgorithmError::NotSupported(_)),
        "spki {err:?}"
    );
}

#[test]
fn oaep_import_of_a_multi_prime_key_is_not_supported_and_signing_keys_are_accepted() {
    // T-oaep-multi: the aws-lc-rs OAEP backend reads only two-prime keys, so a
    // multi-prime RSA-OAEP private key (pkcs8 version multi, jwk `oth`, or a
    // CRT-less jwk whose primes are recovered) is NotSupported
    // (`#11-rsa-oaep-backend-reunify`), while the signing families accept it.
    use super::fixtures::{MULTI3_2048, REC_E65537_2048};
    let fx = &MULTI3_2048;
    let oaep = |format, data, fill: &mut dyn FnMut(&mut [u8]) -> Result<(), AlgorithmError>| {
        import_key(
            format,
            import_alg(RsaVariant::RsaOaep, HashAlgorithm::Sha256),
            true,
            vec![KeyUsage::Decrypt],
            data,
            fill,
        )
    };
    let mut no_draw = panicking_fill;
    let mut seeded = seeded_fill(0x0A);
    for (row, result) in [
        (
            "pkcs8 version multi",
            oaep(KeyFormat::Pkcs8, KeyData::Raw(fx.pkcs8()), &mut no_draw),
        ),
        (
            "jwk oth",
            oaep(
                KeyFormat::Jwk,
                KeyData::Jwk(Box::new(fx.jwk_private())),
                &mut no_draw,
            ),
        ),
        (
            "crt-less jwk (recovered)",
            oaep(
                KeyFormat::Jwk,
                KeyData::Jwk(Box::new(fx.jwk_private_without_crt())),
                &mut seeded,
            ),
        ),
    ] {
        let err = result.expect_err(row);
        assert!(
            matches!(err, AlgorithmError::NotSupported(_)),
            "{row}: {err:?}"
        );
    }
    // Control: the same keys import for the signing families.
    for variant in [RsaVariant::RsassaPkcs1V15, RsaVariant::RsaPss] {
        import_key(
            KeyFormat::Pkcs8,
            import_alg(variant, HashAlgorithm::Sha256),
            true,
            vec![KeyUsage::Sign],
            KeyData::Raw(fx.pkcs8()),
            panicking_fill,
        )
        .expect("a multi-prime signing key imports");
    }
    // Control: a two-prime RSA-OAEP key imports.
    oaep(
        KeyFormat::Pkcs8,
        KeyData::Raw(REC_E65537_2048.pkcs8()),
        &mut no_draw,
    )
    .expect("a two-prime RSA-OAEP key imports");
}

/// The decryption-call forms that count as an rsa-crate private-key decryption
/// when the file also names the crate's `PrivateKey`: the label reported, the
/// marker, and whether it must start at an identifier boundary (`DecryptingKey`
/// must not match inside aws-lc's `OaepPrivateDecryptingKey`; the trait path
/// `Decryptor::decrypt` is matched as a suffix so `RandomizedDecryptor::decrypt`
/// is caught too).
const DECRYPT_FORMS: [(&str, &str, bool); 5] = [
    (".decrypt( on the crate's PrivateKey", ".decrypt(", false),
    (
        ".decrypt( on the crate's PrivateKey",
        ".decrypt_blinded(",
        false,
    ),
    (
        "DecryptingKey on the crate's PrivateKey",
        "DecryptingKey",
        true,
    ),
    (
        "decrypt_with_rng( on the crate's PrivateKey",
        "decrypt_with_rng(",
        true,
    ),
    (
        "Decryptor::decrypt on the crate's PrivateKey",
        "Decryptor::decrypt",
        false,
    ),
];

/// The markers of an rsa-crate private-key decryption or an unblinded rsa-crate
/// signature in `text` (comment lines skipped): OAEP / PKCS#1 v1.5 encryption
/// padding types, the method forms of the crate's decrypt and rng-less sign
/// calls, and the [`DECRYPT_FORMS`] in a file that names the crate's
/// `PrivateKey`.
fn rsa_crate_decrypt_or_unblinded_sign_markers(text: &str) -> Vec<&'static str> {
    let mut found = Vec::new();
    let mut names_private_key = false;
    let mut decrypt_labels: Vec<&'static str> = Vec::new();
    for line in text.lines().filter(|l| !l.trim_start().starts_with("//")) {
        for marker in ["Oaep::", "Oaep<"] {
            if line
                .match_indices(marker)
                .any(|(i, _)| word_before(line, i))
            {
                found.push(marker);
            }
        }
        for marker in [
            "Pkcs1v15Encrypt",
            ".oaep_decrypt",
            ".pkcs1v15_decrypt",
            ".pss_sign",
            ".pkcs1v15_sign",
            ".sign(",
        ] {
            if line.contains(marker) {
                found.push(marker);
            }
        }
        for (label, marker, bounded) in DECRYPT_FORMS {
            let hit = line.match_indices(marker).any(|(i, m)| {
                // A bounded marker starts at an identifier boundary and, if it
                // ends in an identifier character, ends at one.
                !bounded
                    || (word_before(line, i)
                        && (!m.ends_with(is_ident_char)
                            || !line[i + m.len()..].starts_with(is_ident_char)))
            });
            if hit && !decrypt_labels.contains(&label) {
                decrypt_labels.push(label);
            }
        }
        if line.match_indices("PrivateKey").any(|(i, m)| {
            word_before(line, i)
                && !line[i + m.len()..].starts_with(|c: char| c.is_alphanumeric() || c == '_')
        }) {
            names_private_key = true;
        }
    }
    if names_private_key {
        found.extend(decrypt_labels);
    }
    found
}

/// The non-comment lines of the top-level `fn name` of `text`, from its
/// signature to the closing `}` at column 0; `None` if there is no such fn.
fn top_level_fn_body<'a>(text: &'a str, name: &str) -> Option<Vec<&'a str>> {
    let signature = format!("fn {name}(");
    let mut lines = text
        .lines()
        .skip_while(|l| l.trim_start().starts_with("//") || !l.contains(&signature));
    let mut body = vec![lines.next()?];
    for line in lines {
        body.push(line);
        if line == "}" {
            return Some(
                body.into_iter()
                    .filter(|l| !l.trim_start().starts_with("//"))
                    .collect(),
            );
        }
    }
    None
}

#[test]
fn rsa_oaep_decryption_runs_on_constant_time_aws_lc_not_rsa_crate() {
    // T-trip.  RSA-OAEP decryption is the chosen-ciphertext oracle of the Marvin
    // attack; rsa 0.10 hardens its private-key operation but that is not a
    // verified constant-time guarantee, so elidex keeps decryption on the
    // aws-lc-rs backend (plan D5; `#11-rsa-oaep-backend-reunify` lifts it).  A
    // POSITIVE and NEGATIVE contract:
    //
    //  (positive) `rsa/oaep.rs` performs the decryption through aws-lc-rs's
    //  `OaepPrivateDecryptingKey`; and
    //  (negative) no rsa-crate private-key decryption or rng-less signature
    //  appears anywhere in `src/` (`tests/` is skipped: this file holds the
    //  marker strings).  The signing calls must be `sign_with_rng` (D3).
    //
    // The markers are rsa-crate-specific: aws-lc-rs decrypts on
    // `OaepPrivateDecryptingKey::decrypt`, a key that is not the crate's
    // `PrivateKey`, so the backend never false-matches.
    // Control: every marker class is detected in a synthetic line, and the
    // allowed forms are not.
    for (sample, marker) in [
        ("let p = Oaep::new::<Sha256>();", "Oaep::"),
        ("let p: Oaep<Sha256>;", "Oaep<"),
        ("key.decrypt(Pkcs1v15Encrypt, &ct)", "Pkcs1v15Encrypt"),
        ("key.oaep_decrypt(padding, &ct)", ".oaep_decrypt"),
        ("key.pkcs1v15_decrypt(&ct)", ".pkcs1v15_decrypt"),
        ("key.pss_sign(rng, &d)", ".pss_sign"),
        ("key.pkcs1v15_sign(rng, &d)", ".pkcs1v15_sign"),
        ("key.sign(scheme, &d)", ".sign("),
    ] {
        assert!(
            rsa_crate_decrypt_or_unblinded_sign_markers(sample).contains(&marker),
            "control: `{sample}` is detected as {marker}"
        );
    }
    for (sample, label) in [
        (
            "use rsa::PrivateKey;\nlet pt = key.decrypt_blinded(&mut rng, p, &ct);",
            ".decrypt( on the crate's PrivateKey",
        ),
        (
            "use rsa::PrivateKey;\nlet k = oaep::DecryptingKey::new(key);",
            "DecryptingKey on the crate's PrivateKey",
        ),
        (
            "use rsa::PrivateKey;\nlet pt = k.decrypt_with_rng(&mut rng, &ct);",
            "decrypt_with_rng( on the crate's PrivateKey",
        ),
        (
            "use rsa::PrivateKey;\nlet pt = RandomizedDecryptor::decrypt(&k, &ct);",
            "Decryptor::decrypt on the crate's PrivateKey",
        ),
    ] {
        assert!(
            rsa_crate_decrypt_or_unblinded_sign_markers(sample).contains(&label),
            "control: `{sample}` is detected as {label}"
        );
    }
    for allowed in [
        "key.sign_with_rng(&mut rng, scheme, &d)",
        "oaep_decrypt(variant, key, &ct)",
        "// Oaep::new is the rsa crate's padding",
        "let k = OaepPrivateDecryptingKey::new(x); k.decrypt(a, b, c)",
        // aws-lc's key type contains `DecryptingKey` but is not the crate's.
        "use rsa::PrivateKey;\nuse aws_lc_rs::rsa::OaepPrivateDecryptingKey;",
        // A decrypt form in a file that does not name the crate's PrivateKey.
        "let pt = k.decrypt_with_rng(&mut rng, &ct);",
    ] {
        assert!(
            rsa_crate_decrypt_or_unblinded_sign_markers(allowed).is_empty(),
            "control: `{allowed}` is allowed"
        );
    }

    // Resolved at run time, not with `env!`: a shared target dir reuses another worktree's test binary, whose baked-in path would scan that tree.
    let src = std::path::PathBuf::from(
        std::env::var_os("CARGO_MANIFEST_DIR")
            .expect("cargo / nextest set CARGO_MANIFEST_DIR at run time"),
    )
    .join("src");

    // (positive) the OAEP decrypt path runs on aws-lc-rs: `oaep_decrypt` builds
    // the aws-lc-rs key (comment lines do not count).
    let oaep = std::fs::read_to_string(src.join("rsa").join("oaep.rs")).expect("read rsa/oaep.rs");
    let sample = "// OaepPrivateDecryptingKey::new\nfn oaep_decrypt(a: A) {\n    // OaepPrivateDecryptingKey::new\n}\nfn other() {\n    OaepPrivateDecryptingKey::new(k)\n}\n";
    let body = top_level_fn_body(sample, "oaep_decrypt").expect("control: the fn is found");
    assert!(
        !body
            .iter()
            .any(|l| l.contains("OaepPrivateDecryptingKey::new")),
        "control: a comment and another fn do not satisfy the positive check"
    );
    let body = top_level_fn_body(&oaep, "oaep_decrypt").expect("rsa/oaep.rs declares oaep_decrypt");
    assert!(
        body.iter()
            .any(|l| l.contains("OaepPrivateDecryptingKey::new")),
        "`oaep_decrypt` in rsa/oaep.rs must perform RSA-OAEP decryption via the \
         constant-time aws-lc-rs OaepPrivateDecryptingKey (plan D5, the Marvin mitigation)"
    );

    // (negative) no rsa-crate private-key decryption or rng-less signature in src.
    for (path, body) in source_files() {
        let found = rsa_crate_decrypt_or_unblinded_sign_markers(&body);
        assert!(
            found.is_empty(),
            "{found:?} in {path}: rsa-crate decryption or an rng-less signature — \
             RSA-OAEP decryption must stay on the constant-time aws-lc-rs backend \
             (plan D5, `#11-rsa-oaep-backend-reunify`) and signing must blind \
             (`sign_with_rng`, plan D3)",
        );
    }
}
