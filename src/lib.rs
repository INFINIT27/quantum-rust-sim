//! A quantum computer simulated on this machine, noise included, built from the physics up.
//!
//! Nothing here talks to hardware. A circuit runs in full in memory, with the imperfections a real
//! device has: qubits losing energy and phase over time (`T1`, `T2`), gates slightly wrong,
//! neighbouring qubits coupling, measurements misreading, resets missing. Every formula is derived
//! in the documentation of the code that uses it, from the Schrödinger equation, the Born rule, the
//! Lindblad master equation and the canonical distribution.
//!
//! # Layers
//!
//! - [`physics`]: physical constants and the thermal equilibrium of a qubit.
//! - [`linalg`]: complex matrices and Pauli products.
//! - [`circuit`]: gates, circuits, and when each instruction runs.
//! - [`noise`]: channels, relaxation, readout error, devices, and compiling a noisy [`Program`].
//! - [`engine`]: [`Exact`] (density matrix, up to 12 qubits, the reference) and [`Trajectories`]
//!   (random pure-state runs, up to 30 qubits).
//! - [`transpile`]: the back-end: placing, routing and synthesising a circuit for a device's
//!   wiring and native gates, and checking the result is the same computation.
//! - [`chip`]: designing the chip itself: its layout of qubits and couplers, each qubit's
//!   frequency chosen so that no two collide, the yield once made, and the [`Device`] it is.
//! - [`lang`]: the language, program text compiled into a [`Circuit`]; and device files, text
//!   read into a [`Device`].
//!
//! # Example
//!
//! A qubit excited and then left alone for one `T1` keeps its excitation with probability `1/e`:
//!
//! ```
//! use std::collections::HashMap;
//! use quantum_sim::{
//!     Circuit, Device, Engine, Exact, GateKind, GateSpec, NoiseModel, QubitSpec, ReadoutError,
//!     Relaxation,
//! };
//!
//! let t1 = 100e-6;
//! let device = Device {
//!     qubits: vec![QubitSpec {
//!         relaxation: Relaxation::new(t1, 2.0 * t1, 0.0)?,
//!         readout: ReadoutError::perfect(),
//!         reset_error: 0.0,
//!     }],
//!     gates: HashMap::from([(GateKind::X, GateSpec { seconds: 0.0, infidelity: 0.0 })]),
//!     links: vec![],
//!     measure_seconds: 0.0,
//!     reset_seconds: 0.0,
//! };
//!
//! let mut circuit = Circuit::new(1, 1);
//! circuit.x(0)?.wait(0, t1)?.measure(0, 0)?;
//! let program = NoiseModel::for_device(device)?.compile(&circuit)?;
//!
//! let p1 = Exact.outcomes(&program)?.probability(1);
//! assert!((p1 - (-1.0f64).exp()).abs() < 1e-12);
//! # Ok::<(), quantum_sim::Error>(())
//! ```

#![warn(missing_docs)]

pub mod chip;
pub mod circuit;
pub mod constants;
pub mod engine;
pub mod error;
pub mod lang;
pub mod linalg;
pub mod noise;
pub mod physics;
pub mod transpile;

#[cfg(test)]
#[path = "../tst/support.rs"]
mod support;

pub use circuit::{Circuit, Condition, Gate, GateKind, Instruction};
pub use engine::{Density, Engine, Estimate, Exact, ExactRun, Outcomes, State, Trajectories};
pub use error::Error;
pub use linalg::{Complex, Matrix, Pauli, PauliProduct};
pub use noise::{
    Channel, Coupling, Device, Form, GateSpec, Link, NoiseModel, Op, Program, QubitPhysics,
    QubitSpec, ReadoutError, Relaxation,
};
