//! Channels: what noise does to a qubit's state.
//!
//! # The general form
//!
//! A state that may be one of several pure states is a density matrix, `ρ = Σ pⱼ|ψⱼ⟩⟨ψⱼ|`. Noise
//! sends it to `Σₖ Kₖ ρ Kₖ†` for some operators `Kₖ`. Probability is conserved exactly when
//! `Tr(Σₖ Kₖ ρ Kₖ†) = Tr(ρ · Σₖ Kₖ†Kₖ) = Tr ρ` for every `ρ`, that is, when `Σₖ Kₖ†Kₖ = I`. Every
//! channel in this crate is written this way, and the condition is checked when it is built.
//!
//! The form has a reading that the trajectory engine uses: applied to a pure state `ψ`, the
//! channel gives `Σₖ Kₖψψ†Kₖ†`, which is "with probability `pₖ = ‖Kₖψ‖²`, the state becomes
//! `Kₖψ/‖Kₖψ‖`", since `pₖ · (Kₖψ/‖Kₖψ‖)(Kₖψ/‖Kₖψ‖)† = Kₖψψ†Kₖ†`. The `pₖ` add up to one by the
//! condition above.
//!
//! # Two representations
//!
//! - [`Form::Mixture`]: "apply unitary `Uₖ` with probability `wₖ`". The operators are `√wₖ·Uₖ`, and
//!   then `‖Kₖψ‖² = wₖ` whatever `ψ` is, so the trajectory engine can draw `k` without looking at
//!   the state, and skip it entirely when `Uₖ` is the identity. Pauli noise, depolarizing noise
//!   and unitary errors are mixtures.
//! - [`Form::Kraus`]: any channel. The draw depends on the state. Relaxation is of this kind
//!   (`crate::noise::relaxation`).

use crate::circuit::gate::check_unitary;
use crate::constants::{KRAUS_TOLERANCE, PROBABILITY_TOLERANCE};
use crate::error::{finite, within, Error};
use crate::linalg::{cis, Complex, Matrix, Pauli};

/// How a channel is represented. See the module documentation.
#[derive(Clone, Debug, PartialEq)]
pub enum Form {
    /// Apply `unitaries[k]` with probability `weights[k]`. Zero weights are dropped when built.
    Mixture {
        /// The probabilities, adding up to one.
        weights: Vec<f64>,
        /// One unitary per weight.
        unitaries: Vec<Matrix>,
        /// Whether each unitary is exactly the identity.
        identity: Vec<bool>,
    },
    /// The operators `Kₖ`, with `Σ Kₖ†Kₖ = I`. Zero operators are dropped when built.
    Kraus(Vec<Matrix>),
}

/// Noise on one or two qubits.
#[derive(Clone, Debug, PartialEq)]
pub struct Channel {
    qubits: usize,
    form: Form,
}

impl Channel {
    /// A channel from its operators, 2×2 for one qubit or 4×4 for two. Errors if they differ in
    /// size, have a non-finite entry, or do not preserve probability within `KRAUS_TOLERANCE`.
    pub fn kraus(operators: Vec<Matrix>) -> Result<Channel, Error> {
        let size = operators.first().map_or(2, Matrix::size);
        let qubits = qubits_of(size)?;
        for k in &operators {
            if k.size() != size {
                return Err(Error::WrongSize {
                    expected: size,
                    given: k.size(),
                });
            }
            if !k.is_finite() {
                return Err(Error::NotFinite("Kraus operator entry"));
            }
        }
        let channel = Channel {
            qubits,
            form: Form::Kraus(operators.into_iter().filter(|k| !k.is_zero()).collect()),
        };
        if !channel.preserves_probability(KRAUS_TOLERANCE) {
            return Err(Error::NotProbabilityPreserving);
        }
        Ok(channel)
    }

    /// "Apply `unitaries[k]` with probability `weights[k]`". Errors if the lists differ in length or
    /// are empty, a weight is outside `[0, 1]`, the weights do not add up to one within
    /// `PROBABILITY_TOLERANCE`, or a matrix is not a unitary of the common size.
    pub fn mixture(weights: &[f64], unitaries: Vec<Matrix>) -> Result<Channel, Error> {
        if weights.len() != unitaries.len() || unitaries.is_empty() {
            return Err(Error::WrongSize {
                expected: unitaries.len(),
                given: weights.len(),
            });
        }
        check_probabilities(weights)?;
        let size = unitaries[0].size();
        for u in &unitaries {
            check_unitary(u)?;
            if u.size() != size {
                return Err(Error::WrongSize {
                    expected: size,
                    given: u.size(),
                });
            }
        }
        let identity_matrix = Matrix::identity(size);
        let (weights, unitaries): (Vec<f64>, Vec<Matrix>) = weights
            .iter()
            .copied()
            .zip(unitaries)
            .filter(|&(w, _)| w > 0.0)
            .unzip();
        let identity = unitaries.iter().map(|u| *u == identity_matrix).collect();
        Ok(Channel {
            qubits: qubits_of(size)?,
            form: Form::Mixture {
                weights,
                unitaries,
                identity,
            },
        })
    }

    /// A unitary error: `U` applied for certain, such as a small unwanted rotation from a
    /// miscalibrated pulse.
    pub fn unitary(matrix: Matrix) -> Result<Channel, Error> {
        Channel::mixture(&[1.0], vec![matrix])
    }

    /// Pauli noise on one qubit: `X`, `Y` or `Z` with the given probabilities, else nothing.
    pub fn pauli(px: f64, py: f64, pz: f64) -> Result<Channel, Error> {
        Channel::mixture(
            &[1.0 - px - py - pz, px, py, pz],
            Pauli::ALL.iter().map(|p| p.matrix()).collect(),
        )
    }

    /// Pauli noise on two qubits: `probabilities[a][b]` is the probability of Pauli `a` on the
    /// first qubit and Pauli `b` on the second, both indexed `I, X, Y, Z` ([`Pauli::ALL`]).
    pub fn pauli_pair(probabilities: &[[f64; 4]; 4]) -> Result<Channel, Error> {
        let weights: Vec<f64> = probabilities.iter().flatten().copied().collect();
        Channel::mixture(&weights, pauli_products(2))
    }

    /// `X` with probability `p`: a bit flip.
    pub fn bit_flip(p: f64) -> Result<Channel, Error> {
        Channel::pauli(within("p", p, 0.0, 1.0)?, 0.0, 0.0)
    }

    /// `Z` with probability `p`: a phase flip.
    pub fn phase_flip(p: f64) -> Result<Channel, Error> {
        Channel::pauli(0.0, 0.0, within("p", p, 0.0, 1.0)?)
    }

    /// Depolarizing noise on one or two qubits: with probability `p` the state is replaced by the
    /// completely mixed state `I/d` (`d = 2ⁿ`), otherwise left alone:
    /// `ρ → (1 − p)·ρ + p·Tr(ρ)·I/d`.
    ///
    /// # As a mixture of Paulis
    ///
    /// Let `𝒫` be the `4ⁿ` products of `I, X, Y, Z` on `n` qubits. They are a basis of `d×d`
    /// matrices, so `ρ = Σ_Q c_Q·Q`, with `c_I = Tr(ρ)/d`. For any product `P`, `PQP = ±Q`: `+Q` if
    /// `P` and `Q` commute, `−Q` if they anticommute (two products anticommute exactly when they
    /// differ, with neither factor `I`, on an odd number of qubits). For `Q ≠ I`, exactly half of
    /// `𝒫` anticommutes with `Q` (pick a qubit where `Q` is not `I`; on that qubit, two of the four
    /// Paulis commute with `Q`'s factor and two do not, whatever the other qubits are). So
    /// `Σ_P PQP = 0` for `Q ≠ I`, and `Σ_P P I P = 4ⁿ·I`, which gives
    ///
    /// ```text
    /// Σ_P PρP = 4ⁿ·c_I·I = d·Tr(ρ)·I,   that is,   Tr(ρ)·I/d = (1/4ⁿ)·Σ_P PρP.
    /// ```
    ///
    /// The channel is therefore the mixture with weight `p/4ⁿ` on each product, plus `1 − p` more on
    /// the identity: `1 − p + p/4ⁿ` on `I`, `p/4ⁿ` on each of the other `4ⁿ − 1`.
    ///
    /// Errors unless `qubits` is 1 or 2 and `0 ≤ p ≤ 1`.
    pub fn depolarizing(qubits: usize, p: f64) -> Result<Channel, Error> {
        qubits_of(1 << qubits)?;
        let p = within("p", p, 0.0, 1.0)?;
        let count = 1usize << (2 * qubits);
        let each = p / count as f64;
        let mut weights = vec![each; count];
        weights[0] += 1.0 - p;
        Channel::mixture(&weights, pauli_products(qubits))
    }

    /// The always-on coupling between two neighbouring qubits, over `seconds`.
    ///
    /// # From the Hamiltonian
    ///
    /// Two qubits coupled along `Z` have `H = (ħζ/4)·(Z ⊗ Z)`. Its levels are `+ħζ/4` for `|00⟩` and
    /// `|11⟩` and `−ħζ/4` for `|01⟩` and `|10⟩`, so `(E₁₁ − E₁₀) − (E₀₁ − E₀₀) = ħζ`: `ζ` is the
    /// angular frequency by which one qubit's transition shifts when the other is excited, the
    /// quantity measured on a device. `H` is diagonal, so the Schrödinger evolution over `t` is
    /// diagonal too, each basis state picking up `e^(−iEt/ħ)`:
    ///
    /// ```text
    /// U = diag(e^(−iζt/4), e^(+iζt/4), e^(+iζt/4), e^(−iζt/4))
    /// ```
    ///
    /// Relative to the other three, `|11⟩` gains the phase `−ζt`.
    ///
    /// Errors if `zeta_rad_per_s` is not finite or `seconds` is negative or not finite.
    pub fn zz_coupling(zeta_rad_per_s: f64, seconds: f64) -> Result<Channel, Error> {
        let zeta = finite("zeta_rad_per_s", zeta_rad_per_s)?;
        let t = within("seconds", seconds, 0.0, f64::MAX)?;
        let a = zeta * t / 4.0;
        Channel::unitary(Matrix::diagonal(&[cis(-a), cis(a), cis(a), cis(-a)]))
    }

    /// This channel, then `next`, on the same qubits: `ρ → next(self(ρ))`.
    ///
    /// With operators `Aᵢ` for `self` and `Bⱼ` for `next`,
    /// `Σⱼ Bⱼ(Σᵢ Aᵢ ρ Aᵢ†)Bⱼ† = Σᵢⱼ (BⱼAᵢ) ρ (BⱼAᵢ)†`, so the operators of the two in turn are the
    /// products `BⱼAᵢ`; they preserve probability, since
    /// `Σᵢⱼ (BⱼAᵢ)†(BⱼAᵢ) = Σᵢ Aᵢ†(Σⱼ Bⱼ†Bⱼ)Aᵢ = Σᵢ Aᵢ†Aᵢ = I`. Two mixtures stay a mixture: `Uᵢ`
    /// with probability `wᵢ`, then `Vⱼ` with probability `vⱼ`, is `VⱼUᵢ` with probability `wᵢvⱼ`.
    ///
    /// Errors if the two act on different numbers of qubits.
    pub fn then(&self, next: &Channel) -> Result<Channel, Error> {
        if next.qubits != self.qubits {
            return Err(Error::WrongQubitCount {
                expected: self.qubits,
                given: next.qubits,
            });
        }
        match (&self.form, &next.form) {
            (
                Form::Mixture {
                    weights: w,
                    unitaries: u,
                    ..
                },
                Form::Mixture {
                    weights: v,
                    unitaries: x,
                    ..
                },
            ) => {
                let (mut weights, mut unitaries) = (Vec::new(), Vec::new());
                for (wi, ui) in w.iter().zip(u) {
                    for (vj, xj) in v.iter().zip(x) {
                        weights.push(wi * vj);
                        unitaries.push(xj * ui);
                    }
                }
                Channel::mixture(&weights, unitaries)
            }
            _ => {
                let (a, b) = (self.operators(), next.operators());
                Channel::kraus(
                    a.iter()
                        .flat_map(|ai| b.iter().map(move |bj| bj * ai))
                        .collect(),
                )
            }
        }
    }

    /// How many qubits it acts on.
    pub fn qubits(&self) -> usize {
        self.qubits
    }

    /// Its representation.
    pub fn form(&self) -> &Form {
        &self.form
    }

    /// The operators `Kₖ`. For a mixture, `√wₖ·Uₖ`.
    pub fn operators(&self) -> Vec<Matrix> {
        match &self.form {
            Form::Kraus(ops) => ops.clone(),
            Form::Mixture {
                weights, unitaries, ..
            } => weights
                .iter()
                .zip(unitaries)
                .map(|(w, u)| u.scaled(Complex::new(w.sqrt(), 0.0)))
                .collect(),
        }
    }

    /// Whether `Σ K†K` is within `tolerance` of the identity, entry by entry.
    pub fn preserves_probability(&self, tolerance: f64) -> bool {
        let size = 1 << self.qubits;
        let sum = self
            .operators()
            .iter()
            .fold(Matrix::zeros(size), |s, k| &s + &(&k.adjoint() * k));
        sum.distance(&Matrix::identity(size)) <= tolerance
    }
}

/// The number of qubits a `size×size` matrix acts on: 1 for 2, 2 for 4, else an error.
fn qubits_of(size: usize) -> Result<usize, Error> {
    match size {
        2 => Ok(1),
        4 => Ok(2),
        given => Err(Error::WrongSize { expected: 2, given }),
    }
}

/// Each probability within `[0, 1]` and the sum one, all within `PROBABILITY_TOLERANCE`.
pub(crate) fn check_probabilities(probabilities: &[f64]) -> Result<(), Error> {
    for &p in probabilities {
        within(
            "probability",
            p,
            -PROBABILITY_TOLERANCE,
            1.0 + PROBABILITY_TOLERANCE,
        )?;
    }
    let sum: f64 = probabilities.iter().sum();
    if (sum - 1.0).abs() > PROBABILITY_TOLERANCE {
        return Err(Error::ProbabilitiesDoNotSumToOne(sum));
    }
    Ok(())
}

/// All `4ⁿ` Pauli products on `n` (1 or 2) qubits, product `[a][b]` at index `4a + b`.
pub(crate) fn pauli_products(qubits: usize) -> Vec<Matrix> {
    let singles: Vec<Matrix> = Pauli::ALL.iter().map(|p| p.matrix()).collect();
    if qubits == 1 {
        return singles;
    }
    singles
        .iter()
        .flat_map(|a| singles.iter().map(move |b| a.kron(b)))
        .collect()
}

#[cfg(test)]
#[path = "../../tst/noise/channel_tests.rs"]
mod tests;
