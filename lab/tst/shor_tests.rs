//! Tests for `shor.rs`: the number theory against hand-worked cases, and the whole algorithm on the
//! example's exact outcomes.

use quantum_sim::lang::compile;
use quantum_sim::{Engine, Exact, Program};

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
