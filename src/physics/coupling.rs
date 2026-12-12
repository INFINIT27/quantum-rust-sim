//! Why two coupled qubits shift each other's frequency: the `ZZ` coupling from their levels.
//!
//! A device's links carry an always-on coupling `ζ` (`crate::noise::Channel::zz_coupling`): the
//! angular frequency by which one qubit's transition moves when the other is excited,
//! `ζ = (E₁₁ − E₁₀) − (E₀₁ − E₀₀)` over `ħ`. Here it is worked out from what the qubits are,
//! instead of being taken as a measured number.
//!
//! # The model
//!
//! A superconducting qubit is the lowest two levels of a ladder: an electrical oscillator made
//! slightly uneven, so that each step up costs a little less than the one before. With `ω` the
//! first step and `α` (negative for these circuits) how much the second step differs from it, the
//! levels are, in units of `ħ`,
//!
//! ```text
//! E₀ = 0,   E₁ = ω,   E₂ = 2ω + α
//! ```
//!
//! An even ladder (`α = 0`) would be a harmonic oscillator, whose two lowest levels could not be
//! used as a qubit: a pulse at `ω` would drive every step at once. `ω` and `α` are measured numbers.
//!
//! Two neighbouring qubits A and B, joined by a capacitor, trade quanta: the coupling moves one
//! excitation from one to the other, `V = ħg·(a_A†a_B + a_A a_B†)`, with `g` the exchange rate and
//! `a†`, `a` the steps up and down the ladder. The steps carry the oscillator's weights. From
//! `a a† − a† a = 1` and `a†a|n⟩ = n|n⟩`, the length of `a†|n⟩` is
//! `⟨n|a a†|n⟩ = ⟨n|(a†a + 1)|n⟩ = n + 1`, so
//!
//! ```text
//! a†|n⟩ = √(n + 1)·|n + 1⟩,     a|n⟩ = √n·|n − 1⟩
//! ```
//!
//! (a weakly uneven ladder keeps these weights to the order used here). Write `|n_A n_B⟩` for the
//! two qubits' levels, and `Δ = ω_A − ω_B` for their detuning.
//!
//! # Second-order perturbation theory
//!
//! `g` is far smaller than every difference of levels it connects, so its effect on each level can
//! be found as a series in `g`. Let `H₀|k⟩ = E_k⁰|k⟩`, and look for the level of `H₀ + V` that
//! becomes `|k⟩` as `g → 0`: `|ψ⟩ = |k⟩ + Σ_{m≠k} c_m|m⟩`, with each `c_m` of order `g`. Projecting
//! `(H₀ + V)|ψ⟩ = E|ψ⟩` onto `⟨m|` gives `(E − E_m⁰)·c_m = ⟨m|V|ψ⟩ = ⟨m|V|k⟩ + O(g²)`, so to first
//! order `c_m = ⟨m|V|k⟩ / (E_k⁰ − E_m⁰)`. Projecting onto `⟨k|` gives
//! `E − E_k⁰ = ⟨k|V|k⟩ + Σ_m ⟨k|V|m⟩·c_m`. Here `⟨k|V|k⟩ = 0` (`V` always moves a quantum), so
//!
//! ```text
//! E_k = E_k⁰ + Σ_{m≠k} |⟨m|V|k⟩|² / (E_k⁰ − E_m⁰) + O(g⁴)
//! ```
//!
//! (the odd orders vanish because `V` changes which qubit holds the quanta, so it needs an even
//! number of steps to return to `|k⟩`). Each level is pushed away from the levels it couples to,
//! by the square of the coupling over the gap.
//!
//! # The four levels
//!
//! - `|00⟩`: `V|00⟩ = 0`, no shift.
//! - `|10⟩`: `V|10⟩ = g|01⟩`, so `δE₁₀ = g²/(ω_A − ω_B) = g²/Δ`.
//! - `|01⟩`: likewise `δE₀₁ = g²/(ω_B − ω_A) = −g²/Δ`.
//! - `|11⟩`: `V|11⟩ = √2·g|20⟩ + √2·g|02⟩`, the `√2` from `a†|1⟩ = √2|2⟩`. The gaps are
//!   `E₁₁⁰ − E₂₀⁰ = (ω_A + ω_B) − (2ω_A + α_A) = −(Δ + α_A)` and
//!   `E₁₁⁰ − E₀₂⁰ = Δ − α_B`, so `δE₁₁ = −2g²/(Δ + α_A) + 2g²/(Δ − α_B)`.
//!
//! The single-excitation shifts cancel in `ζ`, which leaves
//!
//! ```text
//! ζ = δE₁₁ − δE₁₀ − δE₀₁ + δE₀₀ = 2g²/(Δ − α_B) − 2g²/(Δ + α_A)
//!   = 2g²·(α_A + α_B) / ((Δ + α_A)(Δ − α_B))
//! ```
//!
//! What it means: the shift comes entirely through the second level. With an even ladder
//! (`α_A = α_B = 0`) it vanishes, because coupled harmonic oscillators are again harmonic
//! oscillators whose energies just add; with the second level far away (`|α| → ∞`) it vanishes too,
//! because then there is nothing for `|11⟩` to be pushed by. The single-qubit shifts `±g²/Δ`
//! move each qubit's own frequency, which a calibration absorbs into the frame.
//!
//! The series needs every gap to be large against `g`: `|Δ|`, `|Δ + α_A|` and `|Δ − α_B|`. When
//! one closes, two levels mix strongly and the qubits are no longer separate; a frequency plan
//! avoids it. [`zz_shift_hz`] refuses a coupling that is not small against all three
//! (`MAX_COUPLING_TO_GAP`).
//!
//! Since every term is a frequency squared over a frequency, the formula holds in hertz (`f = ω/2π`)
//! just as in angular units; this module works in hertz, as frequencies are quoted.

use crate::error::{finite, positive, Error};
use crate::physics::constants::MAX_COUPLING_TO_GAP;

/// The `ZZ` shift `ζ/2π`, in hertz, between two qubits of frequencies `frequency_a_hz` and
/// `frequency_b_hz` and anharmonicities `anharmonicity_a_hz` and `anharmonicity_b_hz`, coupled by
/// exchange at `exchange_hz` (`g/2π`): `2g²(α_A + α_B)/((Δ + α_A)(Δ − α_B))`, `Δ = f_A − f_B`.
/// Derived in the module documentation.
///
/// Errors if a number is not finite, a frequency is not positive, or the coupling is not small
/// against every gap it connects: `|g|` above `MAX_COUPLING_TO_GAP` times the smallest of `|Δ|`,
/// `|Δ + α_A|` and `|Δ − α_B|`.
pub fn zz_shift_hz(
    exchange_hz: f64,
    frequency_a_hz: f64,
    frequency_b_hz: f64,
    anharmonicity_a_hz: f64,
    anharmonicity_b_hz: f64,
) -> Result<f64, Error> {
    let g = finite("exchange_hz", exchange_hz)?;
    let fa = finite(
        "frequency_a_hz",
        positive("frequency_a_hz", frequency_a_hz)?,
    )?;
    let fb = finite(
        "frequency_b_hz",
        positive("frequency_b_hz", frequency_b_hz)?,
    )?;
    let alpha_a = finite("anharmonicity_a_hz", anharmonicity_a_hz)?;
    let alpha_b = finite("anharmonicity_b_hz", anharmonicity_b_hz)?;
    let delta = fa - fb;
    let (gap_20, gap_02) = (delta + alpha_a, delta - alpha_b);
    let smallest_gap = delta.abs().min(gap_20.abs()).min(gap_02.abs());
    let limit = MAX_COUPLING_TO_GAP * smallest_gap;
    if g.abs() > limit {
        return Err(Error::OutOfRange {
            name: "exchange_hz",
            value: g,
            min: -limit,
            max: limit,
        });
    }
    Ok(2.0 * g * g * (alpha_a + alpha_b) / (gap_20 * gap_02))
}

#[cfg(test)]
#[path = "../../tst/physics/coupling_tests.rs"]
mod tests;
