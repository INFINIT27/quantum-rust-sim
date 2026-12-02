//! Tests for `shor.rs`: the number theory against hand-worked cases, and the whole algorithm on the
//! example's exact outcomes.

use quantum_sim::lang::compile;
use quantum_sim::{Engine, Exact, Program, Trajectories};

use super::*;
use crate::examples::Example;

#[test]
fn gcd_and_modular_powers_match_hand_computation() {
    assert_eq!(gcd(15, 6), 3);
    assert_eq!(gcd(7, 15), 1);
    assert_eq!(gcd(0, 9), 9);
    // 7, 49 = 4, 28 = 13, 91 = 1 (mod 15): the period of 7 is 4.
    let powers: Vec<u64> = (1..=4).map(|e| mod_pow(7, e, 15)).collect();
    assert_eq!(powers, vec![7, 4, 13, 1]);
    assert_eq!(mod_pow(5, 36, 247), 1, "the period of 5 mod 247 divides 36");
    assert_eq!(mod_pow(u64::MAX - 1, 2, u64::MAX), 1, "no overflow");
}

#[test]
fn convergents_follow_the_continued_fraction() {
    // 6/8 = 0 + 1/(1 + 1/3): convergents 0/1, 1/1, 3/4.
    assert_eq!(convergents(6, 8), vec![(0, 1), (1, 1), (3, 4)]);
    // 415/93 = 4 + 1/(2 + 1/(6 + 1/7)): convergents 4, 9/2, 58/13, 415/93.
    assert_eq!(
        convergents(415, 93),
        vec![(4, 1), (9, 2), (58, 13), (415, 93)]
    );
}

#[test]
fn each_outcome_of_the_example_gives_the_period_it_should() {
    // m/8 = 2/8 = 1/4 and 6/8 = 3/4 give r = 4 at once. 4/8 = 1/2 gives the divisor 2, which
    // fails (7² = 4 mod 15), so its multiple 4 is tried and works. 0 says nothing.
    assert_eq!(period_from_outcome(2, 3, 15, 7), Some(((1, 4), 4)));
    assert_eq!(period_from_outcome(6, 3, 15, 7), Some(((3, 4), 4)));
    assert_eq!(period_from_outcome(4, 3, 15, 7), Some(((1, 2), 4)));
    assert_eq!(period_from_outcome(0, 3, 15, 7), None);
}

#[test]
fn an_even_period_splits_n_unless_the_half_power_is_minus_one() {
    // 7² = 4: gcd(3, 15) = 3 and gcd(5, 15) = 5.
    assert_eq!(factors_from_period(4, 15, 7), Some((3, 5)));
    // 14 = −1 mod 15 has period 2 and 14¹ = −1: no factor.
    assert_eq!(factors_from_period(2, 15, 14), None);
    assert_eq!(factors_from_period(3, 15, 7), None, "odd");
    // The notebook's case, done properly: 5 has period 36 mod 247 = 13 × 19.
    assert_eq!(factors_from_period(36, 247, 5), Some((13, 19)));
}

#[test]
fn the_answer_lists_each_factorisation_found_once() {
    // The example: three outcomes give 3 × 5, one gives nothing. The answer says it once.
    let compiled = compile(Example::Shor15.source()).unwrap();
    let outcomes = Exact.outcomes(&Program::ideal(&compiled.circuit)).unwrap();
    assert_eq!(factorisations(&readings(&outcomes, 15, 7)), vec![(3, 5)]);
    // 105 = 3 · 5 · 7 splits in more than one way; each split is listed once, smaller first.
    let reading = |outcome, factors| Reading {
        outcome,
        probability: 0.25,
        period: None,
        factors,
    };
    let mixed = [
        reading(1, Some((5, 21))),
        reading(2, None),
        reading(3, Some((3, 35))),
        reading(4, Some((5, 21))),
    ];
    assert_eq!(factorisations(&mixed), vec![(3, 35), (5, 21)]);
    assert!(factorisations(&[reading(0, None)]).is_empty());
}

#[test]
fn unusable_inputs_are_explained() {
    assert!(check_inputs(15, 7).is_ok());
    assert!(check_inputs(16, 7).unwrap_err().contains("odd"));
    assert!(check_inputs(15, 1).unwrap_err().contains("between 2"));
    assert!(check_inputs(15, 6).unwrap_err().contains("15 = 3 × 5"));
}

#[test]
fn the_example_factors_15_three_times_in_four() {
    let compiled = compile(Example::Shor15.source()).unwrap();
    let outcomes = Exact.outcomes(&Program::ideal(&compiled.circuit)).unwrap();
    let all = readings(&outcomes, 15, 7);
    assert_eq!(all.len(), 4);
    let factored: f64 = all
        .iter()
        .filter(|r| r.factors == Some((3, 5)))
        .map(|r| r.probability)
        .sum();
    assert!((factored - 0.75).abs() < 1e-12);
    let zero = all.iter().find(|r| r.outcome == 0).unwrap();
    assert!(zero.period.is_none() && zero.factors.is_none());
}

#[test]
fn the_period_comes_from_the_measurement_not_from_a_search() {
    // 2 has period 6 mod 21. Outcome 1 of 8 is 1/8: its convergents are 0/1, which says nothing,
    // and 1/8, whose multiples 8 and 16 do not give 1. A search of every exponent up to 21 would
    // find 6 anyway; reading the measurement does not, so no period is claimed.
    assert_eq!(mod_pow(2, 6, 21), 1);
    assert_eq!(period_from_outcome(1, 3, 21, 2), None);
    // 2 has period 10 mod 11. Outcome 8 of 16 is 1/2, and reaching 10 from 2 takes five times
    // the denominator, past `SHOR_MAX_MULTIPLE`: also not claimed.
    assert_eq!(mod_pow(2, 10, 11), 1);
    assert_eq!(period_from_outcome(8, 4, 11, 2), None);
}

#[test]
fn a_multiple_of_the_period_is_reduced_to_the_period() {
    // Outcome 1 of 8 for 7 mod 15: 1/8 gives 8, a multiple of the period 4, reduced to 4.
    assert_eq!(period_from_outcome(1, 3, 15, 7), Some(((1, 8), 4)));
    assert_eq!(smallest_exponent_dividing(36, 247, 5), 36);
    assert_eq!(smallest_exponent_dividing(72, 247, 5), 36);
    assert_eq!(smallest_exponent_dividing(12, 15, 7), 4);
}

// ---- Shor's circuit for any N ----------------------------------------------------------------

/// Statistical comparisons allow five standard errors, so a seeded test always passes or always
/// fails (`CONTRIBUTING.md`, section 2).
const SIGMAS: f64 = 5.0;

#[test]
fn a_modular_inverse_undoes_multiplication_and_exists_only_without_a_shared_factor() {
    for n in 2..60u64 {
        for a in 0..n {
            match mod_inverse(a, n) {
                Some(x) => {
                    assert!(x < n);
                    assert_eq!(a * x % n, 1, "{a}·{x} mod {n}");
                }
                None => assert_ne!(gcd(a, n), 1, "{a} mod {n} has an inverse"),
            }
        }
    }
    // By hand: 2·11 = 22 = 1 (mod 21), and 16·4 = 64 = 1 (mod 21).
    assert_eq!(mod_inverse(2, 21), Some(11));
    assert_eq!(mod_inverse(16, 21), Some(4));
}

#[test]
fn each_round_multiplies_by_a_to_the_power_it_stands_for() {
    // Round l of t applies U^(2^p) with p = t − 1 − l, highest power first, so its constant is
    // a^(2^p) mod N. Checked against mod_pow, which multiplies by repeated squaring of a itself.
    let rounds = round_constants(21, 2, 10);
    assert_eq!(rounds.len(), 10);
    for (l, &(p, factor, inverse)) in rounds.iter().enumerate() {
        assert_eq!(p, 9 - l);
        assert_eq!(factor, mod_pow(2, 1 << p, 21), "p = {p}");
        assert_eq!(factor * inverse % 21, 1);
    }
    // By hand: 2, 4, 16, then 16² = 256 = 4 (mod 21), so 4 and 16 alternate.
    let factors: Vec<u64> = rounds.iter().rev().map(|r| r.1).collect();
    assert_eq!(factors, [2, 4, 16, 4, 16, 4, 16, 4, 16, 4]);
}

/// Probability that phase estimation with `t` counting bits reads `m` when the phase is `phi`.
///
/// After the controlled powers, counting qubit `k` holds `(|0⟩ + e^(2πi·φ·2ᵏ)|1⟩)/√2`, so the
/// register is `2^(−t/2)·Σₓ e^(2πi·φ·x)|x⟩`. The inverse Fourier transform takes `|x⟩` to
/// `2^(−t/2)·Σₘ e^(−2πi·x·m/2ᵗ)|m⟩`, so the amplitude of `m` is
/// `(1/2ᵗ)·Σₓ e^(2πi·x·(φ − m/2ᵗ))`, a sum over `x` from 0 to `2ᵗ − 1`, and its square is the
/// probability. Summed here term by term, as the definition says.
fn phase_estimation_probability(phi: f64, m: u64, t: usize) -> f64 {
    let size = (1u64 << t) as f64;
    let delta = phi - m as f64 / size;
    let (mut re, mut im) = (0.0, 0.0);
    for x in 0..1u64 << t {
        let angle = 2.0 * std::f64::consts::PI * x as f64 * delta;
        re += angle.cos();
        im += angle.sin();
    }
    (re * re + im * im) / (size * size)
}

#[test]
fn one_counting_qubit_read_round_by_round_gives_the_distribution_of_phase_estimation() {
    // The simplest U with a known phase: a phase gate, whose state |1⟩ it multiplies by
    // e^(2πi·φ). Its power U^(2^p), controlled by c, is a controlled phase of 2π·φ·2^p. The rounds
    // are the ones `program` writes, so this checks the reading of the phase alone, exactly, on
    // the exact engine, for phases that t bits hold exactly and phases they do not.
    let t = 5;
    for (num, den) in [(1u64, 3u64), (3, 10), (5, 8), (123, 1000), (0, 1)] {
        let phi = num as f64 / den as f64;
        let mut source = format!("qubit c, target\nbit m[{t}]\ntarget.x\n");
        for l in 0..t {
            let p = t - 1 - l;
            let power = format!("c.controlled_phase(target, 2pi * {num} / {den} * 2^{p})");
            source += &counting_round(l, t, &power);
        }
        let compiled = compile(&source).unwrap();
        let o = Exact.outcomes(&Program::ideal(&compiled.circuit)).unwrap();
        for m in 0..1u64 << t {
            let expected = phase_estimation_probability(phi, m, t);
            assert!(
                (o.probability(m) - expected).abs() < 1e-9,
                "φ = {num}/{den}, m = {m}: {} against {expected}",
                o.probability(m)
            );
        }
    }
}

#[test]
fn the_program_has_two_n_plus_three_qubits_and_leaves_out_multiplying_by_one() {
    let compiled = compile(&program(21, 2).unwrap()).unwrap();
    assert_eq!(compiled.circuit.num_qubits(), 2 * 5 + 3);
    assert_eq!(compiled.bit_names.len(), 10, "2·5 counting rounds");
    // 7 has period 4 mod 15, so 7^(2^p) = 1 for p ≥ 2: of eight rounds, only p = 1 and p = 0
    // multiply.
    let compiled = compile(&program(15, 7).unwrap()).unwrap();
    let multiplies = compiled
        .gate_calls
        .iter()
        .filter(|call| call.name == "c_mult_mod")
        .count();
    assert_eq!(multiplies, 2);
    assert!(program(129, 2).unwrap_err().contains("at most 7 bits"));
    assert!(program(21, 7).unwrap_err().contains("21 = 7 × 3"));
}

#[test]
fn the_program_for_15_lands_only_on_the_four_peaks_and_factors_15() {
    // 7 has period 4 mod 15, and 4 divides 2^8, so phase estimation reads m = 256·s/4 exactly:
    // every shot is 0, 64, 128 or 192, a quarter each, and all but 0 give 3 × 5.
    let compiled = compile(&program(15, 7).unwrap()).unwrap();
    let shots = 24;
    let o = Trajectories { shots, seed: 15 }
        .outcomes(&Program::ideal(&compiled.circuit))
        .unwrap();
    assert!(o
        .probabilities
        .keys()
        .all(|m| [0, 64, 128, 192].contains(m)));
    for m in [0, 64, 128, 192] {
        let error = (0.25f64 * 0.75 / shots as f64).sqrt();
        assert!((o.probability(m) - 0.25).abs() <= SIGMAS * error, "m = {m}");
    }
    assert_eq!(factorisations(&readings(&o, 15, 7)), [(3, 5)]);
}

#[test]
#[ignore = "about a minute in a release build: cargo test --release -p quantum-lab -- --ignored"]
fn the_program_for_21_reads_the_period_6_as_phase_estimation_predicts_and_factors_21() {
    // 2 has period r = 6 mod 21, which does not divide 2^10, so the peaks are spread. The work
    // register starts at |1⟩ = (1/√r)·Σₛ|uₛ⟩, an even mix of U's eigenstates, whose phases are s/r;
    // different s leave the work register in orthogonal states, so their probabilities add:
    // P(m) = (1/r)·Σₛ P(m | φ = s/r). Compared with the trajectory engine through two numbers:
    // the probability that an outcome factors 21, and that it is the nearest whole number to a
    // peak 1024·s/6.
    let (n, a, r, t) = (21u64, 2u64, 6u64, 10usize);
    assert_eq!(mod_pow(a, r, n), 1);
    let predicted = |m: u64| -> f64 {
        (0..r)
            .map(|s| phase_estimation_probability(s as f64 / r as f64, m, t))
            .sum::<f64>()
            / r as f64
    };
    let nearest: Vec<u64> = (0..r)
        .map(|s| ((1u64 << t) as f64 * s as f64 / r as f64).round() as u64)
        .collect();
    let factors_21 = |m: u64| {
        period_from_outcome(m, t, n, a)
            .and_then(|(_, r)| factors_from_period(r, n, a))
            .is_some()
    };
    let expected_factored: f64 = (0..1u64 << t)
        .filter(|&m| factors_21(m))
        .map(predicted)
        .sum();
    let expected_peaks: f64 = nearest.iter().map(|&m| predicted(m)).sum();
    let compiled = compile(&program(n, a).unwrap()).unwrap();
    let shots = 300;
    let o = Trajectories { shots, seed: 21 }
        .outcomes(&Program::ideal(&compiled.circuit))
        .unwrap();
    let all = readings(&o, n, a);
    let factored: f64 = all
        .iter()
        .filter(|r| r.factors.is_some())
        .map(|r| r.probability)
        .sum();
    let peaks: f64 = nearest.iter().map(|&m| o.probability(m)).sum();
    for (name, sampled, expected) in [
        ("factored", factored, expected_factored),
        ("on a peak", peaks, expected_peaks),
    ] {
        let error = (expected * (1.0 - expected) / shots as f64).sqrt();
        assert!(
            (sampled - expected).abs() <= SIGMAS * error,
            "{name}: {sampled} against {expected}"
        );
    }
    assert_eq!(factorisations(&all), [(3, 7)]);
}
