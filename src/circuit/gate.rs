//! The gates, and the matrix of each, derived.
//!
//! # Rotations come from the Schrödinger equation
//!
//! A qubit driven by the Hamiltonian `H = (ħΩ/2)·(n·σ)`, with `n` a unit vector and
//! `σ = (X, Y, Z)` the Pauli matrices, evolves by `iħ ∂ψ/∂t = Hψ` (Schrödinger, "Quantisierung als
//! Eigenwertproblem", *Annalen der Physik* 79, 361–376 (1926), doi:10.1002/andp.19263840404), so
//! after a time `t` its state is multiplied by `exp(−iHt/ħ) = exp(−i(θ/2)·(n·σ))` with `θ = Ωt`.
//! Because `(n·σ)² = (n_x² + n_y² + n_z²)·I = I` (the Paulis square to `I` and anticommute in pairs),
//! the exponential's series splits into even and odd powers:
//!
//! ```text
//! R_n(θ) = exp(−i(θ/2)·(n·σ)) = cos(θ/2)·I − i·sin(θ/2)·(n·σ)
//! ```
//!
//! This turns the qubit's Bloch vector by `θ` about `n`. [`Gate::Rotation`] is this matrix;
//! `Rx`, `Ry` and `Rz` are it about the three axes.
//!
//! # The fixed gates
//!
//! - `X`, `Y`, `Z`: the Pauli matrices. Each is `R(π)` about its axis times `i`; the factor `i` is
//!   a global phase, which no measurement can see.
//! - `Phase(φ) = diag(1, e^(iφ))`: shifts `|1⟩`'s phase relative to `|0⟩`. It is `e^(iφ/2)·Rz(φ)`.
//!   `S = Phase(π/2)`, `T = Phase(π/4)`, and `S†`, `T†` their inverses.
//! - `H = (X + Z)/√2`: exchanges the `Z` basis `{|0⟩, |1⟩}` with the `X` basis
//!   `{(|0⟩ ± |1⟩)/√2}`, since `HZH = X` and `HXH = Z`. It is its own inverse.
//! - `CNOT` on `[control, target]`: `|c, t⟩ → |c, t ⊕ c⟩`.
//! - `CZ`: `|11⟩ → −|11⟩`, the others unchanged; the same whichever qubit is called the control.
//! - `ControlledPhase(φ)`: `|11⟩ → e^(iφ)|11⟩`.
//! - `SWAP`: `|a, b⟩ → |b, a⟩`.
//!
//! Two-qubit matrices follow the crate's ordering: the first listed qubit is the more significant
//! bit of the row index ([`crate::linalg::matrix`]).

use std::f64::consts::{FRAC_1_SQRT_2, FRAC_PI_2, FRAC_PI_4};

use crate::constants::UNITARY_TOLERANCE;
use crate::error::{finite, Error};
use crate::linalg::{cis, Complex, Matrix, Pauli, I, ONE};

/// A gate, without the qubits it acts on.
#[derive(Clone, Debug, PartialEq)]
pub enum Gate {
    /// Do nothing for one gate time. On a device, the qubit still decays meanwhile.
    Idle,
    /// Pauli `X`.
    X,
    /// Pauli `Y`.
    Y,
    /// Pauli `Z`.
    Z,
    /// Hadamard, `(X + Z)/√2`.
    H,
    /// `Phase(π/2)`.
    S,
    /// `Phase(−π/2)`.
    SInverse,
    /// `Phase(π/4)`.
    T,
    /// `Phase(−π/4)`.
    TInverse,
    /// `diag(1, e^(iφ))`, angle in radians.
    Phase(f64),
    /// Rotation by the angle (radians) about X.
    Rx(f64),
    /// Rotation by the angle (radians) about Y.
    Ry(f64),
    /// Rotation by the angle (radians) about Z.
    Rz(f64),
    /// Rotation by `angle` radians about the unit vector `axis`. Build with [`Gate::rotation`],
    /// which normalises the axis.
    Rotation {
        /// The axis, a unit vector `(x, y, z)`.
        axis: [f64; 3],
        /// The angle, in radians.
        angle: f64,
    },
    /// Any single-qubit unitary. Build with [`Gate::unitary`].
    Unitary1(Matrix),
    /// Controlled NOT on `[control, target]`.
    Cnot,
    /// Controlled Z.
    Cz,
    /// `e^(iφ)` on `|11⟩`, angle in radians.
    ControlledPhase(f64),
    /// Exchange two qubits.
    Swap,
    /// Any two-qubit unitary. Build with [`Gate::unitary`].
    Unitary2(Matrix),
}

/// A gate's kind, without its angles or matrix: what a device gives a duration and an error for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[allow(missing_docs)] // Each is the `Gate` of the same name.
pub enum GateKind {
    Idle,
    X,
    Y,
    Z,
    H,
    S,
    SInverse,
    T,
    TInverse,
    Phase,
    Rx,
    Ry,
    Rz,
    Rotation,
    Unitary1,
    Cnot,
    Cz,
    ControlledPhase,
    Swap,
    Unitary2,
}

impl GateKind {
    /// Every kind.
    pub const ALL: [GateKind; 20] = [
        GateKind::Idle,
        GateKind::X,
        GateKind::Y,
        GateKind::Z,
        GateKind::H,
        GateKind::S,
        GateKind::SInverse,
        GateKind::T,
        GateKind::TInverse,
        GateKind::Phase,
        GateKind::Rx,
        GateKind::Ry,
        GateKind::Rz,
        GateKind::Rotation,
        GateKind::Unitary1,
        GateKind::Cnot,
        GateKind::Cz,
        GateKind::ControlledPhase,
        GateKind::Swap,
        GateKind::Unitary2,
    ];

    /// How many qubits it acts on.
    pub fn qubits(self) -> usize {
        match self {
            GateKind::Cnot
            | GateKind::Cz
            | GateKind::ControlledPhase
            | GateKind::Swap
            | GateKind::Unitary2 => 2,
            _ => 1,
        }
    }

    /// Its name, for messages.
    pub fn name(self) -> &'static str {
        match self {
            GateKind::Idle => "idle",
            GateKind::X => "x",
            GateKind::Y => "y",
            GateKind::Z => "z",
            GateKind::H => "h",
            GateKind::S => "s",
            GateKind::SInverse => "s_inverse",
            GateKind::T => "t",
            GateKind::TInverse => "t_inverse",
            GateKind::Phase => "phase",
            GateKind::Rx => "rx",
            GateKind::Ry => "ry",
            GateKind::Rz => "rz",
            GateKind::Rotation => "rotation",
            GateKind::Unitary1 => "unitary1",
            GateKind::Cnot => "cnot",
            GateKind::Cz => "cz",
            GateKind::ControlledPhase => "controlled_phase",
            GateKind::Swap => "swap",
            GateKind::Unitary2 => "unitary2",
        }
    }
}

impl Gate {
    /// Rotation by `angle` about `axis`, which is normalised. Errors if the axis is zero or not
    /// finite, or the angle is not finite.
    pub fn rotation(axis: [f64; 3], angle: f64) -> Result<Gate, Error> {
        for a in axis {
            finite("axis", a)?;
        }
        finite("angle", angle)?;
        let length = (axis[0] * axis[0] + axis[1] * axis[1] + axis[2] * axis[2]).sqrt();
        if length == 0.0 {
            return Err(Error::OutOfRange {
                name: "axis length",
                value: 0.0,
                min: f64::MIN_POSITIVE,
                max: f64::INFINITY,
            });
        }
        Ok(Gate::Rotation {
            axis: axis.map(|a| a / length),
            angle,
        })
    }

    /// A gate from any unitary matrix: 2×2 for one qubit, 4×4 for two. Errors if the matrix is
    /// another size, has a non-finite entry, or is not unitary within `UNITARY_TOLERANCE`.
    pub fn unitary(matrix: Matrix) -> Result<Gate, Error> {
        check_unitary(&matrix)?;
        Ok(if matrix.size() == 2 {
            Gate::Unitary1(matrix)
        } else {
            Gate::Unitary2(matrix)
        })
    }

    /// The gate's kind.
    pub fn kind(&self) -> GateKind {
        match self {
            Gate::Idle => GateKind::Idle,
            Gate::X => GateKind::X,
            Gate::Y => GateKind::Y,
            Gate::Z => GateKind::Z,
            Gate::H => GateKind::H,
            Gate::S => GateKind::S,
            Gate::SInverse => GateKind::SInverse,
            Gate::T => GateKind::T,
            Gate::TInverse => GateKind::TInverse,
            Gate::Phase(_) => GateKind::Phase,
            Gate::Rx(_) => GateKind::Rx,
            Gate::Ry(_) => GateKind::Ry,
            Gate::Rz(_) => GateKind::Rz,
            Gate::Rotation { .. } => GateKind::Rotation,
            Gate::Unitary1(_) => GateKind::Unitary1,
            Gate::Cnot => GateKind::Cnot,
            Gate::Cz => GateKind::Cz,
            Gate::ControlledPhase(_) => GateKind::ControlledPhase,
            Gate::Swap => GateKind::Swap,
            Gate::Unitary2(_) => GateKind::Unitary2,
        }
    }

    /// How many qubits it acts on.
    pub fn qubits(&self) -> usize {
        self.kind().qubits()
    }

    /// Check that every angle is finite (axes and matrices were checked when built).
    pub fn check(&self) -> Result<(), Error> {
        match *self {
            Gate::Phase(a)
            | Gate::Rx(a)
            | Gate::Ry(a)
            | Gate::Rz(a)
            | Gate::ControlledPhase(a)
            | Gate::Rotation { angle: a, .. } => finite("angle", a).map(|_| ()),
            _ => Ok(()),
        }
    }

    /// The matrix: 2×2 for a single-qubit gate, 4×4 for a two-qubit gate.
    pub fn matrix(&self) -> Matrix {
        match self {
            Gate::Idle => Matrix::identity(2),
            Gate::X => Pauli::X.matrix(),
            Gate::Y => Pauli::Y.matrix(),
            Gate::Z => Pauli::Z.matrix(),
            Gate::H => {
                let r = FRAC_1_SQRT_2;
                Matrix::real([[r, r], [r, -r]])
            }
            Gate::S => phase(FRAC_PI_2),
            Gate::SInverse => phase(-FRAC_PI_2),
            Gate::T => phase(FRAC_PI_4),
            Gate::TInverse => phase(-FRAC_PI_4),
            Gate::Phase(a) => phase(*a),
            Gate::Rx(a) => rotation([1.0, 0.0, 0.0], *a),
            Gate::Ry(a) => rotation([0.0, 1.0, 0.0], *a),
            Gate::Rz(a) => rotation([0.0, 0.0, 1.0], *a),
            Gate::Rotation { axis, angle } => rotation(*axis, *angle),
            Gate::Unitary1(m) | Gate::Unitary2(m) => m.clone(),
            Gate::Cnot => Matrix::real([
                [1.0, 0.0, 0.0, 0.0],
                [0.0, 1.0, 0.0, 0.0],
                [0.0, 0.0, 0.0, 1.0],
                [0.0, 0.0, 1.0, 0.0],
            ]),
            Gate::Cz => Matrix::diagonal(&[ONE, ONE, ONE, -ONE]),
            Gate::ControlledPhase(a) => Matrix::diagonal(&[ONE, ONE, ONE, cis(*a)]),
            Gate::Swap => Matrix::real([
                [1.0, 0.0, 0.0, 0.0],
                [0.0, 0.0, 1.0, 0.0],
                [0.0, 1.0, 0.0, 0.0],
                [0.0, 0.0, 0.0, 1.0],
            ]),
        }
    }
}

/// `diag(1, e^(iφ))`.
fn phase(phi: f64) -> Matrix {
    Matrix::diagonal(&[ONE, cis(phi)])
}

/// `cos(θ/2)·I − i·sin(θ/2)·(n·σ)` for a unit vector `n`. See the module documentation.
fn rotation(n: [f64; 3], theta: f64) -> Matrix {
    let (s, c) = (theta / 2.0).sin_cos();
    let n_sigma = [Pauli::X, Pauli::Y, Pauli::Z]
        .iter()
        .zip(n)
        .fold(Matrix::zeros(2), |sum, (p, component)| {
            &sum + &p.matrix().scaled(Complex::new(component, 0.0))
        });
    &Matrix::identity(2).scaled(Complex::new(c, 0.0)) + &n_sigma.scaled(-I * s)
}

/// Check that `matrix` is 2×2 or 4×4, finite, and unitary within `UNITARY_TOLERANCE`.
pub(crate) fn check_unitary(matrix: &Matrix) -> Result<(), Error> {
    if matrix.size() != 2 && matrix.size() != 4 {
        return Err(Error::WrongSize {
            expected: 2,
            given: matrix.size(),
        });
    }
    if !matrix.is_finite() {
        return Err(Error::NotFinite("matrix entry"));
    }
    if !matrix.is_unitary(UNITARY_TOLERANCE) {
        return Err(Error::NotUnitary);
    }
    Ok(())
}

#[cfg(test)]
#[path = "../../tst/circuit/gate_tests.rs"]
mod tests;
