//! Tests for `thermal.rs`: the equilibrium population follows the canonical distribution.

use super::*;

#[test]
fn the_population_ratio_is_the_boltzmann_factor() {
    // A 5 GHz qubit at 50 mK: p₁/p₀ = e^(−hf/k_BT).
    let (f, t) = (5e9, 0.05);
    let p1 = excited_population(f, t).unwrap();
    let expected_ratio = (-PLANCK_J_S * f / (BOLTZMANN_J_PER_K * t)).exp();
    assert!((p1 / (1.0 - p1) - expected_ratio).abs() < 1e-12 * expected_ratio);
    // hf/k_BT ≈ 4.8 here, so about 0.8% excited: the right order for a cold superconducting qubit.
    assert!(p1 > 0.007 && p1 < 0.009, "{p1}");
}

#[test]
fn the_limits_are_zero_when_cold_and_one_half_when_hot() {
    assert_eq!(excited_population(5e9, 0.0).unwrap(), 0.0);
    assert!((excited_population(5e9, 1e9).unwrap() - 0.5).abs() < 1e-9);
    // Very cold: no overflow, just a vanishing population.
    assert_eq!(excited_population(5e9, 1e-6).unwrap(), 0.0);
}

#[test]
fn unphysical_inputs_are_rejected() {
    assert!(excited_population(0.0, 0.05).is_err());
    assert!(excited_population(-1.0, 0.05).is_err());
    assert!(excited_population(f64::INFINITY, 0.05).is_err());
    assert!(excited_population(5e9, -0.01).is_err());
    assert!(excited_population(5e9, f64::NAN).is_err());
}
