//! Tests for `matrix.rs`.

use super::*;

fn c(re: f64, im: f64) -> Complex {
    Complex::new(re, im)
}

#[test]
fn the_product_matches_one_worked_by_hand() {
    let a = Matrix::new([[c(1.0, 0.0), c(0.0, 1.0)], [c(2.0, 0.0), ZERO]]);
    let b = Matrix::new([[ZERO, ONE], [c(1.0, -1.0), c(3.0, 0.0)]]);
    // Row 0: [1·0 + i·(1 − i), 1·1 + i·3] = [1 + i, 1 + 3i]. Row 1: [0, 2].
    let expected = Matrix::new([[c(1.0, 1.0), c(1.0, 3.0)], [ZERO, c(2.0, 0.0)]]);
    assert!((&a * &b).distance(&expected) < 1e-15);
}

#[test]
fn the_tensor_product_puts_the_left_factor_on_the_high_bit() {
    // X ⊗ I flips the high bit: |00⟩ (0) → |10⟩ (2), |01⟩ (1) → |11⟩ (3).
    let x = Matrix::real([[0.0, 1.0], [1.0, 0.0]]);
    let k = x.kron(&Matrix::identity(2));
    assert_eq!(k.at(2, 0), ONE);
    assert_eq!(k.at(3, 1), ONE);
    assert_eq!(k.at(1, 0), ZERO);
}

#[test]
fn adjoint_conjugate_trace_and_cis() {
    let a = Matrix::new([[c(1.0, 2.0), c(3.0, 4.0)], [c(5.0, 6.0), c(7.0, 8.0)]]);
    assert_eq!(a.adjoint().at(0, 1), c(5.0, -6.0));
    assert_eq!(a.conjugate().at(0, 1), c(3.0, -4.0));
    assert_eq!(a.trace(), c(8.0, 10.0));
    assert!((cis(std::f64::consts::FRAC_PI_2) - I).norm() < 1e-15);
}

#[test]
fn unitary_and_zero_are_recognised() {
    let r = std::f64::consts::FRAC_1_SQRT_2;
    assert!(Matrix::real([[r, r], [r, -r]]).is_unitary(1e-12));
    assert!(!Matrix::real([[1.0, 1.0], [0.0, 1.0]]).is_unitary(1e-12));
    assert!(Matrix::zeros(3).is_zero());
    assert!(!Matrix::identity(2).is_zero());
    assert!(!Matrix::real([[f64::NAN, 0.0], [0.0, 1.0]]).is_finite());
}

#[test]
fn the_determinant_by_elimination_matches_its_expansion_and_multiplies() {
    // 2×2 by hand: ad − bc.
    let m = Matrix::new([
        [Complex::new(1.0, 2.0), Complex::new(3.0, 0.0)],
        [Complex::new(0.0, -1.0), Complex::new(2.0, 1.0)],
    ]);
    let by_hand = m.at(0, 0) * m.at(1, 1) - m.at(0, 1) * m.at(1, 0);
    assert!((m.determinant() - by_hand).norm() < 1e-14);
    // A swap of two rows (the SWAP gate exchanges |01⟩ and |10⟩) has −1; a zero row has 0.
    assert!((crate::circuit::Gate::Swap.matrix().determinant() + ONE).norm() < 1e-15);
    assert_eq!(Matrix::zeros(3).determinant(), ZERO);
    // det(AB) = det A · det B, on random matrices; and every unitary has |det| = 1.
    let mut r = crate::support::rng(31);
    for _ in 0..20 {
        let a = crate::support::random_unitary(&mut r, 4).scaled(Complex::new(1.5, -0.5));
        let b = crate::support::random_unitary(&mut r, 4);
        let product = (&a * &b).determinant();
        assert!((product - a.determinant() * b.determinant()).norm() < 1e-12);
        assert!((b.determinant().norm() - 1.0).abs() < 1e-13);
    }
    // The transpose swaps rows and columns.
    assert_eq!(m.transpose().at(0, 1), m.at(1, 0));
}
