//! Prime-factor recovery from `(n, e, d)`, for a private-key JWK that carries
//! none of the CRT members (WebCrypto §20.9.4 / §22.4.4 jwk step 10, §21.4.4
//! step 9: RFC 7518 §6.3.2 lets a producer omit all of `p` / `q` / `dp` / `dq`
//! / `qi`).  The rsa crate's own recovery (NIST SP 800-56B Rev. 2 Appendix
//! C.2, used when `from_components` gets no primes) handles only two primes
//! with `e > 2^16`, so this module recovers every prime factor for any
//! accepted `e` and any number of primes.
//!
//! **Method** (NIST SP 800-56B Rev. 2 Appendix C.1, generalized by splitting
//! each found factor again with the same `k`).  `k = e·d − 1 = 2^t·r` with `r`
//! odd.  For a factor `m` of `n`, a trial draws a random `g` in `[0, m)`,
//! computes `y = g^r mod m` and squares it `P` times, keeping the last value
//! `x ≠ 1`; `D = gcd(m, x − 1)` with `1 < D < m` is a proper divisor of `m`.
//! A factor with two distinct primes fails one trial with probability ≤ 1/2,
//! so a factor that fails [`LEAF_TRIALS`] consecutive trials is taken as a
//! prime (a leaf): a composite factor of a valid key is mistaken for a prime
//! with probability ≤ 2^−64 per factor.  The leaves, sorted in descending
//! order, go to [`super::components::private_key_from_parts`], whose
//! validation (product = n, distinct, `de ≡ 1 (mod p_i − 1)`) rejects a wrong
//! result.  `T = 64`, the leaf rule, the construction of `g` and the order of
//! the primes are VM-defined.
//!
//! **Constant time.**  Every operation on secret values is a crypto-bigint
//! constant-time operation; what the time reveals is the number of trials of
//! each split and the shape of the split tree (a function of the
//! `v2(p_i − 1)` of the primes and of the random `g`), never the size of a
//! factor: every factor, `g`, `y` and `x` stay at the modulus precision `W`
//! for the whole recovery (never resized down to the factor), and `k` / `r`
//! at `P = W + 64`.
//!
//! **Termination.**  Each factor gets at most [`LEAF_TRIALS`] trials (it
//! splits on a success or becomes a leaf after `T` failures), and a tree with
//! `u` leaves has `2u − 1` nodes, so the draws are structurally bounded by
//! `T·(2u − 1)`.  The adapter's draw budget `B_rec = T·(2·bits(n) − 1)`
//! (`u < bits(n)`) is a backstop that only an implementation error can reach.
//!
//! **Errors** (WebCrypto jwk step 10.3 / RSA-PSS 9.3: a key that is not a
//! valid RFC 3447 private key is a DataError): an out-of-range `d`, an odd
//! `k`, a single leaf, and the exhausted budget are DataError; a failure of the
//! VM `fill_random` seam is returned as the seam's own error (Import Key has no
//! branch for an RNG failure; the seam error is not a property of the key).
//!
//! The single caller is the CRT-less branch of `super::jwk_primes`, after the
//! modulus / exponent caps and `public_key_from_parts` (so `e` is odd,
//! `3 ≤ e ≤ 2^33 − 1` and `e < n`).

use elliptic_curve::bigint::modular::{BoxedMontyForm, BoxedMontyParams};
use elliptic_curve::bigint::{BoxedUint, CtEq, CtLt, CtSelect, Gcd, Integer, NonZero, Odd, Resize};
use elliptic_curve::rand_core::TryRng;

use crate::error::AlgorithmError;
use crate::rng::{RngFailure, TryClosureRng};

use super::components::decode_uint;

/// `T`: consecutive failed trials after which a factor is taken as prime
/// (VM-defined; the misjudgement probability per factor is ≤ 2^−64).
pub(super) const LEAF_TRIALS: u32 = 64;

/// Extra bits of the precision `P` of `k = e·d − 1` over the modulus
/// precision `W`: `e ≤ 2^33 − 1` and `d < n`, so `e·d < 2^(W + 33)` never
/// wraps at `P = W + 64`.
const K_EXTRA_BITS: u32 = 64;

/// Extra random bytes drawn for `g` over the byte length of `n`, so the
/// reduction modulo a factor is biased by at most 2^−64.
const G_EXTRA_BYTES: usize = 8;

/// The recovered primes of `n` (descending, each at the modulus precision of
/// `n`), drawing randomness from `fill_random` through a budgeted
/// [`TryClosureRng`].  `n`, `e`, `d` are at the modulus precision.  See the
/// module docs for the method, the errors and the termination bound.
pub(super) fn recover_prime_factors(
    n: &BoxedUint,
    e: &BoxedUint,
    d: &BoxedUint,
    fill_random: &mut dyn FnMut(&mut [u8]) -> Result<(), AlgorithmError>,
) -> Result<Vec<BoxedUint>, AlgorithmError> {
    let budget = recovery_draw_budget(n.bit_width_vartime());
    recover_with_budget(n, e, d, fill_random, budget).map(|recovery| recovery.primes)
}

/// `B_rec = T·(2·bits(n) − 1)`.
fn recovery_draw_budget(n_bits: u32) -> u64 {
    u64::from(LEAF_TRIALS) * (2 * u64::from(n_bits.max(1)) - 1)
}

/// A finished recovery: the primes and, for the schedule tests, the number of
/// trials each successful split took (in the order the splits happened).
struct Recovery {
    primes: Vec<BoxedUint>,
    #[cfg_attr(not(test), allow(dead_code))]
    split_trials: Vec<u32>,
}

/// The DataError of jwk step 10.3 for every recovery failure that is a
/// property of the key.
fn not_a_valid_key() -> AlgorithmError {
    AlgorithmError::Data(
        "JWK RSA private key is not a valid RSA private key (its prime factors cannot be recovered from n, e and d)"
            .to_string(),
    )
}

/// The recovery with an explicit draw budget (the budget tests call this; the
/// production entry is [`recover_prime_factors`]).
// n / e / d / g / k / r / t / m / x / y are the RFC 3447 / Miller–Rabin names of the
// method (module docs), kept as the spec's single letters.
#[allow(clippy::many_single_char_names)]
fn recover_with_budget(
    n: &BoxedUint,
    e: &BoxedUint,
    d: &BoxedUint,
    fill_random: &mut dyn FnMut(&mut [u8]) -> Result<(), AlgorithmError>,
    budget: u64,
) -> Result<Recovery, AlgorithmError> {
    let w = n.bits_precision();
    let one_w = BoxedUint::one_with_precision(w);

    // Step 1: 1 ≤ d < n, compared in constant time; only the rejection is
    // opened.
    if (d.is_zero() | !d.ct_lt(n)).to_bool() {
        return Err(not_a_valid_key());
    }

    // Step 2: k = e·d − 1 at P = W + 64 (no wrap, see `K_EXTRA_BITS`).  With
    // e ≥ 3 and d ≥ 1, k ≥ 2; an odd k (or a zero one) cannot come from a
    // valid key (the even λ(n) divides k).  t < P because k ≠ 0, so `shr`
    // stays in range.
    let p_bits = w + K_EXTRA_BITS;
    let k = d
        .resize(p_bits)
        .checked_mul(e)
        .into_option()
        .ok_or_else(not_a_valid_key)?
        .wrapping_sub(BoxedUint::one());
    if (k.is_odd() | k.is_zero()).to_bool() {
        return Err(not_a_valid_key());
    }
    let t = k.trailing_zeros();
    let r = k.shr(t);

    let n_bytes = n.bit_width_vartime().div_ceil(8) as usize;
    let g_len = n_bytes + G_EXTRA_BYTES;
    let mut g_buf = vec![0u8; g_len];

    let mut rng = TryClosureRng::with_draw_budget(fill_random, budget);
    let mut pending = vec![n.clone()];
    let mut leaves: Vec<BoxedUint> = Vec::new();
    let mut split_trials = Vec::new();

    while let Some(m) = pending.pop() {
        let m_odd = Odd::new(m.clone())
            .into_option()
            .ok_or_else(not_a_valid_key)?;
        let m_nz = m_odd.as_nz_ref();
        let params = BoxedMontyParams::new(m_odd.clone());
        let one_m = BoxedMontyForm::one(&params);
        let mut split = None;
        for trial in 1..=LEAF_TRIALS {
            // One draw per trial.
            if rng.try_fill_bytes(&mut g_buf).is_err() {
                return Err(match rng.take_error() {
                    Some(RngFailure::Seam(e)) => e,
                    Some(RngFailure::DrawBudgetExhausted) | None => not_a_valid_key(),
                });
            }
            // g is drawn at its own width; the remainder is brought to W for
            // `BoxedMontyForm::new` (R22: its precision check is debug-only).
            let g = decode_uint(&g_buf, g_len)
                .map_err(|()| not_a_valid_key())?
                .rem(m_nz)
                .resize(w);
            debug_assert_eq!(g.bits_precision(), w);
            let mut y = BoxedMontyForm::new(g, &params).pow_bounded_exp(&r, p_bits);
            // x = the last value of y, g^(2r), …, g^(2^P r) that is ≠ 1.
            let mut x = one_m.clone();
            for _ in 0..=p_bits {
                x = BoxedMontyForm::ct_select(&x, &y, !y.ct_eq(&one_m));
                y = y.square();
            }
            let x_minus_one = (&x - &one_m).retrieve();
            let divisor = m_odd.gcd(&x_minus_one);
            let divisor = divisor.get();
            let proper = !divisor.ct_eq(&one_w) & !divisor.ct_eq(&m);
            if proper.to_bool() {
                split = Some((divisor, trial));
                break;
            }
        }
        match split {
            Some((divisor, trials)) => {
                split_trials.push(trials);
                let divisor_nz = NonZero::new(divisor.clone())
                    .into_option()
                    .ok_or_else(not_a_valid_key)?;
                let quotient = m.div_rem(&divisor_nz).0;
                pending.push(divisor);
                pending.push(quotient);
            }
            None => leaves.push(m),
        }
    }

    if leaves.len() < 2 {
        return Err(not_a_valid_key());
    }
    sort_descending(&mut leaves);
    Ok(Recovery {
        primes: leaves,
        split_trials,
    })
}

/// Sort in descending order with a compare-exchange network whose shape
/// depends only on the number of values (bubble sort; each exchange is a
/// constant-time conditional swap).
fn sort_descending(values: &mut [BoxedUint]) {
    let len = values.len();
    for i in 0..len {
        for j in 0..len.saturating_sub(i + 1) {
            let (lo, hi) = values.split_at_mut(j + 1);
            let (a, b) = (&mut lo[j], &mut hi[0]);
            let swap = a.ct_lt(b);
            BoxedUint::ct_swap(a, b, swap);
        }
    }
}

#[cfg(test)]
mod tests {
    //! T-recover-schedule and the budget half of T-recover-errors (the
    //! budgeted inner function is private to this module).

    use super::*;

    /// A small key: `(n, e, d)` as big-endian hex, with `u` primes.
    struct Fixture {
        n: &'static str,
        e: &'static str,
        d: &'static str,
        u: usize,
    }

    /// Two 256-bit primes with `e = 3` (generated with a seeded Miller–Rabin
    /// search; `p − 1`, `q − 1` coprime to 3; `d = e⁻¹ mod lcm(p − 1, q − 1)`).
    const RECOVER_2P_E3: Fixture = Fixture {
        n: "5fc094a97efbbc0ec9c15893c9aa7e73f6ab9002a2fd5ff1a113bec721bd50a9d322356036110d6cb520163213e633003e8701707e43fa3aa1ce4e5157cf5909",
        e: "03",
        d: "0ff56e1c3fd49f57cc4ae418a19c6a68a91c9800707f8ffd9ad89fcbdaf4e2c6c44fa7a91c3e066aeb2bfe2ca5c9be2ac51f29b94225edf8cb5c4daf20a3e059",
        u: 2,
    };

    /// Three 192-bit primes with `e = 65537` (same generation).
    const RECOVER_3P: Fixture = Fixture {
        n: "3e4f8c9e028f5a533b741cc73e84aa17fc42c89e05dc26be8bd13fa6fdc66a26527ea388b30e90746b79ba6232ca6757cff3827aa5199ef44690d63f73a38200e9fb47d5c1eef233",
        e: "010001",
        d: "05f953fab9359bbc139ce5fe6f3ec25d02d5374d39341a6db86cd2a9fe1cffe7e28d6a6bce425753a794ab11b42ae357ff6bb2641f922cb869b7c228da63a5a02976236b36453f41",
        u: 3,
    };

    fn hex(s: &str) -> Vec<u8> {
        (0..s.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&s[i..i + 2], 16).expect("hex digit"))
            .collect()
    }

    /// Through `decode_uint`, the decode path's one constructor.
    fn uint(hex_str: &str) -> BoxedUint {
        decode_uint(&hex(hex_str), usize::MAX).expect("fixture decodes")
    }

    fn parts(f: &Fixture) -> (BoxedUint, BoxedUint, BoxedUint) {
        (uint(f.n), uint(f.e), uint(f.d))
    }

    /// A deterministic fill (splitmix64 keyed by `seed`).
    fn seeded_fill(seed: u64) -> impl FnMut(&mut [u8]) -> Result<(), AlgorithmError> {
        let mut state = seed;
        move |buf| {
            for byte in buf.iter_mut() {
                state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
                let mut z = state;
                z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
                z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
                *byte = (z ^ (z >> 31)).to_le_bytes()[3];
            }
            Ok(())
        }
    }

    /// A seeded seam that counts its calls.
    fn counting_seed(
        seed: u64,
        calls: &std::cell::Cell<u64>,
    ) -> impl FnMut(&mut [u8]) -> Result<(), AlgorithmError> + '_ {
        let mut fill = seeded_fill(seed);
        move |buf| {
            calls.set(calls.get() + 1);
            fill(buf)
        }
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
            let budget = recovery_draw_budget(n.bit_width_vartime());
            let mut millis = Vec::new();
            for i in 0..runs {
                let calls = std::cell::Cell::new(0);
                let mut fill = counting_seed(5000 + i, &calls);
                let start = std::time::Instant::now();
                let recovery =
                    recover_with_budget(&n, &e, &d, &mut fill, budget).expect("recovers");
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
            millis.sort_by(f64::total_cmp);
            let mid = millis.len() / 2;
            let median = if millis.len() % 2 == 1 {
                millis[mid]
            } else {
                f64::midpoint(millis[mid - 1], millis[mid])
            };
            println!(
                "M-e name={name} n_bits={} primes={} runs={runs} ms_median={median:.1} ms_max={:.1}",
                n.bit_width_vartime(),
                expected.len(),
                millis[millis.len() - 1]
            );
        }
    }

    #[test]
    fn schedule_stops_each_split_at_its_first_success() {
        // T-recover-schedule (a), u = 2 and u = 3.
        for f in [&RECOVER_2P_E3, &RECOVER_3P] {
            let u = f.u;
            let (n, e, d) = parts(f);
            let calls = std::cell::Cell::new(0);
            let mut fill = counting_seed(7, &calls);
            let recovery = recover_with_budget(&n, &e, &d, &mut fill, u64::MAX).expect("recovers");
            assert_eq!(recovery.primes.len(), u);
            assert_eq!(recovery.split_trials.len(), u - 1, "u - 1 splits");
            let splits: u64 = recovery.split_trials.iter().map(|&t| u64::from(t)).sum();
            let expected = splits + u as u64 * u64::from(LEAF_TRIALS);
            assert_eq!(calls.get(), expected, "draws = Σ split trials + u·T");
            assert!(calls.get() <= recovery_draw_budget(n.bit_width_vartime()));
            // Each split stopped at its first success: a split's count is ≤ T
            // (a T-th failure would have made it a leaf).
            assert!(recovery
                .split_trials
                .iter()
                .all(|&t| (1..=LEAF_TRIALS).contains(&t)));
        }
    }

    #[test]
    fn a_failed_trial_does_not_make_a_leaf() {
        // T-recover-schedule (b): the first draw gives g = 1 (y = x = 1 → D = m,
        // a failure); the root still splits on a later trial and the recovery
        // succeeds.
        let (n, e, d) = parts(&RECOVER_2P_E3);
        let mut first = true;
        let mut seeded = seeded_fill(11);
        let mut fill = |buf: &mut [u8]| {
            if first {
                first = false;
                buf.fill(0);
                *buf.last_mut().expect("non-empty") = 1;
                Ok(())
            } else {
                seeded(buf)
            }
        };
        let recovery = recover_with_budget(&n, &e, &d, &mut fill, u64::MAX).expect("recovers");
        assert_eq!(recovery.primes.len(), 2);
        assert!(
            recovery.split_trials[0] >= 2,
            "the root split took ≥ 2 trials"
        );
    }

    #[test]
    fn exhausted_budget_is_data_error() {
        // T-recover-errors: budget 1 → DataError (not the budget's
        // OperationError, not a panic).
        let (n, e, d) = parts(&RECOVER_2P_E3);
        let calls = std::cell::Cell::new(0);
        let mut fill = counting_seed(3, &calls);
        let err = recover_with_budget(&n, &e, &d, &mut fill, 1)
            .err()
            .expect("budget 1 cannot finish");
        assert!(matches!(err, AlgorithmError::Data(_)), "{err:?}");
        assert_eq!(
            calls.get(),
            1,
            "the seam is called for the one budgeted draw only"
        );
    }
}
