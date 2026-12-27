//! Noise: channels, relaxation, readout error, devices, and compiling a noisy program.
//!
//! From the bottom up:
//! - [`Channel`]: noise on one or two qubits, as operators that preserve probability.
//! - [`Relaxation`]: a qubit's `T1`, `T2` and equilibrium population, and the channel of relaxing
//!   for a time, derived from the master equation.
//! - [`ReadoutError`]: a measurement recording the wrong value.
//! - [`average_fidelity`] and [`pauli_twirl`]: how close a channel is to doing nothing, and the
//!   Pauli channel with the same average fidelity; [`no_error_probability`], how likely a whole
//!   run is to have no error.
//! - [`Device`]: the measured numbers of a piece of hardware, or ([`Device::from_physics`]) some of
//!   them worked out from its frequencies and temperature.
//! - [`NoiseModel`]: which channels follow which operations; [`NoiseModel::compile`] turns a
//!   circuit into the [`Program`] every engine runs.

pub mod channel;
pub mod device;
pub mod fidelity;
pub mod model;
pub mod readout;
pub mod relaxation;

pub use channel::{Channel, Form};
pub use device::{
    depolarizing_for_infidelity, Coupling, Device, GateSpec, Link, QubitPhysics, QubitSpec,
};
pub use fidelity::{average_fidelity, error_free_probability, no_error_probability, pauli_twirl};
pub use model::{NoiseModel, Op, Program};
pub use readout::{scramble, unscramble, ReadoutError};
pub use relaxation::Relaxation;
