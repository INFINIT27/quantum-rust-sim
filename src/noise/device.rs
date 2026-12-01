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

use crate::circuit::GateKind;
use crate::error::{finite, within, Error};
use crate::noise::readout::ReadoutError;
use crate::noise::relaxation::Relaxation;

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
