//! Real symmetric matrices: their eigenvectors, by Jacobi's method, and two at once.
//!
//! # Why a symmetric matrix has a basis of eigenvectors that are at right angles
//!
//! For a real symmetric `A` (`Aᵀ = A`), take eigenvectors `Av = λv` and `Aw = μw`. Then
//! `μ·(v·w) = v·(Aw) = (Av)·w = λ·(v·w)`, the middle step because `A` is its own transpose. So if
//! `λ ≠ μ`, `v·w = 0`. A real orthogonal `O` (columns of length 1 at right angles, `OᵀO = I`)
//! whose columns are eigenvectors therefore exists, and `OᵀAO` is diagonal.
//!
//! # Jacobi's method: one rotation at a time
//!
//! Jacobi's idea is to make one off-diagonal pair zero at a time, by turning in the plane of two
//! coordinates `p` and `q`. Let `J` be the identity but for `J_pp = J_qq = c`, `J_pq = s`,
//! `J_qp = −s`, with `c = cos θ`, `s = sin θ`, and `A' = JᵀAJ`. Working out the `(p, q)` entry:
//!
//! ```text
//! A'_pq = c·s·(A_pp − A_qq) + (c² − s²)·A_pq = ½·sin 2θ·(A_pp − A_qq) + cos 2θ·A_pq
//! ```
//!
//! which is zero when `tan 2θ = 2A_pq / (A_qq − A_pp)`. The root with `|θ| ≤ π/4` turns least.
//!
//! **Why it ends.** `A' = JᵀAJ` has the same sum of squares of all its entries as `A` (an
//! orthogonal change of basis keeps `Tr(AᵀA)`). Inside the `p, q` plane the 2×2 block keeps its
//! own sum of squares, so the two diagonal entries gain exactly `2A_pq²`, which the off-diagonal
//! part loses; the other entries of rows and columns `p, q` are only turned among themselves.
//! Each rotation removes `2A_pq²` from the off-diagonal sum, so sweeping over every pair again and
//! again drives it to zero (and, near the end, fast: each sweep about squares it). The product of
//! the rotations, `V = J₁J₂…`, then has eigenvectors as columns.
//!
//! # Two at once
//!
//! Two symmetric matrices that commute, `AB = BA`, share their eigenvectors: if `Av = λv`, then
//! `A(Bv) = B(Av) = λ·(Bv)`, so `B` keeps each eigenspace of `A`. So: diagonalise `A`; then in each
//! group of equal eigenvalues of `A`, where `A` is a multiple of the identity and any basis will
//! do for it, diagonalise `B`'s block. The result diagonalises both. The two-qubit decomposition
//! of the back-end (`transpile/two_qubit.rs`) needs exactly this, for the real and imaginary parts
//! of a symmetric unitary.

use std::f64::consts::FRAC_PI_4;

use crate::error::Error;

// ALGORITHM CONSTANT: an upper bound on Jacobi sweeps. Each sweep about squares the off-diagonal
// part once it is small, so a few sweeps reach rounding; the bound only guards against a loop.
const MAX_SWEEPS: usize = 100;

/// A real symmetric matrix's eigenvalues, and eigenvectors at right angles.
#[derive(Clone, Debug, PartialEq)]
pub struct Eigen {
    /// The eigenvalues, `values[k]` for the eigenvector in column `k`.
    pub values: Vec<f64>,
    /// An orthogonal matrix, row by row, whose column `k` is the eigenvector for `values[k]`.
    pub vectors: Vec<Vec<f64>>,
}

/// The eigenvalues and eigenvectors of the symmetric part `(A + Aᵀ)/2` of `a`, given row by row,
/// by Jacobi's method (see the module documentation). Errors if `a` is not square, or has an
/// entry that is not finite.
pub fn eigen_symmetric(a: &[Vec<f64>]) -> Result<Eigen, Error> {
    let n = check(a)?;
    let mut m: Vec<Vec<f64>> = (0..n)
        .map(|r| (0..n).map(|c| (a[r][c] + a[c][r]) / 2.0).collect())
        .collect();
    let mut v = identity(n);
    let scale = m.iter().flatten().map(|x| x * x).sum::<f64>().sqrt();
    for _ in 0..MAX_SWEEPS {
        let off: f64 = (0..n)
            .flat_map(|p| (p + 1..n).map(move |q| (p, q)))
            .map(|(p, q)| m[p][q] * m[p][q])
            .sum();
        if off.sqrt() <= f64::EPSILON * scale {
            break;
        }
        for p in 0..n {
            for q in p + 1..n {
                if m[p][q] == 0.0 {
                    continue;
                }
                let theta = if m[q][q] == m[p][p] {
                    FRAC_PI_4.copysign(m[p][q])
                } else {
                    0.5 * (2.0 * m[p][q] / (m[q][q] - m[p][p])).atan()
                };
                let (s, c) = theta.sin_cos();
                // A·J: columns p and q turned.
                for row in m.iter_mut().chain(v.iter_mut()) {
                    let (x, y) = (row[p], row[q]);
                    row[p] = c * x - s * y;
                    row[q] = s * x + c * y;
                }
                // Jᵀ·(A·J): rows p and q turned.
                for k in 0..n {
                    let (x, y) = (m[p][k], m[q][k]);
                    m[p][k] = c * x - s * y;
                    m[q][k] = s * x + c * y;
                }
                // Zero by the choice of θ; set so, rather than left to rounding.
                m[p][q] = 0.0;
                m[q][p] = 0.0;
            }
        }
    }
    Ok(Eigen {
        values: (0..n).map(|k| m[k][k]).collect(),
        vectors: v,
    })
}

/// An orthogonal matrix, row by row, whose columns are eigenvectors of both `a` and `b`, two
/// symmetric matrices that commute (see the module documentation). Eigenvalues of `a` within
/// `tie` of each other count as one, and `b` is diagonalised there. If the two do not commute,
/// the columns are `a`'s eigenvectors and need not be `b`'s. Errors if either is not square, they
/// differ in size, or an entry is not finite.
pub fn diagonalize_together(
    a: &[Vec<f64>],
    b: &[Vec<f64>],
    tie: f64,
) -> Result<Vec<Vec<f64>>, Error> {
    let n = check(a)?;
    if check(b)? != n {
        return Err(Error::WrongSize {
            expected: n,
            given: b.len(),
        });
    }
    let first = eigen_symmetric(a)?;
    let mut o = first.vectors;
    // Columns in order of eigenvalue, so equal ones sit together.
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|&i, &j| first.values[i].total_cmp(&first.values[j]));
    let mut start = 0;
    while start < n {
        let mut end = start + 1;
        while end < n && first.values[order[end]] - first.values[order[end - 1]] <= tie {
            end += 1;
        }
        let group = &order[start..end];
        if group.len() > 1 {
            // `b` in the basis of this group's columns: `oᵢᵀ·B·oⱼ`.
            let block: Vec<Vec<f64>> = group
                .iter()
                .map(|&i| group.iter().map(|&j| quadratic(b, &o, i, j)).collect())
                .collect();
            let inner = eigen_symmetric(&block)?.vectors;
            // The group's new columns: each a combination of its old ones.
            let turned: Vec<Vec<f64>> = (0..group.len())
                .map(|k| {
                    (0..n)
                        .map(|r| (0..group.len()).map(|g| o[r][group[g]] * inner[g][k]).sum())
                        .collect()
                })
                .collect();
            for (k, &col) in group.iter().enumerate() {
                for r in 0..n {
                    o[r][col] = turned[k][r];
                }
            }
        }
        start = end;
    }
    Ok(o)
}

/// `oᵢᵀ·B·oⱼ`, with `oᵢ` column `i` of `o`.
fn quadratic(b: &[Vec<f64>], o: &[Vec<f64>], i: usize, j: usize) -> f64 {
    let n = b.len();
    (0..n)
        .map(|r| o[r][i] * (0..n).map(|c| b[r][c] * o[c][j]).sum::<f64>())
        .sum()
}

/// The side of a square matrix with finite entries.
fn check(a: &[Vec<f64>]) -> Result<usize, Error> {
    let n = a.len();
    for row in a {
        if row.len() != n {
            return Err(Error::WrongSize {
                expected: n,
                given: row.len(),
            });
        }
        if row.iter().any(|x| !x.is_finite()) {
            return Err(Error::NotFinite("matrix entry"));
        }
    }
    Ok(n)
}

/// The `n×n` identity, row by row.
fn identity(n: usize) -> Vec<Vec<f64>> {
    (0..n)
        .map(|r| (0..n).map(|c| if r == c { 1.0 } else { 0.0 }).collect())
        .collect()
}

#[cfg(test)]
#[path = "../../tst/linalg/symmetric_tests.rs"]
mod tests;
