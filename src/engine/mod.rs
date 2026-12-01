//! The engines that run a [`crate::noise::Program`].
//!
//! - [`Exact`]: the density matrix. No statistical error; up to `MAX_DENSITY_QUBITS`.
//! - [`Trajectories`]: many pure-state runs with random noise. Statistical; up to
//!   `MAX_STATE_QUBITS`; the same seed gives the same result on any number of threads.
//!
//! Both implement [`Engine`] and share the kernels in `kernel.rs`.

pub mod backend;
pub mod constants;
pub mod density;
pub mod exact;
pub mod kernel;
pub mod state;
pub mod trajectories;

pub use backend::{Engine, Estimate, Outcomes};
pub use density::Density;
pub use exact::{Exact, ExactRun};
pub use state::State;
pub use trajectories::{Trajectories, TrajectoryRun};
