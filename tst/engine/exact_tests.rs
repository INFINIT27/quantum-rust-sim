//! Tests for `exact.rs`.

use super::*;
use crate::circuit::{Circuit, Condition, Gate, GateKind, Instruction};
use crate::engine::State;
use crate::linalg::Complex;
use crate::linalg::Pauli;
use crate::noise::{Channel, NoiseModel};

#[test]
fn an_entangled_pair_reads_00_or_11_half_the_time_each() {
    let mut c = Circuit::new(2, 2);
    c.h(0).unwrap().cnot(0, 1).unwrap().measure_all().unwrap();
    let o = Exact.outcomes(&Program::ideal(&c)).unwrap();
    assert!((o.probability(0b00) - 0.5).abs() < 1e-15);
    assert!((o.probability(0b11) - 0.5).abs() < 1e-15);
    assert_eq!(o.probabilities.len(), 2);
    assert_eq!(o.standard_error(0), 0.0);
}

#[test]
fn a_measurement_collapses_the_state_it_leaves_behind() {
    // Measure |+⟩, then H: the collapsed |0⟩ or |1⟩ becomes (|0⟩ ± |1⟩)/√2, so the second reading
    // is even. Without the first measurement, H·H would always read 0.
    let mut c = Circuit::new(1, 2);
    c.h(0)
        .unwrap()
        .measure(0, 0)
        .unwrap()
        .h(0)
        .unwrap()
        .measure(0, 1)
        .unwrap();
    let o = Exact.outcomes(&Program::ideal(&c)).unwrap();
    for outcome in 0..4 {
        assert!((o.probability(outcome) - 0.25).abs() < 1e-15);
    }
}

#[test]
fn histories_whose_records_agree_merge() {
    // Two measurements into one bit: after the second, the first outcome is no longer recorded,
    // and the final state averages over it: completely mixed.
    let mut c = Circuit::new(1, 1);
    c.h(0)
        .unwrap()
        .measure(0, 0)
        .unwrap()
        .h(0)
        .unwrap()
        .measure(0, 0)
        .unwrap();
    let run = Exact.run(&Program::ideal(&c)).unwrap();
    assert!((run.outcomes.probability(0) - 0.5).abs() < 1e-15);
    assert!((run.state.purity() - 0.5).abs() < 1e-15);
}

#[test]
fn a_bit_takes_the_readout_error_of_the_last_qubit_measured_into_it() {
    let mut model = NoiseModel::none();
    model.readout(1, ReadoutError::new(0.25, 0.0).unwrap());
    let mut c = Circuit::new(2, 1);
    c.measure(0, 0).unwrap().measure(1, 0).unwrap();
    let o = Exact.outcomes(&model.compile(&c).unwrap()).unwrap();
    assert!((o.probability(1) - 0.25).abs() < 1e-15);
}

#[test]
fn expectations_average_over_measurement_outcomes() {
    // Measuring |+⟩ leaves |0⟩ or |1⟩: ⟨X⟩ falls from 1 to 0, and ⟨Z⟩ stays 0.
    let mut c = Circuit::new(1, 1);
    c.h(0).unwrap().measure(0, 0).unwrap();
    let x = PauliProduct::new(&[(0, Pauli::X)]).unwrap();
    let e = Exact
        .expectations(&Program::ideal(&c), &[x, PauliProduct::z(0)])
        .unwrap();
    assert!(e[0].value.abs() < 1e-15 && e[1].value.abs() < 1e-15);
    assert!(Exact
        .expectations(&Program::ideal(&c), &[PauliProduct::z(3)])
        .is_err());
}

#[test]
fn noise_reaches_the_outcomes() {
    let mut model = NoiseModel::none();
    model
        .after_gate(GateKind::X, Channel::bit_flip(0.1).unwrap())
        .unwrap();
    let mut c = Circuit::new(1, 1);
    c.x(0).unwrap().measure(0, 0).unwrap();
    let o = Exact.outcomes(&model.compile(&c).unwrap()).unwrap();
    assert!((o.probability(1) - 0.9).abs() < 1e-15);
}

#[test]
fn the_limits_are_enforced() {
    assert!(matches!(
        Exact.run(&Program::ideal(&Circuit::new(1, MAX_EXACT_BITS + 1))),
        Err(Error::TooManyBits { .. })
    ));
    let too_big = Circuit::new(crate::engine::constants::MAX_DENSITY_QUBITS + 1, 0);
    assert!(matches!(
        Exact.run(&Program::ideal(&too_big)),
        Err(Error::TooManyQubits { .. })
    ));
    // Ten qubits allow 64 histories; seven independent coin flips make 128.
    let mut flips = Circuit::new(10, 7);
    for q in 0..7 {
        flips.h(q).unwrap().measure(q, q).unwrap();
    }
    assert_eq!(
        Exact.run(&Program::ideal(&flips)),
        Err(Error::TooManyHistories(64))
    );
}

/// The corrections of teleportation, applied as classical feedback: `X` on the receiver when the
/// second bit reads 1, `Z` when the first does.
fn teleport(theta: f64) -> Circuit {
    let mut c = Circuit::new(3, 2);
    c.ry(theta, 0).unwrap();
    c.h(1).unwrap().cnot(1, 2).unwrap();
    c.cnot(0, 1).unwrap().h(0).unwrap();
    c.measure(0, 0).unwrap().measure(1, 1).unwrap();
    let on = |gate, q| Instruction::Gate {
        gate,
        qubits: vec![q],
    };
    c.when(Condition::is_one(1), on(Gate::X, 2)).unwrap();
    c.when(Condition::is_one(0), on(Gate::Z, 2)).unwrap();
    c
}

#[test]
fn teleportation_delivers_the_state_with_classical_corrections() {
    // Ry(θ)|0⟩ = cos(θ/2)|0⟩ + sin(θ/2)|1⟩ starts on qubit 0 and must end on qubit 2, for every
    // one of the four measurement records, so the averaged state of qubit 2 is that pure state.
    for theta in [0.0, 0.4, 1.3, 2.0 * std::f64::consts::PI / 3.0, 3.0] {
        let run = Exact.run(&Program::ideal(&teleport(theta))).unwrap();
        let received = run.state.reduce_to(&[2]);
        let sent = State::from_amplitudes(vec![
            Complex::new((theta / 2.0).cos(), 0.0),
            Complex::new((theta / 2.0).sin(), 0.0),
        ])
        .unwrap();
        assert!((received.overlap(&sent) - 1.0).abs() < 1e-12, "θ = {theta}");
        for record in 0..4 {
            assert!((run.outcomes.probability(record) - 0.25).abs() < 1e-12);
        }
    }
    // Without the corrections, qubit 2 is completely mixed: the corrections carry the state.
    let mut uncorrected = Circuit::new(3, 2);
    uncorrected
        .ry(1.3, 0)
        .unwrap()
        .h(1)
        .unwrap()
        .cnot(1, 2)
        .unwrap();
    uncorrected.cnot(0, 1).unwrap().h(0).unwrap();
    uncorrected.measure(0, 0).unwrap().measure(1, 1).unwrap();
    let mixed = Exact.run(&Program::ideal(&uncorrected)).unwrap().state;
    assert!((mixed.reduce_to(&[2]).purity() - 0.5).abs() < 1e-12);
}

#[test]
fn active_reset_fails_exactly_as_often_as_the_readout_misreads() {
    // Measure |+⟩ and flip the qubit back when the bit reads 1. The controller acts on the
    // recorded bit: a true 1 read as 0 (probability f₁) is left at 1, and a true 0 read as 1
    // (probability f₀) is flipped to 1. Each true value has probability ½, so the qubit ends at 1
    // with probability (f₀ + f₁)/2. Reading it again with a perfect readout shows it.
    let (f0, f1) = (0.03, 0.11);
    let mut model = NoiseModel::none();
    model.readout(0, ReadoutError::new(f0, f1).unwrap());
    let mut c = Circuit::new(2, 2);
    c.h(0).unwrap().measure(0, 0).unwrap();
    c.when(
        Condition::is_one(0),
        Instruction::Gate {
            gate: Gate::X,
            qubits: vec![0],
        },
    )
    .unwrap();
    // Copy qubit 0 onto qubit 1, which reads perfectly.
    c.cnot(0, 1).unwrap().measure(1, 1).unwrap();
    let o = Exact.outcomes(&model.compile(&c).unwrap()).unwrap();
    let left_at_one = o.probability_bit_is_one(1);
    assert!((left_at_one - (f0 + f1) / 2.0).abs() < 1e-14);
    // With a perfect readout, the reset always works.
    let perfect = Exact.outcomes(&Program::ideal(&c)).unwrap();
    assert!(perfect.probability_bit_is_one(1).abs() < 1e-14);
}

#[test]
fn a_conditioned_measurement_splits_only_the_histories_it_runs_in() {
    // Bit 0 is a fair coin; qubit 1 (in |+⟩) is measured into bit 1 only when the coin reads 1.
    // Records: 00 with ½, 01 and 11 with ¼ each, and never 10.
    let mut c = Circuit::new(2, 2);
    c.h(0).unwrap().h(1).unwrap().measure(0, 0).unwrap();
    c.when(
        Condition::is_one(0),
        Instruction::Measure { qubit: 1, bit: 1 },
    )
    .unwrap();
    let o = Exact.outcomes(&Program::ideal(&c)).unwrap();
    assert!((o.probability(0b00) - 0.5).abs() < 1e-15);
    assert!((o.probability(0b01) - 0.25).abs() < 1e-15);
    assert!((o.probability(0b11) - 0.25).abs() < 1e-15);
    assert_eq!(o.probability(0b10), 0.0);
}
