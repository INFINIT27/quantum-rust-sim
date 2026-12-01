//! Complex matrices and Pauli products: the arithmetic every other layer is written in.
//!
//! Kept small on purpose. The engines never build a full `2ⁿ×2ⁿ` matrix; they apply 2×2 and 4×4
//! matrices to states in place (`crate::engine::kernel`).

pub mod matrix;
pub mod pauli;

pub use matrix::{cis, Complex, Matrix, I, ONE, ZERO};
pub use pauli::{Pauli, PauliProduct};
