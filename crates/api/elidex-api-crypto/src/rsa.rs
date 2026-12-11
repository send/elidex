//! RSA key import / export / key-management backend, on the `rsa` crate.
//! The op-sets split from it: [`signing`] holds sign / verify (WebCrypto §20
//! RSASSA-PKCS1-v1_5 / §21 RSA-PSS) and [`oaep`] holds RSA-OAEP (§22) on the
//! constant-time aws-lc-rs backend.  Reached only through
//! [`crate::ops`] (which runs the §14.3.x name / usage / extractable gates),
//! so the rsa-typed APIs are `pub(crate)` — not a public surface.
//!
//! Mirrors `ec`: the engine-independent [`crate::key::KeyMaterial::Rsa`]
//! stores the canonical SubjectPublicKeyInfo + PKCS#8 DER, and the typed
//! `rsa::PublicKey` / `PrivateKey` is reconstructed here at op time (the
//! asymmetric analogue of `Raw(bytes)` → cipher).  RSA has no flat semantic
//! byte form (its key is 8+ integers), so its canonical multi-component
//! encoding *is* the DER — the faithful RSA analogue of EC's SEC1-bytes
//! storage.  Import re-encodes to canonical DER (so a single storage form
//! backs every format).  Multi-prime keys (RFC 3447 §3.2, `u ≥ 2` primes) are
//! valid RSA keys, so a multi-prime `pkcs8` (RSAPrivateKey version multi) or
//! JWK `oth` import is accepted (WebCrypto §20.9.4 pkcs8 step 6 / jwk step 10)
//! and stored as a version-multi RSAPrivateKey ([`components`]); a CRT-less
//! private JWK is accepted too (RFC 7518 §6.3.2), its primes recovered from
//! `(n, e, d)` by [`recover`].

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine as _;
use rsa::pkcs8::spki::EncodePublicKey;
use rsa::traits::{PrivateKeyParts, PublicKeyParts};
use rsa::{BoxedUint, PrivateKey, PublicKey};

use crate::algorithm::RsaVariant;
use crate::error::AlgorithmError;
use crate::hash::HashAlgorithm;
use crate::jwk::JsonWebKey;
use crate::key::{normalize_usages, CryptoKeyData, KeyMaterial, KeyType, KeyUsage};
use crate::ops::{format_data_mismatch, ExportedKey, KeyData, KeyFormat};
use crate::rng::{RngFailure, TryClosureRng, DRAW_BUDGET_EXHAUSTED};

mod components;
use components::{
    b64, check_prime_bit_lengths, component_octets, crt_mismatch, crt_values, decode_public_pair,
    decode_rsa_pkcs8, decode_rsa_spki, decode_uint, encode_rsa_pkcs8, exceeds_max_prime_count,
    private_key_from_parts, public_key_from_parts, CrtField, CrtValues, DecodeError, OtherPrime,
    PrivateParts,
};

pub(crate) mod recover;

mod jwk;
use jwk::{export_jwk, import_jwk};

mod keygen_params;
pub(crate) use keygen_params::{
    minimal_be, validate_rsa_generate_capability, validate_rsa_keygen_params,
};

mod oaep;
pub(crate) use oaep::{oaep_decrypt, oaep_encrypt};

mod signing;
pub(crate) use signing::{sign, verify};

/// Upper bound on an **imported** RSA modulus (bits) — the ceiling
/// `components::decode_modulus` applies to every imported key (jwk / spki / pkcs8).
/// (The §20.8.4 below is the old number of §20.9.4; it is fixed when
/// `#11-ecs-mission-ratchet-rekey` lands.)
///
/// 16384 is the value every major browser caps import at: BoringSSL's
/// `OPENSSL_RSA_MAX_MODULUS_BITS` (Chrome's WebCrypto backend) and NSS's
/// `RSA_MAX_MODULUS_BITS` (Firefox).  WebCrypto §20.8.4 sets **no** import
/// maximum, so a modulus above this ceiling is an **elidex capability bound
/// (no spec §-anchor — the value is the UA convention)**, not malformed
/// material → NotSupported.  Public keys are built by
/// [`components::public_key_from_parts`] with an explicit size range (the rsa
/// crate's `from_public_key_der` would otherwise apply its default range,
/// `PublicKey::MIN_SIZE..=PublicKey::MAX_SIZE` = 1024..=8192) via the custom
/// [`components::decode_rsa_spki`] seam, so any size up to this ceiling imports.
pub(crate) const MAX_RSA_IMPORT_MODULUS_BITS: u32 = 16384;

/// Upper bound on a **generated** RSA modulus (bits) — the ceiling [`generate`]
/// applies to the script-controlled `modulusLength`.
///
/// 8192 is Chrome's generate cap (BoringSSL bounds keygen there: a >8192-bit
/// key takes minutes on the synchronous VM thread for no real security gain —
/// Chrome's own rationale).  Tighter than the 16384 *import* ceiling because
/// keygen, unlike import, runs the expensive prime search; an unbounded
/// `modulusLength` would hang / OOM the engine via untrusted script.  WebCrypto
/// §20.9.3 sets no maximum → an over-cap `modulusLength` is an OperationError
/// (the §20.9.3 step-4 generation-failure surface).
///
/// Also the ceiling on prime-factor recovery for a d-only private JWK
/// (`jwk_primes` in `rsa/jwk.rs`): a randomized factorization whose cost the script sets
/// through `n`, on the same VM thread, so the same bound.
pub(crate) const MAX_RSA_GENERATE_MODULUS_BITS: u32 = 8192;

/// Smallest `modulusLength` [`generate`] attempts: the rsa crate's own key-size
/// floor, `PublicKey::MIN_SIZE` (1024).  WebCrypto §20.5 bounds `modulusLength`
/// below only by 4, but Generate Key step 4 lets the generation fail ("If
/// generation of the key pair fails, then throw an OperationError"), so a
/// smaller request is that OperationError — a VM-defined limit, checked before
/// the crate is reached.  The engine generates no key below the crate's floor
/// (doing so would need the crate's `hazmat` feature, `new_with_exp_unchecked`).
/// Termination of the prime search does not rest on this floor: it rests on the
/// draw budget of [`generate_with_draw_budget`].
// `MIN_SIZE` is 1024 (the assertions below bound it far under `u32::MAX`).
#[allow(clippy::cast_possible_truncation)]
pub(crate) const MIN_RSA_GENERATE_MODULUS_BITS: u32 = PublicKey::MIN_SIZE as u32;

/// Lower bound on an **RSA-OAEP** modulus (bits).  Unlike the signing variants
/// (RSASSA-PKCS1-v1_5 / RSA-PSS, which run on the pure-Rust `rsa` crate at any
/// size), RSA-OAEP `encrypt` / `decrypt` run on the constant-time aws-lc-rs
/// backend ([`oaep`]), whose OAEP keys are restricted to `2048..=8192` bits
/// (`OaepPublicEncryptingKey::new` / `OaepPrivateDecryptingKey::new`,
/// aws-lc-rs 1.17 `rsa/encryption.rs`).  A smaller modulus would `generateKey`
/// / `importKey` successfully on the `rsa` crate yet be **unusable** for every
/// OAEP op (the aws-lc-rs key construction returns `Err` → OperationError), so
/// an accepted RSA-OAEP key would not be usable.  Reject it at the gate instead
/// (generate + import), so a successfully-imported RSA-OAEP key is always
/// usable.  WebCrypto §22 sets no minimum (the floor is a backend capability),
/// so this is NotSupported / OperationError, not a spec requirement.  The floor
/// is OAEP-specific — the signing families keep no minimum.
pub(crate) const MIN_RSA_OAEP_MODULUS_BITS: u32 = 2048;

/// Upper bound on an **RSA-OAEP** modulus (bits) — the mirror of
/// [`MIN_RSA_OAEP_MODULUS_BITS`].  The aws-lc-rs OAEP backend ([`oaep`]) accepts
/// only `2048..=8192` bits, so an RSA-OAEP key above 8192 would `generateKey` /
/// `importKey` on the `rsa` crate yet be **unusable** for every OAEP op
/// (aws-lc-rs key construction returns `Err` → OperationError).  Reject it at the
/// gate (generate + import), so a successfully-imported RSA-OAEP key is always
/// usable.  OAEP-specific — the signing families import up to
/// [`MAX_RSA_IMPORT_MODULUS_BITS`].
pub(crate) const MAX_RSA_OAEP_MODULUS_BITS: u32 = 8192;

// Compile-time invariants on the modulus ceilings: the import ceiling must
// EXCEED the rsa crate's own default `MAX_SIZE` (8192) for the explicit
// `new_with_size_limits` range to matter; generate is no looser than import (you
// can import a key larger than you can generate); and the RSA-OAEP range is
// non-empty.  (The OAEP upper bound and
// the generate ceiling happen to coincide at 8192 today but are INDEPENDENT — the
// OAEP bound tracks the aws-lc-rs backend, the generate bound tracks the keygen
// DoS budget — so they are deliberately not asserted equal; raising one must not
// silently constrain the other.)
const _: () = assert!(MAX_RSA_IMPORT_MODULUS_BITS as usize > PublicKey::MAX_SIZE);
const _: () = assert!(MAX_RSA_GENERATE_MODULUS_BITS <= MAX_RSA_IMPORT_MODULUS_BITS);
const _: () = assert!(MIN_RSA_OAEP_MODULUS_BITS < MAX_RSA_OAEP_MODULUS_BITS);
// The generate floor sits below the generate ceiling and the OAEP minimum, so it
// never narrows an otherwise-valid range.
const _: () = assert!(MIN_RSA_GENERATE_MODULUS_BITS < MAX_RSA_GENERATE_MODULUS_BITS);
const _: () = assert!(MIN_RSA_GENERATE_MODULUS_BITS <= MIN_RSA_OAEP_MODULUS_BITS);

/// Whether an RSA modulus of `bits` is outside the OAEP backend's usable range
/// for `variant`.  Only RSA-OAEP (the aws-lc-rs encrypt/decrypt backend) has a
/// range (`2048..=8192`); the signing variants import any size up to
/// [`MAX_RSA_IMPORT_MODULUS_BITS`].
fn rsa_oaep_modulus_out_of_range(variant: RsaVariant, bits: u32) -> bool {
    variant == RsaVariant::RsaOaep
        && !(MIN_RSA_OAEP_MODULUS_BITS..=MAX_RSA_OAEP_MODULUS_BITS).contains(&bits)
}

// ---------------------------------------------------------------------------
// importKey (WebCrypto §20.9.4 / §21.4.4)
// ---------------------------------------------------------------------------

/// `importKey` for an RSA algorithm (WebCrypto §20.9.4 RSASSA-PKCS1-v1_5 /
/// §21.4.4 RSA-PSS / §22.4.4 RSA-OAEP).  `hash` is the `RsaHashedImportParams`
/// hash (§20.8) carried on the produced key's `[[algorithm]]`.  `raw` is not a
/// registered RSA import format (§20.9.4 lists only spki / pkcs8 / jwk).
/// `fill_random` is the VM entropy seam; only a CRT-less private JWK draws
/// from it (the prime-factor recovery, [`recover`]).
pub(crate) fn import(
    variant: RsaVariant,
    hash: HashAlgorithm,
    format: KeyFormat,
    extractable: bool,
    usages: Vec<KeyUsage>,
    key_data: KeyData,
    fill_random: &mut dyn FnMut(&mut [u8]) -> Result<(), AlgorithmError>,
) -> Result<CryptoKeyData, AlgorithmError> {
    // Each branch runs the §-step order: the usage SyntaxError check (which
    // depends on the key type the format implies) precedes the key-material
    // parse (the DataError set).  `jwk` determines its key type from the `d`
    // member, so it validates usages internally.
    let imported = match (format, key_data) {
        (KeyFormat::Spki, KeyData::Raw(der)) => {
            // §20.9.4 spki: a public-only format.
            validate_import_usages(variant, KeyType::Public, &usages)?;
            let pubkey = parse_spki(&der)?;
            public_imported(&pubkey)?
        }
        (KeyFormat::Pkcs8, KeyData::Raw(der)) => {
            // §20.9.4 pkcs8: a private-only format.
            validate_import_usages(variant, KeyType::Private, &usages)?;
            let (privkey, crt) = parse_pkcs8(&der)?;
            private_imported(&privkey, &crt)?
        }
        (KeyFormat::Jwk, KeyData::Jwk(jwk)) => {
            import_jwk(variant, hash, extractable, &usages, &jwk, fill_random)?
        }
        (KeyFormat::Raw, _) => {
            return Err(AlgorithmError::NotSupported(
                "RSA import supports only the 'spki', 'pkcs8' and 'jwk' formats".to_string(),
            ));
        }
        // Format / data shape mismatch — the VM marshals them consistently
        // (spki/pkcs8 → Raw, jwk → Jwk), so this is a defensive guard.
        _ => return Err(format_data_mismatch()),
    };
    // An RSA-OAEP key outside the aws-lc-rs OAEP backend's modulus range
    // (2048..=8192, see [`MAX_RSA_OAEP_MODULUS_BITS`]) parses here but is unusable
    // for encrypt/decrypt — reject it as an unsupported capability, uniformly
    // across spki/pkcs8/jwk (every branch produces `imported.modulus_length`), so
    // an imported RSA-OAEP key is always usable.  The signing families import up
    // to [`MAX_RSA_IMPORT_MODULUS_BITS`].
    if rsa_oaep_modulus_out_of_range(variant, imported.modulus_length) {
        return Err(AlgorithmError::NotSupported(
            "RSA-OAEP modulus length is outside the supported range (2048-8192 bits)".to_string(),
        ));
    }
    // VM-defined limit, a defect against RFC 3447 §3.2 and WebCrypto §22.4.4
    // pkcs8 steps 6–7 / jwk steps 10.3–10.4: an RSA-OAEP private key with more
    // than two primes is valid and the spec continues to create the CryptoKey,
    // but the RSA-OAEP decryption backend (aws-lc-rs, [`oaep`]) reads only
    // two-prime keys (it rejects any other RSAPrivateKey version), so such a key
    // could never decrypt.  Rejected here, after the key is known to be valid,
    // as NotSupported; the signing families accept multi-prime keys.  Lifted by
    // `#11-rsa-oaep-backend-reunify`.
    if variant == RsaVariant::RsaOaep && imported.prime_count > 2 {
        return Err(AlgorithmError::NotSupported(
            "RSA-OAEP private keys with more than two primes are not supported".to_string(),
        ));
    }
    // §14.3.9 importKey generic step: a private key with empty usages is a
    // SyntaxError — but an RSA *public* key may have empty usages.  Checked
    // after the algorithm-specific parse, so a DataError from invalid material
    // wins.
    if imported.key_type == KeyType::Private && usages.is_empty() {
        return Err(AlgorithmError::Syntax("usages cannot be empty".to_string()));
    }
    let usages = normalize_usages(usages);
    Ok(CryptoKeyData {
        key_type: imported.key_type,
        extractable,
        algorithm: variant.key_algorithm(imported.modulus_length, imported.public_exponent, hash),
        usages,
        material: imported.material,
    })
}

/// The parsed-key facts an import branch produces before the generic
/// empty-usages gate + the `CryptoKeyData` assembly.
struct Imported {
    key_type: KeyType,
    material: KeyMaterial,
    modulus_length: u32,
    public_exponent: Vec<u8>,
    /// The number of primes of a private key (0 for a public key).
    prime_count: usize,
}

/// Parse a SubjectPublicKeyInfo (WebCrypto §20.9.4 spki steps 2–6) into a
/// public key, bounded by [`MAX_RSA_IMPORT_MODULUS_BITS`] (16384) with no lower
/// bound, instead of the rsa crate's default `1024..=8192`.  Decodes `n` / `e`
/// via the custom [`decode_rsa_spki`] seam, then applies the same bounds as the
/// jwk path — a modulus over the ceiling → NotSupported (capability), an
/// exponent over the rsa cap → NotSupported, and the structural validity (even
/// modulus, `e >= n`, …) via [`public_key_from_parts`] → DataError.  A non-RSA /
/// malformed SPKI is a DataError.
fn parse_spki(der: &[u8]) -> Result<PublicKey, AlgorithmError> {
    let (n, e) = decode_rsa_spki(der)
        .map_err(|err| decode_error(err, "invalid SubjectPublicKeyInfo RSA public key"))?;
    public_key_from_parts(n, e).map_err(|()| data("invalid SubjectPublicKeyInfo RSA public key"))
}

/// Parse a PKCS#8 PrivateKeyInfo (WebCrypto §20.9.4 pkcs8 steps 2–6): the
/// shared [`private_key_from_pkcs8`] decodes (OID + NULL parameters, the
/// two- or multi-prime RSAPrivateKey, the
/// [`MAX_RSA_IMPORT_MODULUS_BITS`] ceiling (NotSupported) before any other
/// component is decoded), builds and validates the key, and compares the
/// DER's CRT fields with the computed ones (step 6, DataError); the failures
/// are mapped here to their import classes.  Returns the key and its CRT
/// values, computed once.
fn parse_pkcs8(der: &[u8]) -> Result<(PrivateKey, CrtValues), AlgorithmError> {
    private_key_from_pkcs8(der).map_err(|err| match err {
        Pkcs8Error::Decode(err) => decode_error(err, "invalid PKCS#8 RSA private key"),
        Pkcs8Error::Key => data("invalid PKCS#8 RSA private key"),
        Pkcs8Error::NoCrt => data("RSA private key cannot be encoded"),
        Pkcs8Error::Inconsistent(field) => data_owned(format!(
            "PKCS#8 '{}' is inconsistent with the RSA private key",
            field.pkcs8_name()
        )),
    })
}

/// Why [`private_key_from_pkcs8`] failed; each caller maps it to its own class
/// (import → DataError / NotSupported, op-time reconstruction → OperationError).
enum Pkcs8Error {
    /// The DER decode ([`decode_rsa_pkcs8`]).
    Decode(DecodeError),
    /// The crate rejected the components.
    Key,
    /// A CRT value does not exist for the key ([`crt_values`] is `None`).
    NoCrt,
    /// The named CRT field of the DER disagrees with the one computed from the
    /// key ([`crt_mismatch`]).
    Inconsistent(CrtField),
}

/// The one decode of a PKCS#8 RSA private key into a typed key, for the
/// pkcs8 import and [`reconstruct_private`] (the sole caller of
/// [`decode_rsa_pkcs8`]): decode, build the key
/// ([`private_key_from_parts`]), compute its CRT values ([`crt_values`]), then
/// compare the CRT fields the DER supplied with them ([`crt_mismatch`], the
/// predicate the JWK import also uses).  WebCrypto §20.9.4 pkcs8 step 6: an
/// RSAPrivateKey that "is not a valid RSA private key according to
/// \[RFC3447\]" is a DataError.  RFC 3447 §3.2 states the validity of the
/// second representation by the congruences on dP / dQ / qInv / t_i, and
/// §A.1.2 defines the fields; that a disagreeing field is "not valid" (and
/// that `d_i` is compared with its §A.1.2 value) is VM-defined, matching the
/// JWK import.  The comparison needs the built key, so it follows the crate.
/// Returns the key and the computed CRT values.
fn private_key_from_pkcs8(der: &[u8]) -> Result<(PrivateKey, CrtValues), Pkcs8Error> {
    let (parts, supplied) = decode_rsa_pkcs8(der).map_err(Pkcs8Error::Decode)?;
    let privkey = private_key_from_parts(parts).map_err(|_| Pkcs8Error::Key)?;
    let computed = crt_values(&privkey).ok_or(Pkcs8Error::NoCrt)?;
    match crt_mismatch(&supplied, &computed) {
        Some(field) => Err(Pkcs8Error::Inconsistent(field)),
        None => Ok((privkey, computed)),
    }
}

/// Build the [`Imported`] facts for a public key: the canonical SPKI DER +
/// the modulus length / public exponent for the `[[algorithm]]`.
fn public_imported(pubkey: &PublicKey) -> Result<Imported, AlgorithmError> {
    Ok(Imported {
        key_type: KeyType::Public,
        material: KeyMaterial::Rsa {
            public_spki_der: encode_spki(pubkey)?,
            private_pkcs8_der: None,
        },
        modulus_length: modulus_bits(pubkey.n()),
        public_exponent: minimal_bytes(pubkey.e()),
        prime_count: 0,
    })
}

/// The CRT values of a validated private key, computed once per import /
/// generate and shared by the JWK consistency check and the PKCS#8 encoder.
/// `None` (a prime with no inverse modulo the primes before it; rsa 0.10 does
/// not test primality, so primes sharing a factor can validate) is reported as
/// the encoder's own failure, a DataError.
fn private_crt(privkey: &PrivateKey) -> Result<CrtValues, AlgorithmError> {
    crt_values(privkey).ok_or_else(|| data("RSA private key cannot be encoded"))
}

/// Build the [`Imported`] facts for a private key: the canonical PKCS#8
/// ([`encode_rsa_pkcs8`], version multi for more than two primes) + derived
/// SPKI DER.
fn private_imported(privkey: &PrivateKey, crt: &CrtValues) -> Result<Imported, AlgorithmError> {
    let private_pkcs8_der =
        encode_rsa_pkcs8(privkey, crt).map_err(|()| data("RSA private key cannot be encoded"))?;
    let public_spki_der = encode_spki(privkey.as_public_key())?;
    Ok(Imported {
        key_type: KeyType::Private,
        material: KeyMaterial::Rsa {
            public_spki_der,
            private_pkcs8_der: Some(private_pkcs8_der),
        },
        modulus_length: modulus_bits(privkey.n()),
        public_exponent: minimal_bytes(privkey.e()),
        prime_count: privkey.primes().len(),
    })
}

// ---------------------------------------------------------------------------
// generateKey (WebCrypto §20.9.3 / §21.4.3 / §22.4.3)
// ---------------------------------------------------------------------------

/// `generateKey` for an RSA algorithm (WebCrypto §20.9.3 RSASSA-PKCS1-v1_5 /
/// §21.4.3 RSA-PSS / §22.4.3 RSA-OAEP — `variant` selects the family, all three
/// share this `RsaHashedKeyGenParams` keygen) — returns the `(publicKey,
/// privateKey)` pair (the §17 `CryptoKeyPair`).  `fill_random` is the VM entropy seam,
/// fed through a draw-budgeted [`TryClosureRng`] into `PrivateKey::new_with_exp`'s
/// vetted prime generation.  `public_exponent` is the `RsaKeyGenParams.publicExponent`
/// big-endian `BigInteger`.  Generate Key step 2 runs §20.5
/// ([`validate_rsa_keygen_params`]) before any key generation; the rsa crate is
/// reached only with parameters §20.5 and the capability bounds accept, and its
/// failures are steps 3–4's OperationError.
pub(crate) fn generate<F>(
    variant: RsaVariant,
    modulus_length: u32,
    public_exponent: &[u8],
    hash: HashAlgorithm,
    extractable: bool,
    usages: &[KeyUsage],
    fill_random: F,
) -> Result<(CryptoKeyData, CryptoKeyData), AlgorithmError>
where
    F: FnMut(&mut [u8]) -> Result<(), AlgorithmError>,
{
    generate_with_draw_budget(
        variant,
        modulus_length,
        public_exponent,
        hash,
        extractable,
        usages,
        fill_random,
        RSA_GENERATE_DRAW_BUDGET,
    )
}

/// The draw budget of RSA key generation (VM-defined, the keygen search
/// budget): `B = 4 × D_max` rounded up to a power of two, where `D_max` is the
/// largest draw count measured over the supported lengths and exponents.  The
/// rsa 0.10 prime search draws one random start per sieve; a request that
/// exhausts the budget fails with Generate Key step 4's OperationError.
///
/// Measured (M-b: release build, 1024 / 2048 / 4096 / 8192 bits, e in
/// {3, 65537, 2^33 - 1, 3·5·7·…·29}, at head cad57906 / 14a0746c, rustc
/// 1.99.1): per-length maxima 106 / 304 / 52 / 108.  They are non-monotone in
/// the modulus length (the count has a geometric tail independent of it), so
/// one constant serves every length: 4 × 304 = 1216, rounded up to 2048.  The
/// coefficient 4 is VM-defined.  Pooled over the worst exponent the mean is
/// about 47.5 draws, so P(draws > 2048) is about e^(-2048/47.5) = 2e-19.
const RSA_GENERATE_DRAW_BUDGET: u64 = 2048;

/// [`generate`] with an explicit draw budget (the budget tests call this; the
/// production entry passes [`RSA_GENERATE_DRAW_BUDGET`]).  Each draw of the
/// adapter counts as one; a draw past `draw_budget` fails without calling the
/// seam, which ends the crate's prime search with `rsa::Error::Rng`.
#[allow(clippy::too_many_arguments)] // `generate`'s arguments + the budget
pub(crate) fn generate_with_draw_budget<F>(
    variant: RsaVariant,
    modulus_length: u32,
    public_exponent: &[u8],
    hash: HashAlgorithm,
    extractable: bool,
    usages: &[KeyUsage],
    mut fill_random: F,
    draw_budget: u64,
) -> Result<(CryptoKeyData, CryptoKeyData), AlgorithmError>
where
    F: FnMut(&mut [u8]) -> Result<(), AlgorithmError>,
{
    // §20.9.3 step 1 / §21.4.3 step 1: a usage outside {sign, verify}, or
    // §22.4.3 step 1: outside {encrypt, decrypt, wrapKey, unwrapKey}, is a
    // SyntaxError — before key generation.
    validate_generate_usages(variant, usages)?;
    // §20.9.3 / §21.4.3 / §22.4.3 step 2 (§20.5).
    // Strip leading zeros once; the checks accept any slice (they re-strip, O(1)
    // on a minimal one) but `public_exponent` itself is kept for the stored key.
    let e_min = minimal_be(public_exponent);
    validate_rsa_keygen_params(modulus_length, e_min)?;
    // Step 3 capability bounds: modulusLength floor + exponent cap.
    validate_rsa_generate_capability(modulus_length, e_min)?;
    // Bound the script-controlled `modulusLength` BEFORE the rsa crate
    // allocates + prime-searches at that bit size.  WebCrypto §20.9.3 sets no
    // maximum, but `modulusLength` is `[EnforceRange] unsigned long`, so an
    // untrusted `generateKey({modulusLength: 2**32 - 1})` would otherwise
    // OOM / hang the engine (the keygen runs on the VM thread).  The generate
    // ceiling ([`MAX_RSA_GENERATE_MODULUS_BITS`] = 8192, Chrome-faithful) is
    // tighter than the 16384 import ceiling — keygen's prime search is the
    // expensive part — so this rejects only abuse.
    if modulus_length > MAX_RSA_GENERATE_MODULUS_BITS {
        return Err(operation("RSA modulusLength exceeds the supported maximum"));
    }
    // RSA-OAEP runs on aws-lc-rs, whose OAEP keys are 2048..=8192 bits
    // ([`MAX_RSA_OAEP_MODULUS_BITS`]); a modulus outside that range would generate
    // here yet be unusable for encrypt/decrypt — reject before keygen so an
    // accepted RSA-OAEP key is always usable.  (Checked on the requested length,
    // which `new_with_exp` reproduces exactly; the upper bound coincides with the
    // generate ceiling, the lower bound is OAEP-specific.)
    if rsa_oaep_modulus_out_of_range(variant, modulus_length) {
        return Err(operation(
            "RSA-OAEP modulusLength is outside the supported range (2048-8192 bits)",
        ));
    }
    // §20.9.3 step 3 generates the key pair; step 4 turns a failure into an
    // OperationError (the elidex capability bounds above surface there too).
    // A seam failure is the seam's own error, an exhausted draw budget the
    // budget's OperationError (`rsa_error`).
    let exp = BoxedUint::from_be_slice_vartime(e_min);
    let privkey = {
        let mut rng = TryClosureRng::with_draw_budget(&mut fill_random, draw_budget);
        PrivateKey::new_with_exp(&mut rng, modulus_length as usize, exp)
            .map_err(|err| rsa_error(&err, &mut rng, "RSA key generation failed"))?
    };
    // The canonical DER + the actual modulus length / exponent for the key's
    // `[[algorithm]]` (the rsa crate generates a two-prime key).
    let imported = private_imported(&privkey, &private_crt(&privkey)?)?;
    let KeyMaterial::Rsa {
        public_spki_der,
        private_pkcs8_der,
    } = imported.material
    else {
        unreachable!("private_imported always returns KeyMaterial::Rsa");
    };
    // §20.9.3 step 8: the key's `publicExponent` is the `publicExponent`
    // member of the *normalized algorithm* (the caller's input bytes), NOT the
    // canonical form re-derived from the parsed key — so a non-minimal input
    // (e.g. a leading-zero `[0, 1, 0, 1]`) round-trips byte-identical.  The
    // modulus length is the generated key's actual bit length.
    let key_alg = variant.key_algorithm(imported.modulus_length, public_exponent.to_vec(), hash);
    // §20.9.3 steps 10-14: the public key — [[extractable]] always true (step 13),
    // usages = ∩(usages, {verify}) (step 14).
    let public = CryptoKeyData {
        key_type: KeyType::Public,
        extractable: true,
        algorithm: key_alg.clone(),
        usages: split_usages(variant, KeyType::Public, usages),
        material: KeyMaterial::Rsa {
            public_spki_der: public_spki_der.clone(),
            private_pkcs8_der: None,
        },
    };
    // §20.9.3 steps 15-19: the private key — [[extractable]] = the requested
    // value (step 18), usages = ∩(usages, {sign}) (step 19).
    let private_usages = split_usages(variant, KeyType::Private, usages);
    // §14.3.6 generateKey generic step: a CryptoKeyPair whose privateKey has
    // empty usages is a SyntaxError.
    if private_usages.is_empty() {
        return Err(AlgorithmError::Syntax("usages cannot be empty".to_string()));
    }
    let private = CryptoKeyData {
        key_type: KeyType::Private,
        extractable,
        algorithm: key_alg,
        usages: private_usages,
        material: KeyMaterial::Rsa {
            public_spki_der,
            private_pkcs8_der,
        },
    };
    Ok((public, private))
}

/// Whether `usage` is permitted for an RSA key of `variant` + `key_type`: the
/// §20.9.3/.4 + §21.4.3/.4 sign-family split (public → `verify`, private →
/// `sign`) for RSASSA-PKCS1-v1_5 / RSA-PSS, or the §22.4.3/.4 OAEP split
/// (public → `encrypt` / `wrapKey`, private → `decrypt` / `unwrapKey`) for
/// RSA-OAEP.  One predicate so the generate / import / pair-split usage checks
/// can't drift by variant.
fn rsa_usage_permitted(variant: RsaVariant, usage: KeyUsage, key_type: KeyType) -> bool {
    match variant {
        RsaVariant::RsassaPkcs1V15 | RsaVariant::RsaPss => usage.is_rsa_sign_usage(key_type),
        RsaVariant::RsaOaep => usage.is_rsa_oaep_usage(key_type),
    }
}

/// The allowed-usages clause for an RSA `variant`'s generate-time SyntaxError
/// message (the union of the public + private halves' usages).
fn rsa_allowed_usages(variant: RsaVariant) -> &'static str {
    match variant {
        RsaVariant::RsassaPkcs1V15 | RsaVariant::RsaPss => "the 'sign' and 'verify' usages",
        RsaVariant::RsaOaep => "the 'encrypt', 'decrypt', 'wrapKey' and 'unwrapKey' usages",
    }
}

/// The §20.9.3 / §21.4.3 / §22.4.3 step-1 usage check: every requested usage
/// must be valid for one half of the produced pair (the variant's usage split).
fn validate_generate_usages(
    variant: RsaVariant,
    usages: &[KeyUsage],
) -> Result<(), AlgorithmError> {
    let permitted = |u: KeyUsage| {
        rsa_usage_permitted(variant, u, KeyType::Public)
            || rsa_usage_permitted(variant, u, KeyType::Private)
    };
    if usages.iter().copied().all(permitted) {
        Ok(())
    } else {
        Err(AlgorithmError::Syntax(format!(
            "{} keys support only {}",
            variant.canonical_name(),
            rsa_allowed_usages(variant)
        )))
    }
}

/// The usage intersection for the `key_type` half of a generated key pair
/// (§20.9.3 steps 14 / 19, §22.4.3): keep the requested usages permitted for
/// that key type + `variant` (sign family public → {verify} / private →
/// {sign}; OAEP public → {encrypt, wrapKey} / private → {decrypt, unwrapKey}),
/// deduplicated + canonically ordered.
fn split_usages(variant: RsaVariant, key_type: KeyType, usages: &[KeyUsage]) -> Vec<KeyUsage> {
    normalize_usages(
        usages
            .iter()
            .copied()
            .filter(|&u| rsa_usage_permitted(variant, u, key_type))
            .collect(),
    )
}

// ---------------------------------------------------------------------------
// exportKey (WebCrypto §20.9.5 / §21.4.5)
// ---------------------------------------------------------------------------

/// `exportKey` for an RSA key (WebCrypto §20.9.5 / §21.4.5).  The §14.3.10
/// step-6 export-support + step-7 extractable gates already ran in
/// [`crate::ops::export_key`]; this performs the per-format `[[type]]` check
/// (InvalidAccessError) + encoding.  `raw` is not a registered RSA export
/// format.
pub(crate) fn export(
    variant: RsaVariant,
    hash: HashAlgorithm,
    format: KeyFormat,
    key: &CryptoKeyData,
) -> Result<ExportedKey, AlgorithmError> {
    match format {
        KeyFormat::Spki => {
            // §20.9.5 spki: [[type]] must be public.
            require_public(key)?;
            Ok(ExportedKey::Raw(rsa_public_der(key).to_vec()))
        }
        KeyFormat::Pkcs8 => {
            // §20.9.5 pkcs8: [[type]] must be private.
            Ok(ExportedKey::Raw(rsa_private_der(key)?.to_vec()))
        }
        KeyFormat::Jwk => Ok(ExportedKey::Jwk(Box::new(export_jwk(variant, hash, key)?))),
        KeyFormat::Raw => Err(AlgorithmError::NotSupported(
            "RSA export supports only the 'spki', 'pkcs8' and 'jwk' formats".to_string(),
        )),
    }
}

// ---------------------------------------------------------------------------
// Shared helpers
// ---------------------------------------------------------------------------

/// Reconstruct the typed `PublicKey` from a key's stored canonical SPKI DER
/// (export / verify).  The DER was produced by this crate, so a parse failure
/// is the §20.9.5 step-2 "key material cannot be accessed" OperationError, not
/// a DataError.
fn reconstruct_public(key: &CryptoKeyData) -> Result<PublicKey, AlgorithmError> {
    let (n, e) = decode_rsa_spki(rsa_public_der(key)).map_err(|_| key_inaccessible())?;
    public_key_from_parts(n, e).map_err(|()| key_inaccessible())
}

/// Reconstruct the typed `PrivateKey` and its CRT values from a key's stored
/// canonical PKCS#8 DER (export / sign), through the same
/// [`private_key_from_pkcs8`] as the pkcs8 import (so a multi-prime or
/// unbalanced key rebuilds as it was imported; the primes are stored, so
/// nothing is recovered here).  The stored form is written from the computed
/// CRT values, so the comparison always passes; any failure is the key
/// material being inaccessible.  Export uses the returned values, signing
/// discards them.  Requires `[[type]]` = private (InvalidAccessError).
fn reconstruct_private(key: &CryptoKeyData) -> Result<(PrivateKey, CrtValues), AlgorithmError> {
    private_key_from_pkcs8(rsa_private_der(key)?).map_err(|_| key_inaccessible())
}

/// The single mapping of an rsa crate error from an operation that drew from
/// the entropy seam through `rng` (key generation, signing): `Error::Rng` is
/// the adapter's first failure — the seam's own error, or the draw budget's
/// OperationError — and any other error is `other` as an OperationError.  An
/// `Error::Rng` with no recorded failure is an internal inconsistency
/// (OperationError).
fn rsa_error(err: &rsa::Error, rng: &mut TryClosureRng<'_>, other: &str) -> AlgorithmError {
    if !matches!(err, rsa::Error::Rng) {
        return operation(other);
    }
    match rng.take_error() {
        Some(RngFailure::Seam(seam_error)) => seam_error,
        Some(RngFailure::DrawBudgetExhausted) => operation(DRAW_BUDGET_EXHAUSTED),
        None => operation("the RSA random-number generator failed"),
    }
}

/// Validate the import usages for `(variant, key_type)` (WebCrypto §20.9.3 /
/// §20.9.4 "usages contains an entry which is not 'sign' / 'verify' →
/// SyntaxError"): a public key accepts only `verify`, a private key only
/// `sign`.
fn validate_import_usages(
    variant: RsaVariant,
    key_type: KeyType,
    usages: &[KeyUsage],
) -> Result<(), AlgorithmError> {
    if usages
        .iter()
        .all(|&u| rsa_usage_permitted(variant, u, key_type))
    {
        Ok(())
    } else {
        Err(AlgorithmError::Syntax(usage_message(variant, key_type)))
    }
}

fn usage_message(variant: RsaVariant, key_type: KeyType) -> String {
    let kind = match (variant, key_type) {
        (RsaVariant::RsaOaep, KeyType::Public) => {
            "public keys support only the 'encrypt' and 'wrapKey' usages"
        }
        (RsaVariant::RsaOaep, _) => {
            "private keys support only the 'decrypt' and 'unwrapKey' usages"
        }
        (_, KeyType::Public) => "public keys support only the 'verify' usage",
        (_, _) => "private keys support only the 'sign' usage",
    };
    format!("{} {}", variant.canonical_name(), kind)
}

/// The §20.9.5 spki "If `[[type]]` is not 'public' → InvalidAccessError" gate.
fn require_public(key: &CryptoKeyData) -> Result<(), AlgorithmError> {
    if key.key_type == KeyType::Public {
        Ok(())
    } else {
        Err(AlgorithmError::InvalidAccess(
            "the key is not a public key".to_string(),
        ))
    }
}

/// The stored canonical SPKI DER (always present for an RSA key).
fn rsa_public_der(key: &CryptoKeyData) -> &[u8] {
    key.material
        .rsa_public_der()
        .expect("an RSA key always stores its public SPKI DER")
}

/// The stored canonical PKCS#8 DER of an RSA **private** key — the §20.9.5
/// pkcs8 "If `[[type]]` is not 'private' → InvalidAccessError" gate.
fn rsa_private_der(key: &CryptoKeyData) -> Result<&[u8], AlgorithmError> {
    key.material
        .rsa_private_der()
        .ok_or_else(|| AlgorithmError::InvalidAccess("the key is not a private key".to_string()))
}

/// The canonical SubjectPublicKeyInfo DER of a public key.
fn encode_spki(pubkey: &PublicKey) -> Result<Vec<u8>, AlgorithmError> {
    Ok(pubkey
        .to_public_key_der()
        .map_err(|_| data("RSA public key cannot be encoded"))?
        .as_ref()
        .to_vec())
}

/// The modulus bit length (`RsaHashedKeyAlgorithm.modulusLength`, §20.7): the
/// actual bit length of `n` (WebCrypto §20.9.4 "the length, in bits, of the
/// RSA public modulus"), not its storage precision (a DER INTEGER for a
/// full-length modulus carries a leading `0x00`, and precisions are whole
/// limbs).
fn modulus_bits(n: &BoxedUint) -> u32 {
    n.bit_width_vartime()
}

/// The minimal big-endian octets of a public value (the stored
/// `publicExponent` of an imported key).
fn minimal_bytes(value: &BoxedUint) -> Vec<u8> {
    value.to_be_bytes_trimmed_vartime().into_vec()
}

/// The NotSupported of the import ceiling ([`MAX_RSA_IMPORT_MODULUS_BITS`], decided
/// on the octets by `components::decode_modulus`).
fn modulus_too_large() -> AlgorithmError {
    AlgorithmError::NotSupported("RSA modulus length exceeds the supported maximum".to_string())
}

/// The error of a failed component decode: the import ceiling and the exponent
/// cap are NotSupported capability boundaries, anything else is `malformed`
/// (DataError).
fn decode_error(err: DecodeError, malformed: &str) -> AlgorithmError {
    match err {
        DecodeError::Malformed => data(malformed),
        DecodeError::ModulusTooLarge => modulus_too_large(),
        DecodeError::ExponentTooLarge => AlgorithmError::NotSupported(
            "RSA public exponent exceeds the supported maximum".to_string(),
        ),
        DecodeError::TooManyPrimes => AlgorithmError::NotSupported(
            "RSA private key has more primes than supported".to_string(),
        ),
        DecodeError::PrimesTooLong => data("RSA private key primes are too long for the modulus"),
    }
}

fn data(msg: &str) -> AlgorithmError {
    AlgorithmError::Data(msg.to_string())
}

fn data_owned(msg: String) -> AlgorithmError {
    AlgorithmError::Data(msg)
}

fn operation(msg: &str) -> AlgorithmError {
    AlgorithmError::Operation(msg.to_string())
}

/// The §20.9.5 step-2 "key material cannot be accessed → OperationError" —
/// used for the (unreachable, key already validated) re-encode / reconstruct
/// failures.
fn key_inaccessible() -> AlgorithmError {
    AlgorithmError::Operation("the RSA key material cannot be accessed".to_string())
}
