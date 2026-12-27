//! Tests for `engine.rs`: the GPU engine agrees with the exact engine within its statistical
//! error, makes the CPU engine's draws from the same seed, and enforces its limits. They need a
//! GPU, so they are ignored by default: `cargo test -p quantum-gpu -- --ignored`. Plus an ignored
//! measurement of its speed.

use std::collections::HashMap;
use std::f64::consts::PI;
use std::time::Instant;

use quantum_sim::{
    Channel, Circuit, Condition, Device, Exact, Gate, GateKind, GateSpec, Instruction, Link,
    NoiseModel, Pauli, QubitSpec, ReadoutError, Relaxation, Trajectories,
};

use super::*;

/// How many standard errors an estimate may be from the exact value, as in the library's tests:
/// a deviation of five has a probability below one in a million, and the seeds are fixed.
const SIGMAS: f64 = 5.0;

/// What `f32` rounding may add to an expectation, beyond its statistical error.
const F32_TOLERANCE: f64 = 1e-4;

fn engine(shots: usize, seed: u64) -> GpuTrajectories {
    GpuTrajectories::new(shots, seed).expect("these tests need a GPU")
}

/// Three qubits on a line with every kind of noise: relaxation towards a thermal population,
/// gate errors, readout and reset errors, and coupling between neighbours.
fn noisy_device() -> Device {
    let gate = |seconds: f64, infidelity: f64| GateSpec {
        seconds,
        infidelity,
    };
    Device {
        qubits: (0..3)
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
            (GateKind::Z, gate(0.0, 0.0)),
            (GateKind::Rz, gate(0.0, 0.0)),
            (GateKind::Ry, gate(50e-9, 2e-3)),
            (GateKind::Cnot, gate(400e-9, 2e-2)),
        ]),
        links: vec![
            Link {
                a: 0,
                b: 1,
                zz_rad_per_s: 2.0 * PI * 60e3,
            },
            Link {
                a: 1,
                b: 2,
                zz_rad_per_s: 2.0 * PI * 60e3,
            },
        ],
        measure_seconds: 1e-6,
        reset_seconds: 300e-9,
    }
}

/// Teleportation on the noisy device: qubit 0's state `RY(0.9)|0⟩` sent to qubit 2 with its
/// corrections as classical feedback, a reset in the middle, and every qubit measured. Every kind
/// of op: gates, mixtures, relaxation (Kraus), measurements, a reset, conditions.
fn teleportation(measure_all: bool) -> Program {
    let mut c = Circuit::new(3, 3);
    c.ry(0.9, 0)
        .unwrap()
        .h(1)
        .unwrap()
        .cnot(1, 2)
        .unwrap()
        .cnot(0, 1)
        .unwrap()
        .h(0)
        .unwrap()
        .measure(0, 0)
        .unwrap()
        .measure(1, 1)
        .unwrap();
    let on = |gate, q| Instruction::Gate {
        gate,
        qubits: vec![q],
    };
    c.when(Condition::is_one(1), on(Gate::X, 2)).unwrap();
    c.when(Condition::is_one(0), on(Gate::Z, 2)).unwrap();
    c.reset(0).unwrap();
    if measure_all {
        c.measure(2, 2).unwrap().measure(0, 0).unwrap();
    }
    NoiseModel::for_device(noisy_device())
        .unwrap()
        .compile(&c)
        .unwrap()
}

#[test]
#[ignore = "needs a GPU: cargo test -p quantum-gpu -- --ignored"]
fn every_outcome_and_expectation_agrees_with_the_exact_engine() {
    let shots = 4000;
    let gpu = engine(shots, 11);
    let p = teleportation(true);
    let exact = Exact.outcomes(&p).unwrap();
    let sampled = gpu.outcomes(&p).unwrap();
    for outcome in 0..8u64 {
        let pe = exact.probability(outcome);
        let error = (pe * (1.0 - pe) / shots as f64).sqrt();
        let ps = sampled.probability(outcome);
        assert!(
            (ps - pe).abs() <= SIGMAS * error + 1.0 / shots as f64,
            "outcome {outcome:03b}: sampled {ps}, exact {pe}"
        );
    }
    // Without the last measurements, qubit 2 keeps the teleported state: ⟨Z₂⟩ and ⟨X₂⟩ near
    // cos 0.9 and sin 0.9, pulled in by the noise, as the exact engine says.
    let p = teleportation(false);
    let observables = [
        PauliProduct::z(2),
        PauliProduct::new(&[(2, Pauli::X)]).unwrap(),
        PauliProduct::new(&[(1, Pauli::Z), (2, Pauli::Y)]).unwrap(),
    ];
    let exact = Exact.expectations(&p, &observables).unwrap();
    let sampled = gpu.expectations(&p, &observables).unwrap();
    for ((e, s), o) in exact.iter().zip(&sampled).zip(&observables) {
        assert!(
            (s.value - e.value).abs() <= SIGMAS * s.standard_error + F32_TOLERANCE,
            "{o:?}: sampled {} ± {}, exact {}",
            s.value,
            s.standard_error,
            e.value
        );
    }
}

#[test]
#[ignore = "needs a GPU: cargo test -p quantum-gpu -- --ignored"]
fn the_same_seed_gives_the_same_run_and_the_cpu_engines_draws() {
    // Same seed, same draws in the same order: the GPU engine repeats itself exactly, and makes
    // the same choices as the CPU engine. (A probability within about 10⁻⁶ of a draw could tip the
    // other way in f32; with these seeds none does.)
    let p = teleportation(true);
    let shots = 500;
    let first = engine(shots, 3).run(&p, &[]).unwrap();
    let again = engine(shots, 3).run(&p, &[]).unwrap();
    assert_eq!(first, again);
    let cpu = Trajectories { shots, seed: 3 }.run(&p, &[], false).unwrap();
    assert_eq!(first.counts, cpu.counts);
    let other = engine(shots, 4).run(&p, &[]).unwrap();
    assert_ne!(first.counts, other.counts);
}

#[test]
#[ignore = "needs a GPU: cargo test -p quantum-gpu -- --ignored"]
fn the_engine_refuses_what_it_cannot_run() {
    let p = teleportation(true);
    assert_eq!(engine(0, 1).run(&p, &[]), Err(Error::NoShots));
    let gpu = engine(1, 1);
    let too_many = gpu.gpu().max_qubits() + 1;
    assert!(matches!(
        gpu.run(&Program::ideal(&Circuit::new(too_many, 0)), &[]),
        Err(Error::TooManyQubits { .. })
    ));
    assert!(matches!(
        gpu.run(&Program::ideal(&Circuit::new(1, 65)), &[]),
        Err(Error::TooManyBits { .. })
    ));
    assert!(matches!(
        gpu.run(&p, &[PauliProduct::z(3)]),
        Err(Error::QubitOutOfRange { qubit: 3, .. })
    ));
    let run = gpu.run(&p, &[PauliProduct::z(0)]).unwrap();
    assert!(run.expectations[0].standard_error.is_nan());
}

#[test]
#[ignore = "needs a GPU: cargo test -p quantum-gpu -- --ignored"]
fn a_state_cut_into_chunks_makes_the_same_run() {
    // Teleportation's three qubits in chunks of one qubit: qubits 1 and 2 are global, so every
    // gate and measurement between them reaches across chunks. The run is the same physics, so it
    // makes the same draws and counts as the CPU engine and the GPU engine in one chunk, and
    // the same expectations up to f32 rounding.
    let shots = 500;
    let p = teleportation(true);
    let mut split = engine(shots, 3);
    split.chunk_qubits = Some(1);
    let cpu = Trajectories { shots, seed: 3 }.run(&p, &[], false).unwrap();
    assert_eq!(split.run(&p, &[]).unwrap().counts, cpu.counts);
    let p = teleportation(false);
    let observables = [
        PauliProduct::z(2),
        PauliProduct::new(&[(2, Pauli::X)]).unwrap(),
        PauliProduct::new(&[(1, Pauli::Z), (2, Pauli::Y)]).unwrap(),
    ];
    let whole = engine(shots, 3).run(&p, &observables).unwrap();
    let cut = split.run(&p, &observables).unwrap();
    assert_eq!(cut.counts, whole.counts);
    for ((a, b), o) in cut
        .expectations
        .iter()
        .zip(&whole.expectations)
        .zip(&observables)
    {
        assert!(
            (a.value - b.value).abs() < F32_TOLERANCE,
            "{o:?}: {} in chunks, {} whole",
            a.value,
            b.value
        );
    }
}

#[test]
#[ignore = "needs a GPU: cargo test -p quantum-gpu -- --ignored"]
fn a_run_waits_for_the_gpu_only_where_the_cpu_must_know() {
    // Every measurement and relaxation step is decided on the GPU, so a program without
    // conditions waits once per shot, for its outcome. Teleportation's corrections are
    // conditioned on two bits measured just before: one more wait per shot, read once for both.
    let shots = 50;
    let gpu = engine(shots, 5);
    let mut c = Circuit::new(3, 3);
    c.h(0).unwrap().cnot(0, 1).unwrap().cnot(1, 2).unwrap();
    c.measure_all().unwrap();
    let ghz = NoiseModel::for_device(noisy_device())
        .unwrap()
        .compile(&c)
        .unwrap();
    let before = gpu.gpu().waits();
    gpu.outcomes(&ghz).unwrap();
    assert_eq!(gpu.gpu().waits() - before, shots);
    let before = gpu.gpu().waits();
    gpu.outcomes(&teleportation(true)).unwrap();
    assert_eq!(gpu.gpu().waits() - before, 2 * shots);
}

/// The time per trajectory on this machine's GPU, on the library's speed circuit (`README.md`,
/// How fast). `QSIM_SIZES` (comma-separated) picks the sizes.
///
/// `cargo test --release -p quantum-gpu -- --ignored measure_gpu_speed --nocapture`
#[test]
#[ignore = "a speed measurement: run in release with --ignored"]
fn measure_gpu_speed() {
    let sizes: Vec<usize> = std::env::var("QSIM_SIZES")
        .map(|s| s.split(',').map(|x| x.trim().parse().unwrap()).collect())
        .unwrap_or_else(|_| vec![16, 20, 24, 27]);
    let mut gpu = engine(4, 1);
    println!("{}", gpu.gpu().name());
    for n in sizes {
        // Small states take a millisecond or so: enough shots that the first, which pays for
        // setting up, does not count.
        gpu.shots = if n < 20 { 200 } else { 4 };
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
        let start = Instant::now();
        gpu.outcomes(&p).unwrap();
        println!(
            "{n} qubits: {} operations, {:.2} ms per trajectory",
            p.ops.len(),
            1e3 * start.elapsed().as_secs_f64() / gpu.shots as f64
        );
    }
}
