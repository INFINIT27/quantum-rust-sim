//! Tests for `model.rs`: hand-built models put noise where asked, and a device's timing reproduces
//! the textbook experiments (energy decay, Ramsey dephasing, the coupling phase), on the exact
//! engine so there is no sampling error.

use std::collections::HashMap;
use std::f64::consts::PI;

use super::*;
use crate::circuit::Condition;
use crate::engine::{Engine, Exact};
use crate::linalg::{Pauli, PauliProduct};
use crate::noise::device::{GateSpec, Link, QubitSpec};
use crate::noise::Relaxation;

/// A device of `n` identical qubits with this relaxation, perfect readout and reset, the listed
/// gate kinds with the given duration and no infidelity, and instant measurement and reset.
fn device(n: usize, relaxation: Relaxation, gates: &[(GateKind, f64)]) -> Device {
    Device {
        qubits: (0..n)
            .map(|_| QubitSpec {
                relaxation,
                readout: ReadoutError::perfect(),
                reset_error: 0.0,
            })
            .collect(),
        gates: gates
            .iter()
            .map(|&(kind, seconds)| {
                (
                    kind,
                    GateSpec {
                        seconds,
                        infidelity: 0.0,
                    },
                )
            })
            .collect::<HashMap<_, _>>(),
        links: vec![],
        measure_seconds: 0.0,
        reset_seconds: 0.0,
    }
}

fn probability_of_one(program: &Program) -> f64 {
    Exact.outcomes(program).unwrap().probability(1)
}

#[test]
fn a_hand_built_model_follows_each_gate_with_its_channels_in_order() {
    let mut model = NoiseModel::none();
    model
        .after_gate(GateKind::H, Channel::phase_flip(0.1).unwrap())
        .unwrap()
        .after_gate(GateKind::H, Channel::bit_flip(0.2).unwrap())
        .unwrap();
    let mut c = Circuit::new(1, 1);
    c.h(0).unwrap().x(0).unwrap().measure(0, 0).unwrap();
    let p = model.compile(&c).unwrap();
    assert_eq!(p.ops.len(), 5);
    assert!(matches!(p.ops[0], Op::Gate { .. }));
    assert!(
        matches!(&p.ops[1], Op::Noise { channel, .. } if *channel == Channel::phase_flip(0.1).unwrap())
    );
    assert!(
        matches!(&p.ops[2], Op::Noise { channel, .. } if *channel == Channel::bit_flip(0.2).unwrap())
    );
    assert!(matches!(p.ops[3], Op::Gate { .. }));
    assert!(matches!(p.ops[4], Op::Measure { qubit: 0, bit: 0 }));
    assert_eq!(p.seconds, 0.0);
}

#[test]
fn channels_must_fit_what_they_follow() {
    let mut model = NoiseModel::none();
    assert_eq!(
        model
            .after_gate(GateKind::Cnot, Channel::bit_flip(0.1).unwrap())
            .unwrap_err(),
        Error::WrongQubitCount {
            expected: 2,
            given: 1
        }
    );
    assert!(model
        .after_reset(0, Channel::depolarizing(2, 0.1).unwrap())
        .is_err());
}

#[test]
fn without_a_device_waits_and_syncs_do_nothing() {
    let mut c = Circuit::new(1, 1);
    c.wait(0, 1.0)
        .unwrap()
        .sync_all()
        .unwrap()
        .measure(0, 0)
        .unwrap();
    assert_eq!(
        NoiseModel::none().compile(&c).unwrap().ops,
        vec![Op::Measure { qubit: 0, bit: 0 }]
    );
}

#[test]
fn an_excited_qubit_decays_to_its_equilibrium_population() {
    // Excite, wait, measure: P(1) = p + (1 − p)·e^(−t/T1), counting the 40 ns of the X as waiting.
    let (t1, p, x_seconds) = (60e-6, 0.04, 40e-9);
    let relaxation = Relaxation::new(t1, t1, p).unwrap();
    for wait in [0.0, 10e-6, 60e-6, 300e-6] {
        let model =
            NoiseModel::for_device(device(1, relaxation, &[(GateKind::X, x_seconds)])).unwrap();
        let mut c = Circuit::new(1, 1);
        c.x(0)
            .unwrap()
            .wait(0, wait)
            .unwrap()
            .measure(0, 0)
            .unwrap();
        let expected = p + (1.0 - p) * (-(x_seconds + wait) / t1).exp();
        let got = probability_of_one(&model.compile(&c).unwrap());
        assert!((got - expected).abs() < 1e-12, "wait {wait}");
    }
}

#[test]
fn a_ramsey_experiment_loses_contrast_at_t2() {
    // H, wait, H, measure. The waiting multiplies the coherence by e^(−t/T2) and moves the
    // populations; the second H turns coherence into population: P(1) = ½ − Re ρ₀₁ =
    // (1 − e^(−t/T2))/2, whatever T1 (cold qubit, instant gates).
    let relaxation = Relaxation::new(80e-6, 50e-6, 0.0).unwrap();
    for wait in [5e-6, 50e-6, 150e-6] {
        let model = NoiseModel::for_device(device(1, relaxation, &[(GateKind::H, 0.0)])).unwrap();
        let mut c = Circuit::new(1, 1);
        c.h(0)
            .unwrap()
            .wait(0, wait)
            .unwrap()
            .h(0)
            .unwrap()
            .measure(0, 0)
            .unwrap();
        let expected = (1.0 - (-wait / 50e-6).exp()) / 2.0;
        let got = probability_of_one(&model.compile(&c).unwrap());
        assert!((got - expected).abs() < 1e-12, "wait {wait}");
    }
}

#[test]
fn linked_qubits_idling_together_pick_up_their_coupling() {
    // |+⟩|+⟩ under exp(−iζt·Z⊗Z/4): qubit 0 turns about Z by ±ζt/2 as qubit 1 is 0 or 1, so
    // ⟨X₀⟩ = cos(ζt/2).
    let (zeta, wait) = (2.0 * PI * 100e3, 2e-6);
    let mut d = device(2, Relaxation::none(), &[(GateKind::H, 0.0)]);
    d.links.push(Link {
        a: 0,
        b: 1,
        zz_rad_per_s: zeta,
    });
    let model = NoiseModel::for_device(d).unwrap();
    let mut c = Circuit::new(2, 0);
    c.h(0)
        .unwrap()
        .h(1)
        .unwrap()
        .wait(0, wait)
        .unwrap()
        .wait(1, wait)
        .unwrap();
    let x0 = PauliProduct::new(&[(0, Pauli::X)]).unwrap();
    let value = Exact
        .expectations(&model.compile(&c).unwrap(), &[x0])
        .unwrap()[0]
        .value;
    assert!((value - (zeta * wait / 2.0).cos()).abs() < 1e-12);
}

#[test]
fn a_qubit_that_finishes_early_keeps_relaxing_until_the_end() {
    // X on qubit 0, then qubit 1 waits t; qubit 0 relaxes meanwhile: ⟨Z₀⟩ = 1 − 2e^(−t/T1).
    let (t1, wait) = (30e-6, 25e-6);
    let model = NoiseModel::for_device(device(
        2,
        Relaxation::new(t1, t1, 0.0).unwrap(),
        &[(GateKind::X, 0.0)],
    ))
    .unwrap();
    let mut c = Circuit::new(2, 0);
    c.x(0).unwrap().wait(1, wait).unwrap();
    let program = model.compile(&c).unwrap();
    assert!((program.seconds - wait).abs() < 1e-18);
    let z0 = Exact.expectations(&program, &[PauliProduct::z(0)]).unwrap()[0].value;
    assert!((z0 - (1.0 - 2.0 * (-wait / t1).exp())).abs() < 1e-12);
}

#[test]
fn a_device_adds_gate_readout_and_reset_errors() {
    let mut d = device(1, Relaxation::none(), &[(GateKind::X, 0.0)]);
    d.gates.get_mut(&GateKind::X).unwrap().infidelity = 0.1;
    d.qubits[0].readout = ReadoutError::new(0.0, 0.1).unwrap();
    d.qubits[0].reset_error = 0.05;
    let model = NoiseModel::for_device(d).unwrap();

    // Infidelity 0.1 on one qubit is p = 0.2; from |1⟩, depolarizing leaves P(1) = 1 − p/2 = 0.9,
    // and the readout then loses 10% of the ones.
    let mut c = Circuit::new(1, 1);
    c.x(0).unwrap().measure(0, 0).unwrap();
    assert!((probability_of_one(&model.compile(&c).unwrap()) - 0.9 * 0.9).abs() < 1e-12);

    // A reset leaves |1⟩ 5% of the time, and 10% of those read 0.
    let mut r = Circuit::new(1, 1);
    r.reset(0).unwrap().measure(0, 0).unwrap();
    assert!((probability_of_one(&model.compile(&r).unwrap()) - 0.05 * 0.9).abs() < 1e-12);
}

#[test]
fn a_device_refuses_what_it_cannot_run() {
    let relaxation = Relaxation::new(1e-4, 1e-4, 0.0).unwrap();
    let model = NoiseModel::for_device(device(
        2,
        relaxation,
        &[(GateKind::X, 0.0), (GateKind::Cnot, 0.0)],
    ))
    .unwrap();
    let mut unlinked = Circuit::new(2, 0);
    unlinked.cnot(0, 1).unwrap();
    assert_eq!(model.compile(&unlinked), Err(Error::NotConnected(0, 1)));
    let mut unknown = Circuit::new(1, 0);
    unknown.h(0).unwrap();
    assert_eq!(model.compile(&unknown), Err(Error::NoGateDuration("h")));
    assert!(matches!(
        model.compile(&Circuit::new(3, 0)),
        Err(Error::QubitOutOfRange { .. })
    ));
}

#[test]
fn a_gate_that_does_not_run_still_spends_its_time() {
    // X on qubit 0, then an X conditioned on a bit that reads 0, so it never runs; its 30 µs slot
    // is still reserved, so qubit 0 relaxes through it exactly as if it had waited 30 µs.
    let relaxation = Relaxation::new(50e-6, 60e-6, 0.0).unwrap();
    let d = device(1, relaxation, &[(GateKind::X, 30e-6)]);
    let model = NoiseModel::for_device(d).unwrap();
    let mut skipped = Circuit::new(1, 2);
    skipped.x(0).unwrap();
    skipped
        .when(
            Condition::is_one(1),
            Instruction::Gate {
                gate: crate::circuit::Gate::X,
                qubits: vec![0],
            },
        )
        .unwrap();
    skipped.measure(0, 0).unwrap();
    let mut waited = Circuit::new(1, 2);
    waited
        .x(0)
        .unwrap()
        .wait(0, 30e-6)
        .unwrap()
        .measure(0, 0)
        .unwrap();
    let p_skipped = probability_of_one(&model.compile(&skipped).unwrap());
    let p_waited = probability_of_one(&model.compile(&waited).unwrap());
    assert!((p_skipped - p_waited).abs() < 1e-14);
    assert!((p_waited - (-60e-6f64 / 50e-6).exp()).abs() < 1e-12);
    // The gate and its noise are compiled under the condition; the relaxation is not.
    let ops = model.compile(&skipped).unwrap().ops;
    assert!(ops
        .iter()
        .any(|op| matches!(op, Op::When { op, .. } if matches!(**op, Op::Gate { .. }))));
}

/// Qubits 0 and 1 in `|+⟩`, linked with coupling `zeta`; qubit 2 sets classical bit 0 to 1 when
/// `set_bit`, else leaves it 0; then qubit 1 gets an `RX` of length `slot`, conditioned on bit 0
/// reading 1. `|+⟩` is an eigenstate of `X`, so the `RX` only adds a global phase: the one thing
/// that differs between running and skipping it is whether the pair couples during the slot.
fn coupling_around_a_conditioned_gate(set_bit: bool, zeta: f64, slot: f64) -> f64 {
    let mut d = device(
        3,
        Relaxation::none(),
        &[(GateKind::H, 0.0), (GateKind::X, 0.0), (GateKind::Rx, slot)],
    );
    d.links.push(Link {
        a: 0,
        b: 1,
        zz_rad_per_s: zeta,
    });
    let model = NoiseModel::for_device(d).unwrap();
    let mut c = Circuit::new(3, 1);
    c.h(0).unwrap().h(1).unwrap();
    if set_bit {
        c.x(2).unwrap();
    }
    c.measure(2, 0).unwrap();
    c.when(
        Condition::is_one(0),
        Instruction::Gate {
            gate: crate::circuit::Gate::Rx(0.7),
            qubits: vec![1],
        },
    )
    .unwrap();
    let x0 = PauliProduct::new(&[(0, Pauli::X)]).unwrap();
    Exact
        .expectations(&model.compile(&c).unwrap(), &[x0])
        .unwrap()[0]
        .value
}

#[test]
fn a_skipped_gate_leaves_its_qubit_idle_and_coupled_to_its_neighbour() {
    // Skipped, qubit 1 idles through the slot next to idle qubit 0, so the pair couples for the
    // slot's length: ⟨X₀⟩ = cos(ζt/2), as in `linked_qubits_idling_together_pick_up_their_coupling`.
    // Run, the gate holds qubit 1 and there is no coupling: ⟨X₀⟩ = 1.
    let (zeta, slot) = (2.0 * PI * 100e3, 2e-6);
    let skipped = coupling_around_a_conditioned_gate(false, zeta, slot);
    assert!(
        (skipped - (zeta * slot / 2.0).cos()).abs() < 1e-12,
        "{skipped}"
    );
    let ran = coupling_around_a_conditioned_gate(true, zeta, slot);
    assert!((ran - 1.0).abs() < 1e-12, "{ran}");
}

#[test]
fn a_skipped_reset_leaves_its_qubit_to_relax() {
    // |1⟩, then a reset of length t conditioned on a bit that reads 0, then a measurement.
    // Skipped, the qubit idles for t and decays: P(1) = e^(−t/T1). Run, it reads 0.
    let (t1, slot) = (40e-6, 10e-6);
    let mut d = device(
        2,
        Relaxation::new(t1, t1, 0.0).unwrap(),
        &[(GateKind::X, 0.0)],
    );
    d.reset_seconds = slot;
    let model = NoiseModel::for_device(d).unwrap();
    for (set_bit, expected) in [(false, (-slot / t1).exp()), (true, 0.0)] {
        let mut c = Circuit::new(2, 2);
        c.x(0).unwrap();
        if set_bit {
            c.x(1).unwrap();
        }
        c.measure(1, 1)
            .unwrap()
            .when(Condition::is_one(1), Instruction::Reset { qubit: 0 })
            .unwrap()
            .measure(0, 0)
            .unwrap();
        let p = Exact
            .outcomes(&model.compile(&c).unwrap())
            .unwrap()
            .probability_bit_is_one(0);
        assert!((p - expected).abs() < 1e-12, "set_bit {set_bit}: {p}");
    }
}

#[test]
fn a_bit_overwritten_during_a_conditioned_gate_does_not_unskip_it() {
    // The RX on qubit 1 (length 2t) runs when bit 0 reads 0, which it does at time 0. Qubit 2 is
    // flipped (length t) and measured into bit 0 at t, overwriting it with 1 while the RX still
    // runs. The RX ran, so there must be no coupling at all; an op for "skipped" placed after t
    // would read the new 1 and wrongly couple the pair for the second half.
    let (zeta, t) = (2.0 * PI * 100e3, 2e-6);
    let mut d = device(
        3,
        Relaxation::none(),
        &[
            (GateKind::H, 0.0),
            (GateKind::X, t),
            (GateKind::Rx, 2.0 * t),
        ],
    );
    d.links.push(Link {
        a: 0,
        b: 1,
        zz_rad_per_s: zeta,
    });
    let model = NoiseModel::for_device(d).unwrap();
    let mut c = Circuit::new(3, 1);
    c.h(0).unwrap().h(1).unwrap();
    c.when(
        Condition::is_zero(0),
        Instruction::Gate {
            gate: crate::circuit::Gate::Rx(0.7),
            qubits: vec![1],
        },
    )
    .unwrap();
    c.x(2).unwrap().measure(2, 0).unwrap();
    let program = model.compile(&c).unwrap();
    assert!((program.seconds - 2.0 * t).abs() < 1e-18);
    let x0 = PauliProduct::new(&[(0, Pauli::X)]).unwrap();
    let value = Exact.expectations(&program, &[x0]).unwrap()[0].value;
    assert!((value - 1.0).abs() < 1e-12, "{value}");
}
