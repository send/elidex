//! RSA key components: the DER / JWK decode and encode seams and the typed-key
//! construction, shared by import, export, generate and the op-time
//! reconstruction in [`super`].
//!
//! **Precision normalization.**  crypto-bigint's `BoxedUint` carries a
//! precision (a limb count), and several of its operations `assert` that two
//! operands have the same one (e.g. `ct_select` / `ct_swap`, `ct.rs`).  A page
//! chooses the encoded length of every component, so each component is decoded
//! by [`decode_uint`] at **one** precision — the modulus precision, the bit
//! length of `n` rounded up to whole limbs ([`modulus_precision`]) — before it
//! reaches the rsa crate or [`super::recover`].  The width depends only on the
//! public modulus length.  A component whose value does not fit that precision
//! is malformed (DataError) and never reaches the crate.
//!
//! **Construction.**  Every private key is built by [`private_key_from_parts`]
//! (`PrivateKey::from_components_with_wide_primes`): two-prime keys with
//! unbalanced primes are valid RFC 3447 keys, so the width policy is the wide
//! one as fixed public configuration (never chosen by inspecting the secret
//! primes, never retried after a half-width failure).  Keys with more than two
//! primes are always modulus-width in the crate and sign on its non-CRT,
//! blinded path.  Every public key is built by [`public_key_from_parts`] with
//! the elidex import range (no lower bound, [`super::MAX_RSA_IMPORT_MODULUS_BITS`]
//! upper bound) instead of the crate's default `1024..=8192`.
//!
//! **Multi-prime DER.**  The crate's `TryFrom<pkcs1::RsaPrivateKey>` rejects a
//! multi-prime RSAPrivateKey and its `to_pkcs1_der` refuses more than two
//! primes, so [`decode_rsa_pkcs8`] / [`encode_rsa_pkcs8`] read and write the
//! pkcs1 0.8 `RsaPrivateKey` (with its `other_prime_infos`) directly.

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine as _;
use rsa::pkcs1::{self, OtherPrimeInfo, UintRef};
use rsa::pkcs8::der::asn1::{Null, OctetStringRef};
use rsa::pkcs8::der::{Decode, Encode};
use rsa::pkcs8::{PrivateKeyInfoRef, SubjectPublicKeyInfoRef};
use rsa::traits::{PrivateKeyParts, PublicKeyParts};
use rsa::{BoxedUint, PrivateKey, PublicKey};

// crypto-bigint 0.7 through the elliptic-curve re-export (the same crate and
// version the rsa crate uses; the lock holds one 0.7 line).
use elliptic_curve::bigint::{Limb, NonZero, Odd, Resize};

use super::MAX_RSA_IMPORT_MODULUS_BITS;

/// Bits per crypto-bigint limb on this target.
const LIMB_BITS: u32 = Limb::BITS;

/// The decoded components of an RSA private key, every one at the modulus
/// precision ([`modulus_precision`]).  `primes` is `[p, q, r_3, …, r_u]` in
/// the encoded order.
pub(super) struct PrivateParts {
    pub(super) n: BoxedUint,
    pub(super) e: BoxedUint,
    pub(super) d: BoxedUint,
    pub(super) primes: Vec<BoxedUint>,
}

/// The CRT values of a private key (RFC 3447 §3.2): `dp` / `dq` / `qi` for
/// the first two primes, and `(r_i, d_i, t_i)` for each additional prime
/// (`d_i = d mod (r_i − 1)`, `t_i = (r_1 ⋯ r_{i−1})^−1 mod r_i`).
pub(super) struct CrtValues {
    pub(super) dp: BoxedUint,
    pub(super) dq: BoxedUint,
    pub(super) qi: BoxedUint,
    pub(super) others: Vec<OtherPrime>,
}

/// One additional prime of a multi-prime key with its CRT values.
pub(super) struct OtherPrime {
    pub(super) r: BoxedUint,
    pub(super) d: BoxedUint,
    pub(super) t: BoxedUint,
}

/// The modulus precision: the bit length of `n` rounded up to whole limbs
/// (at least one limb, so `n = 0` still has a precision).  Every component of
/// a key is decoded at this one precision.
pub(super) fn modulus_precision(n_bits: u32) -> u32 {
    n_bits.max(1).div_ceil(LIMB_BITS) * LIMB_BITS
}

/// Decode big-endian `bytes` at `precision` (limb-aligned, see
/// [`modulus_precision`]).  `Err(())` if the value does not fit: with a
/// limb-aligned precision crypto-bigint's `from_be_slice` rejects exactly the
/// inputs longer than the precision (it would silently mask the high bits of a
/// non-aligned one, so only aligned precisions are passed).
pub(super) fn decode_uint(bytes: &[u8], precision: u32) -> Result<BoxedUint, ()> {
    debug_assert_eq!(precision % LIMB_BITS, 0);
    BoxedUint::from_be_slice(bytes, precision).map_err(|_| ())
}

/// Decode a **public** big-endian integer (`n`, `e`) at the precision its own
/// length implies — the value is public, so the length-dependent precision
/// leaks nothing.  Callers re-decode it at the modulus precision.
pub(super) fn decode_public_uint(bytes: &[u8]) -> BoxedUint {
    BoxedUint::from_be_slice_vartime(bytes)
}

/// Decode an RSA SubjectPublicKeyInfo DER into its `(n, e)` components without
/// the rsa crate's size limits (`from_public_key_der` applies the crate's
/// default `1024..=8192`).  WebCrypto §20.9.4 spki **steps 2–3** (parse the
/// SubjectPublicKeyInfo; its rsaEncryption AlgorithmIdentifier's parameters
/// are NULL per RFC 3447 Appendix A.1, so any other value is a parse error)
/// and **step 4** (the rsaEncryption OID), then **steps 5–6** (the RFC 3447
/// §A.1.1 `RSAPublicKey`).  `n` is returned at the modulus precision, `e` at
/// the same precision when it fits (an `e` longer than `n` is rejected later
/// by the exponent cap or the `e < n` check, so it keeps its own precision
/// here).  `Err(())` for any parse / OID / structure failure; the caller maps
/// it to a DataError on import or an OperationError on reconstruction.
pub(super) fn decode_rsa_spki(der: &[u8]) -> Result<(BoxedUint, BoxedUint), ()> {
    let spki = SubjectPublicKeyInfoRef::from_der(der).map_err(|_| ())?;
    // §20.9.4 spki step 4: the algorithm must be rsaEncryption; steps 2–3: its
    // parameters are NULL (mirrors the rsa crate's `verify_algorithm_id`).
    spki.algorithm
        .assert_algorithm_oid(pkcs1::ALGORITHM_OID)
        .map_err(|_| ())?;
    if spki.algorithm.parameters_any().map_err(|_| ())? != Null.into() {
        return Err(());
    }
    // §20.9.4 spki steps 5–6: parse the RFC 3447 §A.1.1 RSAPublicKey.
    let pk_bytes = spki.subject_public_key.as_bytes().ok_or(())?;
    let pkcs1_key = pkcs1::RsaPublicKeyRef::try_from(pk_bytes).map_err(|_| ())?;
    Ok(public_pair(
        pkcs1_key.modulus.as_bytes(),
        pkcs1_key.public_exponent.as_bytes(),
    ))
}

/// `(n, e)` from their big-endian bytes, `n` at the modulus precision and `e`
/// at that precision when it fits.
pub(super) fn public_pair(n_bytes: &[u8], e_bytes: &[u8]) -> (BoxedUint, BoxedUint) {
    let n = decode_public_uint(n_bytes);
    let precision = modulus_precision(n.bit_width_vartime());
    let n = n.resize(precision);
    let e = decode_public_uint(e_bytes);
    let e = if e.bit_width_vartime() <= precision {
        e.resize(precision)
    } else {
        e
    };
    (n, e)
}

/// Why [`decode_rsa_pkcs8`] rejected its input.
pub(super) enum Pkcs8Error {
    /// Malformed DER, wrong OID / parameters, or a component that does not fit
    /// the modulus precision → DataError on import.
    Malformed,
    /// The modulus exceeds [`MAX_RSA_IMPORT_MODULUS_BITS`] → NotSupported
    /// (checked before any other component is decoded).
    ModulusTooLarge,
}

/// Decode a PKCS#8 PrivateKeyInfo holding an RSA private key (two-prime or
/// multi-prime) into its components.  WebCrypto §20.9.4 pkcs8 **steps 2–3**
/// (parse the PrivateKeyInfo; the rsaEncryption parameters are NULL per
/// RFC 3447 Appendix A.1, so another value is a parse error), **step 4** (the
/// OID must be rsaEncryption — rsa 0.10's own decode also admits
/// `id-RSASSA-PSS`, so this seam checks it explicitly) and **step 5–6**'s
/// RSAPrivateKey parse (pkcs1 rejects a version that disagrees with the
/// presence of otherPrimeInfos).  The modulus cap is checked before the other
/// components are decoded.  The CRT fields of the DER (exponent1/2,
/// coefficient, the other primes' exponent / coefficient) are not read: the
/// key is rebuilt from n / e / d / primes and its CRT values recomputed.
pub(super) fn decode_rsa_pkcs8(der: &[u8]) -> Result<PrivateParts, Pkcs8Error> {
    let info = PrivateKeyInfoRef::from_der(der).map_err(|_| Pkcs8Error::Malformed)?;
    if info.algorithm.oid != pkcs1::ALGORITHM_OID {
        return Err(Pkcs8Error::Malformed);
    }
    if info
        .algorithm
        .parameters_any()
        .map_err(|_| Pkcs8Error::Malformed)?
        != Null.into()
    {
        return Err(Pkcs8Error::Malformed);
    }
    let key =
        pkcs1::RsaPrivateKeyRef::try_from(info.private_key).map_err(|_| Pkcs8Error::Malformed)?;
    let n_bits = decode_public_uint(key.modulus.as_bytes()).bit_width_vartime();
    if n_bits > MAX_RSA_IMPORT_MODULUS_BITS {
        return Err(Pkcs8Error::ModulusTooLarge);
    }
    let precision = modulus_precision(n_bits);
    let uint = |u: &UintRef<'_>| decode_uint(u.as_bytes(), precision);
    let mut primes = vec![uint(&key.prime1), uint(&key.prime2)];
    if let Some(others) = &key.other_prime_infos {
        primes.extend(others.iter().map(|info| uint(&info.prime)));
    }
    Ok(PrivateParts {
        n: uint(&key.modulus).map_err(|()| Pkcs8Error::Malformed)?,
        e: uint(&key.public_exponent).map_err(|()| Pkcs8Error::Malformed)?,
        d: uint(&key.private_exponent).map_err(|()| Pkcs8Error::Malformed)?,
        primes: primes
            .into_iter()
            .collect::<Result<_, ()>>()
            .map_err(|()| Pkcs8Error::Malformed)?,
    })
}

/// The public key `(n, e)` at the elidex import range:
/// `PublicKey::new_with_size_limits(n, e, 1..=MAX_RSA_IMPORT_MODULUS_BITS)`
/// (rsa 0.10 surface).  WebCrypto sets no import minimum, so the crate's
/// default 1024-bit floor is lifted; the remaining crate checks (n odd and
/// non-zero, e odd, `2 ≤ e ≤ 2^33 − 1`, `e < n`) still apply.  The single
/// home of the range for the spki / jwk import paths and
/// [`super::reconstruct_public`]; the caller maps the bare error to its own
/// variant (import → DataError, reconstruct → OperationError).
pub(super) fn public_key_from_parts(n: BoxedUint, e: BoxedUint) -> Result<PublicKey, ()> {
    PublicKey::new_with_size_limits(n, e, 1..=MAX_RSA_IMPORT_MODULUS_BITS as usize).map_err(|_| ())
}

/// The private key from its components: `PrivateKey::from_components_with_wide_primes`
/// (the wide policy, see the module docs), which validates the key (product of
/// the primes = n, distinct primes, `de ≡ 1 (mod p_i − 1)` for each prime,
/// `d < n`) and precomputes the CRT values of the first two primes.  pkcs8
/// import, jwk import and [`super::reconstruct_private`] all build through
/// here.  At least two primes are required (the CRT-less JWK recovers them
/// first, [`super::recover`]).
pub(super) fn private_key_from_parts(parts: PrivateParts) -> Result<PrivateKey, rsa::Error> {
    PrivateKey::from_components_with_wide_primes(parts.n, parts.e, parts.d, parts.primes)
}

/// The CRT values of `key` (RFC 3447 §3.2), computed with crypto-bigint's
/// constant-time operations at the key's prime precision.  `None` only if a
/// prime is not invertible modulo another (impossible for a validated key).
pub(super) fn crt_values(key: &PrivateKey) -> Option<CrtValues> {
    let d = key.d();
    let primes = key.primes();
    let (p, q) = (primes.first()?, primes.get(1)?);
    let rem_minus_one = |r: &Odd<BoxedUint>| -> Option<BoxedUint> {
        let r_minus_one = NonZero::new(r.as_ref().wrapping_sub(BoxedUint::one())).into_option()?;
        Some(d.rem(&r_minus_one))
    };
    let dp = rem_minus_one(p)?;
    let dq = rem_minus_one(q)?;
    let qi = key.crt_coefficient()?;
    let mut others = Vec::with_capacity(primes.len().saturating_sub(2));
    for (i, r) in primes.iter().enumerate().skip(2) {
        let r_nz = r.as_nz_ref();
        // t_i = (r_1 ⋯ r_{i−1})^−1 mod r_i.
        let product = primes[..i].iter().fold(
            BoxedUint::one_with_precision(r.bits_precision()),
            |acc, r_j| acc.mul_mod(&r_j.as_ref().rem(r_nz), r_nz),
        );
        let t = product.invert_odd_mod(r).into_option()?;
        others.push(OtherPrime {
            r: r.as_ref().clone(),
            d: rem_minus_one(r)?,
            t,
        });
    }
    Some(CrtValues { dp, dq, qi, others })
}

/// Encode `key` as a canonical PKCS#8 PrivateKeyInfo (rsaEncryption, NULL
/// parameters) around an RFC 3447 §A.1.2 RSAPrivateKey: version two-prime with
/// no otherPrimeInfos for a two-prime key, version multi with one
/// OtherPrimeInfo per additional prime otherwise.  Every INTEGER is the
/// minimal encoding (`UintRef::new` strips leading zeros).  Import, generate
/// and export all produce the stored DER through here.
pub(super) fn encode_rsa_pkcs8(key: &PrivateKey) -> Result<Vec<u8>, ()> {
    let crt = crt_values(key).ok_or(())?;
    let primes = key.primes();
    let bytes = |v: &BoxedUint| v.to_be_bytes();
    let (n, e, d) = (bytes(key.n().as_ref()), bytes(key.e()), bytes(key.d()));
    let (p, q) = (bytes(primes[0].as_ref()), bytes(primes[1].as_ref()));
    let (dp, dq, qi) = (bytes(&crt.dp), bytes(&crt.dq), bytes(&crt.qi));
    let others: Vec<[Box<[u8]>; 3]> = crt
        .others
        .iter()
        .map(|o| [bytes(&o.r), bytes(&o.d), bytes(&o.t)])
        .collect();
    fn uint(b: &[u8]) -> Result<UintRef<'_>, ()> {
        UintRef::new(b).map_err(|_| ())
    }
    let other_prime_infos = if others.is_empty() {
        None
    } else {
        Some(
            others
                .iter()
                .map(|[r, d, t]| {
                    Ok(OtherPrimeInfo {
                        prime: uint(r)?,
                        exponent: uint(d)?,
                        coefficient: uint(t)?,
                    })
                })
                .collect::<Result<Vec<_>, ()>>()?,
        )
    };
    let rsa_private_key = pkcs1::RsaPrivateKey {
        modulus: uint(&n)?,
        public_exponent: uint(&e)?,
        private_exponent: uint(&d)?,
        prime1: uint(&p)?,
        prime2: uint(&q)?,
        exponent1: uint(&dp)?,
        exponent2: uint(&dq)?,
        coefficient: uint(&qi)?,
        other_prime_infos,
    };
    let inner = rsa_private_key.to_der().map_err(|_| ())?;
    let info = PrivateKeyInfoRef::new(
        pkcs1::ALGORITHM_ID,
        OctetStringRef::new(&inner).map_err(|_| ())?,
    );
    info.to_der().map_err(|_| ())
}

/// base64url (no padding) of a value's minimal big-endian octets (the
/// RFC 7518 §2 `Base64urlUInt` encoding; zero is the single octet `0x00`).
pub(super) fn b64(value: &BoxedUint) -> String {
    let trimmed = value.to_be_bytes_trimmed_vartime();
    if trimmed.is_empty() {
        URL_SAFE_NO_PAD.encode([0u8])
    } else {
        URL_SAFE_NO_PAD.encode(trimmed)
    }
}
