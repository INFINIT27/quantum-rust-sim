//! A device: the measured numbers noise is derived from.
//!
//! What a calibration of real hardware reports: each qubit's relaxation, readout and reset
//! errors; each gate's duration and error; which qubits are connected and how strongly they
//! couple; how long measuring and resetting take. [`crate::noise::NoiseModel::for_device`] turns
//! these into channels.
//!
//! # Gate error
//!
//! A gate's error is given as its average infidelity, `1 − F`, with `F` the fidelity
//! `⟨ψ|E(ψ)|ψ⟩` between what the gate should produce and what it does, averaged over input states:
//! the number a calibration measures. The model applies it as depolarizing noise after the ideal
//! gate. For depolarizing noise with replacement probability `p` on `d = 2ⁿ` levels,
//! `E(ψ) = (1 − p)·ψ + p·I/d`, so for every pure state
//!
//! ```text
//! ⟨ψ|E(ψ)|ψ⟩ = (1 − p)·⟨ψ|ψ⟩⟨ψ|ψ⟩ + (p/d)·⟨ψ|ψ⟩ = 1 − p + p/d
//! ```
//!
//! and the average is the same: `1 − F = p·(d − 1)/d`, so `p = (1 − F)·d/(d − 1)`
//! ([`depolarizing_for_infidelity`]). The relaxation during the gate is added separately, so this
//! infidelity is the part not explained by relaxation.

use std::collections::HashMap;
use std::f64::consts::PI;

use crate::circuit::GateKind;
use crate::error::{finite, within, Error};
use crate::noise::readout::ReadoutError;
use crate::noise::relaxation::Relaxation;
use crate::physics::{excited_population, zz_shift_hz};

/// One qubit's measured properties.
#[derive(Clone, Debug, PartialEq)]
pub struct QubitSpec {
    /// Its relaxation: `T1`, `T2`, equilibrium population.
    pub relaxation: Relaxation,
    /// Its readout error.
    pub readout: ReadoutError,
    /// The probability that a reset leaves it in `|1⟩` instead of `|0⟩`.
    pub reset_error: f64,
}

/// One gate kind's measured properties.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GateSpec {
    /// How long it takes, in seconds. Zero for a gate done in software, such as a rotation about Z
    /// carried out by shifting the phase of every later pulse.
    pub seconds: f64,
    /// Its average infidelity beyond relaxation, `1 − F`, within `[0, 1 − 1/d]`. See the module
    /// documentation.
    pub infidelity: f64,
}

impl GateSpec {
    /// A gate whose measured error `published_infidelity` (from randomized benchmarking, say)
    /// already includes the relaxation of its qubits over its `seconds`, as a published figure
    /// does: the `infidelity` beyond relaxation that, after the model adds relaxation, gives the
    /// published total. `relaxations` are the gate's qubits', in the gate's order. Passing a
    /// published figure in as `infidelity` unchanged would count relaxation twice.
    ///
    /// # Combining the two errors
    ///
    /// Write `f(E) = Σₖ |Tr Kₖ|²/d²` for a channel's weight on doing nothing; the average fidelity
    /// is `F̄ = (d·f + 1)/(d + 1)` ([`crate::noise::fidelity`]), so `f = ((d + 1)·F̄ − 1)/d`.
    ///
    /// - **Relaxation of two qubits side by side** is `R_a ⊗ R_b`, with operators `K ⊗ L` and
    ///   `Tr(K ⊗ L) = Tr K·Tr L`, so `f` multiplies: `f_R = f(R_a)·f(R_b)`.
    /// - **Depolarizing noise with probability `p` next to any channel `E`** (in either order, as
    ///   `Tr(AB) = Tr(BA)`): its operators are `√(1 − p + p/d²)·I` and `√(p/d²)·Q` for the other
    ///   Pauli products. Expanding any `A` in the Pauli basis, `A = Σ_Q c_Q·Q` with
    ///   `c_Q = Tr(QA)/d`, gives `Tr(A†A) = d·Σ_Q |c_Q|²`, so `Σ_Q |Tr(QA)|² = d·Tr(A†A)`. Then
    ///
    ///   ```text
    ///   Σ |Tr(BⱼAᵢ)|² = (1 − p + p/d²)·Σᵢ|Tr Aᵢ|² + (p/d²)·(d·Σᵢ Tr(Aᵢ†Aᵢ) − Σᵢ|Tr Aᵢ|²)
    ///                 = (1 − p)·Σᵢ|Tr Aᵢ|² + p                    (Σᵢ Tr(Aᵢ†Aᵢ) = d)
    ///   ```
    ///
    ///   that is, `f = (1 − p)·f_E + p/d²`.
    ///
    /// The model follows a gate by its depolarizing noise and its qubits' relaxation over its
    /// duration (`noise/model.rs`), so the total is `f_T = (1 − p)·f_R + p/d²`, and the published
    /// figure fixes `f_T`. Solving, `p = (f_R − f_T)/(f_R − 1/d²)`, and `infidelity = p·(d − 1)/d`
    /// ([`depolarizing_for_infidelity`] backwards). To first order in small errors this is just
    /// the published figure minus relaxation's share,
    /// [`crate::noise::Relaxation::average_infidelity`].
    ///
    /// Errors unless there are one or two relaxations, `seconds` is finite and not negative, and
    /// the published figure is within `[0, 1 − 1/d]` and at least what relaxation alone explains:
    /// a smaller one means the numbers do not belong together (a `T1` or `T2` measured on a
    /// different day, or an echo `T2` where the free one is meant).
    pub fn from_published(
        seconds: f64,
        published_infidelity: f64,
        relaxations: &[Relaxation],
    ) -> Result<GateSpec, Error> {
        if !(1..=2).contains(&relaxations.len()) {
            return Err(Error::WrongQubitCount {
                expected: 2,
                given: relaxations.len(),
            });
        }
        let d = (1usize << relaxations.len()) as f64;
        let seconds = within("seconds", seconds, 0.0, f64::MAX)?;
        let published = within(
            "published_infidelity",
            published_infidelity,
            0.0,
            1.0 - 1.0 / d,
        )?;
        let weight = |fidelity: f64, levels: f64| ((levels + 1.0) * fidelity - 1.0) / levels;
        let mut f_relax = 1.0;
        for r in relaxations {
            f_relax *= weight(1.0 - r.average_infidelity(seconds)?, 2.0);
        }
        let f_total = weight(1.0 - published, d);
        let p = (f_relax - f_total) / (f_relax - 1.0 / (d * d));
        // Rounding can leave a hair below zero when the published figure is all relaxation.
        if p < -1e-12 {
            return Err(Error::OutOfRange {
                name: "published_infidelity",
                value: published,
                min: 1.0 - (d * f_relax + 1.0) / (d + 1.0),
                max: 1.0 - 1.0 / d,
            });
        }
        Ok(GateSpec {
            seconds,
            infidelity: p.max(0.0) * (d - 1.0) / d,
        })
    }
}

/// A connection between two qubits: two-qubit gates are possible only across one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Link {
    /// One qubit.
    pub a: usize,
    /// The other.
    pub b: usize,
    /// Their always-on coupling `ζ`, in radians per second
    /// ([`crate::noise::Channel::zz_coupling`]); zero for none.
    pub zz_rad_per_s: f64,
}

/// One qubit described by what it is: its levels and its surroundings, plus the figures only a
/// measurement gives. See [`Device::from_physics`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct QubitPhysics {
    /// Its transition frequency `f₀₁`, in hertz.
    pub frequency_hz: f64,
    /// How much its second step differs from its first, `f₁₂ − f₀₁`, in hertz; negative for
    /// superconducting qubits ([`crate::physics::coupling`]).
    pub anharmonicity_hz: f64,
    /// The temperature of its surroundings, in kelvin.
    pub temperature_k: f64,
    /// Its energy-relaxation time `T1`, in seconds.
    pub t1_s: f64,
    /// Its dephasing time `T2`, in seconds.
    pub t2_s: f64,
    /// Its readout error.
    pub readout: ReadoutError,
    /// The probability that a reset leaves it in `|1⟩`.
    pub reset_error: f64,
}

/// An exchange coupling between two qubits, which becomes a [`Link`]. See
/// [`Device::from_physics`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Coupling {
    /// One qubit.
    pub a: usize,
    /// The other.
    pub b: usize,
    /// The exchange rate `g/2π`, in hertz.
    pub exchange_hz: f64,
}

/// A device's measured properties.
#[derive(Clone, Debug, PartialEq)]
pub struct Device {
    /// Qubit `q`'s properties at index `q`.
    pub qubits: Vec<QubitSpec>,
    /// The gate kinds the device can run. A circuit using another kind cannot run on it.
    pub gates: HashMap<GateKind, GateSpec>,
    /// The connections, each in either order.
    pub links: Vec<Link>,
    /// How long a measurement takes, in seconds.
    pub measure_seconds: f64,
    /// How long a reset takes, in seconds.
    pub reset_seconds: f64,
}

impl Device {
    /// Check every number: probabilities within `[0, 1]`, durations finite and not negative,
    /// infidelities within `[0, 1 − 1/d]`, and links between two different qubits of the device.
    /// (Relaxation was checked when it was built.)
    pub fn check(&self) -> Result<(), Error> {
        for q in &self.qubits {
            within("reset_error", q.reset_error, 0.0, 1.0)?;
        }
        for (kind, gate) in &self.gates {
            within("seconds", gate.seconds, 0.0, f64::MAX)?;
            let d = (1usize << kind.qubits()) as f64;
            within("infidelity", gate.infidelity, 0.0, 1.0 - 1.0 / d)?;
        }
        for link in &self.links {
            for q in [link.a, link.b] {
                if q >= self.qubits.len() {
                    return Err(Error::QubitOutOfRange {
                        qubit: q,
                        num_qubits: self.qubits.len(),
                    });
                }
            }
            if link.a == link.b {
                return Err(Error::RepeatedQubit(link.a));
            }
            finite("zz_rad_per_s", link.zz_rad_per_s)?;
        }
        within("measure_seconds", self.measure_seconds, 0.0, f64::MAX)?;
        within("reset_seconds", self.reset_seconds, 0.0, f64::MAX)?;
        Ok(())
    }

    /// A device from what its qubits are rather than only from what was measured of them: each
    /// qubit's equilibrium population from its frequency and temperature
    /// ([`crate::physics::excited_population`]), and each link's `ZZ` coupling from the two
    /// qubits' frequencies, anharmonicities and exchange coupling
    /// ([`crate::physics::zz_shift_hz`]). `T1`, `T2`, readout and reset still come from
    /// measurement: they depend on materials and wiring that no formula here describes.
    ///
    /// A link's coupling is `ζ = 2π·(ζ/2π)`, the shift turned from hertz to radians per second.
    ///
    /// Errors if a number is out of range for either law, a coupling names a qubit that does not
    /// exist, or the result fails [`Device::check`].
    pub fn from_physics(
        qubits: &[QubitPhysics],
        couplings: &[Coupling],
        gates: HashMap<GateKind, GateSpec>,
        measure_seconds: f64,
        reset_seconds: f64,
    ) -> Result<Device, Error> {
        let specs = qubits
            .iter()
            .map(|q| {
                let population = excited_population(q.frequency_hz, q.temperature_k)?;
                Ok(QubitSpec {
                    relaxation: Relaxation::new(q.t1_s, q.t2_s, population)?,
                    readout: q.readout,
                    reset_error: q.reset_error,
                })
            })
            .collect::<Result<Vec<_>, Error>>()?;
        let qubit = |index: usize| {
            qubits.get(index).ok_or(Error::QubitOutOfRange {
                qubit: index,
                num_qubits: qubits.len(),
            })
        };
        let links = couplings
            .iter()
            .map(|c| {
                let (a, b) = (qubit(c.a)?, qubit(c.b)?);
                let zz_hz = zz_shift_hz(
                    c.exchange_hz,
                    a.frequency_hz,
                    b.frequency_hz,
                    a.anharmonicity_hz,
                    b.anharmonicity_hz,
                )?;
                Ok(Link {
                    a: c.a,
                    b: c.b,
                    zz_rad_per_s: 2.0 * PI * zz_hz,
                })
            })
            .collect::<Result<Vec<_>, Error>>()?;
        let device = Device {
            qubits: specs,
            gates,
            links,
            measure_seconds,
            reset_seconds,
        };
        device.check()?;
        Ok(device)
    }

    /// The link between `a` and `b`, in either order, if there is one.
    pub fn link(&self, a: usize, b: usize) -> Option<&Link> {
        self.links
            .iter()
            .find(|l| (l.a, l.b) == (a, b) || (l.a, l.b) == (b, a))
    }
}

/// The depolarizing probability `p` with average infidelity `infidelity` on `qubits` qubits:
/// `p = (1 − F)·d/(d − 1)`, `d = 2ⁿ`. See the module documentation.
pub fn depolarizing_for_infidelity(infidelity: f64, qubits: usize) -> f64 {
    let d = (1usize << qubits) as f64;
    infidelity * d / (d - 1.0)
}

#[cfg(test)]
#[path = "../../tst/noise/device_tests.rs"]
mod tests;
