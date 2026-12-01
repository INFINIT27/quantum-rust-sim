//! Tests for `readout.rs`.

use super::*;

#[test]
fn recording_flips_only_below_the_flip_probability() {
    let r = ReadoutError::new(0.1, 0.3).unwrap();
    assert!(r.record(false, 0.05));
    assert!(!r.record(false, 0.15));
    assert!(!r.record(true, 0.25));
    assert!(r.record(true, 0.35));
    assert_eq!(r.flip(true), 0.3);
}

#[test]
fn scrambling_matches_the_definition_and_unscrambling_undoes_it() {
    let truth = [0.5, 0.1, 0.15, 0.25];
    let errors = [
        Some(ReadoutError::new(0.03, 0.08).unwrap()),
        Some(ReadoutError::new(0.1, 0.02).unwrap()),
    ];
    let recorded = scramble(&truth, &errors);
    // Recorded 00: each true outcome times the chance both bits read 0.
    let expected = 0.5 * 0.97 * 0.9 + 0.1 * 0.08 * 0.9 + 0.15 * 0.97 * 0.02 + 0.25 * 0.08 * 0.02;
    assert!((recorded[0] - expected).abs() < 1e-15);
    assert!((recorded.iter().sum::<f64>() - 1.0).abs() < 1e-15);
    let back = unscramble(&recorded, &errors).unwrap();
    for (a, b) in back.iter().zip(truth) {
        assert!((a - b).abs() < 1e-14);
    }
}

#[test]
fn perfect_or_absent_readout_changes_nothing() {
    let truth = [0.3, 0.7];
    assert_eq!(scramble(&truth, &[None]), truth.to_vec());
    assert_eq!(
        scramble(&truth, &[Some(ReadoutError::perfect())]),
        truth.to_vec()
    );
}

#[test]
fn bad_probabilities_and_uninformative_readouts_are_rejected() {
    assert!(ReadoutError::new(1.2, 0.0).is_err());
    assert!(ReadoutError::new(0.0, -0.1).is_err());
    let coin = ReadoutError::new(0.5, 0.5).unwrap();
    assert!(unscramble(&[0.5, 0.5], &[Some(coin)]).is_err());
}
