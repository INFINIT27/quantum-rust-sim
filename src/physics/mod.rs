//! Physical constants and the equilibrium laws the noise model rests on.
//!
//! Kept apart from the quantum-information layers so that the physics a value comes from is easy
//! to find and to check: every constant here is exact or cited, and every formula derived.

pub mod constants;
pub mod thermal;

pub use thermal::excited_population;
