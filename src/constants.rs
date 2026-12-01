//! Tolerances read by more than one layer.
//!
//! A layer's own limits live in its own `constants.rs` ([`crate::engine::constants`],
//! [`crate::physics::constants`]). These three are checked by the circuit, noise and engine layers
//! alike, so they live at the crate root.

/// How far `U†U` may be from the identity, entry by entry, for `U` to count as unitary.
///
/// **Why this value:** gate matrices are built from `sin`, `cos` and `exp` in `f64`, each accurate
/// to about `1e-16`, so a product of a dozen stays below `1e-14`. A matrix typed in wrong is off by
/// at least a rounded digit, `1e-4` or more. `1e-10` sits safely between the two.
///
/// **Used by:** `Gate::unitary` and `Channel::unitary`, which reject a non-unitary matrix.
///
/// **If it changes:** larger lets through a matrix that slowly gains or loses probability each
/// time it is applied; smaller than about `1e-13` rejects matrices that are unitary up to rounding.
pub const UNITARY_TOLERANCE: f64 = 1e-10;

/// How far `Σ K†K` may be from the identity, entry by entry, for Kraus operators to preserve
/// probability.
///
/// **Why this value:** the same reasoning as [`UNITARY_TOLERANCE`]; the operators are built from
/// square roots and exponentials in `f64`.
///
/// **Used by:** `Channel::kraus`, which rejects operators that do not preserve probability.
///
/// **If it changes:** larger accepts channels that leak or create probability, which the
/// trajectory engine would then sample from probabilities that do not add up to one.
pub const KRAUS_TOLERANCE: f64 = 1e-10;

/// How far a set of probabilities may add up from one, and a single probability stray outside
/// `[0, 1]`.
///
/// **Why this value:** probabilities typed as decimals (`0.97 + 0.02 + 0.01`) add up to one within
/// about `1e-16` in `f64`; probabilities computed from exponentials within a few times that. `1e-9`
/// accepts both and rejects a mistyped entry.
///
/// **Used by:** `Channel::mixture`, `ReadoutError`, and the device checks.
///
/// **If it changes:** larger accepts sets that do not add up to one, and the shortfall lands on
/// the last outcome when sampling.
pub const PROBABILITY_TOLERANCE: f64 = 1e-9;
