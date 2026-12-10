//! RSA signing / verification (WebCrypto §20.9.1/.2 RSASSA-PKCS1-v1_5 /
//! §21.4.1/.2 RSA-PSS) — the `sign` / `verify` op-set + the EMSA padding-scheme
//! selectors, on the pure-Rust `rsa` crate.
//!
//! Split from the key-management backend ([`super`]) as a cohesive vertical
//! (parallel to the OAEP op-set in [`super::oaep`]): the signing families are
//! the only `rsa`-crate consumers of the `Pkcs1v15Sign` / `Pss` EMSA schemes
//! and the digest OID marker types, so isolating them keeps the parent's key
//! infrastructure (import / export / generate / reconstruct) clear of the
//! per-scheme padding detail.  The key reconstruction + `[[type]]` gates live in
//! [`super`] (the canonical DER stores) and are reused here via `super::`.

use rsa::traits::PublicKeyParts;
use rsa::{Pkcs1v15Sign, PrivateKey, Pss, PublicKey};
use sha1::Sha1;
use sha2::digest::{Digest, FixedOutputReset};
use sha2::{Sha256, Sha384, Sha512};

use crate::algorithm::RsaVariant;
use crate::error::AlgorithmError;
use crate::hash::HashAlgorithm;
use crate::key::CryptoKeyData;
use crate::rng::TryClosureRng;

use super::{operation, reconstruct_private, reconstruct_public, require_public, rsa_error};

/// RSA `sign` (WebCrypto §20.9.1 RSASSA-PKCS1-v1_5 / §21.4.1 RSA-PSS): digest
/// `message` with the key's `hash` (carried on `[[algorithm]]`, §20.7), then
/// apply the family padding — RSASSA-PKCS1-v1_5 (RFC 3447 §8.2) applies the
/// EMSA-PKCS1-v1_5 encoding (§9.2, deterministic); RSA-PSS (§8.1) applies
/// EMSA-PSS + MGF1 over a random `salt_length`-byte salt (§9.1).  The §14.3.3
/// name / `sign`-usage gate ran in
/// [`crate::ops::sign`]; this enforces step 1 (`[[type]]` must be private — via
/// the stored PKCS#8 DER).  `fill_random` is the VM entropy seam — both
/// families consume it through `sign_with_rng`: to **blind** the private-key
/// exponentiation (base and exponent blinding — important since WebCrypto
/// exposes signing to untrusted script; the RSASSA-PKCS1-v1_5 output stays
/// deterministic), and for RSA-PSS also the salt.  The adapter is fallible, so
/// a seam failure stops the operation where the draw fails: no private-key
/// exponentiation runs without fresh blinding, and the seam's own error is
/// returned (Sign step 3's OperationError).
pub(crate) fn sign<F>(
    variant: RsaVariant,
    hash: HashAlgorithm,
    key: &CryptoKeyData,
    message: &[u8],
    salt_length: Option<u32>,
    mut fill_random: F,
) -> Result<Vec<u8>, AlgorithmError>
where
    F: FnMut(&mut [u8]) -> Result<(), AlgorithmError>,
{
    // §20.9.1 / §21.4.1 step 1: the key must be private (reconstruct from the
    // stored PKCS#8 DER, InvalidAccessError if public).
    let privkey = reconstruct_private(key)?;
    let digest = hash.digest(message);
    let mut rng = TryClosureRng::new(&mut fill_random);
    match variant {
        RsaVariant::RsassaPkcs1V15 => {
            // `sign_with_rng`, never the rng-less `sign`: without the crate's
            // `getrandom` feature (disabled — the VM owns entropy) `sign` does
            // not blind.  The EMSA-PKCS1-v1_5 signature output is still
            // deterministic; only the exponentiation is masked.
            privkey
                .sign_with_rng(&mut rng, pkcs1v15_scheme(hash), &digest)
                .map_err(|err| rsa_error(&err, &mut rng, "RSASSA-PKCS1-v1_5 signing failed"))
        }
        RsaVariant::RsaPss => {
            let salt_len = pss_salt_len(salt_length)?;
            // DoS ceiling (a cheap over-approximation, NOT the exact §9.1.1
            // validity bound): the rsa crate allocates + random-fills a
            // `vec![0; saltLength]` and only *then* checks the EMSA-PSS encoding
            // bound, so an attacker-supplied `saltLength = 2^32 − 1` would OOM the
            // thread first.  RFC 3447 §9.1.1 requires emLen ≥ hLen + saltLength +
            // 2, so any saltLength past the modulus byte size is certainly invalid
            // — reject those up front here; the rsa crate still rejects the narrow,
            // alloc-bounded window just below the ceiling as an OperationError.
            let modulus_bytes = privkey.n().bit_width_vartime().div_ceil(8) as usize;
            if salt_len > modulus_bytes {
                return Err(operation("RSA-PSS saltLength exceeds the modulus size"));
            }
            let signed = match hash {
                HashAlgorithm::Sha1 => sign_pss::<Sha1>(&privkey, &mut rng, salt_len, &digest),
                HashAlgorithm::Sha256 => sign_pss::<Sha256>(&privkey, &mut rng, salt_len, &digest),
                HashAlgorithm::Sha384 => sign_pss::<Sha384>(&privkey, &mut rng, salt_len, &digest),
                HashAlgorithm::Sha512 => sign_pss::<Sha512>(&privkey, &mut rng, salt_len, &digest),
            };
            signed.map_err(|err| rsa_error(&err, &mut rng, "RSA-PSS signing failed"))
        }
        // RSA-OAEP (WebCrypto §22) is an encrypt-only family: it never reaches
        // `sign`.  The registry resolves (Sign, "RSA-OAEP") to NotSupported, and
        // `ops::sign`'s name-match (RSASSA / RSA-PSS ≠ RSA-OAEP) rejects an OAEP
        // key before this dispatch.  Guard with an error rather than
        // `unreachable!` so a contract violation surfaces gracefully, not as a
        // panic (the OAEP encrypt / decrypt op-set lives off the signing path).
        RsaVariant::RsaOaep => Err(operation("RSA-OAEP keys do not support 'sign'")),
    }
}

/// RSA `verify` (WebCrypto §20.9.2 RSASSA-PKCS1-v1_5 / §21.4.2 RSA-PSS): digest
/// `message`, then verify `signature` against the public key.  The §14.3.4 name
/// / `verify`-usage gate ran in [`crate::ops::verify`]; this enforces step 1
/// (`[[type]]` must be public) and returns **false** (not an error) on an invalid
/// signature.  For RSA-PSS the `salt_length` is enforced (RFC 3447 §9.1.2 — a
/// signature whose recovered salt length differs is invalid → false).
pub(crate) fn verify(
    variant: RsaVariant,
    hash: HashAlgorithm,
    key: &CryptoKeyData,
    signature: &[u8],
    message: &[u8],
    salt_length: Option<u32>,
) -> Result<bool, AlgorithmError> {
    // §20.9.2 / §21.4.2 step 1: the key must be public.
    require_public(key)?;
    let pubkey = reconstruct_public(key)?;
    let digest = hash.digest(message);
    let ok = match variant {
        RsaVariant::RsassaPkcs1V15 => pubkey
            .verify(pkcs1v15_scheme(hash), &digest, signature)
            .is_ok(),
        RsaVariant::RsaPss => {
            let salt_len = pss_salt_len(salt_length)?;
            match hash {
                HashAlgorithm::Sha1 => verify_pss::<Sha1>(&pubkey, salt_len, &digest, signature),
                HashAlgorithm::Sha256 => {
                    verify_pss::<Sha256>(&pubkey, salt_len, &digest, signature)
                }
                HashAlgorithm::Sha384 => {
                    verify_pss::<Sha384>(&pubkey, salt_len, &digest, signature)
                }
                HashAlgorithm::Sha512 => {
                    verify_pss::<Sha512>(&pubkey, salt_len, &digest, signature)
                }
            }
        }
        // RSA-OAEP (§22) is encrypt-only; it never reaches `verify` (guarded as
        // in `sign`).  Return an error rather than `unreachable!`.
        RsaVariant::RsaOaep => return Err(operation("RSA-OAEP keys do not support 'verify'")),
    };
    Ok(ok)
}

/// The `Pkcs1v15Sign` scheme for `hash` — `Pkcs1v15Sign::new::<D>()` derives
/// the RFC 3447 §9.2 DigestInfo prefix from the digest's OID (the sha1 / sha2
/// 0.11 `oid` feature, the same crates hash.rs digests with), while the digest
/// itself is the prehashed bytes from hash.rs.
fn pkcs1v15_scheme(hash: HashAlgorithm) -> Pkcs1v15Sign {
    match hash {
        HashAlgorithm::Sha1 => Pkcs1v15Sign::new::<Sha1>(),
        HashAlgorithm::Sha256 => Pkcs1v15Sign::new::<Sha256>(),
        HashAlgorithm::Sha384 => Pkcs1v15Sign::new::<Sha384>(),
        HashAlgorithm::Sha512 => Pkcs1v15Sign::new::<Sha512>(),
    }
}

/// RSA-PSS sign with the digest `D` as both the EMSA-PSS hash and the MGF1
/// hash and `salt_len` enforced (RFC 3447 §9.1).  `Pss::<D>::new_with_salt`
/// sets the scheme's `blinded` flag (rsa 0.10), so the private-key
/// exponentiation is base-blinded with the seam's randomness — load-bearing:
/// without it the RSA-PSS exponentiation would be timing-observable to the
/// script that calls `sign()` (pinned by
/// `tests::rsa::sign_verify::rsapss_sign_blinds_the_private_key_exponentiation`).
fn sign_pss<D>(
    privkey: &PrivateKey,
    rng: &mut TryClosureRng<'_>,
    salt_len: usize,
    digest: &[u8],
) -> rsa::Result<Vec<u8>>
where
    D: 'static + Digest + FixedOutputReset,
{
    privkey.sign_with_rng(rng, Pss::<D>::new_with_salt(salt_len), digest)
}

/// RSA-PSS verify with the digest `D` (as [`sign_pss`]); an invalid signature
/// is `false`.  The `blinded` flag is inert here (a public-key operation has no
/// private exponent).
fn verify_pss<D>(pubkey: &PublicKey, salt_len: usize, digest: &[u8], signature: &[u8]) -> bool
where
    D: 'static + Digest + FixedOutputReset,
{
    pubkey
        .verify(Pss::<D>::new_with_salt(salt_len), digest, signature)
        .is_ok()
}

/// The RSA-PSS `saltLength` as a `usize` — required (the registry guarantees
/// `RsaPssParams.saltLength` is present for a PSS sign / verify, §21.3), so its
/// absence is a defensive OperationError.
fn pss_salt_len(salt_length: Option<u32>) -> Result<usize, AlgorithmError> {
    Ok(salt_length.ok_or_else(|| operation("RSA-PSS requires a saltLength"))? as usize)
}
