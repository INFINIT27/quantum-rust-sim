//! When each instruction runs.
//!
//! On a device, instructions on different qubits run at the same time, and a qubit with nothing
//! to do sits idle and decays. The noise model needs both facts, so it first lays the circuit out
//! in time. Each instruction starts as soon as every qubit it involves has finished its previous
//! instruction, and occupies those qubits for its duration. A `Sync` takes no time and only makes
//! its qubits wait for the last of them.
//!
//! An instruction never starts before an earlier instruction on any of its qubits has ended, so
//! the order of instructions on each qubit is the circuit's order.
//!
//! # Classical bits are shared too
//!
//! A conditioned instruction ([`Instruction::When`]) reads classical bits, and a measurement
//! writes one, so two instructions on different qubits can still depend on each other through a
//! bit. Three rules keep every bit's reads and writes in circuit order:
//!
//! - **Read after write:** an instruction reading bit `b` starts no earlier than the end of the
//!   last measurement into `b`, when the controller has the result.
//! - **Write after read:** a measurement into `b` starts no earlier than the start of the last
//!   instruction reading `b`, so it cannot overwrite the value before it is read.
//! - **Write after write:** a measurement into `b` starts no earlier than the start of the last
//!   measurement into `b`, so the bit ends up holding the later one.
//!
//! The compiled program puts operations in order of start time, keeping circuit order among
//! equal starts, and an engine reads or writes a bit at an operation's place in that order. With
//! these rules, that order agrees with the circuit's order for every bit.
//!
//! The controller is taken to act the moment the measurement ends. A real one takes some time to
//! decide (feedback latency); that is a simplification to revisit.

use crate::circuit::circuit::{Circuit, Instruction};
use crate::error::{within, Error};

/// One instruction's place in time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Slot {
    /// When it starts, in seconds from the start of the circuit.
    pub start: f64,
    /// When it ends; equal to `start` for something that takes no time.
    pub end: f64,
}

/// Every instruction's slot, in circuit order, and when the whole circuit ends.
#[derive(Clone, Debug, PartialEq)]
pub struct Timeline {
    /// One slot per instruction, in circuit order.
    pub slots: Vec<Slot>,
    /// When the last instruction ends, in seconds.
    pub end: f64,
}

/// Lay `circuit` out in time, each instruction starting as early as its qubits allow and lasting
/// `duration(instruction)` seconds (a `Sync` always lasts zero). Errors if `duration` does, or
/// gives a negative or non-finite duration.
pub fn lay_out(
    circuit: &Circuit,
    mut duration: impl FnMut(&Instruction) -> Result<f64, Error>,
) -> Result<Timeline, Error> {
    let mut free_at = vec![0.0f64; circuit.num_qubits()];
    let bits = circuit.num_bits();
    // When the value in each bit is available, and when it was last read and last written.
    let mut ready_at = vec![0.0f64; bits];
    let mut last_read = vec![0.0f64; bits];
    let mut last_write = vec![0.0f64; bits];
    let mut slots = Vec::with_capacity(circuit.instructions().len());
    let mut end = 0.0f64;
    for instruction in circuit.instructions() {
        let qubits = instruction.qubits();
        let reads: Vec<usize> = instruction
            .condition()
            .map(|c| c.bits().collect())
            .unwrap_or_default();
        let writes = instruction.bit_written();
        let mut start = qubits.iter().map(|&q| free_at[q]).fold(0.0, f64::max);
        for &b in &reads {
            start = start.max(ready_at[b]);
        }
        if let Some(b) = writes {
            start = start.max(last_read[b]).max(last_write[b]);
        }
        let length = match instruction {
            Instruction::Sync { .. } => 0.0,
            _ => within("duration", duration(instruction)?, 0.0, f64::MAX)?,
        };
        for &q in &qubits {
            free_at[q] = start + length;
        }
        for &b in &reads {
            last_read[b] = last_read[b].max(start);
        }
        if let Some(b) = writes {
            last_write[b] = start;
            ready_at[b] = start + length;
        }
        end = end.max(start + length);
        slots.push(Slot {
            start,
            end: start + length,
        });
    }
    Ok(Timeline { slots, end })
}

#[cfg(test)]
#[path = "../../tst/circuit/timing_tests.rs"]
mod tests;
