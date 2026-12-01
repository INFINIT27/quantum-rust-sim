//! Tests for `trajectories.rs`: the trajectory engine agrees with the exact engine within its
//! statistical error, gives the same result from the same seed on any number of threads, and
//! enforces its limits. Plus an ignored measurement of its speed.

use std::collections::HashMap;
use std::time::Instant;

use super::*;
use std::f64::consts::PI;

use crate::circuit::{Circuit, Condition, Gate, GateKind, Instruction};
use crate::engine::Exact;
use crate::linalg::Pauli;
use crate::noise::{
    Channel, Device, GateSpec, Link, NoiseModel, QubitSpec, ReadoutError, Relaxation,
};

/// How many standard errors an estimate may be from the exact value. A deviation of five standard
/// errors has a probability below one in a million, and the seeds are fixed, so a test either
/// always passes or always fails.
const SIGMAS: f64 = 5.0;

/// A small device with every kind of noise: relaxation with a thermal population, gate errors,
/// readout and reset errors, and coupling between neighbours on a line.
fn noisy_device(n: usize) -> Device {
    let gate = |seconds: f64, infidelity: f64| GateSpec {
        seconds,
        infidelity,
    };
    Device {
        qubits: (0..n)
            .map(|q| QubitSpec {
                relaxation: Relaxation::new(20e-6 + 5e-6 * q as f64, 15e-6 + 8e-6 * q as f64, 0.02)
                    .unwrap(),
                readout: ReadoutError::new(0.02, 0.05).unwrap(),
                reset_error: 0.01,
            })
            .collect(),
        gates: HashMap::from([
            (GateKind::H, gate(50e-9, 2e-3)),
            (GateKind::X, gate(50e-9, 2e-3)),
            (GateKind::Rz, gate(0.0, 0.0)),
            (GateKind::Ry, gate(50e-9, 2e-3)),
            (GateKind::Cnot, gate(400e-9, 2e-2)),
        ]),
        links: (0..n.saturating_sub(1))
            .map(|q| Link {
                a: q,
                b: q + 1,
                zz_rad_per_s: 2.0 * std::f64::consts::PI * 60e3,
            })
            .collect(),
        measure_seconds: 1e-6,
        reset_seconds: 300e-9,
    }
}

/// An entangling circuit with rotations, waiting, a reset in the middle, and measurements.
fn noisy_circuit(n: usize) -> Circuit {
    let mut c = Circuit::new(n, n);
    c.h(0).unwrap();
    for q in 0..n - 1 {
        c.cnot(q, q + 1).unwrap();
    }
    c.ry(0.7, 1)
        .unwrap()
        .rz(1.3, 0)
        .unwrap()
        .wait(n - 1, 3e-6)
        .unwrap();
    c.sync_all().unwrap();
    c.measure(0, 0).unwrap().reset(0).unwrap().h(0).unwrap();
    for q in 0..n {
        c.measure(q, q).unwrap();
    }
    c
}

fn program(n: usize) -> Program {
    NoiseModel::for_device(noisy_device(n))
        .unwrap()
        .compile(&noisy_circuit(n))
        .unwrap()
}

#[test]
fn every_outcome_agrees_with_the_exact_engine() {
    for n in [3, 4] {
        let p = program(n);
        let exact = Exact.outcomes(&p).unwrap();
        let shots = 20_000;
        let sampled = Trajectories { shots, seed: 7 }.outcomes(&p).unwrap();
        for outcome in 0..1u64 << n {
            let pe = exact.probability(outcome);
            let error = (pe * (1.0 - pe) / shots as f64).sqrt();
            let ps = sampled.probability(outcome);
            assert!(
                (ps - pe).abs() <= SIGMAS * error + 1.0 / shots as f64,
                "{n} qubits, outcome {outcome}: sampled {ps}, exact {pe}"
            );
        }
    }
}

#[test]
fn expectations_and_the_averaged_state_agree_with_the_exact_engine() {
    // No measurements, so the final state keeps whatever coherence the noise left.
    let mut c = Circuit::new(3, 0);
    c.h(0).unwrap().cnot(0, 1).unwrap().cnot(1, 2).unwrap();
    c.ry(0.4, 2).unwrap().wait(0, 4e-6).unwrap();
    let p = NoiseModel::for_device(noisy_device(3))
        .unwrap()
        .compile(&c)
        .unwrap();
    let observables = [
        PauliProduct::new(&[(0, Pauli::X), (1, Pauli::X), (2, Pauli::X)]).unwrap(),
        PauliProduct::new(&[(0, Pauli::Z), (1, Pauli::Z)]).unwrap(),
        PauliProduct::new(&[(1, Pauli::Y), (2, Pauli::X)]).unwrap(),
        PauliProduct::z(2),
    ];
    let exact = Exact.run(&p).unwrap().state;
    let shots = 8_000;
    let run = Trajectories { shots, seed: 11 }
        .run(&p, &observables, true)
        .unwrap();
    for (o, estimate) in observables.iter().zip(&run.expectations) {
        let reference = exact.expectation(o);
        assert!(
            (estimate.value - reference).abs() <= SIGMAS * estimate.standard_error + 1e-12,
            "{o:?}: {estimate:?} against {reference}"
        );
    }
    // Each entry of the averaged ψψ† is a mean of numbers of size at most one, so its standard
    // error is at most 1/√N.
    let density = run.density.unwrap();
    assert!(density.distance(&exact) < SIGMAS / (shots as f64).sqrt());
    assert!((density.trace() - 1.0).abs() < 1e-12);
}

#[test]
fn the_same_seed_gives_the_same_run_on_any_number_of_threads() {
    let p = program(4);
    let observables = [PauliProduct::z(0), PauliProduct::z(3)];
    let engine = Trajectories {
        shots: 1_000,
        seed: 99,
    };
    let on = |threads: usize| {
        rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()
            .unwrap()
            .install(|| engine.run(&p, &observables, false).unwrap())
    };
    let (one, many) = (on(1), on(6));
    assert_eq!(one.counts, many.counts);
    for (a, b) in one.expectations.iter().zip(&many.expectations) {
        assert_eq!(a.value.to_bits(), b.value.to_bits());
        assert_eq!(a.standard_error.to_bits(), b.standard_error.to_bits());
    }
    let other_seed = Trajectories {
        shots: 1_000,
        seed: 100,
    }
    .run(&p, &observables, false)
    .unwrap();
    assert_ne!(one.counts, other_seed.counts);
}

#[test]
fn mixture_noise_is_drawn_with_its_weights() {
    let mut model = NoiseModel::none();
    model
        .after_gate(GateKind::X, Channel::bit_flip(0.25).unwrap())
        .unwrap();
    let mut c = Circuit::new(1, 1);
    c.x(0).unwrap().measure(0, 0).unwrap();
    let shots = 40_000;
    let o = Trajectories { shots, seed: 3 }
        .outcomes(&model.compile(&c).unwrap())
        .unwrap();
    assert!((o.probability(0) - 0.25).abs() < SIGMAS * (0.25f64 * 0.75 / shots as f64).sqrt());
    assert_eq!(o.shots, Some(shots));
}

#[test]
fn the_limits_are_enforced() {
    let p = Program::ideal(&Circuit::new(1, 0));
    assert_eq!(
        Trajectories { shots: 0, seed: 0 }.run(&p, &[], false),
        Err(Error::NoShots)
    );
    let one = Trajectories { shots: 1, seed: 0 };
    assert!(matches!(
        one.run(&Program::ideal(&Circuit::new(1, 65)), &[], false),
        Err(Error::TooManyBits { .. })
    ));
    assert!(one.run(&p, &[PauliProduct::z(1)], false).is_err());
    let run = one.run(&p, &[PauliProduct::z(0)], false).unwrap();
    assert!(run.expectations[0].standard_error.is_nan());
}

/// The time per trajectory at 16 to 28 qubits on this machine. Ignored: the 28-qubit state is
/// 4 GiB and the run takes minutes. `QSIM_SIZES` (comma-separated) picks other sizes.
///
/// `cargo test --release -- --ignored measure_speed --nocapture`
#[test]
#[ignore = "a speed measurement: about 4 GiB and minutes; run in release with --ignored"]
fn measure_speed() {
    let sizes: Vec<usize> = std::env::var("QSIM_SIZES")
        .map(|s| s.split(',').map(|x| x.trim().parse().unwrap()).collect())
        .unwrap_or_else(|_| vec![16, 20, 24, 28]);
    for n in sizes {
        // A layer of H, a chain of CNOTs and a layer of RY, each gate followed by noise.
        let mut model = NoiseModel::none();
        model
            .after_gate(GateKind::H, Channel::depolarizing(1, 1e-3).unwrap())
            .unwrap()
            .after_gate(GateKind::Cnot, Channel::depolarizing(2, 1e-2).unwrap())
            .unwrap()
            .after_gate(
                GateKind::Ry,
                Relaxation::new(100e-6, 80e-6, 0.0)
                    .unwrap()
                    .over(50e-9)
                    .unwrap(),
            )
            .unwrap();
        let mut c = Circuit::new(n, n);
        for q in 0..n {
            c.h(q).unwrap();
        }
        for q in 0..n - 1 {
            c.cnot(q, q + 1).unwrap();
        }
        for q in 0..n {
            c.ry(0.3, q).unwrap();
        }
        c.measure_all().unwrap();
        let p = model.compile(&c).unwrap();
        let shots = 4;
        let start = Instant::now();
        Trajectories { shots, seed: 1 }.outcomes(&p).unwrap();
        println!(
            "{n} qubits: {} operations, {:.3} s per trajectory",
            p.ops.len(),
            start.elapsed().as_secs_f64() / shots as f64
        );
    }
}

#[test]
fn feedback_agrees_with_the_exact_engine() {
    // Teleportation with its corrections as classical feedback, then an active reset of the
    // sender and a conditioned measurement, on the noisy device: every kind of conditioned op,
    // each reading bits that carry readout error. Device qubits are linked only on a line, so
    // the corrections go through qubit 1's neighbour, qubit 2.
    let on = |gate, q| Instruction::Gate {
        gate,
        qubits: vec![q],
    };
    let mut c = Circuit::new(3, 3);
    c.ry(1.1, 0).unwrap().h(1).unwrap().cnot(1, 2).unwrap();
    c.cnot(0, 1).unwrap().h(0).unwrap();
    c.measure(0, 0).unwrap().measure(1, 1).unwrap();
    c.when(Condition::is_one(1), on(Gate::X, 2)).unwrap();
    c.when(Condition::is_one(0), on(Gate::Rz(PI), 2)).unwrap();
    c.when(Condition::is_one(0), on(Gate::X, 0)).unwrap();
    c.when(Condition::is_one(1), Instruction::Reset { qubit: 1 })
        .unwrap();
    c.when(
        Condition::new(&[(0, true), (1, false)]),
        Instruction::Measure { qubit: 0, bit: 1 },
    )
    .unwrap();
    c.measure(2, 2).unwrap();
    let p = NoiseModel::for_device(noisy_device(3))
        .unwrap()
        .compile(&c)
        .unwrap();
    let exact = Exact.outcomes(&p).unwrap();
    let shots = 20_000;
    let sampled = Trajectories { shots, seed: 5 }.outcomes(&p).unwrap();
    for outcome in 0..8u64 {
        let pe = exact.probability(outcome);
        let error = (pe * (1.0 - pe) / shots as f64).sqrt();
        let ps = sampled.probability(outcome);
        assert!(
            (ps - pe).abs() <= SIGMAS * error + 1.0 / shots as f64,
            "outcome {outcome:03b}: sampled {ps}, exact {pe}"
        );
    }
}
