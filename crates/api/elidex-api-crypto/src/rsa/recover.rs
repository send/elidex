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
//! `T·(2u − 1)`, and the count of factors is capped (a split that would take it
//! past [`MAX_RSA_PRIME_COUNT`] is NotSupported, checked right after the split
//! succeeds), so the draws are ≤ `T·(2·MAX_RSA_PRIME_COUNT − 1)` whatever the
//! input.  The adapter's draw budget [`RECOVERY_DRAW_BUDGET`] is that same value,
//! a backstop that only an implementation error can reach.
//!
//! **Errors.**  A key that is not a valid RFC 3447 private key is a DataError
//! (WebCrypto jwk step 10.3 / RSA-PSS 9.3): an out-of-range `d`, an odd `k` and
//! a single leaf.  Two mappings are VM-defined, not the step's: the exhausted
//! draw budget is also a DataError (a backstop only an implementation error
//! reaches; it is not a property of the key, so jwk step 10.3 does not
//! describe it), and a failure of the VM `fill_random` seam is returned as the
//! seam's own error, an OperationError (Import Key has no branch for an RNG
//! failure; the seam error is not a property of the key).
//!
//! The single caller is the CRT-less branch of `super::jwk_primes`, after the
//! modulus / exponent caps and `public_key_from_parts` (so `e` is odd,
//! `3 ≤ e ≤ 2^33 − 1` and `e < n`).

use crypto_bigint::modular::{BoxedMontyForm, BoxedMontyParams};
use crypto_bigint::{BoxedUint, CtEq, CtLt, CtSelect, Gcd, Integer, NonZero, Odd, Resize};
use rand_core::TryRng;

use crate::error::AlgorithmError;
use crate::rng::{RngFailure, TryClosureRng};

use super::components::{
    component_octets, decode_uint, exceeds_max_prime_count, MAX_RSA_PRIME_COUNT,
};
use super::{decode_error, DecodeError};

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
/// [`TryClosureRng`].  `n`, `e`, `d` are decoded at their own widths (`d` and `e` no
/// wider than `n`); the recovery runs at the precision of `n`.  See the
/// module docs for the method, the errors and the termination bound.
pub(super) fn recover_prime_factors(
    n: &BoxedUint,
    e: &BoxedUint,
    d: &BoxedUint,
    fill_random: &mut dyn FnMut(&mut [u8]) -> Result<(), AlgorithmError>,
) -> Result<Vec<BoxedUint>, AlgorithmError> {
    recover_with_budget(n, e, d, fill_random, RECOVERY_DRAW_BUDGET).map(|recovery| recovery.primes)
}

/// `B_rec = T·(2·u_max − 1)` = 960: the structural bound of the draws (at most
/// `2·u_max − 1` tree nodes, `T` trials each), so only an implementation error
/// reaches it.
pub(crate) const RECOVERY_DRAW_BUDGET: u64 =
    LEAF_TRIALS as u64 * (2 * MAX_RSA_PRIME_COUNT as u64 - 1);

/// A finished recovery: the primes and, for the schedule tests, the number of
/// trials each successful split took (in the order the splits happened).
pub(crate) struct Recovery {
    pub(crate) primes: Vec<BoxedUint>,
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) split_trials: Vec<u32>,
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
// g / k / r / t / x / y are the factoring method's own names (the module docs'
// NIST SP 800-56B Rev. 2 Appendix C.1 method; its text was not checked against
// this code), and n / e / d are RFC 3447's; all kept as single letters.
#[allow(clippy::many_single_char_names)]
pub(crate) fn recover_with_budget(
    n: &BoxedUint,
    e: &BoxedUint,
    d: &BoxedUint,
    fill_random: &mut dyn FnMut(&mut [u8]) -> Result<(), AlgorithmError>,
    budget: u64,
) -> Result<Recovery, AlgorithmError> {
    let w = n.bits_precision();
    let one_w = BoxedUint::one_with_precision(w);

    // VM-defined step 1 (plan D10): 1 ≤ d < n, compared in constant time; only the rejection is
    // opened.
    if (d.is_zero() | !d.ct_lt(n)).to_bool() {
        return Err(not_a_valid_key());
    }

    // VM-defined step 2 (plan D10): k = e·d − 1 at P = W + 64 (no wrap, see `K_EXTRA_BITS`).  With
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

    let n_bytes = component_octets(n);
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
                // The factor count after this split (leaves + pending + the two
                // halves) is capped before any further arithmetic: a key with
                // more than u_max primes stops at the split after u_max − 1 successes (the
                // u_max-th successful split).
                if exceeds_max_prime_count(leaves.len() + pending.len() + 2) {
                    return Err(decode_error(DecodeError::TooManyPrimes, ""));
                }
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
    use crate::tests::rsa::{counting_seeded, hex, seeded_fill};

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

    /// Through `decode_uint`, the decode path's one constructor.
    fn uint(hex_str: &str) -> BoxedUint {
        decode_uint(&hex(hex_str), usize::MAX).expect("fixture decodes")
    }

    fn parts(f: &Fixture) -> (BoxedUint, BoxedUint, BoxedUint) {
        (uint(f.n), uint(f.e), uint(f.d))
    }

    #[test]
    fn schedule_stops_each_split_at_its_first_success() {
        // T-recover-schedule (a), u = 2 and u = 3.
        for f in [&RECOVER_2P_E3, &RECOVER_3P] {
            let u = f.u;
            let (n, e, d) = parts(f);
            let calls = std::cell::Cell::new(0);
            let mut fill = counting_seeded(7, &calls);
            let recovery = recover_with_budget(&n, &e, &d, &mut fill, u64::MAX).expect("recovers");
            assert_eq!(recovery.primes.len(), u);
            assert_eq!(recovery.split_trials.len(), u - 1, "u - 1 splits");
            let splits: u64 = recovery.split_trials.iter().map(|&t| u64::from(t)).sum();
            let expected = splits + u as u64 * u64::from(LEAF_TRIALS);
            assert_eq!(calls.get(), expected, "draws = Σ split trials + u·T");
            assert!(calls.get() <= RECOVERY_DRAW_BUDGET);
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
        let mut fill = counting_seeded(3, &calls);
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
