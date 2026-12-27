//! Small dense complex matrices.
//!
//! Gates and noise act on one or two qubits, so the matrices in use are 2×2 and 4×4. The type
//! allows any square size so that tests can build the full matrix of an operation on a whole
//! register and check the engines against it.
//!
//! # Ordering of a multi-qubit matrix
//!
//! A matrix on qubits `[a, b]` has rows and columns indexed by `2·bit_a + bit_b`: the qubit listed
//! first is the most significant. This makes it read like the tensor product written left to
//! right, `A ⊗ B` with `A` on `a`, and [`Matrix::kron`] builds exactly that.

use std::ops::{Add, Mul};

use num_complex::Complex64;

/// A complex number: an amplitude, or a matrix entry.
pub type Complex = Complex64;

/// `0 + 0i`.
pub const ZERO: Complex = Complex::new(0.0, 0.0);
/// `1 + 0i`.
pub const ONE: Complex = Complex::new(1.0, 0.0);
/// `0 + 1i`.
pub const I: Complex = Complex::new(0.0, 1.0);

/// `e^(iθ)`, a unit complex number at angle `theta`.
pub fn cis(theta: f64) -> Complex {
    Complex::new(theta.cos(), theta.sin())
}

/// A square complex matrix, entries stored row after row.
#[derive(Clone, Debug, PartialEq)]
pub struct Matrix {
    size: usize,
    entries: Vec<Complex>,
}

impl Matrix {
    /// The `size×size` zero matrix.
    pub fn zeros(size: usize) -> Matrix {
        Matrix {
            size,
            entries: vec![ZERO; size * size],
        }
    }

    /// The `size×size` identity.
    pub fn identity(size: usize) -> Matrix {
        let mut m = Matrix::zeros(size);
        for i in 0..size {
            m.set(i, i, ONE);
        }
        m
    }

    /// A matrix from its rows, written out in the source.
    pub fn new<const N: usize>(rows: [[Complex; N]; N]) -> Matrix {
        Matrix {
            size: N,
            entries: rows.into_iter().flatten().collect(),
        }
    }

    /// A matrix with real entries, from its rows.
    pub fn real<const N: usize>(rows: [[f64; N]; N]) -> Matrix {
        Matrix {
            size: N,
            entries: rows
                .into_iter()
                .flatten()
                .map(|x| Complex::new(x, 0.0))
                .collect(),
        }
    }

    /// The diagonal matrix with these entries.
    pub fn diagonal(entries: &[Complex]) -> Matrix {
        let mut m = Matrix::zeros(entries.len());
        for (i, &e) in entries.iter().enumerate() {
            m.set(i, i, e);
        }
        m
    }

    /// The side length.
    pub fn size(&self) -> usize {
        self.size
    }

    /// The entry in row `r`, column `c`.
    pub fn at(&self, r: usize, c: usize) -> Complex {
        self.entries[r * self.size + c]
    }

    /// Set the entry in row `r`, column `c`.
    pub fn set(&mut self, r: usize, c: usize, value: Complex) {
        self.entries[r * self.size + c] = value;
    }

    /// All entries, row after row.
    pub fn entries(&self) -> &[Complex] {
        &self.entries
    }

    /// The adjoint `M†`: transposed and conjugated.
    pub fn adjoint(&self) -> Matrix {
        let mut m = Matrix::zeros(self.size);
        for r in 0..self.size {
            for c in 0..self.size {
                m.set(c, r, self.at(r, c).conj());
            }
        }
        m
    }

    /// The transpose `Mᵀ`: rows made columns, nothing conjugated.
    pub fn transpose(&self) -> Matrix {
        let mut m = Matrix::zeros(self.size);
        for r in 0..self.size {
            for c in 0..self.size {
                m.set(c, r, self.at(r, c));
            }
        }
        m
    }

    /// The determinant, by Gaussian elimination.
    ///
    /// Three facts about `det` make it quick to compute: adding a multiple of one row to another
    /// leaves it alone (`det` is linear in each row and is zero with two equal rows); exchanging
    /// two rows negates it (the same two facts, applied to `r₁ + r₂` in both places); and for a
    /// triangular matrix it is the product of the diagonal (expand along the first column, where
    /// only one entry is not zero). So rows are subtracted until the matrix is upper triangular,
    /// counting exchanges. Each column's pivot is its largest entry left, which keeps the
    /// multipliers at most 1 and the rounding small.
    pub fn determinant(&self) -> Complex {
        let n = self.size;
        let mut m = self.clone();
        let mut det = ONE;
        for col in 0..n {
            let pivot = (col..n)
                .max_by(|&i, &j| m.at(i, col).norm().total_cmp(&m.at(j, col).norm()))
                .expect("a column has rows left");
            if m.at(pivot, col) == ZERO {
                return ZERO;
            }
            if pivot != col {
                for c in 0..n {
                    m.entries.swap(pivot * n + c, col * n + c);
                }
                det = -det;
            }
            let p = m.at(col, col);
            det *= p;
            for r in col + 1..n {
                let f = m.at(r, col) / p;
                for c in col..n {
                    let v = m.at(r, c) - f * m.at(col, c);
                    m.set(r, c, v);
                }
            }
        }
        det
    }

    /// Every entry conjugated, `M*`, not transposed.
    pub fn conjugate(&self) -> Matrix {
        Matrix {
            size: self.size,
            entries: self.entries.iter().map(|z| z.conj()).collect(),
        }
    }

    /// Every entry multiplied by `s`.
    pub fn scaled(&self, s: Complex) -> Matrix {
        Matrix {
            size: self.size,
            entries: self.entries.iter().map(|z| z * s).collect(),
        }
    }

    /// The tensor (Kronecker) product `self ⊗ other`, with `self` on the more significant bits.
    pub fn kron(&self, other: &Matrix) -> Matrix {
        let n = other.size;
        let mut m = Matrix::zeros(self.size * n);
        for r in 0..self.size {
            for c in 0..self.size {
                let a = self.at(r, c);
                for r2 in 0..n {
                    for c2 in 0..n {
                        m.set(r * n + r2, c * n + c2, a * other.at(r2, c2));
                    }
                }
            }
        }
        m
    }

    /// The sum of the diagonal.
    pub fn trace(&self) -> Complex {
        (0..self.size).map(|i| self.at(i, i)).sum()
    }

    /// The largest `|self − other|` over all entries. Panics if the sizes differ.
    pub fn distance(&self, other: &Matrix) -> f64 {
        assert_eq!(self.size, other.size, "matrices of different sizes");
        self.entries
            .iter()
            .zip(&other.entries)
            .map(|(a, b)| (a - b).norm())
            .fold(0.0, f64::max)
    }

    /// Whether every entry is finite.
    pub fn is_finite(&self) -> bool {
        self.entries
            .iter()
            .all(|z| z.re.is_finite() && z.im.is_finite())
    }

    /// Whether `M†M` is within `tolerance` of the identity, entry by entry.
    pub fn is_unitary(&self, tolerance: f64) -> bool {
        (&self.adjoint() * self).distance(&Matrix::identity(self.size)) <= tolerance
    }

    /// Whether every entry is exactly zero.
    pub fn is_zero(&self) -> bool {
        self.entries.iter().all(|z| *z == ZERO)
    }
}

impl Mul for &Matrix {
    type Output = Matrix;

    /// The matrix product. Panics if the sizes differ.
    fn mul(self, rhs: &Matrix) -> Matrix {
        assert_eq!(self.size, rhs.size, "matrices of different sizes");
        let n = self.size;
        let mut m = Matrix::zeros(n);
        for r in 0..n {
            for k in 0..n {
                let a = self.at(r, k);
                for c in 0..n {
                    m.entries[r * n + c] += a * rhs.at(k, c);
                }
            }
        }
        m
    }
}

impl Add for &Matrix {
    type Output = Matrix;

    /// The entry-by-entry sum. Panics if the sizes differ.
    fn add(self, rhs: &Matrix) -> Matrix {
        assert_eq!(self.size, rhs.size, "matrices of different sizes");
        Matrix {
            size: self.size,
            entries: self
                .entries
                .iter()
                .zip(&rhs.entries)
                .map(|(a, b)| a + b)
                .collect(),
        }
    }
}

#[cfg(test)]
#[path = "../../tst/linalg/matrix_tests.rs"]
mod tests;
