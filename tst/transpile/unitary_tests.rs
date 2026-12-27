use std::f64::consts::PI;

use super::*;
use crate::circuit::Gate;
use crate::linalg::cis;
use crate::support::{full_operator, random_unitary_one, random_unitary_two, rng};

/// A random circuit of `gates` gates on `n` qubits: random one- and two-qubit unitaries and the
/// named gates, on random qubits.
fn random_circuit(seed: u64, n: usize, gates: usize) -> Circuit {
    use rand::Rng;
    let mut r = rng(seed);
    let mut c = Circuit::new(n, 0);
    for _ in 0..gates {
        let a = r.gen_range(0..n);
        let b = (a + r.gen_range(1..n)) % n;
        match r.gen_range(0..4) {
            0 => c.gate(Gate::unitary(random_unitary_one(&mut r)).unwrap(), &[a]),
            1 => c.gate(Gate::unitary(random_unitary_two(&mut r)).unwrap(), &[a, b]),
            2 => c.gate(Gate::ControlledPhase(r.gen::<f64>() * 6.0), &[a, b]),
            _ => c.gate(Gate::H, &[a]),
        }
        .unwrap();
    }
    c
}

#[test]
fn a_circuits_unitary_is_the_product_of_its_gates_full_operators() {
    let n = 3;
    let circuit = random_circuit(1, n, 12);
    // Later gates multiply from the left.
    let product = circuit
        .instructions()
        .iter()
        .fold(Matrix::identity(1 << n), |u, instruction| {
            let Instruction::Gate { gate, qubits } = instruction else {
                unreachable!()
            };
            &full_operator(&gate.matrix(), qubits, n) * &u
        });
    let u = circuit_unitary(&circuit).unwrap();
    assert!(u.distance(&product) < 1e-12);
    assert!(u.is_unitary(1e-12));
}

#[test]
fn a_global_phase_is_invisible_and_any_other_difference_is_not() {
    let u = circuit_unitary(&random_circuit(2, 3, 10)).unwrap();
    let shifted = u.scaled(cis(1.234));
    assert!(phase_distance(&u, &shifted).abs() < 1e-12);
    assert!(phase_distance(&u, &u).abs() < 1e-12);
    // A phase on one qubit only is not global: Z on qubit 0 after the circuit.
    let mut with_z = random_circuit(2, 3, 10);
    with_z.z(0).unwrap();
    let v = circuit_unitary(&with_z).unwrap();
    assert!(phase_distance(&u, &v) > 0.1);
    // A small turn gives a small distance: Rz(ε) has trace overlap cos(ε/2), so 1 − cos(ε/2).
    let mut turned = random_circuit(2, 3, 10);
    turned.rz(0.01, 1).unwrap();
    let w = circuit_unitary(&turned).unwrap();
    let expected = 1.0 - (0.005f64).cos();
    assert!((phase_distance(&u, &w) - expected).abs() < 1e-12);
    let _ = PI;
}

#[test]
fn only_a_circuit_of_gates_has_a_unitary() {
    let mut c = Circuit::new(2, 1);
    c.h(0).unwrap().measure(0, 0).unwrap();
    assert_eq!(circuit_unitary(&c), Err(Error::NotAGate("measure")));
    let big = Circuit::new(MAX_UNITARY_QUBITS + 1, 0);
    assert!(matches!(
        circuit_unitary(&big),
        Err(Error::TooManyQubits { .. })
    ));
}

#[test]
fn a_layout_permutation_moves_each_program_bit_to_its_physical_qubit() {
    // Program qubit 0 on physical 2, 1 on 0, 2 on 1: |x0 x1 x2> = bits (1, 0, 0), index 1, goes
    // to physical bit 2, index 4.
    let p = layout_permutation(&[2, 0, 1]);
    assert_eq!(p.at(4, 1), ONE);
    // A gate on program qubits (0, 1) is the gate on physical (2, 0) once placed:
    // P·G(0,1) = G(2,0)·P.
    let g = Gate::Cnot.matrix();
    let left = &p * &full_operator(&g, &[0, 1], 3);
    let right = &full_operator(&g, &[2, 0], 3) * &p;
    assert!(left.distance(&right) < 1e-15);
}
