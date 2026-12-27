use rand::Rng;

use super::*;
use crate::circuit::Condition;
use crate::transpile::synthesis::synthesize;
use crate::transpile::unitary::{circuit_unitary, phase_distance};

fn natives() -> BTreeSet<GateKind> {
    [GateKind::Rz, GateKind::Rx, GateKind::Cz].into()
}

/// A random circuit of named one-qubit gates and CNOTs, CZs and swaps, on `n` qubits.
fn random_circuit(seed: u64, n: usize, gates: usize) -> Circuit {
    let mut r = crate::support::rng(seed);
    let mut c = Circuit::new(n, 0);
    for _ in 0..gates {
        let a = r.gen_range(0..n);
        let b = (a + r.gen_range(1..n)) % n;
        let gate = match r.gen_range(0..8) {
            0 => Gate::H,
            1 => Gate::T,
            2 => Gate::S,
            3 => Gate::X,
            4 => Gate::Rx(r.gen::<f64>()),
            5 => Gate::Cnot,
            6 => Gate::Cz,
            _ => Gate::Swap,
        };
        let qubits = if gate.qubits() == 1 {
            vec![a]
        } else {
            vec![a, b]
        };
        c.gate(gate, &qubits).unwrap();
    }
    c
}

#[test]
fn optimising_keeps_the_unitary_and_leaves_at_most_three_turns_in_a_row() {
    for seed in 0..10 {
        let program = random_circuit(seed, 4, 60);
        let synthesized = synthesize(&program, &natives()).unwrap();
        let optimized = optimize(&synthesized, &natives()).unwrap();
        let d = phase_distance(
            &circuit_unitary(&program).unwrap(),
            &circuit_unitary(&optimized).unwrap(),
        );
        assert!(d < 1e-12, "seed {seed}: {d}");
        assert!(optimized.instructions().len() < synthesized.instructions().len());
        // No qubit is left with four one-qubit gates in a row.
        let mut in_a_row = [0usize; 4];
        for instruction in optimized.instructions() {
            let qubits = instruction.qubits();
            for &q in &qubits {
                in_a_row[q] = if qubits.len() == 1 {
                    in_a_row[q] + 1
                } else {
                    0
                };
                assert!(in_a_row[q] <= 3, "seed {seed}");
            }
        }
    }
}

#[test]
fn a_run_of_one_qubit_gates_becomes_at_most_three_turns() {
    // H·T·H·S·X·Rx(0.3) on one qubit: six gates, one 2×2 unitary, three turns.
    let mut c = Circuit::new(1, 0);
    for gate in [Gate::H, Gate::T, Gate::H, Gate::S, Gate::X, Gate::Rx(0.3)] {
        c.gate(gate, &[0]).unwrap();
    }
    let out = fuse_runs(&synthesize(&c, &natives()).unwrap(), &natives()).unwrap();
    assert!(out.instructions().len() <= 3);
    let d = phase_distance(
        &circuit_unitary(&c).unwrap(),
        &circuit_unitary(&out).unwrap(),
    );
    assert!(d < 1e-13);
    // H twice is the identity: nothing is left.
    let mut hh = Circuit::new(1, 0);
    hh.h(0).unwrap().h(0).unwrap();
    assert!(optimize(&synthesize(&hh, &natives()).unwrap(), &natives())
        .unwrap()
        .instructions()
        .is_empty());
}

#[test]
fn a_gate_twice_is_cancelled_only_when_nothing_comes_between() {
    let mut twice = Circuit::new(3, 0);
    twice
        .cz(0, 1)
        .unwrap()
        .cz(1, 0)
        .unwrap()
        .cnot(1, 2)
        .unwrap()
        .cnot(1, 2)
        .unwrap();
    assert!(cancel_pairs(&twice).unwrap().instructions().is_empty());
    // A CNOT reversed is another gate; a gate on one of the qubits in between blocks the pair.
    let mut kept = Circuit::new(3, 0);
    kept.cnot(0, 1).unwrap().cnot(1, 0).unwrap();
    kept.cz(1, 2).unwrap().x(2).unwrap().cz(1, 2).unwrap();
    assert_eq!(cancel_pairs(&kept).unwrap(), kept);
}

#[test]
fn measurements_conditions_and_idles_end_a_run() {
    let mut c = Circuit::new(1, 1);
    c.h(0).unwrap().measure(0, 0).unwrap().h(0).unwrap();
    c.when(
        Condition::is_one(0),
        Instruction::Gate {
            gate: Gate::H,
            qubits: vec![0],
        },
    )
    .unwrap();
    c.h(0)
        .unwrap()
        .gate(Gate::Idle, &[0])
        .unwrap()
        .h(0)
        .unwrap();
    let out = fuse_runs(&c, &[GateKind::H].into()).unwrap();
    assert_eq!(out, c);
}

/// How many two-qubit gates a circuit has.
fn two_qubit_gates(c: &Circuit) -> usize {
    c.instructions()
        .iter()
        .filter(|i| i.qubits().len() == 2)
        .count()
}

#[test]
fn a_run_on_two_qubits_is_rewritten_with_as_few_entangling_gates_as_it_needs() {
    // A swap and then a CNOT on the same pair: 3 + 1 = 4 CZs once synthesised, but together
    // they need only two. A controlled phase twice: 2 + 2, but together one controlled phase,
    // two. A CNOT, turns on both qubits that undo nothing, and a CNOT back: still two.
    let mut swap_cnot = Circuit::new(2, 0);
    swap_cnot
        .gate(Gate::Swap, &[0, 1])
        .unwrap()
        .cnot(1, 0)
        .unwrap();
    let mut phases = Circuit::new(2, 0);
    phases
        .gate(Gate::ControlledPhase(0.3), &[0, 1])
        .unwrap()
        .gate(Gate::ControlledPhase(0.5), &[1, 0])
        .unwrap();
    for (program, before, after) in [(swap_cnot, 4, 2), (phases, 4, 2)] {
        let synthesized = synthesize(&program, &natives()).unwrap();
        assert_eq!(two_qubit_gates(&synthesized), before);
        let optimized = optimize(&synthesized, &natives()).unwrap();
        assert_eq!(two_qubit_gates(&optimized), after);
        let d = phase_distance(
            &circuit_unitary(&program).unwrap(),
            &circuit_unitary(&optimized).unwrap(),
        );
        assert!(d < 1e-12, "{d}");
    }
    // Random circuits on four qubits: never more entangling gates, and the same unitary. With
    // CNOTs as natives too, whose order matters.
    let with_cnots: BTreeSet<GateKind> = [GateKind::Rz, GateKind::Ry, GateKind::Cnot].into();
    for (seed, natives) in (0..10).flat_map(|s| [(s, natives()), (s, with_cnots.clone())]) {
        let program = random_circuit(seed, 4, 60);
        let synthesized = synthesize(&program, &natives).unwrap();
        let paired = fuse_pairs(&synthesized, &natives).unwrap();
        assert!(two_qubit_gates(&paired) <= two_qubit_gates(&synthesized));
        let d = phase_distance(
            &circuit_unitary(&program).unwrap(),
            &circuit_unitary(&paired).unwrap(),
        );
        assert!(d < 1e-12, "seed {seed}: {d}");
    }
}

#[test]
fn a_run_on_a_pair_ends_where_anything_else_touches_either_qubit() {
    // A CZ, a measurement of one of its qubits, and a CZ again: two runs of one each, untouched.
    let mut c = Circuit::new(3, 1);
    c.cz(0, 1).unwrap().measure(1, 0).unwrap().cz(0, 1).unwrap();
    assert_eq!(fuse_pairs(&c, &natives()).unwrap(), c);
    // A CZ on another pair between two CZs: the runs end there too, and nothing moves past it.
    let mut d = Circuit::new(3, 0);
    d.cz(0, 1).unwrap().cz(1, 2).unwrap().cz(0, 1).unwrap();
    assert_eq!(fuse_pairs(&d, &natives()).unwrap(), d);
}
