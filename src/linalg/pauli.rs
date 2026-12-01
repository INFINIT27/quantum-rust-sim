//! The Pauli operators, and products of them on several qubits: the observables the engines
//! report expectation values for.
//!
//! The Pauli matrices are the spin operators of a spin-½ particle, in units of `ħ/2` (Pauli, "Zur
//! Quantenmechanik des magnetischen Elektrons", *Zeitschrift für Physik* 43, 601–623 (1927)):
//!
//! ```text
//! X = [[0, 1], [1, 0]]    Y = [[0, −i], [i, 0]]    Z = [[1, 0], [0, −1]]
//! ```
//!
//! # A product as a map on basis states
//!
//! Each Pauli sends a basis state to one basis state times a factor: `X|b⟩ = |1−b⟩`,
//! `Z|b⟩ = (−1)^b·|b⟩`, and, multiplying the matrices out, `Y = iXZ`, so
//! `Y|b⟩ = i·(−1)^b·|1−b⟩`. A product `P` over several qubits therefore sends `|k⟩` to
//! `factor(k)·|k ⊕ flips⟩`, where `flips` has a bit set for every `X` or `Y`, and
//!
//! ```text
//! factor(k) = i^(number of Ys) · (−1)^(number of bits of k set under a Z or a Y)
//! ```
//!
//! [`PauliProduct`] stores just `flips`, the sign bits and the count of `Y`s, so an expectation
//! value is one pass over the amplitudes, with no matrix and no copy of the state.

use crate::error::Error;
use crate::linalg::matrix::{Complex, Matrix, I, ONE, ZERO};

/// One of the four single-qubit Paulis, the identity included.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Pauli {
    /// The identity.
    I,
    /// `X`, the bit flip.
    X,
    /// `Y = iXZ`.
    Y,
    /// `Z`, the sign flip of `|1⟩`.
    Z,
}

impl Pauli {
    /// The four, in the order `I, X, Y, Z`. Pauli noise lists its probabilities in this order.
    pub const ALL: [Pauli; 4] = [Pauli::I, Pauli::X, Pauli::Y, Pauli::Z];

    /// The 2×2 matrix.
    pub fn matrix(self) -> Matrix {
        match self {
            Pauli::I => Matrix::identity(2),
            Pauli::X => Matrix::new([[ZERO, ONE], [ONE, ZERO]]),
            Pauli::Y => Matrix::new([[ZERO, -I], [I, ZERO]]),
            Pauli::Z => Matrix::new([[ONE, ZERO], [ZERO, -ONE]]),
        }
    }
}

/// A product of Paulis on distinct qubits, the identity on every qubit not named.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PauliProduct {
    factors: Vec<(usize, Pauli)>,
    flips: u64,
    signs: u64,
    ys: u32,
}

impl PauliProduct {
    /// The product of the given Pauli on each named qubit. Identity factors are dropped. Errors if
    /// a qubit is named twice, or is 64 or above (the bit masks are 64 bits wide, far beyond what
    /// any engine here holds).
    pub fn new(factors: &[(usize, Pauli)]) -> Result<PauliProduct, Error> {
        let mut product = PauliProduct {
            factors: Vec::new(),
            flips: 0,
            signs: 0,
            ys: 0,
        };
        let mut named = 0u64;
        for &(qubit, pauli) in factors {
            if qubit >= 64 {
                return Err(Error::QubitOutOfRange {
                    qubit,
                    num_qubits: 64,
                });
            }
            let bit = 1u64 << qubit;
            if named & bit != 0 {
                return Err(Error::RepeatedQubit(qubit));
            }
            named |= bit;
            match pauli {
                Pauli::I => continue,
                Pauli::X => product.flips |= bit,
                Pauli::Z => product.signs |= bit,
                Pauli::Y => {
                    product.flips |= bit;
                    product.signs |= bit;
                    product.ys += 1;
                }
            }
            product.factors.push((qubit, pauli));
        }
        Ok(product)
    }

    /// `Z` on one qubit: the observable whose expectation is `P(0) − P(1)` for that qubit.
    pub fn z(qubit: usize) -> PauliProduct {
        PauliProduct::new(&[(qubit, Pauli::Z)]).expect("one factor below 64 is always valid")
    }

    /// The non-identity factors.
    pub fn factors(&self) -> &[(usize, Pauli)] {
        &self.factors
    }

    /// The highest qubit with a non-identity factor, if any.
    pub fn highest_qubit(&self) -> Option<usize> {
        self.factors.iter().map(|&(q, _)| q).max()
    }

    /// The bits the product flips: one per `X` or `Y`.
    pub fn flips(&self) -> usize {
        self.flips as usize
    }

    /// The factor `|k⟩` picks up as the product sends it to `|k ⊕ flips⟩`. See the module
    /// documentation.
    pub fn factor(&self, k: usize) -> Complex {
        let negative = ((k as u64) & self.signs).count_ones() % 2 == 1;
        let i_power = [ONE, I, -ONE, -I][(self.ys % 4) as usize];
        if negative {
            -i_power
        } else {
            i_power
        }
    }

    /// The full `2ⁿ×2ⁿ` matrix on `num_qubits` qubits, qubit 0 the least significant bit of the
    /// index. For tests; built by tensor products.
    pub fn matrix(&self, num_qubits: usize) -> Matrix {
        (0..num_qubits).rev().fold(Matrix::identity(1), |m, q| {
            let p = self
                .factors
                .iter()
                .find(|&&(f, _)| f == q)
                .map_or(Pauli::I, |&(_, p)| p);
            m.kron(&p.matrix())
        })
    }
}

#[cfg(test)]
#[path = "../../tst/linalg/pauli_tests.rs"]
mod tests;
