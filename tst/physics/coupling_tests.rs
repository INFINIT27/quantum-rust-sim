//! Tests for `coupling.rs`: the perturbative `ZZ` shift against the exact levels of the same
//! Hamiltonian.

use super::*;

/// The exact `ζ/2π` of the two-ladder Hamiltonian, in hertz.
///
/// The exchange keeps the total number of quanta, so the Hamiltonian splits into blocks: `|00⟩`
/// alone (level 0); `|10⟩, |01⟩` (one quantum); `|20⟩, |11⟩, |02⟩` (two quanta). No level above
/// `|2⟩` is reachable with two quanta, so these blocks are exact, not a truncation.
///
/// - One quantum: `[[f_A, g], [g, f_B]]`, levels `f̄ ± √(Δ²/4 + g²)` with `f̄ = (f_A + f_B)/2`; the
///   one that becomes `f_A` as `g → 0` takes the sign of `Δ`.
/// - Two quanta: `[[2f_A + α_A, √2g, 0], [√2g, f_A + f_B, √2g], [0, √2g, 2f_B + α_B]]`. The level
///   that becomes `f_A + f_B` is the root of its characteristic polynomial near there, found by
///   bisection.
fn exact_zz_hz(g: f64, fa: f64, fb: f64, alpha_a: f64, alpha_b: f64) -> f64 {
    let delta = fa - fb;
    let mean = (fa + fb) / 2.0;
    let split = (delta * delta / 4.0 + g * g).sqrt();
    let e10 = mean + delta.signum() * split;
    let e01 = mean - delta.signum() * split;
    let (d1, d2, d3) = (2.0 * fa + alpha_a, fa + fb, 2.0 * fb + alpha_b);
    let c = 2.0 * g * g; // (√2·g)²
                         // det(H − λ) for the tridiagonal block, expanded along the first row.
    let det = |l: f64| (d1 - l) * ((d2 - l) * (d3 - l) - c) - c * (d3 - l);
    // Half the distance to the nearer uncoupled neighbour: the root moves by about g²/gap, far
    // less than that, and no other root is that close.
    let reach = (d1 - d2).abs().min((d3 - d2).abs()) / 2.0;
    let (mut lo, mut hi) = (d2 - reach, d2 + reach);
    assert!(det(lo) * det(hi) < 0.0, "one root inside the bracket");
    for _ in 0..200 {
        let mid = (lo + hi) / 2.0;
        if det(lo) * det(mid) <= 0.0 {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    let e11 = (lo + hi) / 2.0;
    // E₀₀ = 0 exactly: |00⟩ couples to nothing.
    e11 - e10 - e01
}

// A typical pair: 5.00 and 5.15 GHz, both −300 MHz anharmonic. Gaps: |Δ| = 150 MHz,
// |Δ + α_A| = 450 MHz, |Δ − α_B| = 150 MHz.
const FA: f64 = 5.00e9;
const FB: f64 = 5.15e9;
const ALPHA: f64 = -300e6;

#[test]
fn the_zz_shift_from_perturbation_theory_matches_the_exact_levels() {
    // The relative error is the next order of the series, (g/gap)²: it shrinks fourfold each time
    // g halves; at the largest coupling allowed it is about two percent.
    let mut previous: Option<f64> = None;
    for g in [15e6, 7.5e6, 3.75e6, 1.875e6] {
        let ours = zz_shift_hz(g, FA, FB, ALPHA, ALPHA).unwrap();
        let exact = exact_zz_hz(g, FA, FB, ALPHA, ALPHA);
        let error = ((ours - exact) / exact).abs();
        assert!(
            error < 3.0 * (g / 150e6).powi(2),
            "g {g}: {ours} against {exact}"
        );
        if let Some(p) = previous {
            let ratio = p / error;
            assert!((3.8..4.2).contains(&ratio), "g {g}: shrank by {ratio}");
        }
        previous = Some(error);
    }
}

#[test]
fn evenly_spaced_levels_give_no_zz_shift() {
    // Coupled harmonic oscillators are again harmonic oscillators: their energies add, the shift
    // of |11⟩ is the sum of the shifts of |10⟩ and |01⟩, and ζ = 0 both ways.
    let g = 5e6;
    assert_eq!(zz_shift_hz(g, FA, FB, 0.0, 0.0).unwrap(), 0.0);
    assert!(exact_zz_hz(g, FA, FB, 0.0, 0.0).abs() < 1e-3);
}

#[test]
fn the_shift_grows_as_the_square_of_the_coupling_and_keeps_its_sign_under_swapping() {
    let one = zz_shift_hz(4e6, FA, FB, ALPHA, ALPHA).unwrap();
    let two = zz_shift_hz(8e6, FA, FB, ALPHA, ALPHA).unwrap();
    assert!((two / one - 4.0).abs() < 1e-12);
    // ζ is symmetric in the two qubits: (E₁₁ − E₁₀) − (E₀₁ − E₀₀) is the same read either way.
    let swapped = zz_shift_hz(4e6, FB, FA, -250e6, ALPHA).unwrap();
    let straight = zz_shift_hz(4e6, FA, FB, ALPHA, -250e6).unwrap();
    assert!((swapped - straight).abs() < 1e-9 * straight.abs());
}

#[test]
fn a_coupling_too_large_for_its_gaps_or_a_bad_number_is_refused() {
    // The smallest gap is 150 MHz, so 15 MHz is the limit.
    assert!(zz_shift_hz(15e6, FA, FB, ALPHA, ALPHA).is_ok());
    assert!(matches!(
        zz_shift_hz(16e6, FA, FB, ALPHA, ALPHA),
        Err(Error::OutOfRange { .. })
    ));
    // Equal frequencies: |10⟩ and |01⟩ are degenerate and mix completely.
    assert!(zz_shift_hz(1e6, FA, FA, ALPHA, ALPHA).is_err());
    assert!(zz_shift_hz(1e6, 0.0, FB, ALPHA, ALPHA).is_err());
    assert!(zz_shift_hz(f64::NAN, FA, FB, ALPHA, ALPHA).is_err());
    assert!(zz_shift_hz(1e6, FA, f64::INFINITY, ALPHA, ALPHA).is_err());
}
