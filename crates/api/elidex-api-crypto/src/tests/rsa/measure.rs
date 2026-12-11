//! Measurement harness for the rsa 0.10 migration plan §6 (M-a, M-b, M-c, M-d;
//! M-e is `measure_recovery_time`, the last test here).
//!
//! Every test here is `#[ignore]`: it measures, it asserts only what a
//! measurement needs to stay meaningful.  Run in release:
//!
//! ```sh
//! cargo test -p elidex-api-crypto --all-features --release measure_ -- --ignored --nocapture --test-threads=2
//! ```
//!
//! The draw count is the number of `fill_random` calls: the adapter
//! (`TryClosureRng`) makes exactly one seam call per draw, so the two agree
//! (`measure_draw_count_equals_seam_calls` checks it).

use std::cell::Cell;
use std::time::Instant;

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use rsa::{BoxedUint, Pkcs1v15Sign, PrivateKey};
use sha2::Sha256;

use super::*;
use crate::ops::{export_key, sign};
use crate::rng::TryClosureRng;
use crate::rsa::recover::{recover_with_budget, RECOVERY_DRAW_BUDGET};

/// `e = 3`, `65537`, `2^33 − 1` and `3·5·7·…·29` (the plan's M-b set).
const EXPONENTS: [(&str, &[u8]); 4] = [
    ("3", &[3]),
    ("65537", &[1, 0, 1]),
    ("2^33-1", &[1, 0xFF, 0xFF, 0xFF, 0xFF]),
    ("3*5*...*29", &[0xC0, 0xCF, 0xD7, 0x97]),
];

fn sv() -> Vec<KeyUsage> {
    vec![KeyUsage::Sign, KeyUsage::Verify]
}

fn ed() -> Vec<KeyUsage> {
    vec![KeyUsage::Encrypt, KeyUsage::Decrypt]
}

/// A seeded seam that counts its calls and the bytes it fills.
fn counting_bytes_seeded<'a>(
    seed: u64,
    calls: &'a Cell<u64>,
    bytes: &'a Cell<u64>,
) -> impl FnMut(&mut [u8]) -> Result<(), AlgorithmError> + 'a {
    let mut fill = counting_seeded(seed, calls);
    move |buf| {
        bytes.set(bytes.get() + buf.len() as u64);
        fill(buf)
    }
}

/// One unbudgeted RSASSA generation: `(draws, bytes, milliseconds)`.
fn generate_once(ml: u32, e: &[u8], seed: u64) -> (u64, u64, f64) {
    let calls = Cell::new(0);
    let bytes = Cell::new(0);
    let start = Instant::now();
    let result = crate::rsa::generate_with_draw_budget(
        RsaVariant::RsassaPkcs1V15,
        ml,
        e,
        HashAlgorithm::Sha256,
        true,
        &[KeyUsage::Sign, KeyUsage::Verify],
        counting_bytes_seeded(seed, &calls, &bytes),
        u64::MAX,
    );
    let ms = start.elapsed().as_secs_f64() * 1e3;
    result.unwrap_or_else(|err| panic!("ml {ml} e {e:02x?} seed {seed}: {err:?}"));
    (calls.get(), bytes.get(), ms)
}

/// M-b for one `(ml, e)`: `seeds` generations (seed `1000 + i`), per-seed lines
/// and a summary line.
fn measure_draws(ml: u32, e_name: &str, e: &[u8], seeds: u64) {
    let mut draws = Vec::new();
    let mut bytes = Vec::new();
    let mut millis = Vec::new();
    for i in 0..seeds {
        let seed = 1000 + i;
        let (d, b, ms) = generate_once(ml, e, seed);
        println!("M-b-seed ml={ml} e={e_name} seed={seed} draws={d} bytes={b} ms={ms:.1}");
        draws.push(d);
        bytes.push(b);
        millis.push(ms);
    }
    let max_draws = *draws.iter().max().expect("seeds > 0");
    let max_bytes = *bytes.iter().max().expect("seeds > 0");
    let max_ms = millis.iter().copied().fold(0.0, f64::max);
    println!(
        "M-b ml={ml} e={e_name} seeds={seeds} draws_max={max_draws} draws_median={:.1} bytes_max={max_bytes} ms_max={max_ms:.1} ms_median={:.1}",
        median_f64(&mut draws.iter().map(|&d| f64::from(u32::try_from(d).expect("draws fit u32"))).collect::<Vec<_>>()),
        median_f64(&mut millis),
    );
}

fn measure_draws_all_exponents(ml: u32, seeds: u64) {
    for (name, e) in EXPONENTS {
        measure_draws(ml, name, e, seeds);
    }
}

/// M-b, ml 1024 and 2048 (32 seeds each).
#[test]
#[ignore = "measurement (plan §6 M-b)"]
fn measure_draws_ml1024() {
    measure_draws_all_exponents(1024, 32);
}

#[test]
#[ignore = "measurement (plan §6 M-b)"]
fn measure_draws_ml2048() {
    measure_draws_all_exponents(2048, 32);
}

/// M-b, ml 4096 (8 seeds).
#[test]
#[ignore = "measurement (plan §6 M-b)"]
fn measure_draws_ml4096() {
    measure_draws_all_exponents(4096, 8);
}

/// M-b, ml 8192 (8 seeds), one test per exponent so two can run side by side.
#[test]
#[ignore = "measurement (plan §6 M-b)"]
fn measure_draws_ml8192_e3() {
    measure_draws(8192, EXPONENTS[0].0, EXPONENTS[0].1, 8);
}

#[test]
#[ignore = "measurement (plan §6 M-b)"]
fn measure_draws_ml8192_e65537() {
    measure_draws(8192, EXPONENTS[1].0, EXPONENTS[1].1, 8);
}

#[test]
#[ignore = "measurement (plan §6 M-b)"]
fn measure_draws_ml8192_e_2_33() {
    measure_draws(8192, EXPONENTS[2].0, EXPONENTS[2].1, 8);
}

#[test]
#[ignore = "measurement (plan §6 M-b)"]
fn measure_draws_ml8192_e_primorial() {
    measure_draws(8192, EXPONENTS[3].0, EXPONENTS[3].1, 8);
}

/// The draw count of the adapter equals the number of seam calls (so counting
/// the closure's calls measures D2's unit).
#[test]
#[ignore = "measurement (plan §6 M-b, unit check)"]
fn measure_draw_count_equals_seam_calls() {
    let calls = Cell::new(0);
    let bytes = Cell::new(0);
    let mut fill = counting_bytes_seeded(1000, &calls, &bytes);
    let mut rng = TryClosureRng::with_draw_budget(&mut fill, u64::MAX);
    let key = PrivateKey::new_with_exp(&mut rng, 1024, BoxedUint::from(65537u64)).expect("keygen");
    drop(key);
    drop(rng);
    // With a budget of exactly `calls`, the same seed generates; one less fails.
    let n = calls.get();
    let again = Cell::new(0);
    let again_bytes = Cell::new(0);
    let mut fill = counting_bytes_seeded(1000, &again, &again_bytes);
    let mut rng = TryClosureRng::with_draw_budget(&mut fill, n);
    PrivateKey::new_with_exp(&mut rng, 1024, BoxedUint::from(65537u64))
        .expect("budget == draws succeeds");
    let again = Cell::new(0);
    let again_bytes = Cell::new(0);
    let mut fill = counting_bytes_seeded(1000, &again, &again_bytes);
    let mut rng = TryClosureRng::with_draw_budget(&mut fill, n - 1);
    assert!(PrivateKey::new_with_exp(&mut rng, 1024, BoxedUint::from(65537u64)).is_err());
    println!(
        "unit-check draws={n} seam_calls_at_budget_minus_1={}",
        again.get()
    );
    assert_eq!(again.get(), n - 1);
}

/// M-a: the floor generation (1024, the two worst exponents) timed in this
/// build (run once in debug, once in release).
#[test]
#[ignore = "measurement (plan §6 M-a)"]
fn measure_floor_keygen_time() {
    for (name, e) in [EXPONENTS[2], EXPONENTS[3]] {
        let start = Instant::now();
        let mut raw = RawAlgorithm::from_name(RsaVariant::RsassaPkcs1V15.canonical_name());
        raw.modulus_length = Some(1024);
        raw.public_exponent = Some(e.to_vec());
        raw.hash = Some(Box::new(RawAlgorithm::from_name(
            HashAlgorithm::Sha256.canonical_name(),
        )));
        let alg = normalize(Operation::GenerateKey, raw).expect("normalizes");
        let calls = Cell::new(0);
        let bytes = Cell::new(0);
        let result = generate_key(
            alg,
            true,
            vec![KeyUsage::Sign, KeyUsage::Verify],
            counting_bytes_seeded(7, &calls, &bytes),
        );
        let ms = start.elapsed().as_secs_f64() * 1e3;
        assert!(result.is_ok(), "e = {e:02x?}: {:?}", result.err());
        println!(
            "M-a ml=1024 e={name} seed=7 draws={} ms={ms:.1} profile={}",
            calls.get(),
            if cfg!(debug_assertions) {
                "debug"
            } else {
                "release"
            }
        );
    }
}

/// M-c: a generation whose RNG always fails ends at the first draw.
#[test]
#[ignore = "measurement (plan §6 M-c)"]
fn measure_failed_rng_stops_at_the_first_draw() {
    for (variant, ml, usages) in [
        (RsaVariant::RsassaPkcs1V15, 1024, sv()),
        (RsaVariant::RsassaPkcs1V15, 2048, sv()),
        (RsaVariant::RsassaPkcs1V15, 8192, sv()),
        (RsaVariant::RsaPss, 2048, sv()),
        (RsaVariant::RsaOaep, 2048, ed()),
        (RsaVariant::RsaOaep, 8192, ed()),
    ] {
        let seam_error = AlgorithmError::Operation("entropy unavailable".into());
        let calls = Cell::new(0u64);
        let returned = seam_error.clone();
        let always_fail = |_: &mut [u8]| {
            calls.set(calls.get() + 1);
            Err(returned.clone())
        };
        let start = Instant::now();
        let err = generate_key(
            keygen_alg(variant, ml, HashAlgorithm::Sha256),
            true,
            usages,
            always_fail,
        )
        .expect_err("a failing RNG fails the generation");
        let ms = start.elapsed().as_secs_f64() * 1e3;
        println!(
            "M-c variant={variant:?} ml={ml} draws={} same_error={} ms={ms:.2}",
            calls.get(),
            err == seam_error
        );
        assert_eq!(calls.get(), 1);
        assert_eq!(err, seam_error);
    }
}

fn b64_uint(value: Option<&str>) -> BoxedUint {
    let bytes = URL_SAFE_NO_PAD
        .decode(value.expect("JWK member"))
        .expect("base64url");
    BoxedUint::from_be_slice_vartime(&bytes)
}

/// M-d: the latency of one RSASSA-PKCS1-v1_5 sign (SHA-256, blinded) for a
/// two-prime key built with the half-width policy (`from_components`, the
/// crate's default) and with the wide policy (`from_components_with_wide_primes`,
/// what the elidex import path builds), median of 32 signs; plus the production
/// `ops::sign` on the imported key.
#[test]
#[ignore = "measurement (plan §6 M-d)"]
fn measure_sign_latency_half_vs_wide() {
    const SIGNS: usize = 32;
    for ml in [2048u32, 4096] {
        let (_, private) = {
            let GeneratedKey::Pair { public, private } = generate_key(
                keygen_alg(RsaVariant::RsassaPkcs1V15, ml, HashAlgorithm::Sha256),
                true,
                sv(),
                seeded_fill(0x5A),
            )
            .expect("keygen") else {
                panic!("pair")
            };
            (public, private)
        };
        let jwk = expect_jwk(export_key(KeyFormat::Jwk, &private).expect("jwk export"));
        let (n, e, d) = (
            b64_uint(jwk.n.as_deref()),
            b64_uint(jwk.e.as_deref()),
            b64_uint(jwk.d.as_deref()),
        );
        let primes = vec![b64_uint(jwk.p.as_deref()), b64_uint(jwk.q.as_deref())];
        let half = PrivateKey::from_components(n.clone(), e.clone(), d.clone(), primes.clone())
            .expect("half-width key");
        let wide = PrivateKey::from_components_with_wide_primes(n, e, d, primes).expect("wide key");
        let digest = HashAlgorithm::Sha256.digest(b"measure the sign latency");
        let time = |key: &PrivateKey| {
            let mut millis = Vec::new();
            let mut signature = Vec::new();
            for i in 0..SIGNS {
                let mut fill = seeded_fill(2000 + i as u64);
                let mut rng = TryClosureRng::new(&mut fill);
                let start = Instant::now();
                signature = key
                    .sign_with_rng(&mut rng, Pkcs1v15Sign::new::<Sha256>(), &digest)
                    .expect("sign");
                millis.push(start.elapsed().as_secs_f64() * 1e3);
            }
            (median_f64(&mut millis), signature)
        };
        let (half_ms, half_sig) = time(&half);
        let (wide_ms, wide_sig) = time(&wide);
        assert_eq!(half_sig, wide_sig, "RSASSA is deterministic across widths");
        let mut production = Vec::new();
        for i in 0..SIGNS {
            let start = Instant::now();
            sign(
                sign_alg(RsaVariant::RsassaPkcs1V15, None),
                &private,
                b"measure the sign latency",
                seeded_fill(3000 + i as u64),
            )
            .expect("production sign");
            production.push(start.elapsed().as_secs_f64() * 1e3);
        }
        println!(
            "M-d ml={ml} signs={SIGNS} half_median_ms={half_ms:.3} wide_median_ms={wide_ms:.3} ratio_wide_over_half={:.3} ops_sign_median_ms={:.3}",
            wide_ms / half_ms,
            median_f64(&mut production),
        );
    }
}

/// A big-endian hex string as a `BoxedUint`.
fn uint(hex_str: &str) -> BoxedUint {
    BoxedUint::from_be_slice_vartime(&hex(hex_str))
}

/// M-e (plan §6, PM 1594 condition (3)): the time of `recover_with_budget`
/// (the production budget, release) for keys given as JSON in the file named
/// by `ELIDEX_RSA_MEASURE_KEYS`: `{name: {n, e, d, primes}}`, every value a
/// big-endian hex string (`primes` sorted descending).  `ELIDEX_RSA_MEASURE_ONLY`
/// (comma-separated names) selects keys, `ELIDEX_RSA_MEASURE_RUNS` the
/// number of runs per key (seed `5000 + i`).  Asserts the primes come back.
#[test]
#[ignore = "measurement (plan §6 M-e); needs ELIDEX_RSA_MEASURE_KEYS"]
fn measure_recovery_time() {
    let path = std::env::var("ELIDEX_RSA_MEASURE_KEYS").expect("ELIDEX_RSA_MEASURE_KEYS");
    let only = std::env::var("ELIDEX_RSA_MEASURE_ONLY").ok();
    let runs: u64 = std::env::var("ELIDEX_RSA_MEASURE_RUNS")
        .ok()
        .and_then(|r| r.parse().ok())
        .unwrap_or(8);
    let keys: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(path).expect("keys file"))
            .expect("keys JSON");
    for (name, key) in keys.as_object().expect("object") {
        if only
            .as_deref()
            .is_some_and(|only| !only.split(',').any(|o| o == name))
        {
            continue;
        }
        let field = |k: &str| uint(key[k].as_str().expect("hex field"));
        let (n, e, d) = (field("n"), field("e"), field("d"));
        let expected: Vec<BoxedUint> = key["primes"]
            .as_array()
            .expect("primes")
            .iter()
            .map(|p| uint(p.as_str().expect("hex")))
            .collect();
        let budget = RECOVERY_DRAW_BUDGET;
        let mut millis = Vec::new();
        for i in 0..runs {
            let calls = Cell::new(0);
            let mut fill = counting_seeded(5000 + i, &calls);
            let start = std::time::Instant::now();
            let recovery = recover_with_budget(&n, &e, &d, &mut fill, budget).expect("recovers");
            let ms = start.elapsed().as_secs_f64() * 1e3;
            assert_eq!(recovery.primes.len(), expected.len());
            assert!(recovery.primes.iter().zip(&expected).all(|(a, b)| a == b));
            println!(
                "M-e-run name={name} run={i} ms={ms:.1} draws={} budget={budget} split_trials={:?}",
                calls.get(),
                recovery.split_trials
            );
            millis.push(ms);
        }
        let median = median_f64(&mut millis);
        println!(
            "M-e name={name} n_bits={} primes={} runs={runs} ms_median={median:.1} ms_max={:.1}",
            n.bit_width_vartime(),
            expected.len(),
            millis[millis.len() - 1]
        );
    }
}

/// M-f (plan §6, PM 1700 condition (1) and (2)), keys from `gen_fixtures.py
/// --mf OUT.json` in the file named by `ELIDEX_RSA_MEASURE_MF`.
///
/// (1) The 8192-bit CRT-less JWK with u = u_max = 8 primes of 1024 bits is
/// imported once through `import_key` under a counting seam: wall time, draws
/// (= trials), `t_trial = wall / draws` and the ceiling `960 · t_trial` (the
/// plan wants it ≤ 477 s).  (2) The 16384-bit pkcs8 (version multi, u = 8 primes
/// of 2048 bits) is imported once: a sanity check of the time only.
#[test]
#[ignore = "measurement (plan §6 M-f); needs ELIDEX_RSA_MEASURE_MF"]
fn measure_prime_cap_time() {
    use super::fixtures::{der_null, pkcs8_wrap, rsa_private_key_der, OID_RSA_ENCRYPTION};
    let path = std::env::var("ELIDEX_RSA_MEASURE_MF").expect("ELIDEX_RSA_MEASURE_MF");
    let keys: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(path).expect("keys file"))
            .expect("keys JSON");
    let bytes = |v: &serde_json::Value| hex(v.as_str().expect("hex field"));

    let jwk_key = &keys["jwk8192"];
    let jwk = JsonWebKey {
        kty: Some("RSA".to_string()),
        n: Some(URL_SAFE_NO_PAD.encode(bytes(&jwk_key["n"]))),
        e: Some(URL_SAFE_NO_PAD.encode(bytes(&jwk_key["e"]))),
        d: Some(URL_SAFE_NO_PAD.encode(bytes(&jwk_key["d"]))),
        ..Default::default()
    };
    assert_eq!(bytes(&jwk_key["n"]).len() * 8, 8192);
    let calls = Cell::new(0);
    let start = Instant::now();
    let imported = import_jwk_with(
        RsaVariant::RsassaPkcs1V15,
        jwk,
        counting_seeded(7000, &calls),
    );
    let wall = start.elapsed().as_secs_f64();
    let key = imported.expect("8192-bit u = 8 JWK imports");
    assert_eq!(modulus_length(&key), 8192);
    let draws = calls.get();
    let t_trial = wall / f64::from(u32::try_from(draws).expect("draws fit u32"));
    println!(
        "M-f-1 n_bits=8192 u=8 wall_s={wall:.3} draws={draws} t_trial_s={t_trial:.6} ceiling_960_s={:.1} limit_s=477",
        960.0 * t_trial
    );

    let p8 = &keys["pkcs8_16384"];
    let primes: Vec<Vec<u8>> = p8["primes"]
        .as_array()
        .expect("primes")
        .iter()
        .map(bytes)
        .collect();
    let oth: Vec<[Vec<u8>; 3]> = p8["oth"]
        .as_array()
        .expect("oth")
        .iter()
        .map(|o| [bytes(&o[0]), bytes(&o[1]), bytes(&o[2])])
        .collect();
    assert_eq!(primes.len(), 8);
    let inner = rsa_private_key_der(
        &bytes(&p8["n"]),
        &bytes(&p8["e"]),
        &bytes(&p8["d"]),
        [&primes[0], &primes[1]],
        [&bytes(&p8["dp"]), &bytes(&p8["dq"]), &bytes(&p8["qi"])],
        &oth,
    );
    let der = pkcs8_wrap(OID_RSA_ENCRYPTION, Some(der_null()), &inner);
    let start = Instant::now();
    let imported = import_der(RsaVariant::RsassaPkcs1V15, KeyFormat::Pkcs8, der);
    let wall = start.elapsed().as_secs_f64();
    let key = imported.expect("16384-bit u = 8 pkcs8 imports");
    assert_eq!(modulus_length(&key), 16384);
    println!("M-f-2 n_bits=16384 u=8 pkcs8 wall_s={wall:.3}");
}
