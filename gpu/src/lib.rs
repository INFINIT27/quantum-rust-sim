//! The trajectory engine of `quantum-sim`, with its state vector on the GPU.
//!
//! [`GpuTrajectories`] implements the library's [`quantum_sim::Engine`], so anything that runs a
//! program on the CPU engines runs it here unchanged. It is the CPU trajectory engine's algorithm,
//! with the passes over the amplitudes moved to compute shaders ([`kernels`]): worth it for large
//! states, where each pass is hundreds of megabytes.
//!
//! A crate of its own, so the simulator library keeps its general-tools-only dependencies and only
//! this crate talks to a GPU (through `wgpu`).

#![warn(missing_docs)]

pub mod constants;
pub mod engine;
pub mod kernels;

pub use engine::{GpuRun, GpuTrajectories};
pub use kernels::{Gpu, GpuError, GpuState};
