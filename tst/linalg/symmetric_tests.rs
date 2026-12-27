use rand::Rng;

use super::*;
use crate::support::rng;

/// `OᵀAO`, for `O` and `A` given row by row.
fn conjugated(a: &[Vec<f64>], o: &[Vec<f64>]) -> Vec<Vec<f64>> {
    let n = a.len();
    (0..n)
        .map(|i| {
            (0..n)
                .map(|j| {
                    (0..n)
                        .map(|r| o[r][i] * (0..n).map(|c| a[r][c] * o[c][j]).sum::<f64>())
                        .sum()
                })
                .collect()
        })
        .collect()
}

/// The largest off-diagonal entry.
fn off_diagonal(a: &[Vec<f64>]) -> f64 {
    let n = a.len();
    (0..n)
        .flat_map(|i| (0..n).filter(move |&j| j != i).map(move |j| (i, j)))
        .map(|(i, j)| a[i][j].abs())
        .fold(0.0, f64::max)
}

/// A random symmetric matrix with entries in `[−1, 1]`.
fn random_symmetric(r: &mut impl Rng, n: usize) -> Vec<Vec<f64>> {
    let mut a = vec![vec![0.0; n]; n];
    for i in 0..n {
        for j in i..n {
            let x = 2.0 * r.gen::<f64>() - 1.0;
            a[i][j] = x;
            a[j][i] = x;
        }
    }
    a
}

/// `Q·diag(values)·Qᵀ` for a random orthogonal `Q` (Jacobi rotations by random angles).
fn with_eigenvalues(r: &mut impl Rng, values: &[f64]) -> (Vec<Vec<f64>>, Vec<Vec<f64>>) {
    let n = values.len();
    let mut q: Vec<Vec<f64>> = (0..n)
        .map(|i| (0..n).map(|j| if i == j { 1.0 } else { 0.0 }).collect())
        .collect();
    for _ in 0..20 {
        let p = r.gen_range(0..n);
        let s = (p + r.gen_range(1..n)) % n;
        let (sn, cs) = (r.gen::<f64>() * 6.3).sin_cos();
        for row in q.iter_mut() {
            let (x, y) = (row[p], row[s]);
            row[p] = cs * x - sn * y;
            row[s] = sn * x + cs * y;
        }
    }
    let a = (0..n)
        .map(|i| {
            (0..n)
                .map(|j| (0..n).map(|k| q[i][k] * values[k] * q[j][k]).sum())
                .collect()
        })
        .collect();
    (a, q)
}

#[test]
fn jacobi_rotations_diagonalise_a_symmetric_matrix_with_orthogonal_eigenvectors() {
    let mut r = rng(11);
    for n in 1..=6 {
        for _ in 0..20 {
            let a = random_symmetric(&mut r, n);
            let e = eigen_symmetric(&a).unwrap();
            let d = conjugated(&a, &e.vectors);
            assert!(off_diagonal(&d) < 1e-13, "{d:?}");
            for k in 0..n {
                assert!((d[k][k] - e.values[k]).abs() < 1e-13);
            }
            // The eigenvectors are at right angles and of length 1: OᵀO = I.
            let identity: Vec<Vec<f64>> = (0..n)
                .map(|i| (0..n).map(|j| if i == j { 1.0 } else { 0.0 }).collect())
                .collect();
            let oto = conjugated(&identity, &e.vectors);
            for (i, row) in oto.iter().enumerate() {
                for (j, x) in row.iter().enumerate() {
                    let want = if i == j { 1.0 } else { 0.0 };
                    assert!((x - want).abs() < 1e-13);
                }
            }
        }
    }
    // Eigenvalues known in advance, two of them equal: the same values come back.
    let (a, _) = with_eigenvalues(&mut r, &[3.0, -1.0, -1.0, 0.5]);
    let mut values = eigen_symmetric(&a).unwrap().values;
    values.sort_by(f64::total_cmp);
    for (got, want) in values.iter().zip([-1.0, -1.0, 0.5, 3.0]) {
        assert!((got - want).abs() < 1e-13, "{values:?}");
    }
}

#[test]
fn two_commuting_matrices_share_eigenvectors_even_where_one_repeats_an_eigenvalue() {
    let mut r = rng(12);
    for _ in 0..50 {
        // A and B built from the same eigenvectors commute. A repeats an eigenvalue, so its own
        // eigenvectors are not unique there and need not be B's: only B's block can decide them.
        let q_values = [1.0, 1.0, -0.4, 2.0];
        let (a, q) = with_eigenvalues(&mut r, &q_values);
        let b_values = [0.3, -0.8, 0.1, 0.9];
        let b: Vec<Vec<f64>> = (0..4)
            .map(|i| {
                (0..4)
                    .map(|j| (0..4).map(|k| q[i][k] * b_values[k] * q[j][k]).sum())
                    .collect()
            })
            .collect();
        let o = diagonalize_together(&a, &b, 1e-8).unwrap();
        assert!(off_diagonal(&conjugated(&a, &o)) < 1e-12);
        assert!(off_diagonal(&conjugated(&b, &o)) < 1e-12);
        // Diagonalising A alone leaves B mixed in the repeated eigenvalue's plane.
        let alone = eigen_symmetric(&a).unwrap().vectors;
        assert!(off_diagonal(&conjugated(&b, &alone)) > 1e-3);
    }
}

#[test]
fn a_matrix_that_is_not_square_or_finite_is_refused() {
    assert!(matches!(
        eigen_symmetric(&[vec![1.0, 2.0], vec![3.0]]),
        Err(Error::WrongSize { .. })
    ));
    assert!(matches!(
        eigen_symmetric(&[vec![f64::NAN]]),
        Err(Error::NotFinite(_))
    ));
}
