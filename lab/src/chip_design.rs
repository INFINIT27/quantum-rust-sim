//! Designing a chip in the lab: the figures a designer chooses, the chip they give, and how often
//! one made with its frequencies a little off still works.
//!
//! The library designs a chip ([`quantum_sim::chip`]): a layout of qubits and couplers, and a
//! frequency for each qubit so that no two that interact collide, with every `ZZ` shift within a
//! budget. This module holds what the lab's design window lets one change, and works out what the
//! window draws from it; the window itself is in [`crate::app`].
//!
//! - **What can be changed** ([`ChipSettings`]): the shape and size, the band the frequencies lie
//!   in, the anharmonicity, the couplers' exchange rate, the `ZZ` budget, and how far off a chip's
//!   frequencies are made. Everything else (coherence times, gate errors, readout) is the typical
//!   transmon's ([`quantum_sim::chip::typical_transmon`]).
//! - **What it gives** ([`DesignView`]): the design (layout, plan, device), and its yield.
//! - **A chip as made** ([`made_chip`]): one chip with its frequencies drawn off the plan, and
//!   what they do, so a collision can be seen where it happens.
//!
//! A program runs on the designed chip through [`crate::device::DevicePreset::Designed`], which
//! designs the same chip, large enough for the program.

use quantum_sim::chip::constants::{
    TYPICAL_ANHARMONICITY_HZ, TYPICAL_BAND_HZ, TYPICAL_EXCHANGE_HZ, TYPICAL_ZZ_BUDGET_HZ,
};
use quantum_sim::chip::{
    check, design, fabrication_yield, made, typical_transmon, Check, ChipSpec, Design, Layout,
    Shape,
};
use quantum_sim::Error;

use crate::constants::{
    CHIP_DESIGN_DEFAULT_QUBITS, CHIP_DESIGN_SCATTER_HZ, CHIP_DESIGN_YIELD_SAMPLES,
    CHIP_DESIGN_YIELD_SEED,
};

/// What the design window lets one choose. Everything else is the typical transmon's.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChipSettings {
    /// The layout's shape.
    pub shape: Shape,
    /// The qubits asked for; the layout is the smallest of its shape with at least these, or
    /// with the program's qubits if it has more.
    pub qubits: usize,
    /// The band the frequencies lie in, lowest and highest, in hertz.
    pub band_hz: [f64; 2],
    /// Every qubit's anharmonicity, in hertz (negative for a transmon).
    pub anharmonicity_hz: f64,
    /// Every coupler's exchange rate `g/2π`, in hertz.
    pub exchange_hz: f64,
    /// The largest `|ZZ|` a coupler may have, in hertz.
    pub zz_budget_hz: f64,
    /// How far off each frequency is made, as a Gaussian's spread, in hertz.
    pub scatter_hz: f64,
}

impl Default for ChipSettings {
    /// A heavy hexagon of the default size, with the typical transmon's figures.
    fn default() -> Self {
        ChipSettings {
            shape: Shape::HeavyHex,
            qubits: CHIP_DESIGN_DEFAULT_QUBITS,
            band_hz: TYPICAL_BAND_HZ,
            anharmonicity_hz: TYPICAL_ANHARMONICITY_HZ,
            exchange_hz: TYPICAL_EXCHANGE_HZ,
            zz_budget_hz: TYPICAL_ZZ_BUDGET_HZ,
            scatter_hz: CHIP_DESIGN_SCATTER_HZ,
        }
    }
}

impl ChipSettings {
    /// The chip's figures: the typical transmon's, with these settings in place.
    pub fn spec(&self) -> Result<ChipSpec, Error> {
        let mut spec = typical_transmon()?;
        spec.band_hz = self.band_hz;
        spec.anharmonicity_hz = self.anharmonicity_hz;
        spec.exchange_hz = self.exchange_hz;
        spec.zz_budget_hz = self.zz_budget_hz;
        Ok(spec)
    }

    /// The layout for a program of `program_qubits`: the smallest of this shape with at least
    /// [`ChipSettings::qubits`] and at least `program_qubits`.
    pub fn layout(&self, program_qubits: usize) -> Result<Layout, Error> {
        Layout::for_qubits(self.shape, self.qubits.max(program_qubits))
    }
}

/// A designed chip and its yield: what the design window draws.
#[derive(Debug, Clone, PartialEq)]
pub struct DesignView {
    /// The layout, the frequency plan, and the device.
    pub design: Design,
    /// The figures it was designed with.
    pub spec: ChipSpec,
    /// The fraction of chips made [`ChipSettings::scatter_hz`] off that have no collision.
    pub yield_fraction: f64,
}

/// The chip `settings` give for a program of `program_qubits`, and its yield. Errors if the
/// figures are out of range, or with [`Error::NoFrequencyPlan`] if no frequency plan fits the
/// band and budget.
pub fn design_view(settings: &ChipSettings, program_qubits: usize) -> Result<DesignView, Error> {
    let spec = settings.spec()?;
    let design = design(settings.layout(program_qubits)?, &spec)?;
    let yield_fraction = fabrication_yield(
        &design.layout,
        &spec,
        &design.plan.frequencies_hz,
        settings.scatter_hz,
        CHIP_DESIGN_YIELD_SAMPLES,
        CHIP_DESIGN_YIELD_SEED,
    )?;
    Ok(DesignView {
        design,
        spec,
        yield_fraction,
    })
}

/// One chip of `view` as made, its frequencies `scatter_hz` off the plan with the draws from
/// `seed`, and what they do: its collisions, if any, and its `ZZ` shifts.
pub fn made_chip(
    view: &DesignView,
    scatter_hz: f64,
    seed: u64,
) -> Result<(Vec<f64>, Check), Error> {
    let frequencies = made(&view.design.plan.frequencies_hz, scatter_hz, seed)?;
    let result = check(&view.design.layout, &view.spec, &frequencies)?;
    Ok((frequencies, result))
}

/// Where `frequency_hz` lies in `band_hz`, from 0 at its bottom to 1 at its top, clamped: the
/// shade a qubit is drawn in.
pub fn shade(frequency_hz: f64, band_hz: [f64; 2]) -> f32 {
    let width = band_hz[1] - band_hz[0];
    if width <= 0.0 {
        return 0.5;
    }
    ((frequency_hz - band_hz[0]) / width).clamp(0.0, 1.0) as f32
}

#[cfg(test)]
#[path = "../tst/chip_design_tests.rs"]
mod tests;
