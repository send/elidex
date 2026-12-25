//! Engine-independent WebCrypto algorithms for elidex.
//!
//! Provides the pure algorithm + spec-validation layer behind the
//! `SubtleCrypto` VM thin binding (CLAUDE.md "Layering mandate"): the VM
//! marshals JS values to/from these `&[u8]` / typed-error APIs and never
//! performs crypto math or §14.3.x validation itself.
//!
//! # Layout
//!
//! - [`algorithm`] — §18.4 "normalize an algorithm" registry.
//! - `aes` (crate-internal) — AES-GCM / AES-CBC / AES-CTR encrypt /
//!   decrypt (§27-§29); reached only through [`ops`] (which validates the
//!   key length), so it is `pub(crate)` — the raw `&[u8]`-key cipher fns are
//!   not a public surface.
//! - `aes_kw` (crate-internal) — AES-KW key wrap / unwrap (§30.3.1 /
//!   §30.3.2, RFC 3394); reached only through [`ops`], so `pub(crate)`.
//! - `ec` (crate-internal) — ECDSA / ECDH key import / export + sign /
//!   verify / deriveBits (§23 / §24, over the `p256` / `p384` / `p521`
//!   curve crates); reached only through [`ops`], so `pub(crate)`.
//! - [`hash`] — SHA-1/256/384/512 digest driver.
//! - [`hmac`] — HMAC sign / verify / key-length resolution (§31).
//! - `hkdf` (crate-internal) — HKDF derive-bits (§33.4.1, RFC 5869).
//! - `pbkdf2` (crate-internal) — PBKDF2 derive-bits (§34.4.1, RFC 8018).
//! - `rsa` (crate-internal) — RSA key import / export + RSASSA-PKCS1-v1_5 /
//!   RSA-PSS sign / verify (§20 / §21, over the `rsa` crate); its `oaep`
//!   submodule adds RSA-OAEP encrypt / decrypt (§22) over the aws-lc-rs
//!   backend (decryption is the Marvin oracle, kept on the backend already in
//!   service until the replacement is shown constant-time).  Reached only
//!   through [`ops`], so `pub(crate)`.
//! - [`jwk`] — `oct` / EC / RSA JSON Web Key parse / serialize (§15).
//! - [`key`] — the [`key::CryptoKeyData`] model (§13).
//! - [`serialized`] — a key as the fields of a serialized record (§13.5).
//! - [`ops`] — operation-level entry points owning all spec validation.
//! - [`error`] — the [`error::AlgorithmError`] → DOMException taxonomy.

pub(crate) mod aes;
pub(crate) mod aes_kw;
pub mod algorithm;
pub(crate) mod ec;
pub mod error;
pub mod hash;
pub(crate) mod hkdf;
pub mod hmac;
pub mod jwk;
pub mod key;
pub mod ops;
pub(crate) mod pbkdf2;
pub(crate) mod rng;
pub(crate) mod rsa;
pub mod serialized;

#[cfg(test)]
mod tests;

pub use algorithm::{
    is_supported, normalize, params_shape, AesVariant, AlgorithmName, AlgorithmParams, EcAlgorithm,
    EcdhPeer, NamedCurve, NormalizedAlgorithm, Operation, RawAlgorithm, RsaVariant,
};
pub use error::AlgorithmError;
pub use hash::HashAlgorithm;
pub use jwk::{JsonWebKey, RsaOtherPrimesInfo, MAX_CRYPTO_SEQUENCE_LEN};
pub use key::{CryptoKeyData, KeyAlgorithm, KeyMaterial, KeyType, KeyUsage};
pub use ops::{ExportedKey, GeneratedKey, KeyData, KeyFormat};
