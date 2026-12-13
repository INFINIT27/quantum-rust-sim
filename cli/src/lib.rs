//! `qsim`: run a program file on a device file, from the command line.
//!
//! ```text
//! qsim teleport.qsim --device chip.qdev --engine trajectories --shots 4000 --expect "Z(c)"
//! ```
//!
//! The program is compiled by the language ([`quantum_sim::lang`]), the device read from its file
//! ([`quantum_sim::lang::read_device`]), the two joined by the noise model, and the result run on
//! the exact engine, the trajectory engine, or the trajectory engine on the GPU. What it prints is
//! described in [`mod@run`]. `qsim experiment ghz` runs an experiment instead, described in
//! [`experiment`].
//!
//! A crate of its own because it offers the GPU engine, which lives in `quantum-gpu`; the
//! library itself knows nothing of either.

#![warn(missing_docs)]

pub mod constants;
pub mod experiment;
pub mod options;
pub mod run;

pub use experiment::{run_ghz, ExperimentOptions};
pub use options::{parse_args, Command, EngineChoice, Options, USAGE};
pub use run::{run, Sources};
