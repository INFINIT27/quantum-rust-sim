//! Physical constants.
//!
//! Exact by definition since the 2019 revision of the SI: BIPM, *The International System of Units
//! (SI)*, 9th edition (2019), Table 1, "The seven defining constants of the SI". Not tunable; a
//! different value would describe a different universe.

/// The Planck constant `h`, in joule seconds. Exact (SI Brochure, 9th edition, Table 1).
pub const PLANCK_J_S: f64 = 6.626_070_15e-34;

/// The reduced Planck constant `ħ = h/2π`, in joule seconds.
pub const REDUCED_PLANCK_J_S: f64 = PLANCK_J_S / (2.0 * std::f64::consts::PI);

/// The Boltzmann constant `k_B`, in joules per kelvin. Exact (SI Brochure, 9th edition, Table 1).
pub const BOLTZMANN_J_PER_K: f64 = 1.380_649e-23;
