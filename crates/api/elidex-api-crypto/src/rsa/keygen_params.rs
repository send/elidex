//! WebCrypto §20.5 "RSA key generation parameter validation".
//!
//! Generate Key step 2 of RSASSA-PKCS1-v1_5 (§20.9.3), RSA-PSS (§21.4.3) and
//! RSA-OAEP (§22.4.3) runs this algorithm before any key generation.  Without
//! it an even `publicExponent` never finds a prime `p` with
//! `gcd(e, p - 1) = 1`, so the rsa crate's prime search does not return (a
//! script-reachable hang on the VM thread).

use crate::error::AlgorithmError;

use rsa::PublicKey;

use super::{operation, MIN_RSA_GENERATE_MODULUS_BITS};

/// Strip leading zero bytes.  §16 accepts any number of leading zero bits and
/// the empty array is zero, so the stripped form is only a comparison aid.
pub(crate) fn minimal_be(bytes: &[u8]) -> &[u8] {
    let skip = bytes.iter().position(|&b| b != 0).unwrap_or(bytes.len());
    &bytes[skip..]
}

/// elidex capability bounds, surfaced as Generate Key step 4's OperationError
/// (§20.9.3 / §21.4.3 / §22.4.3): modulusLength below [`MIN_RSA_GENERATE_MODULUS_BITS`]
/// (the rsa crate's `PublicKey::MIN_SIZE`, checked before the crate is reached),
/// or an exponent above the rsa crate's `MAX_PUB_EXPONENT`.  Compared on the
/// bytes; no big integer is built before the check.
pub(crate) fn validate_rsa_generate_capability(
    modulus_length: u32,
    public_exponent: &[u8],
) -> Result<(), AlgorithmError> {
    if modulus_length < MIN_RSA_GENERATE_MODULUS_BITS {
        return Err(operation(
            "RSA modulusLength is below the supported minimum for key generation",
        ));
    }
    let e = minimal_be(public_exponent);
    // MAX_PUB_EXPONENT < 2^64, so an exponent longer than 8 bytes is above it.
    let too_big = e.len() > 8
        || e.iter().fold(0u64, |acc, &b| (acc << 8) | u64::from(b)) > PublicKey::MAX_PUB_EXPONENT;
    if too_big {
        return Err(operation(
            "RSA publicExponent exceeds the supported maximum for key generation",
        ));
    }
    Ok(())
}

/// §20.5 steps 1-3: convert `public_exponent` to a non-negative integer (§16
/// BigInteger: unsigned big-endian, any number of leading zero bytes, the empty
/// array is zero) and fail with an OperationError if `modulus_length` is less
/// than 4, or the exponent is less than 3, is even, or is greater than or equal
/// to `2^modulus_length - 1`.
pub(crate) fn validate_rsa_keygen_params(
    modulus_length: u32,
    public_exponent: &[u8],
) -> Result<(), AlgorithmError> {
    if modulus_length < 4 {
        return Err(operation(
            "RSA modulusLength must be at least 4 (WebCrypto §20.5)",
        ));
    }
    let e = minimal_be(public_exponent);
    if e.is_empty() || (e.len() == 1 && e[0] < 3) {
        return Err(operation(
            "RSA publicExponent must be at least 3 (WebCrypto §20.5)",
        ));
    }
    if e[e.len() - 1] & 1 == 0 {
        return Err(operation(
            "RSA publicExponent must be odd (WebCrypto §20.5)",
        ));
    }
    // `e` is non-empty with a non-zero first byte.
    let lead_zeros = e[0].leading_zeros();
    let bits = 8 * e.len() as u64 - u64::from(lead_zeros);
    let ml = u64::from(modulus_length);
    // e >= 2^ml - 1 is `ml` one-bits: compare by bit length, never materializing
    // either number (ml is script-controlled up to `u32::MAX`).
    // The all-ones scan runs only when the bit lengths tie.
    if bits > ml || (bits == ml && e[0] == 0xFF >> lead_zeros && e[1..].iter().all(|&b| b == 0xFF))
    {
        return Err(operation(
            "RSA publicExponent must be less than 2^modulusLength - 1 (WebCrypto §20.5)",
        ));
    }
    Ok(())
}
