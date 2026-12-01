//! What every engine answers, so callers and tests can use either.
//!
//! Two questions: how the recorded classical bits are distributed, and what each observable's
//! expectation value is in the final state. The exact engine answers exactly; the trajectory
//! engine estimates, with a standard error.

use std::collections::BTreeMap;

use crate::error::Error;
use crate::linalg::PauliProduct;
use crate::noise::Program;

/// How the recorded classical bits are distributed.
#[derive(Clone, Debug, PartialEq)]
pub struct Outcomes {
    /// How many classical bits an outcome has.
    pub num_bits: usize,
    /// Each outcome that occurs, with its probability; bit `b` of the key is classical bit `b`.
    pub probabilities: BTreeMap<u64, f64>,
    /// How many shots the probabilities were estimated from; `None` if they are exact.
    pub shots: Option<usize>,
}

impl Outcomes {
    /// The probability of `outcome`; zero if it never occurs.
    pub fn probability(&self, outcome: u64) -> f64 {
        self.probabilities.get(&outcome).copied().unwrap_or(0.0)
    }

    /// The standard error of [`Outcomes::probability`]: zero if exact. From `N` shots, the count of
    /// an outcome of probability `p` is binomial, with variance `N·p(1 − p)`, so the estimated
    /// probability has standard error `√(p(1 − p)/N)`.
    pub fn standard_error(&self, outcome: u64) -> f64 {
        self.shots.map_or(0.0, |n| {
            let p = self.probability(outcome);
            (p * (1.0 - p) / n as f64).sqrt()
        })
    }

    /// The probability that classical bit `bit` reads `1`.
    pub fn probability_bit_is_one(&self, bit: usize) -> f64 {
        self.probabilities
            .iter()
            .filter(|(&k, _)| (k >> bit) & 1 == 1)
            .map(|(_, &p)| p)
            .sum()
    }

    /// The probabilities as a vector of `2^num_bits` entries, index = outcome.
    pub fn to_vec(&self) -> Vec<f64> {
        let mut v = vec![0.0; 1 << self.num_bits];
        for (&k, &p) in &self.probabilities {
            v[k as usize] = p;
        }
        v
    }
}

/// An expectation value with its standard error.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Estimate {
    /// The value.
    pub value: f64,
    /// Its standard error: zero if exact; from `N` trajectories, the sample standard deviation of
    /// the per-trajectory values over `√N`, or `NaN` for a single trajectory, which says nothing
    /// about the spread.
    pub standard_error: f64,
}

/// An engine that runs a [`Program`].
pub trait Engine {
    /// The distribution of the recorded classical bits, readout errors included.
    fn outcomes(&self, program: &Program) -> Result<Outcomes, Error>;

    /// Each observable's expectation value in the final state, averaged over all measurement
    /// outcomes. Errors if an observable involves a qubit the program does not have.
    fn expectations(
        &self,
        program: &Program,
        observables: &[PauliProduct],
    ) -> Result<Vec<Estimate>, Error>;
}

/// An error if an observable involves a qubit at or above `num_qubits`.
pub(crate) fn check_observables(
    observables: &[PauliProduct],
    num_qubits: usize,
) -> Result<(), Error> {
    for o in observables {
        if let Some(q) = o.highest_qubit().filter(|&q| q >= num_qubits) {
            return Err(Error::QubitOutOfRange {
                qubit: q,
                num_qubits,
            });
        }
    }
    Ok(())
}
