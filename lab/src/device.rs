//! The hardware a program runs on: no noise at all, or a typical superconducting chip.
//!
//! The lab offers presets, not a device editor: a choice between the ideal computation and a
//! realistic one shows what noise does to a program, which is the lesson. The numbers are in
//! [`crate::constants`] and documented there.

use std::collections::HashMap;

use quantum_sim::physics::excited_population;
use quantum_sim::{
    Device, Error, GateKind, GateSpec, Link, NoiseModel, QubitSpec, ReadoutError, Relaxation,
};

use crate::constants::{
    SC_FREQUENCY_HZ, SC_MEASURE_S, SC_NEIGHBOUR_ZZ_RAD_S, SC_ONE_QUBIT_GATE_S,
    SC_ONE_QUBIT_INFIDELITY, SC_READ_FLIP_FROM_0, SC_READ_FLIP_FROM_1, SC_RESET_ERROR, SC_RESET_S,
    SC_T1_S, SC_T2_S, SC_TEMPERATURE_K, SC_TWO_QUBIT_GATE_S, SC_TWO_QUBIT_INFIDELITY,
};

/// Which hardware a run simulates.
#[derive(Debug, Default, Copy, Clone, PartialEq, Eq)]
pub enum DevicePreset {
    /// No noise: the computation exactly as written.
    #[default]
    Ideal,
    /// A typical superconducting chip: decay, dephasing, thermal excitation, gate errors, readout
    /// and reset errors, and crosstalk between neighbours, with real gate durations.
    Superconducting,
}

impl DevicePreset {
    /// Every preset, in the order the lab lists them.
    pub const ALL: [Self; 2] = [Self::Ideal, Self::Superconducting];

    /// The preset's name in the lab.
    pub fn name(self) -> &'static str {
        match self {
            Self::Ideal => "Ideal (no noise)",
            Self::Superconducting => "Superconducting chip",
        }
    }

    /// One sentence on what the preset simulates, for its hover text.
    pub fn description(self) -> &'static str {
        match self {
            Self::Ideal => {
                "The computation exactly as written: no decay, no gate errors, no misreads."
            }
            Self::Superconducting => {
                "T1 100 µs, T2 80 µs at 50 mK; gates 30 ns (0.1% error) and 300 ns (1%); \
                 readout errors 2% and 4%; crosstalk between neighbours."
            }
        }
    }

    /// The device for `num_qubits` qubits, or `None` for [`DevicePreset::Ideal`].
    ///
    /// Every pair of qubits is linked, so a two-qubit gate can join any two, and only neighbours
    /// (`q` and `q + 1`) carry the always-on coupling. A real chip connects only some pairs; the
    /// lab allows every pair, so that any program the language accepts can run.
    pub fn device(self, num_qubits: usize) -> Result<Option<Device>, Error> {
        if self == Self::Ideal {
            return Ok(None);
        }
        let qubit = QubitSpec {
            relaxation: Relaxation::new(
                SC_T1_S,
                SC_T2_S,
                excited_population(SC_FREQUENCY_HZ, SC_TEMPERATURE_K)?,
            )?,
            readout: ReadoutError::new(SC_READ_FLIP_FROM_0, SC_READ_FLIP_FROM_1)?,
            reset_error: SC_RESET_ERROR,
        };
        let gates: HashMap<GateKind, GateSpec> = GateKind::ALL
            .iter()
            .map(|&kind| {
                let spec = if kind.qubits() == 2 {
                    GateSpec {
                        seconds: SC_TWO_QUBIT_GATE_S,
                        infidelity: SC_TWO_QUBIT_INFIDELITY,
                    }
                } else {
                    GateSpec {
                        seconds: SC_ONE_QUBIT_GATE_S,
                        infidelity: SC_ONE_QUBIT_INFIDELITY,
                    }
                };
                (kind, spec)
            })
            .collect();
        let links = (0..num_qubits)
            .flat_map(|a| (a + 1..num_qubits).map(move |b| (a, b)))
            .map(|(a, b)| Link {
                a,
                b,
                zz_rad_per_s: if b == a + 1 {
                    SC_NEIGHBOUR_ZZ_RAD_S
                } else {
                    0.0
                },
            })
            .collect();
        Ok(Some(Device {
            qubits: vec![qubit; num_qubits],
            gates,
            links,
            measure_seconds: SC_MEASURE_S,
            reset_seconds: SC_RESET_S,
        }))
    }

    /// The noise model for `num_qubits` qubits on this preset.
    pub fn noise_model(self, num_qubits: usize) -> Result<NoiseModel, Error> {
        match self.device(num_qubits)? {
            Some(device) => NoiseModel::for_device(device),
            None => Ok(NoiseModel::none()),
        }
    }
}

#[cfg(test)]
#[path = "../tst/device_tests.rs"]
mod tests;
