//! Complex matrices and Pauli products: the arithmetic every other layer is written in; and real
//! symmetric matrices' eigenvectors, which the back-end needs to take two-qubit gates apart.
//!
//! Kept small on purpose. The engines never build a full `2ⁿ×2ⁿ` matrix; they apply 2×2 and 4×4
//! matrices to states in place (`crate::engine::kernel`).

pub mod matrix;
pub mod pauli;
pub mod symmetric;

pub use matrix::{cis, Complex, Matrix, I, ONE, ZERO};
pub use pauli::{Pauli, PauliProduct};
pub use symmetric::{diagonalize_together, eigen_symmetric, Eigen};
