//! Tests for `gate.rs`: every gate is unitary, the rotations are the Schrödinger evolution they
//! are derived from, and the fixed gates do what their definitions say.

use std::f64::consts::{FRAC_1_SQRT_2, FRAC_PI_2, FRAC_PI_4, PI};

use super::*;
use crate::linalg::ZERO;
use crate::support::exp;

fn every_gate() -> Vec<Gate> {
    vec![
        Gate::Idle,
        Gate::X,
        Gate::Y,
        Gate::Z,
        Gate::H,
        Gate::S,
        Gate::SInverse,
        Gate::T,
        Gate::TInverse,
        Gate::Phase(0.7),
        Gate::Rx(0.3),
        Gate::Ry(-1.1),
        Gate::Rz(2.5),
        Gate::rotation([1.0, -2.0, 0.5], 1.9).unwrap(),
        Gate::Cnot,
        Gate::Cz,
        Gate::ControlledPhase(-0.4),
        Gate::Swap,
    ]
}

#[test]
fn every_gate_is_unitary_and_the_size_of_its_qubit_count() {
    for gate in every_gate() {
        let m = gate.matrix();
        assert_eq!(m.size(), 1 << gate.qubits(), "{gate:?}");
        assert!(m.is_unitary(1e-14), "{gate:?}");
    }
    let names: std::collections::HashSet<_> = GateKind::ALL.iter().map(|k| k.name()).collect();
    assert_eq!(names.len(), GateKind::ALL.len());
}

#[test]
fn a_rotation_is_the_exponential_of_its_hamiltonian() {
    // R_n(θ) = exp(−i(θ/2)·(n·σ)), computed here by the series rather than the closed form.
    let n = [0.3f64, -0.8, 0.52];
    let length = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    let unit = n.map(|a| a / length);
    for theta in [0.1, 1.0, 2.7, -4.0] {
        let n_sigma = [Pauli::X, Pauli::Y, Pauli::Z]
            .iter()
            .zip(unit)
            .fold(Matrix::zeros(2), |s, (p, a)| {
                &s + &p.matrix().scaled(Complex::new(a, 0.0))
            });
        let generator = n_sigma.scaled(Complex::new(0.0, -theta / 2.0));
        let gate = Gate::rotation(n, theta).unwrap().matrix();
        assert!(gate.distance(&exp(&generator)) < 1e-13, "θ = {theta}");
    }
}

#[test]
fn rotations_about_one_axis_add_up() {
    let n = [1.0, 1.0, 0.0];
    let a = Gate::rotation(n, 0.4).unwrap().matrix();
    let b = Gate::rotation(n, 1.3).unwrap().matrix();
    let sum = Gate::rotation(n, 1.7).unwrap().matrix();
    assert!((&a * &b).distance(&sum) < 1e-14);
}

#[test]
fn the_fixed_gates_satisfy_their_definitions() {
    let m = |g: Gate| g.matrix();
    let id = Matrix::identity(2);
    // H exchanges the X and Z bases, and is its own inverse.
    assert!((&(&m(Gate::H) * &m(Gate::Z)) * &m(Gate::H)).distance(&m(Gate::X)) < 1e-15);
    assert!((&(&m(Gate::H) * &m(Gate::X)) * &m(Gate::H)).distance(&m(Gate::Z)) < 1e-15);
    assert!((&m(Gate::H) * &m(Gate::H)).distance(&id) < 1e-15);
    // S = Phase(π/2), T = Phase(π/4); S² = Z, T² = S; inverses undo.
    assert!(m(Gate::S).distance(&m(Gate::Phase(FRAC_PI_2))) < 1e-15);
    assert!(m(Gate::T).distance(&m(Gate::Phase(FRAC_PI_4))) < 1e-15);
    assert!((&m(Gate::S) * &m(Gate::S)).distance(&m(Gate::Z)) < 1e-15);
    assert!((&m(Gate::T) * &m(Gate::T)).distance(&m(Gate::S)) < 1e-15);
    assert!((&m(Gate::T) * &m(Gate::TInverse)).distance(&id) < 1e-15);
    assert!((&m(Gate::S) * &m(Gate::SInverse)).distance(&id) < 1e-15);
    // Phase(φ) = e^(iφ/2)·Rz(φ); X = i·Rx(π).
    let phi = 0.9;
    assert!(m(Gate::Phase(phi)).distance(&m(Gate::Rz(phi)).scaled(cis(phi / 2.0))) < 1e-15);
    assert!(m(Gate::X).distance(&m(Gate::Rx(PI)).scaled(I)) < 1e-15);
    // H = i·R(π) about (x + z)/√2.
    let h = Gate::rotation([FRAC_1_SQRT_2, 0.0, FRAC_1_SQRT_2], PI).unwrap();
    assert!(m(Gate::H).distance(&h.matrix().scaled(I)) < 1e-15);
}

#[test]
fn the_two_qubit_gates_act_on_basis_states_as_defined() {
    // Index 2·first + second. CNOT: |10⟩ ↔ |11⟩.
    let cnot = Gate::Cnot.matrix();
    assert_eq!(cnot.at(3, 2), ONE);
    assert_eq!(cnot.at(2, 3), ONE);
    assert_eq!(cnot.at(1, 1), ONE);
    // SWAP: |01⟩ ↔ |10⟩.
    let swap = Gate::Swap.matrix();
    assert_eq!(swap.at(2, 1), ONE);
    assert_eq!(swap.at(1, 1), ZERO);
    // CZ and ControlledPhase touch only |11⟩.
    assert_eq!(Gate::Cz.matrix().at(3, 3), -ONE);
    let cp = Gate::ControlledPhase(0.6).matrix();
    assert!((cp.at(3, 3) - cis(0.6)).norm() < 1e-15);
    assert_eq!(cp.at(2, 2), ONE);
}

#[test]
fn malformed_gates_are_rejected() {
    assert!(Gate::rotation([0.0, 0.0, 0.0], 1.0).is_err());
    assert!(Gate::rotation([1.0, f64::NAN, 0.0], 1.0).is_err());
    assert!(Gate::rotation([1.0, 0.0, 0.0], f64::INFINITY).is_err());
    assert!(matches!(
        Gate::unitary(Gate::H.matrix()),
        Ok(Gate::Unitary1(_))
    ));
    assert!(matches!(
        Gate::unitary(Gate::Swap.matrix()),
        Ok(Gate::Unitary2(_))
    ));
    assert_eq!(
        Gate::unitary(Matrix::real([[1.0, 1.0], [0.0, 1.0]])),
        Err(Error::NotUnitary)
    );
    assert!(matches!(
        Gate::unitary(Matrix::identity(8)),
        Err(Error::WrongSize { .. })
    ));
    assert_eq!(Gate::Rx(f64::NAN).check(), Err(Error::NotFinite("angle")));
}
