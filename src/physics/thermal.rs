//! A qubit in equilibrium with its surroundings: how much of the time it is excited.
//!
//! A qubit is two levels, `|0⟩` and `|1⟩`, separated by an energy `E = ħω = hf`, with `f` its
//! transition frequency. In contact with surroundings at temperature `T`, it settles into the
//! canonical distribution, where each level's probability is proportional to `e^(−E/k_BT)` (Gibbs,
//! *Elementary Principles in Statistical Mechanics*, Charles Scribner's Sons, New York, 1902,
//! chapter IV). With the ground level at energy zero:
//!
//! ```text
//! p₁ / p₀ = e^(−hf/k_BT),   p₀ + p₁ = 1   ⇒   p₁ = 1 / (1 + e^(hf/k_BT))
//! ```
//!
//! This is the population the relaxation channel relaxes towards
//! ([`crate::noise::relaxation`]). At `T = 0` it is zero; as `T → ∞` it tends to one half.

use crate::error::{positive, within, Error};
use crate::physics::constants::{BOLTZMANN_J_PER_K, PLANCK_J_S};

/// The equilibrium probability of `|1⟩` for a qubit of transition frequency `frequency_hz` at
/// `temperature_k`: `1 / (1 + e^(hf/k_BT))`. Zero at zero temperature.
///
/// Errors if the frequency is not positive and finite, or the temperature is negative or not
/// finite.
pub fn excited_population(frequency_hz: f64, temperature_k: f64) -> Result<f64, Error> {
    let f = positive("frequency_hz", frequency_hz)?;
    if f.is_infinite() {
        return Err(Error::NotFinite("frequency_hz"));
    }
    let t = within("temperature_k", temperature_k, 0.0, f64::MAX)?;
    if t == 0.0 {
        return Ok(0.0);
    }
    let x = PLANCK_J_S * f / (BOLTZMANN_J_PER_K * t);
    // 1/(1 + eˣ) = e⁻ˣ/(1 + e⁻ˣ): the second form does not overflow for large x.
    let e = (-x).exp();
    Ok(e / (1.0 + e))
}

#[cfg(test)]
#[path = "../../tst/physics/thermal_tests.rs"]
mod tests;
