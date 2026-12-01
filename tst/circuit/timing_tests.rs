//! Tests for `timing.rs`.

use super::*;
use crate::circuit::{Condition, Gate};

/// One-qubit gates 10 ns, two-qubit gates 50 ns, measurement 100 ns, reset 30 ns.
fn durations(instruction: &Instruction) -> Result<f64, Error> {
    Ok(match instruction.action() {
        Instruction::Gate { gate, .. } if gate.qubits() == 2 => 50e-9,
        Instruction::Gate { .. } => 10e-9,
        Instruction::Measure { .. } => 100e-9,
        Instruction::Reset { .. } => 30e-9,
        Instruction::Wait { seconds, .. } => *seconds,
        Instruction::Sync { .. } | Instruction::When { .. } => 0.0,
    })
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-18
}

#[test]
fn separate_qubits_run_together_and_a_shared_qubit_waits() {
    let mut c = Circuit::new(3, 0);
    c.h(0)
        .unwrap()
        .h(1)
        .unwrap()
        .cnot(0, 1)
        .unwrap()
        .x(2)
        .unwrap();
    let t = lay_out(&c, durations).unwrap();
    assert!(close(t.slots[0].start, 0.0) && close(t.slots[1].start, 0.0));
    assert!(close(t.slots[2].start, 10e-9) && close(t.slots[2].end, 60e-9));
    assert!(close(t.slots[3].start, 0.0));
    assert!(close(t.end, 60e-9));
}

#[test]
fn sync_makes_its_qubits_wait_for_the_last_of_them() {
    let mut c = Circuit::new(2, 0);
    c.wait(0, 200e-9)
        .unwrap()
        .sync(&[0, 1])
        .unwrap()
        .x(1)
        .unwrap();
    let t = lay_out(&c, durations).unwrap();
    assert!(close(t.slots[1].start, 200e-9) && close(t.slots[1].end, 200e-9));
    assert!(close(t.slots[2].start, 200e-9));
    let mut free = Circuit::new(2, 0);
    free.wait(0, 200e-9).unwrap().x(1).unwrap();
    assert!(close(
        lay_out(&free, durations).unwrap().slots[1].start,
        0.0
    ));
}

#[test]
fn a_bad_duration_stops_the_layout() {
    let mut c = Circuit::new(1, 0);
    c.x(0).unwrap();
    assert_eq!(
        lay_out(&c, |_| Err(Error::NoGateDuration("x"))),
        Err(Error::NoGateDuration("x"))
    );
    assert!(lay_out(&c, |_| Ok(-1.0)).is_err());
}

#[test]
fn a_conditioned_gate_waits_for_the_measurement_it_reads() {
    // Qubit 1 is free at once, but its X reads bit 0, which qubit 0's measurement fills at
    // 10 + 100 ns.
    let mut c = Circuit::new(2, 1);
    c.h(0).unwrap().measure(0, 0).unwrap();
    c.when(
        Condition::is_one(0),
        Instruction::Gate {
            gate: Gate::X,
            qubits: vec![1],
        },
    )
    .unwrap();
    let t = lay_out(&c, durations).unwrap();
    assert!(close(t.slots[2].start, 110e-9) && close(t.slots[2].end, 120e-9));
}

#[test]
fn a_measurement_waits_to_overwrite_a_bit_until_it_has_been_read_and_written() {
    // Bit 0 is written by qubit 0 at 0–100 ns and read by qubit 1 from 100 ns. Qubit 2 is free
    // from the start, but its measurement into bit 0 must start after that read starts.
    let mut c = Circuit::new(3, 1);
    c.measure(0, 0).unwrap();
    c.when(
        Condition::is_one(0),
        Instruction::Gate {
            gate: Gate::X,
            qubits: vec![1],
        },
    )
    .unwrap();
    c.measure(2, 0).unwrap();
    let t = lay_out(&c, durations).unwrap();
    assert!(close(t.slots[1].start, 100e-9));
    assert!(close(t.slots[2].start, 100e-9));
    // Without the read, the second measurement still starts no earlier than the first, so the
    // bit ends up holding the later one in circuit order.
    let mut w = Circuit::new(2, 1);
    w.wait(0, 50e-9)
        .unwrap()
        .measure(0, 0)
        .unwrap()
        .measure(1, 0)
        .unwrap();
    let t = lay_out(&w, durations).unwrap();
    assert!(close(t.slots[2].start, 50e-9));
}
