use std::collections::HashMap;

use super::*;
use crate::engine::{Engine, Exact};
use crate::noise::{GateSpec, Link, Program, QubitSpec, ReadoutError, Relaxation};

/// A noiseless device of `n` qubits joined by `edges`, running only `natives`. Noise is beside the
/// point here: the tests compare what the circuit computes.
fn chip(n: usize, edges: &[(usize, usize)], natives: &[GateKind]) -> Device {
    let spec = GateSpec {
        seconds: 0.0,
        infidelity: 0.0,
    };
    Device {
        qubits: vec![
            QubitSpec {
                relaxation: Relaxation::new(f64::INFINITY, f64::INFINITY, 0.0).unwrap(),
                readout: ReadoutError::perfect(),
                reset_error: 0.0,
            };
            n
        ],
        gates: natives
            .iter()
            .map(|&k| (k, spec))
            .collect::<HashMap<_, _>>(),
        links: edges
            .iter()
            .map(|&(a, b)| Link {
                a,
                b,
                zz_rad_per_s: 0.0,
            })
            .collect(),
        measure_seconds: 0.0,
        reset_seconds: 0.0,
    }
}

/// Grover's search for 11 among 16 (as in the lab's example), with the library's triply
/// controlled phase: every kind of gate, between every pair of its four qubits.
pub(crate) const GROVER: &str = "
use controlled.cccphase
gate mark_eleven(q[]) {
  q[2].x
  q[0].cccphase(q[1], q[2], q[3], pi)
  q[2].x
}
gate diffuse(q[]) {
  q.h
  q.x
  q[0].cccphase(q[1], q[2], q[3], pi)
  q.x
  q.h
}
qubit q[4]
bit m[4]
q.h
for k in 0..3 {
  q.mark_eleven
  q.diffuse
}
q => m
";

#[test]
fn grover_fitted_to_a_line_of_six_with_rz_rx_and_cz_finds_the_same_item() {
    let program = crate::lang::compile(GROVER).unwrap().circuit;
    let device = chip(6, &line(6), &[GateKind::Rz, GateKind::Rx, GateKind::Cz]);
    let fitted = transpile(&program, &device).unwrap();
    for instruction in fitted.circuit.instructions() {
        if let Instruction::Gate { gate, qubits } = instruction.action() {
            assert!(device.gates.contains_key(&gate.kind()), "{gate:?}");
            if let [a, b] = qubits[..] {
                assert!(device.link(a, b).is_some());
            }
        }
    }
    let before = Exact.outcomes(&Program::ideal(&program)).unwrap();
    let after = Exact
        .outcomes(
            &NoiseModel::for_device(device)
                .unwrap()
                .compile(&fitted.circuit)
                .unwrap(),
        )
        .unwrap();
    for outcome in 0..16 {
        assert!(
            (before.probability(outcome) - after.probability(outcome)).abs() < 1e-10,
            "{outcome}"
        );
    }
    assert!((after.probability(0b1011) - 0.9613).abs() < 1e-4);
}

#[test]
fn the_report_counts_three_entangling_gates_for_every_swap() {
    // A star of CNOTs from qubit 0 (a GHZ state) on a line: CNOT becomes one CZ, and every swap
    // three, so the two-qubit count grows by at most 3 per swap (less where a swap's last CNOT
    // and the program's next one on the same pair cancel).
    let mut c = Circuit::new(5, 0);
    c.h(0).unwrap();
    for t in 1..5 {
        c.cnot(0, t).unwrap();
    }
    let device = chip(5, &line(5), &[GateKind::Rz, GateKind::Rx, GateKind::Cz]);
    let fitted = transpile(&c, &device).unwrap();
    assert_eq!(fitted.before.two_qubit, 4);
    assert!(fitted.swaps > 0);
    assert!(fitted.after.two_qubit <= 4 + 3 * fitted.swaps);
    assert!(fitted.after.two_qubit > 4);
    assert!(fitted.after.depth >= fitted.before.depth);
    // On a chip where every qubit is joined to every other, nothing moves.
    let all: Vec<(usize, usize)> = (0..5)
        .flat_map(|a| (a + 1..5).map(move |b| (a, b)))
        .collect();
    let full = transpile(
        &c,
        &chip(5, &all, &[GateKind::Rz, GateKind::Rx, GateKind::Cz]),
    )
    .unwrap();
    assert_eq!(full.swaps, 0);
    assert_eq!(full.after.two_qubit, 4);
}

#[test]
fn counts_give_the_depth_of_gates_that_can_run_side_by_side() {
    let mut c = Circuit::new(4, 0);
    // Two gates on separate qubits run together: depth 1; a CNOT joining them adds one more.
    c.h(0)
        .unwrap()
        .h(2)
        .unwrap()
        .cnot(0, 2)
        .unwrap()
        .x(1)
        .unwrap();
    assert_eq!(
        Counts::of(&c),
        Counts {
            one_qubit: 3,
            z_turns: 0,
            two_qubit: 1,
            depth: 2
        }
    );
}
