//! Tests for `pauli.rs`: the one-pass form agrees with the full matrix.

use super::*;

#[test]
fn all_64_products_on_three_qubits_map_basis_states_as_their_matrices_do() {
    for code in 0..64usize {
        let factors: Vec<(usize, Pauli)> = (0..3)
            .map(|q| (q, Pauli::ALL[(code >> (2 * q)) & 3]))
            .collect();
        let p = PauliProduct::new(&factors).unwrap();
        let m = p.matrix(3);
        for k in 0..8 {
            for r in 0..8 {
                let expected = if r == k ^ p.flips() {
                    p.factor(k)
                } else {
                    ZERO
                };
                assert!(
                    (m.at(r, k) - expected).norm() < 1e-15,
                    "{factors:?}, {k} → {r}"
                );
            }
        }
    }
}

#[test]
fn the_paulis_satisfy_their_defining_relations() {
    let (x, y, z) = (Pauli::X.matrix(), Pauli::Y.matrix(), Pauli::Z.matrix());
    let id = Matrix::identity(2);
    // Each squares to I; Y = iXZ; X and Z anticommute.
    for p in [&x, &y, &z] {
        assert!((p * p).distance(&id) < 1e-15);
    }
    assert!(y.distance(&(&x * &z).scaled(I)) < 1e-15);
    assert!((&(&x * &z) + &(&z * &x)).distance(&Matrix::zeros(2)) < 1e-15);
}

#[test]
fn identity_factors_are_dropped_and_repeats_rejected() {
    let p = PauliProduct::new(&[(0, Pauli::I), (2, Pauli::Z)]).unwrap();
    assert_eq!(p.factors(), &[(2, Pauli::Z)]);
    assert_eq!(p.highest_qubit(), Some(2));
    assert_eq!(
        PauliProduct::new(&[(1, Pauli::X), (1, Pauli::Z)]),
        Err(Error::RepeatedQubit(1))
    );
    assert!(PauliProduct::new(&[(64, Pauli::X)]).is_err());
}
