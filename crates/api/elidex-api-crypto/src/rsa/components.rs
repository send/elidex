//! RSA key components: the DER / JWK decode and encode seams and the typed-key
//! construction, shared by import, export, generate and the op-time
//! reconstruction in [`super`].
//!
//! **Decode.**  crypto-bigint's `BoxedUint` carries a precision (a limb
//! count), and a page chooses the encoded length of every component.  Every
//! component is read by [`decode_uint`] (the one `BoxedUint` big-endian
//! constructor on the decode path): it strips the leading zero octets, bounds
//! the length of the **stripped** slice (so a value padded with zeros cannot
//! reach the constructor's `len * 8` precision computation, which overflows
//! for a huge slice), and reads that same slice at its own octet width.  The
//! bounds are: `n` at [`MAX_RSA_IMPORT_MODULUS_BITS`] (NotSupported, decided
//! on the octets before any `BoxedUint` exists), `e` at the exponent cap
//! ([`exceeds_max_pub_exponent`], NotSupported), every other component at the
//! octet length of `n` (a longer value cannot be a component of a valid key,
//! RFC 3447 §3.2: DataError).  A value inside the bound keeps its own width:
//! the rsa crate aligns `d` and the primes, and the CRT-less recovery
//! ([`super::recover`]) and the numeric comparisons are precision-independent.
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

// crypto-bigint 0.7: a direct dependency (the same crate and version the rsa
// crate uses; the lock holds one 0.7 line).
use crypto_bigint::{ConcatenatingMul, NonZero, Odd};

use super::keygen_params::minimal_be;
use super::MAX_RSA_IMPORT_MODULUS_BITS;

/// The decoded components of an RSA private key, each at its own octet width
/// ([`decode_uint`]).  `primes` is `[p, q, r_3, …, r_u]` in the encoded order.
pub(super) struct PrivateParts {
    pub(super) n: BoxedUint,
    pub(super) e: BoxedUint,
    pub(super) d: BoxedUint,
    pub(super) primes: Vec<BoxedUint>,
}

/// The CRT values of a private key: `dp` / `dq` / `qi` for the first two
/// primes, and `(r_i, d_i, t_i)` for each additional prime.  The closed forms
/// `d_i = d mod (r_i − 1)` and `t_i = (r_1 ⋯ r_{i−1})^−1 mod r_i` are the
/// field definitions of RFC 3447 §A.1.2 (`exponent` and `coefficient` of an
/// OtherPrimeInfo; §3.2 gives only the congruences and no bound on `d_i`);
/// the values are valid (§3.2) when they satisfy those congruences.  The same
/// shape holds the values a pkcs8 / JWK supplies and the values computed from
/// the key ([`crt_mismatch`] compares the two).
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

/// The one predicate for the CRT values a key's encoding supplies (a pkcs8
/// RSAPrivateKey's exponent1 / exponent2 / coefficient and OtherPrimeInfos, a
/// JWK's `dp` / `dq` / `qi` / `oth`) against the values computed from the key
/// ([`crt_values`]): the first field that differs ([`CrtField`]), `None` when
/// they all agree.  Numeric comparison, independent of precision; the order is
/// `dp`, `dq`, `qi`, then each additional prime's `d_i` and `t_i`.  `r_i` is
/// not compared (it is the prime the key was built from).
///
/// Spec: webcrypto-2 import-key pkcs8 step 6 throws a DataError when the
/// RSAPrivateKey "is not a valid RSA private key according to \[RFC3447\]".
/// RFC 3447 §3.2 gives `dP`, `dQ`, `qInv` and `t_i` by congruences that fix
/// each one uniquely below its modulus, and §A.1.2 defines the fields as
/// `d mod (p − 1)`, `d mod (q − 1)`, `q^−1 mod p`, `d_i = d mod (r_i − 1)` and
/// `t_i = (r_1 ⋯ r_{i−1})^−1 mod r_i`.  Whether a key whose `(n, d)` is valid
/// but whose second-representation fields disagree is "not valid" is not
/// decided by the text; that such a key is a DataError (and `d_i` is compared
/// against the §A.1.2 value although §3.2 does not bound it) is VM-defined,
/// shared by pkcs8 and JWK (one issue, one way).  The names each format gives
/// the field are VM-defined message text.
pub(super) fn crt_mismatch(supplied: &CrtValues, computed: &CrtValues) -> Option<CrtField> {
    if supplied.dp != computed.dp {
        return Some(CrtField::Dp);
    }
    if supplied.dq != computed.dq {
        return Some(CrtField::Dq);
    }
    if supplied.qi != computed.qi {
        return Some(CrtField::Qi);
    }
    for (i, (s, c)) in supplied.others.iter().zip(&computed.others).enumerate() {
        if s.d != c.d {
            return Some(CrtField::OthD(i));
        }
        if s.t != c.t {
            return Some(CrtField::OthT(i));
        }
    }
    // A supplied list of a different length cannot occur (both are built from
    // the same primes), but is a mismatch if it ever does.
    (supplied.others.len() != computed.others.len()).then_some(CrtField::OthCount)
}

/// The CRT field [`crt_mismatch`] found different, independent of the encoding
/// that supplied it; each format names it in its own vocabulary.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum CrtField {
    Dp,
    Dq,
    Qi,
    /// The `d_i` of additional prime `i` (0-based).
    OthD(usize),
    /// The `t_i` of additional prime `i` (0-based).
    OthT(usize),
    /// The additional-prime lists differ in length.
    OthCount,
}

impl CrtField {
    /// The JWK member name (RFC 7518 §6.3.2.4-.7).
    pub(super) fn jwk_name(self) -> String {
        match self {
            Self::Dp => "dp".to_owned(),
            Self::Dq => "dq".to_owned(),
            Self::Qi => "qi".to_owned(),
            Self::OthD(i) => format!("oth[{i}].d"),
            Self::OthT(i) => format!("oth[{i}].t"),
            Self::OthCount => "oth".to_owned(),
        }
    }

    /// The RFC 3447 §A.1.2 field name (RSAPrivateKey / OtherPrimeInfo).
    pub(super) fn pkcs8_name(self) -> String {
        match self {
            Self::Dp => "exponent1".to_owned(),
            Self::Dq => "exponent2".to_owned(),
            Self::Qi => "coefficient".to_owned(),
            Self::OthD(i) => format!("otherPrimeInfos[{i}].exponent"),
            Self::OthT(i) => format!("otherPrimeInfos[{i}].coefficient"),
            Self::OthCount => "otherPrimeInfos".to_owned(),
        }
    }
}

/// Why a component decode rejected its input.
#[derive(Clone, Copy)]
pub(super) enum DecodeError {
    /// Malformed DER, wrong OID / parameters, or a component longer than the
    /// bound of its place → DataError on import, OperationError when the
    /// stored form is rebuilt.
    Malformed,
    /// The modulus exceeds [`MAX_RSA_IMPORT_MODULUS_BITS`] → NotSupported
    /// (checked on the octets before any other component is decoded).
    ModulusTooLarge,
    /// The public exponent exceeds the exponent cap
    /// ([`exceeds_max_pub_exponent`]) → NotSupported.
    ExponentTooLarge,
    /// The key has more than [`MAX_RSA_PRIME_COUNT`] primes
    /// ([`exceeds_max_prime_count`]) → NotSupported.  A separate variant
    /// because `Malformed` maps to the same message as a crate failure.
    TooManyPrimes,
    /// The primes cannot multiply to `n` ([`check_prime_bit_lengths`]) →
    /// DataError (RFC 3447 §3.2), with its own message.
    PrimesTooLong,
}

/// The most primes `u` an RSA private key may have on import (pkcs8
/// otherPrimeInfos, JWK `oth`) and that the CRT-less recovery may split `n`
/// into.  VM-defined: WebCrypto §6.1 (webcrypto-2 `security-implementers`)
/// lets an implementation limit what a page can make it compute, but the
/// value and the NotSupported class are this engine's.  The recovery's work
/// is structurally bounded by `T·(2·MAX_RSA_PRIME_COUNT − 1)` draws.
pub(super) const MAX_RSA_PRIME_COUNT: usize = 8;

/// Whether a key with `count` primes exceeds [`MAX_RSA_PRIME_COUNT`].  The one
/// home of the cap, called by the pkcs8 decode, the JWK primes and the
/// recovery; each maps the result to NotSupported.
pub(super) fn exceeds_max_prime_count(count: usize) -> bool {
    count > MAX_RSA_PRIME_COUNT
}

/// The O(input) necessary condition of RFC 3447 §3.2 ("the RSA modulus n is
/// ... the product of u distinct odd primes r_i"): `r_i ≥ 2^(bitlen(r_i) − 1)`,
/// so the product is at least `2^Σ(bitlen(r_i) − 1)`, which exceeds `n` once
/// that sum reaches `bits(n)`.  `false` for such a set, before any product is
/// formed (a valid key always passes).  A zero prime counts as 0 bits (the
/// crate rejects it).  The components are already bounded by the octet length
/// of `n`, so the sum cannot overflow.
pub(super) fn check_prime_bit_lengths(n: &BoxedUint, primes: &[BoxedUint]) -> bool {
    let sum: u64 = primes
        .iter()
        .map(|r| u64::from(r.bit_width_vartime().saturating_sub(1)))
        .fold(0u64, u64::saturating_add);
    sum < u64::from(n.bit_width_vartime())
}

/// Whether the big-endian public exponent `e` exceeds the rsa crate's
/// `PublicKey::MAX_PUB_EXPONENT` (2^33 − 1).  The one home of the cap: import
/// ([`check_public_exponent`], NotSupported) and Generate Key step 4
/// (`validate_rsa_generate_capability`, OperationError) both call it and map
/// the result to their own error.  Decided on the octets: leading zeros are
/// stripped, a value with more octets than the cap needs is above it without
/// being read, and the rest is folded into a `u64` (no `BoxedUint`).
pub(super) fn exceeds_max_pub_exponent(e: &[u8]) -> bool {
    let e = minimal_be(e);
    let max_octets = PublicKey::MAX_PUB_EXPONENT.bit_width().div_ceil(8) as usize;
    e.len() > max_octets
        || e.iter().fold(0u64, |acc, &b| (acc << 8) | u64::from(b)) > PublicKey::MAX_PUB_EXPONENT
}

/// Reject a public exponent above the rsa crate's cap ([`exceeds_max_pub_exponent`])
/// as a NotSupported capability boundary, rather than letting
/// `PublicKey::new_with_size_limits` surface it as a generic DataError.  The
/// cap (2^33 − 1, the crate's `MAX_PUB_EXPONENT`) and the NotSupported class
/// are VM-defined: WebCrypto / JWA accept any valid `Base64urlUInt` `e`, but
/// the rsa crate caps it (every real key uses e=65537 ≪ 2^33), so this engine
/// treats an over-cap `e` as an unsupported capability, not malformed material.  All three import
/// formats (spki, pkcs8, jwk) run it on the exponent octets before the value is
/// read, so they agree: an over-cap exponent is NotSupported in each (the
/// pkcs8 path used to leave it to the crate's DataError).
pub(super) fn check_public_exponent(e: &[u8]) -> Result<(), DecodeError> {
    if exceeds_max_pub_exponent(e) {
        return Err(DecodeError::ExponentTooLarge);
    }
    Ok(())
}

/// Decode big-endian `bytes` into a `BoxedUint` of at most `max_octets`
/// effective octets.  The leading zeros are stripped first and the length is
/// measured on — and the constructor reads — that same stripped slice
/// (`from_be_slice_vartime` derives its precision from the slice length, with
/// an unchecked `len * 8` in release builds, so the bound must hold on the
/// slice it reads).  The result has the width of its octets; no precision is
/// imposed.  `Err(())` if the value is longer than `max_octets`.
pub(super) fn decode_uint(bytes: &[u8], max_octets: usize) -> Result<BoxedUint, ()> {
    let minimal = minimal_be(bytes);
    if minimal.len() > max_octets {
        return Err(());
    }
    Ok(BoxedUint::from_be_slice_vartime(minimal))
}

/// The bit length of a minimal (no leading zero) big-endian integer.
fn minimal_bit_len(minimal: &[u8]) -> u64 {
    match minimal.first() {
        None => 0,
        Some(&top) => 8 * (minimal.len() as u64 - 1) + u64::from(top.bit_width()),
    }
}

/// Decode the modulus `n`: over [`MAX_RSA_IMPORT_MODULUS_BITS`] bits on its
/// octets → [`DecodeError::ModulusTooLarge`], before any `BoxedUint` exists.
pub(super) fn decode_modulus(bytes: &[u8]) -> Result<BoxedUint, DecodeError> {
    if minimal_bit_len(minimal_be(bytes)) > u64::from(MAX_RSA_IMPORT_MODULUS_BITS) {
        return Err(DecodeError::ModulusTooLarge);
    }
    decode_uint(bytes, MAX_RSA_IMPORT_MODULUS_BITS.div_ceil(8) as usize)
        .map_err(|()| DecodeError::Malformed)
}

/// The octet bound of every component other than `n` and `e`: the effective
/// octet length of `n` (a longer value is not a component of a valid key).
pub(super) fn component_octets(n: &BoxedUint) -> usize {
    n.bit_width_vartime().div_ceil(8) as usize
}

/// `(n, e)` from their big-endian bytes, in the decode order of D7: the modulus
/// bound first, then the exponent cap, then `e` against the octet length of `n`.
pub(super) fn decode_public_pair(
    n_bytes: &[u8],
    e_bytes: &[u8],
) -> Result<(BoxedUint, BoxedUint), DecodeError> {
    let n = decode_modulus(n_bytes)?;
    check_public_exponent(e_bytes)?;
    let e = decode_uint(e_bytes, component_octets(&n)).map_err(|()| DecodeError::Malformed)?;
    Ok((n, e))
}

/// Decode an RSA SubjectPublicKeyInfo DER into its `(n, e)` components without
/// the rsa crate's size limits (`from_public_key_der` applies the crate's
/// default `1024..=8192`).  WebCrypto §20.9.4 spki **steps 2–3** (parse the
/// SubjectPublicKeyInfo; its rsaEncryption AlgorithmIdentifier's parameters
/// are NULL per RFC 3447 Appendix A.1, so any other value is a parse error)
/// and **step 4** (the rsaEncryption OID), then **steps 5–6** (the RFC 3447
/// §A.1.1 `RSAPublicKey`).  `n` and `e` are each returned at the width of
/// their own octets ([`decode_uint`]), so `e` is not widened to the precision
/// of `n`.  Errors are [`DecodeError`]s: an exponent over the cap is
/// `ExponentTooLarge` (decided first), one longer than `n` in octets is
/// `Malformed`, and any parse / OID / structure failure is `Malformed`; the
/// caller maps `Malformed` to a DataError on import or an OperationError on
/// reconstruction, the two size variants to NotSupported.
pub(super) fn decode_rsa_spki(der: &[u8]) -> Result<(BoxedUint, BoxedUint), DecodeError> {
    let spki = SubjectPublicKeyInfoRef::from_der(der).map_err(|_| DecodeError::Malformed)?;
    // §20.9.4 spki step 4: the algorithm must be rsaEncryption; steps 2–3: its
    // parameters are NULL (mirrors the rsa crate's `verify_algorithm_id`).
    spki.algorithm
        .assert_algorithm_oid(pkcs1::ALGORITHM_OID)
        .map_err(|_| DecodeError::Malformed)?;
    if spki
        .algorithm
        .parameters_any()
        .map_err(|_| DecodeError::Malformed)?
        != Null.into()
    {
        return Err(DecodeError::Malformed);
    }
    // §20.9.4 spki steps 5–6: parse the RFC 3447 §A.1.1 RSAPublicKey.
    let pk_bytes = spki
        .subject_public_key
        .as_bytes()
        .ok_or(DecodeError::Malformed)?;
    let pkcs1_key =
        pkcs1::RsaPublicKeyRef::try_from(pk_bytes).map_err(|_| DecodeError::Malformed)?;
    decode_public_pair(
        pkcs1_key.modulus.as_bytes(),
        pkcs1_key.public_exponent.as_bytes(),
    )
}

/// Decode a PKCS#8 PrivateKeyInfo holding an RSA private key (two-prime or
/// multi-prime) into its components and the CRT values the DER supplies.
/// WebCrypto §20.9.4 pkcs8 **steps 2–3**
/// (parse the PrivateKeyInfo; the rsaEncryption parameters are NULL per
/// RFC 3447 Appendix A.1, so another value is a parse error), **step 4** (the
/// OID must be rsaEncryption — rsa 0.10's own decode also admits
/// `id-RSASSA-PSS`, so this seam checks it explicitly) and **step 5–6**'s
/// RSAPrivateKey parse (pkcs1 rejects a version that disagrees with the
/// presence of otherPrimeInfos).  The modulus cap is checked before the other
/// components are decoded.  Then the prime count (2 + otherPrimeInfos) is
/// capped (`TooManyPrimes` → NotSupported) before `d` and the primes are
/// decoded; then the CRT fields (exponent1, exponent2, coefficient and each
/// OtherPrimeInfo's exponent / coefficient, RFC 3447 §A.1.2) are read at the
/// same bound as the other components, the octet length of `n` (not of the
/// field's prime, so the bound depends only on the public `n`); and after
/// decoding the primes' bit lengths are pre-checked against n
/// (`PrimesTooLong` → DataError), in that order.  The fields are only *read*
/// here: [`super::private_key_from_pkcs8`] compares them with the values
/// computed from the built key ([`crt_mismatch`]), the only caller.
pub(super) fn decode_rsa_pkcs8(der: &[u8]) -> Result<(PrivateParts, CrtValues), DecodeError> {
    let info = PrivateKeyInfoRef::from_der(der).map_err(|_| DecodeError::Malformed)?;
    if info.algorithm.oid != pkcs1::ALGORITHM_OID {
        return Err(DecodeError::Malformed);
    }
    if info
        .algorithm
        .parameters_any()
        .map_err(|_| DecodeError::Malformed)?
        != Null.into()
    {
        return Err(DecodeError::Malformed);
    }
    let key =
        pkcs1::RsaPrivateKeyRef::try_from(info.private_key).map_err(|_| DecodeError::Malformed)?;
    // n bound, then the exponent cap, then the other components against the
    // octet length of n (D7's decode order).
    let (n, e) = decode_public_pair(key.modulus.as_bytes(), key.public_exponent.as_bytes())?;
    // The prime count (2 + otherPrimeInfos) is O(1), so it precedes the
    // component lengths and the bit-length pre-check (capability before validity).
    let others = key.other_prime_infos.as_ref().map_or(0, Vec::len);
    if exceeds_max_prime_count(2 + others) {
        return Err(DecodeError::TooManyPrimes);
    }
    let max_octets = component_octets(&n);
    let uint = |u: &UintRef<'_>| decode_uint(u.as_bytes(), max_octets);
    let d = uint(&key.private_exponent).map_err(|()| DecodeError::Malformed)?;
    let mut primes = vec![uint(&key.prime1), uint(&key.prime2)];
    if let Some(others) = &key.other_prime_infos {
        primes.extend(others.iter().map(|info| uint(&info.prime)));
    }
    let primes = primes
        .into_iter()
        .collect::<Result<Vec<_>, ()>>()
        .map_err(|()| DecodeError::Malformed)?;
    // The CRT fields, after the count cap and before the pre-check.
    let field = |u: &UintRef<'_>| uint(u).map_err(|()| DecodeError::Malformed);
    let (dp, dq, qi) = (
        field(&key.exponent1)?,
        field(&key.exponent2)?,
        field(&key.coefficient)?,
    );
    let mut supplied_others = Vec::with_capacity(others);
    if let Some(infos) = &key.other_prime_infos {
        for (info, r) in infos.iter().zip(primes.iter().skip(2)) {
            supplied_others.push(OtherPrime {
                r: r.clone(),
                d: field(&info.exponent)?,
                t: field(&info.coefficient)?,
            });
        }
    }
    if !check_prime_bit_lengths(&n, &primes) {
        return Err(DecodeError::PrimesTooLong);
    }
    let supplied = CrtValues {
        dp,
        dq,
        qi,
        others: supplied_others,
    };
    Ok((PrivateParts { n, e, d, primes }, supplied))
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

/// The CRT values of `key`: the closed forms are the RFC 3447 §A.1.2 field
/// definitions, their validity is §3.2 (as for [`CrtValues`] / [`crt_mismatch`]); computed with crypto-bigint's
/// constant-time operations at the key's prime precision.  `None` if a prime
/// has no inverse modulo the primes before it (a `t_i` that does not exist).
/// rsa 0.10 does not test primality, so a key whose "primes" share a factor
/// (for example `[7, 11, 21]` with `n = 1617`, `e = 7`, `d = 43`) passes its
/// validation and reaches this point; import then fails with a DataError.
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
    // The running prefix product R = r_1 ⋯ r_{i−1}, widened by each prime.
    let mut prefix = p.as_ref().concatenating_mul(q.as_ref());
    for r in primes.iter().skip(2) {
        // t_i = (R mod r_i)^−1 mod r_i.
        let t = prefix.rem(r.as_nz_ref()).invert_odd_mod(r).into_option()?;
        prefix = prefix.concatenating_mul(r.as_ref());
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
// RFC 3447 §A.1.2 names (n, e, d, p, q, dP, dQ, qInv) — kept as the spec's single letters.
#[allow(clippy::many_single_char_names)]
pub(super) fn encode_rsa_pkcs8(key: &PrivateKey, crt: &CrtValues) -> Result<Vec<u8>, ()> {
    fn uint(b: &[u8]) -> Result<UintRef<'_>, ()> {
        UintRef::new(b).map_err(|_| ())
    }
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

#[cfg(test)]
mod tests {
    //! The decode seam in isolation: the exponent predicate (T-e-cap-shared) and
    //! the length bound of [`decode_uint`] (T-normalize (e)).  The boundary
    //! values are literals, never derived from `MAX_PUB_EXPONENT`.

    use super::*;

    #[test]
    fn exponent_cap_predicate_boundaries() {
        // 2^33 - 1 (5 octets) is within the cap, with or without leading zeros.
        assert!(!exceeds_max_pub_exponent(&[1, 0xFF, 0xFF, 0xFF, 0xFF]));
        assert!(!exceeds_max_pub_exponent(&[
            0, 0, 0, 0, 1, 0xFF, 0xFF, 0xFF, 0xFF
        ]));
        // 2^33 (5 octets) and 2^40 + 1 (6 octets) are over it.
        assert!(exceeds_max_pub_exponent(&[2, 0, 0, 0, 0]));
        assert!(exceeds_max_pub_exponent(&[1, 0, 0, 0, 0, 1]));
        // Zero and the empty value are within it (rejected elsewhere as e < 3).
        assert!(!exceeds_max_pub_exponent(&[]));
        assert!(!exceeds_max_pub_exponent(&[0, 0]));
        // `check_public_exponent` maps the predicate to NotSupported's variant.
        assert!(matches!(
            check_public_exponent(&[2, 0, 0, 0, 0]),
            Err(DecodeError::ExponentTooLarge)
        ));
        assert!(check_public_exponent(&[1, 0, 1]).is_ok());
    }

    #[test]
    fn check_prime_bit_lengths_edges() {
        // T-prime-bitlen (c): n = 15 (4 bits).  [3, 5] has Σ = 1 + 2 = 3 = bits(n) − 1
        // (the boundary a valid key reaches) and passes; [5, 7] has Σ = 4 = bits(n)
        // and is rejected (the product 35 exceeds n); a zero prime counts 0 bits.
        let n = BoxedUint::from(15u64);
        let primes = |v: &[u64]| v.iter().map(|&x| BoxedUint::from(x)).collect::<Vec<_>>();
        assert!(check_prime_bit_lengths(&n, &primes(&[3, 5])));
        assert!(!check_prime_bit_lengths(&n, &primes(&[5, 7])));
        assert!(check_prime_bit_lengths(&n, &primes(&[0, 5])));
        assert!(check_prime_bit_lengths(&n, &primes(&[0, 0])));
    }

    #[test]
    fn prime_count_cap_boundary() {
        // The cap is 8 primes; the literal is not derived from the constant.
        assert!(!exceeds_max_prime_count(8));
        assert!(exceeds_max_prime_count(9));
    }

    /// The width a value of `octets` octets is read at (a limb multiple).
    fn width(octets: usize) -> u32 {
        let limb = crypto_bigint::Limb::BITS;
        (u32::try_from(octets).expect("a small test length") * 8).div_ceil(limb) * limb
    }

    #[test]
    fn decode_uint_length_bound_edges() {
        let l_n = 32usize;
        let mut at_bound = vec![0xABu8; l_n];
        at_bound[0] = 0x81;
        // L_n octets pass; L_n + 1 octets (non-zero first octet) do not.
        let value = decode_uint(&at_bound, l_n).expect("L_n octets pass");
        assert_eq!(value.bits_precision(), width(l_n));
        let mut over = vec![0xABu8; l_n + 1];
        over[0] = 0x01;
        assert!(decode_uint(&over, l_n).is_err(), "L_n + 1 octets");
        // Leading zeros are stripped before the bound is measured, and the value
        // is read from the stripped slice: its precision is that of L_n octets,
        // not of the 2 * L_n octets of the encoding.
        let padded = [vec![0u8; l_n], at_bound.clone()].concat();
        let value = decode_uint(&padded, l_n).expect("zero padding is not counted");
        assert_eq!(value.bits_precision(), width(l_n));
        assert_eq!(value, decode_uint(&at_bound, l_n).expect("same value"));
    }

    #[test]
    fn decode_uint_of_zero_is_a_one_limb_zero_that_stays_inert() {
        // Zero (and the empty slice) read as a one-limb (64-bit) zero `BoxedUint`; the operations
        // the import paths apply to a decoded value must not panic on it.
        for bytes in [&[][..], &[0][..], &[0, 0, 0][..]] {
            let zero = decode_uint(bytes, 0).expect("zero is within any bound");
            assert!(bool::from(zero.is_zero()));
            assert_eq!(component_octets(&zero), 0);
            assert_eq!(b64(&zero), "AA");
            assert!(decode_uint(&[1], component_octets(&zero)).is_err());
        }
        assert!(matches!(
            decode_modulus(&[0]).map(|n| component_octets(&n)),
            Ok(0)
        ));
    }

    #[test]
    fn decode_modulus_bound_is_on_the_octets() {
        assert!(decode_modulus(&vec![0xFFu8; 2048]).is_ok());
        let mut over = vec![0u8; 2049];
        over[0] = 1;
        assert!(matches!(
            decode_modulus(&over),
            Err(DecodeError::ModulusTooLarge)
        ));
        // 2049 octets of which the first is zero are 2048 effective octets.
        let mut padded = vec![0xFFu8; 2049];
        padded[0] = 0;
        assert!(decode_modulus(&padded).is_ok());
    }

    fn synthetic_crt(primes: usize, bump: Option<(usize, bool)>) -> CrtValues {
        let others = (0..primes.saturating_sub(2))
            .map(|i| {
                let value = |hit: bool| BoxedUint::from(if hit { 2u64 } else { 1u64 });
                OtherPrime {
                    r: BoxedUint::from(3u64),
                    d: value(bump == Some((i, true))),
                    t: value(bump == Some((i, false))),
                }
            })
            .collect();
        CrtValues {
            dp: BoxedUint::from(1u64),
            dq: BoxedUint::from(1u64),
            qi: BoxedUint::from(1u64),
            others,
        }
    }

    #[test]
    fn crt_mismatch_names_every_index_without_a_table() {
        // 11 primes = 9 additional: past any fixed-length name table.
        let computed = synthetic_crt(11, None);
        assert_eq!(crt_mismatch(&computed, &computed), None);
        for i in 0..9 {
            let d = crt_mismatch(&synthetic_crt(11, Some((i, true))), &computed);
            assert_eq!(d, Some(CrtField::OthD(i)));
            assert_eq!(d.unwrap().jwk_name(), format!("oth[{i}].d"));
            assert_eq!(
                d.unwrap().pkcs8_name(),
                format!("otherPrimeInfos[{i}].exponent")
            );
            let t = crt_mismatch(&synthetic_crt(11, Some((i, false))), &computed);
            assert_eq!(t, Some(CrtField::OthT(i)));
            assert_eq!(t.unwrap().jwk_name(), format!("oth[{i}].t"));
            assert_eq!(
                t.unwrap().pkcs8_name(),
                format!("otherPrimeInfos[{i}].coefficient")
            );
        }
        // The `others` lists differ in length.
        assert_eq!(
            crt_mismatch(&synthetic_crt(10, None), &computed),
            Some(CrtField::OthCount)
        );
        assert_eq!(CrtField::OthCount.jwk_name(), "oth");
        assert_eq!(CrtField::OthCount.pkcs8_name(), "otherPrimeInfos");
    }
}
