use std::f64::consts::{FRAC_PI_4, PI};

use rand::Rng;

use super::*;
use crate::circuit::Circuit;
use crate::support::{random_unitary, random_unitary_one, rng};
use crate::transpile::unitary::{circuit_unitary, phase_distance};

/// A random one-qubit gate with determinant 1.
fn special(r: &mut rand_chacha::ChaCha8Rng) -> Matrix {
    let u = random_unitary_one(r);
    u.scaled(ONE / u.determinant().sqrt())
}

/// The circuit of `gates` on two qubits, as a unitary.
fn unitary_of(gates: &[(Gate, Vec<usize>)]) -> Matrix {
    let mut c = Circuit::new(2, 0);
    for (gate, qubits) in gates {
        c.gate(gate.clone(), qubits).unwrap();
    }
    circuit_unitary(&c).unwrap()
}

/// Gates worth checking by name: each entangling class, and ones whose core repeats a value.
fn named_gates() -> Vec<(&'static str, Matrix)> {
    let cnot = Gate::Cnot.matrix();
    let swap = Gate::Swap.matrix();
    vec![
        ("identity", Matrix::identity(4)),
        ("cnot", cnot.clone()),
        ("cnot reversed", &(&swap * &cnot) * &swap),
        ("cz", Gate::Cz.matrix()),
        (
            "controlled phase 0.37",
            Gate::ControlledPhase(0.37).matrix(),
        ),
        (
            "controlled phase π/2",
            Gate::ControlledPhase(PI / 2.0).matrix(),
        ),
        ("swap", swap.clone()),
        ("swap then cnot", &cnot * &swap),
        ("iswap core", core(FRAC_PI_4, FRAC_PI_4, 0.0)),
        ("core with two equal", core(0.3, 0.3, 0.1)),
        ("core past π/4", core(2.0, -1.0, 0.7)),
    ]
}

#[test]
fn in_the_magic_basis_one_qubit_gates_are_real_rotations_and_the_core_is_diagonal() {
    let m = magic_basis();
    assert!(m.is_unitary(1e-15));
    let mut r = rng(21);
    for _ in 0..100 {
        let local = special(&mut r).kron(&special(&mut r));
        let q = &(&m.adjoint() * &local) * &m;
        for z in q.entries() {
            assert!(z.im.abs() < 1e-13, "{q:?}");
        }
        assert!((q.determinant() - ONE).norm() < 1e-13);
    }
    // The core's phases, in the order of the magic basis, from the table of signs.
    let (a, b, c) = (0.31, -0.7, 1.9);
    let d = &(&m.adjoint() * &core(a, b, c)) * &m;
    let phases = [a - b + c, -a + b + c, a + b - c, -a - b - c];
    for (i, phase) in phases.iter().enumerate() {
        for j in 0..4 {
            let want = if i == j {
                crate::linalg::cis(*phase)
            } else {
                ZERO
            };
            assert!((d.at(i, j) - want).norm() < 1e-14, "{d:?}");
        }
    }
}

#[test]
fn every_two_qubit_gate_is_one_qubit_turns_around_a_core_of_three_numbers() {
    let mut r = rng(22);
    let mut gates: Vec<(&str, Matrix)> = (0..300)
        .map(|_| ("random", random_unitary(&mut r, 4)))
        .collect();
    gates.extend(named_gates());
    for _ in 0..20 {
        let mut local = || random_unitary_one(&mut r).kron(&random_unitary_one(&mut r));
        gates.push(("local", local()));
        // The doubled phases of core(0.3, 0.1, 0) are ±0.4 and ±0.8: pairs with the same real
        // part, so Re(UᵀU) repeats eigenvalues that Im(UᵀU) tells apart. Turned by random
        // one-qubit gates, so its eigenvectors do not lie along the axes, of determinant 1, as a
        // global phase would turn every eigenvalue and part the pairs.
        let mut special_local = || special(&mut r).kron(&special(&mut r));
        let (before, after) = (special_local(), special_local());
        gates.push(("paired phases", &(&after * &core(0.3, 0.1, 0.0)) * &before));
    }
    for (name, u) in &gates {
        let p = parts(u).unwrap();
        let rebuilt = &(&p.last[0].kron(&p.last[1]) * &core(p.core[0], p.core[1], p.core[2]))
            * &p.first[0].kron(&p.first[1]);
        assert!(
            phase_distance(&rebuilt, u) < 1e-13,
            "{name}: {}",
            phase_distance(&rebuilt, u)
        );
        for side in p.first.iter().chain(&p.last) {
            assert!(side.is_unitary(1e-12), "{name}");
        }
        // As a circuit, on the qubits either way round.
        for (q0, q1) in [(0, 1), (1, 0)] {
            let mut want = Circuit::new(2, 0);
            want.gate(Gate::Unitary2(u.clone()), &[q0, q1]).unwrap();
            let got = unitary_of(&decompose(u, q0, q1).unwrap());
            let d = phase_distance(&got, &circuit_unitary(&want).unwrap());
            assert!(d < 1e-13, "{name} on [{q0}, {q1}]: {d}");
        }
    }
}

#[test]
fn three_cnots_make_any_core() {
    let mut r = rng(23);
    for _ in 0..200 {
        let v = [0, 1, 2].map(|_| (r.gen::<f64>() - 0.5) * FRAC_PI_4 * 2.0);
        let gates = core_gates(v, 0, 1);
        assert_eq!(gates.iter().filter(|(_, q)| q.len() == 2).count(), 3);
        let d = phase_distance(&unitary_of(&gates), &core(v[0], v[1], v[2]));
        assert!(d < 1e-14, "{v:?}: {d}");
    }
    // With b = 0, two; with only c = π/4, one CZ.
    let two = core_gates([0.4, 0.0, -0.6], 0, 1);
    assert_eq!(two.iter().filter(|(_, q)| q.len() == 2).count(), 2);
    assert!(phase_distance(&unitary_of(&two), &core(0.4, 0.0, -0.6)) < 1e-14);
    for c in [FRAC_PI_4, -FRAC_PI_4] {
        let one = core_gates([0.0, 0.0, c], 0, 1);
        assert_eq!(one.iter().filter(|(_, q)| q.len() == 2).count(), 1);
        assert!(phase_distance(&unitary_of(&one), &core(0.0, 0.0, c)) < 1e-14);
    }
}

#[test]
fn each_gate_takes_as_few_entangling_gates_as_its_core_allows() {
    let mut r = rng(24);
    let named: std::collections::BTreeMap<_, _> = named_gates().into_iter().collect();
    let needed = |name: &str| entangling_gates_needed(&named[name]).unwrap();
    assert_eq!(needed("identity"), 0);
    for one in ["cnot", "cnot reversed", "cz"] {
        assert_eq!(needed(one), 1, "{one}");
    }
    for two in [
        "controlled phase 0.37",
        "controlled phase π/2",
        "swap then cnot",
        "iswap core",
    ] {
        assert_eq!(needed(two), 2, "{two}");
    }
    for three in ["swap", "core with two equal", "core past π/4"] {
        assert_eq!(needed(three), 3, "{three}");
    }
    for _ in 0..20 {
        let local = random_unitary_one(&mut r).kron(&random_unitary_one(&mut r));
        assert_eq!(entangling_gates_needed(&local).unwrap(), 0);
        // One-qubit gates around a CNOT never change what it costs.
        let around = &(&local * &Gate::Cnot.matrix())
            * &random_unitary_one(&mut r).kron(&random_unitary_one(&mut r));
        assert_eq!(entangling_gates_needed(&around).unwrap(), 1);
        assert_eq!(
            entangling_gates_needed(&random_unitary(&mut r, 4)).unwrap(),
            3
        );
    }
}

#[test]
fn a_matrix_that_is_not_a_two_qubit_unitary_is_refused() {
    assert!(matches!(
        parts(&Matrix::identity(2)),
        Err(Error::WrongSize { .. })
    ));
    assert!(matches!(
        parts(&Matrix::identity(4).scaled(Complex::new(2.0, 0.0))),
        Err(Error::NotUnitary)
    ));
}
