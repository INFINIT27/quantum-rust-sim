//! Tests for `experiment.rs`: a GHZ state loses coherence `n` times as fast as one qubit, exactly,
//! is blind to `ZZ` coupling that a product state feels, and the trajectory engines find the same
//! decay; and the table the experiment prints.

use super::*;
use quantum_sim::engine::Engine;

const T2: f64 = 100e-6;
const WAIT: f64 = 5e-6;

/// `⟨X⊗…⊗X⟩` of the experiment's program on `n` qubits, from the exact engine.
fn exact_coherence(n: usize, wait_s: f64, zz_hz: f64) -> f64 {
    let program = ghz_run(n, wait_s, T2, zz_hz).unwrap();
    Exact
        .expectations(&program, &[x_on_every_qubit(n)])
        .unwrap()[0]
        .value
}

#[test]
fn a_ghz_state_loses_coherence_n_times_as_fast_as_one_qubit() {
    for n in 1..=8 {
        // Fresh, the two halves are fully coherent.
        assert!(
            (exact_coherence(n, 0.0, 0.0) - 1.0).abs() < 1e-12,
            "n = {n}"
        );
        // After the wait: e^(−n·t/T2), so the logarithm is n times one qubit's.
        let c = exact_coherence(n, WAIT, 0.0);
        assert!(
            (c - ghz_coherence(n, WAIT, T2)).abs() < 1e-12,
            "n = {n}: {c}"
        );
        assert!((c.ln() / (-WAIT / T2) - n as f64).abs() < 1e-9, "n = {n}");
    }
}

#[test]
fn a_ghz_state_is_blind_to_zz_coupling() {
    // Coupled at 20 kHz, the GHZ state keeps exactly the coherence it has without coupling: in
    // |0…0⟩ and |1…1⟩ every linked pair agrees, so both halves pick up the same phase.
    let zz_hz = 20e3;
    let n = 6;
    let c = exact_coherence(n, WAIT, zz_hz);
    assert!((c - ghz_coherence(n, WAIT, T2)).abs() < 1e-12, "{c}");

    // The coupling is really there: on the same device, a product state |+⟩|+⟩ feels it. Its
    // first qubit's ⟨X⟩ turns by cos(ζt/2) (`noise/channel.rs`), on top of its own dephasing.
    let compiled = quantum_sim::lang::compile("qubit q[2]\nq.h\nq.wait(5e-6s)\n").unwrap();
    let device = quantum_sim::lang::read_device(&ghz_device(2, T2, zz_hz)).unwrap();
    let program = NoiseModel::for_device(device)
        .unwrap()
        .compile(&compiled.circuit)
        .unwrap();
    let x0 = Exact
        .expectations(&program, &[PauliProduct::new(&[(0, Pauli::X)]).unwrap()])
        .unwrap()[0]
        .value;
    let zeta = 2.0 * std::f64::consts::PI * zz_hz;
    let expected = (-WAIT / T2).exp() * (zeta * WAIT / 2.0).cos();
    assert!((x0 - expected).abs() < 1e-12, "{x0} against {expected}");
    assert!((x0 - (-WAIT / T2).exp()).abs() > 0.01);
}

#[test]
fn the_trajectory_engine_finds_the_same_decay_within_five_standard_errors() {
    for (n, seed) in [(4, 3), (10, 4), (16, 5)] {
        let program = ghz_run(n, WAIT, T2, 0.0).unwrap();
        let estimate = Trajectories { shots: 1000, seed }
            .run(&program, &[x_on_every_qubit(n)], false)
            .unwrap()
            .expectations[0];
        let truth = ghz_coherence(n, WAIT, T2);
        assert!(
            (estimate.value - truth).abs() <= 5.0 * estimate.standard_error,
            "n = {n}: {} ± {} against {truth}",
            estimate.value,
            estimate.standard_error
        );
    }
}

#[test]
fn the_table_has_a_row_for_each_size_and_says_where_an_engine_stops() {
    let options = ExperimentOptions {
        sizes: vec![2, 13],
        shots: 50,
        seed: 1,
        engines: vec![EngineChoice::Exact, EngineChoice::Trajectories],
    };
    let mut printed = String::new();
    run_ghz(&options, &mut |line| printed += line).unwrap();
    let rows: Vec<&str> = printed
        .lines()
        .filter(|l| l.trim_start().starts_with(|c: char| c.is_ascii_digit()))
        .collect();
    assert_eq!(rows.len(), 2, "{printed}");
    assert!(rows[0].trim_start().starts_with("2  "), "{printed}");
    assert!(rows[0].contains("0.9048"), "{printed}");
    assert!(rows[1].contains("over 12 qubits"), "{printed}");
    assert!(rows[1].contains("128 KiB"), "{printed}");
    assert!(printed.contains("exact (z, time per run)"));
    assert!(!printed.contains("gpu (z"));

    let none = ExperimentOptions {
        sizes: vec![0],
        ..options
    };
    assert!(run_ghz(&none, &mut |_| {})
        .unwrap_err()
        .contains("at least one qubit"));
}

#[test]
#[ignore = "needs a GPU; run with `cargo test --release -p quantum-run -- --ignored`"]
fn the_gpu_engine_finds_the_same_decay_within_five_standard_errors() {
    let engine = GpuTrajectories::new(400, 6).unwrap();
    for n in [12, 22] {
        let program = ghz_run(n, WAIT, T2, 0.0).unwrap();
        let estimate = engine
            .run(&program, &[x_on_every_qubit(n)])
            .unwrap()
            .expectations[0];
        let truth = ghz_coherence(n, WAIT, T2);
        assert!(
            (estimate.value - truth).abs() <= 5.0 * estimate.standard_error,
            "n = {n}: {} ± {} against {truth}",
            estimate.value,
            estimate.standard_error
        );
    }
}
