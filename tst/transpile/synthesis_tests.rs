use std::f64::consts::{FRAC_PI_2, FRAC_PI_4, PI};

use super::*;
use crate::circuit::Condition;
use crate::support::{random_unitary_one, rng};
use crate::transpile::unitary::{circuit_unitary, phase_distance};

/// The native sets of the tests: turns about two axes with each entangling gate, a phase gate in
/// place of `Rz`, and a chip that takes any one-qubit matrix.
fn native_sets() -> Vec<BTreeSet<GateKind>> {
    use GateKind::*;
    [
        vec![Rz, Rx, Cz],
        vec![Rz, Ry, Cnot],
        vec![Rx, Ry, ControlledPhase],
        vec![Phase, Rx, Cnot],
        vec![Unitary1, Cz],
    ]
    .into_iter()
    .map(|kinds| kinds.into_iter().collect())
    .collect()
}

/// One gate of every kind the language can make, with angles that are not special.
fn every_gate() -> Vec<Gate> {
    vec![
        Gate::X,
        Gate::Y,
        Gate::Z,
        Gate::H,
        Gate::S,
        Gate::SInverse,
        Gate::T,
        Gate::TInverse,
        Gate::Phase(0.7),
        Gate::Rx(1.1),
        Gate::Ry(-2.3),
        Gate::Rz(2.9),
        Gate::rotation([1.0, -2.0, 0.5], 1.9).unwrap(),
        Gate::Unitary1(random_unitary_one(&mut rng(3))),
        Gate::Cnot,
        Gate::Cz,
        Gate::ControlledPhase(0.37),
        Gate::Swap,
    ]
}

#[test]
fn euler_angles_rebuild_every_one_qubit_gate() {
    let mut r = rng(1);
    let mut matrices: Vec<Matrix> = (0..200).map(|_| random_unitary_one(&mut r)).collect();
    // The edge cases: θ = 0 (diagonal: Z, S, T, the identity) and θ = π (off-diagonal: X, Y).
    for g in [
        Gate::X,
        Gate::Y,
        Gate::Z,
        Gate::H,
        Gate::S,
        Gate::T,
        Gate::Idle,
    ] {
        matrices.push(g.matrix());
    }
    for u in matrices {
        let (phi, theta, lambda) = euler_zyz(&u);
        let rebuilt =
            &(&Gate::Rz(phi).matrix() * &Gate::Ry(theta).matrix()) * &Gate::Rz(lambda).matrix();
        assert!(phase_distance(&u, &rebuilt) < 1e-14, "{u:?}");
    }
}

#[test]
fn a_turn_about_one_axis_is_a_turn_about_another_between_quarter_turns() {
    let beta = 0.83;
    // Rz(β) = Rx(π/2)·Ry(β)·Rx(−π/2): later gates multiply from the left.
    let z = &(&Gate::Rx(FRAC_PI_2).matrix() * &Gate::Ry(beta).matrix())
        * &Gate::Rx(-FRAC_PI_2).matrix();
    assert!(z.distance(&Gate::Rz(beta).matrix()) < 1e-15);
    // Ry(β) = Rz(π/2)·Rx(β)·Rz(−π/2).
    let y = &(&Gate::Rz(FRAC_PI_2).matrix() * &Gate::Rx(beta).matrix())
        * &Gate::Rz(-FRAC_PI_2).matrix();
    assert!(y.distance(&Gate::Ry(beta).matrix()) < 1e-15);
}

#[test]
fn every_gate_in_every_native_set_keeps_its_unitary_and_uses_only_natives() {
    for natives in native_sets() {
        for gate in every_gate() {
            // On three qubits, each two-qubit gate both ways round, so the spare qubit and the
            // order of the qubits are checked too.
            let placements: Vec<Vec<usize>> = match gate.qubits() {
                1 => vec![vec![1]],
                _ => vec![vec![0, 2], vec![2, 0]],
            };
            for qubits in placements {
                let mut c = Circuit::new(3, 0);
                c.gate(gate.clone(), &qubits).unwrap();
                let out = synthesize(&c, &natives).unwrap();
                for instruction in out.instructions() {
                    let Instruction::Gate { gate: g, .. } = instruction else {
                        unreachable!()
                    };
                    assert!(
                        natives.contains(&g.kind()),
                        "{g:?} from {gate:?} in {natives:?}"
                    );
                }
                let d = phase_distance(
                    &circuit_unitary(&c).unwrap(),
                    &circuit_unitary(&out).unwrap(),
                );
                assert!(d < 1e-13, "{gate:?} on {qubits:?} in {natives:?}: {d}");
            }
        }
    }
}

#[test]
fn a_chip_with_turns_about_z_and_x_makes_any_gate_in_at_most_three_turns() {
    let natives: BTreeSet<GateKind> = [GateKind::Rz, GateKind::Rx, GateKind::Cz].into();
    for gate in every_gate().into_iter().filter(|g| g.qubits() == 1) {
        let mut c = Circuit::new(1, 0);
        c.gate(gate.clone(), &[0]).unwrap();
        let out = synthesize(&c, &natives).unwrap();
        assert!(
            out.instructions().len() <= 3,
            "{gate:?}: {:?}",
            out.instructions()
        );
    }
    // A turn about Z needs no X at all, and a T is one turn.
    let mut t = Circuit::new(1, 0);
    t.gate(Gate::T, &[0]).unwrap();
    let out = synthesize(&t, &natives).unwrap();
    assert_eq!(out.instructions().len(), 1);
    let Instruction::Gate {
        gate: Gate::Rz(angle),
        ..
    } = &out.instructions()[0]
    else {
        panic!("{:?}", out.instructions())
    };
    assert!((angle - FRAC_PI_4).abs() < 1e-14);
}

#[test]
fn a_native_gate_is_kept_and_a_conditioned_gate_becomes_conditioned_pieces() {
    let natives: BTreeSet<GateKind> = [GateKind::Rz, GateKind::Rx, GateKind::Cz].into();
    let mut c = Circuit::new(2, 1);
    c.rz(0.4, 0).unwrap().measure(0, 0).unwrap();
    c.when(
        Condition::is_one(0),
        Instruction::Gate {
            gate: Gate::Cnot,
            qubits: vec![0, 1],
        },
    )
    .unwrap();
    let out = synthesize(&c, &natives).unwrap();
    let ins = out.instructions();
    assert_eq!(ins[0], c.instructions()[0]);
    assert_eq!(ins[1], c.instructions()[1]);
    // CNOT = H·CZ·H on the target, each piece under the condition.
    assert!(ins.len() > 3);
    for instruction in &ins[2..] {
        assert_eq!(instruction.condition(), Some(&Condition::is_one(0)));
    }
}

#[test]
fn natives_that_cannot_make_a_gate_say_which() {
    // Only turns about Z: nothing can change a qubit's populations.
    let z_only: BTreeSet<GateKind> = [GateKind::Rz, GateKind::Cz].into();
    let mut c = Circuit::new(2, 0);
    c.h(0).unwrap();
    assert_eq!(synthesize(&c, &z_only), Err(Error::CannotSynthesize("h")));
    // No entangling gate.
    let one_qubit: BTreeSet<GateKind> = [GateKind::Rz, GateKind::Rx].into();
    let mut c = Circuit::new(2, 0);
    c.cnot(0, 1).unwrap();
    assert_eq!(
        synthesize(&c, &one_qubit),
        Err(Error::CannotSynthesize("cnot"))
    );
}

#[test]
fn a_gate_that_is_one_turn_the_chip_has_is_written_as_that_turn() {
    let natives: BTreeSet<GateKind> = [GateKind::Rz, GateKind::Rx, GateKind::Cz].into();
    // Rz(π)·Rx(θ)·Rz(−π) turns X to −X between them: it is Rx(−θ), one pulse, not three gates.
    let theta = 0.39;
    let mut c = Circuit::new(1, 0);
    c.rz(-PI, 0)
        .unwrap()
        .rx(theta, 0)
        .unwrap()
        .rz(PI, 0)
        .unwrap();
    let product = circuit_unitary(&c).unwrap();
    let out = synthesize(
        &{
            let mut u = Circuit::new(1, 0);
            u.gate(Gate::Unitary1(product.clone()), &[0]).unwrap();
            u
        },
        &natives,
    )
    .unwrap();
    assert_eq!(out.instructions().len(), 1, "{:?}", out.instructions());
    let Instruction::Gate {
        gate: Gate::Rx(t), ..
    } = &out.instructions()[0]
    else {
        panic!("{:?}", out.instructions())
    };
    assert!((t + theta).abs() < 1e-12);
    // X itself is Rx(π) up to a phase: one pulse.
    let mut x = Circuit::new(1, 0);
    x.x(0).unwrap();
    assert_eq!(synthesize(&x, &natives).unwrap().instructions().len(), 1);
}
