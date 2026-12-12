//! A pure state of `n` qubits: `2ⁿ` complex amplitudes, kept normalised.
//!
//! # Measurement: the Born rule
//!
//! Measuring qubit `q` gives `1` with probability `P(1) = Σ |ψ(k)|²` over the indices `k` with bit
//! `q` set, and `0` with the rest (Born, "Zur Quantenmechanik der Stoßvorgänge", *Zeitschrift für
//! Physik* 37, 863–867 (1926), doi:10.1007/BF01397477). Afterwards the state is the part consistent
//! with the outcome, renormalised: the amplitudes of the other outcome are set to zero and the rest
//! divided by `√P(outcome)`.
//!
//! # Random choices are passed in
//!
//! The operations that involve chance take a uniform draw `u` from `[0, 1)` as an argument instead
//! of owning a random generator. The trajectory engine then decides exactly which draw feeds which
//! choice, and a test can force an outcome.

use crate::engine::constants::MAX_STATE_QUBITS;
use crate::engine::kernel::{self, fixed_block_sum};
use crate::error::Error;
use crate::linalg::{Complex, Matrix, PauliProduct, ONE, ZERO};

/// A normalised pure state.
#[derive(Clone, Debug, PartialEq)]
pub struct State {
    num_qubits: usize,
    amplitudes: Vec<Complex>,
}

impl State {
    /// `|0…0⟩` on `num_qubits` qubits. Errors beyond `MAX_STATE_QUBITS`.
    pub fn new(num_qubits: usize) -> Result<State, Error> {
        check_size(num_qubits)?;
        let mut amplitudes = vec![ZERO; 1 << num_qubits];
        amplitudes[0] = ONE;
        Ok(State {
            num_qubits,
            amplitudes,
        })
    }

    /// The state with these amplitudes, normalised. Errors if their number is not a power of two
    /// (or exceeds the limit), one is not finite, or all are zero.
    pub fn from_amplitudes(mut amplitudes: Vec<Complex>) -> Result<State, Error> {
        let len = amplitudes.len();
        if !len.is_power_of_two() {
            return Err(Error::WrongSize {
                expected: len.next_power_of_two(),
                given: len,
            });
        }
        let num_qubits = len.trailing_zeros() as usize;
        check_size(num_qubits)?;
        if amplitudes
            .iter()
            .any(|z| !z.re.is_finite() || !z.im.is_finite())
        {
            return Err(Error::NotFinite("amplitude"));
        }
        let norm = amplitudes.iter().map(|z| z.norm_sqr()).sum::<f64>().sqrt();
        if norm == 0.0 {
            return Err(Error::OutOfRange {
                name: "norm",
                value: 0.0,
                min: f64::MIN_POSITIVE,
                max: f64::INFINITY,
            });
        }
        kernel::scale(&mut amplitudes, 1.0 / norm);
        Ok(State {
            num_qubits,
            amplitudes,
        })
    }

    /// The number of qubits.
    pub fn num_qubits(&self) -> usize {
        self.num_qubits
    }

    /// The amplitudes, qubit 0 the least significant bit of the index.
    pub fn amplitudes(&self) -> &[Complex] {
        &self.amplitudes
    }

    /// Apply a unitary, 2×2 on one qubit or 4×4 on two.
    pub fn apply(&mut self, matrix: &Matrix, qubits: &[usize]) {
        kernel::apply(&mut self.amplitudes, qubits, matrix);
    }

    /// `Σ |ψ(k)|²`: one, up to rounding.
    pub fn norm_squared(&self) -> f64 {
        fixed_block_sum(
            self.amplitudes.len(),
            0.0,
            |a, b| a + b,
            |k| self.amplitudes[k].norm_sqr(),
        )
    }

    /// The probability that measuring `qubit` gives `1`.
    pub fn probability_of_one(&self, qubit: usize) -> f64 {
        kernel::local_state(&self.amplitudes, &[qubit]).at(1, 1).re
    }

    /// The probability of each basis state.
    pub fn probabilities(&self) -> Vec<f64> {
        self.amplitudes.iter().map(|z| z.norm_sqr()).collect()
    }

    /// The expectation `⟨ψ|P|ψ⟩` of a Pauli product. `P|k⟩ = factor(k)·|k ⊕ flips⟩`
    /// ([`crate::linalg::pauli`]), so `⟨ψ|P|ψ⟩ = Σ_k ψ(k ⊕ flips)*·factor(k)·ψ(k)`: one pass, no
    /// copy. `P` is Hermitian, so the value is real.
    pub fn expectation(&self, observable: &PauliProduct) -> f64 {
        let flips = observable.flips();
        let v = &self.amplitudes;
        fixed_block_sum(
            v.len(),
            0.0,
            |a, b| a + b,
            |k| (v[k ^ flips].conj() * observable.factor(k) * v[k]).re,
        )
    }

    /// Measure `qubit` by the Born rule (module documentation), given a uniform draw `u`: the
    /// outcome is `1` when `u` is below its probability.
    pub fn measure(&mut self, qubit: usize, u: f64) -> bool {
        let p1 = self.probability_of_one(qubit);
        let outcome = u < p1;
        // Keeping one outcome's amplitudes, divided by `√P(outcome)`, and zeroing the other's is
        // the 2×2 matrix `diag(s, 0)` or `diag(0, s)` on the qubit, so the kernel does it in one
        // pass, on every core for a large state.
        let s = Complex::new(1.0 / (if outcome { p1 } else { 1.0 - p1 }).sqrt(), 0.0);
        let keep = if outcome { [ZERO, s] } else { [s, ZERO] };
        kernel::apply_one(&mut self.amplitudes, qubit, &Matrix::diagonal(&keep));
        outcome
    }

    /// Return `qubit` to `|0⟩`, given a uniform draw `u`: measure it, and flip it if it read `1`.
    pub fn reset(&mut self, qubit: usize, u: f64) {
        if self.measure(qubit, u) {
            self.apply(&crate::linalg::Pauli::X.matrix(), &[qubit]);
        }
    }

    /// Apply one of a channel's operators, chosen with probability `‖Kₖψ‖²`, given a uniform draw
    /// `u`, then renormalise; returns the index chosen. Averaged over the choice, this is the
    /// channel's action ([`crate::noise::channel`]).
    ///
    /// The probabilities need no copy of the state: `‖Kₖψ‖² = ⟨ψ|Kₖ†Kₖ|ψ⟩ = Tr(Kₖ†Kₖ·σ)`, with `σ` the
    /// state of the target qubits alone ([`kernel::local_state`]), found in one pass.
    pub fn apply_one_of(&mut self, operators: &[Matrix], qubits: &[usize], u: f64) -> usize {
        let sigma = kernel::local_state(&self.amplitudes, qubits);
        let probability = |k: &Matrix| trace_of_product(&(&k.adjoint() * k), &sigma);
        let mut total = 0.0;
        let mut choice = None;
        let mut last_possible = 0;
        for (index, k) in operators.iter().enumerate() {
            let p = probability(k);
            if p > 0.0 {
                last_possible = index;
            }
            total += p;
            if choice.is_none() && u < total {
                choice = Some((index, p));
            }
        }
        // Rounding can leave the total a hair under one, and a draw above it; it then goes to the
        // last operator that can happen.
        let (index, p) =
            choice.unwrap_or_else(|| (last_possible, probability(&operators[last_possible])));
        // `Kψ/√p` is `(K/√p)ψ`: dividing the small matrix instead of the state saves a pass.
        let renormalised = operators[index].scaled(Complex::new(1.0 / p.sqrt(), 0.0));
        kernel::apply(&mut self.amplitudes, qubits, &renormalised);
        index
    }
}

fn check_size(num_qubits: usize) -> Result<(), Error> {
    if num_qubits > MAX_STATE_QUBITS {
        return Err(Error::TooManyQubits {
            requested: num_qubits,
            limit: MAX_STATE_QUBITS,
        });
    }
    Ok(())
}

/// `Re Tr(A·B)` for two small matrices.
fn trace_of_product(a: &Matrix, b: &Matrix) -> f64 {
    let n = a.size();
    (0..n)
        .flat_map(|i| (0..n).map(move |j| (i, j)))
        .map(|(i, j)| a.at(i, j) * b.at(j, i))
        .sum::<Complex>()
        .re
}

#[cfg(test)]
#[path = "../../tst/engine/state_tests.rs"]
mod tests;
