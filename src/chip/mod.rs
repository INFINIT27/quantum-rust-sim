//! Designing the chip itself: where its qubits sit, which are wired together, and the frequency
//! of each, checked against the physics before anything is made.
//!
//! The back-end (`crate::transpile`) fits a program to a chip that exists. This layer goes one
//! step back, to the chip's design, as a silicon designer lays out cells and wires before a
//! program of gates is mapped onto them:
//!
//! 1. **Layout** (`layout.rs`): the qubits and couplers, as a line, a ring, a grid or a heavy
//!    hexagon.
//! 2. **Frequency plan** (`plan.rs`): a frequency for each qubit so that no two that interact
//!    collide, with every `ZZ` shift within a budget and the largest margin to spare; derived from
//!    the levels of two coupled qubits (`crate::physics::coupling`).
//! 3. **Yield** (`plan.rs`): how often a chip made with its frequencies a little off still has no
//!    collision.
//! 4. **Device** (`plan.rs`): the chip as a [`Device`], built from its physics, so a program can
//!    be fitted to it and run.
//!
//! Then the question a design answers: which shape gives a program the best outcome, with its
//! swaps on one side and its collisions on the other.

pub mod constants;
pub mod layout;
pub mod plan;

pub use layout::{Layout, Shape};
pub use plan::{
    check, colour, device, fabrication_yield, made, plan, reach, Check, ChipSpec, Collision,
    Levels, Plan,
};

use std::collections::HashMap;

use crate::chip::constants::{
    TYPICAL_ANHARMONICITY_HZ, TYPICAL_BAND_HZ, TYPICAL_CZ, TYPICAL_EXCHANGE_HZ,
    TYPICAL_MEASURE_RESET_S, TYPICAL_READOUT_FLIPS, TYPICAL_RESET_ERROR, TYPICAL_RX, TYPICAL_T1_S,
    TYPICAL_T2_S, TYPICAL_TEMPERATURE_K, TYPICAL_ZZ_BUDGET_HZ,
};
use crate::circuit::GateKind;
use crate::error::Error;
use crate::noise::{Device, GateSpec, ReadoutError, Relaxation};
use crate::physics::excited_population;

/// A designed chip: its layout, its frequency plan, and the device it makes.
#[derive(Clone, Debug, PartialEq)]
pub struct Design {
    /// Where its qubits sit and how they are wired.
    pub layout: Layout,
    /// Each qubit's frequency, and what they do.
    pub plan: Plan,
    /// The chip as a device, from its physics.
    pub device: Device,
}

/// A chip of `layout` made to `spec`: the best frequency plan, and its device. Errors if no plan
/// fits ([`Error::NoFrequencyPlan`]) or the device is refused.
pub fn design(layout: Layout, spec: &ChipSpec) -> Result<Design, Error> {
    let plan = plan(&layout, spec)?;
    let device = device(&layout, spec, &plan.frequencies_hz)?;
    Ok(Design {
        layout,
        plan,
        device,
    })
}

/// The figures of a typical fixed-frequency transmon chip (`constants.rs`), running turns about Z
/// (free), turns about X and `CZ`. The gates' published errors are turned into the error beyond
/// relaxation, for a qubit at the middle of the band.
pub fn typical_transmon() -> Result<ChipSpec, Error> {
    let middle = (TYPICAL_BAND_HZ[0] + TYPICAL_BAND_HZ[1]) / 2.0;
    let relaxation = Relaxation::new(
        TYPICAL_T1_S,
        TYPICAL_T2_S,
        excited_population(middle, TYPICAL_TEMPERATURE_K)?,
    )?;
    let gates = HashMap::from([
        (
            GateKind::Rz,
            GateSpec {
                seconds: 0.0,
                infidelity: 0.0,
            },
        ),
        (
            GateKind::Rx,
            GateSpec::from_published(TYPICAL_RX[0], TYPICAL_RX[1], &[relaxation])?,
        ),
        (
            GateKind::Cz,
            GateSpec::from_published(TYPICAL_CZ[0], TYPICAL_CZ[1], &[relaxation, relaxation])?,
        ),
    ]);
    Ok(ChipSpec {
        band_hz: TYPICAL_BAND_HZ,
        anharmonicity_hz: TYPICAL_ANHARMONICITY_HZ,
        exchange_hz: TYPICAL_EXCHANGE_HZ,
        zz_budget_hz: TYPICAL_ZZ_BUDGET_HZ,
        temperature_k: TYPICAL_TEMPERATURE_K,
        t1_s: TYPICAL_T1_S,
        t2_s: TYPICAL_T2_S,
        readout: ReadoutError::new(TYPICAL_READOUT_FLIPS[0], TYPICAL_READOUT_FLIPS[1])?,
        reset_error: TYPICAL_RESET_ERROR,
        gates,
        measure_seconds: TYPICAL_MEASURE_RESET_S[0],
        reset_seconds: TYPICAL_MEASURE_RESET_S[1],
    })
}

#[cfg(test)]
#[path = "../../tst/chip/chip_tests.rs"]
mod tests;
