//! Relaxation: how a real qubit loses its energy and its phase, derived from the master equation.
//!
//! # The master equation
//!
//! A qubit coupled weakly to surroundings that keep no memory of it evolves by
//!
//! ```text
//! dρ/dt = −(i/ħ)[H, ρ] + Σⱼ ( Lⱼ ρ Lⱼ† − ½·(Lⱼ†Lⱼ ρ + ρ Lⱼ†Lⱼ) )
//! ```
//!
//! the general form of such an evolution (Lindblad, "On the generators of quantum dynamical
//! semigroups", *Communications in Mathematical Physics* 48, 119–130 (1976),
//! doi:10.1007/BF01608499; Gorini, Kossakowski & Sudarshan, "Completely positive dynamical
//! semigroups of N-level systems", *Journal of Mathematical Physics* 17, 821–825 (1976),
//! doi:10.1063/1.522979). Each `Lⱼ` is one way the surroundings act on the qubit.
//!
//! For an idle qubit, in the frame rotating at its own frequency (so `H = 0`), three processes:
//!
//! - **Decay**, `L↓ = √γ↓·|0⟩⟨1|`: the qubit gives its energy to the surroundings.
//! - **Excitation**, `L↑ = √γ↑·|1⟩⟨0|`: the surroundings, at a nonzero temperature, give energy back.
//! - **Pure dephasing**, `L_φ = √(γ_φ/2)·Z`: the qubit's frequency jitters, scrambling the phase
//!   between `|0⟩` and `|1⟩` without any exchange of energy.
//!
//! # Solving it
//!
//! Write `ρ = [[a, c], [c*, d]]`. Working out each term:
//!
//! - `L↓ρL↓† = γ↓·d·|0⟩⟨0|` and `L↓†L↓ = γ↓·|1⟩⟨1|`; the anticommutator removes `γ↓·d` from `d` and
//!   `(γ↓/2)·c` from `c`.
//! - `L↑` likewise, with the roles of `|0⟩` and `|1⟩` exchanged: `γ↑·a` moves from `a` to `d`, and
//!   `(γ↑/2)·c` leaves `c`.
//! - `L_φρL_φ† = (γ_φ/2)·ZρZ`, which is `ρ` with `c` negated, and `L_φ†L_φ = (γ_φ/2)·I`, which
//!   subtracts `(γ_φ/2)·ρ`. Together: the diagonal is unchanged, and `c` loses `γ_φ·c`.
//!
//! So, with `Γ = γ↑ + γ↓` and `p = γ↑/Γ`:
//!
//! ```text
//! dd/dt = γ↑·a − γ↓·d = Γ·(p − d)            ⇒  d(t) = p + (d(0) − p)·e^(−Γt)
//! dc/dt = −(Γ/2 + γ_φ)·c                     ⇒  c(t) = c(0)·e^(−(Γ/2 + γ_φ)t)
//! ```
//!
//! The population relaxes to `p` with time constant `T1 = 1/Γ`, and the coherence decays with
//! `1/T2 = 1/(2·T1) + γ_φ`. Since `γ_φ ≥ 0`, **`T2 ≤ 2·T1`** always; `T2 = 2·T1` means no pure
//! dephasing. `p`, the population the qubit relaxes to, is its thermal equilibrium population
//! ([`crate::physics::excited_population`]); the rates' ratio `γ↑/γ↓ = p/(1 − p)` follows.
//!
//! # As a channel
//!
//! Over a time `t`, with `r = 1 − e^(−t/T1)` and `e = e^(−t/T2)`, the map is
//!
//! ```text
//! a → a·(1 − p·r) + d·(1 − p)·r      d → d·(1 − (1 − p)·r) + a·p·r      c → c·e
//! ```
//!
//! To sample it, the trajectory engine needs it as operators (`crate::noise::channel`). The
//! population moves are the jumps `√((1 − p)·r)·|0⟩⟨1|` and `√(p·r)·|1⟩⟨0|`. What remains must
//! keep `a·(1 − p·r)` and `d·(1 − (1 − p)·r)` and multiply `c` by `e`, and only diagonal operators
//! `diag(xₖ, yₖ)` do nothing else; they need
//!
//! ```text
//! Σ|xₖ|² = A = 1 − p·r,    Σ|yₖ|² = D = 1 − (1 − p)·r,    Σ xₖ·yₖ* = e.
//! ```
//!
//! That says the 2×2 matrix `[[A, e], [e, D]]` equals `Σ vₖvₖ†` with `vₖ = (xₖ, yₖ)`. Factoring it as
//! a lower-triangular matrix times its transpose gives two such vectors, `(√A, e/√A)` and
//! `(0, √(D − e²/A))`. The second needs `e² ≤ A·D`. Expanding, `A·D = 1 − r + p(1 − p)r² ≥ 1 − r =
//! e^(−t/T1)`, and `e² = e^(−2t/T2) ≤ e^(−t/T1)` exactly when `T2 ≤ 2·T1`, which the physics above
//! guarantees. The four operators together satisfy `Σ K†K = I`: on `|0⟩`, `A + p·r = 1`; on `|1⟩`,
//! `e²/A + (D − e²/A) + (1 − p)·r = 1`.

use crate::error::{positive, within, Error};
use crate::linalg::Matrix;
use crate::noise::channel::Channel;

/// A qubit's relaxation: its `T1`, its `T2`, and the population it relaxes to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Relaxation {
    t1_s: f64,
    t2_s: f64,
    excited_population: f64,
}

impl Relaxation {
    /// Relaxation with energy-relaxation time `t1_s`, coherence time `t2_s` (both in seconds, either
    /// `f64::INFINITY` for "never"), and equilibrium population of `|1⟩` `excited_population`.
    ///
    /// Errors unless both times are positive, `t2_s ≤ 2·t1_s` (see the module documentation), and
    /// the population is within `[0, 1]`.
    pub fn new(t1_s: f64, t2_s: f64, excited_population: f64) -> Result<Relaxation, Error> {
        let t1_s = positive("t1_s", t1_s)?;
        let t2_s = positive("t2_s", t2_s)?;
        if t2_s > 2.0 * t1_s {
            return Err(Error::OutOfRange {
                name: "t2_s",
                value: t2_s,
                min: 0.0,
                max: 2.0 * t1_s,
            });
        }
        let excited_population = within("excited_population", excited_population, 0.0, 1.0)?;
        Ok(Relaxation {
            t1_s,
            t2_s,
            excited_population,
        })
    }

    /// No relaxation at all: both times infinite.
    pub fn none() -> Relaxation {
        Relaxation {
            t1_s: f64::INFINITY,
            t2_s: f64::INFINITY,
            excited_population: 0.0,
        }
    }

    /// `T1`, in seconds.
    pub fn t1_s(&self) -> f64 {
        self.t1_s
    }

    /// `T2`, in seconds.
    pub fn t2_s(&self) -> f64 {
        self.t2_s
    }

    /// The equilibrium population of `|1⟩`.
    pub fn excited_population(&self) -> f64 {
        self.excited_population
    }

    /// The average infidelity of relaxing for `seconds`: how much of a gate's measured error
    /// relaxation alone explains, when the gate takes that long.
    ///
    /// The average fidelity is `F̄ = (Σₖ |Tr Kₖ|² + d)/(d(d + 1))` ([`crate::noise::fidelity`]).
    /// The traces can be read off the map without its operators: `|Tr K|² = Σᵢⱼ K_ii·K_jj*`, and
    /// `⟨i|K(|i⟩⟨j|)K†|j⟩ = K_ii·K_jj*`, so `Σₖ |Tr Kₖ|² = Σᵢⱼ ⟨i|E(|i⟩⟨j|)|j⟩`. From the map in
    /// the module documentation: `|0⟩⟨0|` keeps `1 − p·r` of itself, `|1⟩⟨1|` keeps
    /// `1 − (1 − p)·r`, and `|0⟩⟨1|` and `|1⟩⟨0|` keep `e` each, so the sum is `2 − r + 2e` and
    ///
    /// ```text
    /// 1 − F̄ = 1 − (4 − r + 2e)/6 = (1 − e^(−t/T1))/6 + (1 − e^(−t/T2))/3
    /// ```
    ///
    /// The equilibrium population `p` drops out: where the qubit relaxes to does not change how
    /// much it is disturbed on average. Errors if `seconds` is negative or not finite.
    pub fn average_infidelity(&self, seconds: f64) -> Result<f64, Error> {
        let t = within("seconds", seconds, 0.0, f64::MAX)?;
        // 1 − e^(−t/T), written with exp_m1 to stay accurate when t/T is small; zero for T = ∞.
        let lost = |time: f64| -(-t / time).exp_m1();
        Ok(lost(self.t1_s) / 6.0 + lost(self.t2_s) / 3.0)
    }

    /// The channel of relaxing for `seconds`. See the module documentation for the derivation.
    /// Errors if `seconds` is negative or not finite.
    pub fn over(&self, seconds: f64) -> Result<Channel, Error> {
        let t = within("seconds", seconds, 0.0, f64::MAX)?;
        let p = self.excited_population;
        // r = 1 − e^(−t/T1), written with exp_m1 to stay accurate when t/T1 is small.
        let r = if self.t1_s.is_infinite() {
            0.0
        } else {
            -(-t / self.t1_s).exp_m1()
        };
        let e = if self.t2_s.is_infinite() {
            1.0
        } else {
            (-t / self.t2_s).exp()
        };
        let big_a = 1.0 - p * r;
        let big_d = 1.0 - (1.0 - p) * r;
        // A > 0 unless p = 1 and r = 1 exactly; then e = 0 too (T2 ≤ 2·T1), and the first vector
        // is zero.
        let (x1, y1, y2) = if big_a > 0.0 {
            let root = big_a.sqrt();
            (root, e / root, (big_d - e * e / big_a).max(0.0).sqrt())
        } else {
            (0.0, 0.0, big_d.max(0.0).sqrt())
        };
        Channel::kraus(vec![
            Matrix::real([[x1, 0.0], [0.0, y1]]),
            Matrix::real([[0.0, 0.0], [0.0, y2]]),
            Matrix::real([[0.0, ((1.0 - p) * r).sqrt()], [0.0, 0.0]]),
            Matrix::real([[0.0, 0.0], [(p * r).sqrt(), 0.0]]),
        ])
    }
}

#[cfg(test)]
#[path = "../../tst/noise/relaxation_tests.rs"]
mod tests;
