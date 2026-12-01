//! Circuits: the gates, the instructions, and when each runs.
//!
//! A [`Circuit`] describes the ideal computation. Noise is added when it is compiled with a
//! [`crate::noise::NoiseModel`].

#[allow(clippy::module_inception)] // `circuit::circuit::Circuit` reads better than a new name.
pub mod circuit;
pub mod condition;
pub mod gate;
pub mod timing;

pub use circuit::{Circuit, Instruction};
pub use condition::Condition;
pub use gate::{Gate, GateKind};
pub use timing::{lay_out, Slot, Timeline};
