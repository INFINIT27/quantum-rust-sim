//! The quantum lab: a desktop app to write a program in the `quantum-sim` language, see its circuit
//! drawn as it is typed, and run it, ideal or on a noisy superconducting chip.
//!
//! The model is plain Rust, testable without a window; only [`app`] paints.
//!
//! - [`lab`]: the program being edited, what it compiles to, the run settings, and runs on a
//!   thread of their own.
//! - [`diagram`]: a circuit laid out as wires and columns.
//! - [`device`]: the hardware presets, ideal or a superconducting chip, wired every pair to every
//!   pair or in a line.
//! - [`fitting`]: a program fitted to a chip that runs only its native gates, drawn, with what it
//!   cost.
//! - [`chip_design`]: designing a chip: its shape, size and figures, the frequency plan they give,
//!   its yield, and a chip as made.
//! - [`examples`]: the example programs.
//! - [`prose`]: comments and messages as formatted text: code, bold, paragraphs, lists.
//! - [`calculator`]: sums such as `13 × 7` written as circuits from the library, and the answer
//!   read back from the outcomes.
//! - [`saved`]: examples of one's own, saved to and deleted from a folder of the user's.
//! - [`shor`]: the classical half of Shor's algorithm, from outcomes to the period and factors.
//! - [`steps`]: the state between the circuit's columns, to show what each step did.
//! - [`app`]: the window, with `eframe`.
//! - [`constants`]: the chip's numbers, the run's defaults, and the window's sizes.
//!
//! Run it with `cargo run --release -p quantum-lab`.

#![warn(missing_docs)]

pub mod app;
pub mod calculator;
pub mod chip_design;
pub mod constants;
pub mod device;
pub mod diagram;
pub mod examples;
pub mod fitting;
pub mod lab;
pub mod prose;
pub mod saved;
pub mod shor;
pub mod steps;

pub use app::LabApp;
pub use calculator::{Answer, Calculation, Operation};
pub use chip_design::{ChipSettings, DesignView};
pub use device::DevicePreset;
pub use diagram::{Diagram, Glyph, Item, Mark};
pub use examples::Example;
pub use fitting::Fit;
pub use lab::{EngineChoice, Lab, OutcomeRow, Report};
pub use saved::{SavedExample, Shelf};
pub use steps::{BasisRow, QubitView, Snapshot};
