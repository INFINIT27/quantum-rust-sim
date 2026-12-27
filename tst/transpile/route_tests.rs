use rand::Rng;

use super::*;
use crate::circuit::Condition;
use crate::engine::{Engine, Exact};
use crate::noise::Program;
use crate::transpile::constants::ROUTING_LOOKAHEAD_GATES;
use crate::transpile::topology::{grid, line, ring};
use crate::transpile::unitary::{circuit_unitary, layout_permutation, phase_distance};

/// A random circuit of Hadamards, T gates and CNOTs between any qubits of `n`.
fn random_circuit(seed: u64, n: usize, gates: usize) -> Circuit {
    let mut r = crate::support::rng(seed);
    let mut c = Circuit::new(n, 0);
    for _ in 0..gates {
        let a = r.gen_range(0..n);
        let b = (a + r.gen_range(1..n)) % n;
        match r.gen_range(0..3) {
            0 => c.h(a),
            1 => c.gate(Gate::T, &[a]),
            _ => c.cnot(a, b),
        }
        .unwrap();
    }
    c
}

/// `circuit` widened to `m` qubits, so its unitary can be compared with the routed one's.
fn widened(circuit: &Circuit, m: usize) -> Circuit {
    let mut wide = Circuit::new(m, circuit.num_bits());
    for instruction in circuit.instructions() {
        wide.add(instruction.clone()).unwrap();
    }
    wide
}

/// The chips of the tests: a line, a ring and a grid, of `m` qubits each.
fn chips() -> Vec<Topology> {
    vec![
        Topology::new(6, &line(6)).unwrap(),
        Topology::new(6, &ring(6)).unwrap(),
        Topology::new(6, &grid(2, 3)).unwrap(),
    ]
}

#[test]
fn a_routed_circuit_is_the_program_with_its_qubits_moved() {
    for (k, chip) in chips().iter().enumerate() {
        for n in [4, 6] {
            let program = random_circuit(10 + k as u64, n, 40);
            for (start, lookahead) in [
                ((0..6).collect::<Vec<_>>(), 0),
                ((0..6).collect(), ROUTING_LOOKAHEAD_GATES),
                (place(&program, chip).unwrap(), ROUTING_LOOKAHEAD_GATES),
            ] {
                let routed = route_with(&program, chip, &start, lookahead).unwrap();
                // V·P_start = P_end·U, up to a global phase.
                let u = circuit_unitary(&widened(&program, 6)).unwrap();
                let v = circuit_unitary(&routed.circuit).unwrap();
                let left = &v * &layout_permutation(&routed.start);
                let right = &layout_permutation(&routed.end) * &u;
                assert!(phase_distance(&left, &right) < 1e-12);
            }
        }
    }
}

#[test]
fn after_routing_every_two_qubit_gate_joins_neighbours() {
    for chip in chips() {
        let program = random_circuit(20, 6, 60);
        let routed = route(&program, &chip, &place(&program, &chip).unwrap()).unwrap();
        for instruction in routed.circuit.instructions() {
            if let [a, b] = instruction.qubits()[..] {
                assert_eq!(chip.distance(a, b), Some(1), "{instruction:?}");
            }
        }
    }
}

#[test]
fn a_gate_d_apart_on_a_line_costs_d_minus_1_swaps() {
    let chip = Topology::new(6, &line(6)).unwrap();
    for d in 1..6 {
        let mut c = Circuit::new(6, 0);
        c.cnot(0, d).unwrap();
        let routed = route(&c, &chip, &(0..6).collect::<Vec<_>>()).unwrap();
        assert_eq!(routed.swaps, d - 1);
        // Qubit 0 walked to d − 1, and each it passed moved back by one.
        assert_eq!(routed.end[0], d - 1);
    }
}

#[test]
fn placement_puts_qubits_that_interact_next_to_each_other() {
    // Qubits 0 and 3 talk all the time, 1 and 2 never: on a line, as placed by index, every gate
    // needs swaps; placed by how they interact, none does.
    let chip = Topology::new(4, &line(4)).unwrap();
    let mut c = Circuit::new(4, 0);
    for _ in 0..5 {
        c.cnot(0, 3).unwrap().h(0).unwrap();
    }
    let by_index = route(&c, &chip, &[0, 1, 2, 3]).unwrap();
    assert!(by_index.swaps > 0);
    let layout = place(&c, &chip).unwrap();
    assert_eq!(chip.distance(layout[0], layout[3]), Some(1));
    assert_eq!(route(&c, &chip, &layout).unwrap().swaps, 0);
    // A chain of interactions 0−1−2−3 placed on a ring of 4 is a path of neighbours.
    let ring_chip = Topology::new(4, &ring(4)).unwrap();
    let mut chain = Circuit::new(4, 0);
    chain
        .cnot(0, 1)
        .unwrap()
        .cnot(1, 2)
        .unwrap()
        .cnot(2, 3)
        .unwrap();
    let layout = place(&chain, &ring_chip).unwrap();
    assert_eq!(route(&chain, &ring_chip, &layout).unwrap().swaps, 0);
}

#[test]
fn measurements_and_feedback_read_the_same_bits_after_routing() {
    // Teleportation from qubit 0 to qubit 4 on a line of 5: the pair is made across the chip,
    // so routing must move qubits, and the corrections are conditioned gates.
    let mut c = Circuit::new(5, 3);
    c.ry(2.0, 0).unwrap();
    c.h(1).unwrap().cnot(1, 4).unwrap();
    c.cnot(0, 1).unwrap().h(0).unwrap();
    c.measure(0, 0).unwrap().measure(1, 1).unwrap();
    c.when(
        Condition::is_one(1),
        Instruction::Gate {
            gate: Gate::X,
            qubits: vec![4],
        },
    )
    .unwrap();
    c.when(
        Condition::is_one(0),
        Instruction::Gate {
            gate: Gate::Z,
            qubits: vec![4],
        },
    )
    .unwrap();
    c.measure(4, 2).unwrap();
    let chip = Topology::new(5, &line(5)).unwrap();
    let routed = route(&c, &chip, &(0..5).collect::<Vec<_>>()).unwrap();
    assert!(routed.swaps > 0);
    let before = Exact.outcomes(&Program::ideal(&c)).unwrap();
    let after = Exact.outcomes(&Program::ideal(&routed.circuit)).unwrap();
    for outcome in 0..8 {
        assert!((before.probability(outcome) - after.probability(outcome)).abs() < 1e-12);
    }
    // And the state arrived: P(out = 1) = sin²(1), for ry(2) on |0⟩.
    let p1: f64 = (0..8)
        .filter(|o| o & 4 != 0)
        .map(|o| after.probability(o))
        .sum();
    assert!((p1 - 1f64.sin().powi(2)).abs() < 1e-12);
}

#[test]
fn looking_ahead_saves_swaps_on_grover_and_never_costs_more_on_a_gate() {
    // Grover's search for 11 among 16: every pair of its four qubits interacts, so on a line of
    // five most gates need swaps.
    let grover = crate::lang::compile(crate::transpile::tests::GROVER)
        .unwrap()
        .circuit;
    let chip = Topology::new(5, &line(5)).unwrap();
    let start: Vec<usize> = (0..5).collect();
    let plain = route_with(&grover, &chip, &start, 0).unwrap();
    let ahead = route(&grover, &chip, &start).unwrap();
    assert!(
        ahead.swaps * 4 < plain.swaps * 3,
        "looking ahead: {}, plain: {}",
        ahead.swaps,
        plain.swaps
    );
    // A single gate costs d − 1 swaps either way: the choice is only which ones.
    for d in 2..5 {
        let mut c = Circuit::new(5, 0);
        c.cnot(0, d).unwrap();
        assert_eq!(route(&c, &chip, &start).unwrap().swaps, d - 1);
    }
}
