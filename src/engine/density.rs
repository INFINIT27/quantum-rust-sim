//! A density matrix of `n` qubits: the state when it may be one of several pure states.
//!
//! # Stored as a pure state of `2n` qubits
//!
//! Entry `ρ[r][c]` is kept at index `r·2ⁿ + c`: the column is the low `n` bits of the index, the
//! row the high `n` bits. Read that way, `ρ` is a vector of `2n` qubits, and the pure-state kernels
//! work on it unchanged:
//!
//! - `(Mρ)[r][c] = Σⱼ M[r][j]·ρ[j][c]` is `M` acting on the row bits, the qubits `q + n`;
//! - `(ρM†)[r][c] = Σⱼ ρ[r][j]·M[c][j]*` is `M*` (conjugated, not transposed) acting on the column
//!   bits, the qubits `q`.
//!
//! So `MρM†` is two kernel calls, and a channel `Σₖ KₖρKₖ†` is that per operator, summed.

use crate::engine::constants::MAX_DENSITY_QUBITS;
use crate::engine::kernel::{self, fixed_block_sum};
use crate::engine::state::State;
use crate::error::Error;
use crate::linalg::{Complex, Matrix, PauliProduct, ZERO};
use crate::noise::{Channel, Form};

/// A density matrix. Its trace is one, except in the exact engine's measurement histories, where
/// it is the history's probability.
#[derive(Clone, Debug, PartialEq)]
pub struct Density {
    num_qubits: usize,
    entries: Vec<Complex>,
}

impl Density {
    /// `|0…0⟩⟨0…0|`. Errors beyond `MAX_DENSITY_QUBITS`.
    pub fn new(num_qubits: usize) -> Result<Density, Error> {
        let mut rho = Density::zero(num_qubits)?;
        rho.entries[0] = Complex::new(1.0, 0.0);
        Ok(rho)
    }

    /// The zero matrix, to add into. Errors beyond `MAX_DENSITY_QUBITS`.
    pub fn zero(num_qubits: usize) -> Result<Density, Error> {
        if num_qubits > MAX_DENSITY_QUBITS {
            return Err(Error::TooManyQubits {
                requested: num_qubits,
                limit: MAX_DENSITY_QUBITS,
            });
        }
        Ok(Density {
            num_qubits,
            entries: vec![ZERO; 1 << (2 * num_qubits)],
        })
    }

    /// `|ψ⟩⟨ψ|`. Errors beyond `MAX_DENSITY_QUBITS`.
    pub fn from_state(state: &State) -> Result<Density, Error> {
        let mut rho = Density::zero(state.num_qubits())?;
        rho.add_state(state, 1.0);
        Ok(rho)
    }

    /// Add `weight·|ψ⟩⟨ψ|`. Panics if the sizes differ.
    pub fn add_state(&mut self, state: &State, weight: f64) {
        assert_eq!(
            state.num_qubits(),
            self.num_qubits,
            "states of different sizes"
        );
        let v = state.amplitudes();
        for (r, a) in v.iter().enumerate() {
            let row = &mut self.entries[r * v.len()..(r + 1) * v.len()];
            for (entry, b) in row.iter_mut().zip(v) {
                *entry += a * b.conj() * weight;
            }
        }
    }

    /// Add `weight·other`. Panics if the sizes differ.
    pub fn add(&mut self, other: &Density, weight: f64) {
        assert_eq!(
            other.num_qubits, self.num_qubits,
            "states of different sizes"
        );
        for (a, b) in self.entries.iter_mut().zip(&other.entries) {
            *a += b * weight;
        }
    }

    /// The number of qubits.
    pub fn num_qubits(&self) -> usize {
        self.num_qubits
    }

    /// The side length, `2ⁿ`.
    pub fn size(&self) -> usize {
        1 << self.num_qubits
    }

    /// Entry `ρ[r][c]`.
    pub fn at(&self, r: usize, c: usize) -> Complex {
        self.entries[r * self.size() + c]
    }

    /// The whole matrix, for tests and small checks.
    pub fn to_matrix(&self) -> Matrix {
        let mut m = Matrix::zeros(self.size());
        for r in 0..self.size() {
            for c in 0..self.size() {
                m.set(r, c, self.at(r, c));
            }
        }
        m
    }

    /// `ρ → MρM†` for a 2×2 or 4×4 `matrix` on one or two qubits: a gate when `M` is unitary, one
    /// term of a channel when it is one of the channel's operators.
    pub fn sandwich(&mut self, matrix: &Matrix, qubits: &[usize]) {
        let rows: Vec<usize> = qubits.iter().map(|q| q + self.num_qubits).collect();
        kernel::apply(&mut self.entries, &rows, matrix);
        kernel::apply(&mut self.entries, qubits, &matrix.conjugate());
    }

    /// `ρ → Σₖ KₖρKₖ†`. For a mixture, `Σₖ wₖ·UₖρUₖ†`, with no copy for the identity.
    pub fn apply_channel(&mut self, channel: &Channel, qubits: &[usize]) {
        let mut sum = vec![ZERO; self.entries.len()];
        let mut add_term = |matrix: Option<&Matrix>, weight: f64| {
            let term = match matrix {
                None => self.entries.clone(),
                Some(m) => {
                    let mut t = self.clone();
                    t.sandwich(m, qubits);
                    t.entries
                }
            };
            for (s, t) in sum.iter_mut().zip(&term) {
                *s += t * weight;
            }
        };
        match channel.form() {
            Form::Kraus(operators) => operators.iter().for_each(|k| add_term(Some(k), 1.0)),
            Form::Mixture {
                weights,
                unitaries,
                identity,
            } => {
                for ((&w, u), &is_identity) in weights.iter().zip(unitaries).zip(identity) {
                    add_term(if is_identity { None } else { Some(u) }, w);
                }
            }
        }
        self.entries = sum;
    }

    /// Return `qubit` to `|0⟩`: the channel with operators `|0⟩⟨0|` and `|0⟩⟨1|`, which keeps
    /// `|0⟩` and moves `|1⟩` to it.
    pub fn reset(&mut self, qubit: usize) {
        let mut moved = self.clone();
        moved.sandwich(&Matrix::real([[0.0, 1.0], [0.0, 0.0]]), &[qubit]);
        self.sandwich(&Matrix::real([[1.0, 0.0], [0.0, 0.0]]), &[qubit]);
        self.add(&moved, 1.0);
    }

    /// Keep only the part where `qubit` reads `outcome`: `ρ → ΠρΠ`, with `Π` the projector onto
    /// that value. Not renormalised: the trace afterwards is the outcome's probability (the Born
    /// rule, `crate::engine::state`).
    pub fn keep_outcome(&mut self, qubit: usize, outcome: bool) {
        let n = self.num_qubits;
        let bit = 1usize << qubit;
        let agrees = |i: usize| ((i & bit) != 0) == outcome;
        let low = (1usize << n) - 1;
        for (index, entry) in self.entries.iter_mut().enumerate() {
            if !(agrees(index >> n) && agrees(index & low)) {
                *entry = ZERO;
            }
        }
    }

    /// `Tr ρ`.
    pub fn trace(&self) -> f64 {
        (0..self.size()).map(|i| self.at(i, i).re).sum()
    }

    /// The probability of each basis state: the diagonal.
    pub fn probabilities(&self) -> Vec<f64> {
        (0..self.size()).map(|i| self.at(i, i).re).collect()
    }

    /// The probability that measuring `qubit` gives `1`.
    pub fn probability_of_one(&self, qubit: usize) -> f64 {
        (0..self.size())
            .filter(|i| (i >> qubit) & 1 == 1)
            .map(|i| self.at(i, i).re)
            .sum()
    }

    /// `Tr(Pρ)` for a Pauli product. `P[r][k]` is `factor(k)` when `r = k ⊕ flips` and zero
    /// otherwise, so `Tr(Pρ) = Σ_k factor(k)·ρ[k][k ⊕ flips]`.
    pub fn expectation(&self, observable: &PauliProduct) -> f64 {
        let flips = observable.flips();
        fixed_block_sum(
            self.size(),
            0.0,
            |a, b| a + b,
            |k| (observable.factor(k) * self.at(k, k ^ flips)).re,
        )
    }

    /// `Tr ρ²`: one for a pure state, `1/2ⁿ` for the completely mixed one. `ρ` is Hermitian, so
    /// `Tr ρ² = Σ ρ[r][c]·ρ[c][r] = Σ |ρ[r][c]|²`.
    pub fn purity(&self) -> f64 {
        fixed_block_sum(
            self.entries.len(),
            0.0,
            |a, b| a + b,
            |k| self.entries[k].norm_sqr(),
        )
    }

    /// `⟨ψ|ρ|ψ⟩`: the probability that the state passes a test for being `ψ`.
    pub fn overlap(&self, state: &State) -> f64 {
        let v = state.amplitudes();
        (0..self.size())
            .flat_map(|r| (0..self.size()).map(move |c| (r, c)))
            .map(|(r, c)| v[r].conj() * self.at(r, c) * v[c])
            .sum::<Complex>()
            .re
    }

    /// The state of the qubits in `keep` alone, summing over all the others. Qubit `i` of the
    /// result is qubit `keep[i]` here. Panics if a qubit in `keep` is out of range.
    pub fn reduce_to(&self, keep: &[usize]) -> Density {
        let n = self.num_qubits;
        assert!(keep.iter().all(|&q| q < n), "qubit out of range");
        let others: Vec<usize> = (0..n).filter(|q| !keep.contains(q)).collect();
        let place = |x: usize, onto: &[usize]| {
            onto.iter()
                .enumerate()
                .fold(0usize, |i, (j, &q)| i | (((x >> j) & 1) << q))
        };
        let m = keep.len();
        let mut out = Density {
            num_qubits: m,
            entries: vec![ZERO; 1 << (2 * m)],
        };
        for r in 0..1usize << m {
            for c in 0..1usize << m {
                let (rr, cc) = (place(r, keep), place(c, keep));
                out.entries[r * (1 << m) + c] = (0..1usize << others.len())
                    .map(|e| {
                        let o = place(e, &others);
                        self.at(rr | o, cc | o)
                    })
                    .sum();
            }
        }
        out
    }

    /// The largest `|self − other|` over all entries. Panics if the sizes differ.
    pub fn distance(&self, other: &Density) -> f64 {
        assert_eq!(
            self.num_qubits, other.num_qubits,
            "states of different sizes"
        );
        self.entries
            .iter()
            .zip(&other.entries)
            .map(|(a, b)| (a - b).norm())
            .fold(0.0, f64::max)
    }
}

#[cfg(test)]
#[path = "../../tst/engine/density_tests.rs"]
mod tests;
