//! Tests for `channel.rs`: depolarizing noise is what its definition says, the coupling is the
//! Schrödinger evolution of its Hamiltonian, and malformed channels are rejected.

use proptest::prelude::*;

use super::*;
use crate::support::{apply_operators, exp, outer, random_amplitudes, rng};

/// A random mixed state on `n` qubits: an even mix of three random pure states.
fn mixed(seed: u64, n: usize) -> Matrix {
    let mut r = rng(seed);
    (0..3).fold(Matrix::zeros(1 << n), |s, _| {
        &s + &outer(&random_amplitudes(&mut r, n)).scaled(Complex::new(1.0 / 3.0, 0.0))
    })
}

#[test]
fn depolarizing_is_replacement_by_the_completely_mixed_state() {
    for (n, p) in [(1, 0.0), (1, 0.37), (1, 1.0), (2, 0.12), (2, 1.0)] {
        let d = (1 << n) as f64;
        let rho = mixed(10 + n as u64, n);
        let ours = apply_operators(&Channel::depolarizing(n, p).unwrap().operators(), &rho);
        let definition = &rho.scaled(Complex::new(1.0 - p, 0.0))
            + &Matrix::identity(1 << n).scaled(rho.trace() * (p / d));
        assert!(ours.distance(&definition) < 1e-15, "{n} qubits, p {p}");
    }
}

#[test]
fn pauli_noise_applies_each_pauli_with_its_probability() {
    let rho = mixed(20, 1);
    let ours = apply_operators(&Channel::pauli(0.1, 0.2, 0.05).unwrap().operators(), &rho);
    let sandwich = |p: Pauli| &(&p.matrix() * &rho) * &p.matrix();
    let expected = [
        rho.scaled(Complex::new(0.65, 0.0)),
        sandwich(Pauli::X).scaled(Complex::new(0.1, 0.0)),
        sandwich(Pauli::Y).scaled(Complex::new(0.2, 0.0)),
        sandwich(Pauli::Z).scaled(Complex::new(0.05, 0.0)),
    ]
    .iter()
    .fold(Matrix::zeros(2), |s, t| &s + t);
    assert!(ours.distance(&expected) < 1e-15);
}

#[test]
fn pauli_pair_puts_entry_a_b_on_the_first_then_the_second_qubit() {
    let mut probabilities = [[0.0; 4]; 4];
    probabilities[1][3] = 1.0; // X on the first qubit, Z on the second.
    let channel = Channel::pauli_pair(&probabilities).unwrap();
    let Form::Mixture { unitaries, .. } = channel.form() else {
        panic!("Pauli noise is a mixture");
    };
    let expected = Pauli::X.matrix().kron(&Pauli::Z.matrix());
    assert!(unitaries[0].distance(&expected) < 1e-15);
}

#[test]
fn the_coupling_is_the_evolution_of_its_hamiltonian() {
    let (zeta, t) = (2.0 * std::f64::consts::PI * 80e3, 2.5e-6);
    let channel = Channel::zz_coupling(zeta, t).unwrap();
    let Form::Mixture { unitaries, .. } = channel.form() else {
        panic!("the coupling is a unitary");
    };
    // exp(−iHt/ħ) with H/ħ = (ζ/4)·Z⊗Z, by the series.
    let zz = Pauli::Z.matrix().kron(&Pauli::Z.matrix());
    let expected = exp(&zz.scaled(Complex::new(0.0, -zeta * t / 4.0)));
    assert!(unitaries[0].distance(&expected) < 1e-13);
    // |11⟩ gains −ζt relative to the others.
    let arg = |i: usize| unitaries[0].at(i, i).arg();
    let relative = arg(3) - arg(2) - arg(1) + arg(0);
    let off = (relative + zeta * t).rem_euclid(std::f64::consts::TAU);
    assert!(off < 1e-12 || std::f64::consts::TAU - off < 1e-12);
}

#[test]
fn a_mixture_drops_zero_weights_and_marks_the_identity() {
    let channel = Channel::pauli(0.1, 0.0, 0.05).unwrap();
    let Form::Mixture {
        weights, identity, ..
    } = channel.form()
    else {
        panic!("Pauli noise is a mixture");
    };
    assert_eq!(weights.len(), 3);
    assert_eq!(identity, &vec![true, false, false]);
}

#[test]
fn malformed_channels_are_rejected() {
    assert_eq!(
        Channel::kraus(vec![Matrix::identity(2).scaled(Complex::new(0.9, 0.0))]),
        Err(Error::NotProbabilityPreserving)
    );
    assert!(Channel::kraus(vec![Matrix::identity(2), Matrix::identity(4)]).is_err());
    assert!(Channel::kraus(vec![Matrix::identity(8)]).is_err());
    assert!(Channel::pauli(0.5, 0.5, 0.5).is_err());
    assert!(matches!(
        Channel::mixture(&[0.5, 0.4], vec![Matrix::identity(2), Pauli::X.matrix()]),
        Err(Error::ProbabilitiesDoNotSumToOne(_))
    ));
    assert!(Channel::mixture(&[], vec![]).is_err());
    assert!(Channel::unitary(Matrix::real([[1.0, 1.0], [0.0, 1.0]])).is_err());
    assert!(Channel::depolarizing(1, 1.01).is_err());
    assert!(Channel::depolarizing(3, 0.1).is_err());
    assert!(Channel::zz_coupling(f64::NAN, 1.0).is_err());
    assert!(Channel::zz_coupling(1.0, -1.0).is_err());
}

proptest! {
    #[test]
    fn every_channel_preserves_probability_over_its_whole_range(
        px in 0.0..0.33f64, py in 0.0..0.33f64, pz in 0.0..0.33f64,
        p in 0.0..=1.0f64, t1 in 1e-6..1e-3f64, ratio in 0.01..=2.0f64,
        population in 0.0..=1.0f64, time in 0.0..1e-2f64,
    ) {
        let channels = [
            Channel::pauli(px, py, pz).unwrap(),
            Channel::depolarizing(1, p).unwrap(),
            Channel::depolarizing(2, p).unwrap(),
            Channel::zz_coupling(3e5, time).unwrap(),
            crate::noise::Relaxation::new(t1, ratio * t1, population).unwrap().over(time).unwrap(),
        ];
        for channel in &channels {
            prop_assert!(channel.preserves_probability(1e-12), "{:?}", channel);
        }
    }
}
