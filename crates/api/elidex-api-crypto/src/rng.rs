//! The VM entropy-seam adapter shared by the asymmetric algorithms.
//!
//! Elliptic-curve key generation (`ec::generate` ->
//! `NonZeroScalar::try_generate_from_rng`), RSA key generation
//! (`rsa::generate` -> `PrivateKey::new_with_exp`), RSA signing (the blinding
//! and the PSS salt drawn by `sign_with_rng`) and the CRT-less JWK prime-factor
//! recovery (`rsa::recover`) all draw their randomness through the RustCrypto
//! `rand_core` 0.10 fallible traits.  Rather than each backend reaching for a
//! separate `getrandom` path, one thin adapter, [`TryClosureRng`], wraps the
//! VM's single fallible `fill_random` closure (which ultimately calls the OS
//! CSPRNG), so every random byte flows through the one VM entropy seam while
//! the curve / RSA crates still perform their own vetted sampling.
//!
//! The traits are fallible, so a seam failure is returned to the consumer,
//! which stops (the RSA crate surfaces it as `rsa::Error::Rng`; the caller
//! reads the original error back with [`TryClosureRng::take_error`]).  No
//! operation runs on substitute bytes.
//!
//! **Draw budget.**  [`TryClosureRng::with_draw_budget`] bounds the number of
//! draws: a draw past the budget fails without calling the seam.  The RSA key
//! generator's prime search and the prime-factor recovery loop until a random
//! candidate succeeds, so the budget is what makes them terminate on every
//! input (the failed draw ends the consumer's loop through its error return).
//! EC and RSA signing use the unbudgeted [`TryClosureRng::new`]: their draw
//! counts are fixed by the algorithm.

use crate::error::AlgorithmError;

/// The one message of the exhausted-budget event (the adapter's own error and
/// the [`RngFailure::DrawBudgetExhausted`] mapping of the callers).
pub(crate) const DRAW_BUDGET_EXHAUSTED: &str = "the random-draw budget is exhausted";

/// Why a [`TryClosureRng`] draw failed (the first failure, read back with
/// [`TryClosureRng::take_error`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum RngFailure {
    /// The VM `fill_random` seam returned this error.
    Seam(AlgorithmError),
    /// The draw budget of [`TryClosureRng::with_draw_budget`] was exhausted.
    DrawBudgetExhausted,
}

/// A fallible `rand_core` 0.10 RNG over the VM's `fill_random` closure.  A
/// closure failure is returned as-is (no latch, no substitute stream), so an
/// EC caller's `?` propagates the original error; the first failure is also
/// kept for [`Self::take_error`], for consumers (the RSA crate) that flatten
/// the RNG error into their own error type.
pub(crate) struct TryClosureRng<'a> {
    fill: &'a mut dyn FnMut(&mut [u8]) -> Result<(), AlgorithmError>,
    /// The maximum number of draws, if budgeted.
    budget: Option<u64>,
    /// Draws attempted so far (each `try_fill_bytes` / `try_next_u32` /
    /// `try_next_u64` call is one draw).
    draws: u64,
    /// The first failure, for [`Self::take_error`].
    failure: Option<RngFailure>,
}

impl<'a> TryClosureRng<'a> {
    /// An unbudgeted adapter (EC key generation, RSA signing).
    pub(crate) fn new(fill: &'a mut dyn FnMut(&mut [u8]) -> Result<(), AlgorithmError>) -> Self {
        Self {
            fill,
            budget: None,
            draws: 0,
            failure: None,
        }
    }

    /// An adapter that allows at most `budget` draws: draw `budget + 1` fails
    /// with [`RngFailure::DrawBudgetExhausted`] without calling the seam.
    pub(crate) fn with_draw_budget(
        fill: &'a mut dyn FnMut(&mut [u8]) -> Result<(), AlgorithmError>,
        budget: u64,
    ) -> Self {
        Self {
            budget: Some(budget),
            ..Self::new(fill)
        }
    }

    /// The first draw failure, if any (taken, so a second call returns `None`).
    pub(crate) fn take_error(&mut self) -> Option<RngFailure> {
        self.failure.take()
    }

    /// One draw: count it, enforce the budget, then call the seam.
    fn draw(&mut self, dst: &mut [u8]) -> Result<(), AlgorithmError> {
        self.draws = self.draws.saturating_add(1);
        if self.budget.is_some_and(|budget| self.draws > budget) {
            self.failure.get_or_insert(RngFailure::DrawBudgetExhausted);
            return Err(AlgorithmError::Operation(DRAW_BUDGET_EXHAUSTED.to_string()));
        }
        (self.fill)(dst).inspect_err(|e| {
            self.failure
                .get_or_insert_with(|| RngFailure::Seam(e.clone()));
        })
    }
}

/// `rand_core` 0.10 `TryRng` / `TryCryptoRng` only.  The infallible `Rng` /
/// `CryptoRng` are blanket-implemented by `rand_core` solely for
/// `Error = Infallible`, so they do **not** follow here: consumers must use
/// the `try_*` entry points (e.g. `try_generate_from_rng`, `sign_with_rng`).
impl rand_core::TryRng for TryClosureRng<'_> {
    type Error = AlgorithmError;

    fn try_next_u32(&mut self) -> Result<u32, Self::Error> {
        rand_core::utils::next_word_via_fill(self)
    }

    fn try_next_u64(&mut self) -> Result<u64, Self::Error> {
        rand_core::utils::next_word_via_fill(self)
    }

    fn try_fill_bytes(&mut self, dst: &mut [u8]) -> Result<(), Self::Error> {
        self.draw(dst)
    }
}

impl rand_core::TryCryptoRng for TryClosureRng<'_> {}
