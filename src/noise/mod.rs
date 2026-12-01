//! Noise: channels, relaxation, readout error, devices, and compiling a noisy program.
//!
//! From the bottom up:
//! - [`Channel`]: noise on one or two qubits, as operators that preserve probability.
//! - [`Relaxation`]: a qubit's `T1`, `T2` and equilibrium population, and the channel of relaxing
//!   for a time, derived from the master equation.
//! - [`ReadoutError`]: a measurement recording the wrong value.
//! - [`Device`]: the measured numbers of a piece of hardware.
//! - [`NoiseModel`]: which channels follow which operations; [`NoiseModel::compile`] turns a
//!   circuit into the [`Program`] every engine runs.

pub mod channel;
pub mod device;
pub mod model;
pub mod readout;
pub mod relaxation;

pub use channel::{Channel, Form};
pub use device::{depolarizing_for_infidelity, Device, GateSpec, Link, QubitSpec};
pub use model::{NoiseModel, Op, Program};
pub use readout::{scramble, unscramble, ReadoutError};
pub use relaxation::Relaxation;
