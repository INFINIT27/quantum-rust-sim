//! Physical constants, and the one tunable value of the physics layer.
//!
//! The constants are exact by definition since the 2019 revision of the SI: BIPM, *The
//! International System of Units (SI)*, 9th edition (2019), Table 1, "The seven defining constants
//! of the SI". Not tunable; a different value would describe a different universe.

/// The largest exchange coupling `g`, as a fraction of the smallest gap it connects, for which
/// `coupling::zz_shift_hz` gives a shift.
///
/// **Why this value:** the shift is the second-order term of a series in `g/gap`, and the next
/// term changes it by a relative amount of order `(g/gap)²`. Against the exact levels it is about
/// `2·(g/gap)²` (`the_zz_shift_from_perturbation_theory_matches_the_exact_levels`): two percent at
/// `0.1`, about as well as a device's `ζ` is measured. Real frequency plans keep `g` at a few
/// percent of every gap.
///
/// **Used by:** `coupling::zz_shift_hz`, and so `Device::from_physics`.
///
/// **If it changes:** larger accepts couplings for which the formula is visibly off, the error
/// growing as the square of the ratio; smaller refuses devices that the formula describes well.
pub const MAX_COUPLING_TO_GAP: f64 = 0.1;

/// The Planck constant `h`, in joule seconds. Exact (SI Brochure, 9th edition, Table 1).
pub const PLANCK_J_S: f64 = 6.626_070_15e-34;

/// The reduced Planck constant `ħ = h/2π`, in joule seconds.
pub const REDUCED_PLANCK_J_S: f64 = PLANCK_J_S / (2.0 * std::f64::consts::PI);

/// The Boltzmann constant `k_B`, in joules per kelvin. Exact (SI Brochure, 9th edition, Table 1).
pub const BOLTZMANN_J_PER_K: f64 = 1.380_649e-23;
