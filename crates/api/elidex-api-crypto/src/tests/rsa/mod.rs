//! RSA (RSASSA-PKCS1-v1_5 / RSA-PSS) crate-level tests (WebCrypto §20 / §21):
//! the generateKey usage-split + key shape, the import / export round-trips
//! across spki / pkcs8 / jwk, RSASSA / RSA-PSS sign / verify, and the §20.9.4 /
//! §21.4.4 invalid-shape (DataError / SyntaxError / NotSupported) set.
//!
//! Keys are produced by a **seeded** deterministic CSPRNG (reproducible,
//! no OS-entropy dependency) at the 2048-bit modulus length.  The JS-level
//! vertical lives in the VM crate's `tests_crypto::rsa`; the `marshal_jwk` ≡
//! `from_json_bytes` JWK mirror differential test lives in
//! `subtle_crypto::differential`.
//!
//! The surface exceeds the 1000-line file convention, so it is split into a
//! directory module by theme — the shared key/algorithm helpers live here and
//! are reused by the submodules:
//!
//! - `keygen` — generateKey shape / usage-split / WebIDL member order /
//!   modulus ceiling / entropy + DoS bounds.
//! - `measure` — `#[ignore]` measurement harness for the migration plan's §6 (M-a..M-d).
//! - `crt_consistency` — the pkcs8 CRT-field consistency, one predicate with the JWK (D7, delta 5).
//! - `fixtures` — fixed keys (and a small DER writer) for `import_shapes`.
//! - `import_shapes` — the key shapes rsa 0.10 cannot generate (512 bit,
//!   unbalanced, multi-prime), the CRT-less JWK recovery, and the decode bounds.
//! - `prime_cap` — the prime-count cap and the bit-length pre-check (D10, delta 4).
//! - `roundtrip` — import / export round-trips (spki / pkcs8 / jwk) and the
//!   §20.9.4 / §21.4.4 invalid-shape (DataError / SyntaxError / NotSupported)
//!   matrix.
//! - `sign_verify` — RSASSA / RSA-PSS sign / verify, blinding, salt-length and
//!   cross-hash boundaries.

use std::cell::Cell;

use rand_chacha::rand_core::{RngCore, SeedableRng};

use crate::algorithm::RsaVariant;
use crate::error::AlgorithmError;
use crate::hash::HashAlgorithm;
use crate::key::{KeyAlgorithm, KeyMaterial, KeyType, KeyUsage};
use crate::ops::{generate_key, import_key, ExportedKey, GeneratedKey, KeyData, KeyFormat};
use crate::{normalize, CryptoKeyData, JsonWebKey, NormalizedAlgorithm, Operation, RawAlgorithm};

mod crt_consistency;
mod fixtures;
mod import_shapes;
mod keygen;
mod measure;
mod oaep;
mod prime_cap;
mod roundtrip;
mod sign_verify;

/// The outcome of an import.
type Import = Result<CryptoKeyData, AlgorithmError>;

/// Hex → big-endian bytes (the digit count is even by construction).
pub(crate) fn hex(s: &str) -> Vec<u8> {
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).expect("hex digit"))
        .collect()
}

/// A deterministic `fill_random` closure (a seeded ChaCha20 CSPRNG) for
/// reproducible RSA key generation — valid randomness without OS entropy.
pub(crate) fn seeded_fill(seed: u64) -> impl FnMut(&mut [u8]) -> Result<(), AlgorithmError> {
    let mut rng = rand_chacha::ChaCha20Rng::seed_from_u64(seed);
    move |buf| {
        rng.fill_bytes(buf);
        Ok(())
    }
}

fn keygen_alg(
    variant: RsaVariant,
    modulus_length: u32,
    hash: HashAlgorithm,
) -> NormalizedAlgorithm {
    keygen_alg_exp(variant, modulus_length, &[0x01, 0x00, 0x01], hash)
}

/// [`keygen_alg`] with an explicit `publicExponent` (big-endian bytes).
fn keygen_alg_exp(
    variant: RsaVariant,
    modulus_length: u32,
    public_exponent: &[u8],
    hash: HashAlgorithm,
) -> NormalizedAlgorithm {
    let mut raw = RawAlgorithm::from_name(variant.canonical_name());
    raw.modulus_length = Some(modulus_length);
    raw.public_exponent = Some(public_exponent.to_vec());
    raw.hash = Some(Box::new(RawAlgorithm::from_name(hash.canonical_name())));
    normalize(Operation::GenerateKey, raw).expect("RSA keygen algorithm normalizes")
}

/// A [`seeded_fill`] that counts its calls (each call is one draw of the
/// adapter, so `calls` is the draw count).
pub(crate) fn counting_seeded(
    seed: u64,
    calls: &Cell<u64>,
) -> impl FnMut(&mut [u8]) -> Result<(), AlgorithmError> + '_ {
    let mut fill = seeded_fill(seed);
    move |buf| {
        calls.set(calls.get() + 1);
        fill(buf)
    }
}

/// A seeded seam that returns `error` on its `fail_at`-th call (1-based) and
/// fills from [`seeded_fill`]`(seed)` before; `calls` counts every call.
fn failing_at<'a>(
    seed: u64,
    fail_at: u64,
    error: &'a AlgorithmError,
    calls: &'a Cell<u64>,
) -> impl FnMut(&mut [u8]) -> Result<(), AlgorithmError> + 'a {
    let mut fill = seeded_fill(seed);
    move |buf| {
        calls.set(calls.get() + 1);
        if calls.get() == fail_at {
            Err(error.clone())
        } else {
            fill(buf)
        }
    }
}

/// The median of `values` (sorted in place; the mean of the two middle values
/// for an even count).
fn median_f64(values: &mut [f64]) -> f64 {
    values.sort_by(f64::total_cmp);
    let mid = values.len() / 2;
    if values.len() % 2 == 1 {
        values[mid]
    } else {
        f64::midpoint(values[mid - 1], values[mid])
    }
}

/// A `fill_random` that panics: any draw is a test failure.  A test that hands
/// it to `generate_key` / `import_key` with input that must be rejected (or that
/// needs no randomness) fails at once if a check regresses and the rsa crate or
/// the recovery reaches the RNG, instead of hanging or silently drawing.
fn panicking_fill(_: &mut [u8]) -> Result<(), AlgorithmError> {
    panic!("rsa crate reached");
}

fn import_alg(variant: RsaVariant, hash: HashAlgorithm) -> NormalizedAlgorithm {
    let mut raw = RawAlgorithm::from_name(variant.canonical_name());
    raw.hash = Some(Box::new(RawAlgorithm::from_name(hash.canonical_name())));
    normalize(Operation::ImportKey, raw).expect("RSA import algorithm normalizes")
}

fn sign_alg(variant: RsaVariant, salt_length: Option<u32>) -> NormalizedAlgorithm {
    let mut raw = RawAlgorithm::from_name(variant.canonical_name());
    raw.salt_length = salt_length;
    normalize(Operation::Sign, raw).expect("RSA sign algorithm normalizes")
}

fn verify_alg(variant: RsaVariant, salt_length: Option<u32>) -> NormalizedAlgorithm {
    let mut raw = RawAlgorithm::from_name(variant.canonical_name());
    raw.salt_length = salt_length;
    normalize(Operation::Verify, raw).expect("RSA verify algorithm normalizes")
}

/// The canonical `(SPKI, PKCS#8)` DER of the 2048-bit key every
/// [`generate_pair`] caller shares: the prime search is a deterministic function
/// of the seed, so it runs once (RSASSA-PKCS1-v1_5 / SHA-256, seed `0x5A`) and
/// each variant imports the same key material.
fn shared_pair_der() -> &'static (Vec<u8>, Vec<u8>) {
    static DER: std::sync::OnceLock<(Vec<u8>, Vec<u8>)> = std::sync::OnceLock::new();
    DER.get_or_init(|| {
        let GeneratedKey::Pair { public, private } = generate_key(
            keygen_alg(RsaVariant::RsassaPkcs1V15, 2048, HashAlgorithm::Sha256),
            true,
            vec![KeyUsage::Sign, KeyUsage::Verify],
            seeded_fill(0x5A),
        )
        .expect("the shared 2048-bit test key generates") else {
            panic!("RSA generateKey yields a key pair");
        };
        let (
            KeyMaterial::Rsa {
                public_spki_der, ..
            },
            KeyMaterial::Rsa {
                private_pkcs8_der: Some(private_pkcs8_der),
                ..
            },
        ) = (public.material, private.material)
        else {
            panic!("RSA key material");
        };
        (public_spki_der, private_pkcs8_der)
    })
}

/// A `(public, private)` RSA key pair at 2048 bits over a fixed seed, with the
/// usage split of `generateKey(usages)` (each half keeps the usages valid for
/// it).  The key material is the shared RSASSA-PKCS1-v1_5 key imported for
/// `variant`: use it when a test needs key material only, and
/// [`generate_fresh_pair`] when the test pins what `generateKey` produces for
/// the family.
// The by-value `usages` mirrors `generate_key`'s signature, which every call site was written against.
#[allow(clippy::needless_pass_by_value)]
fn generate_pair(
    variant: RsaVariant,
    hash: HashAlgorithm,
    usages: Vec<KeyUsage>,
) -> (CryptoKeyData, CryptoKeyData) {
    let (spki, pkcs8) = shared_pair_der();
    let half = |key_type| {
        usages
            .iter()
            .copied()
            .filter(|u| {
                if variant == RsaVariant::RsaOaep {
                    u.is_rsa_oaep_usage(key_type)
                } else {
                    u.is_rsa_sign_usage(key_type)
                }
            })
            .collect::<Vec<_>>()
    };
    let import = |format, key_type, der: &[u8]| {
        import_key(
            format,
            import_alg(variant, hash),
            true,
            half(key_type),
            KeyData::Raw(der.to_vec()),
            panicking_fill,
        )
        .expect("the shared key imports")
    };
    (
        import(KeyFormat::Spki, KeyType::Public, spki),
        import(KeyFormat::Pkcs8, KeyType::Private, pkcs8),
    )
}

/// A `(public, private)` pair made by `generate_key` itself for `variant` at
/// `modulus_length` bits (a fresh prime search over `seed`), for the tests that
/// pin the generate shape of one family; every other test takes the shared key
/// of [`generate_pair`].
fn generate_fresh_pair(
    variant: RsaVariant,
    modulus_length: u32,
    hash: HashAlgorithm,
    usages: Vec<KeyUsage>,
    seed: u64,
) -> (CryptoKeyData, CryptoKeyData) {
    let GeneratedKey::Pair { public, private } = generate_key(
        keygen_alg(variant, modulus_length, hash),
        true,
        usages,
        seeded_fill(seed),
    )
    .expect("RSA generateKey") else {
        panic!("RSA generateKey yields a key pair");
    };
    (public, private)
}

fn expect_jwk(exported: ExportedKey) -> JsonWebKey {
    match exported {
        ExportedKey::Jwk(jwk) => *jwk,
        ExportedKey::Raw(_) => panic!("expected a JWK export"),
    }
}

fn expect_raw(exported: ExportedKey) -> Vec<u8> {
    match exported {
        ExportedKey::Raw(bytes) => bytes,
        ExportedKey::Jwk(_) => panic!("expected a raw / DER export"),
    }
}

fn private_usage(variant: RsaVariant) -> KeyUsage {
    if variant == RsaVariant::RsaOaep {
        KeyUsage::Decrypt
    } else {
        KeyUsage::Sign
    }
}

fn public_usage(variant: RsaVariant) -> KeyUsage {
    if variant == RsaVariant::RsaOaep {
        KeyUsage::Encrypt
    } else {
        KeyUsage::Verify
    }
}

/// Import DER bytes (pkcs8 = private usage, otherwise public) over SHA-256.
fn import_der(variant: RsaVariant, format: KeyFormat, der: Vec<u8>) -> Import {
    let usage = if format == KeyFormat::Pkcs8 {
        private_usage(variant)
    } else {
        public_usage(variant)
    };
    import_key(
        format,
        import_alg(variant, HashAlgorithm::Sha256),
        true,
        vec![usage],
        KeyData::Raw(der),
        panicking_fill,
    )
}

/// Import a JWK (a private usage iff it has `d`) over SHA-256, drawing from `fill`.
fn import_jwk_with(
    variant: RsaVariant,
    jwk: JsonWebKey,
    fill: impl FnMut(&mut [u8]) -> Result<(), AlgorithmError>,
) -> Import {
    let usage = if jwk.d.is_some() {
        private_usage(variant)
    } else {
        public_usage(variant)
    };
    import_key(
        KeyFormat::Jwk,
        import_alg(variant, HashAlgorithm::Sha256),
        true,
        vec![usage],
        KeyData::Jwk(Box::new(jwk)),
        fill,
    )
}

/// An RSASSA-PKCS1-v1_5 JWK import that never draws (a draw panics).
fn import_jwk(jwk: JsonWebKey) -> Import {
    import_jwk_with(RsaVariant::RsassaPkcs1V15, jwk, panicking_fill)
}

fn modulus_length(key: &CryptoKeyData) -> u32 {
    match &key.algorithm {
        KeyAlgorithm::Rsa { modulus_length, .. } => *modulus_length,
        other => panic!("not an RSA key: {other:?}"),
    }
}

/// The crate's `src/` directory, resolved at run time, not with `env!`: a shared
/// target dir reuses another worktree's test binary, whose baked-in path would
/// scan that tree.
fn src_root() -> std::path::PathBuf {
    std::path::PathBuf::from(
        std::env::var_os("CARGO_MANIFEST_DIR")
            .expect("cargo / nextest set CARGO_MANIFEST_DIR at run time"),
    )
    .join("src")
}

/// Every `.rs` file under `src/` except `src/tests/`, as (path relative to
/// `src`, text) — the corpus of the source-scan tripwires.
fn source_files() -> Vec<(String, String)> {
    fn walk(dir: &std::path::Path, root: &std::path::Path, out: &mut Vec<(String, String)>) {
        for entry in std::fs::read_dir(dir).expect("read src dir") {
            let path = entry.expect("dir entry").path();
            if path.is_dir() {
                if path != root.join("tests") {
                    walk(&path, root, out);
                }
            } else if path.extension() == Some(std::ffi::OsStr::new("rs")) {
                let rel = path
                    .strip_prefix(root)
                    .expect("under src")
                    .to_string_lossy()
                    .replace('\\', "/");
                out.push((rel, std::fs::read_to_string(&path).expect("read source")));
            }
        }
    }
    let root = src_root();
    let mut files = Vec::new();
    walk(&root, &root, &mut files);
    files
}

fn is_ident_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Whether `line[at..]` starts on a word boundary (the char before is not an
/// identifier char).
fn word_before(line: &str, at: usize) -> bool {
    line[..at]
        .chars()
        .next_back()
        .is_none_or(|c| !is_ident_char(c))
}

fn rsa_jwk(members: &[(&str, &str)]) -> JsonWebKey {
    let mut jwk = JsonWebKey {
        kty: Some("RSA".to_string()),
        ..Default::default()
    };
    for &(k, v) in members {
        let v = Some(v.to_string());
        match k {
            "n" => jwk.n = v,
            "e" => jwk.e = v,
            "d" => jwk.d = v,
            "p" => jwk.p = v,
            "q" => jwk.q = v,
            "dp" => jwk.dp = v,
            "dq" => jwk.dq = v,
            "qi" => jwk.qi = v,
            other => panic!("unknown JWK member {other}"),
        }
    }
    jwk
}
