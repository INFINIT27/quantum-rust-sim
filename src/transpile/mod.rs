//! The back-end: fitting a circuit onto a chip, and proving the fit computes the same thing.
//!
//! The language turns text into a [`Circuit`] that may use any gate between any qubits. A chip
//! runs only its native gates, only between coupled qubits. This layer closes that gap, in the
//! steps a chip designer's tools take for silicon:
//!
//! 1. **Placement** (`route.rs`): which physical qubit holds each program qubit.
//! 2. **Routing** (`route.rs`): `SWAP`s inserted so every two-qubit gate joins neighbours.
//! 3. **Synthesis** (`synthesis.rs`): every gate rewritten in the device's native gates; any
//!    two-qubit unitary through its core of three numbers (`two_qubit.rs`).
//! 4. **Optimisation** (`optimize.rs`): runs of one-qubit gates fused into at most three turns,
//!    back-to-back pairs that undo each other removed, and runs on a pair of qubits rewritten with
//!    as few entangling gates as they need.
//! 5. **Equivalence** (`unitary.rs`): the result's unitary against the original's, up to a global
//!    phase and the change of layout. The tests check every step this way.
//!
//! Routing comes before synthesis, because the swaps it adds need synthesising too.
//!
//! The chip's shape is a [`Topology`], read from a device's links (or built as a line, ring or
//! grid in `topology.rs`); its native gates are the kinds its device lists.

pub mod constants;
pub mod optimize;
pub mod route;
pub mod synthesis;
pub mod topology;
pub mod two_qubit;
pub mod unitary;

use std::collections::BTreeSet;

pub use optimize::optimize;
pub use route::{place, route, route_with, Routed};
pub use synthesis::{euler_zyz, synthesize};
pub use topology::{grid, line, ring, Topology};
pub use unitary::{circuit_unitary, layout_permutation, phase_distance};

use crate::circuit::{Circuit, GateKind, Instruction};
use crate::error::Error;
use crate::noise::Device;
#[cfg(test)]
use crate::noise::NoiseModel;

/// A circuit fitted to a device, with what the fitting cost.
#[derive(Clone, Debug, PartialEq)]
pub struct Transpiled {
    /// The circuit on the device's physical qubits, in its native gates and wiring.
    pub circuit: Circuit,
    /// Program qubit `i` starts on physical qubit `start[i]`.
    pub start: Vec<usize>,
    /// Program qubit `i` ends on physical qubit `end[i]`; read its final state there.
    pub end: Vec<usize>,
    /// How many swaps routing added.
    pub swaps: usize,
    /// The program's counts, before.
    pub before: Counts,
    /// The fitted circuit's counts.
    pub after: Counts,
}

/// What a circuit costs on a chip: its gates and its depth.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Counts {
    /// One-qubit gates.
    pub one_qubit: usize,
    /// Of those, the turns about Z (`rz`, `phase`, `z`, `s`, `t` and their inverses). A chip
    /// usually makes them in software, by shifting the phase of every later pulse, so they take no
    /// time and add no error; the rest are pulses.
    pub z_turns: usize,
    /// Two-qubit gates. Each is about ten times as error-prone as a one-qubit gate on today's
    /// chips, so this is the number to watch.
    pub two_qubit: usize,
    /// The depth: the most gates any chain of instructions sharing qubits passes through, so the
    /// number of steps the circuit takes when everything that can run at once does.
    pub depth: usize,
}

impl Counts {
    /// Count `circuit`'s gates (conditioned ones included) and its depth.
    pub fn of(circuit: &Circuit) -> Counts {
        let mut counts = Counts {
            one_qubit: 0,
            z_turns: 0,
            two_qubit: 0,
            depth: 0,
        };
        // How many gates the deepest chain ending on each qubit has passed through.
        let mut level = vec![0usize; circuit.num_qubits()];
        for instruction in circuit.instructions() {
            let Instruction::Gate { gate, qubits } = instruction.action() else {
                continue;
            };
            match gate.qubits() {
                1 => counts.one_qubit += 1,
                _ => counts.two_qubit += 1,
            }
            use GateKind::*;
            if matches!(gate.kind(), Rz | Phase | Z | S | SInverse | T | TInverse) {
                counts.z_turns += 1;
            }
            let next = qubits.iter().map(|&q| level[q]).max().unwrap_or(0) + 1;
            for &q in qubits {
                level[q] = next;
            }
            counts.depth = counts.depth.max(next);
        }
        counts
    }
}

impl Topology {
    /// The device's shape: its qubits, joined by its links.
    pub fn of_device(device: &Device) -> Result<Topology, Error> {
        let edges: Vec<(usize, usize)> = device.links.iter().map(|l| (l.a, l.b)).collect();
        Topology::new(device.qubits.len(), &edges)
    }
}

/// The gate kinds `device` runs.
pub fn natives(device: &Device) -> BTreeSet<GateKind> {
    device.gates.keys().copied().collect()
}

/// `circuit` placed, routed, synthesised and optimised for `device`. See the module documentation.
pub fn transpile(circuit: &Circuit, device: &Device) -> Result<Transpiled, Error> {
    let topology = Topology::of_device(device)?;
    let start = place(circuit, &topology)?;
    let routed = route(circuit, &topology, &start)?;
    let natives = natives(device);
    let fitted = optimize(&synthesize(&routed.circuit, &natives)?, &natives)?;
    Ok(Transpiled {
        after: Counts::of(&fitted),
        before: Counts::of(circuit),
        circuit: fitted,
        start: routed.start,
        end: routed.end,
        swaps: routed.swaps,
    })
}

#[cfg(test)]
#[path = "../../tst/transpile/transpile_tests.rs"]
mod tests;
