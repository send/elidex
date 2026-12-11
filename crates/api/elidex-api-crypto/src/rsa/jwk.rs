//! The RSA JWK group (WebCrypto §20.9.4 / §21.4.4 / §22.4.4 jwk import branch,
//! §20.9.5 / §21.4.5 / §22.4.5 jwk export; RFC 7518 §6.3): import (shape
//! validation, prime decoding or recovery, CRT consistency) and export, plus
//! the `Base64urlUInt` member decoders they share.  Split from [`super`] to keep
//! it under the file-size ceiling.  Besides the moved import / export, it holds
//! the prime-count cap and bit-length pre-check in `jwk_primes` and the `oth`
//! member export in `export_jwk`.

use super::*;

/// Import an RSA `jwk` (WebCrypto §20.9.4 / §21.4.4 / §22.4.4 jwk branch +
/// RFC 7518 §6.3): validate the JWK shape (kty / use / key_ops / ext / alg),
/// determine the key type from the `d` member, then build the typed key from
/// n / e (public) or n / e / d and the primes (private: `p` / `q` plus each
/// `oth` prime, or — when every CRT member is absent — the primes recovered
/// from `(n, e, d)`).
pub(super) fn import_jwk(
    variant: RsaVariant,
    hash: HashAlgorithm,
    extractable: bool,
    usages: &[KeyUsage],
    jwk: &JsonWebKey,
    fill_random: &mut dyn FnMut(&mut [u8]) -> Result<(), AlgorithmError>,
) -> Result<Imported, AlgorithmError> {
    // step 2/3: the `d` member determines the key type; the usage SyntaxError
    // check runs before the DataError shape checks.
    let key_type = if jwk.d.is_some() {
        KeyType::Private
    } else {
        KeyType::Public
    };
    validate_import_usages(variant, key_type, usages)?;
    // kty must be "RSA" (§20.9.4 / §21.4.4 / §22.4.4).
    if jwk.kty.as_deref() != Some("RSA") {
        return Err(data("JWK 'kty' member must be 'RSA' for an RSA key"));
    }
    // use, if present (and usages non-empty), must match the family (§20.9.4
    // step 4 / §21.4.4 step 4 → "sig"; §22.4.4 step 5 RSA-OAEP → "enc").
    if !usages.is_empty() {
        if let Some(use_) = jwk.use_.as_deref() {
            if use_ != variant.jwk_use() {
                return Err(data_owned(format!(
                    "JWK 'use' member must be '{}' for an {} key",
                    variant.jwk_use(),
                    variant.canonical_name()
                )));
            }
        }
    }
    // key_ops must be a valid superset of the requested usages.
    if let Some(key_ops) = &jwk.key_ops {
        crate::jwk::validate_key_ops(key_ops, usages)?;
    }
    // ext=false cannot satisfy an extractable=true import.
    if let Some(false) = jwk.ext {
        if extractable {
            return Err(data(
                "JWK 'ext' member is false but an extractable key was requested",
            ));
        }
    }
    // alg, if present, must match the variant + hash (RS256 / PS384 / …).
    if let Some(alg) = jwk.alg.as_deref() {
        if alg != variant.jwk_alg(hash) {
            return Err(data("JWK 'alg' member does not match the algorithm / hash"));
        }
    }
    // n / e are required for both public and private keys (RFC 7518 §6.3.1).
    // Both are public.  The decode bounds the modulus (NotSupported over the
    // import ceiling) and the exponent (NotSupported over the cap) on their
    // octets BEFORE any `BoxedUint` exists: an oversized attacker-controlled
    // `n` must be rejected before the rsa crate validates / constructs the key
    // on the VM thread (a DoS), and a public exponent over the rsa crate's cap
    // is an unsupported capability, not malformed material.
    let (n, e) = decode_public_pair(
        &decode_member(jwk.n.as_deref(), "n")?,
        &decode_member(jwk.e.as_deref(), "e")?,
    )
    .map_err(|err| decode_error(err, "JWK RSA public key (n, e) is invalid"))?;
    // The public-key checks (n odd and non-zero, e odd, 2 <= e, e < n) run on
    // both branches, after the caps (so an over-cap `e` is NotSupported, not the
    // crate's PublicExponentTooLarge DataError) and, on the private branch,
    // before the prime-factor recovery (which relies on e >= 3 and e < n).
    let pubkey = public_key_from_parts(n.clone(), e.clone())
        .map_err(|()| data("JWK RSA public key (n, e) is invalid"))?;
    match key_type {
        KeyType::Public => public_imported(&pubkey),
        KeyType::Private => {
            // Every component other than n / e is bounded by the octet length
            // of n (D7), then kept at its own width.
            let max_octets = component_octets(&n);
            let d = decode_component(jwk.d.as_deref(), "d", max_octets)?;
            let primes = jwk_primes(jwk, &n, &e, &d, max_octets, fill_random)?;
            let privkey = private_key_from_parts(PrivateParts { n, e, d, primes })
                .map_err(|_| data("JWK RSA private key is invalid or inconsistent"))?;
            // The crate recomputes the CRT values from the primes and d, so a
            // JWK carrying *corrupted* dp / dq / qi / `oth` d / t would otherwise
            // import + silently re-export with repaired values.  RFC 7518 §6.3.2
            // defines those members as part of the private key, so reject
            // inconsistent material as a DataError rather than repairing it.
            let crt = private_crt(&privkey)?;
            validate_jwk_crt(jwk, &crt, max_octets)?;
            private_imported(&privkey, &crt)
        }
        KeyType::Secret => unreachable!("RSA keys are never secret"),
    }
}

/// The JWK private-key primes (RFC 7518 §6.3.2), each bounded by `max_octets`.  RFC 7518 §6.3.2: if any of the CRT members (`p` / `q` / `dp`
/// / `dq` / `qi`) is present, all must be, and `oth` (§6.3.2.7, the primes
/// beyond the second) is present only with them and only when more than two
/// primes are used — so an empty `oth` or one without the CRT members is a
/// DataError (§20.9.4 jwk step 10.1).  With all CRT members present the primes
/// are `[p, q, r_3, …]`; with none present they are recovered from
/// `(n, e, d)` ([`recover::recover_prime_factors`], which draws from
/// `fill_random`).
fn jwk_primes(
    jwk: &JsonWebKey,
    n: &BoxedUint,
    e: &BoxedUint,
    d: &BoxedUint,
    max_octets: usize,
    fill_random: &mut dyn FnMut(&mut [u8]) -> Result<(), AlgorithmError>,
) -> Result<Vec<BoxedUint>, AlgorithmError> {
    let members = [&jwk.p, &jwk.q, &jwk.dp, &jwk.dq, &jwk.qi];
    if members.iter().all(|m| m.is_none()) && jwk.oth.is_none() {
        // Recovery ceiling (VM-defined, D10).  WebCrypto §20.9.4 jwk step 10 has
        // no size branch; §6.1 ("Security considerations for implementers",
        // `security-implementers`) lets an implementation define limits on key
        // sizes, and the value (the generate ceiling) and the NotSupportedError
        // class are this engine's choice, not the spec's.  Recovery is a randomized
        // factorization on the VM thread whose cost the script sets through `n`,
        // so it is refused before any recovery work.  CRT-carrying JWKs and pkcs8
        // hold their primes and are not capped here.
        if modulus_bits(n) > MAX_RSA_GENERATE_MODULUS_BITS {
            return Err(AlgorithmError::NotSupported(
                "RSA private key without CRT members exceeds the supported modulus size for prime-factor recovery".to_string(),
            ));
        }
        return recover::recover_prime_factors(n, e, d, fill_random);
    }
    // The prime count (2 + `oth`, O(1)) comes before everything else about the
    // primes, `oth` without p / q included (D10: capability before validity).
    if exceeds_max_prime_count(2 + jwk.oth.as_ref().map_or(0, Vec::len)) {
        return Err(decode_error(DecodeError::TooManyPrimes, ""));
    }
    if !members.iter().all(|m| m.is_some()) {
        return Err(data(
            "JWK RSA private key must include all of p / q / dp / dq / qi, or none of them",
        ));
    }
    let mut primes = vec![
        decode_component(jwk.p.as_deref(), "p", max_octets)?,
        decode_component(jwk.q.as_deref(), "q", max_octets)?,
    ];
    if let Some(oth) = &jwk.oth {
        if oth.is_empty() {
            return Err(data(
                "JWK 'oth' member must list at least one additional prime",
            ));
        }
        for info in oth {
            primes.push(decode_component(info.r.as_deref(), "oth.r", max_octets)?);
        }
    }
    if !check_prime_bit_lengths(n, &primes) {
        return Err(decode_error(DecodeError::PrimesTooLong, ""));
    }
    Ok(primes)
}

/// Validate the JWK's supplied CRT members against the values recomputed from
/// the key (RFC 7518 §6.3.2.4–.7): `dp` / `dq` / `qi`, and each `oth` entry's
/// `d` / `t` — present but inconsistent → DataError (the key material is
/// malformed; do not silently repair it).  The members are decoded into the
/// same [`CrtValues`] shape the pkcs8 import supplies and compared by the one
/// predicate, [`crt_mismatch`].  A CRT-less JWK (primes recovered) has nothing
/// to compare.  The JWK's `oth` `r` is the prime already used to build the
/// key, so the computed one stands in for it.
// `dp` / `dq` are the canonical RFC 7518 CRT-exponent member names — renaming
// them to satisfy `similar_names` would obscure the spec mapping.
#[allow(clippy::similar_names)]
fn validate_jwk_crt(
    jwk: &JsonWebKey,
    computed: &CrtValues,
    max_octets: usize,
) -> Result<(), AlgorithmError> {
    if jwk.dp.is_none() {
        return Ok(());
    }
    let member = |value: Option<&str>, name: &str| decode_component(value, name, max_octets);
    let dp = member(jwk.dp.as_deref(), "dp")?;
    let dq = member(jwk.dq.as_deref(), "dq")?;
    let qi = member(jwk.qi.as_deref(), "qi")?;
    let oth = jwk.oth.as_deref().unwrap_or_default();
    let mut others = Vec::with_capacity(oth.len());
    // Every member is decoded before any comparison, so an undecodable later
    // member is reported before an earlier mismatch (both DataError; only the
    // message order).
    for (i, (info, c)) in oth.iter().zip(&computed.others).enumerate() {
        others.push(OtherPrime {
            r: c.r.clone(),
            d: member(info.d.as_deref(), &format!("oth[{i}].d"))?,
            t: member(info.t.as_deref(), &format!("oth[{i}].t"))?,
        });
    }
    let supplied = CrtValues { dp, dq, qi, others };
    match crt_mismatch(&supplied, computed) {
        None => Ok(()),
        Some(field) => Err(data_owned(format!(
            "JWK '{}' is inconsistent with the RSA private key",
            field.jwk_name()
        ))),
    }
}

/// Build the RSA `jwk` (WebCrypto §20.9.5 / §21.4.5 jwk): `kty`="RSA", `n` /
/// `e` (step 5), plus `d` / `p` / `q` / `dp` / `dq` / `qi` (step 6.1, private;
/// for a key whose primes were recovered from a CRT-less JWK, the recovered
/// primes) and, for a key with more than two primes, `oth` (step 6.2, RFC 7518
/// §6.3.2.7: `r` / `d` / `t` per additional prime), `alg` (RS256 / PS384 / …),
/// `key_ops`, `ext`.
pub(super) fn export_jwk(
    variant: RsaVariant,
    hash: HashAlgorithm,
    key: &CryptoKeyData,
) -> Result<JsonWebKey, AlgorithmError> {
    let alg = Some(variant.jwk_alg(hash).to_string());
    let key_ops = Some(key.usages.iter().map(|u| u.as_str().to_string()).collect());
    let ext = Some(key.extractable);
    match key.key_type {
        KeyType::Public => {
            let pubkey = reconstruct_public(key)?;
            Ok(JsonWebKey {
                kty: Some("RSA".to_string()),
                n: Some(b64(pubkey.n().as_ref())),
                e: Some(b64(pubkey.e())),
                alg,
                key_ops,
                ext,
                ..JsonWebKey::default()
            })
        }
        KeyType::Private => {
            let (privkey, crt) = reconstruct_private(key)?;
            let primes = privkey.primes();
            let oth = (!crt.others.is_empty()).then(|| {
                crt.others
                    .iter()
                    .map(|o| crate::jwk::RsaOtherPrimesInfo {
                        r: Some(b64(&o.r)),
                        d: Some(b64(&o.d)),
                        t: Some(b64(&o.t)),
                    })
                    .collect()
            });
            Ok(JsonWebKey {
                kty: Some("RSA".to_string()),
                n: Some(b64(privkey.n().as_ref())),
                e: Some(b64(privkey.e())),
                d: Some(b64(privkey.d())),
                p: Some(b64(primes[0].as_ref())),
                q: Some(b64(primes[1].as_ref())),
                dp: Some(b64(&crt.dp)),
                dq: Some(b64(&crt.dq)),
                qi: Some(b64(&crt.qi)),
                oth,
                alg,
                key_ops,
                ext,
                ..JsonWebKey::default()
            })
        }
        KeyType::Secret => unreachable!("RSA keys are never secret"),
    }
}

/// Decode a required RFC 7518 §2 `Base64urlUInt` JWK member into its
/// big-endian octets.  The encoding is the **minimal-length** big-endian octets
/// (zero is `"AA"` = `[0x00]`), so an empty value or a non-minimal leading-zero
/// octet is a malformed member → DataError (do not silently canonicalize it).
fn decode_member(value: Option<&str>, member: &str) -> Result<Vec<u8>, AlgorithmError> {
    let value = value.ok_or_else(|| data_owned(format!("JWK '{member}' member is missing")))?;
    let bytes = decode_b64(value)?;
    if bytes.is_empty() || (bytes.len() > 1 && bytes[0] == 0) {
        return Err(data_owned(format!(
            "JWK '{member}' member is not a minimal Base64urlUInt"
        )));
    }
    Ok(bytes)
}

/// [`decode_member`] bounded by `max_octets` (the octet length of `n`, D7): a
/// longer value is a DataError.
fn decode_component(
    value: Option<&str>,
    member: &str,
    max_octets: usize,
) -> Result<BoxedUint, AlgorithmError> {
    decode_uint(&decode_member(value, member)?, max_octets).map_err(|()| {
        data_owned(format!(
            "JWK '{member}' member is longer than the RSA modulus"
        ))
    })
}

fn decode_b64(s: &str) -> Result<Vec<u8>, AlgorithmError> {
    URL_SAFE_NO_PAD
        .decode(s)
        .map_err(|_| data("JWK RSA member is not valid base64url"))
}
