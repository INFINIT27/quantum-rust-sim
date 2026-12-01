//! Tests for `state.rs`.

use super::*;
use crate::circuit::Gate;
use crate::linalg::Pauli;
use crate::support::{random_amplitudes, rng, times};

#[test]
fn a_new_state_is_all_zeros_within_the_size_limit() {
    let s = State::new(3).unwrap();
    assert_eq!(s.probabilities()[0], 1.0);
    assert!(matches!(
        State::new(MAX_STATE_QUBITS + 1),
        Err(Error::TooManyQubits { .. })
    ));
}

#[test]
fn amplitudes_are_normalised_and_checked() {
    let s = State::from_amplitudes(vec![Complex::new(3.0, 0.0), Complex::new(0.0, 4.0)]).unwrap();
    assert!((s.norm_squared() - 1.0).abs() < 1e-15);
    assert!((s.probability_of_one(0) - 0.64).abs() < 1e-15);
    assert!(State::from_amplitudes(vec![ONE; 3]).is_err());
    assert!(State::from_amplitudes(vec![ZERO; 2]).is_err());
}

#[test]
fn expectations_match_the_full_matrix() {
    let v = random_amplitudes(&mut rng(11), 3);
    let s = State::from_amplitudes(v.clone()).unwrap();
    for factors in [
        vec![(0, Pauli::Z)],
        vec![(1, Pauli::X), (2, Pauli::Y)],
        vec![(0, Pauli::Y), (1, Pauli::Y), (2, Pauli::Z)],
    ] {
        let p = PauliProduct::new(&factors).unwrap();
        let pv = times(&p.matrix(3), &v);
        let expected: Complex = v.iter().zip(&pv).map(|(a, b)| a.conj() * b).sum();
        assert!(
            (s.expectation(&p) - expected.re).abs() < 1e-14,
            "{factors:?}"
        );
    }
}

#[test]
fn measurement_follows_the_draw_and_collapses() {
    let mut s = State::new(2).unwrap();
    s.apply(&Gate::H.matrix(), &[0]);
    let mut one = s.clone();
    assert!(one.measure(0, 0.2));
    assert!((one.probability_of_one(0) - 1.0).abs() < 1e-15);
    assert!((one.norm_squared() - 1.0).abs() < 1e-15);
    assert!(!s.measure(0, 0.7));
    assert!(s.probability_of_one(0).abs() < 1e-15);
}

#[test]
fn reset_ends_in_zero_whatever_the_draw() {
    for u in [0.1, 0.9] {
        let mut s = State::new(1).unwrap();
        s.apply(&Gate::H.matrix(), &[0]);
        s.reset(0, u);
        assert!(s.probability_of_one(0).abs() < 1e-15);
    }
}

#[test]
fn one_of_the_operators_is_chosen_by_its_probability_and_renormalised() {
    // Decay with probability 0.3 from |1⟩: operators diag(1, √0.7) and √0.3·|0⟩⟨1|.
    let operators = vec![
        Matrix::real([[1.0, 0.0], [0.0, 0.7f64.sqrt()]]),
        Matrix::real([[0.0, 0.3f64.sqrt()], [0.0, 0.0]]),
    ];
    let excited = || {
        let mut s = State::new(1).unwrap();
        s.apply(&Gate::X.matrix(), &[0]);
        s
    };
    let mut stays = excited();
    assert_eq!(stays.apply_one_of(&operators, &[0], 0.69), 0);
    assert!((stays.probability_of_one(0) - 1.0).abs() < 1e-15);
    let mut decays = excited();
    assert_eq!(decays.apply_one_of(&operators, &[0], 0.71), 1);
    assert!(decays.probability_of_one(0).abs() < 1e-15);
    assert!((decays.norm_squared() - 1.0).abs() < 1e-15);
}

#[test]
fn a_draw_past_the_rounded_total_goes_to_the_last_operator_that_can_happen() {
    let operators = vec![
        Matrix::real([[1.0, 0.0], [0.0, 0.0]]),
        Matrix::real([[0.0, 0.0], [0.0, 1.0]]),
    ];
    let mut s = State::new(1).unwrap();
    assert_eq!(s.apply_one_of(&operators, &[0], 1.0), 0);
    assert!((s.norm_squared() - 1.0).abs() < 1e-15);
}
