//! Readout error: a measurement that records the wrong value.
//!
//! The qubit collapses to its true outcome as usual (the Born rule, in the engines); then the
//! recorded bit is wrong with a probability that depends on that outcome. Reading a `1` usually
//! fails more often than reading a `0`, because an excited qubit can decay during the
//! measurement, so the two probabilities are separate.
//!
//! The error acts on the record, not the state, so it is classical: on a distribution `t` over the
//! true values of one bit, the recorded distribution is `M·t` with
//!
//! ```text
//! M = [[1 − f₀,  f₁    ],     column = true value, row = recorded value,
//!      [f₀,      1 − f₁]]     f₀ = P(read 1 | was 0),  f₁ = P(read 0 | was 1).
//! ```
//!
//! Each column adds up to one. `M`'s determinant is `(1 − f₀)(1 − f₁) − f₀f₁ = 1 − f₀ − f₁`, so
//!
//! ```text
//! M⁻¹ = [[1 − f₁, −f₁], [−f₀, 1 − f₀]] / (1 − f₀ − f₁)
//! ```
//!
//! which [`unscramble`] applies to estimate the true distribution from a recorded one. It fails
//! when `f₀ + f₁ = 1`: the recorded bit is then independent of the true one.

use crate::constants::PROBABILITY_TOLERANCE;
use crate::error::{within, Error};

/// One qubit's readout error. See the module documentation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ReadoutError {
    /// `P(read 1 | was 0)`.
    flip_from_0: f64,
    /// `P(read 0 | was 1)`.
    flip_from_1: f64,
}

impl ReadoutError {
    /// A readout that reads a true `0` as `1` with probability `flip_from_0`, and a true `1` as `0`
    /// with probability `flip_from_1`. Errors unless both are within `[0, 1]`.
    pub fn new(flip_from_0: f64, flip_from_1: f64) -> Result<ReadoutError, Error> {
        Ok(ReadoutError {
            flip_from_0: within("flip_from_0", flip_from_0, 0.0, 1.0)?,
            flip_from_1: within("flip_from_1", flip_from_1, 0.0, 1.0)?,
        })
    }

    /// A readout that never errs.
    pub fn perfect() -> ReadoutError {
        ReadoutError {
            flip_from_0: 0.0,
            flip_from_1: 0.0,
        }
    }

    /// The probability of recording the wrong value when the true value is `truth`.
    pub fn flip(&self, truth: bool) -> f64 {
        if truth {
            self.flip_from_1
        } else {
            self.flip_from_0
        }
    }

    /// The recorded value, given the true one and a uniform draw `u` from `[0, 1)`: wrong when `u`
    /// falls below the flip probability.
    pub fn record(&self, truth: bool, u: f64) -> bool {
        truth ^ (u < self.flip(truth))
    }
}

/// Apply each classical bit's readout error to a distribution of the true values: `true_values[k]`
/// is the probability of outcome `k` (bit `b` of `k` is classical bit `b`), `errors[b]` is bit
/// `b`'s readout error or `None` for a perfect one. Returns the distribution of recorded values.
pub fn scramble(true_values: &[f64], errors: &[Option<ReadoutError>]) -> Vec<f64> {
    let mut values = true_values.to_vec();
    for (bit, error) in errors.iter().enumerate() {
        if let Some(e) = error {
            let (f0, f1) = (e.flip_from_0, e.flip_from_1);
            each_pair(&mut values, bit, [[1.0 - f0, f1], [f0, 1.0 - f1]]);
        }
    }
    values
}

/// Estimate the true distribution from a recorded one: the inverse of [`scramble`]. With a
/// recorded distribution from finitely many shots the estimate can have small negative entries;
/// they are kept, not clipped, so the estimate is not biased. Errors if a bit's readout carries no
/// information (`f₀ + f₁ = 1` within `PROBABILITY_TOLERANCE`).
pub fn unscramble(recorded: &[f64], errors: &[Option<ReadoutError>]) -> Result<Vec<f64>, Error> {
    let mut values = recorded.to_vec();
    for (bit, error) in errors.iter().enumerate() {
        if let Some(e) = error {
            let (f0, f1) = (e.flip_from_0, e.flip_from_1);
            let det = 1.0 - f0 - f1;
            if det.abs() <= PROBABILITY_TOLERANCE {
                return Err(Error::OutOfRange {
                    name: "1 − flip_from_0 − flip_from_1",
                    value: det,
                    min: PROBABILITY_TOLERANCE,
                    max: 1.0,
                });
            }
            each_pair(
                &mut values,
                bit,
                [[(1.0 - f1) / det, -f1 / det], [-f0 / det, (1.0 - f0) / det]],
            );
        }
    }
    Ok(values)
}

/// Replace each pair `(v₀, v₁)` of entries whose indices differ only in `bit` by `m·(v₀, v₁)`.
fn each_pair(values: &mut [f64], bit: usize, m: [[f64; 2]; 2]) {
    let mask = 1usize << bit;
    for i in (0..values.len()).filter(|i| i & mask == 0) {
        let j = i | mask;
        if j < values.len() {
            let (v0, v1) = (values[i], values[j]);
            values[i] = m[0][0] * v0 + m[0][1] * v1;
            values[j] = m[1][0] * v0 + m[1][1] * v1;
        }
    }
}

#[cfg(test)]
#[path = "../../tst/noise/readout_tests.rs"]
mod tests;
