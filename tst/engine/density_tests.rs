//! Tests for `density.rs`: the kernels on `2n` qubits agree with full-matrix algebra.

use super::*;
use crate::circuit::Gate;
use crate::linalg::Pauli;
use crate::noise::Relaxation;
use crate::support::{
    apply_operators, full_operator, outer, random_amplitudes, random_unitary_one,
    random_unitary_two, rng,
};

/// A random mixed state: an even mix of three random pure states, as a `Density` and a matrix.
fn mixed(seed: u64, n: usize) -> (Density, Matrix) {
    let mut r = rng(seed);
    let mut rho = Density::zero(n).unwrap();
    let mut full = Matrix::zeros(1 << n);
    for _ in 0..3 {
        let v = random_amplitudes(&mut r, n);
        rho.add_state(&State::from_amplitudes(v.clone()).unwrap(), 1.0 / 3.0);
        full = &full + &outer(&v).scaled(Complex::new(1.0 / 3.0, 0.0));
    }
    (rho, full)
}

#[test]
fn sandwiching_matches_m_rho_m_dagger() {
    let mut r = rng(21);
    let (rho, full) = mixed(22, 3);
    for qubits in [vec![0], vec![2], vec![0, 2], vec![2, 1]] {
        let m = if qubits.len() == 1 {
            random_unitary_one(&mut r)
        } else {
            random_unitary_two(&mut r)
        };
        let mut ours = rho.clone();
        ours.sandwich(&m, &qubits);
        let u = full_operator(&m, &qubits, 3);
        let expected = &(&u * &full) * &u.adjoint();
        assert!(ours.to_matrix().distance(&expected) < 1e-14, "{qubits:?}");
    }
}

#[test]
fn a_channel_matches_the_sum_over_its_operators() {
    let (rho, full) = mixed(23, 2);
    let channels = [
        (
            Relaxation::new(30e-6, 45e-6, 0.05)
                .unwrap()
                .over(7e-6)
                .unwrap(),
            vec![1],
        ),
        (Channel::depolarizing(2, 0.2).unwrap(), vec![1, 0]),
        (Channel::pauli(0.1, 0.05, 0.2).unwrap(), vec![0]),
    ];
    for (channel, qubits) in channels {
        let mut ours = rho.clone();
        ours.apply_channel(&channel, &qubits);
        let operators: Vec<Matrix> = channel
            .operators()
            .iter()
            .map(|k| full_operator(k, &qubits, 2))
            .collect();
        assert!(
            ours.to_matrix()
                .distance(&apply_operators(&operators, &full))
                < 1e-14
        );
        assert!((ours.trace() - 1.0).abs() < 1e-14);
    }
}

#[test]
fn reset_and_keeping_an_outcome_do_what_they_say() {
    let (rho, _) = mixed(24, 2);
    let p1 = rho.probability_of_one(1);
    let mut kept = rho.clone();
    kept.keep_outcome(1, true);
    assert!((kept.trace() - p1).abs() < 1e-15);
    let mut reset = rho.clone();
    reset.reset(1);
    assert!(reset.probability_of_one(1).abs() < 1e-15);
    assert!((reset.trace() - 1.0).abs() < 1e-14);
    // Resetting qubit 1 leaves qubit 0's own state alone.
    assert!(reset.reduce_to(&[0]).distance(&rho.reduce_to(&[0])) < 1e-14);
}

#[test]
fn expectation_purity_and_overlap_match_their_definitions() {
    let (rho, full) = mixed(25, 2);
    let p = PauliProduct::new(&[(0, Pauli::Y), (1, Pauli::X)]).unwrap();
    assert!((rho.expectation(&p) - (&p.matrix(2) * &full).trace().re).abs() < 1e-14);
    assert!((rho.purity() - (&full * &full).trace().re).abs() < 1e-14);

    let mut bell = State::new(2).unwrap();
    bell.apply(&Gate::H.matrix(), &[0]);
    bell.apply(&Gate::Cnot.matrix(), &[0, 1]);
    let pure = Density::from_state(&bell).unwrap();
    assert!((pure.purity() - 1.0).abs() < 1e-15);
    assert!((pure.overlap(&bell) - 1.0).abs() < 1e-15);
    // Each half of an entangled pair alone is completely mixed.
    assert!((pure.reduce_to(&[1]).purity() - 0.5).abs() < 1e-15);
}

#[test]
fn reduce_to_orders_the_kept_qubits_as_listed() {
    // |q₂q₁q₀⟩ = |110⟩. Keeping [2, 0]: new qubit 0 is old 2 (= 1), new qubit 1 is old 0 (= 0),
    // so the result is index 1.
    let mut s = State::new(3).unwrap();
    s.apply(&Gate::X.matrix(), &[1]);
    s.apply(&Gate::X.matrix(), &[2]);
    let kept = Density::from_state(&s).unwrap().reduce_to(&[2, 0]);
    assert!((kept.at(1, 1).re - 1.0).abs() < 1e-15);
}

#[test]
fn the_size_limit_is_enforced() {
    assert!(matches!(
        Density::new(MAX_DENSITY_QUBITS + 1),
        Err(Error::TooManyQubits { .. })
    ));
}
