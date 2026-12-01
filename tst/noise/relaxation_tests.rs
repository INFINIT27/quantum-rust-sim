//! Tests for `relaxation.rs`: the closed-form channel agrees with the master equation integrated
//! numerically, and with the solution derived in the module documentation.

use super::*;
use crate::linalg::{Complex, Pauli};
use crate::support::{apply_operators, integrate_master_equation, outer, random_amplitudes, rng};

/// The jump operators of the module documentation for this relaxation: decay, excitation and
/// pure dephasing, with `Γ = 1/T1`, `γ↑ = pΓ`, `γ↓ = (1 − p)Γ`, `γ_φ = 1/T2 − 1/(2T1)`.
fn jumps(r: &Relaxation) -> Vec<Matrix> {
    let gamma = 1.0 / r.t1_s();
    let p = r.excited_population();
    let (down, up) = ((1.0 - p) * gamma, p * gamma);
    let dephasing = 1.0 / r.t2_s() - gamma / 2.0;
    vec![
        Matrix::real([[0.0, down.sqrt()], [0.0, 0.0]]),
        Matrix::real([[0.0, 0.0], [up.sqrt(), 0.0]]),
        Pauli::Z
            .matrix()
            .scaled(Complex::new((dephasing / 2.0).sqrt(), 0.0)),
    ]
}

#[test]
fn the_channel_equals_the_master_equation_integrated_numerically() {
    let mut random = rng(1);
    let cases = [
        (50e-6, 100e-6, 0.0, 30e-6), // no pure dephasing, cold
        (50e-6, 30e-6, 0.0, 40e-6),  // T2 < T1
        (40e-6, 55e-6, 0.06, 25e-6), // warm
        (20e-6, 5e-6, 0.3, 60e-6),   // strong dephasing, long time
    ];
    for (t1, t2, p, t) in cases {
        let relaxation = Relaxation::new(t1, t2, p).unwrap();
        let rho = outer(&random_amplitudes(&mut random, 1));
        let numerical =
            integrate_master_equation(&Matrix::zeros(2), &jumps(&relaxation), &rho, t, 4_000);
        let closed = apply_operators(&relaxation.over(t).unwrap().operators(), &rho);
        assert!(
            closed.distance(&numerical) < 1e-11,
            "T1 {t1}, T2 {t2}, p {p}"
        );
    }
}

#[test]
fn populations_and_coherence_follow_the_derived_solution() {
    let (t1, t2, p, t) = (60e-6, 45e-6, 0.04, 17e-6);
    let channel = Relaxation::new(t1, t2, p).unwrap().over(t).unwrap();
    let c = Complex::new(0.21, -0.33);
    let rho = Matrix::new([
        [Complex::new(0.3, 0.0), c],
        [c.conj(), Complex::new(0.7, 0.0)],
    ]);
    let out = apply_operators(&channel.operators(), &rho);
    // d(t) = p + (d(0) − p)·e^(−t/T1), c(t) = c(0)·e^(−t/T2).
    let d = p + (0.7 - p) * (-t / t1).exp();
    assert!((out.at(1, 1).re - d).abs() < 1e-14);
    assert!((out.at(0, 0).re - (1.0 - d)).abs() < 1e-14);
    assert!((out.at(0, 1) - c * (-t / t2).exp()).norm() < 1e-14);
}

#[test]
fn relaxing_twice_is_relaxing_for_the_total_time() {
    let r = Relaxation::new(30e-6, 40e-6, 0.1).unwrap();
    let rho = outer(&random_amplitudes(&mut rng(2), 1));
    let twice = apply_operators(
        &r.over(7e-6).unwrap().operators(),
        &apply_operators(&r.over(11e-6).unwrap().operators(), &rho),
    );
    let once = apply_operators(&r.over(18e-6).unwrap().operators(), &rho);
    assert!(twice.distance(&once) < 1e-14);
}

#[test]
fn every_state_ends_at_the_equilibrium_population() {
    let r = Relaxation::new(10e-6, 15e-6, 0.2).unwrap();
    let rho = outer(&random_amplitudes(&mut rng(3), 1));
    let out = apply_operators(&r.over(1.0).unwrap().operators(), &rho);
    let equilibrium = Matrix::real([[0.8, 0.0], [0.0, 0.2]]);
    assert!(out.distance(&equilibrium) < 1e-12);
}

#[test]
fn t2_beyond_twice_t1_is_rejected_because_it_needs_negative_dephasing() {
    assert!(matches!(
        Relaxation::new(50e-6, 100.1e-6, 0.0),
        Err(Error::OutOfRange { name: "t2_s", .. })
    ));
    assert!(Relaxation::new(50e-6, 100e-6, 0.0).is_ok());
    assert!(Relaxation::new(0.0, 1e-6, 0.0).is_err());
    assert!(Relaxation::new(1e-6, -1.0, 0.0).is_err());
    assert!(Relaxation::new(1e-6, 1e-6, 1.5).is_err());
    assert!(Relaxation::new(1e-6, 1e-6, 0.0)
        .unwrap()
        .over(-1.0)
        .is_err());
}

#[test]
fn no_relaxation_and_no_time_change_nothing() {
    let rho = outer(&random_amplitudes(&mut rng(4), 1));
    let none = Relaxation::none().over(1.0).unwrap();
    assert!(apply_operators(&none.operators(), &rho).distance(&rho) < 1e-15);
    let instant = Relaxation::new(1e-6, 1e-6, 0.1).unwrap().over(0.0).unwrap();
    assert!(apply_operators(&instant.operators(), &rho).distance(&rho) < 1e-15);
}
